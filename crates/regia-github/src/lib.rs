//! The GitHub adapter. Everything GitHub-specific stays in this crate. The user's `gh` does the
//! authentication, so the product never sees a token (ADR 0001, "GitHub").

mod checks;
mod field;
mod history;
mod init;
mod issue;
mod limit;
mod project;
mod read;
mod timing;
mod write;

pub use checks::LabelComments;
pub use init::GhInit;
pub use project::repo_url;
pub use timing::{CallOutcome, CallRecord};

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use regia_core::init::{FieldNode, OptionInput};
use regia_core::{
    CloseReason, ClosedIssue, IssueRef, IssueState, RawComment, RawIssue, RecentComments,
    StatusHistory, Tracker, TrackerConfigV1, TrackerError,
};
use regia_exec::{ExecError, Limits, Output, Pin, Program};
use serde::Deserialize;
use serde_json::{Map, Value, json};

/// The list of issues; `{STATES}` is the filter on their state, empty for every state.
const ISSUES_QUERY: &str = r#"query($o:String!,$r:String!,$after:String){repository(owner:$o,name:$r){
  issues(first:100,after:$after,{STATES}orderBy:{field:CREATED_AT,direction:ASC}){
    pageInfo{hasNextPage endCursor}
    nodes{number title state stateReason body url updatedAt createdAt closedAt
      labels(first:20){nodes{name}}
      parent{number}
      subIssues(first:50){totalCount nodes{number state}}
      blockedBy(first:20){totalCount nodes{number state}}
      projectItems(first:5){nodes{project{id} fieldValues(first:50){nodes{... on ProjectV2ItemFieldSingleSelectValue{optionId name field{... on ProjectV2SingleSelectField{id name}}}}}}}
    }}}}"#;

/// Where the pages of the list end, and nothing else: the walk that gives the full pages their cursors
/// (`read`). It has the arguments of the list, so the same pages end at the same cursors.
const ENDS_QUERY: &str = r#"query($o:String!,$r:String!,$after:String){repository(owner:$o,name:$r){
  issues(first:100,after:$after,{STATES}orderBy:{field:CREATED_AT,direction:ASC}){
    pageInfo{hasNextPage endCursor}}}}"#;

const BLOCKERS_QUERY: &str = r#"query($o:String!,$r:String!,$n:Int!,$after:String){repository(owner:$o,name:$r){issue(number:$n){
  blockedBy(first:100,after:$after){pageInfo{hasNextPage endCursor} nodes{number state}}}}}"#;

const COMMENTS_QUERY: &str = r#"query($o:String!,$r:String!,$n:Int!,$after:String){repository(owner:$o,name:$r){issue(number:$n){
  comments(first:100,after:$after){pageInfo{hasNextPage endCursor} nodes{databaseId createdAt url body}}}}}"#;

const EDITED_QUERY: &str = r#"query($o:String!,$r:String!,$n:Int!){repository(owner:$o,name:$r){issue(number:$n){lastEditedAt}}}"#;

const SUB_ISSUES_QUERY: &str = r#"query($o:String!,$r:String!,$n:Int!,$after:String){repository(owner:$o,name:$r){issue(number:$n){
  subIssues(first:100,after:$after){pageInfo{hasNextPage endCursor} nodes{number state}}}}}"#;

pub struct GhTracker {
    /// Resolved once, to an absolute path. A gh that cannot be found fails the first call.
    gh: Result<Pin, String>,
    work_dir: PathBuf,
    owner: String,
    repo: String,
    project_id: String,
    status_field_id: String,
    /// The calls running at once, at most [`limit::MAX_CALLS`].
    calls: limit::Calls,
    /// What each call took, for a reader that reports its times (#912).
    log: timing::CallLog,
    /// The instant past which no call starts and none runs, for a reader that has one (#912): see
    /// [`with_deadline`](Self::with_deadline).
    deadline: Option<Instant>,
}

/// The most a call runs when its reader has a deadline: the prototype's `_gh_chiuso` gives `gh` sixty seconds, or what is
/// left of the tick when that is less (#912).
const DEADLINE_CALL_CAP: Duration = Duration::from_secs(60);

/// With no more than this left before its deadline a call does not start, as in the prototype's `_gh_chiuso` (#912).
const DEADLINE_MIN_LEFT: Duration = Duration::from_secs(1);

/// What a call says when its deadline came before it could start (#912): the words the precheck says it with.
const DEADLINE_RAN_OUT: &str = "the tick's deadline ran out";

impl GhTracker {
    pub fn new(config: &TrackerConfigV1) -> Self {
        Self {
            gh: Pin::resolve(Program::Gh).map_err(|error| error.to_string()),
            work_dir: regia_exec::neutral_folder(),
            owner: config.owner.clone(),
            repo: config.repo.clone(),
            project_id: config.project_id.clone(),
            status_field_id: config.status_field_id.clone(),
            calls: limit::Calls::new(limit::MAX_CALLS),
            log: timing::CallLog::default(),
            deadline: None,
        }
    }

    /// The same tracker, whose calls end by `deadline` (the precheck's tick, #912): a call waits for its place only until
    /// then, does not start with a second or less left, and `gh` runs for what is left, at most sixty seconds, as the
    /// prototype's `_gh_chiuso` runs it. A call that did not start fails as the tracker unavailable. Without a deadline a
    /// call waits for its place and runs for `regia-exec`'s own limit.
    #[must_use]
    pub fn with_deadline(mut self, deadline: Instant) -> Self {
        self.deadline = Some(deadline);
        self
    }

    /// Every call this tracker made or is making, in the order they were asked: what each asked for, when it had its
    /// place, when and how it ended (#912).
    pub fn calls_made(&self) -> Vec<CallRecord> {
        self.log.records()
    }

    fn graphql<T: for<'de> Deserialize<'de>>(
        &self,
        query: &str,
        number: Option<u64>,
        after: Option<&str>,
    ) -> Result<T, TrackerError> {
        let number = number.map(|number| ("n", json!(number)));
        self.graphql_with(query, number.as_slice(), after)
    }

    /// `graphql` with the query's own variables, besides the repository and the cursor.
    fn graphql_with<T: for<'de> Deserialize<'de>>(
        &self,
        query: &str,
        extra: &[(&str, Value)],
        after: Option<&str>,
    ) -> Result<T, TrackerError> {
        self.graphql_within(query, extra, after, None)
    }

    /// `graphql_with` by `until` as well as by the tracker's deadline, when it is given (#912).
    fn graphql_within<T: for<'de> Deserialize<'de>>(
        &self,
        query: &str,
        extra: &[(&str, Value)],
        after: Option<&str>,
        until: Option<Instant>,
    ) -> Result<T, TrackerError> {
        let mut variables = Map::new();
        variables.insert("o".to_owned(), json!(self.owner));
        variables.insert("r".to_owned(), json!(self.repo));
        for (name, value) in extra {
            variables.insert((*name).to_owned(), value.clone());
        }
        if let Some(after) = after {
            variables.insert("after".to_owned(), json!(after));
        }
        Self::data_of(self.envelope_within(query, &variables, until)?)
    }

    /// `variables` as they are through the adapter's one run of `gh api graphql` ([`graphql_through`]), for
    /// the reads and the writes. What comes back is the envelope GraphQL answered, `data` and `errors` as it
    /// sent them: what an `errors` means is for the caller to say (`data_of` for the reads, `write::answer`
    /// for the writes).
    fn envelope(&self, query: &str, variables: &Map<String, Value>) -> Result<Value, TrackerError> {
        self.envelope_within(query, variables, None)
    }

    /// [`envelope`](Self::envelope) by the earlier of the tracker's deadline and `until` (#912).
    fn envelope_within(
        &self,
        query: &str,
        variables: &Map<String, Value>,
        until: Option<Instant>,
    ) -> Result<Value, TrackerError> {
        let gh = self
            .gh
            .as_ref()
            .map_err(|error| TrackerError::Unavailable(error.clone()))?;
        let deadline = match (self.deadline, until) {
            (Some(tracker), Some(call)) => Some(tracker.min(call)),
            (tracker, call) => tracker.or(call),
        };
        self.envelope_through(query, variables, deadline, |body, limit| {
            graphql_launch(gh, &self.work_dir, body, limit)
                .map_err(|error| TrackerError::Unavailable(error.to_string()))
        })
    }

    /// [`envelope`](Self::envelope) with the call's deadline and the launch of `gh` given: the launch gets the body of
    /// the request and the time `gh` may run, and runs while the call holds its place. With a deadline the call waits
    /// for its place only until then, does not start with [`DEADLINE_MIN_LEFT`] or less left, and `gh` runs for what is
    /// left, at most [`DEADLINE_CALL_CAP`] (#912); without one, `gh` runs for `regia-exec`'s own limit. The tests give
    /// it a launch that does not start a process.
    fn envelope_through(
        &self,
        query: &str,
        variables: &Map<String, Value>,
        deadline: Option<Instant>,
        launch: impl FnOnce(String, Option<Duration>) -> Result<Reply, TrackerError>,
    ) -> Result<Value, TrackerError> {
        let entry = self.log.asked(timing::kind_of(query));
        let late = || TrackerError::Unavailable(DEADLINE_RAN_OUT.to_owned());
        let reply = match deadline {
            None => graphql_through(&self.calls, query, variables, |body| {
                self.log.started(entry, None);
                launch(body, None)
            }),
            Some(deadline) => {
                graphql_until(&self.calls, deadline, query, variables, |body, left| {
                    if left <= DEADLINE_MIN_LEFT {
                        return Err(late());
                    }
                    let limit = left.min(DEADLINE_CALL_CAP);
                    self.log.started(entry, Some(limit));
                    launch(body, Some(limit))
                })
                .unwrap_or_else(|| Err(late()))
            }
        };
        self.log
            .ended(entry, matches!(&reply, Ok(reply) if reply.success));
        envelope_of(&reply?)
    }

    /// The `data` of an envelope, for the reads: an answer with `errors`, whatever they are but `null`, is a
    /// bad response with the errors as JSON, and so is a `data` that does not read.
    fn data_of<T: for<'de> Deserialize<'de>>(envelope: Value) -> Result<T, TrackerError> {
        if let Some(errors) = envelope.get("errors").filter(|errors| !errors.is_null()) {
            return Err(TrackerError::BadResponse(errors.to_string()));
        }
        serde_json::from_value(envelope["data"].clone())
            .map_err(|error| TrackerError::BadResponse(error.to_string()))
    }

    /// The `data` of what `gh` printed, as the reads take it: the envelope, then [`data_of`](Self::data_of).
    #[cfg(test)]
    fn data<T: for<'de> Deserialize<'de>>(stdout: &[u8]) -> Result<T, TrackerError> {
        Self::data_of(parse_envelope(stdout)?)
    }
}

/// What a run of `gh` printed and how it ended: its exit code is `None` when a signal ended it.
struct Reply {
    success: bool,
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

impl Reply {
    fn of(output: Output) -> Self {
        Reply {
            success: output.status.success(),
            code: output.status.code(),
            stdout: output.stdout,
            stderr: output.stderr,
        }
    }
}

/// The one place that runs `gh api graphql`, for the tracker's reads and writes and for the Projects that
/// `init` reads (#595, #672): `variables` as they are, the whole request, with its typed variables, on
/// stdin so that no value reaches gh's argv. A call, whichever it is, waits for a place among the running
/// ones of `calls` ([`limit::MAX_CALLS`]), and `launch` runs while it holds it: [`graphql_launch`], or in
/// the tests a launch that does not start a process. What comes back is what `gh` printed and how it
/// ended, for each caller to read with its own errors: [`envelope_of`] for the tracker, `init`'s own for
/// its Projects. A call with a deadline goes through [`graphql_until`], the same with a deadline.
fn graphql_through<E>(
    calls: &limit::Calls,
    query: &str,
    variables: &Map<String, Value>,
    launch: impl FnOnce(String) -> Result<Reply, E>,
) -> Result<Reply, E> {
    let body = request(query, variables);
    let place = calls.start();
    let reply = launch(body);
    drop(place);
    reply
}

/// [`graphql_through`] for a call with a deadline (#912): it waits for its place only until `deadline`, and `launch`
/// gets the time left to it once it has one. `None` when the deadline came before a place.
fn graphql_until<E>(
    calls: &limit::Calls,
    deadline: Instant,
    query: &str,
    variables: &Map<String, Value>,
    launch: impl FnOnce(String, Duration) -> Result<Reply, E>,
) -> Option<Result<Reply, E>> {
    let body = request(query, variables);
    let place = calls.start_until(deadline)?;
    let reply = launch(body, deadline.saturating_duration_since(Instant::now()));
    drop(place);
    Some(reply)
}

/// The body of a request: the query and its variables as they are.
fn request(query: &str, variables: &Map<String, Value>) -> String {
    json!({"query": query, "variables": variables}).to_string()
}

/// `gh api graphql --input=-` in `work_dir`, with `body` on stdin: the launch of [`graphql_through`]
/// outside the tests. `limit` is the time `gh` may run, when its call has a deadline; else `regia-exec`'s own.
fn graphql_launch(
    gh: &Pin,
    work_dir: &Path,
    body: String,
    limit: Option<Duration>,
) -> Result<Reply, ExecError> {
    let launch = gh.launch(regia_exec::gh::graphql(), work_dir).stdin(body);
    let launch = match limit {
        Some(timeout) => launch.limits(Limits {
            timeout,
            ..Limits::default()
        }),
        None => launch,
    };
    launch.run().map(Reply::of)
}

/// The envelope of a run, for the tracker's reads and writes alike. A run that fails is `gh` unavailable,
/// with what it said: its stderr, or its stdout when stderr is empty.
fn envelope_of(reply: &Reply) -> Result<Value, TrackerError> {
    if !reply.success {
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
        let stderr = text(&reply.stderr);
        let said = if stderr.is_empty() {
            text(&reply.stdout)
        } else {
            stderr
        };
        return Err(TrackerError::Unavailable(format!("gh api graphql: {said}")));
    }
    parse_envelope(&reply.stdout)
}

/// An answer that does not read as JSON is a bad response.
fn parse_envelope(stdout: &[u8]) -> Result<Value, TrackerError> {
    serde_json::from_slice(stdout).map_err(|error| TrackerError::BadResponse(error.to_string()))
}

impl read::Wire for GhTracker {
    fn list(&self, states: &str, after: Option<&str>) -> Result<IssueConnection, TrackerError> {
        let data: IssuesData =
            self.graphql(&ISSUES_QUERY.replace("{STATES}", states), None, after)?;
        Ok(data.repository.issues)
    }

    fn list_ends(&self, states: &str, after: Option<&str>) -> Result<PageInfo, TrackerError> {
        let data: EndsData = self.graphql(&ENDS_QUERY.replace("{STATES}", states), None, after)?;
        Ok(data.repository.issues.page_info)
    }

    fn connection(
        &self,
        connection: read::Connection,
        number: u64,
        after: Option<&str>,
    ) -> Result<PagedConnection, TrackerError> {
        let query = match connection {
            read::Connection::Blockers => BLOCKERS_QUERY,
            read::Connection::SubIssues => SUB_ISSUES_QUERY,
        };
        let data: ConnectionData = self.graphql(query, Some(number), after)?;
        Ok(data.repository.issue.connection)
    }
}

impl GhTracker {
    /// The issues `states` lets through, in tracker order, each with its blockers and sub-issues read in
    /// full where the list cuts them.
    fn issues(&self, states: &str) -> Result<Vec<RawIssue>, TrackerError> {
        let project = read::Project {
            id: &self.project_id,
            status_field_id: &self.status_field_id,
        };
        read::issues(self, &project, states)
    }
}

impl Tracker for GhTracker {
    fn open_issues(&self) -> Result<Vec<RawIssue>, TrackerError> {
        self.issues("states:[OPEN],")
    }

    fn all_issues(&self) -> Result<Vec<RawIssue>, TrackerError> {
        self.issues("")
    }

    fn comments(&self, number: u64) -> Result<Option<Vec<RawComment>>, TrackerError> {
        let mut comments = Vec::new();
        let mut after: Option<String> = None;
        loop {
            let data: CommentsData =
                self.graphql(COMMENTS_QUERY, Some(number), after.as_deref())?;
            let Some(issue) = data.repository.issue else {
                return Ok(None);
            };
            let page = issue.comments;
            comments.extend(page.nodes.into_iter().map(|node| RawComment {
                id: node.database_id,
                created_at: node.created_at,
                url: node.url,
                body: node.body.unwrap_or_default(),
            }));
            if !page.page_info.has_next_page {
                return Ok(Some(comments));
            }
            after = page.page_info.end_cursor;
        }
    }

    fn body_edited_at(&self, number: u64) -> Result<Option<Option<String>>, TrackerError> {
        let data: EditedData = self.graphql(EDITED_QUERY, Some(number), None)?;
        Ok(data.repository.issue.map(|issue| issue.last_edited_at))
    }

    fn status_histories(
        &self,
        label: &str,
        since: DateTime<Utc>,
    ) -> Result<Vec<StatusHistory>, TrackerError> {
        self.read_status_histories(label, since)
    }

    fn recent_comments(&self, since: DateTime<Utc>) -> Result<Vec<RecentComments>, TrackerError> {
        self.read_recent_comments(since)
    }

    fn closed_issues(&self) -> Result<Vec<ClosedIssue>, TrackerError> {
        self.read_closed_issues()
    }

    fn labels(&self, number: u64) -> Result<Vec<String>, TrackerError> {
        self.issue_labels(number)
    }

    fn add_comment(&self, number: u64, body: &str) -> Result<String, TrackerError> {
        self.issue_comment(number, body)
    }

    fn add_comment_inline(&self, number: u64, body: &str) -> Result<(), TrackerError> {
        self.issue_comment_inline(number, body)
    }

    fn issue_node(&self, number: u64) -> Result<Option<IssueRef>, TrackerError> {
        self.node_of_issue(number)
    }

    fn project_item(&self, issue: &str) -> Result<String, TrackerError> {
        self.item_of_issue(issue)
    }

    fn set_status_option(&self, item: &str, option: &str) -> Result<(), TrackerError> {
        self.status_option(item, option)
    }

    fn set_field_option(&self, item: &str, field: &str, option: &str) -> Result<(), TrackerError> {
        self.field_option(item, field, option)
    }

    fn project_fields(&self) -> Result<Vec<FieldNode>, TrackerError> {
        self.fields_of_project()
    }

    fn create_project_field(
        &self,
        name: &str,
        options: &[OptionInput],
    ) -> Result<FieldNode, TrackerError> {
        self.field_create(name, options)
    }

    fn update_project_field(
        &self,
        field: &str,
        options: &[OptionInput],
    ) -> Result<FieldNode, TrackerError> {
        self.field_update(field, options)
    }

    fn project_items(&self, field: &str) -> Result<Vec<regia_core::ProjectItem>, TrackerError> {
        self.items_of_project(field)
    }

    fn close_issue(&self, issue: &str, reason: CloseReason) -> Result<(), TrackerError> {
        self.close(issue, reason)
    }

    fn reopen_issue(&self, issue: &str) -> Result<(), TrackerError> {
        self.reopen(issue)
    }

    fn add_sub_issue(
        &self,
        parent: &str,
        child: &str,
        replace_parent: bool,
    ) -> Result<(), TrackerError> {
        self.sub_issue(parent, child, replace_parent)
    }

    fn add_blocked_by(&self, issue: &str, blocker: &str) -> Result<(), TrackerError> {
        self.blocked_by(issue, blocker, true)
    }

    fn remove_blocked_by(&self, issue: &str, blocker: &str) -> Result<(), TrackerError> {
        self.blocked_by(issue, blocker, false)
    }

    fn blocker_numbers(&self, number: u64) -> Result<Option<Vec<u64>>, TrackerError> {
        self.blockers_of_issue(number)
    }

    fn sub_issue_count(&self, number: u64) -> Result<Option<u64>, TrackerError> {
        self.sub_issues_of_issue(number)
    }

    fn create_issue(
        &self,
        title: &str,
        body: &str,
        labels: &[String],
    ) -> Result<String, TrackerError> {
        self.issue_create(title, body, labels)
    }

    fn edit_labels(
        &self,
        number: u64,
        add: &str,
        remove: Option<&str>,
    ) -> Result<(), TrackerError> {
        self.issue_edit_labels(number, add, remove)
    }

    fn create_label(&self, name: &str, color: &str, description: &str) -> Result<(), TrackerError> {
        self.label_create(name, color, description)
    }

    fn label_names(&self) -> Result<std::collections::BTreeSet<String>, TrackerError> {
        self.repo_label_names()
    }

    fn edit_body(&self, number: u64, body: &str) -> Result<(), TrackerError> {
        self.issue_edit_body(number, body)
    }

    fn create_private_repo(&self, full: &str, description: &str) -> Result<(), TrackerError> {
        self.repo_create_private(full, description)
    }

    fn add_repo_topic(&self, full: &str, topic: &str) -> Result<(), TrackerError> {
        self.repo_add_topic(full, topic)
    }

    fn issue_url(&self, number: u64) -> Option<String> {
        Some(format!(
            "https://github.com/{}/{}/issues/{number}",
            self.owner, self.repo
        ))
    }
}

#[derive(Deserialize)]
struct CommentsData {
    repository: CommentsRepository,
}

#[derive(Deserialize)]
struct CommentsRepository {
    issue: Option<CommentsIssue>,
}

#[derive(Deserialize)]
struct CommentsIssue {
    comments: CommentPage,
}

#[derive(Deserialize)]
struct CommentPage {
    #[serde(rename = "pageInfo")]
    page_info: PageInfo,
    nodes: Vec<CommentNode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CommentNode {
    database_id: Option<u64>,
    created_at: String,
    url: String,
    body: Option<String>,
}

#[derive(Deserialize)]
struct EditedData {
    repository: EditedRepository,
}

#[derive(Deserialize)]
struct EditedRepository {
    issue: Option<EditedIssue>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EditedIssue {
    last_edited_at: Option<String>,
}

/// The answer of the walk that only reads where the pages end.
#[derive(Deserialize)]
struct EndsData {
    repository: EndsRepository,
}

#[derive(Deserialize)]
struct EndsRepository {
    issues: EndsConnection,
}

#[derive(Deserialize)]
struct EndsConnection {
    #[serde(rename = "pageInfo")]
    page_info: PageInfo,
}

#[derive(Deserialize)]
struct IssuesData {
    repository: IssuesRepository,
}

#[derive(Deserialize)]
struct IssuesRepository {
    issues: IssueConnection,
}

#[derive(Deserialize)]
struct IssueConnection {
    #[serde(rename = "pageInfo")]
    page_info: PageInfo,
    nodes: Vec<IssueNode>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
struct PageInfo {
    #[serde(rename = "hasNextPage")]
    has_next_page: bool,
    #[serde(rename = "endCursor")]
    end_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IssueNode {
    number: u64,
    title: String,
    state: IssueState,
    state_reason: Option<String>,
    body: String,
    url: String,
    updated_at: String,
    created_at: Option<String>,
    closed_at: Option<String>,
    labels: Nodes<LabelNode>,
    parent: Option<NumberNode>,
    sub_issues: CountedList,
    blocked_by: CountedList,
    project_items: Nodes<ProjectItem>,
}

#[derive(Deserialize)]
struct Nodes<T> {
    nodes: Vec<T>,
}

#[derive(Deserialize)]
struct LabelNode {
    name: String,
}

#[derive(Deserialize)]
struct NumberNode {
    number: u64,
}

#[derive(Deserialize)]
struct StateNode {
    number: u64,
    state: IssueState,
}

/// The first page of a list, with how many there are in all.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CountedList {
    total_count: u64,
    nodes: Vec<StateNode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectItem {
    project: ProjectRef,
    field_values: Nodes<FieldValue>,
}

#[derive(Deserialize)]
struct ProjectRef {
    id: String,
}

/// Empty for a value of a field that is not a single select. `name` is the option's.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FieldValue {
    option_id: Option<String>,
    name: Option<String>,
    field: Option<FieldRef>,
}

#[derive(Deserialize)]
struct FieldRef {
    id: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
struct ConnectionData {
    repository: ConnectionRepository,
}

#[derive(Deserialize)]
struct ConnectionRepository {
    issue: ConnectionIssue,
}

/// One issue's `blockedBy` or `subIssues`, a page at a time.
#[derive(Deserialize)]
struct ConnectionIssue {
    #[serde(rename = "blockedBy", alias = "subIssues")]
    connection: PagedConnection,
}

#[derive(Deserialize)]
struct PagedConnection {
    #[serde(rename = "pageInfo")]
    page_info: PageInfo,
    nodes: Vec<StateNode>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tracker that starts no process: the tests give `envelope_through` the launch, and `places` is how
    /// many calls it lets run at once.
    pub(crate) fn tracker(places: usize) -> GhTracker {
        GhTracker {
            gh: Err("no gh in the unit tests".to_owned()),
            work_dir: PathBuf::new(),
            owner: "example".to_owned(),
            repo: "tracker".to_owned(),
            project_id: "P".to_owned(),
            status_field_id: "F".to_owned(),
            calls: limit::Calls::new(places),
            log: timing::CallLog::default(),
            deadline: None,
        }
    }

    /// The same, with this test binary as the `gh`: it does not know `api graphql --input=-`, so a call
    /// that runs it fails at once, as `gh` fails without a network.
    pub(crate) fn tracker_running_this_binary(places: usize) -> GhTracker {
        let this = std::env::current_exe().expect("the test binary");
        GhTracker {
            gh: Pin::at(Program::Gh, &this).map_err(|error| error.to_string()),
            work_dir: regia_exec::neutral_folder(),
            ..tracker(places)
        }
    }

    /// A reply as `gh` gives it: a run that succeeds exits with 0, one that fails with 1.
    pub(crate) fn reply(success: bool, stdout: &str, stderr: &str) -> Reply {
        Reply {
            success,
            code: Some(if success { 0 } else { 1 }),
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.as_bytes().to_vec(),
        }
    }

    /// Difference 3 of #595, for both sides: a run that ends with an exit code is `gh` unavailable, with
    /// stderr, or stdout when stderr is empty. The reads used to give stderr only.
    #[test]
    fn a_failed_run_says_its_stderr_else_its_stdout() {
        let said = |stdout: &str, stderr: &str| match envelope_of(&reply(false, stdout, stderr)) {
            Err(TrackerError::Unavailable(said)) => said,
            other => panic!("not unavailable: {other:?}"),
        };
        assert_eq!(said("out", " err \n"), "gh api graphql: err");
        assert_eq!(said(" out \n", ""), "gh api graphql: out");
        assert_eq!(said("", " \n"), "gh api graphql: ");
        // The failure does not reach the reading of `errors`: whatever stdout holds, the run failed.
        assert!(matches!(
            envelope_of(&reply(false, r#"{"errors":[{"message":"m"}]}"#, "")),
            Err(TrackerError::Unavailable(said)) if said.contains("\"message\":\"m\"")
        ));
    }

    /// A run that succeeds gives the envelope whole, `errors` included, for the caller to classify; one that
    /// does not read is a bad response, for both sides.
    #[test]
    fn the_transport_gives_the_envelope_and_judges_no_errors() {
        let envelope = envelope_of(&reply(
            true,
            r#"{"data":{"x":1},"errors":[{"message":"m"}]}"#,
            "",
        ))
        .unwrap();
        assert_eq!(
            envelope,
            json!({"data": {"x": 1}, "errors": [{"message": "m"}]})
        );
        assert!(matches!(
            envelope_of(&reply(true, "<html>", "")),
            Err(TrackerError::BadResponse(_))
        ));
        assert!(matches!(
            envelope_of(&reply(true, "", "")),
            Err(TrackerError::BadResponse(_))
        ));
    }

    /// Difference 2 and 4 of #595, the reads' side: `errors` is a bad response with the errors as JSON, and
    /// whatever `errors` is but `null` counts: an empty array too.
    #[test]
    fn the_reads_take_errors_as_a_bad_response_with_their_json() {
        let read = |envelope: Value| GhTracker::data_of::<Value>(envelope);
        let errors = json!([{"type": "NOT_FOUND", "message": "Could not resolve"}]);
        let as_json = errors.to_string();
        assert!(matches!(
            read(json!({"data": null, "errors": errors})),
            Err(TrackerError::BadResponse(text)) if text == as_json
        ));
        assert!(
            matches!(read(json!({"data": {}, "errors": []})), Err(TrackerError::BadResponse(text)) if text == "[]")
        );
        assert!(
            matches!(read(json!({"data": {}, "errors": {}})), Err(TrackerError::BadResponse(text)) if text == "{}")
        );
        assert_eq!(
            read(json!({"data": {"x": 1}, "errors": null})).unwrap(),
            json!({"x": 1})
        );
        assert_eq!(read(json!({"data": {"x": 1}})).unwrap(), json!({"x": 1}));
        assert_eq!(read(json!({"errors": null})).unwrap(), Value::Null);
        assert!(matches!(
            GhTracker::data_of::<u64>(json!({"data": "text"})),
            Err(TrackerError::BadResponse(_))
        ));
    }

    /// Difference 1 of #595: a call takes a place among the running ones, as every call to `gh` does, writes
    /// included, because they all go through `envelope_through`. With one place, held here, the call does not
    /// start until it is given back.
    ///
    /// What the test watches is the tracker's log of its calls (#941, as `a_write_waits_for_a_place` does): the call is
    /// `asked` before it waits for a place and `started` once it has one, just before its launch. A call that did not
    /// wait would be `started` a few instructions after `asked`, in its own thread; the test lets that thread run first
    /// while it starts and joins `TURNS` threads of its own, each making a whole call on a tracker with a free place, so
    /// the time it gives grows with the load instead of being 50 ms. Then the call starts only after the place is given
    /// back, by the log's instants. The thread of the call is not a scoped one: a call that never ends fails the test at
    /// `LIVENESS` instead of holding it for ever.
    #[test]
    fn a_call_waits_for_a_place_and_gives_it_back() {
        use std::sync::{Arc, mpsc};
        use std::time::{Duration, Instant};

        /// The whole calls the test makes on a free tracker while the call could run without its place.
        const TURNS: usize = 20;
        /// How long the test waits for the call to be asked, and then to run: only for a call that never does.
        const LIVENESS: Duration = Duration::from_secs(300);

        let held = Arc::new(tracker(1));
        let place = held.calls.start();
        let (started, hear) = mpsc::channel();
        let caller = Arc::clone(&held);
        let call = std::thread::spawn(move || {
            caller.envelope_through("query{x}", &Map::new(), None, |body, limit| {
                assert_eq!(limit, None, "without a deadline, regia-exec's own limit");
                started.send(body).unwrap();
                Ok(reply(true, r#"{"data":null}"#, ""))
            })
        });
        let waiting = || held.log.records().into_iter().next();
        let since = Instant::now();
        while waiting().is_none() {
            assert!(since.elapsed() < LIVENESS, "the call was never asked");
            std::thread::sleep(Duration::from_millis(5));
        }
        let free = tracker(1);
        for _ in 0..TURNS {
            std::thread::scope(|scope| {
                scope
                    .spawn(|| {
                        free.envelope_through("query{x}", &Map::new(), None, |_, _| {
                            Ok(reply(true, r#"{"data":null}"#, ""))
                        })
                    })
                    .join()
                    .expect("a call on a free tracker")
                    .expect("its answer");
            });
        }
        assert_eq!(
            free.log
                .records()
                .iter()
                .filter(|call| call.started.is_some())
                .count(),
            TURNS,
            "the calls with a free place started"
        );
        let asked = waiting().expect("the call was asked");
        assert!(
            asked.started.is_none() && hear.try_recv().is_err(),
            "the call ran without a place: {asked:?}"
        );
        let released = Instant::now();
        drop(place);
        let body = hear
            .recv_timeout(LIVENESS)
            .expect("the call runs once it has a place");
        let began = waiting().and_then(|call| call.started);
        assert!(
            began.is_some_and(|began| began >= released),
            "the call started before its place was given back: {began:?}, given back at {released:?}"
        );
        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap(),
            json!({"query": "query{x}", "variables": {}})
        );
        assert_eq!(call.join().unwrap().unwrap(), json!({"data": null}));
        // The place was given back, even by a call whose launch failed: taking it again would wait for ever otherwise.
        let failed = held.envelope_through("q", &Map::new(), None, |_, _| {
            Err(TrackerError::Unavailable("down".to_owned()))
        });
        assert!(matches!(failed, Err(TrackerError::Unavailable(_))));
        drop(held.calls.start());
    }

    /// #912: a call with a deadline gives `gh` what is left of it, at most sixty seconds; with a second or less left it
    /// does not start, nor when its place does not come before the deadline, and it fails as the tracker unavailable,
    /// with the words of the tick's deadline. Each is in the log of the calls, late or answered.
    #[test]
    fn a_call_with_a_deadline_runs_within_it() {
        use std::time::Duration;

        let tracker = tracker(1);
        let ran = |deadline: Instant| {
            let mut given = None;
            let answer = tracker.envelope_through("q", &Map::new(), Some(deadline), |_, limit| {
                given = limit;
                Ok(reply(true, r#"{"data":null}"#, ""))
            });
            (answer, given)
        };
        let (answer, given) = ran(Instant::now() + Duration::from_secs(30));
        assert!(answer.is_ok());
        let given = given.expect("a limit");
        assert!(given <= Duration::from_secs(30) && given > Duration::from_secs(28));
        let (_, given) = ran(Instant::now() + Duration::from_secs(600));
        assert_eq!(given, Some(DEADLINE_CALL_CAP), "at most sixty seconds");
        let (answer, given) = ran(Instant::now() + Duration::from_millis(900));
        assert!(
            matches!(&answer, Err(TrackerError::Unavailable(said)) if said == DEADLINE_RAN_OUT),
            "{answer:?}"
        );
        assert_eq!(given, None, "gh did not start");
        let held = tracker.calls.start();
        let (answer, given) = ran(Instant::now() + Duration::from_millis(300));
        drop(held);
        assert!(
            matches!(&answer, Err(TrackerError::Unavailable(said)) if said == DEADLINE_RAN_OUT)
        );
        assert_eq!(given, None, "no place before the deadline");
        let outcomes: Vec<CallOutcome> = tracker
            .calls_made()
            .iter()
            .map(|call| call.outcome)
            .collect();
        assert_eq!(
            outcomes,
            [
                CallOutcome::Answered,
                CallOutcome::Answered,
                CallOutcome::Late,
                CallOutcome::Late
            ]
        );
        drop(tracker.calls.start());
    }

    /// `TestTaskListJson.test_la_query_chiede_createdAt_e_closedAt` of the dossier: the list reads both dates.
    #[test]
    fn the_list_asks_for_the_dates_of_creation_and_closing() {
        assert!(ISSUES_QUERY.contains("createdAt closedAt"));
    }

    /// `TestTaskListJson.test_normalize_senza_i_campi_nuovi_non_si_rompe`: a node without the two dates reads,
    /// with none for each.
    #[test]
    fn a_node_without_the_dates_still_reads() {
        let node = json!({
            "number": 8, "title": "open", "state": "OPEN", "stateReason": null, "body": "", "url": "u", "updatedAt": "d",
            "labels": {"nodes": []}, "parent": null,
            "subIssues": {"totalCount": 0, "nodes": []}, "blockedBy": {"totalCount": 0, "nodes": []},
            "projectItems": {"nodes": []},
        });
        let node: IssueNode = serde_json::from_value(node).expect("a node without the dates");
        assert_eq!(
            (node.number, node.created_at, node.closed_at),
            (8, None, None)
        );
    }
}

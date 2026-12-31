//! What `init` reads of GitHub ([`InitReads`]), as the prototype reads it (`tools/inizializza.py` of the dossier):
//! the user and the token's scopes from `gh api -i user`, the repo, the owner's Projects page after page, the repo's
//! labels page after page. And what `init apply` writes ([`InitWrites`]), as the prototype writes it: the repo and
//! the labels with a REST call, `-X POST` and its fields, the Project and its fields with a mutation whose values are
//! in the query, as literals. A REST call names its path and its fields in argv, built from typed values; a GraphQL
//! query goes on stdin, through the adapter's one run of `gh api graphql`, the tracker's (`graphql_through`, #672).
//! Each call is logged before it is made, failed ones too, in the words the prototype logs it with (`_descrivi`): for
//! the query, the form `-f query=…` it would take in argv, cut at 120 characters; a write is described whole as well,
//! for the command line `apply` prints.

use std::collections::BTreeSet;
use std::path::PathBuf;

use regia_core::init::{
    CreatedProject, FieldNode, FieldOption, GhSaid, GhUser, InitError, InitReads, InitWrite,
    InitWrites, OptionInput, ProjectNode, RepoFacts, WriteAnswer,
};
use regia_core::pystr;
use regia_exec::{Args, Pin, Program, RepoSlug, Text};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::{Reply, limit};

/// The owner's Projects, as the prototype asks for them: each with its status field by name, and its fields with
/// their kind, id and name, and a single select's options.
const PROJECTS_QUERY: &str = r#"query($o:String!,$after:String){repositoryOwner(login:$o){
  ... on User{projectsV2(first:50,after:$after){pageInfo{hasNextPage endCursor} nodes{number id title url
    field(name:"Status"){__typename ... on ProjectV2SingleSelectField{id name options{id name color description}}}
    fields(first:50){nodes{__typename ... on ProjectV2FieldCommon{id name} ... on ProjectV2SingleSelectField{options{id name color description}}}}}}}
  ... on Organization{projectsV2(first:50,after:$after){pageInfo{hasNextPage endCursor} nodes{number id title url
    field(name:"Status"){__typename ... on ProjectV2SingleSelectField{id name options{id name color description}}}
    fields(first:50){nodes{__typename ... on ProjectV2FieldCommon{id name} ... on ProjectV2SingleSelectField{options{id name color description}}}}}}}}}"#;

/// The status field a created Project answers with, as the prototype asks for it.
const STATUS_SELECTION: &str = r#"field(name:"Status"){__typename ... on ProjectV2SingleSelectField{id name options{id name color description}}}"#;

/// The labels a page holds; a shorter page is the last.
const LABELS_PAGE: usize = 100;

/// What `gh` says when GitHub has no such thing.
const NOT_FOUND: [&str; 3] = ["HTTP 404", "Not Found", "Could not resolve"];

/// The reads of `init` through the user's `gh`, which holds the token.
pub struct GhInit {
    /// Resolved once, to an absolute path. A gh that cannot be found fails the first call.
    gh: Result<Pin, String>,
    work_dir: PathBuf,
    calls: Vec<String>,
    /// The queries running at once, at most [`limit::MAX_CALLS`], as for the tracker: `init` reads one page
    /// at a time, so a page never waits, but it runs as the tracker's queries do.
    limit: limit::Calls,
}

/// A repo by the name GitHub gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedRepo {
    /// `<owner>/<name>`.
    pub full_name: String,
    pub private: bool,
}

impl Default for GhInit {
    fn default() -> Self {
        Self::new()
    }
}

impl GhInit {
    pub fn new() -> Self {
        Self {
            gh: Pin::resolve(Program::Gh).map_err(|error| error.to_string()),
            work_dir: regia_exec::neutral_folder(),
            calls: Vec::new(),
            limit: limit::Calls::new(limit::MAX_CALLS),
        }
    }

    /// Runs `gh`, logged first as `description`. A failure is read as [`printed`] reads it.
    fn run(&mut self, description: String, args: Args) -> Result<String, InitError> {
        self.calls.push(description);
        let gh = self
            .gh
            .as_ref()
            .map_err(|error| InitError::Unavailable(error.clone()))?;
        let output = gh
            .launch(args, &self.work_dir)
            .run()
            .map_err(|error| InitError::Unavailable(error.to_string()))?;
        printed(Reply::of(output))
    }

    /// `gh api [-i] <path>`, a GET.
    fn get(&mut self, path: &str, include: bool) -> Result<String, InitError> {
        let value = Text::parse(path).map_err(|error| InitError::Unavailable(error.to_string()))?;
        let (args, description) = if include {
            (
                Args::new().word("api").word("-i").value(&value),
                format!("gh api -i {path}"),
            )
        } else {
            (
                Args::new().word("api").value(&value),
                format!("gh api {path}"),
            )
        };
        self.run(description, args)
    }

    /// `gh api repos/<owner>/<repo>`: the repo as GitHub describes it.
    fn repo_object(&mut self, owner: &str, repo: &str) -> Result<Map<String, Value>, InitError> {
        let text = self.get(&format!("repos/{}", slug(owner, repo)?.as_str()), false)?;
        match parse(&text)? {
            Value::Object(object) => Ok(object),
            _ => Err(InitError::Unreadable(
                "the repo is not an object".to_owned(),
            )),
        }
    }

    /// The repo that answers to `owner/repo` now, `None` when GitHub has none, or none this user sees. GitHub follows a
    /// repo that was renamed or given away, so the name it answers with can be another, and another owner's (#697).
    ///
    /// # Errors
    ///
    /// `gh` that does not answer, and an answer that does not say the name or the visibility.
    pub fn repo_named(&mut self, owner: &str, repo: &str) -> Result<Option<NamedRepo>, InitError> {
        let object = match self.repo_object(owner, repo) {
            Err(InitError::Gh {
                not_found: true, ..
            }) => return Ok(None),
            read => read?,
        };
        let full_name = object.get("full_name").and_then(Value::as_str);
        let private = object.get("private").and_then(Value::as_bool);
        let (Some(full_name), Some(private)) = (full_name, private) else {
            return Err(InitError::Unreadable(
                "the repo says no name or no visibility".to_owned(),
            ));
        };
        Ok(Some(NamedRepo {
            full_name: full_name.to_owned(),
            private,
        }))
    }

    /// The owner's Projects, page after page: each page is logged in `calls` first, then asked through the
    /// adapter's one run of `gh api graphql` ([`crate::graphql_through`]), which `launch` makes while the
    /// page holds its place in `limit`. The tests give it a launch that does not start a process.
    fn projects_through(
        owner: &str,
        calls: &mut Vec<String>,
        limit: &limit::Calls,
        mut launch: impl FnMut(String) -> Result<Reply, InitError>,
    ) -> Result<Option<Vec<ProjectNode>>, InitError> {
        let mut nodes = Vec::new();
        let mut after: Option<String> = None;
        loop {
            let mut variables = Map::new();
            variables.insert("o".to_owned(), json!(owner));
            let mut description = format!(
                "gh api graphql -f {} -f o={owner}",
                described(PROJECTS_QUERY)
            );
            if let Some(cursor) = &after {
                variables.insert("after".to_owned(), json!(cursor));
                description.push_str(&format!(" -f after={cursor}"));
            }
            calls.push(description);
            let reply = crate::graphql_through(limit, PROJECTS_QUERY, &variables, &mut launch)?;
            let page = parse(&printed(reply)?)?;
            if let Some(errors) = page.get("errors").filter(|errors| truthy(Some(errors))) {
                let messages: Vec<&str> = errors
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|error| {
                        error
                            .get("message")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                    })
                    .collect();
                return Err(InitError::Gh {
                    said: GhSaid::Text(messages.join("; ")),
                    not_found: false,
                });
            }
            let found = page
                .get("data")
                .and_then(|data| data.get("repositoryOwner"))
                .filter(|found| truthy(Some(found)));
            let Some(found) = found else { return Ok(None) };
            let connection = found
                .get("projectsV2")
                .filter(|connection| truthy(Some(connection)));
            let listed = connection
                .and_then(|connection| connection.get("nodes"))
                .and_then(Value::as_array);
            for node in listed
                .into_iter()
                .flatten()
                .filter(|node| truthy(Some(node)))
            {
                let wire: ProjectWire = serde_json::from_value(node.clone())
                    .map_err(|error| InitError::Unreadable(error.to_string()))?;
                nodes.push(wire.into_node());
            }
            let info = connection.and_then(|connection| connection.get("pageInfo"));
            if !truthy(info.and_then(|info| info.get("hasNextPage"))) {
                return Ok(Some(nodes));
            }
            let cursor = info
                .and_then(|info| info.get("endCursor"))
                .and_then(Value::as_str);
            after = Some(
                cursor
                    .ok_or_else(|| {
                        InitError::Unreadable(
                            "a page of Projects with more and no cursor".to_owned(),
                        )
                    })?
                    .to_owned(),
            );
        }
    }
}

impl InitReads for GhInit {
    fn user(&mut self) -> Result<GhUser, InitError> {
        let text = self.get("user", true)?;
        user_of(&text)
    }

    fn repository(&mut self, owner: &str, repo: &str) -> Result<RepoFacts, InitError> {
        let object = self.repo_object(owner, repo)?;
        let text_of = |value: Option<&Value>| value.and_then(Value::as_str).map(str::to_owned);
        Ok(RepoFacts {
            private: truthy(object.get("private")),
            node_id: text_of(object.get("node_id")),
            owner_node_id: text_of(object.get("owner").and_then(|owner| owner.get("node_id"))),
        })
    }

    fn projects(&mut self, owner: &str) -> Result<Option<Vec<ProjectNode>>, InitError> {
        let (gh, work_dir) = (&self.gh, &self.work_dir);
        Self::projects_through(owner, &mut self.calls, &self.limit, |body| {
            let gh = gh
                .as_ref()
                .map_err(|error| InitError::Unavailable(error.clone()))?;
            crate::graphql_launch(gh, work_dir, body, None)
                .map_err(|error| InitError::Unavailable(error.to_string()))
        })
    }

    fn label_names(&mut self, owner: &str, repo: &str) -> Result<BTreeSet<String>, InitError> {
        let slug = slug(owner, repo)?;
        label_pages(&slug, |path| self.get(path, false), InitError::Unreadable)
    }

    fn calls(&self) -> Vec<String> {
        self.calls.clone()
    }
}

impl GhInit {
    /// `write` as the prototype prints it among the writes of `apply`: the command line of `gh`, its query whole.
    #[must_use]
    pub fn describe(write: &InitWrite) -> String {
        call_of(write).described(false)
    }
}

impl InitWrites for GhInit {
    fn write(&mut self, write: &InitWrite) -> Result<WriteAnswer, InitError> {
        let call = call_of(write);
        let text = match &call {
            WriteCall::Rest { path, fields } => {
                let typed = |text: &str| {
                    Text::parse(text).map_err(|error| InitError::Unavailable(error.to_string()))
                };
                let mut args = Args::new()
                    .word("api")
                    .word("-X")
                    .word("POST")
                    .value(&typed(path)?);
                for field in fields {
                    args = match field {
                        Field::Raw(name, value) => args.word("-f").opt(name, &typed(value)?),
                        Field::Typed(token) => args.word("-F").word(token),
                    };
                }
                self.run(call.described(true), args)?
            }
            WriteCall::Mutation(query) => {
                self.calls.push(call.described(true));
                let (gh, work_dir) = (&self.gh, &self.work_dir);
                let reply = crate::graphql_through(&self.limit, query, &Map::new(), |body| {
                    let gh = gh
                        .as_ref()
                        .map_err(|error| InitError::Unavailable(error.clone()))?;
                    crate::graphql_launch(gh, work_dir, body, None)
                        .map_err(|error| InitError::Unavailable(error.to_string()))
                })?;
                printed(reply)?
            }
        };
        let answer = answer_of(&text)?;
        Ok(match write {
            InitWrite::CreateRepo { .. } => created_repo(&answer),
            InitWrite::CreateProject { .. } => WriteAnswer::Project(created_project(&answer)?),
            _ => WriteAnswer::Done,
        })
    }
}

/// A write as the call that makes it.
enum WriteCall {
    /// `gh api -X POST <path>` and its fields.
    Rest { path: String, fields: Vec<Field> },
    /// `gh api graphql` with this query, its values in it.
    Mutation(String),
}

/// A field of a REST call.
enum Field {
    /// `-f name=value`: the value as text, which `gh` never reads as a file.
    Raw(&'static str, String),
    /// `-F name=value`, a literal of the code: `gh` gives it its JSON type.
    Typed(&'static str),
}

impl WriteCall {
    /// The call as `_descrivi` of the prototype describes it: `gh` and its arguments, joined by a space; the query
    /// with its blanks as one space, and cut at 120 characters when `cut`.
    fn described(&self, cut: bool) -> String {
        match self {
            WriteCall::Rest { path, fields } => {
                let mut out = format!("gh api -X POST {path}");
                for field in fields {
                    match field {
                        Field::Raw(name, value) => out.push_str(&format!(" -f {name}={value}")),
                        Field::Typed(token) => out.push_str(&format!(" -F {token}")),
                    }
                }
                out
            }
            WriteCall::Mutation(query) => format!("gh api graphql -f {}", query_arg(query, cut)),
        }
    }
}

/// The call of `write`, as the prototype makes it.
fn call_of(write: &InitWrite) -> WriteCall {
    match write {
        InitWrite::CreateRepo {
            owner,
            organization,
            name,
        } => WriteCall::Rest {
            path: if *organization {
                format!("orgs/{owner}/repos")
            } else {
                "user/repos".to_owned()
            },
            fields: vec![
                Field::Raw("name", name.clone()),
                Field::Typed("private=true"),
            ],
        },
        InitWrite::CreateLabel {
            owner,
            repo,
            name,
            color,
            description,
        } => WriteCall::Rest {
            path: format!("repos/{owner}/{repo}/labels"),
            fields: vec![
                Field::Raw("name", name.clone()),
                Field::Raw("color", color.clone()),
                Field::Raw("description", description.clone()),
            ],
        },
        InitWrite::CreateProject {
            owner_id,
            title,
            repo_id,
        } => WriteCall::Mutation(format!(
            "mutation{{createProjectV2(input:{{ownerId:{},title:{},repositoryId:{}}}){{projectV2{{id number url {STATUS_SELECTION}}}}}}}",
            literal(owner_id),
            literal(title),
            literal(repo_id)
        )),
        InitWrite::CreateField {
            project_id,
            name,
            options,
        } => WriteCall::Mutation(format!(
            "mutation{{createProjectV2Field(input:{{projectId:{},dataType:SINGLE_SELECT,name:{},singleSelectOptions:[{}]}}){{projectV2Field{{... on ProjectV2SingleSelectField{{id}}}}}}}}",
            literal(project_id),
            literal(name),
            options_literal(options)
        )),
        InitWrite::UpdateField { field_id, options } => WriteCall::Mutation(format!(
            "mutation{{updateProjectV2Field(input:{{fieldId:{},singleSelectOptions:[{}]}}){{projectV2Field{{... on ProjectV2SingleSelectField{{id}}}}}}}}",
            literal(field_id),
            options_literal(options)
        )),
    }
}

/// A string literal of GraphQL, as the prototype writes one: the text in JSON, escapes and all, which GraphQL reads as
/// the same text.
pub(crate) fn literal(text: &str) -> String {
    Value::String(text.to_owned()).to_string()
}

/// The options, each a `ProjectV2SingleSelectFieldOptionInput` literal, joined by commas: its id when it keeps one,
/// its name, its color, its description. The color is an enum's value, outside quotes: only its capital letters and
/// underscores reach the query, and the core gives one of GitHub's colors.
pub(crate) fn options_literal(options: &[OptionInput]) -> String {
    let each: Vec<String> = options
        .iter()
        .map(|option| {
            let id = option
                .id
                .as_deref()
                .filter(|id| !id.is_empty())
                .map_or_else(String::new, |id| format!("id:{},", literal(id)));
            let color: String = option
                .color
                .chars()
                .filter(|c| c.is_ascii_uppercase() || *c == '_')
                .collect();
            format!(
                "{{{id}name:{},color:{color},description:{}}}",
                literal(&option.name),
                literal(&option.description)
            )
        })
        .collect();
    each.join(",")
}

/// The query as an argument the prototype logs: `query=` and its blanks as one space, and when `cut`, past 120
/// characters cut at 117 with `…`.
fn query_arg(query: &str, cut: bool) -> String {
    let words: Vec<&str> = query
        .split(pystr::is_space)
        .filter(|word| !word.is_empty())
        .collect();
    let text = format!("query={}", words.join(" "));
    if cut && text.chars().count() > 120 {
        format!("{}…", text.chars().take(117).collect::<String>())
    } else {
        text
    }
}

/// What a write printed, as the prototype reads it: JSON, or nothing; an answer with `errors` is GitHub's refusal,
/// its messages joined.
fn answer_of(text: &str) -> Result<Value, InitError> {
    if pystr::strip(text).is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    let value = parse(text)?;
    if let Some(errors) = value.get("errors").filter(|errors| truthy(Some(errors))) {
        let messages: Vec<&str> = errors
            .as_array()
            .into_iter()
            .flatten()
            .map(|error| {
                error
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
            })
            .collect();
        return Err(InitError::Gh {
            said: GhSaid::Text(messages.join("; ")),
            not_found: false,
        });
    }
    Ok(value)
}

/// The repo a REST call created: its node, and its owner's.
fn created_repo(answer: &Value) -> WriteAnswer {
    let text_of = |value: Option<&Value>| value.and_then(Value::as_str).map(str::to_owned);
    WriteAnswer::Repo {
        node_id: text_of(answer.get("node_id")),
        owner_node_id: text_of(answer.get("owner").and_then(|owner| owner.get("node_id"))),
    }
}

/// The Project `createProjectV2` answered, with its status field; `None` when the answer holds none.
fn created_project(answer: &Value) -> Result<Option<CreatedProject>, InitError> {
    let node = answer
        .get("data")
        .and_then(|data| data.get("createProjectV2"))
        .and_then(|created| created.get("projectV2"))
        .filter(|node| truthy(Some(node)));
    let Some(node) = node else { return Ok(None) };
    let id = node
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| InitError::Unreadable("the Project created has no id".to_owned()))?;
    let status_field = match node.get("field").filter(|field| truthy(Some(field))) {
        Some(field) => Some(
            serde_json::from_value::<FieldWire>(field.clone())
                .map_err(|error| InitError::Unreadable(error.to_string()))?
                .into_node(),
        ),
        None => None,
    };
    Ok(Some(CreatedProject {
        id: id.to_owned(),
        status_field,
    }))
}

#[derive(Deserialize)]
struct LabelWire {
    name: String,
}

/// The names of the labels of the repo `slug`, page after page, each page asked through `get` by its REST path, a
/// shorter page the last: what `init` reads, and the tracker before a write that names a base label. A page that does
/// not read is `unreadable`, with why.
pub(crate) fn label_pages<E>(
    slug: &RepoSlug,
    mut get: impl FnMut(&str) -> Result<String, E>,
    unreadable: impl Fn(String) -> E,
) -> Result<BTreeSet<String>, E> {
    let mut names = BTreeSet::new();
    let mut page = 1;
    loop {
        let text = get(&format!(
            "repos/{}/labels?per_page={LABELS_PAGE}&page={page}",
            slug.as_str()
        ))?;
        let labels: Vec<LabelWire> =
            serde_json::from_str(&text).map_err(|error| unreadable(error.to_string()))?;
        let count = labels.len();
        names.extend(labels.into_iter().map(|label| label.name));
        if count < LABELS_PAGE {
            return Ok(names);
        }
        page += 1;
    }
}

#[derive(Deserialize)]
struct ProjectWire {
    number: u64,
    id: String,
    title: String,
    url: String,
    #[serde(default)]
    field: Option<FieldWire>,
    #[serde(default)]
    fields: Option<FieldsWire>,
}

#[derive(Deserialize)]
pub(crate) struct FieldsWire {
    #[serde(default)]
    pub(crate) nodes: Vec<Option<FieldWire>>,
}

#[derive(Deserialize)]
pub(crate) struct FieldWire {
    #[serde(rename = "__typename", default)]
    kind: Option<String>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    options: Option<Vec<OptionWire>>,
}

#[derive(Deserialize)]
struct OptionWire {
    id: String,
    name: String,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    description: Option<String>,
}

impl ProjectWire {
    fn into_node(self) -> ProjectNode {
        let fields = self
            .fields
            .map(|fields| {
                fields
                    .nodes
                    .into_iter()
                    .flatten()
                    .map(FieldWire::into_node)
                    .collect()
            })
            .unwrap_or_default();
        ProjectNode {
            number: self.number,
            id: self.id,
            title: self.title,
            url: self.url,
            status_field: self.field.map(FieldWire::into_node),
            fields,
        }
    }
}

impl FieldWire {
    pub(crate) fn into_node(self) -> FieldNode {
        let options = self.options.map(|options| {
            options
                .into_iter()
                .map(|option| FieldOption {
                    id: option.id,
                    name: option.name,
                    color: option.color,
                    description: option.description,
                })
                .collect()
        });
        FieldNode {
            kind: self.kind,
            id: self.id,
            name: self.name,
            options,
        }
    }
}

fn parse(text: &str) -> Result<Value, InitError> {
    serde_json::from_str(text).map_err(|error| InitError::Unreadable(error.to_string()))
}

/// What `gh` printed, for the REST calls and the query alike, or what it said when it failed: its stderr,
/// else its stdout, else only its exit code, and whether that says GitHub has no such thing.
fn printed(reply: Reply) -> Result<String, InitError> {
    if !reply.success {
        let stderr = String::from_utf8_lossy(&reply.stderr);
        let stdout = String::from_utf8_lossy(&reply.stdout);
        let text = [pystr::strip(&stderr), pystr::strip(&stdout)]
            .into_iter()
            .find(|text| !text.is_empty());
        let not_found =
            text.is_some_and(|text| NOT_FOUND.iter().any(|needle| text.contains(needle)));
        let said = text.map_or(GhSaid::Exit(reply.code.unwrap_or(-1)), |text| {
            GhSaid::Text(text.to_owned())
        });
        return Err(InitError::Gh { said, not_found });
    }
    String::from_utf8(reply.stdout).map_err(|error| InitError::Unreadable(error.to_string()))
}

/// `owner/repo` as a typed value: what reaches argv is a name GitHub allows.
fn slug(owner: &str, repo: &str) -> Result<RepoSlug, InitError> {
    RepoSlug::parse(&format!("{owner}/{repo}"))
        .map_err(|error| InitError::Unavailable(format!("not a repo of GitHub: {error}")))
}

/// Whether Python reads `value` as true: not null, false, zero, empty text, an empty list or an empty object.
fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|number| number != 0.0),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(fields)) => !fields.is_empty(),
    }
}

/// The user and the token's scopes from what `gh api -i user` printed: the head, the first blank line, the body.
/// The scopes are `None` when the head does not show them.
fn user_of(text: &str) -> Result<GhUser, InitError> {
    let (head, body) = split_head(text);
    let mut scopes = None;
    for line in pystr::split_lines(head) {
        let (name, value) = line.split_once(':').unwrap_or((line, ""));
        if pystr::strip(name).to_lowercase() == "x-oauth-scopes" {
            scopes = Some(
                value
                    .split(',')
                    .map(pystr::strip)
                    .filter(|scope| !scope.is_empty())
                    .map(str::to_owned)
                    .collect(),
            );
        }
    }
    let login = parse(body)?
        .get("login")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let login =
        login.ok_or_else(|| InitError::Unreadable("the answer names no login".to_owned()))?;
    Ok(GhUser { login, scopes })
}

/// The head and the body of a response printed with `-i`, split at the first blank line, `\r\n` or `\n`; all body
/// when there is none.
fn split_head(text: &str) -> (&str, &str) {
    let bytes = text.as_bytes();
    for start in 0..bytes.len() {
        let mut at = start;
        if bytes[at] == b'\r' {
            at += 1;
        }
        if bytes.get(at) != Some(&b'\n') {
            continue;
        }
        at += 1;
        if bytes.get(at) == Some(&b'\r') {
            at += 1;
        }
        if bytes.get(at) == Some(&b'\n') {
            return (&text[..start], &text[at + 1..]);
        }
    }
    ("", text)
}

/// The query as the prototype logs it: its blanks as one space, and past 120 characters cut at 117 with `…`.
fn described(query: &str) -> String {
    query_arg(query, true)
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::tests::reply;

    /// A page of the owner's Projects with the one numbered `number`: the last when `next` is none, else one
    /// with `next` as its cursor.
    fn page(number: u64, next: Option<&str>) -> String {
        let project =
            json!({"number": number, "id": format!("P{number}"), "title": "Fixture", "url": "u"});
        let info = json!({"hasNextPage": next.is_some(), "endCursor": next});
        json!({"data": {"repositoryOwner": {"projectsV2": {"pageInfo": info, "nodes": [project]}}}})
            .to_string()
    }

    /// The Project of [`page`].
    fn project(number: u64) -> ProjectNode {
        ProjectNode {
            number,
            id: format!("P{number}"),
            title: "Fixture".to_owned(),
            url: "u".to_owned(),
            ..ProjectNode::default()
        }
    }

    /// #672: a page of the owner's Projects takes a place among the running calls, as the tracker's reads
    /// and writes do, because it goes through the adapter's one run of `gh api graphql`. With one place, no
    /// second one can be taken while the launch of `gh` runs, and it can once the read is over. Nothing here
    /// waits on a clock or on a thread: that a call which finds no place waits for one is `limit`'s test.
    #[test]
    fn a_page_of_projects_holds_a_place_while_gh_runs_and_gives_it_back() {
        let limit = limit::Calls::new(1);
        let free = || limit.start_until(Instant::now()).is_some();
        let mut calls = Vec::new();
        let read = GhInit::projects_through("example", &mut calls, &limit, |body| {
            assert!(!free(), "the read ran without a place");
            let request = json!({"query": PROJECTS_QUERY, "variables": {"o": "example"}});
            assert_eq!(serde_json::from_str::<Value>(&body).unwrap(), request);
            Ok(reply(true, &page(1, None), ""))
        });
        assert_eq!(read, Ok(Some(vec![project(1)])));
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert!(free(), "the read kept its place");
        // The place is given back by a read whose launch failed too.
        let down = || InitError::Unavailable("down".to_owned());
        let failed = GhInit::projects_through("example", &mut calls, &limit, |_| Err(down()));
        assert_eq!(failed, Err(down()));
        assert!(free(), "the failed read kept its place");
    }

    /// A page after the first names its cursor, in the request and in the log as the prototype logs it, and
    /// the Projects of every page are read in order. No recorded case reads a second page: the fake `gh`
    /// answers the owner's Projects with one.
    #[test]
    fn a_page_after_the_first_names_its_cursor() {
        let limit = limit::Calls::new(1);
        let mut calls = Vec::new();
        let mut variables = Vec::new();
        let mut pages = [page(1, Some("cursor-1")), page(2, None)].into_iter();
        let read = GhInit::projects_through("example", &mut calls, &limit, |body| {
            let body: Value = serde_json::from_str(&body).unwrap();
            variables.push(body["variables"].clone());
            Ok(reply(true, &pages.next().expect("two pages"), ""))
        });
        assert_eq!(read, Ok(Some(vec![project(1), project(2)])));
        let second = json!({"o": "example", "after": "cursor-1"});
        assert_eq!(variables, [json!({"o": "example"}), second]);
        let query = described(PROJECTS_QUERY);
        let first = format!("gh api graphql -f {query} -f o=example");
        assert_eq!(calls, [first.clone(), format!("{first} -f after=cursor-1")]);
    }

    /// A run that fails says its stderr, else its stdout, stripped as Python strips them, else only its exit
    /// code, and whether what it says is a thing GitHub does not have: for the REST calls and the query alike.
    #[test]
    fn a_failed_run_says_its_stderr_else_its_stdout_else_its_exit_code() {
        let failed = |stdout: &str, stderr: &str, code| {
            let run = reply(false, stdout, stderr);
            printed(Reply { code, ..run })
        };
        let gh = |said, not_found| Err(InitError::Gh { said, not_found });
        let text = |said: &str| GhSaid::Text(said.to_owned());
        let refused = failed("out", " gh: Bad credentials (HTTP 401)\n", Some(1));
        assert_eq!(refused, gh(text("gh: Bad credentials (HTTP 401)"), false));
        let missing = failed(" gh: HTTP 404: Not Found \n", "", Some(1));
        assert_eq!(missing, gh(text("gh: HTTP 404: Not Found"), true));
        assert_eq!(failed("", " \n", Some(4)), gh(GhSaid::Exit(4), false));
        assert_eq!(
            failed("", "", None),
            gh(GhSaid::Exit(-1), false),
            "a run a signal ended"
        );
        assert_eq!(printed(reply(true, "{}", "a warning")), Ok("{}".to_owned()));
        let unreadable = printed(Reply {
            stdout: vec![0xff],
            ..reply(true, "", "")
        });
        assert!(
            matches!(unreadable, Err(InitError::Unreadable(_))),
            "{unreadable:?}"
        );
    }

    #[test]
    fn the_query_is_logged_as_the_prototype_logs_it() {
        let expected = "query=query($o:String!,$after:String){repositoryOwner(login:$o){ ... on User{projectsV2(first:50,after:$after){pageIn…";
        assert_eq!(described(PROJECTS_QUERY), expected);
        assert_eq!(described(" a\n\t b "), "query=a b");
    }

    fn fresh(name: &str, color: &str) -> OptionInput {
        OptionInput {
            id: None,
            name: name.into(),
            color: color.into(),
            description: String::new(),
        }
    }

    /// The command lines of the writes, whole and as the calls log them, in the form the prototype's own functions
    /// print them (`esegui_scritture` with `Scrittore(a_secco=True)`, and `_descrivi`), on values made up for the test;
    /// the prototype's own values, byte for byte, are the recorded case `init-apply-dry-run`.
    #[test]
    fn the_writes_are_described_as_the_prototype_describes_them() {
        let repo = |owner: &str, organization| InitWrite::CreateRepo {
            owner: owner.into(),
            organization,
            name: "tracker".into(),
        };
        assert_eq!(
            GhInit::describe(&repo("example", false)),
            "gh api -X POST user/repos -f name=tracker -F private=true"
        );
        assert_eq!(
            GhInit::describe(&repo("acme", true)),
            "gh api -X POST orgs/acme/repos -f name=tracker -F private=true"
        );
        let label = InitWrite::CreateLabel {
            owner: "example".into(),
            repo: "tracker".into(),
            name: "kept:aside".into(),
            color: "fbca04".into(),
            description: "Out of the queue: the reason's in a comment".into(),
        };
        let line = "gh api -X POST repos/example/tracker/labels -f name=kept:aside -f color=fbca04 -f description=Out of the queue: the reason's in a comment";
        assert_eq!(GhInit::describe(&label), line);
        assert_eq!(
            call_of(&label).described(true),
            line,
            "a REST call is never cut"
        );

        let project = InitWrite::CreateProject {
            owner_id: "<owner's node_id>".into(),
            title: "Fixture".into(),
            repo_id: "<repo's node_id>".into(),
        };
        assert_eq!(
            GhInit::describe(&project),
            r#"gh api graphql -f query=mutation{createProjectV2(input:{ownerId:"<owner's node_id>",title:"Fixture",repositoryId:"<repo's node_id>"}){projectV2{id number url field(name:"Status"){__typename ... on ProjectV2SingleSelectField{id name options{id name color description}}}}}}"#
        );
        let mut options = vec![
            OptionInput {
                id: Some("<id of Todo>".into()),
                ..fresh("Inbox", "GRAY")
            },
            OptionInput {
                id: Some("<id of In Progress>".into()),
                ..fresh("Proposed", "YELLOW")
            },
            OptionInput {
                id: Some("<id of Done>".into()),
                ..fresh("Approved", "BLUE")
            },
        ];
        options.extend([
            fresh("In progress", "ORANGE"),
            fresh("Waiting", "PURPLE"),
            fresh("Done", "GREEN"),
            fresh("Dropped", "RED"),
        ]);
        let update = InitWrite::UpdateField {
            field_id: "<id of the new Status field>".into(),
            options: options.clone(),
        };
        assert_eq!(
            GhInit::describe(&update),
            r#"gh api graphql -f query=mutation{updateProjectV2Field(input:{fieldId:"<id of the new Status field>",singleSelectOptions:[{id:"<id of Todo>",name:"Inbox",color:GRAY,description:""},{id:"<id of In Progress>",name:"Proposed",color:YELLOW,description:""},{id:"<id of Done>",name:"Approved",color:BLUE,description:""},{name:"In progress",color:ORANGE,description:""},{name:"Waiting",color:PURPLE,description:""},{name:"Done",color:GREEN,description:""},{name:"Dropped",color:RED,description:""}]}){projectV2Field{... on ProjectV2SingleSelectField{id}}}}"#
        );
        for option in &mut options {
            option.id = None;
        }
        let status = InitWrite::CreateField {
            project_id: "PROJECT_X".into(),
            name: "Status".into(),
            options,
        };
        assert_eq!(
            GhInit::describe(&status),
            r#"gh api graphql -f query=mutation{createProjectV2Field(input:{projectId:"PROJECT_X",dataType:SINGLE_SELECT,name:"Status",singleSelectOptions:[{name:"Inbox",color:GRAY,description:""},{name:"Proposed",color:YELLOW,description:""},{name:"Approved",color:BLUE,description:""},{name:"In progress",color:ORANGE,description:""},{name:"Waiting",color:PURPLE,description:""},{name:"Done",color:GREEN,description:""},{name:"Dropped",color:RED,description:""}]}){projectV2Field{... on ProjectV2SingleSelectField{id}}}}"#
        );
        let field = InitWrite::CreateField {
            project_id: "PROJECT_X".into(),
            name: "Area".into(),
            options: vec![fresh("alpha", "BLUE"), fresh("beta", "GREEN")],
        };
        assert_eq!(
            GhInit::describe(&field),
            r#"gh api graphql -f query=mutation{createProjectV2Field(input:{projectId:"PROJECT_X",dataType:SINGLE_SELECT,name:"Area",singleSelectOptions:[{name:"alpha",color:BLUE,description:""},{name:"beta",color:GREEN,description:""}]}){projectV2Field{... on ProjectV2SingleSelectField{id}}}}"#
        );

        // A title with a quote, a backslash, two blanks and a line break: in the query as JSON writes it; in the line,
        // its blanks as one, and among the calls cut at 120 characters.
        let odd = InitWrite::CreateProject {
            owner_id: "U_1".into(),
            title: "Ti\"tle\\ two  spaces\nend".into(),
            repo_id: "R_1".into(),
        };
        let WriteCall::Mutation(query) = call_of(&odd) else {
            panic!("a mutation")
        };
        assert!(
            query.contains(r#"title:"Ti\"tle\\ two  spaces\nend""#),
            "{query}"
        );
        assert_eq!(
            GhInit::describe(&odd),
            r#"gh api graphql -f query=mutation{createProjectV2(input:{ownerId:"U_1",title:"Ti\"tle\\ two spaces\nend",repositoryId:"R_1"}){projectV2{id number url field(name:"Status"){__typename ... on ProjectV2SingleSelectField{id name options{id name color description}}}}}}"#
        );
        assert_eq!(
            call_of(&odd).described(true),
            r#"gh api graphql -f query=mutation{createProjectV2(input:{ownerId:"U_1",title:"Ti\"tle\\ two spaces\nend",repositoryId:"R_1"}){projectV2{…"#
        );
    }

    /// `test_letterale_graphql` of the prototype, and its `_opzione_gql` on a line break, a backslash, a control
    /// character and a letter beyond ASCII; a color is only capitals, whatever reaches it.
    #[test]
    fn an_option_is_a_literal_as_the_prototype_writes_it() {
        let quoted = OptionInput {
            id: Some("a".into()),
            ..fresh("Di \"prova\"", "GRAY")
        };
        assert_eq!(
            options_literal(&[quoted]),
            r#"{id:"a",name:"Di \"prova\"",color:GRAY,description:""}"#
        );
        let odd = OptionInput {
            description: "x\ty".into(),
            ..fresh("a\nb\\c\u{1}é", "PINK")
        };
        assert_eq!(
            options_literal(&[odd]),
            r#"{name:"a\nb\\c\u0001é",color:PINK,description:"x\ty"}"#
        );
        let hostile = fresh("n", "RED}){x");
        assert_eq!(
            options_literal(&[hostile, fresh("m", "BLUE")]),
            r#"{name:"n",color:RED,description:""},{name:"m",color:BLUE,description:""}"#
        );
    }

    /// A write's answer, as `Scrittore.scrivi` reads it: nothing is an empty answer; `errors` is a refusal, its
    /// messages joined; the repo's nodes; the Project and its status field, or none.
    #[test]
    fn a_write_s_answer_reads_as_the_prototype_reads_it() {
        assert_eq!(answer_of(" \n"), Ok(json!({})));
        let refused = answer_of(r#"{"data":null,"errors":[{"message":"a"},{"message":"b"}]}"#);
        assert_eq!(
            refused,
            Err(InitError::Gh {
                said: GhSaid::Text("a; b".into()),
                not_found: false
            })
        );
        assert!(matches!(
            answer_of("not json"),
            Err(InitError::Unreadable(_))
        ));
        assert_eq!(
            created_repo(&json!({"node_id": "R_1", "owner": {"node_id": "U_1"}})),
            WriteAnswer::Repo {
                node_id: Some("R_1".into()),
                owner_node_id: Some("U_1".into())
            }
        );
        assert_eq!(
            created_repo(&json!({})),
            WriteAnswer::Repo {
                node_id: None,
                owner_node_id: None
            }
        );
        let options = json!([{"id": "o1", "name": "Todo", "color": "GRAY", "description": ""}]);
        let answer = json!({"data": {"createProjectV2": {"projectV2": {"id": "PVT_1", "number": 3, "url": "u",
            "field": {"__typename": "ProjectV2SingleSelectField", "id": "F_1", "name": "Status", "options": options}}}}});
        let created = created_project(&answer).unwrap().unwrap();
        assert_eq!(created.id, "PVT_1");
        let field = created.status_field.unwrap();
        assert_eq!(field.id.as_deref(), Some("F_1"));
        assert_eq!(
            field.options.unwrap(),
            [FieldOption {
                id: "o1".into(),
                name: "Todo".into(),
                color: Some("GRAY".into()),
                description: Some(String::new())
            }]
        );
        let without =
            json!({"data": {"createProjectV2": {"projectV2": {"id": "PVT_1", "field": null}}}});
        assert_eq!(
            created_project(&without).unwrap().unwrap().status_field,
            None
        );
        let none = json!({"data": {"createProjectV2": {"projectV2": null}}});
        assert_eq!(created_project(&none), Ok(None));
    }

    #[test]
    fn the_scopes_come_from_the_head_and_the_login_from_the_body() {
        let user = user_of("HTTP/2.0 200 OK\r\nContent-Type: application/json\r\nx-oauth-scopes: gist,  repo ,project,\r\n\r\n{\"login\":\"me\"}").unwrap();
        assert_eq!(
            user,
            GhUser {
                login: "me".into(),
                scopes: Some(["gist", "project", "repo"].map(str::to_owned).into())
            }
        );
        let hidden =
            user_of("HTTP/2.0 200 OK\nContent-Type: application/json\n\n{\"login\":\"me\"}")
                .unwrap();
        assert_eq!(hidden.scopes, None, "a head without them");
        let empty = user_of("HTTP/2.0 200 OK\nX-Oauth-Scopes: \n\n{\"login\":\"me\"}").unwrap();
        assert_eq!(empty.scopes, Some(BTreeSet::new()), "shown, and none");
        assert_eq!(
            user_of("{\"login\":\"me\"}").unwrap().scopes,
            None,
            "no head"
        );
        assert!(matches!(
            user_of("HTTP/2.0 200 OK\n\nnot json"),
            Err(InitError::Unreadable(_))
        ));
        assert!(matches!(
            user_of("HTTP/2.0 200 OK\n\n{\"name\":\"x\"}"),
            Err(InitError::Unreadable(_))
        ));
    }

    #[test]
    fn the_head_ends_at_the_first_blank_line() {
        assert_eq!(split_head("a\r\n\r\nb\n\nc"), ("a", "b\n\nc"));
        assert_eq!(split_head("a\n\r\nb"), ("a", "b"));
        assert_eq!(split_head("a\r\rb"), ("", "a\r\rb"));
    }

    #[test]
    fn truth_is_python_s() {
        for value in [
            json!(null),
            json!(false),
            json!(0),
            json!(0.0),
            json!(""),
            json!([]),
            json!({}),
        ] {
            assert!(!truthy(Some(&value)), "{value}");
        }
        for value in [
            json!(true),
            json!(1),
            json!("x"),
            json!([0]),
            json!({"a": null}),
        ] {
            assert!(truthy(Some(&value)), "{value}");
        }
        assert!(!truthy(None));
    }
}

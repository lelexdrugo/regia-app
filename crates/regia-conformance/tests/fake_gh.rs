//! What the fake `gh` refuses (#559, #435/V4 and #439/D2): a query that does not read the connections as
//! the prototype does. The queries are the product's own, read from its source, so the test cannot drift from
//! them; a mutated copy stands for the wrong query a later slice could write.

use std::fs;
use std::path::Path;

use regia_conformance::{
    Case, IssuesList, bin_dir, check_connections, issues_list, log_var, node_type, project_query,
    responses_var, schema, workspace_root,
};
use serde_json::{Value, json};

const FAKE_GH: &str = env!("CARGO_BIN_EXE_fake-gh");

/// A query of the product, read from its source in `crates/regia-github/src/<file>`, as it sends it: the constant
/// `name`, a raw string or a plain one, on the line of its name or on the next, with the filter of the open issues
/// for `{STATES}` and a field's name for `{FIELD}`.
fn product_query(file: &str, name: &str) -> String {
    let path = workspace_root().join("crates/regia-github/src").join(file);
    let source = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
    let head = format!("const {name}: &str =");
    let at = source
        .find(&head)
        .unwrap_or_else(|| panic!("no {name} in {file}"))
        + head.len();
    let rest = source[at..].trim_start();
    let text = if let Some(raw) = rest.strip_prefix("r#\"") {
        &raw[..raw.find("\"#;").expect("the end of a raw string")]
    } else {
        let plain = rest.strip_prefix('"').expect("a string");
        &plain[..plain.find("\";").expect("the end of a string")]
    };
    text.replace("{STATES}", "states:[OPEN],")
        .replace("{FIELD}", "\"Name\"")
}

/// The product's list-of-issues query, with the filter of the open ones, as `regia-github` sends it.
fn issues_query() -> String {
    product_query("lib.rs", "ISSUES_QUERY")
}

/// The wrong queries: each is the product's with one change, and the word the fake's reason must have.
fn mutations(query: &str) -> Vec<(&'static str, String, &'static str)> {
    let swap = |from: &str, to: &str| {
        assert!(
            query.contains(from),
            "the product's query no longer has {from}"
        );
        query.replacen(from, to, 1)
    };
    vec![
        (
            "one item of the Project instead of five",
            swap("projectItems(first:5)", "projectItems(first:1)"),
            "projectItems",
        ),
        (
            "six items instead of five",
            swap("projectItems(first:5)", "projectItems(first:6)"),
            "projectItems",
        ),
        (
            "ten issues' labels",
            swap("labels(first:20)", "labels(first:10)"),
            "labels",
        ),
        (
            "fewer sub-issues",
            swap("subIssues(first:50)", "subIssues(first:10)"),
            "subIssues",
        ),
        (
            "blockers neither as the prototype reads them nor as the product's page",
            swap("blockedBy(first:20)", "blockedBy(first:50)"),
            "blockedBy",
        ),
        (
            "fewer field values",
            swap("fieldValues(first:50)", "fieldValues(first:5)"),
            "fieldValues",
        ),
        (
            "a page of fewer issues",
            swap("issues(first:100,", "issues(first:50,"),
            "issues",
        ),
        (
            "the cursor dropped",
            swap("first:100,after:$after,", "first:100,"),
            "issues",
        ),
        (
            "another cursor",
            swap("after:$after", "after:$cursor"),
            "issues",
        ),
        (
            "no word on the next page",
            swap("pageInfo{hasNextPage endCursor}", "pageInfo{endCursor}"),
            "pageInfo",
        ),
        (
            "a fragment on another type",
            swap(
                "... on ProjectV2ItemFieldSingleSelectValue",
                "... on ProjectV2ItemFieldTextValue",
            ),
            "ProjectV2ItemFieldTextValue",
        ),
        (
            "labels without a pagination",
            swap("labels(first:20)", "labels"),
            "labels",
        ),
        (
            "blockers without a pagination",
            swap("blockedBy(first:20)", "blockedBy"),
            "blockedBy",
        ),
        (
            "the owner and the repo swapped",
            swap(
                "repository(owner:$o,name:$r)",
                "repository(owner:$r,name:$o)",
            ),
            "repository",
        ),
        (
            "a page asked backwards",
            swap("issues(first:100,", "issues(before:$after,first:100,"),
            "issues",
        ),
        (
            "a connection the prototype never reads",
            swap(
                "parent{number}",
                "parent{number} assignees(first:5){nodes{id}}",
            ),
            "assignees",
        ),
    ]
}

#[test]
fn a_query_that_does_not_read_the_connections_as_the_prototype_does_is_refused() {
    let query = issues_query();
    assert_eq!(
        check_connections(&query),
        Ok(()),
        "the product's own query is refused"
    );
    for (what, wrong, word) in mutations(&query) {
        let refusal = check_connections(&wrong)
            .err()
            .unwrap_or_else(|| panic!("passed: {what}"));
        assert!(
            refusal.contains(word),
            "{what}: the reason does not say {word}: {refusal}"
        );
    }
}

/// An object read with nothing selected in it is an error on the real API; the fake used to copy the whole
/// fixture value (D14). A scalar, and a list of scalars, need no selection.
#[test]
fn an_object_with_no_selection_is_refused_and_a_scalar_is_not() {
    let page = json!({"labels": {"nodes": [{"name": "a"}]}, "title": "t", "names": ["a", "b"]});
    let refusal = project_query("{labels}", &page).expect_err("an object with nothing selected");
    assert!(refusal.contains("labels"), "{refusal}");
    assert_eq!(
        project_query("{labels{nodes{name}} title names}", &page).unwrap(),
        page
    );
}

/// The fake itself, started as the product starts it: the request on stdin. The same fixture answers the
/// product's query and refuses the mutated ones, so a fixture richer than the query cannot hide the change.
#[test]
fn the_fake_gh_answers_the_products_query_and_refuses_the_wrong_ones() {
    let case = Case::named("core");
    let dir = bin_dir().join("conformance-state").join("fake-gh-shape");
    fs::create_dir_all(&dir).unwrap();
    let ask = |query: &str| {
        let body =
            json!({"query": query, "variables": {"o": "example", "r": "tracker"}}).to_string();
        regia_exec::harness::launch(
            Path::new(FAKE_GH),
            &[
                "api".to_owned(),
                "graphql".to_owned(),
                "--input=-".to_owned(),
            ],
            &dir,
        )
        .env(&responses_var(), case.responses_path())
        .stdin(body)
        .run()
        .expect("the fake runs")
    };
    let query = issues_query();
    let answered = ask(&query);
    assert!(
        answered.status.success(),
        "{}",
        String::from_utf8_lossy(&answered.stderr)
    );
    let page: Value = serde_json::from_slice(&answered.stdout).unwrap();
    assert!(
        page["data"]["repository"]["issues"]["nodes"]
            .as_array()
            .is_some_and(|nodes| !nodes.is_empty())
    );
    for (what, wrong, word) in mutations(&query) {
        let refused = ask(&wrong);
        assert!(!refused.status.success(), "the fake answered: {what}");
        let message = String::from_utf8_lossy(&refused.stderr);
        assert!(message.contains(word), "{what}: {message}");
    }
}

/// The product's walk of the cursors (`ENDS_QUERY`, #572: where a page ends and the labels of its issues), answered with the
/// fixture's pages and logged as a kind of its own, `issues-walk <page>`, so that a test counts it apart
/// from the full pages (#559/V19); and the log of calls made at once keeps one line to a call, whole
/// (the lines came out mixed when `append` wrote the text and the newline in two writes).
#[test]
fn the_walk_of_the_cursors_is_logged_apart_and_calls_at_once_do_not_mix_their_lines() {
    let source = fs::read_to_string(workspace_root().join("crates/regia-github/src/lib.rs"))
        .unwrap()
        .replace("\r\n", "\n");
    let start = source
        .find("const ENDS_QUERY: &str = r#\"")
        .expect("the walk's query")
        + "const ENDS_QUERY: &str = r#\"".len();
    let walk = source[start..start + source[start..].find("\"#;").expect("its end")]
        .replace("{STATES}", "states:[OPEN],");
    let case = Case::named("core");
    let dir = bin_dir().join("conformance-state").join("fake-gh-walk");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let log = dir.join("log");
    let ask = |query: String| {
        let body =
            json!({"query": query, "variables": {"o": "example", "r": "tracker"}}).to_string();
        regia_exec::harness::launch(
            Path::new(FAKE_GH),
            &[
                "api".to_owned(),
                "graphql".to_owned(),
                "--input=-".to_owned(),
            ],
            &dir,
        )
        .env(&responses_var(), case.responses_path())
        .env(&log_var(), &log)
        .stdin(body)
        .run()
        .expect("the fake runs")
    };
    let answered = ask(walk.clone());
    assert!(
        answered.status.success(),
        "{}",
        String::from_utf8_lossy(&answered.stderr)
    );
    let page: Value = serde_json::from_slice(&answered.stdout).unwrap();
    assert!(page["data"]["repository"]["issues"]["pageInfo"]["hasNextPage"].is_boolean());
    let walked = &page["data"]["repository"]["issues"]["nodes"][0];
    let mut fields: Vec<&String> = walked.as_object().expect("an issue").keys().collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        ["labels", "number", "updatedAt"],
        "the walk answers no more of an issue than it asks for"
    );
    // Twelve calls at once, the walk and the full page alternating.
    let full = issues_query();
    std::thread::scope(|scope| {
        for k in 0..12 {
            let query = if k % 2 == 0 {
                walk.clone()
            } else {
                full.clone()
            };
            let ask = &ask;
            scope.spawn(move || assert!(ask(query).status.success()));
        }
    });
    let lines: Vec<String> = fs::read_to_string(&log)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(lines.len(), 13, "{lines:?}");
    assert_eq!(
        lines.iter().filter(|line| *line == "issues-walk 0").count(),
        7,
        "{lines:?}"
    );
    assert_eq!(
        lines.iter().filter(|line| *line == "issues 0").count(),
        6,
        "{lines:?}"
    );
}

/// A fixture that lists the repo's labels: the fake answers their paged read, a hundred to a page, with the ones the run
/// created after them; and it refuses, as `gh` does, a write that names a label the repo does not have, with no line in
/// the writes log, whether the label is added to a new issue, added to one or taken off one.
#[test]
fn a_fixture_with_the_repo_s_labels_answers_them_and_refuses_a_label_the_repo_has_not() {
    let dir = bin_dir().join("conformance-state").join("fake-gh-labels");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let mut names: Vec<String> = (0..120).map(|n| format!("label-{n:03}")).collect();
    names.push("maturity:draft".to_owned());
    let responses = dir.join("responses.json");
    let fixture =
        json!({"labels": names, "cli": {"issue create": "https://tracker.invalid/issues/9\n"}});
    fs::write(&responses, fixture.to_string()).unwrap();
    let writes = dir.join("writes.jsonl");
    let gh = |args: &[&str], stdin: Option<&str>| {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        let mut launch = regia_exec::harness::launch(Path::new(FAKE_GH), &args, &dir)
            .env(&responses_var(), &responses)
            .env(&log_var(), dir.join("calls.log"))
            .env(&regia_conformance::writes_var(), &writes);
        if let Some(stdin) = stdin {
            launch = launch.stdin(stdin.to_owned());
        }
        launch.run().expect("the fake runs")
    };
    let page = |n: u32| -> Vec<String> {
        let output = gh(
            &[
                "api",
                &format!("repos/example/tracker/labels?per_page=100&page={n}"),
            ],
            None,
        );
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let labels: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
        labels
            .iter()
            .map(|label| label["name"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(page(1).len(), 100);
    assert_eq!(page(2).last().map(String::as_str), Some("maturity:draft"));
    let created = gh(
        &[
            "label",
            "create",
            "project:new",
            "--repo",
            "example/tracker",
            "--force",
        ],
        None,
    );
    assert!(created.status.success());
    assert_eq!(page(2).last().map(String::as_str), Some("project:new"));
    let new = |label: &str| {
        gh(
            &[
                "issue",
                "create",
                "--repo=example/tracker",
                "--title=t",
                "--body-file=-",
                "--label=project:new",
                &format!("--label={label}"),
            ],
            Some("a body"),
        )
    };
    assert!(new("maturity:draft").status.success());
    assert!(
        new("MATURITY:DRAFT").status.success(),
        "a label's name has no case for gh"
    );
    let before = fs::read_to_string(&writes).unwrap().lines().count();
    let refused = new("maturity:ready");
    assert_eq!(refused.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("'maturity:ready' not found"));
    for (flag, label) in [
        ("--add-label", "maturity:ready"),
        ("--remove-label", "maturity:ready"),
    ] {
        let refused = gh(
            &[
                "issue",
                "edit",
                "3",
                "--repo",
                "example/tracker",
                flag,
                label,
            ],
            None,
        );
        assert_eq!(refused.status.code(), Some(1), "{flag}");
    }
    assert_eq!(
        fs::read_to_string(&writes).unwrap().lines().count(),
        before,
        "a refused write is no write"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// The reads of the product, each read from its source, and the prototype's forms of the same reads where they
/// differ (written here as `tools/` has them): each passes the checks of the fake, the types of GitHub's schema
/// included, so the check refuses no read of either side (#655, Acceptance 3).
fn every_read() -> Vec<(String, String)> {
    let mut reads: Vec<(String, String)> = [
        ("lib.rs", "ISSUES_QUERY"),
        ("lib.rs", "PAGE_QUERY"),
        ("lib.rs", "ISSUE_QUERY"),
        ("lib.rs", "ENDS_QUERY"),
        ("lib.rs", "BLOCKERS_QUERY"),
        ("lib.rs", "COMMENTS_QUERY"),
        ("lib.rs", "EDITED_QUERY"),
        ("lib.rs", "SUB_ISSUES_QUERY"),
        ("checks.rs", "RECENT_COMMENTS_QUERY"),
        ("checks.rs", "CLOSED_QUERY"),
        ("checks.rs", "RECENT_OF_LABEL_QUERY"),
        ("field.rs", "FIELDS_QUERY"),
        ("field.rs", "ITEMS_QUERY"),
        ("history.rs", "HISTORIES_QUERY"),
        ("init.rs", "PROJECTS_QUERY"),
        ("write.rs", "ISSUE_NODE_QUERY"),
        ("write.rs", "PROJECT_ITEMS_QUERY"),
        ("write.rs", "SUB_ISSUE_COUNT_QUERY"),
    ]
    .iter()
    .map(|(file, name)| ((*name).to_owned(), product_query(file, name)))
    .collect();
    let prototype = [
        (
            "the prototype's list, by the names of the fields",
            r#"query($o:String!,$r:String!,$after:String){repository(owner:$o,name:$r){
  issues(first:100,after:$after,states:[OPEN],orderBy:{field:CREATED_AT,direction:ASC}){
    pageInfo{hasNextPage endCursor}
    nodes{number title state stateReason body url updatedAt createdAt closedAt
      labels(first:20){nodes{name}}
      parent{number}
      subIssues(first:50){totalCount nodes{number state}}
      blockedBy(first:20){totalCount nodes{number state}}
      projectItems(first:5){nodes{project{id} fieldValueByName(name:"Status"){... on ProjectV2ItemFieldSingleSelectValue{name}}
        campoProgetto:fieldValueByName(name:"Progetto"){... on ProjectV2ItemFieldSingleSelectValue{name}}}}
    }}}}"#,
        ),
        (
            "the prototype's sub-issues of an archive",
            r#"query($o:String!,$r:String!,$n:Int!,$after:String){repository(owner:$o,name:$r){issue(number:$n){id
  subIssues(first:100,after:$after){pageInfo{hasNextPage endCursor}
    nodes{id number state title labels(first:20){nodes{name}}}}}}}"#,
        ),
        (
            "the prototype's comments of an issue",
            "query($o:String!,$r:String!,$n:Int!,$c:String){repository(owner:$o,name:$r){issue(number:$n){comments(first:100,after:$c){pageInfo{hasNextPage endCursor} nodes{databaseId createdAt url body}}}}}",
        ),
        (
            "the prototype precheck's last comments",
            "query($o:String!,$r:String!,$n:Int!){repository(owner:$o,name:$r){issue(number:$n){comments(last:100){nodes{databaseId createdAt body}}}}}",
        ),
        (
            "the prototype's histories, with the label in the query",
            r#"query($o:String!,$r:String!,$since:DateTime!,$after:String){repository(owner:$o,name:$r){
  issues(first:100,after:$after,filterBy:{labels:["project:x"]}){
    pageInfo{hasNextPage endCursor}
    nodes{number labels(first:20){nodes{name}}
      timelineItems(first:50,itemTypes:[PROJECT_V2_ITEM_STATUS_CHANGED_EVENT],since:$since){
        nodes{... on ProjectV2ItemStatusChangedEvent{createdAt status}}}}}}}"#,
        ),
        (
            "the prototype's items, with an alias",
            r#"query($p:ID!,$after:String){node(id:$p){... on ProjectV2{items(first:100,after:$after){
  pageInfo{hasNextPage endCursor}
  nodes{id content{__typename ... on Issue{number labels(first:30){nodes{name}}}}
    campo:fieldValueByName(name:"Progetto"){... on ProjectV2ItemFieldSingleSelectValue{name}}}}}}}"#,
        ),
    ];
    reads.extend(
        prototype
            .iter()
            .map(|(what, query)| ((*what).to_owned(), (*query).to_owned())),
    );
    reads
}

#[test]
fn every_read_of_the_product_and_of_the_prototype_passes_the_typed_check() {
    for (what, query) in every_read() {
        assert_eq!(check_connections(&query), Ok(()), "{what}: {query}");
    }
}

/// The list of the issues a read is comes from the value of its arguments, and the walk of the cursors from its exact
/// selection; the list with no `states` is the one of every issue (`task list --all`), which the open list with its
/// filter dropped is too: only the fixture's pages tell them apart (declared in the report of #655).
#[test]
fn the_list_of_the_issues_is_read_from_its_arguments() {
    let open = issues_query();
    let kinds = [
        (open.clone(), IssuesList::Open, false),
        (
            product_query("lib.rs", "PAGE_QUERY"),
            IssuesList::Open,
            false,
        ),
        (
            product_query("lib.rs", "ENDS_QUERY"),
            IssuesList::Open,
            true,
        ),
        (
            open.replacen("states:[OPEN],", "", 1),
            IssuesList::All,
            false,
        ),
        (
            product_query("checks.rs", "CLOSED_QUERY"),
            IssuesList::Closed,
            false,
        ),
        (
            product_query("checks.rs", "RECENT_COMMENTS_QUERY"),
            IssuesList::Recent,
            false,
        ),
        (
            product_query("checks.rs", "RECENT_OF_LABEL_QUERY"),
            IssuesList::RecentOfLabel,
            false,
        ),
        (
            product_query("history.rs", "HISTORIES_QUERY"),
            IssuesList::History,
            false,
        ),
    ];
    for (query, kind, walk) in kinds {
        assert_eq!(issues_list(&query), Ok(Some((kind, walk))), "{query}");
    }
    assert_eq!(
        issues_list(&product_query("write.rs", "ISSUE_NODE_QUERY")),
        Ok(None)
    );
}

/// A wrong request the fake answered before #655, and the word its refusal must have now.
struct FalseGreen {
    what: &'static str,
    query: String,
    variables: Value,
    responses: std::path::PathBuf,
    word: &'static str,
}

fn swap(query: &str, from: &str, to: &str) -> String {
    assert!(query.contains(from), "the query no longer has {from}");
    query.replacen(from, to, 1)
}

/// The false greens #655 closes, each a real read of the product with one change, on a recorded fixture that answers
/// the real read.
fn false_greens() -> Vec<FalseGreen> {
    let tracker = Case::named("status-done").responses_path();
    let owner = Case::named("init-apply-relative-destination").responses_path();
    let repo = json!({"o": "example", "r": "tracker"});
    let items = product_query("write.rs", "PROJECT_ITEMS_QUERY");
    let fields = product_query("field.rs", "FIELDS_QUERY");
    let project_items = product_query("field.rs", "ITEMS_QUERY");
    let projects = product_query("init.rs", "PROJECTS_QUERY");
    let ends = product_query("lib.rs", "ENDS_QUERY");
    let open = issues_query();
    let closed = product_query("checks.rs", "CLOSED_QUERY");
    let green = |what, query, variables: &Value, responses: &std::path::PathBuf, word| FalseGreen {
        what,
        query,
        variables: variables.clone(),
        responses: responses.clone(),
        word,
    };
    let issue = json!({"id": "ISSUE_3"});
    let project = json!({"p": "PROJECT_FIXTURE"});
    vec![
        green(
            "an issue's assignees read whole, inside the fragment (PROJECT_ITEMS_QUERY)",
            swap(
                &items,
                "... on Issue{projectItems(first:10)",
                "... on Issue{assignees{nodes{login}} projectItems(first:10)",
            ),
            &issue,
            &tracker,
            "assignees",
        ),
        green(
            "`... on ProjectV2` for `... on Issue` (PROJECT_ITEMS_QUERY)",
            swap(&items, "... on Issue", "... on ProjectV2"),
            &issue,
            &tracker,
            "projectItems",
        ),
        green(
            "`... on Issue` for `... on ProjectV2` (FIELDS_QUERY)",
            swap(&fields, "... on ProjectV2{", "... on Issue{"),
            &project,
            &tracker,
            "fields",
        ),
        green(
            "`... on Issue` for `... on ProjectV2` (ITEMS_QUERY)",
            swap(&project_items, "... on ProjectV2{", "... on Issue{"),
            &project,
            &tracker,
            "items",
        ),
        green(
            "a single-select field's options read on the interface of every field (PROJECTS_QUERY)",
            swap(
                &projects,
                "... on ProjectV2FieldCommon{id name}",
                "... on ProjectV2FieldCommon{id name options{id name}}",
            ),
            &json!({"o": "example"}),
            &owner,
            "options",
        ),
        green(
            "the walk that reads the count of the list too (ENDS_QUERY)",
            swap(
                &ends,
                "pageInfo{hasNextPage endCursor}",
                "pageInfo{hasNextPage endCursor} totalCount",
            ),
            &repo,
            &tracker,
            "walk",
        ),
        green(
            "a list with no `nodes`, which was the walk before #978 (ENDS_QUERY)",
            swap(
                &ends,
                "nodes{number updatedAt labels(first:20){nodes{name}}}",
                "",
            ),
            &repo,
            &tracker,
            "walk",
        ),
        green(
            "a page with all of its fields dropped but the walk's labels (PAGE_QUERY)",
            swap(
                &ends,
                "nodes{number updatedAt labels(first:20){nodes{name}}}",
                "nodes{number labels(first:20){nodes{name}}}",
            ),
            &repo,
            &tracker,
            "walk",
        ),
        green(
            "an issue alone with more of its items' fields than the list reads (ISSUE_QUERY)",
            swap(
                &product_query("lib.rs", "ISSUE_QUERY"),
                "fieldValues(first:50)",
                "fieldValues(first:100)",
            ),
            &json!({"o": "example", "r": "tracker", "n": 3}),
            &tracker,
            "fieldValues",
        ),
        green(
            "the walk that reads more of the page (ENDS_QUERY)",
            swap(
                &ends,
                "pageInfo{hasNextPage endCursor}",
                "pageInfo{hasNextPage endCursor hasPreviousPage}",
            ),
            &repo,
            &tracker,
            "walk",
        ),
        green(
            "the open list with `states:[CLOSED]` (ISSUES_QUERY)",
            swap(&open, "states:[OPEN],", "states:[CLOSED],"),
            &repo,
            &tracker,
            "states",
        ),
        green(
            "the filter of the open issues moved into `filterBy` (ISSUES_QUERY)",
            swap(&open, "states:[OPEN],", "filterBy:{states:[OPEN]},"),
            &repo,
            &tracker,
            "states",
        ),
        green(
            "the filter of the open issues moved to the labels (ISSUES_QUERY)",
            swap(
                &swap(&open, "states:[OPEN],", ""),
                "labels(first:20)",
                "labels(first:20,states:[OPEN])",
            ),
            &repo,
            &tracker,
            "states",
        ),
        green(
            "the closed list without its `states` (CLOSED_QUERY)",
            swap(&closed, ",states:[CLOSED]", ""),
            &repo,
            &tracker,
            "states",
        ),
    ]
}

/// One request to a fake `gh`, the request on stdin as the product sends it: whether it answered, and what it said.
fn ask_fake(
    fake: &Path,
    query: &str,
    variables: &Value,
    responses: &Path,
    dir: &Path,
) -> (bool, String) {
    let body = json!({"query": query, "variables": variables}).to_string();
    let output = regia_exec::harness::launch(
        fake,
        &[
            "api".to_owned(),
            "graphql".to_owned(),
            "--input=-".to_owned(),
        ],
        dir,
    )
    .env(&responses_var(), responses)
    .stdin(body)
    .run()
    .expect("the fake runs");
    let said = if output.status.success() {
        String::from_utf8_lossy(&output.stdout).into_owned()
    } else {
        String::from_utf8_lossy(&output.stderr).into_owned()
    };
    (output.status.success(), said.trim().to_owned())
}

/// Each false green is refused by the fake, with its reason (Acceptance 1 of #655). With `FAKE_GH_BEFORE` naming the
/// fake of before the change, it also prints what that one answered, the table of the report (`--nocapture`).
#[test]
fn the_false_greens_of_the_fake_are_refused() {
    let dir = bin_dir()
        .join("conformance-state")
        .join("fake-gh-false-greens");
    fs::create_dir_all(&dir).unwrap();
    let before = std::env::var_os("FAKE_GH_BEFORE").map(std::path::PathBuf::from);
    for green in false_greens() {
        let (answered, said) = ask_fake(
            Path::new(FAKE_GH),
            &green.query,
            &green.variables,
            &green.responses,
            &dir,
        );
        if let Some(before) = &before {
            let (then, then_said) = ask_fake(
                before,
                &green.query,
                &green.variables,
                &green.responses,
                &dir,
            );
            let cut = |text: &str| text.chars().take(160).collect::<String>().replace('|', "/");
            println!(
                "| {} | {} {} | {} {} |",
                green.what,
                if then { "answered" } else { "refused" },
                cut(&then_said),
                if answered { "answered" } else { "refused" },
                cut(&said)
            );
        }
        assert!(!answered, "the fake answered: {}: {said}", green.what);
        assert!(said.contains(green.word), "{}: {said}", green.what);
    }
}

/// The type of a node comes from the fixture: a fragment on the other type selects nothing, as GitHub answers a
/// `... on ProjectV2` on an issue's id with `{}` (the external judge of #655); a node whose fields fit both types, or
/// neither, is an error.
#[test]
fn a_node_has_the_type_of_its_fixture_fields() {
    let issue = json!({"node": {"projectItems": {"nodes": []}, "id": "ISSUE_1"}});
    let on = |fragment: &str| format!("query($id:ID!){{node(id:$id){{... on {fragment}{{id}}}}}}");
    assert_eq!(
        project_query(&on("Issue"), &issue),
        Ok(json!({"node": {"id": "ISSUE_1"}}))
    );
    assert_eq!(
        project_query(&on("ProjectV2"), &issue),
        Ok(json!({"node": {}})),
        "a fragment on another type selected the fixture's field"
    );
    let fields = product_query("field.rs", "FIELDS_QUERY");
    assert_eq!(project_query(&fields, &issue), Ok(json!({"node": {}})));
    let both = json!({"node": {"id": "X", "title": "t"}});
    let refusal = project_query(&on("Issue"), &both).expect_err("a node of both types");
    assert!(refusal.contains("not known"), "{refusal}");
    let neither = json!({"node": {"oddField": 1}});
    let refusal = project_query(&on("Issue"), &neither).expect_err("a node of no type");
    assert!(refusal.contains("none of"), "{refusal}");
    assert_eq!(
        project_query(&on("Issue"), &json!({"node": null})),
        Ok(json!({"node": null}))
    );
    // Once the type is known, the fragment's fields are the fixture's to hold: an issue without its items is an error.
    let refusal = project_query(
        "query($id:ID!){node(id:$id){... on Issue{projectItems(first:10){nodes{id}} number}}}",
        &issue,
    )
    .expect_err("a field of the issue the fixture does not hold");
    assert!(refusal.contains("number"), "{refusal}");
}

/// Every node of every recorded fixture has one type: none needs to change for the fake to know it.
#[test]
fn every_node_of_the_fixtures_has_one_type() {
    let mut files = 0;
    let mut nodes = 0;
    let mut stack = vec![workspace_root().join("fixtures")];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.file_name().is_none_or(|name| name != "responses.json") {
                continue;
            }
            let text = fs::read_to_string(&path).unwrap();
            if !text.contains("\"nodes\"") {
                continue;
            }
            let responses: Value = serde_json::from_str(&text).unwrap();
            let Some(map) = responses["nodes"].as_object() else {
                continue;
            };
            files += 1;
            for (id, node) in map {
                nodes += 1;
                assert!(
                    node_type(node).is_ok_and(|kind| kind.is_some()),
                    "{}: node {id}: {:?}",
                    path.display(),
                    node_type(node)
                );
            }
        }
    }
    assert!(files > 0 && nodes > 0, "no fixture with nodes");
}

/// The extract of the schema is GitHub's of today: one read of the schema, by introspection, with the `gh` of the
/// machine, signed in. It rewrites `src/github_schema.txt` and fails if that changed it, so the diff shows what
/// changed (src/schema.rs).
#[test]
#[ignore = "reads GitHub's schema with the gh of the machine"]
fn the_schema_extract_is_github_s() {
    let gh = regia_exec::Pin::resolve(regia_exec::Program::Gh).expect("the gh of the machine");
    let args = [
        "api".to_owned(),
        "graphql".to_owned(),
        "-f".to_owned(),
        format!("query={}", schema::INTROSPECTION),
    ];
    let output = regia_exec::harness::program(&gh, &args, &workspace_root())
        .run()
        .expect("gh runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let answer: Value = serde_json::from_slice(&output.stdout).expect("JSON");
    let extract = schema::extract(&answer).expect("the extract");
    let path = workspace_root().join("crates/regia-conformance/src/github_schema.txt");
    let before = fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    fs::write(&path, &extract).unwrap();
    assert_eq!(
        before,
        extract,
        "the schema changed: the diff of {} shows how",
        path.display()
    );
}

//! A stand-in for `gh`. It answers `gh api graphql` from a fixture and fails loudly on anything else:
//! the issues, open or all of them, their blockers and sub-issues, one issue by its number, a node by
//! its id, and for the checks the recent comments and the closed issues. An issue read alone, as the list has it (`task
//! show`, #978), is the one of that number in the fixture's lists, with no more than a hundred of its sub-issues and
//! blockers, as the query asks; for a number they do not have it fails as `gh` does.
//! The fixture is named by the environment (the prototype's runs) or by a file beside the fake (the
//! product's, which do not pass those variables on). Without either it refuses to run, so it can
//! never pass for the real tool by accident. It returns only what the query selects, so a fixture richer
//! than the query cannot hide a field the query forgot.
//!
//! It checks the shape of the reads, and no more: that every connection a query pages through has the
//! `first`, `last` and `after` the prototype's queries have, that each page selects `pageInfo{hasNextPage
//! endCursor}`, that a fragment is on a type the prototype uses (`check_connections` in the library, with its
//! tables); that each field, argument and fragment is one GitHub's schema has where the query puts it, and that a
//! connection read for its nodes has `first` or `last`, from an extract of the schema built into the fake
//! (`schema` in the library, #655); and that the list of issues is one the prototype reads, by the value of its
//! `states`, `filterBy` and `orderBy` (`issues_list`). The type of a node it reads by its id is the one its
//! fixture's fields belong to, an issue or a Project, and a fragment on the other type selects nothing. It does
//! not run GraphQL: it does not cut a fixture's list at `first:N`, and a field of another name that the fixture
//! happens to hold, and the schema has too, is an answer. The cursor of a request is read as `page-<n>`.
//!
//! A fixture's `raw` gives the stdout of a call as it is, by the call's kind in the calls log (`issue 3`, `mutation
//! closeIssue`), with no envelope `{"data": …}`: text that is not JSON, `[]`, `{}`. The call is checked and logged,
//! and a mutation written to the writes log, as without it (#655, #559/V8, #671/V2, #674/V1).
//!
//! It takes the request in both forms: `-f`/`-F` pairs, as the prototype sends it, and the whole
//! request on stdin with `--input=-`, as the product does, where `n` must be a number.
//!
//! A write to the tracker, a GraphQL mutation or a `gh` subcommand that changes something, is
//! appended to the writes log as one JSON line, in a form both sides produce for the same call: a
//! mutation by its name, its variables as text and its arguments as the query writes them, without
//! blanks, so a value written in the query counts too; a subcommand by its argv with `--name=value`
//! split and `-R` spelled `--repo`, and the body it read on stdin. It answers a mutation from the
//! fixture's `mutations` and a subcommand from its `cli`, by the subcommand's two words. A mutation the
//! fixture's `mutation_errors` names, with the variables it lists, is refused with `errors`, as GitHub
//! refuses a write.
//!
//! For `init` it answers the REST calls of `gh api <path>` from the fixture's `rest`, by method and
//! path, and the Projects of an owner from its `owner`. A method other than GET is a write, logged by
//! its argv. An answer of the fixture can be a failure, which it prints as `gh` would, with its exit
//! code; the Projects can also be refused by GraphQL, with `errors`.
//!
//! A fixture whose `labels` lists names is a repo with those labels and the ones its run created (`gh label create`, or
//! a POST to the labels' path, in its writes log). It answers the paged read of the repo's labels from them where `rest`
//! has no answer, and it refuses a write whose `--label`, `--add-label` or `--remove-label` names a label that is not
//! among them, as `gh` refuses a label the repo does not have: `'<name>' not found`, exit 1, and no write. Without
//! `labels`, no label is checked.
//!
//! A fixture whose `seen_env` lists names of variables has, for every call, a JSON line appended to
//! `seen-env.jsonl` beside the calls log: the call's first words and the value of each variable, null
//! when it is not set. It is what the environment of the program that started the fake let reach `gh`
//! (V18).
//!
//! A fixture follows a run that creates more than one issue (#846): an answer of its `cli` that is a list gives each
//! call of those words its own, in order; and `issue_pages_after` gives the open issues' pages from when the run has
//! created as many issues as its key says. Without it the list stays as it was, as a tracker whose list is late.
//!
//! A fixture's `hang` makes a read hang, by the kind its log line has (`issue 2`, `issues 0`): the call is logged with
//! ` hang` after its kind, and answered only after the seconds given (#912). A recorded tracker's `recent_issues` also
//! answers the precheck's read of a project's recent comments by its label, when the fixture has no page for that label
//! (#912).

use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use regia_conformance::{
    FAKE_GH_SIDECAR, IssuesList, log_var, mutation_call, project_query, read_json, responses_var,
    writes_var,
};
use serde_json::{Map, Value, json};

/// The subcommands that change the tracker, and those that only read it. A read other than `issue view` is
/// answered from the fixture's `cli`, as a write is: `label list`, which `task archive-children` reads before it
/// creates the archive's label (#908).
const WRITES: [&str; 8] = [
    "issue edit",
    "issue comment",
    "issue create",
    "issue close",
    "issue reopen",
    "label create",
    "repo create",
    "repo edit",
];
const READS: [&str; 2] = ["issue view", "label list"];

struct Fixture {
    responses: PathBuf,
    log: Option<PathBuf>,
    writes: Option<PathBuf>,
}

/// What the fake answers: stdout, or a failure the fixture gives, its stderr and exit code.
enum Reply {
    Out(String),
    Fail(String, u8),
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match answer(&args) {
        Ok(Reply::Out(text)) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Ok(Reply::Fail(text, code)) => {
            eprint!("{text}");
            ExitCode::from(code)
        }
        Err(message) => {
            eprintln!("fake gh: {message}");
            ExitCode::FAILURE
        }
    }
}

/// The responses file and the logs, from the variables or from the file beside this executable.
fn fixture() -> Result<Fixture, String> {
    if let Ok(responses) = std::env::var(responses_var()) {
        let path = |name: String| std::env::var(name).ok().map(PathBuf::from);
        return Ok(Fixture {
            responses: responses.into(),
            log: path(log_var()),
            writes: path(writes_var()),
        });
    }
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let text = std::fs::read_to_string(exe.with_file_name(FAKE_GH_SIDECAR)).map_err(|_| {
        format!(
            "{} is not set and there is no {FAKE_GH_SIDECAR} beside the fake",
            responses_var()
        )
    })?;
    let sidecar: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    let responses = sidecar["responses"]
        .as_str()
        .ok_or("the fixture file names no responses")?;
    let path = |key: &str| sidecar[key].as_str().map(PathBuf::from);
    Ok(Fixture {
        responses: responses.into(),
        log: path("log"),
        writes: path("writes"),
    })
}

/// One line to the log, in one write: the product reads the list with several calls at once (#572), and
/// two lines written in two writes each (`writeln!` writes the text and then the newline) came out mixed.
///
/// Because the calls run at once, the order of the lines is not the order in which the product made the calls: a test
/// counts the lines and looks for them, and never compares their order (#559/V21). `stamps.jsonl` says when each line
/// was written, not when its call started.
fn append(path: Option<&PathBuf>, line: &str) -> Result<(), String> {
    let Some(path) = path else { return Ok(()) };
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    file.write_all(format!("{line}\n").as_bytes())
        .map_err(|error| error.to_string())
}

/// A call's line to the calls log, and the instant it was written to `stamps.jsonl` beside the log, in microseconds
/// since the epoch (#657): a test reads from them when each call came, without the time its fixture took to build, and
/// a status written twice shows the pause between the two writes.
fn log_call(fixture: &Fixture, line: &str) -> Result<(), String> {
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_micros();
    append(fixture.log.as_ref(), line)?;
    let Some(log) = fixture.log.as_ref() else {
        return Ok(());
    };
    append(
        Some(&log.with_file_name("stamps.jsonl")),
        &json!({"call": line, "at_us": at}).to_string(),
    )
}

fn read_stdin() -> Result<String, String> {
    let mut body = String::new();
    std::io::stdin()
        .read_to_string(&mut body)
        .map_err(|error| error.to_string())?;
    Ok(body)
}

/// The request's variables as text, from either form.
fn variables(args: &[String]) -> Result<Vec<(String, String)>, String> {
    if args == ["--input=-"] {
        let body = read_stdin()?;
        let request: Value = serde_json::from_str(&body)
            .map_err(|error| format!("the request is not JSON: {error}"))?;
        let mut out = vec![(
            "query".to_owned(),
            request["query"]
                .as_str()
                .ok_or("the request has no query")?
                .to_owned(),
        )];
        for (key, value) in request["variables"]
            .as_object()
            .ok_or("the request has no variables")?
        {
            let text = match value {
                Value::Number(number) if key == "n" => number.to_string(),
                Value::String(text) if key != "n" => text.clone(),
                // A mutation's variables are the product's own: any scalar, compared as text.
                Value::Number(number) => number.to_string(),
                other => return Err(format!("variable {key} has the wrong type: {other}")),
            };
            out.push((key.clone(), text));
        }
        return Ok(out);
    }
    let mut out = Vec::new();
    for pair in args.chunks(2) {
        let [flag, value] = pair else {
            return Err("odd arguments".to_owned());
        };
        if flag != "-f" && flag != "-F" {
            return Err(format!("unexpected flag {flag}"));
        }
        let (key, value) = value.split_once('=').ok_or("argument without =")?;
        out.push((key.to_owned(), value.to_owned()));
    }
    Ok(out)
}

/// The argv of a subcommand in one form for both sides: `--name=value` is `--name value`, and `-R` is
/// `--repo`.
fn normalized(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for arg in args {
        match arg.split_once('=') {
            Some((name, value)) if name.starts_with("--") => {
                out.extend([name.to_owned(), value.to_owned()])
            }
            _ if arg == "-R" => out.push("--repo".to_owned()),
            _ => out.push(arg.clone()),
        }
    }
    out
}

/// A subcommand of `gh` other than `api graphql`: a write is logged with the body it read, unless it names a label the
/// repo does not have ([`absent_label`]).
fn subcommand(args: &[String], responses: &Value, fixture: &Fixture) -> Result<Reply, String> {
    let words = args
        .get(..2)
        .map(|words| words.join(" "))
        .unwrap_or_default();
    let write = WRITES.contains(&words.as_str());
    if !write && !READS.contains(&words.as_str()) {
        return Err(format!("unexpected call: {:?}", args.first()));
    }
    // The calls of these words the run has made already: which answer of a list is this one's.
    let before = written(fixture, &words);
    if write {
        let argv = normalized(args);
        let from_stdin = argv
            .windows(2)
            .any(|pair| matches!(pair[0].as_str(), "--body-file" | "--input") && pair[1] == "-");
        let stdin = if from_stdin {
            Some(read_stdin()?)
        } else {
            None
        };
        if let Some(absent) = absent_label(&argv, responses, fixture) {
            log_call(fixture, &words)?;
            return Ok(Reply::Fail(format!("'{absent}' not found\n"), 1));
        }
        append(
            fixture.writes.as_ref(),
            &json!({"argv": argv, "stdin": stdin}).to_string(),
        )?;
    }
    log_call(fixture, &words)?;
    if words == "issue view" {
        // `gh issue view <n> --json labels`: the labels of that issue, as `gh` prints them.
        let view = &responses["views"][args.get(2).map_or("", String::as_str)];
        return if view.is_null() {
            Err(format!("no fixture view of {:?}", args.get(2)))
        } else {
            Ok(Reply::Out(view.to_string()))
        };
    }
    match &responses["cli"][&words] {
        Value::String(text) => Ok(Reply::Out(text.clone())),
        Value::Array(texts) if texts.get(before).is_some_and(Value::is_string) => Ok(Reply::Out(
            texts[before].as_str().unwrap_or_default().to_owned(),
        )),
        Value::Null if write => Ok(Reply::Out(String::new())),
        other => Err(format!("no fixture answer for `gh {words}`: {other}")),
    }
}

fn answer(args: &[String]) -> Result<Reply, String> {
    let fixture = fixture()?;
    let responses: Value = read_json(&fixture.responses);
    if let (Some(names), Some(log)) = (responses["seen_env"].as_array(), fixture.log.as_ref()) {
        let seen: Map<String, Value> = names
            .iter()
            .filter_map(Value::as_str)
            .map(|name| {
                let value = std::env::var(name).map_or(Value::Null, Value::String);
                (name.to_owned(), value)
            })
            .collect();
        let words: Vec<&String> = args.iter().take(4).collect();
        append(
            Some(&log.with_file_name("seen-env.jsonl")),
            &json!({"args": words, "env": seen}).to_string(),
        )?;
    }
    // A tracker that does not answer: every call fails, as `gh` does without a network.
    if let Some(error) = responses["fail"]["error"].as_str() {
        log_call(&fixture, "api fail")?;
        let code = responses["fail"]["exit"]
            .as_u64()
            .and_then(|code| u8::try_from(code).ok())
            .unwrap_or(1);
        return Ok(Reply::Fail(error.to_owned(), code));
    }
    if args.first().is_some_and(|word| word == "api")
        && args.get(1).is_none_or(|word| word != "graphql")
    {
        return rest(args, &responses, &fixture);
    }
    if args.get(..2) != Some(&["api".to_owned(), "graphql".to_owned()]) {
        return subcommand(args, &responses, &fixture);
    }
    let mut variables = variables(&args[2..])?;
    let at = variables
        .iter()
        .position(|(key, _)| key == "query")
        .ok_or("the request has no query")?;
    let query = variables.remove(at).1;
    // A mutation's variables are its own, `r` included: all of them are logged, none is checked, and so
    // are the arguments as the query writes them.
    if let Some((name, arguments)) = mutation_call(&query) {
        let variables: Map<String, Value> = variables
            .into_iter()
            .map(|(key, value)| (key, Value::String(value)))
            .collect();
        let line = json!({"mutation": name, "variables": variables, "arguments": arguments});
        append(fixture.writes.as_ref(), &line.to_string())?;
        let kind = format!("mutation {name}");
        log_call(&fixture, &kind)?;
        if let Some(text) = responses["raw"][&kind].as_str() {
            return Ok(Reply::Out(text.to_owned()));
        }
        if let Some(message) = refusal(&responses["mutation_errors"][&name], &variables) {
            return Ok(Reply::Out(
                json!({"data": null, "errors": [{"message": message}]}).to_string(),
            ));
        }
        let data = responses["mutations"]
            .get(&name)
            .ok_or_else(|| format!("no fixture answer for mutation {name}"))?;
        let projected = project_query(&query, data)?;
        return serde_json::to_string(&json!({ "data": projected }))
            .map(Reply::Out)
            .map_err(|error| error.to_string());
    }
    // The pagination of every connection, the cursors and the types of the fragments, as the prototype's.
    regia_conformance::check_connections(&query)?;
    let mut number = None;
    let mut after = None;
    let mut node = None;
    let mut label = None;
    let mut since = None;
    for (key, value) in variables {
        match key.as_str() {
            "n" => number = Some(value),
            // `c` pages the comments of one issue, as `after` pages the lists.
            "after" | "c" => after = Some(value),
            // A node read by its id: an issue's items, or the Project's fields and items.
            "id" | "p" => node = Some(value),
            // The window of the comments the checks read, and the precheck's (`s`): the fixture holds the comments it
            // answers.
            "since" | "s" => since = Some(value),
            // The project's label of the precheck's read of the recent comments.
            "e" => label = Some(value),
            "o" | "r" => {
                if responses["expect"][&key] != value.as_str() {
                    return Err(format!(
                        "variable {key} is {value}, the fixture expects {}",
                        responses["expect"][&key]
                    ));
                }
            }
            other => return Err(format!("unexpected variable {other}")),
        }
    }
    let index = match after.as_deref() {
        None => 0,
        Some(cursor) => cursor
            .strip_prefix("page-")
            .and_then(|n| n.parse::<usize>().ok())
            .ok_or_else(|| format!("unknown cursor {cursor}"))?,
    };
    // The list of the issues a read is, from the value of its arguments (`states`, `filterBy`, `orderBy`), and whether
    // it is the walk of the cursors that lets the product read the pages together (#572): where a page ends and the labels of
    // its issues (#978), and nothing else. The walk is logged as its own kind (`issues-walk 0`), so that a test counts the
    // pages and the walk apart (#559/V19); a list that reads no more than the walk and is not the walk exactly was refused
    // by the check above (#559/V20).
    let list = regia_conformance::issues_list(&query)?;
    // The issue alone is the one read of an issue that asks for its Project items: logged apart, as `issue-alone 5`, from
    // the reads of its comments or of its state, `issue 5`.
    let alone = list.is_none() && query.contains("projectItems(first:5)");
    let rest_of = |connection: &str| list.is_none() && !alone && query.contains(connection);
    let (kind, page) = if alone {
        let number = number.ok_or("issue query without n")?;
        let kind = format!("issue-alone {number}");
        let Some(issue) = issue_of_the_lists(&responses, &number) else {
            log_call(&fixture, &kind)?;
            let said = "gh: Could not resolve to an Issue with the number of";
            return Ok(Reply::Fail(format!("{said} {number}.\n"), 1));
        };
        (kind, json!({"repository": {"issue": issue}}))
    } else if rest_of("blockedBy(first:100") {
        let number = number.ok_or("blockers query without n")?;
        let pages = &responses["blocker_pages"][&number];
        if pages.is_string() {
            return Err(format!("simulated failure for #{number}"));
        }
        (format!("blockers {number} {index}"), pages[index].clone())
    } else if rest_of("subIssues(first:100") {
        let number = number.ok_or("sub-issues query without n")?;
        let pages = &responses["sub_issue_pages"][&number];
        if pages.is_string() {
            return Err(format!("simulated failure for #{number}"));
        }
        (format!("sub-issues {number} {index}"), pages[index].clone())
    } else if let Some((list, walk)) = list {
        let walk = if walk { "-walk" } else { "" };
        match list {
            IssuesList::Recent if walk.is_empty() => {
                // The checks' read of recent comments, on open and closed issues alike: from the pages of the fixture,
                // or, when it holds the issues of a recorded tracker (`recent_issues`, the shadow run on real data,
                // #472), those updated since the window's start, as GitHub filters them.
                let page = match responses["recent_issues"].as_array() {
                    Some(issues) => recent_page(issues, since.as_deref(), index)?,
                    None => responses["comment_pages"][index].clone(),
                };
                (format!("comments {index}"), page)
            }
            IssuesList::RecentOfLabel if walk.is_empty() => {
                // The precheck reads a project's recent comments by its label, one page (#393 of the dossier): the
                // fixture's page for the label or, when the fixture has none and holds the issues of a recorded
                // tracker (`recent_issues`, the shadow run on real data, #472), those of the label updated since the
                // window's start (#912).
                let label = label.ok_or("recent comments without a label")?;
                let page = match (
                    &responses["recent_by_label"][&label],
                    responses["recent_issues"].as_array(),
                ) {
                    (Value::Null, Some(issues)) => {
                        recent_of_label(issues, &label, since.as_deref())?
                    }
                    (page, _) => page.clone(),
                };
                (format!("recent {label}"), page)
            }
            IssuesList::Closed => (
                format!("closed{walk} {index}"),
                responses["closed_pages"][index].clone(),
            ),
            // The list with no `states`, closed issues too: only a fixture that holds those pages answers it.
            IssuesList::All => (
                format!("issues-all{walk} {index}"),
                responses["all_pages"][index].clone(),
            ),
            IssuesList::Open => {
                let created = written(&fixture, "issue create");
                let after = responses["issue_pages_after"].as_object();
                let pages = after
                    .into_iter()
                    .flatten()
                    .filter_map(|(count, pages)| Some((count.parse::<usize>().ok()?, pages)))
                    .filter(|(count, _)| *count <= created)
                    .max_by_key(|(count, _)| *count)
                    .map_or(&responses["issue_pages"], |(_, pages)| pages);
                (format!("issues{walk} {index}"), pages[index].clone())
            }
            other => {
                return Err(format!(
                    "no fixture answers the list of the issues {other:?}{}",
                    if walk.is_empty() { "" } else { " walked" }
                ));
            }
        }
    } else if query.contains("issue(number:$n)") {
        // One issue by its number, null if the fixture has none: its id and state, its sub-issues' count,
        // its comments.
        // The fixture holds all of the comments; they are paged here, a hundred to a page, by the cursor `c`
        // (the product's `after`), so that an issue with more than a hundred is read as GitHub gives it (#573).
        let number = number.ok_or("issue query without n")?;
        let issue = page_comments(responses["issues"][&number].clone(), index)?;
        let kind = if index == 0 {
            format!("issue {number}")
        } else {
            format!("issue {number} {index}")
        };
        (kind, json!({"repository": {"issue": issue}}))
    } else if query.contains("repositoryOwner(login:$o)") {
        // The owner's Projects, for `init`: one page, whatever the cursor; or the failure the fixture gives there,
        // of `gh` with its exit code, or of GraphQL with its `errors`.
        let owner = &responses["owner"];
        if let Some(error) = owner["error"].as_str() {
            log_call(&fixture, "owner")?;
            let code = owner["exit"]
                .as_u64()
                .and_then(|code| u8::try_from(code).ok())
                .unwrap_or(1);
            return Ok(Reply::Fail(error.to_owned(), code));
        }
        if owner["errors"].is_array() {
            log_call(&fixture, "owner")?;
            return Ok(Reply::Out(
                json!({"data": null, "errors": owner["errors"]}).to_string(),
            ));
        }
        ("owner".to_owned(), owner.clone())
    } else if let Some(id) = node {
        (
            format!("node {id}"),
            json!({"node": responses["nodes"][&id].clone()}),
        )
    } else {
        return Err("unknown query".to_owned());
    };
    // An answer the fixture gives as it is, for this call (#655): checked and logged as any read, printed with no
    // envelope.
    if let Some(text) = responses["raw"][&kind].as_str() {
        log_call(&fixture, &kind)?;
        return Ok(Reply::Out(text.to_owned()));
    }
    if page.is_null() {
        return Err(format!("no fixture page for {kind}"));
    }
    // A call the fixture makes hang, by its kind (#912): logged as it starts, then answered only after the seconds the
    // fixture gives, as a `gh` that does not come back would be. A caller with a deadline stops it before.
    if let Some(seconds) = responses["hang"][&kind].as_f64() {
        log_call(&fixture, &format!("{kind} hang"))?;
        std::thread::sleep(std::time::Duration::from_secs_f64(seconds));
    }
    let projected = project_query(&query, &page)?;
    log_call(&fixture, &kind)?;
    serde_json::to_string(&json!({ "data": projected }))
        .map(Reply::Out)
        .map_err(|error| error.to_string())
}

/// The issue `number` of the fixture's lists, of every issue or of the open ones, with the first hundred of its sub-issues
/// and of its blockers, as GitHub answers `first:100`; how many there are in all stays what it is.
fn issue_of_the_lists(responses: &Value, number: &str) -> Option<Value> {
    let wanted: u64 = number.parse().ok()?;
    let mut issue = ["all_pages", "issue_pages"]
        .iter()
        .filter_map(|pages| responses[*pages].as_array())
        .flatten()
        .filter_map(|page| page["repository"]["issues"]["nodes"].as_array())
        .flatten()
        .find(|issue| issue["number"].as_u64() == Some(wanted))?
        .clone();
    for connection in ["subIssues", "blockedBy"] {
        if let Some(nodes) = issue[connection]["nodes"].as_array_mut() {
            nodes.truncate(100);
        }
    }
    Some(issue)
}

/// An instant of the fixture, in microseconds.
fn instant(text: &str) -> Result<i64, String> {
    regia_store::WallTime::parse_iso(text)
        .map(|at| at.unix_micros())
        .ok_or_else(|| format!("{text}: not an instant"))
}

/// The one page of a label's recent issues, as GitHub filters them for the precheck's query: of the issues of a recorded
/// tracker, those with the label updated at `since` or after, in the order the fixture holds them (the latest update
/// first), the first hundred.
fn recent_of_label(issues: &[Value], label: &str, since: Option<&str>) -> Result<Value, String> {
    const PAGE: usize = 100;
    let since = instant(since.ok_or("recent comments without since")?)?;
    let mut nodes = Vec::new();
    for issue in issues {
        if nodes.len() == PAGE {
            break;
        }
        let labelled = issue["labels"]["nodes"]
            .as_array()
            .is_some_and(|names| names.iter().any(|name| name["name"] == label));
        let at = issue["updatedAt"]
            .as_str()
            .ok_or("a recorded issue without updatedAt")?;
        if labelled && instant(at)? >= since {
            nodes.push(issue.clone());
        }
    }
    Ok(json!({"repository": {"issues": {"nodes": nodes}}}))
}

/// Page `index` of the issues updated at `since` or after, a hundred to a page, in the order the fixture holds them (the
/// latest update first, as the query orders them), with the cursor of the next page (`page-<n>`, as the lists').
fn recent_page(issues: &[Value], since: Option<&str>, index: usize) -> Result<Value, String> {
    const PAGE: usize = 100;
    let since = instant(since.ok_or("recent comments without since")?)?;
    let mut updated = Vec::new();
    for issue in issues {
        let at = issue["updatedAt"]
            .as_str()
            .ok_or("a recorded issue without updatedAt")?;
        if instant(at)? >= since {
            updated.push(issue.clone());
        }
    }
    let end = ((index + 1) * PAGE).min(updated.len());
    let page: Vec<Value> = updated.get(index * PAGE..end).unwrap_or_default().to_vec();
    let more = end < updated.len();
    Ok(json!({"repository": {"issues": {
        "pageInfo": {"hasNextPage": more, "endCursor": more.then(|| format!("page-{}", index + 1))},
        "nodes": page,
    }}}))
}

/// The comments of one issue as GitHub pages them: page `index` of a hundred, with the `pageInfo` of that page
/// and the cursor of the next (`page-<n>`, as the lists'). An issue the fixture gives no more than a hundred
/// comments, read from the start, is left as the fixture has it.
fn page_comments(mut issue: Value, index: usize) -> Result<Value, String> {
    const PAGE: usize = 100;
    let Some(comments) = issue.pointer("/comments/nodes").and_then(Value::as_array) else {
        return Ok(issue);
    };
    if comments.len() <= PAGE && index == 0 {
        return Ok(issue);
    }
    if index * PAGE >= comments.len() {
        return Err(format!(
            "no page {index} of comments: the fixture has {}",
            comments.len()
        ));
    }
    let end = ((index + 1) * PAGE).min(comments.len());
    let page: Vec<Value> = comments[index * PAGE..end].to_vec();
    let more = end < comments.len();
    issue["comments"] = json!({
        "pageInfo": {"hasNextPage": more, "endCursor": more.then(|| format!("page-{}", index + 1))},
        "nodes": page,
    });
    Ok(issue)
}

/// The message of the fixture's refusal of a mutation with these variables: the first entry of its
/// `mutation_errors` whose `when` they all match. GraphQL answers it with `errors`, as GitHub refuses a write.
fn refusal(entries: &Value, variables: &Map<String, Value>) -> Option<String> {
    let entries = entries.as_array()?;
    let matches = |entry: &&Value| {
        entry["when"].as_object().is_some_and(|when| {
            when.iter()
                .all(|(key, value)| variables.get(key) == Some(value))
        })
    };
    entries
        .iter()
        .find(matches)
        .map(|entry| entry["message"].as_str().unwrap_or_default().to_owned())
}

/// `gh api <path>`, REST: a read answered from the fixture's `rest` by method and path, with the status
/// line and the headers before the body for `-i`. A method other than GET is a write, logged by its argv,
/// and so is a call with fields and no method, which `gh` sends as a POST.
fn rest(args: &[String], responses: &Value, fixture: &Fixture) -> Result<Reply, String> {
    let (mut method, mut include, mut fields, mut path) = (None, false, false, None);
    let mut words = args[1..].iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "-i" | "--include" => include = true,
            "-X" | "--method" => method = words.next().cloned(),
            "-f" | "-F" | "--field" | "--raw-field" => fields = words.next().is_some(),
            flag if flag.starts_with('-') => return Err(format!("unexpected flag {flag}")),
            other => path = Some(other.to_owned()),
        }
    }
    let path = path.ok_or("gh api without a path")?;
    let method = method
        .unwrap_or_else(|| if fields { "POST" } else { "GET" }.to_owned())
        .to_uppercase();
    let key = format!("{method} {path}");
    if method != "GET" {
        append(
            fixture.writes.as_ref(),
            &json!({"argv": normalized(args), "stdin": null}).to_string(),
        )?;
    }
    log_call(fixture, &format!("api {key}"))?;
    let answer = &responses["rest"][&key];
    if answer.is_null()
        && method == "GET"
        && let Some(page) = label_page(&path, responses, fixture)?
    {
        return Ok(Reply::Out(page));
    }
    if let Some(error) = answer["error"].as_str() {
        let code = answer["exit"]
            .as_u64()
            .and_then(|code| u8::try_from(code).ok())
            .unwrap_or(1);
        return Ok(Reply::Fail(error.to_owned(), code));
    }
    if answer.is_null() {
        return Err(format!("no fixture answer for `gh api` {key}"));
    }
    let body = answer["body"].to_string();
    if !include {
        return Ok(Reply::Out(body));
    }
    let status = answer["status"].as_str().unwrap_or("HTTP/2.0 200 OK");
    let headers: String = answer["headers"]
        .as_object()
        .map(|headers| {
            headers
                .iter()
                .map(|(name, value)| format!("{name}: {}\n", value.as_str().unwrap_or_default()))
                .collect()
        })
        .unwrap_or_default();
    Ok(Reply::Out(format!("{status}\n{headers}\n{body}")))
}

/// How many subcommands of these two words the run has written, by its writes log.
fn written(fixture: &Fixture, words: &str) -> usize {
    let log = fixture
        .writes
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    log.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|write| {
            let word = |at: usize| write["argv"][at].as_str().unwrap_or_default();
            format!("{} {}", word(0), word(1)) == words
        })
        .count()
}

/// The labels of the fixture's repo, when it lists them in `labels`: those, then the ones the run created, in the order
/// of its writes log, by `gh label create <name>` or by a POST of `name=<name>` to the labels' path.
fn repo_labels(responses: &Value, fixture: &Fixture) -> Option<Vec<String>> {
    let listed = responses["labels"].as_array()?;
    let mut names: Vec<String> = listed
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let log = fixture
        .writes
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    for line in log.lines() {
        let Ok(write) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let argv: Vec<&str> = write["argv"]
            .as_array()
            .map(|argv| argv.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let created = match argv.as_slice() {
            ["label", "create", name, ..] => Some((*name).to_owned()),
            ["api", rest @ ..] if rest.iter().any(|word| word.ends_with("/labels")) => rest
                .iter()
                .find_map(|word| word.strip_prefix("name="))
                .map(str::to_owned),
            _ => None,
        };
        if let Some(name) = created.filter(|name| !names.contains(name)) {
            names.push(name);
        }
    }
    Some(names)
}

/// The first label a write names that the fixture's repo does not have ([`repo_labels`]): the values of `--label`,
/// `--add-label` and `--remove-label`, each split at its commas as `gh` splits it, compared without regard to case, as
/// `gh` finds a label by its name. `None` when every one is there, or when the fixture lists no labels.
fn absent_label(argv: &[String], responses: &Value, fixture: &Fixture) -> Option<String> {
    let present = repo_labels(responses, fixture)?;
    argv.windows(2)
        .filter(|pair| {
            matches!(
                pair[0].as_str(),
                "--label" | "--add-label" | "--remove-label"
            )
        })
        .flat_map(|pair| pair[1].split(',').map(str::to_owned).collect::<Vec<_>>())
        .find(|name| {
            !present
                .iter()
                .any(|label| label.to_lowercase() == name.to_lowercase())
        })
}

/// Page `<n>` of the fixture repo's labels, a hundred to a page as `gh api` asks for them, for the path
/// `repos/<owner>/<repo>/labels?per_page=100&page=<n>`; `None` for another path, or when the fixture lists no labels.
fn label_page(path: &str, responses: &Value, fixture: &Fixture) -> Result<Option<String>, String> {
    let Some((_, page)) = path
        .strip_prefix("repos/")
        .and_then(|rest| rest.split_once("/labels?per_page=100&page="))
    else {
        return Ok(None);
    };
    let page: usize = page
        .parse()
        .map_err(|_| format!("a page of labels that is no number: {path}"))?;
    let Some(names) = repo_labels(responses, fixture) else {
        return Ok(None);
    };
    let start = page.saturating_sub(1) * 100;
    let labels: Vec<Value> = names
        .iter()
        .skip(start)
        .take(100)
        .map(|name| json!({"name": name}))
        .collect();
    Ok(Some(Value::Array(labels).to_string()))
}

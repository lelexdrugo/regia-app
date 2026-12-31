//! #697: the repo of a project's code, proposed in a Decision and created, private, only once the owner has answered
//! (`product propose`, `product create`), and the two texts of `project new` read from a file.
//!
//! The commands run in the real binary on a fake `gh` and never on GitHub. The tracker of a test follows its runs
//! ([`Tracker::run`]): after each command what the fake logged as written is applied to its answers, so the memo the
//! second command reads is the one the first command wrote, signature and all, and the repo it looks for is there only
//! if a run created it.
//!
//! Against a copy of the prototype, named by `REGIA_HOME`, locally: the two texts from a file give the prototype's
//! Objective the body the native engine writes.
//!
//!     REGIA_HOME=<copy> cargo test -p regia-conformance --test product_repo -- --ignored

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use regia_conformance::in_threads::in_threads;
use regia_conformance::{
    Case, Replay, fixture_for_rust, prepare_state_dir, prototype_at_fixture_now, read_json,
    regia_binary, replay_prototype, run_case, run_case_on_dossier, workspace_root, writes_of_run,
};
use regia_core::decision::{self, Answer, Verdict};
use regia_core::{Registry, SignatureRole, Status, last_memo, read_memo, registry_key, sign};
use regia_identity::{env_var, prototype_env_var};
use serde_json::{Value, json};

/// The project every test makes, whose id is the name proposed.
const PROJECT: &str = "hedge";
const REPO: &str = "example/hedge";
/// The Objective and the proposal: the numbers `gh issue create` prints, in turn.
const OBJECTIVE: u64 = 9;
const DECISION: u64 = 10;

/// The option of the Status field of each status the tests set, in `fixtures/brief/tracker.json`.
const INBOX_OPTION: &str = "opt-a1";
const DECISION_OPTION: &str = "opt-e5";
const DISCARDED_OPTION: &str = "opt-g7";

struct Run {
    exit: i32,
    stdout: String,
    stderr: String,
    /// What this run wrote, in order.
    writes: Vec<Value>,
}

impl Run {
    fn json(&self) -> Value {
        serde_json::from_str(&self.stdout)
            .unwrap_or_else(|error| panic!("{error}: {}{}", self.stdout, self.stderr))
    }

    fn ok(self) -> Run {
        assert_eq!(self.exit, 0, "{}", self.stderr);
        self
    }

    /// The run refused, and wrote nothing at all.
    fn refused(self, what: &str) -> Run {
        assert_eq!(self.exit, 1, "{what}: {}{}", self.stdout, self.stderr);
        assert_eq!(self.writes, Vec::<Value>::new(), "{what}");
        assert!(self.stdout.is_empty(), "{what}: {}", self.stdout);
        self
    }

    fn argv(&self, words: [&str; 2]) -> Vec<&Value> {
        let of = |write: &&Value| write["argv"][0] == words[0] && write["argv"][1] == words[1];
        self.writes.iter().filter(of).collect()
    }
}

/// A synthetic tracker, in English or in Italian, that keeps what its runs write.
struct Tracker {
    state: PathBuf,
    responses: Value,
    language: &'static str,
}

impl Tracker {
    /// The tracker of the `task` cases, with no repo and with the issues its runs will create.
    fn new(label: &str, language: &'static str) -> Tracker {
        let state = prepare_state_dir(label);
        let source =
            workspace_root().join("fixtures/task/cases/status-comment-owner/responses.json");
        let mut responses: Value = read_json(&source);
        responses["cli"] = json!({
            "issue create": [
                format!("https://tracker.invalid/issues/{OBJECTIVE}\n"),
                format!("https://tracker.invalid/issues/{DECISION}\n"),
            ],
            "issue comment": format!("https://tracker.invalid/issues/{DECISION}#issuecomment-9900\n"),
        });
        for number in [OBJECTIVE, DECISION] {
            responses["issues"][number.to_string()] = json!({
                "id": format!("ISSUE_{number}"), "state": "OPEN", "subIssues": {"totalCount": 0},
                "comments": {"nodes": [], "pageInfo": {"hasNextPage": false, "endCursor": null}},
            });
            responses["nodes"][format!("ISSUE_{number}")] = json!({
                "projectItems": {"nodes": [{"id": format!("ITEM_{number}"), "project": {"id": "PROJECT_FIXTURE"}}]}
            });
        }
        let mut tracker = Tracker {
            state,
            responses,
            language,
        };
        for name in ["hedge", "garden", "lawn", "alpha"] {
            tracker.repo(name, None);
        }
        tracker
    }

    /// With the project made by `project new`, in a dossier of its own, with one product already.
    fn with_project(label: &str, language: &'static str) -> Tracker {
        let mut tracker = Tracker::new(label, language);
        let folder = tracker.dossier().display().to_string();
        tracker
            .run(&[
                "project",
                "new",
                "--id",
                PROJECT,
                "--title",
                "The hedge",
                "--folder",
                &folder,
                "--products",
                "old-lib",
                "--objective",
                "O.",
                "--definition-of-done",
                "D.",
            ])
            .ok();
        tracker
    }

    /// With the proposal open, and the memo written.
    fn with_proposal(label: &str) -> Tracker {
        let mut tracker = Tracker::with_project(label, "en");
        tracker
            .run(&["product", "propose", "--project", PROJECT])
            .ok();
        tracker
    }

    fn dossier(&self) -> PathBuf {
        self.state.join("hedge-dossier")
    }

    /// What GitHub says of `example/<name>`: `None` for no such repo.
    fn repo(&mut self, name: &str, body: Option<Value>) {
        self.responses["rest"][format!("GET repos/example/{name}")] = body.map_or_else(
            || json!({"error": "gh: Not Found (HTTP 404)\n"}),
            |body| json!({ "body": body }),
        );
    }

    fn issues(&mut self) -> &mut Vec<Value> {
        self.responses["issue_pages"][0]["repository"]["issues"]["nodes"]
            .as_array_mut()
            .expect("the open issues")
    }

    fn issue(&mut self, number: u64) -> &mut Value {
        self.issues()
            .iter_mut()
            .find(|issue| issue["number"] == number)
            .unwrap_or_else(|| panic!("no #{number}"))
    }

    fn body(&mut self, number: u64) -> String {
        self.issue(number)["body"].as_str().unwrap().to_owned()
    }

    fn comments(&mut self) -> &mut Vec<Value> {
        self.responses["issues"][DECISION.to_string()]["comments"]["nodes"]
            .as_array_mut()
            .expect("the comments")
    }

    fn say(&mut self, body: &str) {
        let id = 9900 + self.comments().len();
        self.comments().push(json!({
            "body": body, "databaseId": id, "createdAt": "2026-01-09T14:00:00Z",
            "url": format!("https://tracker.invalid/issues/{DECISION}#issuecomment-{id}"),
        }));
    }

    /// The memo as it is on the tracker.
    fn memo(&mut self) -> String {
        let comments = self.comments().clone();
        let bodies = comments
            .iter()
            .map(|comment| comment["body"].as_str().unwrap());
        last_memo(bodies).expect("a memo").to_owned()
    }

    /// The owner's answer as the app writes it: the option at `index` of the memo, with a reason.
    fn answer_in_the_app(&mut self, index: usize, why: Option<&str>, verdict: Verdict) {
        let memo = read_memo(&self.memo()).expect("the memo reads");
        let answer = Answer {
            option: Some(&memo.questions[0].options[index]),
            words: None,
            why,
        };
        let plan = decision::plan(Some(Status::Decision), false, verdict, &answer).unwrap();
        self.say(&sign(&plan.comment.unwrap(), SignatureRole::Owner, None));
    }

    fn products(&mut self) -> Vec<String> {
        Registry::parse(&self.body(OBJECTIVE)).products("example")
    }

    /// `regia <args>` on this tracker, which then has what the run wrote.
    fn run(&mut self, args: &[&str]) -> Run {
        let responses = self.state.join("responses.json");
        fs::write(&responses, self.responses.to_string()).expect("the responses");
        let before = writes_of_run(&self.state).len();
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        let launch = regia_exec::harness::launch(&regia_binary(), &args, &self.state);
        let (launch, _) = fixture_for_rust(launch, &responses, &self.state);
        let output = launch
            .env(&env_var("LANG"), self.language)
            .run()
            .expect("regia runs");
        let writes = writes_of_run(&self.state)[before..].to_vec();
        let exit = output.status.code().expect("an exit code");
        for write in &writes {
            self.apply(write);
        }
        Run {
            exit,
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            writes,
        }
    }

    fn create(&mut self, more: &[&str]) -> Run {
        let number = DECISION.to_string();
        let args = [&["product", "create", "--decision", &number], more].concat();
        self.run(&args)
    }

    /// A write of a run, as GitHub would keep it.
    fn apply(&mut self, write: &Value) {
        if write["mutation"] == "updateProjectV2ItemFieldValue" {
            let item = write["variables"].to_string();
            for number in [OBJECTIVE, DECISION] {
                if item.contains(&format!("ITEM_{number}\"")) {
                    let option = write["variables"]["o"].as_str().unwrap().to_owned();
                    self.set_status(number, &option);
                }
            }
            return;
        }
        let argv: Vec<&str> = write["argv"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let after = |name: &str| {
            let at = argv.iter().position(|arg| *arg == name)?;
            argv.get(at + 1).copied()
        };
        let stdin = write["stdin"].as_str().unwrap_or_default();
        // What the fixture makes the fake refuse did not happen.
        let words = argv.iter().take(2).copied().collect::<Vec<_>>().join(" ");
        if self.responses["cli"][&words].is_object() {
            return;
        }
        match argv.as_slice() {
            ["issue", "create", ..] => {
                let created = self
                    .issues()
                    .iter()
                    .any(|issue| issue["number"] == OBJECTIVE);
                let number = if created { DECISION } else { OBJECTIVE };
                let labels: Vec<Value> = argv
                    .windows(2)
                    .filter(|pair| pair[0] == "--label")
                    .map(|pair| json!({"name": pair[1]}))
                    .collect();
                let mut issue = self.issues()[0].clone();
                issue["number"] = json!(number);
                issue["title"] = json!(after("--title"));
                issue["body"] = json!(stdin);
                issue["labels"] = json!({ "nodes": labels });
                issue["parent"] = Value::Null;
                issue["projectItems"] = json!({"nodes": []});
                issue["subIssues"] = json!({"nodes": [], "totalCount": 0});
                self.issues().push(issue);
            }
            ["issue", "edit", number, ..] if after("--body-file").is_some() => {
                self.issue(number.parse().unwrap())["body"] = json!(stdin);
            }
            ["issue", "comment", ..] => self.say(stdin),
            ["repo", "create", full, ..] => {
                let name = full.split('/').next_back().unwrap().to_owned();
                let private = argv.contains(&"--private") && !argv.contains(&"--public");
                self.repo(&name, Some(json!({"full_name": full, "private": private})));
            }
            _ => {}
        }
    }

    fn set_status(&mut self, number: u64, option: &str) {
        let name = match option {
            "opt-c3" => "Approvato",
            INBOX_OPTION => "Inbox",
            DECISION_OPTION => "Decisione",
            DISCARDED_OPTION => "Scartato",
            other => panic!("a status the tests do not set: {other}"),
        };
        self.issue(number)["projectItems"] = json!({"nodes": [{
            "project": {"id": "PROJECT_FIXTURE"},
            "fieldValueByName": {"Status": {"name": name, "optionId": option}},
            "fieldValues": {"nodes": [{
                "field": {"id": "FIELD_FIXTURE", "name": "Status"}, "name": name, "optionId": option,
            }]},
        }]});
    }

    fn status(&mut self, number: u64) -> Value {
        self.issue(number)["projectItems"]["nodes"][0]["fieldValueByName"]["Status"]["optionId"]
            .clone()
    }
}

/// Acceptance 1: a new project, the proposal, the memo the app reads with three options, the answer A, one repo
/// created, private, and listed beside the product that was there. In the two languages.
#[test]
fn a_repo_is_proposed_answered_created_and_registered() {
    for language in ["it", "en"] {
        let mut tracker = Tracker::with_project(&format!("whole-{language}"), language);
        let proposed = tracker
            .run(&["product", "propose", "--project", PROJECT, "--json"])
            .ok();
        assert!(proposed.argv(["repo", "create"]).is_empty());
        let said = proposed.json();
        assert_eq!(
            (&said["decision"], &said["repo"], &said["opened"]),
            (&json!(DECISION), &json!(REPO), &json!(true)),
            "{said}"
        );
        // Its place: a ready task of the project, under the Objective, in Decision, and no more than one.
        let created = proposed.argv(["issue", "create"]);
        assert_eq!(created.len(), 1);
        let labels = created[0]["argv"].to_string();
        assert!(labels.contains("progetto:hedge") && labels.contains("maturità:pronto"));
        let linked = proposed
            .writes
            .iter()
            .find(|write| write["mutation"] == "addSubIssue");
        let linked = linked.expect("the parent")["variables"].to_string();
        assert!(
            linked.contains("ISSUE_9") && linked.contains("ISSUE_10"),
            "{linked}"
        );
        assert_eq!(tracker.status(DECISION), DECISION_OPTION);
        let last = proposed.writes.last().unwrap();
        assert_eq!(
            last["variables"]["o"], DECISION_OPTION,
            "the status is last"
        );
        // Its body: a whole spec, with the command to run already written.
        let body = tracker.body(DECISION);
        assert!(
            body.contains("regia product create --decision 10`"),
            "{body}"
        );
        for part in ["Target", "Change", "Constraints", "Ownership", "Acceptance"] {
            assert!(body.contains(&format!("**{part}:** ")), "{part}: {body}");
        }
        assert!(!body.contains("<N>") && !body.contains('$'), "{body}");
        // Its memo, as the app reads it.
        let memo = tracker.memo();
        assert!(memo.contains("ruolo=chat"), "{memo}");
        let read = read_memo(&memo).expect("the app reads the memo");
        let [question] = read.questions.as_slice() else {
            panic!("one question: {memo}")
        };
        let letters: Vec<&str> = question.options.iter().map(|o| o.letter.as_str()).collect();
        assert_eq!(letters, ["A", "B", "C"]);
        assert!(question.options[0].title.contains(REPO), "{memo}");
        assert_eq!(question.recommended.as_deref(), Some("A"));
        assert!(read.unread.is_empty() && read.skipped.is_empty(), "{memo}");
        assert!(read.fields.context.is_some() && read.fields.silence.is_some());

        tracker.answer_in_the_app(0, None, Verdict::Answer);
        let agents = tracker.dossier().join("AGENTS.md");
        assert!(!fs::read_to_string(&agents).unwrap().contains(REPO));
        let made = tracker.create(&["--json"]).ok();
        let repos = made.argv(["repo", "create"]);
        assert_eq!(repos.len(), 1, "{:?}", made.writes);
        let argv = repos[0]["argv"].as_array().unwrap();
        assert!(
            argv.contains(&json!("--private")) && argv.contains(&json!(REPO)),
            "{argv:?}"
        );
        assert!(!argv.contains(&json!("--public")), "{argv:?}");
        assert_eq!(made.argv(["repo", "edit"]).len(), 0);
        assert_eq!(tracker.products(), ["example/old-lib", REPO]);
        let said = made.json();
        assert_eq!(said["products"], json!(["example/old-lib", REPO]));
        assert_eq!(
            (&said["created"], &said["registered"]),
            (&json!(true), &json!(true))
        );
        assert_eq!(said["agents_md"]["outcome"], "realigned", "{said}");
        let agents = fs::read_to_string(&agents).unwrap();
        assert!(
            agents.contains("`example/old-lib`, `example/hedge`"),
            "{agents}"
        );

        // Again, and once the step has closed the task: it says so, and writes nothing.
        let again = tracker.create(&["--json"]).ok();
        assert_eq!(again.writes, Vec::<Value>::new());
        let said = again.json();
        assert_eq!(
            (&said["created"], &said["registered"]),
            (&json!(false), &json!(false))
        );
        tracker.close("COMPLETED");
        assert_eq!(tracker.create(&[]).ok().writes, Vec::<Value>::new());
    }
}

impl Tracker {
    /// The Decision closed: no longer among the open issues, and still read by its number.
    fn close(&mut self, reason: &str) {
        let mut issue = self.issue(DECISION).clone();
        self.issues().retain(|issue| issue["number"] != DECISION);
        issue["state"] = json!("CLOSED");
        issue["stateReason"] = json!(reason);
        let all = self.responses["all_pages"][0]["repository"]["issues"]["nodes"]
            .as_array_mut()
            .unwrap();
        all.retain(|issue| issue["number"] != DECISION);
        all.push(issue);
    }
}

fn relayed(role: SignatureRole, words: &str) -> String {
    sign(
        &format!("Decisione: {words}"),
        role,
        Some("fixture-session"),
    )
}

/// Acceptance 2, and the ways round it: nothing is created, and nothing is written, without the owner's yes. The same
/// tracker with a yes creates, which is the control of every case.
#[test]
fn nothing_is_created_without_the_owner_s_yes() {
    let owner = SignatureRole::Owner;
    let chat = relayed(SignatureRole::Chat, "A");
    let discarded = format!("A\n\n{}", decision::discarded_line());
    let none: &[&str] = &[];
    let cases: Vec<(&str, Vec<String>, &[&str])> = vec![
        ("no comment", vec![], none),
        ("signed by a chat", vec![chat.clone()], none),
        (
            "signed by a worker",
            vec![relayed(SignatureRole::Worker, "A")],
            none,
        ),
        (
            "signed by the orchestrator",
            vec![relayed(SignatureRole::Orchestrator, "A")],
            none,
        ),
        ("a consultation", vec!["Consultazione: A".into()], none),
        (
            "a consultation the owner signs",
            vec![sign("Consultazione: A", owner, None)],
            none,
        ),
        ("the answer C", vec![relayed(owner, "C")], none),
        (
            "the answer C, and a name",
            vec![relayed(owner, "C, hedge")],
            &["--name", "hedge"],
        ),
        (
            "B, with another name",
            vec![relayed(owner, "B) garden")],
            &["--name", "lawn"],
        ),
        (
            "B, with a part of the name",
            vec![relayed(owner, "B) garden-app")],
            &["--name", "garden"],
        ),
        (
            "B, and no name given",
            vec![relayed(owner, "B) garden")],
            none,
        ),
        (
            "A, with other words",
            vec![relayed(owner, "A, but not today")],
            none,
        ),
        (
            "A, with other words, and the name",
            vec![relayed(owner, "A, but not today")],
            &["--name", "hedge"],
        ),
        (
            "A, and another name given",
            vec!["A".into()],
            &["--name", "lawn"],
        ),
        (
            "a sentence that starts with A",
            vec!["A new name would be better".into()],
            none,
        ),
        (
            "A, then a doubt",
            vec!["A".into(), "wait, let me think".into()],
            none,
        ),
        ("A, then C", vec!["A".into(), "C".into()], none),
        (
            "the Decision discarded",
            vec![relayed(owner, &discarded)],
            none,
        ),
        (
            "the Decision discarded, and the name",
            vec![relayed(owner, &discarded)],
            &["--name", "hedge"],
        ),
        ("a signature cut", vec![chat.replace("-->", "")], none),
        (
            "words after a signature",
            vec![format!("{chat}\n\nok")],
            none,
        ),
        (
            "the name of someone else's",
            vec!["A".into()],
            &["--name", "someone/hedge"],
        ),
    ];
    let numbered: Vec<_> = cases.iter().enumerate().collect();
    let ran = in_threads(&numbered, |(at, (what, comments, more))| {
        let mut tracker = Tracker::with_proposal(&format!("no-yes-{at}"));
        for body in comments {
            tracker.say(body);
        }
        let refused = tracker.create(more).refused(what);
        assert!(!refused.stderr.trim().is_empty() && !refused.stderr.contains("product-"));
        assert_eq!(tracker.products(), ["example/old-lib"], "{what}");
        tracker.say("A");
        let yes = tracker.create(&[]);
        let created = yes.argv(["repo", "create"]).len();
        assert_eq!(created, 1, "{what}: {}", yes.stderr);
    });
    let failed: Vec<String> = ran.into_iter().filter_map(Result::err).collect();
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
}

/// An answer given before the memo is not an answer to it, and neither is one to another memo of the same issue.
#[test]
fn an_answer_to_another_question_creates_nothing() {
    let mut tracker = Tracker::with_proposal("before-the-memo");
    tracker.say("A");
    let answer = tracker.comments().pop().unwrap();
    tracker.comments().insert(0, answer);
    tracker.create(&[]).refused("an answer before the memo");

    let mut tracker = Tracker::with_proposal("another-memo");
    tracker.say(
        "**Decisione richiesta: delete `example/hedge`?**\n- **Opzioni:** A) delete it · B) keep it · C) wait\n- **Consiglio:** B",
    );
    tracker.say("A");
    tracker.create(&[]).refused("another memo");
    tracker
        .create(&["--name", "hedge"])
        .refused("another memo, with the name");

    // A Decision of the project that proposes no repo: #5 of the fixture has comments, and an answer A of the owner.
    tracker
        .run(&["product", "create", "--decision", "5"])
        .refused("another Decision");
    tracker
        .run(&["product", "create", "--decision", "9"])
        .refused("the Objective");
}

/// The owner's letter answers the proposal they read: moved to another project, with another repo in the memo alone or
/// with no status, it creates nothing.
#[test]
fn a_proposal_that_changed_after_the_answer_creates_nothing() {
    let mut tracker = Tracker::with_proposal("changed-project");
    tracker.say("A");
    tracker.issue(DECISION)["labels"]["nodes"] = json!([{"name": "progetto:alpha"}]);
    tracker.create(&[]).refused("moved to another project");

    let mut tracker = Tracker::with_proposal("changed-memo");
    tracker.say("A");
    let memo = tracker.memo().replace(REPO, "example/garden");
    tracker.comments()[0]["body"] = json!(memo);
    tracker.create(&[]).refused("another repo in the memo");

    let mut tracker = Tracker::with_proposal("no-status");
    tracker.say("A");
    tracker.issue(DECISION)["projectItems"] = json!({"nodes": []});
    tracker.create(&[]).refused("no status");
}

/// A Decision that was discarded with its status alone, or closed, creates nothing, whatever was answered.
#[test]
fn a_decision_discarded_or_closed_creates_nothing() {
    let mut tracker = Tracker::with_proposal("discarded");
    tracker.say("A");
    tracker.set_status(DECISION, DISCARDED_OPTION);
    tracker.create(&[]).refused("discarded, still open");
    for (reason, label) in [("NOT_PLANNED", "not-planned"), ("COMPLETED", "completed")] {
        let mut tracker = Tracker::with_proposal(&format!("closed-{label}"));
        tracker.say("A");
        tracker.close(reason);
        tracker.create(&[]).refused(reason);
    }
}

#[test]
fn the_name_the_owner_wrote_is_the_one_created() {
    for (label, body, name) in [
        ("b", relayed(SignatureRole::Owner, "B) garden"), "garden"),
        (
            "a-other",
            relayed(SignatureRole::Owner, "A, but call it garden."),
            "garden",
        ),
        (
            "by-hand",
            "B: `example/garden`, thanks".to_owned(),
            "example/garden",
        ),
    ] {
        let mut tracker = Tracker::with_proposal(&format!("name-{label}"));
        tracker.say(&body);
        tracker.create(&[]).refused("the name is not given");
        let made = tracker.create(&["--name", name]).ok();
        assert_eq!(
            made.argv(["repo", "create"])[0]["argv"][2],
            "example/garden"
        );
        assert_eq!(tracker.products(), ["example/old-lib", "example/garden"]);
    }
    // The app's answer with a reason: whoever runs the command reads it, and says the name its option shows.
    let mut tracker = Tracker::with_proposal("name-reason");
    tracker.answer_in_the_app(0, Some("it is time"), Verdict::Answer);
    let refused = tracker.create(&[]).refused("a reason to read");
    assert!(refused.stderr.contains("it is time"), "{}", refused.stderr);
    tracker.create(&["--name", "hedge"]).ok();
    assert_eq!(tracker.products(), ["example/old-lib", REPO]);
}

/// Acceptance 3: the repo made and the registry not written; the second run registers it and makes none. A repo of that
/// name that is public, or that GitHub gives under another name, is refused with nothing written.
#[test]
fn a_run_that_stopped_half_way_is_finished() {
    let mut tracker = Tracker::with_proposal("half-way");
    tracker.say("A");
    // An answer that is no text makes the fake fail after it has logged the call.
    tracker.responses["cli"]["issue edit"] = json!({"fails": true});
    let first = tracker.create(&[]);
    assert_eq!(first.exit, 1);
    assert_eq!(first.argv(["repo", "create"]).len(), 1);
    assert_eq!(tracker.products(), ["example/old-lib"]);
    tracker.responses["cli"]["issue edit"] = json!("");
    let second = tracker.create(&["--json"]).ok();
    assert!(
        second.argv(["repo", "create"]).is_empty(),
        "{:?}",
        second.writes
    );
    let said = second.json();
    assert_eq!(
        (&said["created"], &said["registered"]),
        (&json!(false), &json!(true))
    );
    assert_eq!(tracker.products(), ["example/old-lib", REPO]);

    for (label, found) in [
        ("public", json!({"full_name": REPO, "private": false})),
        (
            "given-away",
            json!({"full_name": "someone/hedge", "private": true}),
        ),
        (
            "renamed",
            json!({"full_name": "example/hedge-old", "private": true}),
        ),
        ("silent", json!({"full_name": REPO})),
    ] {
        let mut tracker = Tracker::with_proposal(&format!("found-{label}"));
        tracker.say("A");
        tracker.repo("hedge", Some(found));
        tracker.create(&[]).refused(label);
    }
    // GitHub that does not answer is not a repo that is not there.
    let mut tracker = Tracker::with_proposal("found-error");
    tracker.say("A");
    tracker.responses["rest"]["GET repos/example/hedge"] = json!({"error": "gh: HTTP 502\n"});
    tracker.create(&[]).refused("no answer from GitHub");
}

/// The Objective read again after the repo is made: a product written in the meantime stays.
#[test]
fn a_product_added_while_the_repo_was_made_is_kept() {
    let mut tracker = Tracker::with_proposal("meantime");
    tracker.say("A");
    let mut later = tracker.issue(OBJECTIVE).clone();
    let body = tracker.body(OBJECTIVE);
    later["body"] = json!(body.replace("example/old-lib", "example/old-lib, example/new-lib"));
    // The issue read alone is the one of this list, which the read of the open issues does not see.
    tracker.responses["all_pages"][0]["repository"]["issues"]["nodes"]
        .as_array_mut()
        .unwrap()
        .push(later);
    tracker.create(&[]).ok();
    assert_eq!(
        tracker.products(),
        ["example/old-lib", "example/new-lib", REPO]
    );
}

/// A registry the repo cannot be added to without losing something stops the command before the repo.
#[test]
fn a_registry_that_does_not_read_stops_the_command_before_the_repo() {
    let key = registry_key("products");
    for (label, line) in [
        ("unreadable", format!("{key}: example/old-lib, not a repo")),
        (
            "twice",
            format!("{key}: example/old-lib\n{key}: example/other"),
        ),
    ] {
        let mut tracker = Tracker::with_proposal(&format!("registry-{label}"));
        tracker.say("A");
        let body = tracker.body(OBJECTIVE);
        let written = format!("{key}: example/old-lib");
        assert!(body.contains(&written), "{body}");
        tracker.issue(OBJECTIVE)["body"] = json!(body.replace(&written, &line));
        tracker.create(&[]).refused(label);
    }
}

/// The proposal: refused before any write, found when it is open, and finished when a run left it half done.
#[test]
fn a_proposal_is_opened_once_and_finished_if_it_was_left_half_done() {
    let propose = ["product", "propose", "--project", PROJECT];
    let mut tracker = Tracker::with_project("propose-once", "en");
    tracker.repo("hedge", Some(json!({"full_name": REPO, "private": true})));
    tracker.run(&propose).refused("the repo exists");
    let long = "x".repeat(90);
    tracker.repo(&long, None);
    for name in [
        long.as_str(),
        "someone/garden",
        "a b",
        "garden.git",
        "..",
        "-x",
    ] {
        let name = format!("--name={name}");
        tracker
            .run(&[&propose[..], &[name.as_str()]].concat())
            .refused(&name);
    }
    tracker
        .run(&["product", "propose", "--project", "nowhere"])
        .refused("an unknown project");

    let named = [&propose[..], &["--name", "garden", "--json"]].concat();
    let first = tracker.run(&named).ok().json();
    assert_eq!(first["repo"], "example/garden");
    let again = tracker.run(&[&propose[..], &["--json"]].concat()).ok();
    assert_eq!(again.writes, Vec::<Value>::new());
    let said = again.json();
    assert_eq!(
        (
            &said["decision"],
            &said["repo"],
            &said["opened"],
            &said["completed"]
        ),
        (
            &json!(DECISION),
            &json!("example/garden"),
            &json!(false),
            &json!(false)
        )
    );

    // Stopped at the body, at the memo, and at the status.
    for (label, words) in [("edit", "issue edit"), ("comment", "issue comment")] {
        let mut tracker = Tracker::with_project(&format!("propose-half-{label}"), "en");
        let before = tracker.responses["cli"][words].clone();
        tracker.responses["cli"][words] = json!({"fails": true});
        let half = tracker.run(&propose);
        assert_eq!(half.exit, 1, "{label}");
        assert!(half.stderr.contains("#10"), "{}", half.stderr);
        assert_eq!(tracker.status(DECISION), Value::Null, "{label}");
        tracker.responses["cli"][words] = before;
        finished(&mut tracker, label);
    }
    let mut tracker = Tracker::with_project("propose-half-status", "en");
    tracker.responses["mutation_errors"] = json!({"updateProjectV2ItemFieldValue": [
        {"when": {"o": DECISION_OPTION}, "message": "refused"}
    ]});
    assert_eq!(tracker.run(&propose).exit, 1);
    // The Project gives its first status to an issue that enters it.
    tracker.set_status(DECISION, INBOX_OPTION);
    tracker.responses["mutation_errors"] = Value::Null;
    finished(&mut tracker, "status");
}

/// The proposal of `tracker`, left half done, is finished by a second run: one issue, one memo, in Decision, and the
/// owner's yes creates the repo.
fn finished(tracker: &mut Tracker, label: &str) {
    let run = tracker
        .run(&["product", "propose", "--project", PROJECT, "--json"])
        .ok();
    assert!(run.argv(["issue", "create"]).is_empty(), "{label}");
    let said = run.json();
    assert_eq!(
        (&said["opened"], &said["completed"]),
        (&json!(false), &json!(true))
    );
    assert_eq!(tracker.comments().len(), 1, "{label}: one memo");
    assert_eq!(tracker.status(DECISION), DECISION_OPTION, "{label}");
    assert!(!tracker.body(DECISION).contains("<N>"), "{label}");
    tracker.say("A");
    tracker.create(&[]).ok();
    assert_eq!(tracker.products(), ["example/old-lib", REPO], "{label}");
}

/// Wrong arguments are the parser's: 2, and no call.
#[test]
fn a_wrong_argument_exits_with_2() {
    let mut tracker = Tracker::new("arguments", "en");
    for args in [
        &["product"][..],
        &["product", "propose"],
        &["product", "create"],
        &["product", "create", "--decision", "0"],
        &["product", "create", "--decision", "x"],
        &["product", "create", "--decision", "10", "--public"],
        &[
            "product",
            "propose",
            "--project",
            "hedge",
            "--visibility",
            "public",
        ],
    ] {
        let run = tracker.run(args);
        assert_eq!(
            (run.exit, run.writes.len()),
            (2, 0),
            "{args:?}: {}",
            run.stderr
        );
    }
}

/// A text of several paragraphs that starts with a dash, in the line ends of Windows, as an editor leaves it in a file.
const OBJECTIVE_TEXT: &str =
    "- one path for the readers\n\nA second paragraph, with «è» and \"quotes\".\n\n  * indented";
const DONE_TEXT: &str = "--done when\n\nit is done.";

/// `project-new-scaffold` with the two texts of [`OBJECTIVE_TEXT`] and [`DONE_TEXT`]: on the line, or in two files.
fn new_project(from_files: bool) -> Case {
    let mut case = Case::named("project-new-scaffold");
    let option = |name: &str, text: &str| {
        if from_files {
            // Relative to the folder the binary starts in, the caller's.
            vec![format!("{name}-file"), format!("{}.md", &name[2..])]
        } else {
            vec![format!("{name}={text}")]
        }
    };
    let mut args = Vec::new();
    let mut given = case.spec.args.iter();
    while let Some(arg) = given.next() {
        let text = match arg.as_str() {
            "--objective" => OBJECTIVE_TEXT,
            "--definition-of-done" => DONE_TEXT,
            _ => {
                args.push(arg.clone());
                continue;
            }
        };
        given.next();
        args.extend(option(arg, text));
    }
    case.spec.args = args;
    let crlf = |text: &str| format!("\u{feff}{}\r\n", text.replace('\n', "\r\n"));
    case.spec.files = [
        ("objective.md".to_owned(), crlf(OBJECTIVE_TEXT)),
        ("definition-of-done.md".to_owned(), crlf(DONE_TEXT)),
    ]
    .into_iter()
    .collect();
    case
}

/// The body of the Objective a run wrote.
fn objective_of(writes: &[Value]) -> String {
    let created = writes
        .iter()
        .find(|write| write["argv"][0] == "issue" && write["argv"][1] == "create");
    created.expect("the Objective")["stdin"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn at(engine: &str) -> (String, OsString) {
    (env_var("ENGINE"), engine.into())
}

/// Acceptance 4: natively the two texts from a file give the Objective the body of the two on the line; through the
/// facade the prototype is started with the argv of the two on the line.
#[test]
fn the_texts_from_a_file_are_those_on_the_line() {
    let native = |label: &str, from_files: bool| {
        let run = run_case_on_dossier(label, &new_project(from_files), |_| vec![at("rust")]);
        assert_eq!(run.exit, Some(0), "{}", run.stderr);
        objective_of(&run.writes)
    };
    let inline = native("texts-inline", false);
    assert!(
        inline.contains(OBJECTIVE_TEXT) && inline.contains(DONE_TEXT),
        "{inline}"
    );
    assert_eq!(native("texts-files", true), inline);

    for from_files in [false, true] {
        let case = new_project(from_files);
        let mut replay = Replay::of(&case);
        for (option, text) in [("--obiettivo", OBJECTIVE_TEXT), ("--fatto", DONE_TEXT)] {
            let at = replay.argv.iter().position(|arg| arg == option).unwrap();
            replay.argv.splice(at..at + 2, [format!("{option}={text}")]);
        }
        let run = run_case(&format!("texts-facade-{from_files}"), &case, |state| {
            let mut env: Vec<(String, OsString)> = replay_prototype(state, &replay)
                .into_iter()
                .map(|(name, path)| (name, path.into()))
                .collect();
            env.push(at("python"));
            env
        });
        // The stand-in refuses any other argv, with an exit code of its own.
        assert_eq!(run.exit, Some(0), "files: {from_files}: {}", run.stderr);
    }
}

/// A file that is missing or empty, and a text given twice, stop `project new` before any call, on both engines.
#[test]
fn a_text_that_cannot_be_taken_from_its_file_stops_the_command_before_any_call() {
    let done = ["--definition-of-done", "D."];
    for (label, args) in [
        ("missing", &["--objective-file", "nowhere.md"][..]),
        ("empty", &["--objective-file", "empty.md"]),
        ("bytes", &["--objective-file=bytes.md"]),
        (
            "both",
            &["--objective", "O.", "--objective-file", "text.md"],
        ),
        (
            "both-joined",
            &["--objective-file=text.md", "--objective=O."],
        ),
        (
            "twice",
            &["--objective-file", "text.md", "--objective-file", "text.md"],
        ),
        ("no-name", &["--objective-file="]),
    ] {
        for engine in ["rust", "python"] {
            let tracker = Tracker::new(&format!("text-{label}-{engine}"), "en");
            fs::write(tracker.state.join("empty.md"), "\u{feff} \r\n\r\n").unwrap();
            fs::write(tracker.state.join("bytes.md"), [0xff, 0xfe]).unwrap();
            fs::write(tracker.state.join("text.md"), "O.").unwrap();
            let responses = tracker.state.join("responses.json");
            fs::write(&responses, tracker.responses.to_string()).unwrap();
            let args: Vec<String> = ["project", "new", "--id", "eta", "--title", "t"]
                .iter()
                .chain(args)
                .chain(&done)
                .map(|arg| (*arg).to_owned())
                .collect();
            let launch = regia_exec::harness::launch(&regia_binary(), &args, &tracker.state);
            let (launch, log) = fixture_for_rust(launch, &responses, &tracker.state);
            let output = launch
                .env(&env_var("ENGINE"), engine)
                .env(&env_var("LANG"), "en")
                .run()
                .expect("regia runs");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(output.status.code(), Some(1), "{label} {engine}: {stderr}");
            assert!(stderr.contains("--objective"), "{label} {engine}: {stderr}");
            assert!(!log.exists(), "{label} {engine}: gh was called");
        }
    }
}

/// Acceptance 4 on the prototype itself: the body its Objective gets from the two files is the native one's.
#[test]
#[ignore = "needs a copy of the prototype in REGIA_HOME"]
fn the_prototype_writes_the_objective_of_the_texts_from_a_file() {
    let home = std::env::var_os(prototype_env_var("HOME")).expect("a copy of the prototype");
    let native = run_case_on_dossier("texts-cross-native", &new_project(true), |_| {
        vec![at("rust"), (env_var("LANG"), "it".into())]
    });
    let native = objective_of(&native.writes);
    assert!(native.contains(OBJECTIVE_TEXT), "{native}");
    for from_files in [false, true] {
        let label = format!("texts-cross-python-{from_files}");
        let run = run_case_on_dossier(&label, &new_project(from_files), |state| {
            let shim = prototype_at_fixture_now(state, home.as_ref());
            vec![
                at("python"),
                (prototype_env_var("HOME"), shim.into()),
                ("PATH".to_owned(), regia_conformance::path_with_fake_gh()),
                (
                    regia_conformance::responses_var(),
                    regia_conformance::placed_responses(
                        &new_project(false).responses_path(),
                        state,
                        &regia_conformance::dossier_dir(state),
                    )
                    .into(),
                ),
                (
                    regia_conformance::writes_var(),
                    regia_conformance::writes_log(state).into(),
                ),
            ]
        });
        assert_eq!(run.exit, Some(0), "{}", run.stderr);
        assert_eq!(objective_of(&run.writes), native, "files: {from_files}");
    }
}

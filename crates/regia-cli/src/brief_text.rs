//! The brief's text for people (#450), in the prototype's order: what the controller left, the warning on Codex's
//! token, the dossiers to fix, the commitments outside the tracker, the graph's warnings and the due dates it ignored,
//! the last standup; then the queue's sections and the counts by project. Every entry of the JSON has its line, in the
//! catalog's words; what others wrote (titles, folders, reasons, prompts) stands beside them.

use regia_core::{
    Brief, BriefTask, ControllerWarnings, DossierProblem, DossierWarning, IssueState, Standup,
    UNSET_STATUS,
};
use regia_i18n::{Arg, Catalog};
use serde_json::{Map, Value};

use crate::{check, numbers};

/// The brief's lines. `codex` is the warning on Codex's token in the catalog's language; without it the JSON's
/// sentence stands.
pub(crate) fn lines(brief: &Brief, codex: Option<&str>, catalog: &Catalog) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(controller) = &brief.controller {
        controller_lines(controller, catalog, &mut out);
    }
    if let Some(warning) = codex.or(brief.codex_token.as_deref()) {
        out.push(format!(
            "== {}",
            catalog.message_with("brief-codex", "warning", warning)
        ));
    }
    if !brief.dossier.is_empty() {
        out.push(format!("== {}", catalog.message("brief-dossiers")));
        out.extend(
            brief
                .dossier
                .iter()
                .map(|warning| format!("  ! {}", dossier_line(warning, catalog))),
        );
    }
    if !brief.outside_tracker.is_empty() {
        out.push(format!("== {}", catalog.message("brief-offtracker")));
        for (project, section) in &brief.outside_tracker.0 {
            out.extend(
                section
                    .items
                    .iter()
                    .map(|finding| format!("  {}", check::line(finding))),
            );
            if section.more > 0 {
                out.push(format!(
                    "  {project}: {}",
                    catalog
                        .message_args("brief-offtracker-more", &[("n", Arg::Number(section.more))])
                ));
            }
        }
    }
    if let Some(graph) = &brief.graph {
        for cycle in &graph.cycles {
            out.push(format!(
                "  ! {}",
                catalog.message_with("brief-cycle", "reason", &numbers(cycle))
            ));
        }
        if !graph.truncated.is_empty() {
            out.push(format!(
                "  ! {}",
                catalog.message_with("brief-truncated", "reason", &numbers(&graph.truncated))
            ));
        }
        for (child, parent) in &graph.children_waiting {
            out.push(format!(
                "  ! {}",
                catalog.message_args(
                    "brief-child-waits",
                    &[
                        ("child", Arg::Number(*child)),
                        ("parent", Arg::Number(*parent))
                    ]
                )
            ));
        }
    }
    for due in &brief.due_ignored {
        out.push(format!(
            "  ! {} {}",
            catalog.message_with("brief-due-ignored", "n", &due.number.to_string()),
            due.value
        ));
    }
    if let Some(standup) = &brief.standup {
        out.push(standup_line(standup, catalog));
    }
    // A task that needs a session shows there, not twice.
    let short: Vec<&BriefTask> = brief
        .waiting_on_owner
        .iter()
        .filter(|entry| !brief.session.contains(entry))
        .collect();
    section(&mut out, "brief-waiting", &short, true, catalog);
    if !brief.session.is_empty() {
        let session: Vec<&BriefTask> = brief.session.iter().collect();
        section(&mut out, "brief-session", &session, true, catalog);
    }
    let ready: Vec<&BriefTask> = brief.ready.iter().collect();
    section(&mut out, "brief-ready", &ready, true, catalog);
    // The tasks in progress carry their due date, not the graph's measures: the prototype's.
    let running: Vec<&BriefTask> = brief.in_progress.iter().collect();
    section(&mut out, "brief-in-progress", &running, false, catalog);
    out.push(format!("== {}", catalog.message("brief-by-project")));
    for (project, counts) in &brief.by_project {
        let counts: Vec<String> = counts
            .iter()
            .map(|(status, count)| format!("{} {count}", status_word(status, catalog)))
            .collect();
        out.push(format!("  {project}: {}", counts.join(", ")));
    }
    out
}

fn section(out: &mut Vec<String>, id: &str, tasks: &[&BriefTask], graph: bool, catalog: &Catalog) {
    out.push(format!("== {}", catalog.message(id)));
    if tasks.is_empty() {
        out.push(format!("  {}", catalog.message("brief-nothing")));
    }
    out.extend(
        tasks
            .iter()
            .map(|entry| format!("  {}", task_line(entry, graph, catalog))),
    );
}

/// A status by its contract id, in the catalog's words; a task without one, as the prototype marks it.
fn status_word(id: &str, catalog: &Catalog) -> String {
    if id == UNSET_STATUS {
        "—".to_owned()
    } else {
        catalog.message(&format!("state-{id}"))
    }
}

/// `#<n> [<status>] <title>`, its maturity, its open blockers and its parent, then the graph's measures and its due
/// date.
fn task_line(entry: &BriefTask, graph: bool, catalog: &Catalog) -> String {
    let task = &entry.task;
    let mut flags = Vec::new();
    if let Some(maturity) = task.maturity {
        flags.push(catalog.message(&format!("maturity-{}", maturity.id())));
    }
    let open: Vec<String> = task
        .blocked_by
        .iter()
        .filter(|(_, state)| *state == IssueState::Open)
        .map(|(number, _)| format!("#{number}"))
        .collect();
    if !open.is_empty() {
        flags.push(catalog.message_with("brief-blocked-by", "tasks", &open.join(",")));
    }
    if let Some(parent) = task.parent {
        flags.push(catalog.message_with("brief-parent", "n", &parent.to_string()));
    }
    let extra = if flags.is_empty() {
        String::new()
    } else {
        format!("  ({})", flags.join("; "))
    };
    let status = task.status.map_or_else(
        || "—".to_owned(),
        |status| status_word(status.id(), catalog),
    );
    let mut line = format!("#{:<4} [{status}] {}{extra}", task.number, task.title);
    if graph {
        line.push_str(&graph_suffix(entry, catalog));
    }
    line.push_str(&due_suffix(entry, catalog));
    line
}

/// `  · unblocks 7 (9 with Inbox and Proposals) · chain 4`, the total only when it differs; `  · in a cycle` for a
/// task in one; nothing for a task that unblocks nothing.
fn graph_suffix(entry: &BriefTask, catalog: &Catalog) -> String {
    let Some(metrics) = &entry.metrics else {
        return String::new();
    };
    if metrics.cycle {
        return format!("  · {}", catalog.message("queue-cycle"));
    }
    let unblocks = metrics.unblocks.unwrap_or(0);
    let total = metrics
        .unblocks_total
        .filter(|total| *total != 0)
        .unwrap_or(unblocks);
    if total == 0 {
        return String::new();
    }
    let measure = if total == unblocks {
        catalog.message_args("queue-unlocks", &[("n", Arg::Number(unblocks))])
    } else {
        catalog.message_args(
            "queue-unlocks-total",
            &[("n", Arg::Number(unblocks)), ("total", Arg::Number(total))],
        )
    };
    let chain = catalog.message_args(
        "queue-chain",
        &[("n", Arg::Number(metrics.chain.unwrap_or(0)))],
    );
    format!("  · {measure} · {chain}")
}

/// `  · due 12/01` for a due date close by, `  · overdue since 12/01` for one gone, nothing otherwise.
fn due_suffix(entry: &BriefTask, catalog: &Catalog) -> String {
    let Some(due) = entry.due.due else {
        return String::new();
    };
    let id = if entry.due.overdue {
        "queue-overdue"
    } else if entry.due.due_soon {
        "queue-due"
    } else {
        return String::new();
    };
    let day = due.format("%d/%m").to_string();
    format!("  · {}", catalog.message_with(id, "day", &day))
}

/// A value of the controller's files as text: a string as it is, a number or a truth as JSON writes them; nothing for
/// what Python holds false (null, an empty string, zero, false) or for a list or an object.
fn shown(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Number(number) if number.as_f64().is_some_and(|x| x != 0.0) => {
            Some(number.to_string())
        }
        Value::Bool(true) => Some("true".to_owned()),
        _ => None,
    }
}

/// `label: value` for each field that has one, joined after the line's head.
fn fields(catalog: &Catalog, pairs: &[(&str, Option<String>)]) -> String {
    pairs
        .iter()
        .filter_map(|(label, value)| {
            value
                .as_ref()
                .map(|value| format!(" · {}: {value}", catalog.message(label)))
        })
        .collect()
}

/// `(a, b)` of the parts that are there; nothing when none is.
fn parenthesis(parts: &[Option<String>]) -> String {
    let parts: Vec<&str> = parts.iter().flatten().map(String::as_str).collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!(" ({})", parts.join(", "))
    }
}

fn controller_lines(controller: &ControllerWarnings, catalog: &Catalog, out: &mut Vec<String>) {
    out.push(format!("== {}", catalog.message("brief-controller")));
    if let Some(when) = controller
        .last_round
        .as_str()
        .filter(|when| !when.is_empty())
    {
        let id = if controller.stale {
            "brief-controller-stale"
        } else {
            "brief-controller-round"
        };
        out.push(format!("  {}", catalog.message_with(id, "when", when)));
    }
    if let Some(budget) = &controller.budget {
        out.push(format!("  ! {}", budget_line(budget, catalog)));
    }
    for entry in &controller.to_open {
        let what = |key: &str| shown(entry.get(key));
        out.push(format!(
            "  ! {} {}{}{}",
            catalog.message("brief-controller-open"),
            what("name").unwrap_or_default(),
            parenthesis(&[what("day"), what("outcome")]),
            fields(
                catalog,
                &[
                    ("brief-where", what("folder")),
                    ("brief-prompt", what("prompt")),
                    ("brief-why", what("reason")),
                ]
            )
        ));
    }
    for held in &controller.held_by_previous {
        out.push(format!(
            "  ! {} {}{}: {}",
            catalog.message("brief-controller-held"),
            held.name,
            parenthesis(&[shown(Some(&held.day))]),
            catalog.message_with(
                "brief-controller-held-why",
                "day",
                &shown(Some(&held.open_since)).unwrap_or_default()
            )
        ));
    }
    for entry in &controller.to_resume {
        let what = |key: &str| shown(entry.get(key));
        // How to resume it: the controller's words, else the host's command, else why it stopped (#476/V6).
        let how = what("how").or_else(|| what("host_command"));
        let why = how.is_none().then(|| what("reason")).flatten();
        out.push(format!(
            "  ! {} {}{}",
            catalog.message("brief-controller-resume"),
            what("project").unwrap_or_default(),
            fields(
                catalog,
                &[
                    ("brief-session-id", what("session")),
                    ("brief-resumes", what("resumes")),
                    ("brief-how", how),
                    ("brief-why", why),
                ]
            )
        ));
    }
}

/// The quota unknown for some runs, since when, and why.
fn budget_line(budget: &Map<String, Value>, catalog: &Catalog) -> String {
    let rounds = budget.get("rounds");
    let count = rounds.and_then(Value::as_u64);
    let text = rounds.map(Value::to_string).unwrap_or_default();
    let rounds = count.map_or(Arg::Text(&text), Arg::Number);
    let mut line = catalog.message_args("brief-controller-budget", &[("rounds", rounds)]);
    if let Some(since) = shown(budget.get("since")) {
        line.push(' ');
        line.push_str(&catalog.message_with("brief-controller-budget-since", "when", &since));
    }
    line.push_str(&fields(
        catalog,
        &[("brief-why", shown(budget.get("reason")))],
    ));
    line
}

/// `<project> (<folder>): <what is wrong>`, with the branch, the repo, the task and the detail when they are there.
fn dossier_line(warning: &DossierWarning, catalog: &Catalog) -> String {
    let unpushed = |n: u64| catalog.message_args("dossier-unpushed", &[("n", Arg::Number(n))]);
    let ahead = warning.ahead.filter(|n| *n > 0);
    let mut what = match warning.problem {
        DossierProblem::NotPushed => {
            let mut what = unpushed(warning.ahead.unwrap_or(0));
            if let Some(branch) = &warning.branch {
                what.push_str(&format!(
                    " {} {branch}",
                    catalog.message("dossier-on-branch")
                ));
            }
            what
        }
        DossierProblem::BranchNotPushed => {
            let mut what = catalog.message("dossier-branch-not-pushed");
            if let Some(branch) = &warning.branch {
                what.push_str(&format!(": {branch}"));
            }
            if let Some(repo) = &warning.repo {
                what.push_str(&format!(
                    " {}",
                    catalog.message_with("brief-dossier-repo", "repo", repo)
                ));
            }
            if let Some(Some(task)) = warning.task {
                what.push_str(&format!(" (#{task})"));
            }
            let mut state = Vec::new();
            if warning.never_pushed == Some(true) {
                state.push(catalog.message("brief-dossier-never-pushed"));
            }
            state.extend(ahead.map(unpushed));
            if warning.expected {
                state.push(catalog.message("brief-dossier-expected"));
            }
            if !state.is_empty() {
                what.push_str(&format!(" · {}", state.join(" · ")));
            }
            what
        }
        DossierProblem::ProductWithoutClone => {
            let mut what = catalog.message("dossier-product-without-clone");
            if let Some(repo) = &warning.repo {
                what.push_str(&format!(": {repo}"));
            }
            let site = if warning.site_declared {
                "brief-dossier-clone-site"
            } else {
                "brief-dossier-clone-beside"
            };
            what.push_str(&format!(" · {}", catalog.message(site)));
            what
        }
        problem => {
            let id = match problem {
                DossierProblem::FolderMissing => "dossier-missing",
                DossierProblem::NotARepo => "dossier-not-repo",
                DossierProblem::DetachedHead => "dossier-detached",
                DossierProblem::NoRemote => "dossier-noremote",
                DossierProblem::NoUpstream => "dossier-no-upstream",
                _ => "dossier-git-failed",
            };
            match &warning.repo {
                Some(repo) => format!("{repo}: {}", catalog.message(id)),
                None => catalog.message(id),
            }
        }
    };
    if let Some(detail) = &warning.detail {
        what.push_str(&format!(" ({detail})"));
    }
    format!(
        "{} ({}): {what}",
        warning.project.as_deref().unwrap_or("—"),
        warning.folder
    )
}

/// `== Standup of <day>: <outcome> · <audio, or the folder without it>`.
fn standup_line(standup: &Standup, catalog: &Catalog) -> String {
    let file = match &standup.audio {
        Value::String(audio) if !audio.is_empty() => audio.as_str(),
        _ => standup.folder.as_str(),
    };
    format!(
        "== {} {} · {file}",
        catalog.message_with("brief-standup", "date", &standup.date),
        catalog.message(&format!("brief-standup-{}", standup.outcome.id()))
    )
}

#[cfg(test)]
mod tests {
    use regia_core::{
        CheckId, DueMark, Finding, GraphWarnings, HeldChat, IgnoredDue, Maturity, Metrics,
        OutsideTracker, StandupOutcome, Status, Task,
    };
    use regia_i18n::Language;
    use serde_json::json;

    use super::*;

    fn task(number: u64, status: Status) -> Task {
        Task {
            number,
            title: format!("Task {number}"),
            state: IssueState::Open,
            state_reason: None,
            status: Some(status),
            project: Some("alpha".to_owned()),
            project_field: None,
            maturity: None,
            objective: false,
            labels: Vec::new(),
            parent: None,
            sub_issues: Vec::new(),
            blocked_by: Vec::new(),
            blocked_by_total: 0,
            url: format!("https://github.com/example/tracker/issues/{number}"),
            updated_at: "2026-01-01T00:00:00Z".to_owned(),
            created_at: None,
            closed_at: None,
            due: None,
        }
    }

    fn entry(task: Task, metrics: Option<Metrics>, due: DueMark) -> BriefTask {
        BriefTask { task, metrics, due }
    }

    fn empty() -> Brief {
        Brief {
            waiting_on_owner: Vec::new(),
            ready: Vec::new(),
            in_progress: Vec::new(),
            by_project: std::collections::BTreeMap::new(),
            session: Vec::new(),
            graph: None,
            due_ignored: Vec::new(),
            controller: None,
            codex_token: None,
            dossier: Vec::new(),
            outside_tracker: OutsideTracker::default(),
            standup: None,
            not_ported: Vec::new(),
        }
    }

    fn map(value: Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    fn full() -> Brief {
        let mut brief = empty();
        let mut decision = task(12, Status::Decision);
        decision.maturity = Some(Maturity::Ready);
        decision.blocked_by = vec![(3, IssueState::Open), (4, IssueState::Closed)];
        decision.parent = Some(2);
        brief.waiting_on_owner = vec![entry(
            decision,
            Some(Metrics {
                unblocks: Some(7),
                unblocks_total: Some(9),
                chain: Some(4),
                cycle: false,
            }),
            DueMark {
                due: chrono::NaiveDate::from_ymd_opt(2026, 1, 12),
                due_soon: true,
                overdue: false,
            },
        )];
        brief.in_progress = vec![entry(
            task(20, Status::InProgress),
            None,
            DueMark {
                due: chrono::NaiveDate::from_ymd_opt(2026, 1, 2),
                due_soon: false,
                overdue: true,
            },
        )];
        brief.by_project.insert(
            "alpha".to_owned(),
            [("decision".to_owned(), 1), (UNSET_STATUS.to_owned(), 2)].into(),
        );
        brief.graph = Some(GraphWarnings {
            cycles: vec![vec![5, 6]],
            truncated: vec![7],
            children_waiting: vec![(8, 9)],
        });
        brief.controller = Some(ControllerWarnings {
            last_round: json!("2026-01-10T08:55:00+00:00"),
            stale: true,
            budget: Some(map(
                json!({"rounds": 1, "since": "2026-01-10T06:00:00+00:00", "reason": "probe down"}),
            )),
            to_open: vec![map(json!({
                "name": "dailies", "day": "2026-01-10", "outcome": "failed", "folder": "/fake/alpha",
                "prompt": "do the dailies", "reason": "no window", "attempts": 2
            }))],
            held_by_previous: vec![HeldChat {
                name: "dailies".to_owned(),
                day: json!("2026-01-10"),
                open_since: json!("2026-01-09"),
            }],
            to_resume: vec![
                map(
                    json!({"project": "alpha", "session": "s-1", "resumes": "2026-01-10T12:00:00+00:00",
                    "how": "", "host_command": "host resume s-1", "reason": "quota"}),
                ),
                map(json!({"project": "beta", "session": "s-2", "reason": "quota"})),
            ],
        });
        brief.codex_token = Some("token in scadenza".to_owned());
        let plain = DossierWarning {
            project: Some("alpha".to_owned()),
            folder: "/fake/alpha".to_owned(),
            problem: DossierProblem::NotPushed,
            branch: Some("main".to_owned()),
            ahead: Some(1),
            detail: None,
            repo: None,
            task: None,
            never_pushed: None,
            expected: false,
            site_declared: false,
        };
        brief.dossier = vec![
            plain.clone(),
            DossierWarning {
                problem: DossierProblem::BranchNotPushed,
                branch: Some("worker/alpha-12".to_owned()),
                ahead: Some(3),
                repo: Some("example/alpha-app".to_owned()),
                task: Some(Some(12)),
                never_pushed: Some(true),
                expected: true,
                ..plain.clone()
            },
            DossierWarning {
                problem: DossierProblem::ProductWithoutClone,
                branch: None,
                ahead: None,
                repo: Some("example/alpha-app".to_owned()),
                site_declared: true,
                ..plain.clone()
            },
            DossierWarning {
                problem: DossierProblem::NoRemote,
                branch: None,
                ahead: None,
                detail: Some("origin".to_owned()),
                ..plain
            },
        ];
        let finding = |n: u64| Finding {
            check: CheckId::InboxStale,
            project: "alpha".to_owned(),
            location: format!("#{n}"),
            text: format!("Task {n}"),
            why: "in Inbox for 30 days".to_owned(),
            url: Some(None),
        };
        brief.outside_tracker = OutsideTracker::of(vec![finding(40), finding(41)], 1);
        brief.due_ignored = vec![IgnoredDue {
            number: 30,
            value: "soon".to_owned(),
        }];
        brief.standup = Some(Standup {
            date: "2026-01-09".to_owned(),
            outcome: StandupOutcome::ChecksFailed,
            folder: "/fake/standup/2026-01-09".to_owned(),
            audio: Value::Null,
        });
        brief
    }

    #[test]
    fn every_entry_of_the_json_has_its_line_in_the_catalog_s_words() {
        let text = lines(&full(), Some("token expiring"), &Catalog::new(Language::En)).join("\n");
        for expected in [
            "== From the controller",
            "  Last run: 2026-01-10T08:55:00+00:00. It hasn't run since, so this may be out of date.",
            "  ! The quota has been unknown for 1 run: nothing starts on its own until it can be read. Unknown since 2026-01-10T06:00:00+00:00. · Why: probe down",
            "  ! To open by hand today: dailies (2026-01-10, failed) · Where: /fake/alpha · Prompt: do the dailies · Why: no window",
            "  ! Not opened today: dailies (2026-01-10): the chat opened on 2026-01-09 has no closing file yet.",
            "  ! Stopped, to resume by hand: alpha · Session: s-1 · Can resume: 2026-01-10T12:00:00+00:00 · How: host resume s-1",
            "  ! Stopped, to resume by hand: beta · Session: s-2 · Why: quota",
            "== Codex: token expiring",
            "== Project folders to fix",
            "  ! alpha (/fake/alpha): 1 commit not pushed on the branch main",
            "  ! alpha (/fake/alpha): a worker's branch not pushed: worker/alpha-12 in example/alpha-app (#12) · never pushed · 3 commits not pushed · expected: it waits for the gate",
            "  ! alpha (/fake/alpha): a product repository not cloned on this computer: example/alpha-app · expected where the registry says",
            "  ! alpha (/fake/alpha): no remote (origin)",
            "== Off the tracker\n  alpha: [inbox-stale] #40 · Task 40 · in Inbox for 30 days\n  alpha: … and 1 more",
            "  ! Tasks that depend on each other in a cycle: #5, #6",
            "  ! Dependencies only partly read: #7",
            "  ! #8 waits for its parent #9, but the edge from child to parent would close a cycle",
            "  ! #30: the due date isn't a valid YYYY-MM-DD date, so it's ignored: soon",
            "== Standup of 2026-01-09: checks failed · /fake/standup/2026-01-09",
            "== Waiting for you",
            "  #12   [Decision] Task 12  (ready; blocked by #3; parent #2)  · unblocks 7 (9 with Inbox and Proposals) · chain 4  · due 12/01",
            "== Ready to run\n  (nothing)",
            "  #20   [In progress] Task 20  · overdue since 02/01",
            "  alpha: Decision 1, — 2",
        ] {
            assert!(text.contains(expected), "{expected}\nnot in\n{text}");
        }
        assert!(!text.contains("token in scadenza"), "{text}");
        let order: Vec<usize> = [
            "== From the controller",
            "== Codex",
            "== Project folders",
            "== Off the tracker",
            "Tasks that depend",
            "#30:",
            "== Standup",
            "== Waiting",
            "== Ready",
            "== In progress",
            "== By project",
        ]
        .iter()
        .map(|head| text.find(head).unwrap())
        .collect();
        assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{text}");
    }

    #[test]
    fn the_sections_absent_from_the_json_print_nothing_and_italian_has_its_words() {
        let text = lines(&empty(), None, &Catalog::new(Language::En)).join("\n");
        assert_eq!(
            text,
            "== Waiting for you\n  (nothing)\n== Ready to run\n  (nothing)\n== In progress\n  (nothing)\n== By project"
        );
        let words = Catalog::new(Language::It);
        let it = lines(&full(), None, &words).join("\n");
        // The words of the graph and of the controller's rounds are the catalog's, spelled only there (`guards.rs`):
        // a count goes to the catalog as a number, so that one round is singular in Italian too.
        let count = |id: &str, args: &[(&str, Arg<'_>)]| words.message_args(id, args);
        for expected in [
            "== Codex: token in scadenza".to_owned(),
            "1 commit non inviato sul branch".to_owned(),
            count("brief-controller-budget", &[("rounds", Arg::Number(1))]),
            format!(
                "{} · {}",
                count(
                    "queue-unlocks-total",
                    &[("n", Arg::Number(7)), ("total", Arg::Number(9))]
                ),
                count("queue-chain", &[("n", Arg::Number(4))])
            ),
            "== Standup del 2026-01-09: controlli falliti".to_owned(),
        ] {
            assert!(it.contains(&expected), "{expected}\nnot in\n{it}");
        }
        let plural = count("brief-controller-budget", &[("rounds", Arg::Text("1"))]);
        assert!(!it.contains(&plural), "{it}");
    }

    #[test]
    fn a_cycle_replaces_the_measures_and_a_task_that_unblocks_nothing_has_none() {
        let en = Catalog::new(Language::En);
        let metrics = |cycle, unblocks, total| Metrics {
            unblocks: Some(unblocks),
            unblocks_total: total,
            chain: Some(1),
            cycle,
        };
        let suffix = |metrics| {
            graph_suffix(
                &entry(task(1, Status::Approved), Some(metrics), DueMark::default()),
                &en,
            )
        };
        assert_eq!(suffix(metrics(true, 3, None)), "  · in a cycle");
        assert_eq!(suffix(metrics(false, 0, Some(0))), "");
        assert_eq!(
            suffix(metrics(false, 2, Some(0))),
            "  · unblocks 2 · chain 1"
        );
        assert_eq!(
            suffix(metrics(false, 0, Some(4))),
            "  · unblocks 0 (4 with Inbox and Proposals) · chain 1"
        );
    }
}

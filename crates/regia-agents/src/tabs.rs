//! What happens to the tabs of the regia's workers in Orca at the end of their work (#478, R06 of the dossier's
//! inventory): kept open with their transcript, or closed. Orca closes a finished worker by itself about two minutes
//! after its `worker_done`, unless the worker was kept open; so the choice is made while the worker runs.
//!
//! - **`KeepOpen`** (the default, as `policies/fine-worker.yaml` of the prototype says `lascia-aperto`):
//!   `orca orchestration worker-keep-open --dispatch=<id>` on each regia dispatch seen in progress, once.
//! - **`Close`**: `orca orchestration worker-release --dispatch=<id>` on each regia dispatch seen in progress since the
//!   setting holds, once it is seen concluded. The setting is not retroactive: a dispatch that finished before it, kept
//!   open, is never closed, because it was never seen in progress since. Only the tab closes: `worker-release` leaves
//!   the worktree and the branch as they are (Orca's own rule).
//!
//! A regia dispatch is one whose task's title names a task of the regia (`<product> #N`), as the precheck reads them;
//! no other program's worker is touched. The memory of what was seen lives in the caller, between two readings.

use std::collections::BTreeSet;
use std::time::Instant;

use serde_json::Value;

use crate::OrcaWorkers;
use crate::orca::{ALL_PAGES, OrcaCall, object, objects, orca_call, task_numbers, text_of, truthy};

/// The owner's choice for the tabs at the end of work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EndOfWork {
    #[default]
    KeepOpen,
    Close,
}

/// A call made at the end of work, with the dispatch it named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EndCall {
    KeepOpen(String),
    Release(String),
}

/// What the readings have seen: the setting they read it under, the dispatches seen in progress since, the ones kept
/// open and the ones released.
#[derive(Debug, Clone, Default)]
pub struct EndMemory {
    setting: Option<EndOfWork>,
    seen: BTreeSet<String>,
    kept: BTreeSet<String>,
    released: BTreeSet<String>,
}

/// A dispatch of the list, with its outcome.
struct Listed {
    dispatch: String,
    task: Option<String>,
    run: Option<String>,
    running: bool,
}

/// Every dispatch of `worker-list --full`, to its end within [`ALL_PAGES`] pages, with whether it is in progress.
fn all_listed(call: &mut OrcaCall<'_>, deadline: Instant) -> Result<Vec<Listed>, String> {
    let mut found = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..ALL_PAGES {
        let mut words = vec!["worker-list", "--full", "--limit", "100"];
        if let Some(cursor) = &cursor {
            words.extend(["--cursor", cursor.as_str()]);
        }
        let answer = call(&words, deadline)?;
        let result = object(&answer, "worker-list's result")?;
        let listed = result.get("workers").is_some_and(truthy);
        for worker in objects(result.get("workers")) {
            let Some(dispatch) = text_of(worker, "dispatchId") else {
                continue;
            };
            let outcome = worker
                .get("projection")
                .and_then(|projection| projection.get("outcome"))
                .and_then(Value::as_str);
            found.push(Listed {
                dispatch: dispatch.to_owned(),
                task: text_of(worker, "taskId").map(str::to_owned),
                run: text_of(worker, "runId").map(str::to_owned),
                running: outcome == Some("in_progress"),
            });
        }
        let page = result.get("page").and_then(Value::as_object);
        cursor = page
            .and_then(|page| text_of(page, "nextCursor"))
            .or_else(|| text_of(result, "nextCursor"))
            .map(str::to_owned);
        if cursor.is_none()
            || page.and_then(|page| page.get("hasMore")) == Some(&Value::Bool(false))
            || !listed
        {
            return Ok(found);
        }
    }
    Err("orca: worker-list without end".to_owned())
}

/// One reading on `call`: the regia's dispatches, and the calls `setting` asks for, made in the list's order. A new
/// setting starts the memory of what was seen in progress again.
///
/// # Errors
///
/// When Orca does not answer the lists, or refuses a call: the calls made before it are in the memory.
pub(crate) fn end_of_work_with(
    call: &mut OrcaCall<'_>,
    setting: EndOfWork,
    memory: &mut EndMemory,
    deadline: Instant,
) -> Result<Vec<EndCall>, String> {
    if memory.setting != Some(setting) {
        memory.setting = Some(setting);
        memory.seen.clear();
    }
    let listed = all_listed(call, deadline)?;
    // What a reading has handled already needs no title: kept, seen in progress, released. A concluded dispatch counts
    // only when it was seen in progress, so its run needs no title either: only the runs of the dispatches in progress
    // not handled yet are asked for theirs, once a run.
    let handled = |id: &str| match setting {
        EndOfWork::KeepOpen => memory.kept.contains(id),
        EndOfWork::Close => memory.seen.contains(id),
    };
    let runs: BTreeSet<&str> = listed
        .iter()
        .filter(|listed| listed.running && !handled(&listed.dispatch))
        .filter_map(|listed| listed.run.as_deref())
        .collect();
    let numbers = task_numbers(call, deadline, &runs)?;
    let mut calls = Vec::new();
    for listed in &listed {
        let id = listed.dispatch.as_str();
        let regia = memory.seen.contains(id)
            || memory.kept.contains(id)
            || listed
                .task
                .as_ref()
                .is_some_and(|task| numbers.contains_key(task));
        if !regia {
            continue;
        }
        match (setting, listed.running) {
            (EndOfWork::KeepOpen, true) if !memory.kept.contains(id) => {
                call(&["worker-keep-open", "--dispatch", id], deadline)?;
                memory.kept.insert(id.to_owned());
                calls.push(EndCall::KeepOpen(id.to_owned()));
            }
            (EndOfWork::Close, true) => {
                memory.seen.insert(id.to_owned());
            }
            (EndOfWork::Close, false)
                if memory.seen.contains(id) && !memory.released.contains(id) =>
            {
                call(&["worker-release", "--dispatch", id], deadline)?;
                memory.released.insert(id.to_owned());
                calls.push(EndCall::Release(id.to_owned()));
            }
            _ => {}
        }
    }
    Ok(calls)
}

impl OrcaWorkers {
    /// One reading of the end of work on this machine's Orca ([`end_of_work_with`]).
    ///
    /// # Errors
    ///
    /// When `orca` cannot be found, does not answer the lists, or refuses a call.
    pub fn end_of_work(
        &self,
        setting: EndOfWork,
        memory: &mut EndMemory,
        deadline: Instant,
    ) -> Result<Vec<EndCall>, String> {
        let pin = self.pin()?;
        end_of_work_with(&mut orca_call(&pin), setting, memory, deadline)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::json;

    use super::*;

    /// An Orca that answers the lists from `workers` and records every call, as words.
    struct FakeOrca {
        workers: Vec<Value>,
        calls: Vec<String>,
    }

    impl FakeOrca {
        fn new(workers: Vec<Value>) -> FakeOrca {
            FakeOrca {
                workers,
                calls: Vec::new(),
            }
        }

        fn answer(&mut self, words: &[&str]) -> Result<Value, String> {
            self.calls.push(words.join(" "));
            match words.first().copied() {
                Some("worker-list") => Ok(json!({"workers": self.workers})),
                Some("task-list") => Ok(json!({"tasks": [
                    {"id": "task-regia", "title": format!("{} #478 sessions", regia_identity::PRODUCT_NAME)},
                    {"id": "task-other", "title": "someone else's work"},
                ]})),
                Some("worker-keep-open" | "worker-release") => Ok(json!({"status": "ok"})),
                _ => Err(format!("unexpected call {words:?}")),
            }
        }

        /// The end-of-work calls only.
        fn ends(&self) -> Vec<&str> {
            self.calls
                .iter()
                .filter(|call| {
                    call.starts_with("worker-keep-open") || call.starts_with("worker-release")
                })
                .map(String::as_str)
                .collect()
        }
    }

    fn worker(dispatch: &str, task: &str, outcome: &str) -> Value {
        json!({"dispatchId": dispatch, "taskId": task, "runId": "run-1", "projection": {"outcome": outcome}})
    }

    fn reading(orca: &mut FakeOrca, setting: EndOfWork, memory: &mut EndMemory) -> Vec<EndCall> {
        let deadline = Instant::now() + Duration::from_secs(30);
        end_of_work_with(
            &mut |words: &[&str], _: Instant| orca.answer(words),
            setting,
            memory,
            deadline,
        )
        .unwrap()
    }

    /// Kept open: the regia's worker in progress, once; another program's worker is never touched.
    #[test]
    fn keep_open_keeps_the_regia_s_running_worker_once() {
        let mut orca = FakeOrca::new(vec![
            worker("d-regia", "task-regia", "in_progress"),
            worker("d-other", "task-other", "in_progress"),
        ]);
        let mut memory = EndMemory::default();
        assert_eq!(
            reading(&mut orca, EndOfWork::KeepOpen, &mut memory),
            [EndCall::KeepOpen("d-regia".to_owned())]
        );
        assert!(reading(&mut orca, EndOfWork::KeepOpen, &mut memory).is_empty());
        assert_eq!(orca.ends(), ["worker-keep-open --dispatch d-regia"]);
    }

    /// Closed: only a worker seen in progress since the setting holds, once it has concluded. One that finished before
    /// the change stays kept open: the setting is not retroactive. The call is the release of the tab, nothing else.
    #[test]
    fn close_releases_only_the_workers_that_finish_after_the_change() {
        let mut memory = EndMemory::default();
        // Under keep_open: one worker finished and kept, another still at work.
        let mut orca = FakeOrca::new(vec![
            worker("d-before", "task-regia", "succeeded"),
            worker("d-after", "task-regia", "in_progress"),
        ]);
        reading(&mut orca, EndOfWork::KeepOpen, &mut memory);
        assert_eq!(orca.ends(), ["worker-keep-open --dispatch d-after"]);

        // The owner turns to close: the finished one is not released, the running one is only seen.
        let mut orca = FakeOrca::new(vec![
            worker("d-before", "task-regia", "succeeded"),
            worker("d-after", "task-regia", "in_progress"),
        ]);
        assert!(reading(&mut orca, EndOfWork::Close, &mut memory).is_empty());

        // It concludes: its tab is released, once; the one finished before the change never is.
        let mut orca = FakeOrca::new(vec![
            worker("d-before", "task-regia", "succeeded"),
            worker("d-after", "task-regia", "failed"),
            worker("d-other", "task-other", "succeeded"),
        ]);
        assert_eq!(
            reading(&mut orca, EndOfWork::Close, &mut memory),
            [EndCall::Release("d-after".to_owned())]
        );
        assert!(reading(&mut orca, EndOfWork::Close, &mut memory).is_empty());
        assert_eq!(orca.ends(), ["worker-release --dispatch d-after"]);
    }

    /// The two calls as the product sends them: Orca's words, the dispatch as `--dispatch=<id>`, and `--json`.
    #[test]
    fn the_calls_are_built_from_the_allowed_words() {
        for (verb, expected) in [
            (
                "worker-keep-open",
                "orchestration worker-keep-open --dispatch=d-1 --json",
            ),
            (
                "worker-release",
                "orchestration worker-release --dispatch=d-1 --json",
            ),
        ] {
            let args = crate::orca::orchestration(&[verb, "--dispatch", "d-1"]).unwrap();
            let tokens: Vec<String> = args
                .tokens()
                .map(|token| token.to_string_lossy().into_owned())
                .collect();
            assert_eq!(tokens.join(" "), expected);
        }
        assert!(
            crate::orca::orchestration(&["worktree-remove"]).is_err(),
            "no other verb"
        );
    }

    /// The titles are asked only for the runs of the dispatches in progress not handled yet: a history of finished runs
    /// costs nothing, and a second reading with nothing new asks for none.
    #[test]
    fn only_new_running_dispatches_ask_for_their_task_s_title() {
        let mut workers = vec![worker("d-now", "task-regia", "in_progress")];
        for n in 0..5 {
            workers.push(json!({"dispatchId": format!("d-old-{n}"), "taskId": "task-regia", "runId": format!("run-old-{n}"), "projection": {"outcome": "succeeded"}}));
        }
        let titles = |orca: &FakeOrca| {
            orca.calls
                .iter()
                .filter(|call| call.starts_with("task-list"))
                .count()
        };
        for setting in [EndOfWork::KeepOpen, EndOfWork::Close] {
            let mut memory = EndMemory::default();
            let mut orca = FakeOrca::new(workers.clone());
            reading(&mut orca, setting, &mut memory);
            assert_eq!(
                titles(&orca),
                1,
                "{setting:?}: one run in progress: {:?}",
                orca.calls
            );
            let mut again = FakeOrca::new(workers.clone());
            reading(&mut again, setting, &mut memory);
            assert_eq!(
                titles(&again),
                0,
                "{setting:?}: nothing new: {:?}",
                again.calls
            );
        }
    }

    /// The setting changes the call at the end of work: the same worker, kept open under one, released under the other.
    #[test]
    fn the_setting_changes_the_call_at_the_end_of_work() {
        let running = || vec![worker("d-1", "task-regia", "in_progress")];
        let done = || vec![worker("d-1", "task-regia", "succeeded")];

        let mut kept = EndMemory::default();
        let mut orca = FakeOrca::new(running());
        reading(&mut orca, EndOfWork::KeepOpen, &mut kept);
        let mut orca_done = FakeOrca::new(done());
        reading(&mut orca_done, EndOfWork::KeepOpen, &mut kept);
        assert_eq!(orca.ends(), ["worker-keep-open --dispatch d-1"]);
        assert!(
            orca_done.ends().is_empty(),
            "nothing at its end: Orca keeps it open"
        );

        let mut closed = EndMemory::default();
        let mut orca = FakeOrca::new(running());
        reading(&mut orca, EndOfWork::Close, &mut closed);
        let mut orca_done = FakeOrca::new(done());
        reading(&mut orca_done, EndOfWork::Close, &mut closed);
        assert!(orca.ends().is_empty());
        assert_eq!(orca_done.ends(), ["worker-release --dispatch d-1"]);
    }
}

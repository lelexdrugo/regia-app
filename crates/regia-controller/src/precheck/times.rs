//! The tick's times (#912): what each read of the precheck took, phase by phase, and each call to GitHub, written as one
//! JSON line to the file that `REGIA_PRECHECK_TIMES` names (`-` for stderr) when it names one, and nowhere otherwise.
//! The outcome line does not change, and nothing here changes what a read does.
//!
//! The phases are the sources' reads as the tick makes them, in its thread: the list of the open issues, the comments of
//! an issue, the recent comments of a project (the time waited for them, not what their thread went on doing), the start
//! of the workers' read and the wait for it, a project's dossier, the state, the reports, the budget policy and the
//! budget's reading. What none of them covers (the decisions, the series, the outcome line) is the rest.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;
use std::time::Instant;

use regia_github::{CallOutcome, CallRecord};
use serde_json::{Map, Value, json};

/// The version of the line, for whoever reads several runs' lines together.
const VERSION: u64 = 1;

/// The variable that names where the times go: a file, which gets one more line, or `-` for stderr.
pub(crate) fn target() -> Option<String> {
    std::env::var(regia_identity::env_var("PRECHECK_TIMES"))
        .ok()
        .filter(|value| !value.is_empty())
}

/// One read of the tick, in the order it happened.
struct Read {
    phase: &'static str,
    /// The project it was for, when it was for one.
    project: Option<String>,
    at_s: f64,
    took_s: f64,
    outcome: &'static str,
    /// What else says what the read did: how many it read, the seconds it was given.
    detail: Map<String, Value>,
}

/// The reads of a tick, from its start.
pub(crate) struct Times {
    started: Instant,
    reads: RefCell<Vec<Read>>,
}

impl Times {
    pub(crate) fn new(started: Instant) -> Times {
        Times {
            started,
            reads: RefCell::new(Vec::new()),
        }
    }

    /// The seconds from the tick's start to `at`.
    fn offset(&self, at: Instant) -> f64 {
        at.saturating_duration_since(self.started).as_secs_f64()
    }

    /// A read that began at `begun` and ends now.
    pub(crate) fn read(
        &self,
        phase: &'static str,
        project: Option<&str>,
        begun: Instant,
        outcome: &'static str,
        detail: Map<String, Value>,
    ) {
        let read = Read {
            phase,
            project: project.map(str::to_owned),
            at_s: self.offset(begun),
            took_s: begun.elapsed().as_secs_f64(),
            outcome,
            detail,
        };
        self.reads.borrow_mut().push(read);
    }

    /// The line of the tick: the deadline, the seconds from its start, each phase summed, the reads in their order and
    /// the calls to GitHub, summed by kind and listed.
    pub(crate) fn line(&self, deadline_s: f64, calls: &[CallRecord]) -> Value {
        let total_s = self.started.elapsed().as_secs_f64();
        let reads = self.reads.borrow();
        /// A phase's reads: how many, the seconds summed, the longest, and the count by outcome.
        type Phase<'a> = (u64, f64, f64, BTreeMap<&'a str, u64>);
        let mut phases: BTreeMap<&str, Phase> = BTreeMap::new();
        for read in reads.iter() {
            let entry = phases.entry(read.phase).or_default();
            entry.0 += 1;
            entry.1 += read.took_s;
            entry.2 = entry.2.max(read.took_s);
            *entry.3.entry(read.outcome).or_default() += 1;
        }
        let measured: f64 = phases.values().map(|(_, sum, _, _)| sum).sum();
        let phases: Map<String, Value> = phases
            .into_iter()
            .map(|(phase, (n, sum, max, outcomes))| {
                (
                    phase.to_owned(),
                    json!({"n": n, "s": round(sum), "max_s": round(max), "outcomes": outcomes}),
                )
            })
            .collect();
        let sequence: Vec<Value> = reads
            .iter()
            .map(|read| {
                let mut entry = Map::new();
                entry.insert("phase".to_owned(), json!(read.phase));
                if let Some(project) = &read.project {
                    entry.insert("project".to_owned(), json!(project));
                }
                entry.insert("at_s".to_owned(), json!(round(read.at_s)));
                entry.insert("s".to_owned(), json!(round(read.took_s)));
                entry.insert("outcome".to_owned(), json!(read.outcome));
                entry.extend(read.detail.clone());
                Value::Object(entry)
            })
            .collect();
        json!({
            "v": VERSION,
            "deadline_s": deadline_s,
            "total_s": round(total_s),
            "phases": phases,
            "rest_s": round(total_s - measured),
            "reads": sequence,
            "gh": self.calls(calls),
        })
    }

    /// The calls to GitHub: how many, by kind with their seconds waiting for a place and running, and each one.
    fn calls(&self, calls: &[CallRecord]) -> Value {
        let word = |outcome: CallOutcome| match outcome {
            CallOutcome::Running => "running",
            CallOutcome::Answered => "answered",
            CallOutcome::Failed => "failed",
            CallOutcome::Late => "late",
        };
        let mut kinds: BTreeMap<&str, (u64, f64, f64, f64)> = BTreeMap::new();
        let mut outcomes: BTreeMap<&str, u64> = BTreeMap::new();
        let mut list = Vec::new();
        for call in calls {
            let waited = call
                .started
                .unwrap_or_else(|| call.ended.unwrap_or_else(Instant::now))
                .saturating_duration_since(call.asked)
                .as_secs_f64();
            let ran = call.started.map_or(0.0, |started| {
                call.ended
                    .unwrap_or_else(Instant::now)
                    .saturating_duration_since(started)
                    .as_secs_f64()
            });
            let entry = kinds.entry(call.kind).or_default();
            entry.0 += 1;
            entry.1 += waited;
            entry.2 += ran;
            entry.3 = entry.3.max(ran);
            *outcomes.entry(word(call.outcome)).or_default() += 1;
            list.push(json!({
                "kind": call.kind,
                "at_s": round(self.offset(call.asked)),
                "wait_s": round(waited),
                "ran_s": round(ran),
                "limit_s": call.limit.map(|limit| round(limit.as_secs_f64())),
                "outcome": word(call.outcome),
            }));
        }
        let kinds: Map<String, Value> = kinds
            .into_iter()
            .map(|(kind, (n, waited, ran, max))| {
                (
                    kind.to_owned(),
                    json!({"n": n, "wait_s": round(waited), "ran_s": round(ran), "max_s": round(max)}),
                )
            })
            .collect();
        json!({"n": calls.len(), "outcomes": outcomes, "kinds": kinds, "calls": list})
    }
}

/// Seconds to the millisecond.
fn round(seconds: f64) -> f64 {
    (seconds * 1000.0).round() / 1000.0
}

/// Writes `line` where `target` says: a file gets one more line, `-` is stderr. A write that fails is said on stderr, and
/// the tick goes on: the times are no part of its outcome.
pub(crate) fn write(target: &str, line: &Value) {
    let text = format!("{line}\n");
    let written = if target == "-" {
        std::io::stderr().write_all(text.as_bytes())
    } else {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(target)
            .and_then(|mut file| file.write_all(text.as_bytes()))
    };
    if let Err(error) = written {
        eprintln!("the precheck's times not written to {target}: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two reads of one phase and one of another, summed and listed in their order; the rest is what they do not cover.
    #[test]
    fn the_reads_are_summed_by_phase_and_listed_in_their_order() {
        let started = Instant::now();
        let times = Times::new(started);
        times.read("comments", Some("p"), Instant::now(), "ok", Map::new());
        let mut detail = Map::new();
        detail.insert("issues".to_owned(), json!(3));
        times.read("recent", Some("p"), Instant::now(), "cut", detail);
        times.read("comments", Some("q"), Instant::now(), "failed", Map::new());
        let line = times.line(100.0, &[]);
        assert_eq!(line["v"], json!(VERSION));
        assert_eq!(line["deadline_s"], json!(100.0));
        assert_eq!(line["phases"]["comments"]["n"], json!(2));
        assert_eq!(
            line["phases"]["comments"]["outcomes"],
            json!({"failed": 1, "ok": 1})
        );
        assert_eq!(line["phases"]["recent"]["outcomes"], json!({"cut": 1}));
        let phases: Vec<&str> = line["reads"]
            .as_array()
            .unwrap()
            .iter()
            .map(|read| read["phase"].as_str().unwrap())
            .collect();
        assert_eq!(phases, ["comments", "recent", "comments"]);
        assert_eq!(line["reads"][1]["issues"], json!(3));
        assert_eq!(line["reads"][2]["project"], json!("q"));
        assert!(line["rest_s"].as_f64().unwrap() >= 0.0);
        assert_eq!(line["gh"]["n"], json!(0));
    }
}

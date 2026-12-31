//! The dailies (#479 of the dossier, F36 of the plan; F220–F227, F271 and F272 of the inventory): the owner's daily
//! review as the skill's reference on the dailies runs it in a chat, made deterministic for the app, with no agent
//! (S10 of the plan): the story since last time, the queue with «what it is about», and the closing note.
//!
//! What is here reads files and computes; it starts no process and opens no socket. The tracker, git and the clock are
//! the caller's (`regia-runtime`'s `daily`):
//! - the notes' folder and names: [`note_name`], [`note_minute`], [`read_notes`];
//! - each project's start (§1.1): the newest note that covers it, by its perimeter line, else seven days ago
//!   ([`since_of`]);
//! - a project's story (§2), from the moviola's facts ([`story_of`]): the issues closed, the reports with their kind
//!   and summary, the counts of the issues changed, of the commits and of the decisions, and the last milestone's
//!   «in brief»;
//! - «what it is about» (§3): the spec's goal ([`goal_of`]) and the summary of the task's newest report
//!   ([`latest_report`]);
//! - the closing note (§7, [`render_note`]), and which answers the notes already have ([`Told`], #966).
//!
//! The words of format v1 are in `formats/daily_v1.toml`. Where it differs from the chat: the story is the facts, not
//! prose an agent writes, so an acronym or a path may stay as the report wrote it (S10's default); a report's task the
//! tracker does not have is not cited as an issue; the note names a question by its task's title, since the memo's
//! question lives in its issue.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use jiff::tz::Offset;
use jiff::{SignedDuration, Timestamp};
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::comment::summary_line;
use crate::model::Status;
use crate::moviola::{Facts, MoviolaError, read_reports, report_path};
use crate::pack::shorten;
use crate::pystr;
use crate::time;

const FORMAT: &str = include_str!("../formats/daily_v1.toml");

/// The longest goal «what it is about» shows, in characters: about two lines, as the report's summary
/// (`summary_max` of the tracker's format).
pub const GOAL_ROOM: usize = 240;

/// How far back a project no note covers starts (§1.1).
pub const WEEK_DAYS: i64 = 7;

#[derive(Debug, Deserialize)]
pub struct NoteWords {
    pub folder: String,
    pub extension: String,
    pub heading: String,
    pub utc: String,
    pub since: String,
    pub perimeter: String,
    pub perimeter_cut: Vec<String>,
    pub others: String,
    pub story: String,
    pub questions: String,
    pub queue: String,
    pub empty: String,
    pub commit: String,
}

#[derive(Debug, Deserialize)]
pub struct StoryWords {
    pub closed: String,
    pub changed: String,
    pub reports: String,
    pub commits: String,
    pub decisions: String,
    pub in_brief: String,
    pub idle: String,
    pub unread: String,
    pub no_folder: String,
    pub nothing: String,
    pub week: String,
}

#[derive(Debug, Deserialize)]
pub struct AnswerWords {
    pub applied: String,
    pub nothing: String,
    pub other: String,
    pub approve: String,
    pub discard: String,
    pub discard_answer: String,
    pub defer: String,
    pub discuss: String,
    pub comment: String,
    pub status: String,
    pub status_not_written: String,
    pub declined: String,
    pub changed: String,
    pub deferred: String,
    pub discussed: String,
    pub not_reached: String,
    pub not_applied: String,
    pub given: String,
    pub orphaned: String,
    pub orphaned_before: String,
}

#[derive(Debug, Deserialize)]
pub struct SpecWords {
    pub goal: Vec<String>,
}

/// The words of format v1 the dailies write and read.
#[derive(Debug, Deserialize)]
pub struct DailyWords {
    pub note: NoteWords,
    pub story: StoryWords,
    pub answer: AnswerWords,
    pub spec: SpecWords,
}

pub fn words() -> &'static DailyWords {
    static WORDS: OnceLock<DailyWords> = OnceLock::new();
    WORDS.get_or_init(|| {
        toml::from_str(FORMAT).expect("the embedded format of the dailies is valid")
    })
}

/// The closing note's name: the UTC minute the dailies opened, `YYYY-MM-DD-HHMM` and the extension (§7).
pub fn note_name(opened: Timestamp) -> String {
    format!(
        "{}{}",
        opened.strftime("%Y-%m-%d-%H%M"),
        words().note.extension
    )
}

/// The UTC minute a note's name says, or none for a file that is not a note.
pub fn note_minute(name: &str) -> Option<Timestamp> {
    let stamp = name.strip_suffix(&words().note.extension)?;
    let shaped = stamp.len() == 15
        && stamp.bytes().enumerate().all(|(at, byte)| {
            if [4, 7, 10].contains(&at) {
                byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        });
    if !shaped {
        return None;
    }
    time::datetime(stamp, "%Y-%m-%d-%H%M").map(|minute| time::at(minute, Offset::UTC))
}

/// A note of the folder: its name and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteFile {
    pub name: String,
    pub text: String,
}

/// The notes in `folder`, by name, so by minute: a folder that is not there has none. A file whose name is not a
/// note's, a link, or a text that is not UTF-8 is skipped, as the moviola skips such a report (threat model T05).
pub fn read_notes(folder: &Path) -> std::io::Result<Vec<NoteFile>> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut notes = Vec::new();
    for entry in entries {
        let entry = entry?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if note_minute(&name).is_none() {
            continue;
        }
        let path = entry.path();
        if !fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_file()) {
            continue;
        }
        if let Ok(text) = fs::read_to_string(&path) {
            notes.push(NoteFile { name, text });
        }
    }
    notes.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(notes)
}

/// Whether `c` may be part of a project's id: the hyphen is (§1.1).
fn id_char(c: char) -> bool {
    c.is_alphanumeric() || c == '-' || c == '_'
}

/// The projects a note covers (§1.1): `None` when it has no perimeter line, which covers every project; else the ids
/// of `ids` its first perimeter line names as whole words, the line cut at the first `(` or `«`, so a prompt quoted
/// after the ids is not read. A line that names none covers none.
pub fn perimeter<'a>(text: &str, ids: &'a [String]) -> Option<Vec<&'a str>> {
    let note = &words().note;
    let line = pystr::split_lines(text)
        .into_iter()
        .find_map(|line| line.strip_prefix(note.perimeter.as_str()))?;
    let cut = note
        .perimeter_cut
        .iter()
        .filter_map(|mark| line.find(mark.as_str()))
        .min()
        .map_or(line, |at| &line[..at]);
    let named = |id: &str| {
        cut.match_indices(id).any(|(at, _)| {
            let before = cut[..at].chars().next_back();
            let after = cut[at + id.len()..].chars().next();
            !before.is_some_and(id_char) && !after.is_some_and(id_char)
        })
    };
    Some(
        ids.iter()
            .map(String::as_str)
            .filter(|id| !id.is_empty() && named(id))
            .collect(),
    )
}

/// Where a project's start comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "note", rename_all = "snake_case")]
pub enum SinceFrom {
    /// The newest note that covers it, by its name.
    Note(String),
    /// No note covers it: seven days ago, from that day's midnight UTC.
    Week,
}

/// A project's start: the instant its story begins at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectSince {
    pub project: String,
    pub at: Timestamp,
    pub from: SinceFrom,
}

impl ProjectSince {
    /// The value as the chat passes it to `moviola raccogli --dal`, and as `Dal:` writes it: a note's minute as an
    /// instant, seven days ago as a day (§1.1).
    pub fn text(&self) -> String {
        match self.from {
            SinceFrom::Note(_) => self.at.strftime("%Y-%m-%dT%H:%M:00Z").to_string(),
            SinceFrom::Week => self.at.strftime("%Y-%m-%d").to_string(),
        }
    }
}

/// Each project's start (§1.1), in the order of `projects`: the minute of the newest note that covers it, else seven
/// days before `now`, from midnight UTC. A note named after `now` does not count.
pub fn since_of(projects: &[String], notes: &[NoteFile], now: Timestamp) -> Vec<ProjectSince> {
    let mut dated: Vec<(Timestamp, &NoteFile)> = notes
        .iter()
        .filter_map(|note| note_minute(&note.name).map(|at| (at, note)))
        .filter(|(at, _)| *at <= now)
        .collect();
    dated.sort_by(|a, b| b.1.name.cmp(&a.1.name));
    let week_ago = Offset::UTC.to_datetime(now - SignedDuration::from_hours(24 * WEEK_DAYS));
    let week = time::at(week_ago.date().at(0, 0, 0, 0), Offset::UTC);
    projects
        .iter()
        .map(|project| {
            let covering = dated.iter().find(|(_, note)| {
                perimeter(&note.text, projects).is_none_or(|ids| ids.contains(&project.as_str()))
            });
            match covering {
                Some((at, note)) => ProjectSince {
                    project: project.clone(),
                    at: *at,
                    from: SinceFrom::Note(note.name.clone()),
                },
                None => ProjectSince {
                    project: project.clone(),
                    at: week,
                    from: SinceFrom::Week,
                },
            }
        })
        .collect()
}

/// A bold label at the head of a line: `**Goal.**`, `**Goal:**`, `**Goal**:` and the like, then the rest.
fn labelled(label: &str) -> Regex {
    Regex::new(&format!(
        r"^\s*\*\*{}\s*[.:]?\s*\*\*\s*[.:]?\s*(.*)$",
        regex::escape(label)
    ))
    .expect("a valid pattern")
}

/// A line as plain text: its bold markers gone, its blanks collapsed.
fn plain(line: &str) -> String {
    line.replace("**", "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// `text` on one line: its blanks collapsed, so a line of the note stays one line.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The lines of `body` after the spec's first fenced block, when it opens with one.
fn after_spec(lines: &[&str]) -> usize {
    let fence = |line: &&str| pystr::strip(line).starts_with("```");
    match lines.iter().position(fence) {
        Some(open)
            if lines[..open]
                .iter()
                .all(|line| pystr::strip(line).is_empty()) =>
        {
            lines[open + 1..]
                .iter()
                .position(fence)
                .map_or(lines.len(), |close| open + 1 + close + 1)
        }
        _ => 0,
    }
}

/// The backticks of a line that opens or closes a block of code, and what follows them; none on any other line. One
/// indented by four spaces is text of the block it is in.
fn fence(line: &str) -> Option<(usize, &str)> {
    let mark = line.trim_start_matches(' ');
    let kind = mark.trim_start_matches('`');
    let ticks = mark.len() - kind.len();
    (ticks >= 3 && line.len() - mark.len() < 4).then(|| (ticks, pystr::strip(kind)))
}

/// `body` with the spec's data block after everything else, when it opens with one: a person meets the proposal first
/// (#972). Nothing is taken out but the line breaks where the two meet, and the rest keeps its order. A first block of
/// another kind is part of the text and stays where it is, and so does one that never closes.
pub fn data_last(body: &str) -> String {
    let mut lines = body
        .split_inclusive('\n')
        .scan(0, |end, line| {
            *end += line.len();
            Some((*end, line))
        })
        .skip_while(|(_, line)| pystr::strip(line).is_empty());
    let close = lines
        .next()
        .and_then(|(_, line)| fence(line))
        .filter(|(_, kind)| matches!(kind.to_lowercase().as_str(), "yaml" | "yml"))
        .and_then(|(ticks, _)| {
            lines.find(|(_, line)| {
                fence(line).is_some_and(|(closing, rest)| closing >= ticks && rest.is_empty())
            })
        });
    let breaks = ['\r', '\n'];
    match close.map(|(end, _)| body.split_at(end)) {
        Some((block, rest)) if !pystr::strip(rest).is_empty() => format!(
            "{}\n\n{}",
            rest.trim_matches(breaks),
            block.trim_matches(breaks)
        ),
        _ => body.to_owned(),
    }
}

/// The paragraph that starts at `from`: its lines up to the first blank one.
fn paragraph(lines: &[&str], from: usize) -> String {
    lines[from..]
        .iter()
        .take_while(|line| !pystr::strip(line).is_empty())
        .map(|line| plain(line))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// What a task wants, from its spec, for «what it is about» (§3): the paragraph a bold label of the format opens
/// (`**Goal.**`, then `**Change.**`), the text after the label, or the paragraph after it when the label stands alone;
/// without one, the first paragraph after the spec's YAML block that is not a heading. Plain text, at most `room`
/// characters, cut at a word; none for an empty spec.
pub fn goal_of(body: &str, room: usize) -> Option<String> {
    let lines = pystr::split_lines(body);
    let start = after_spec(&lines);
    let found = words().spec.goal.iter().find_map(|label| {
        let pattern = labelled(label);
        lines.iter().enumerate().skip(start).find_map(|(at, line)| {
            let rest = pattern.captures(line)?.get(1)?.as_str();
            if pystr::strip(rest).is_empty() {
                let next = (at + 1..lines.len()).find(|n| !pystr::strip(lines[*n]).is_empty())?;
                Some(paragraph(&lines, next))
            } else {
                let more = paragraph(&lines, at + 1);
                let head = plain(rest);
                Some(if more.is_empty() {
                    head
                } else {
                    format!("{head} {more}")
                })
            }
        })
    });
    let text = found.or_else(|| {
        let first = (start..lines.len()).find(|n| {
            let line = pystr::strip(lines[*n]);
            !line.is_empty() && !line.starts_with('#')
        })?;
        Some(paragraph(&lines, first))
    })?;
    let text = pystr::strip(&text);
    (!text.is_empty()).then(|| shorten(text, room))
}

/// A report as the story and «what it is about» cite it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportLine {
    /// The path in the dossier, `.regia/report/<file>`.
    pub path: String,
    /// The day at the head of its file's name.
    pub date: String,
    /// Its task, only when the tracker has that issue: a report never makes the story cite an issue that is not
    /// there (Acceptance 3 of #479).
    pub task: Option<u64>,
    /// `done`, `gate`, `proposal`, `failed`, as written; none when it does not say.
    pub kind: Option<String>,
    /// Its summary key, or its first line, cut at the format's length (`summary_line`); empty when it does not read.
    pub summary: String,
}

/// The summary of the report at `path` in the dossier `folder`: its summary key, else its first line. A link, or a
/// file that does not read, has none.
fn report_summary(folder: &Path, path: &str) -> String {
    let file = folder.join(path);
    if !fs::symlink_metadata(&file).is_ok_and(|metadata| metadata.is_file()) {
        return String::new();
    }
    fs::read_to_string(&file)
        .map(|text| summary_line(&text))
        .unwrap_or_default()
}

/// The newest report of task `number` in the dossier `folder`, by its file's name, with its summary: what came of
/// the task, for «what it is about» (§3). None when the task has no report.
pub fn latest_report(folder: &Path, number: u64) -> Result<Option<ReportLine>, MoviolaError> {
    let Some(report) = read_reports(folder)?
        .into_iter()
        .rfind(|report| u64::try_from(report.task).ok() == Some(number))
    else {
        return Ok(None);
    };
    let path = report_path(&report.file);
    Ok(Some(ReportLine {
        summary: report_summary(folder, &path),
        date: report.date.unwrap_or_default(),
        task: Some(number),
        kind: report.kind.as_str().map(str::to_owned),
        path,
    }))
}

/// An issue the story cites: the tracker gave its number, its title and its address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StoryIssue {
    pub number: u64,
    /// As the tracker has it: the note and the view each make one line of it.
    pub title: String,
    pub url: Option<String>,
}

/// The last milestone's «in brief» (#430), with its instant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InBrief {
    pub text: String,
    pub at: String,
}

/// A project's story since its start (§2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectStory {
    pub project: String,
    pub since: ProjectSince,
    pub closed: Vec<StoryIssue>,
    /// The issues that changed and are still open.
    pub changed: usize,
    pub reports: Vec<ReportLine>,
    /// The commits since the start, those the facts cut included.
    pub commits: usize,
    pub decisions: usize,
    pub in_brief: Option<InBrief>,
}

impl ProjectStory {
    /// Whether the project has news (§1.3): an issue closed or changed, a report, a commit or a decision.
    pub fn has_news(&self) -> bool {
        !self.closed.is_empty()
            || self.changed > 0
            || !self.reports.is_empty()
            || self.commits > 0
            || self.decisions > 0
    }
}

/// The story of one project from its facts (`moviola::collect` from its start, #492): every closed issue with its title,
/// every report in the facts with its kind and summary, read in the dossier `folder`, and the counts. `title` gives an
/// issue's title when the tracker has it: the facts carry none, as they keep the prototype's shape (#965), and a report's
/// task the tracker does not have is cited by the report's path alone.
pub fn story_of<'a>(
    facts: &Facts,
    since: ProjectSince,
    folder: &Path,
    title: &dyn Fn(u64) -> Option<&'a str>,
    in_brief: Option<InBrief>,
) -> ProjectStory {
    let number = |value: &crate::moviola::pyjson::Json| match value {
        crate::moviola::pyjson::Json::Int(n) => u64::try_from(*n).ok(),
        _ => None,
    };
    let closed = facts
        .issues
        .closed
        .iter()
        .filter_map(|issue| {
            let number = number(&issue.number)?;
            Some(StoryIssue {
                number,
                title: title(number).unwrap_or_default().to_owned(),
                url: issue.url.as_str().map(str::to_owned),
            })
        })
        .collect();
    let reports = facts
        .reports
        .iter()
        .map(|report| ReportLine {
            path: report.path.clone(),
            date: report.date.clone(),
            task: u64::try_from(report.task)
                .ok()
                .filter(|task| title(*task).is_some()),
            kind: report.kind.as_str().map(str::to_owned),
            summary: report_summary(folder, &report.path),
        })
        .collect();
    ProjectStory {
        project: facts.project.clone(),
        since,
        closed,
        changed: facts.issues.changed.len(),
        reports,
        commits: facts.commits.list.len() + facts.commits.truncated,
        decisions: facts.decisions.len(),
        in_brief,
    }
}

/// How a decision was given, as the decisions' journal keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// The letter of one of the memo's options.
    Option(String),
    /// An answer in the owner's words, as they gave it.
    Words(String),
    Approve,
    /// A Proposal discarded, which no answer goes with.
    Discard,
    /// A Decision discarded, with the letter of one of its memo's options (#972).
    DiscardOption(String),
    /// A Decision discarded, with an answer in the owner's words (#972).
    DiscardWords(String),
}

/// What the core wrote for a decision, as its journal keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applied {
    Written {
        comment_url: Option<String>,
        status: Option<Status>,
    },
    /// The comment written, the status not.
    Partial {
        comment_url: Option<String>,
        reason: String,
    },
    /// An irreversible decision the owner did not confirm.
    Declined,
    /// The task changed after it was shown: nothing written.
    Changed,
    Failed {
        reason: String,
    },
}

/// The owner's answer to a question of the dailies (§4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Decided {
        choice: Choice,
        applied: Applied,
    },
    /// «Defer»: nothing written; the task stays in the queue.
    Deferred,
    /// «Let's discuss it»: the context copied for a chat; nothing written, the task stays in the queue.
    Discussed,
}

/// A task of the queue, as the note names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueItem {
    pub number: u64,
    pub title: String,
    pub url: Option<String>,
}

/// Why a task is still in the queue at the close (§7, «In coda»).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Left {
    Deferred,
    Discussed,
    NotReached,
    /// Decided, and nothing reached the tracker: declined, changed meanwhile or failed (§5: the task stays in the
    /// queue).
    NotApplied,
}

/// What the closing note says (§7).
#[derive(Debug, Clone)]
pub struct NoteInput<'a> {
    /// The UTC minute the dailies opened: the note's name and first line.
    pub opened: Timestamp,
    /// Each project's start, in the projects' order.
    pub since: &'a [ProjectSince],
    /// The projects reviewed, for the dailies of some projects only; none for the whole dailies, whose note has no
    /// perimeter line.
    pub perimeter: Option<&'a [String]>,
    /// The stories of the projects with news, in the projects' order.
    pub stories: &'a [ProjectStory],
    /// The projects without news.
    pub idle: &'a [String],
    /// The projects whose facts did not read, with why.
    pub unread: &'a [(String, String)],
    /// The answers given before the dailies opened that no note has (#966), oldest first, each with its instant.
    pub earlier: &'a [(QueueItem, Reply, Timestamp)],
    /// The questions answered, in the queue's order.
    pub answered: &'a [(QueueItem, Reply)],
    /// The tasks still in the queue, in its order.
    pub left: &'a [(QueueItem, Left)],
    /// The open tasks a task discarded in these answers was blocking, with that task's number (§5, «Non farlo»), and the
    /// instant of the discard when it is of before the dailies (#966).
    pub orphaned: &'a [(QueueItem, u64, Option<Timestamp>)],
}

/// `Dal:` (§7): one value when every project has the same start; else one value per project, and the most common one
/// for the others.
fn since_line(since: &[ProjectSince]) -> String {
    let note = &words().note;
    let mut groups: Vec<(String, Vec<&str>)> = Vec::new();
    for entry in since {
        let text = entry.text();
        match groups.iter_mut().find(|(value, _)| *value == text) {
            Some((_, projects)) => projects.push(&entry.project),
            None => groups.push((text, vec![&entry.project])),
        }
    }
    match groups.as_slice() {
        [] => note.since.clone(),
        [(value, _)] => format!("{} {value}", note.since),
        _ => {
            let largest = groups
                .iter()
                .enumerate()
                .max_by(|(a, x), (b, y)| x.1.len().cmp(&y.1.len()).then(b.cmp(a)))
                .map_or(0, |(at, _)| at);
            let others = groups[largest].1.len() > 1;
            let mut parts: Vec<String> = Vec::new();
            for entry in since {
                let text = entry.text();
                if !(others && groups[largest].0 == text) {
                    parts.push(format!("{} {text}", entry.project));
                }
            }
            if others {
                parts.push(format!("{} {}", note.others, groups[largest].0));
            }
            format!("{} {}", note.since, parts.join("; "))
        }
    }
}

/// An issue as a line of the note names it: its number, then its address when there is one.
fn issue_head(number: u64, url: Option<&str>) -> String {
    match url {
        Some(url) => format!("#{number} {url}"),
        None => format!("#{number}"),
    }
}

fn item_head(item: &QueueItem) -> String {
    issue_head(item.number, item.url.as_deref())
}

fn status_word(status: Status) -> String {
    crate::v1::status_label(status).unwrap_or_else(|| status.id().to_owned())
}

/// `<answer>; applied: <comment and status, or nothing>` (§7).
fn reply_text(reply: &Reply) -> String {
    let a = &words().answer;
    let with_reason = |head: &str, reason: &str| {
        let reason = shorten(&one_line(reason), GOAL_ROOM);
        if reason.is_empty() {
            head.to_owned()
        } else {
            format!("{head}: {reason}")
        }
    };
    // The owner's words after `head`, or `bare` when nothing is left of them.
    let in_words = |head: &str, bare: &str, text: &str| {
        let text = shorten(&plain(text), GOAL_ROOM);
        if text.is_empty() {
            bare.to_owned()
        } else {
            format!("{head}: {text}")
        }
    };
    let (answer, applied) = match reply {
        Reply::Deferred => (a.defer.clone(), a.nothing.clone()),
        Reply::Discussed => (a.discuss.clone(), a.nothing.clone()),
        Reply::Decided { choice, applied } => {
            let answer = match choice {
                Choice::Option(letter) => letter.clone(),
                Choice::Words(text) => in_words(&a.other, &a.other, text),
                Choice::Approve => a.approve.clone(),
                Choice::Discard => a.discard.clone(),
                Choice::DiscardOption(letter) => format!("{} {letter}", a.discard_answer),
                Choice::DiscardWords(text) => in_words(&a.discard_answer, &a.discard, text),
            };
            let applied = match applied {
                Applied::Written {
                    comment_url,
                    status,
                } => {
                    let mut parts = Vec::new();
                    if let Some(url) = comment_url {
                        parts.push(format!("{} {url}", a.comment));
                    }
                    if let Some(status) = status {
                        parts.push(format!("{} {}", a.status, status_word(*status)));
                    }
                    if parts.is_empty() {
                        a.nothing.clone()
                    } else {
                        parts.join(", ")
                    }
                }
                Applied::Partial {
                    comment_url,
                    reason,
                } => {
                    let comment = match comment_url {
                        Some(url) => format!("{} {url}", a.comment),
                        None => a.comment.clone(),
                    };
                    format!("{comment}, {}", with_reason(&a.status_not_written, reason))
                }
                Applied::Declined => with_reason(&a.nothing, &a.declined),
                Applied::Changed => with_reason(&a.nothing, &a.changed),
                Applied::Failed { reason } => with_reason(&a.nothing, reason),
            };
            (answer, applied)
        }
    };
    format!("{answer}; {} {applied}", a.applied)
}

/// The UTC day of `at`.
fn utc_day(at: Timestamp) -> String {
    at.strftime("%Y-%m-%d").to_string()
}

/// The day of an answer given before the dailies that tell it opened (#966).
fn given_on(at: Timestamp) -> String {
    words().answer.given.replace("{date}", &utc_day(at))
}

/// A row of the questions: the task, the day when the answer is of before the dailies, and the answer.
fn answer_row(item: &QueueItem, given: Option<Timestamp>, reply: &Reply) -> String {
    let mut title = one_line(&item.title);
    if let Some(at) = given {
        title = format!("{title} {}", given_on(at));
    }
    format!("- {} — {title} → {}", item_head(item), reply_text(reply))
}

/// The rows of some notes that tell an answer, each with its note's minute, so that no answer is told twice (#966). A
/// note is named by the minute its dailies opened, where the next ones start, so its own answers come after its name.
pub struct Told<'a>(Vec<(Timestamp, &'a str)>);

impl<'a> Told<'a> {
    pub fn of(notes: &'a [NoteFile]) -> Told<'a> {
        let mut rows = Vec::new();
        for note in notes {
            let Some(minute) = note_minute(&note.name) else {
                continue;
            };
            let answers = note.text.lines().filter(|row| row.starts_with("- #"));
            rows.extend(answers.map(|row| (minute, row)));
        }
        Told(rows)
    }

    /// Whether a note has the answer `reply` to task `number`, given at `at`. An answer with a comment is the one whose
    /// comment has that address. A Proposal approved or discarded has none: it is the row with the same choice and the
    /// same writes, so an attempt that wrote nothing is not taken for it. The words of those two choices never change, or
    /// the next note would tell again what the notes already written have. A task may have that answer twice, so a row
    /// stands for one answer and is used up: ask for all of them, oldest first. A row with a day tells an answer of that
    /// day, one without an answer given since its dailies opened.
    pub fn take(&mut self, number: u64, reply: &Reply, at: Timestamp) -> bool {
        let head = format!("- #{number} ");
        let said = format!(" → {}", reply_text(reply));
        let address = match reply {
            Reply::Decided {
                applied: Applied::Written { comment_url, .. } | Applied::Partial { comment_url, .. },
                ..
            } => comment_url.as_deref(),
            _ => None,
        };
        let comment = address.map(|url| format!("{} {url}", words().answer.comment));
        let applied = format!("; {} ", words().answer.applied);
        let (dated, _) = words()
            .answer
            .given
            .split_once("{date}")
            .unwrap_or_default();
        let found = self.0.iter().position(|(minute, row)| {
            let Some(row) = row.strip_prefix(&head) else {
                return false;
            };
            if let Some(comment) = &comment {
                // In what was written, which comes after the owner's words: they may quote another's. And the address to its
                // end: the first digits of a longer one are another comment's.
                let written = row.rsplit_once(&applied).map(|(_, written)| written);
                let rest = written.and_then(|written| written.strip_prefix(comment.as_str()));
                return rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(','));
            }
            row.strip_suffix(&said).is_some_and(|title| {
                if title.contains(dated) {
                    title.ends_with(&given_on(at))
                } else {
                    at >= *minute
                }
            })
        });
        found.map(|row| self.0.remove(row)).is_some()
    }
}

/// The story's lines of one project (§2): each closed task on a line of its own, all of them.
fn story_lines(story: &ProjectStory, out: &mut Vec<String>) {
    let s = &words().story;
    out.push(format!("### {}", story.project));
    if !story.closed.is_empty() {
        out.push(format!("- {}:", s.closed));
        for issue in &story.closed {
            let head = issue_head(issue.number, issue.url.as_deref());
            let title = one_line(&issue.title);
            out.push(if title.is_empty() {
                format!("  - {head}")
            } else {
                format!("  - {head} — {title}")
            });
        }
    }
    for report in &story.reports {
        let mut line = format!("- {}:", s.reports);
        if let Some(task) = report.task {
            line.push_str(&format!(" #{task}"));
        }
        if let Some(kind) = &report.kind {
            line.push_str(&format!(" {kind}"));
        }
        if !report.summary.is_empty() {
            line.push_str(&format!(" — {}", report.summary));
        }
        line.push_str(&format!(" (`{}`)", report.path));
        out.push(line);
    }
    let mut counts = Vec::new();
    if story.changed > 0 {
        counts.push(format!("{} {}", s.changed, story.changed));
    }
    if story.commits > 0 {
        counts.push(format!("{} {}", s.commits, story.commits));
    }
    if story.decisions > 0 {
        counts.push(format!("{} {}", s.decisions, story.decisions));
    }
    if !counts.is_empty() {
        out.push(format!("- {}", counts.join(" · ")));
    }
    if let Some(brief) = &story.in_brief {
        out.push(format!("- {}: {}", s.in_brief, one_line(&brief.text)));
    }
}

/// The closing note (§7): the heading with the minute, `Dal:`, the perimeter line for the dailies of some projects
/// alone, the story by project, the questions answered, those of before the dailies first (#966), and what stays in the
/// queue. Every line has the issue's address when the tracker gave one.
pub fn render_note(input: &NoteInput<'_>) -> String {
    let w = words();
    let (note, story) = (&w.note, &w.story);
    let mut out = vec![
        format!(
            "{} {} {}",
            note.heading,
            input.opened.strftime("%Y-%m-%d %H:%M"),
            note.utc
        ),
        String::new(),
        since_line(input.since),
    ];
    if let Some(projects) = input.perimeter {
        out.push(format!("{} {}", note.perimeter, projects.join(", ")));
    }
    out.push(String::new());
    out.push(note.story.clone());
    out.push(String::new());
    let week: Vec<&str> = input
        .since
        .iter()
        .filter(|entry| entry.from == SinceFrom::Week)
        .map(|entry| entry.project.as_str())
        .collect();
    if let Some(first) = input
        .since
        .iter()
        .find(|entry| entry.from == SinceFrom::Week)
    {
        out.push(format!(
            "{} {}",
            story.week.replace("{date}", &first.text()),
            week.join(", ")
        ));
        out.push(String::new());
    }
    if input.stories.is_empty() {
        out.push(story.nothing.clone());
        out.push(String::new());
    }
    for entry in input.stories {
        story_lines(entry, &mut out);
        out.push(String::new());
    }
    if !input.idle.is_empty() {
        out.push(format!("{} {}", story.idle, input.idle.join(", ")));
    }
    if !input.unread.is_empty() {
        let unread: Vec<String> = input
            .unread
            .iter()
            .map(|(project, why)| format!("{project} ({})", one_line(why)))
            .collect();
        out.push(format!("{} {}", story.unread, unread.join("; ")));
    }
    if !input.idle.is_empty() || !input.unread.is_empty() {
        out.push(String::new());
    }
    out.push(note.questions.clone());
    if input.earlier.is_empty() && input.answered.is_empty() {
        out.push(note.empty.clone());
    }
    for (item, reply, at) in input.earlier {
        out.push(answer_row(item, Some(*at), reply));
    }
    for (item, reply) in input.answered {
        out.push(answer_row(item, None, reply));
    }
    out.push(String::new());
    out.push(note.queue.clone());
    if input.left.is_empty() && input.orphaned.is_empty() {
        out.push(note.empty.clone());
    }
    let a = &w.answer;
    for (item, left) in input.left {
        let why = match left {
            Left::Deferred => &a.deferred,
            Left::Discussed => &a.discussed,
            Left::NotReached => &a.not_reached,
            Left::NotApplied => &a.not_applied,
        };
        out.push(format!("- {} — {why}", item_head(item)));
    }
    for (item, blocker, before) in input.orphaned {
        let why = match before {
            Some(at) => a.orphaned_before.replace("{date}", &utc_day(*at)),
            None => a.orphaned.clone(),
        };
        let why = why.replace("{n}", &blocker.to_string());
        out.push(format!("- {} — {why}", item_head(item)));
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

/// The projects of `stories` grouped as the story shows them: those with news, then the idle ones' ids.
pub fn split_news(stories: Vec<ProjectStory>) -> (Vec<ProjectStory>, Vec<String>) {
    let (news, idle): (Vec<_>, Vec<_>) = stories.into_iter().partition(ProjectStory::has_news);
    (news, idle.into_iter().map(|story| story.project).collect())
}

/// The projects whose starts differ, for the line at the head of the story (§2): each distinct start with its projects,
/// in the projects' order.
pub fn starts(since: &[ProjectSince]) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for entry in since {
        out.entry(entry.text())
            .or_default()
            .push(entry.project.clone());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse::<Timestamp>().unwrap()
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|id| (*id).to_owned()).collect()
    }

    fn note(name: &str, body: &str) -> NoteFile {
        NoteFile {
            name: name.to_owned(),
            text: format!("# heading\n\n{body}\n"),
        }
    }

    /// #972: the data block that opens a spec goes after the proposal, whole, and nothing else moves.
    #[test]
    fn the_data_block_that_opens_a_text_is_shown_last() {
        let data = "```yaml\nproject: garden\nsize: S\n```";
        let text =
            "    shed, then pond\n\n```yaml\nkept: here\n```\n\n1. Where? A) north · B) south";
        assert_eq!(
            data_last(&format!("{data}\n\n{text}\n")),
            format!("{text}\n\n{data}")
        );
        let windows = format!("\n{data}\nMove the pond.\n").replace('\n', "\r\n");
        assert_eq!(
            data_last(&windows).replace("\r\n", "\n"),
            format!("Move the pond.\n\n{data}")
        );
        // A fence within the data does not end it, and the spaces of either part stay.
        for (body, shown) in [
            (
                "```yaml\nexample: |\n    ```js\n    dig()\n```\nMove the shed.",
                "Move the shed.\n\n```yaml\nexample: |\n    ```js\n    dig()\n```",
            ),
            (
                "  ````yml\nsize: S\n```\n  ````\n\nMove it.  \t\n",
                "Move it.  \t\n\n  ````yml\nsize: S\n```\n  ````",
            ),
        ] {
            assert_eq!(data_last(body), shown);
        }
        for same in [
            text,
            data,
            "",
            "```yaml\nnever: closed\n\nMove the pond.",
            "```text\na drawing\n```\n\nMove the pond.",
            "Move the pond.\n\n```yaml\nsize: S\n```\n",
        ] {
            assert_eq!(data_last(same), same);
        }
    }

    #[test]
    fn a_note_is_named_by_its_utc_minute_and_read_back() {
        let opened = at("2026-12-23T00:45:59Z");
        let name = note_name(opened);
        assert_eq!(name, format!("2026-12-23-0045{}", words().note.extension));
        assert_eq!(note_minute(&name), Some(at("2026-12-23T00:45:00Z")));
        for other in [
            "2026-12-23-0045.txt",
            "2026-12-23-004.md",
            "x026-12-23-0045.md",
            "2026-13-23-0045.md",
        ] {
            assert_eq!(note_minute(other), None, "{other}");
        }
    }

    #[test]
    fn the_perimeter_is_the_first_line_s_ids_as_whole_words_cut_at_a_quote() {
        let known = ids(&["alpha", "alpha-two", "beta", "gamma"]);
        let line = &words().note.perimeter;
        assert_eq!(perimeter("no line here", &known), None);
        assert_eq!(
            perimeter(&format!("{line} alpha-two, beta\n{line} gamma"), &known),
            Some(vec!["alpha-two", "beta"]),
            "the hyphen is part of an id, and only the first line counts"
        );
        let quoted = format!("{line} **only beta** («dailies alpha»)");
        assert_eq!(perimeter(&quoted, &known), Some(vec!["beta"]));
        let parenthesis = format!("{line} gamma (asked for alpha)");
        assert_eq!(perimeter(&parenthesis, &known), Some(vec!["gamma"]));
        assert_eq!(perimeter(&format!("{line} «alpha»"), &known), Some(vec![]));
    }

    #[test]
    fn each_project_starts_at_the_newest_note_that_covers_it_or_a_week_ago() {
        let line = &words().note.perimeter;
        let projects = ids(&["alpha", "beta", "gamma"]);
        let notes = [
            note("2026-12-20-0700.md", "body"),
            note("2026-12-21-0800.md", &format!("{line} beta")),
            note("2026-12-22-0900.md", &format!("{line} beta, gamma")),
            note("2026-12-30-0900.md", "a note after now does not count"),
        ];
        let now = at("2026-12-23T10:00:00Z");
        let since = since_of(&projects, &notes, now);
        let texts: Vec<String> = since.iter().map(ProjectSince::text).collect();
        assert_eq!(
            texts,
            [
                "2026-12-20T07:00:00Z",
                "2026-12-22T09:00:00Z",
                "2026-12-22T09:00:00Z"
            ]
        );
        assert_eq!(since[0].from, SinceFrom::Note("2026-12-20-0700.md".into()));
        let none = since_of(&projects, &[], now);
        assert!(none.iter().all(|entry| entry.from == SinceFrom::Week));
        assert_eq!(none[0].text(), "2026-12-16");
        assert_eq!(none[0].at, at("2026-12-16T00:00:00Z"));
    }

    #[test]
    fn the_goal_is_the_labelled_paragraph_or_the_first_after_the_spec() {
        let spec = "```yaml\nkind: x\n```\n\nIntro line.\n\n**Target:** a file.\n\n**Change.**\n1. **Do** this.\n2. Then that.\n\n**Goal.** Make the screen work,\nend to end.\n";
        assert_eq!(
            goal_of(spec, 240).as_deref(),
            Some("Make the screen work, end to end."),
            "the first label of the format wins, wherever it is"
        );
        let change = "```yaml\nkind: x\n```\n\n**Change:**\n1. **Do** this.\n2. Then that.\n";
        assert_eq!(
            goal_of(change, 240).as_deref(),
            Some("1. Do this. 2. Then that.")
        );
        let prose = "```yaml\nkind: x\n```\n\n## A heading\n\nThe first paragraph,\nin two lines.\n\nThe second.";
        assert_eq!(
            goal_of(prose, 240).as_deref(),
            Some("The first paragraph, in two lines.")
        );
        assert_eq!(goal_of("```yaml\nkind: x\n```\n", 240), None);
        let long = format!("**Goal.** {}", "word ".repeat(100));
        let cut = goal_of(&long, 40).unwrap();
        assert!(cut.chars().count() <= 40 && cut.ends_with('…'), "{cut}");
    }

    #[test]
    fn dal_has_one_value_or_one_per_project_and_the_others() {
        let entry = |project: &str, text: &str| ProjectSince {
            project: project.to_owned(),
            at: at(text),
            from: SinceFrom::Note(String::new()),
        };
        let since = &words().note.since;
        let others = &words().note.others;
        let same = [
            entry("a", "2026-12-20T07:00:00Z"),
            entry("b", "2026-12-20T07:00:00Z"),
        ];
        assert_eq!(since_line(&same), format!("{since} 2026-12-20T07:00:00Z"));
        let mixed = [
            entry("a", "2026-12-20T07:00:00Z"),
            entry("b", "2026-12-22T09:00:00Z"),
            entry("c", "2026-12-20T07:00:00Z"),
        ];
        assert_eq!(
            since_line(&mixed),
            format!("{since} b 2026-12-22T09:00:00Z; {others} 2026-12-20T07:00:00Z")
        );
        let all_different = [
            entry("a", "2026-12-20T07:00:00Z"),
            entry("b", "2026-12-22T09:00:00Z"),
        ];
        assert_eq!(
            since_line(&all_different),
            format!("{since} a 2026-12-20T07:00:00Z; b 2026-12-22T09:00:00Z")
        );
    }
}

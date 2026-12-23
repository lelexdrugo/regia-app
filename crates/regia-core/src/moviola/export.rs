//! `moviola export`: a project's story as a Markdown document, the prototype's `esporta.py`
//! (`tools/moviola/esporta.py` of the dossier), byte for byte in the prototype's language. It reads the moviola's files
//! and the decisions' files and writes nothing; no model, no clock, no random value, so two exports of the same store
//! are the same bytes. The words come from the caller, by the catalog's ids ([`Say`]): the core names the messages and
//! lays out the Markdown, and never writes a sentence of its own.
//!
//! The document has a timeline, then a section for each direction with its milestones by instant (parents before
//! children at the same instant). For each milestone: kind, health, parents (branches and rejoins), references, and
//! the decisions of its period as pointers to lines of `decisioni.md`, of its archives and of the journal, never
//! copied. References are relative to the dossier's folder and resolved here, when the document is written: a file or
//! a commit that is not on this machine is said so. An issue has the tracker's link, never checked: the moviola does no
//! network.
//!
//! It reads the records as the rest of the product does (`mod.rs`), with these differences from the prototype, which
//! reads them raw: titles and texts are normalized (threat model T19), and so is the whole document, ids and references
//! included; a value outside a closed list, or of another
//! type than its field's, makes the file unreadable; a link on the way to a file is refused, and a decisions' file that
//! is a link is skipped; a milestone whose instant does not read is an error under a filter of dates, where the
//! prototype fails on Python's `TypeError`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::collect::is_archive;
use super::files::{Fields, moviola_dir, read_lines, read_sidecar};
use super::format::format;
use super::links::LinkSettings;
use super::records::{self, DirectionStatus, Health, Milestone, MilestoneKind};
use super::{MoviolaError, ProjectGit, Range, RangeError, parse_ts};
use crate::pystr;
use crate::reference::{NotAPathForm, resolve};
use crate::text::normalize;

/// The words of the document: the catalog's message `id` with its arguments, each a text.
pub type Say<'a> = &'a dyn Fn(&str, &[(&str, &str)]) -> String;

/// What to export: the project, its dossier's folder, and the filters, each as the user wrote it.
#[derive(Debug, Clone, Copy)]
pub struct ExportRequest<'a> {
    pub project: &'a str,
    pub folder: &'a Path,
    /// Only the milestones from this date (`YYYY-MM-DD`) or ISO 8601 instant.
    pub from: Option<&'a str>,
    /// Only the milestones up to this date, included, or instant.
    pub to: Option<&'a str>,
    /// Only the milestones of this direction, the main one included.
    pub direction: Option<&'a str>,
}

/// Why there is no document.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    /// No milestone and no direction: the moviola's folder, as the prototype names it.
    #[error("no milestone and no direction in {}", .0.display())]
    Empty(PathBuf),
    #[error("unknown direction: {direction} (known: {})", .known.join(", "))]
    UnknownDirection {
        direction: String,
        known: Vec<String>,
    },
    #[error(transparent)]
    Range(#[from] RangeError),
    #[error(transparent)]
    Moviola(#[from] MoviolaError),
}

/// What `moviola export --output` prints of the document it wrote: its milestones (the lines that start `#### `), its
/// bytes in UTF-8 and their SHA-256, in hex.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportSummary {
    pub milestones: usize,
    pub bytes: usize,
    pub sha256: String,
}

/// The summary of `text`, as the prototype's `cmd_esporta` counts it.
pub fn export_summary(text: &str) -> ExportSummary {
    ExportSummary {
        milestones: pystr::split_lines(text)
            .iter()
            .filter(|line| line.starts_with("#### "))
            .count(),
        bytes: text.len(),
        sha256: format!("{:x}", Sha256::digest(text.as_bytes())),
    }
}

/// The catalog's id of the sentence a reference that is not a path is written with: «not a path (<form>)».
pub fn not_a_path_id(form: NotAPathForm) -> &'static str {
    match form {
        NotAPathForm::Link => "moviola-export-not-a-path-link",
        NotAPathForm::Command => "moviola-export-not-a-path-command",
        NotAPathForm::MachineLocation => "moviola-export-not-a-path-location",
        NotAPathForm::NamePlaceholder => "moviola-export-not-a-path-name-placeholder",
        NotAPathForm::UnknownPlaceholder => "moviola-export-not-a-path-placeholder",
    }
}

fn kind_id(kind: MilestoneKind) -> &'static str {
    match kind {
        MilestoneKind::Milestone => "moviola-export-kind-milestone",
        MilestoneKind::Decision => "moviola-export-kind-decision",
        MilestoneKind::Gate => "moviola-export-kind-gate",
        MilestoneKind::Exception => "moviola-export-kind-exception",
        MilestoneKind::Exploration => "moviola-export-kind-exploration",
        MilestoneKind::Rejoin => "moviola-export-kind-rejoin",
        MilestoneKind::Abandonment => "moviola-export-kind-abandonment",
    }
}

fn health_id(health: Health) -> &'static str {
    match health {
        Health::Healthy => "moviola-export-health-healthy",
        Health::AtRisk => "moviola-export-health-at-risk",
        Health::WaitingOnOwner => "moviola-export-health-waiting-on-owner",
    }
}

fn status_id(status: DirectionStatus) -> &'static str {
    match status {
        DirectionStatus::Active => "moviola-export-status-active",
        DirectionStatus::Abandoned => "moviola-export-status-abandoned",
        DirectionStatus::Rejoined => "moviola-export-status-rejoined",
    }
}

/// `_riga`: a text on one line, its whitespace runs one space each, as Python's `" ".join(str(text).split())`.
fn one_line(text: &str) -> String {
    text.split(pystr::is_space)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `_VOCE`: an entry of the decisions, `- YYYY-MM-DD ·`, after any whitespace (Python's `\s`).
fn entry() -> &'static Regex {
    static ENTRY: OnceLock<Regex> = OnceLock::new();
    ENTRY.get_or_init(|| {
        Regex::new(r"\A[\s\x1c-\x1f]*- (\d{4}-\d{2}-\d{2}) ·").expect("the pattern of an entry")
    })
}

/// A milestone and the `snapshot` it names, as written: the record of `read_milestones` and the one key it does not
/// carry.
struct Read {
    milestone: Milestone,
    snapshot: Option<String>,
}

/// The milestones by instant, then id (`dati.milestones`), each with its `snapshot`. A title is whole, where the
/// view's records cut it at [`crate::text::TITLE_LIMIT`]: the document writes it as the prototype does, normalized but
/// not cut; so are the checks of its process, which the prototype writes as they are.
fn read(folder: &Path) -> Result<Vec<Read>, MoviolaError> {
    let dir = moviola_dir(folder)?;
    let format = format();
    let mut out = read_lines(dir.as_deref(), &format.milestones)?
        .iter()
        .map(|(place, record)| {
            let fields = Fields::new(place, record);
            let mut milestone = records::milestone(&fields)?;
            milestone.title = normalize(&fields.text(&format.milestone.title)?);
            if let (Some(process), Some(raw)) = (
                milestone.process.as_mut(),
                fields.object(&format.milestone.process)?,
            ) {
                process.checks = raw
                    .texts(&format.process.checks)?
                    .iter()
                    .map(|check| normalize(check))
                    .collect();
            }
            Ok(Read {
                milestone,
                snapshot: fields.opt_text(&format.milestone.snapshot)?,
            })
        })
        .collect::<Result<Vec<_>, MoviolaError>>()?;
    out.sort_by(|a, b| (&a.milestone.ts, &a.milestone.id).cmp(&(&b.milestone.ts, &b.milestone.id)));
    Ok(out)
}

/// The directions in the file's order (`dati.direzioni`), their titles whole as the milestones' are.
fn read_directions(folder: &Path) -> Result<Vec<records::Direction>, MoviolaError> {
    let dir = moviola_dir(folder)?;
    let format = format();
    read_lines(dir.as_deref(), &format.directions)?
        .iter()
        .map(|(place, record)| {
            let fields = Fields::new(place, record);
            let mut direction = records::direction(&fields)?;
            direction.title = normalize(&fields.text(&format.direction.title)?);
            Ok(direction)
        })
        .collect()
}

/// `ordina`: by instant and id, the parents before their children at the same instant (a depth-first order, kept on
/// a stack of its own so a long chain cannot overflow the thread's). Of two records with one id, the first by instant
/// is shown and the last is the parent the others name, as in the prototype's dictionary.
fn order(all: Vec<Read>) -> Vec<Read> {
    let picked = order_of(&all);
    let mut slots: Vec<Option<Read>> = all.into_iter().map(Some).collect();
    picked
        .into_iter()
        .filter_map(|index| slots[index].take())
        .collect()
}

/// The indexes of `all` in the order of [`order`].
fn order_of(all: &[Read]) -> Vec<usize> {
    let by_id: HashMap<&str, usize> = all
        .iter()
        .enumerate()
        .map(|(index, read)| (read.milestone.id.as_str(), index))
        .collect();
    let parents = |index: usize| {
        let mut parents: Vec<&str> = all[index]
            .milestone
            .parents
            .iter()
            .map(String::as_str)
            .collect();
        parents.sort_unstable();
        parents
    };
    let mut seen: HashSet<&str> = HashSet::new();
    let mut picked: Vec<usize> = Vec::new();
    for start in 0..all.len() {
        if !seen.insert(all[start].milestone.id.as_str()) {
            continue;
        }
        let mut stack = vec![(start, parents(start), 0_usize)];
        while let Some((index, list, next)) = stack.last_mut() {
            let Some(parent) = list.get(*next).copied() else {
                picked.push(*index);
                stack.pop();
                continue;
            };
            *next += 1;
            let ts = &all[*index].milestone.ts;
            if let Some(&found) = by_id.get(parent)
                && all[found].milestone.ts == *ts
                && seen.insert(all[found].milestone.id.as_str())
            {
                stack.push((found, parents(found), 0));
            }
        }
    }
    picked
}

/// An entry of the decisions: the file, relative to the dossier and with `/`, its line and its date.
struct Entry {
    file: String,
    line: usize,
    date: String,
}

/// Whether `name` ends as the prototype's `glob("*.md")` asks: without regard to case on Windows.
fn is_markdown(name: &str) -> bool {
    let suffix = &format().decisions.archive_suffix;
    if cfg!(windows) {
        name.to_lowercase().ends_with(&suffix.to_lowercase())
    } else {
        name.ends_with(suffix.as_str())
    }
}

/// The names in `dir` that `wanted` takes, by name; none when `dir` is missing or not a folder, an error when it is a
/// link.
fn names(dir: &Path, shown: &str, wanted: fn(&str) -> bool) -> Result<Vec<String>, MoviolaError> {
    let read_error = |source| MoviolaError::Read {
        file: shown.to_owned(),
        source,
    };
    match fs::symlink_metadata(dir) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => return Err(read_error(source)),
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return Err(MoviolaError::Link(shown.to_owned()));
        }
        Ok(metadata) if !metadata.is_dir() => return Ok(Vec::new()),
        Ok(_) => {}
    }
    let mut out = Vec::new();
    for item in fs::read_dir(dir).map_err(read_error)? {
        let item = item.map_err(read_error)?;
        if let Some(name) = item.file_name().to_str().filter(|name| wanted(name)) {
            out.push(name.to_owned());
        }
    }
    out.sort();
    Ok(out)
}

/// The prototype's dated entries: those of `decisioni.md`, then of its archives by name, then of the journal's files by
/// name. A file that is not there, or is not a regular file, has none.
fn entries(folder: &Path) -> Result<Vec<Entry>, MoviolaError> {
    let keys = &format().decisions;
    let regia = folder.join(&keys.folder);
    let mut files: Vec<(PathBuf, String)> = vec![(
        regia.join(&keys.file),
        format!("{}/{}", keys.folder, keys.file),
    )];
    for name in names(&regia, &keys.folder, is_archive)? {
        files.push((regia.join(&name), format!("{}/{name}", keys.folder)));
    }
    let journal = regia.join(&keys.journal);
    let shown_journal = format!("{}/{}", keys.folder, keys.journal);
    for name in names(&journal, &shown_journal, is_markdown)? {
        files.push((journal.join(&name), format!("{shown_journal}/{name}")));
    }
    let mut out = Vec::new();
    for (path, shown) in files {
        if !fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_file()) {
            continue;
        }
        let bytes = fs::read(&path).map_err(|source| MoviolaError::Read {
            file: shown.clone(),
            source,
        })?;
        let text = String::from_utf8(bytes).map_err(|_| MoviolaError::Invalid {
            place: shown.clone(),
            problem: "not UTF-8".to_owned(),
        })?;
        for (index, line) in pystr::split_lines(&text).into_iter().enumerate() {
            if let Some(captures) = entry().captures(line) {
                out.push(Entry {
                    file: shown.clone(),
                    line: index + 1,
                    date: captures[1].to_owned(),
                });
            }
        }
    }
    Ok(out)
}

/// The entries of one milestone's period, by file: each file's lines and dates in the order read.
type ByFile = BTreeMap<String, Vec<(usize, String)>>;

/// `decisioni_per_milestone`: an entry of day D goes to the last milestone of the first day with milestones on or
/// after D, when the day's decisions are all known; the entries after the last milestone go under `None`.
fn decisions_by_milestone(all: &[Read], entries: Vec<Entry>) -> HashMap<Option<String>, ByFile> {
    let mut days: BTreeMap<String, &str> = BTreeMap::new();
    for read in all {
        let day: String = read.milestone.ts.chars().take(10).collect();
        days.insert(day, read.milestone.id.as_str());
    }
    let mut out: HashMap<Option<String>, ByFile> = HashMap::new();
    for entry in entries {
        let key = days
            .range(entry.date.clone()..)
            .next()
            .map(|(_, id)| (*id).to_owned());
        out.entry(key)
            .or_default()
            .entry(entry.file)
            .or_default()
            .push((entry.line, entry.date));
    }
    out
}

/// A whole hash as `git log` writes it: 40 lowercase hexadecimal digits.
fn is_full_hash(text: &str) -> bool {
    text.len() == 40
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// `_intervalli`: `[3, 4, 5, 9]` is «3–5, 9».
fn ranges(numbers: &[usize]) -> String {
    let mut parts = Vec::new();
    let mut i = 0;
    while i < numbers.len() {
        let mut j = i;
        while j + 1 < numbers.len() && numbers[j + 1] == numbers[j] + 1 {
            j += 1;
        }
        parts.push(if i == j {
            numbers[i].to_string()
        } else {
            format!("{}–{}", numbers[i], numbers[j])
        });
        i = j + 1;
    }
    parts.join(", ")
}

/// `_etichette`: M01, M02… over the whole store in its order; the filters do not change them.
fn labels(all: &[Read]) -> HashMap<String, String> {
    let width = 2.max(all.len().to_string().len());
    all.iter()
        .enumerate()
        .map(|(index, read)| (read.milestone.id.clone(), format!("M{:0width$}", index + 1)))
        .collect()
}

/// A section of the document: the main direction, a direction of the file, or one only the milestones name.
struct Section {
    id: String,
    title: String,
    implicit: bool,
    record: Option<records::Direction>,
}

/// The document's writer: the words, the links, and what a milestone's card needs.
struct Writer<'a> {
    say: Say<'a>,
    folder: &'a Path,
    settings: &'a LinkSettings,
    git: &'a dyn ProjectGit,
    absent: String,
    labels: HashMap<String, String>,
    by_id: HashMap<String, usize>,
    /// The full hashes of the dossier's history, read once: a cited commit among them is on this machine without asking
    /// git again. Any other, abbreviated or not in the history, is asked one by one (`commit_esiste`).
    history: OnceLock<HashSet<String>>,
}

impl Writer<'_> {
    fn say(&self, id: &str, args: &[(&str, &str)]) -> String {
        (self.say)(id, args)
    }

    fn label(&self, id: &str) -> &str {
        self.labels.get(id).map_or("", String::as_str)
    }

    /// `rendi`: a reference as text, resolved in the dossier.
    fn path(&self, reference: &str) -> String {
        resolve(reference, self.folder)
            .render_with(&self.absent, |form| self.say(not_a_path_id(form), &[]))
    }

    fn issue(&self, number: u64) -> String {
        let text = format!("#{number}");
        match self.settings.issue_url(number) {
            Some(url) => format!("[{text}]({url})"),
            None => text,
        }
    }

    /// Whether the commit `hash` names is on this machine (`git cat-file -e <hash>^{commit}`).
    fn has_commit(&self, hash: &str) -> bool {
        let history = self.history.get_or_init(|| {
            self.git
                .log(self.folder)
                .map(|log| {
                    pystr::split_lines(&log)
                        .into_iter()
                        .filter_map(|line| line.split('\t').next())
                        .filter(|hash| is_full_hash(hash))
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default()
        });
        (is_full_hash(hash) && history.contains(hash)) || self.git.has_commit(self.folder, hash)
    }

    fn commit(&self, hash: &str) -> String {
        let short: String = hash.chars().take(7).collect();
        if !self.has_commit(hash) {
            return format!("`{short}`: {}", self.absent);
        }
        match self.settings.commit_url(hash) {
            Some(url) => format!("[{short}]({url})"),
            None => format!("`{short}`"),
        }
    }

    /// `_blocco_decisioni`.
    fn decisions(&self, by_file: Option<&ByFile>) -> Vec<String> {
        let Some(by_file) = by_file.filter(|by_file| !by_file.is_empty()) else {
            return Vec::new();
        };
        let mut out = vec![self.say("moviola-export-decisions", &[])];
        for (file, entries) in by_file {
            let mut dates: Vec<&str> = entries.iter().map(|(_, date)| date.as_str()).collect();
            dates.sort_unstable();
            dates.dedup();
            let when = match dates.as_slice() {
                [one] => (*one).to_owned(),
                [first, .., last] => {
                    self.say("moviola-export-dates", &[("first", first), ("last", last)])
                }
                [] => String::new(),
            };
            let mut lines: Vec<usize> = entries.iter().map(|(line, _)| *line).collect();
            lines.sort_unstable();
            let lines = ranges(&lines);
            let line = if entries.len() == 1 {
                self.say(
                    "moviola-export-decision-one",
                    &[("file", file), ("lines", &lines), ("when", &when)],
                )
            } else {
                self.say(
                    "moviola-export-decision-many",
                    &[
                        ("file", file),
                        ("lines", &lines),
                        ("n", &entries.len().to_string()),
                        ("when", &when),
                    ],
                )
            };
            out.push(format!("  - {line}"));
        }
        out
    }

    /// `_scheda`: a milestone's card.
    fn card(
        &self,
        read: &Read,
        all: &[Read],
        decisions: &HashMap<Option<String>, ByFile>,
    ) -> Result<Vec<String>, MoviolaError> {
        let m = &read.milestone;
        let mut out = vec![
            format!("#### {} · {}", self.label(&m.id), one_line(&m.title)),
            String::new(),
            self.say("moviola-export-when", &[("ts", &m.ts)]),
        ];
        if let Some(in_brief) = self.in_brief(&m.id)? {
            out.push(self.say("moviola-export-in-brief", &[("text", &in_brief)]));
        }
        out.push(self.say(
            "moviola-export-kind",
            &[
                ("kind", &self.say(kind_id(m.kind), &[])),
                ("health", &self.say(health_id(m.health), &[])),
                ("direction", &m.direction),
                ("id", &m.id),
            ],
        ));
        out.push(self.parents(m, all));
        if let Some(process) = &m.process {
            let found = process.defects.as_ref().and_then(|defects| defects.found);
            let closed = process.defects.as_ref().and_then(|defects| defects.closed);
            if process.round.is_some()
                || !process.checks.is_empty()
                || found.is_some()
                || closed.is_some()
            {
                let mut parts = Vec::new();
                if let Some(round) = process.round {
                    parts.push(self.say("moviola-export-round", &[("round", &round.to_string())]));
                }
                if !process.checks.is_empty() {
                    parts.push(self.say(
                        "moviola-export-checks",
                        &[("list", &process.checks.join(", "))],
                    ));
                }
                if let Some(found) = found {
                    parts.push(match closed {
                        Some(closed) => self.say(
                            "moviola-export-defects-closed",
                            &[
                                ("found", &found.to_string()),
                                ("closed", &closed.to_string()),
                            ],
                        ),
                        None => {
                            self.say("moviola-export-defects", &[("found", &found.to_string())])
                        }
                    });
                }
                out.push(self.say("moviola-export-process", &[("parts", &parts.join(" · "))]));
            }
        }
        if !m.refs.issue.is_empty() {
            let list: Vec<String> = m.refs.issue.iter().map(|&n| self.issue(n)).collect();
            out.push(self.say("moviola-export-issues", &[("list", &list.join(", "))]));
        }
        if !m.refs.commit.is_empty() {
            let list: Vec<String> = m.refs.commit.iter().map(|h| self.commit(h)).collect();
            out.push(self.say("moviola-export-commits", &[("list", &list.join(", "))]));
        }
        if !m.refs.report.is_empty() {
            out.push(self.say("moviola-export-reports", &[]));
            out.extend(
                m.refs
                    .report
                    .iter()
                    .map(|report| format!("  - {}", self.path(report))),
            );
        }
        if let Some(snapshot) = read.snapshot.as_deref().filter(|name| !name.is_empty()) {
            let path = format!("{}/{snapshot}", format().folder.join("/"));
            out.push(self.say("moviola-export-snapshot", &[("path", &self.path(&path))]));
        }
        out.extend(self.decisions(decisions.get(&Some(m.id.clone()))));
        out.push(String::new());
        Ok(out)
    }

    /// The sidecar's `in_breve` on one line, when it is a text with something in it (§5.5: the older ones have none).
    /// The rest of the sidecar is not read, as in the prototype.
    fn in_brief(&self, id: &str) -> Result<Option<String>, MoviolaError> {
        let dir = moviola_dir(self.folder)?;
        let Some((_, record)) = read_sidecar(dir.as_deref(), id)? else {
            return Ok(None);
        };
        Ok(match record.get(&format().snapshot.in_brief) {
            Some(Value::String(text)) if !pystr::strip(text).is_empty() => {
                Some(one_line(&normalize(text))).filter(|text| !text.is_empty())
            }
            _ => None,
        })
    }

    fn parents(&self, m: &Milestone, all: &[Read]) -> String {
        if m.parents.is_empty() {
            return self.say("moviola-export-no-parents", &[]);
        }
        let list: Vec<String> = m
            .parents
            .iter()
            .map(
                |id| match self.by_id.get(id).map(|&index| &all[index].milestone) {
                    Some(parent) if parent.direction != m.direction => self.say(
                        "moviola-export-parent-elsewhere",
                        &[
                            ("label", self.label(id)),
                            ("title", &one_line(&parent.title)),
                            ("direction", &parent.direction),
                        ],
                    ),
                    Some(parent) => self.say(
                        "moviola-export-parent",
                        &[
                            ("label", self.label(id)),
                            ("title", &one_line(&parent.title)),
                        ],
                    ),
                    None => self.say("moviola-export-parent-missing", &[("id", id)]),
                },
            )
            .collect();
        let first_elsewhere = self
            .by_id
            .get(&m.parents[0])
            .is_some_and(|&index| all[index].milestone.direction != m.direction);
        let id = if m.parents.len() > 1 {
            "moviola-export-parents-rejoin"
        } else if first_elsewhere {
            "moviola-export-parents-branch"
        } else {
            "moviola-export-parents"
        };
        self.say(id, &[("list", &list.join("; "))])
    }
}

/// A filter the user gave: an empty one is none, as Python's empty string is false.
fn given(value: Option<&str>) -> Option<&str> {
    value.filter(|value| !value.is_empty())
}

/// `esporta`: the document of the request's project, with `\n` line ends, ending with one. The links of issues and
/// commits come from `settings`; whether a commit is on this machine, from `git`.
pub fn export(
    request: &ExportRequest<'_>,
    settings: &LinkSettings,
    git: &dyn ProjectGit,
    say: Say<'_>,
) -> Result<String, ExportError> {
    let folder = request.folder;
    let format = format();
    let main = format.main_direction.as_str();
    let all = order(read(folder)?);
    let directions = read_directions(folder)?;
    if all.is_empty() && directions.is_empty() {
        let mut dir = folder.to_path_buf();
        dir.extend(&format.folder);
        return Err(ExportError::Empty(dir));
    }
    let direction = request.direction.filter(|direction| !direction.is_empty());
    if let Some(direction) = direction {
        let recorded: Vec<String> = directions.iter().map(|d| d.id.clone()).collect();
        let mut others: Vec<String> = all
            .iter()
            .map(|read| read.milestone.direction.clone())
            .filter(|id| id != main && !recorded.contains(id))
            .collect();
        others.sort();
        others.dedup();
        let known: Vec<String> = std::iter::once(main.to_owned())
            .chain(recorded)
            .chain(others)
            .collect();
        if !known.iter().any(|id| id == direction) {
            return Err(ExportError::UnknownDirection {
                direction: direction.to_owned(),
                known,
            });
        }
    }
    let range = Range::parse(request.from, request.to)?;
    let mut shown: Vec<usize> = Vec::new();
    for (index, read) in all.iter().enumerate() {
        let m = &read.milestone;
        let in_range = range.is_all() || {
            let at = parse_ts(&m.ts).ok_or_else(|| MoviolaError::NotAnInstant {
                id: m.id.clone(),
                ts: m.ts.clone(),
            })?;
            range.contains(at)
        };
        if in_range && direction.is_none_or(|direction| m.direction == direction) {
            shown.push(index);
        }
    }
    let filtered =
        given(request.from).is_some() || given(request.to).is_some() || direction.is_some();
    let decisions = decisions_by_milestone(&all, entries(folder)?);
    let writer = Writer {
        say,
        folder,
        settings,
        git,
        absent: say("reference-absent", &[]),
        labels: labels(&all),
        by_id: all
            .iter()
            .enumerate()
            .map(|(index, read)| (read.milestone.id.clone(), index))
            .collect(),
        history: OnceLock::new(),
    };

    let mut out = vec![
        writer.say("moviola-export-title", &[("project", request.project)]),
        String::new(),
        writer.say(
            "moviola-export-lead",
            &[
                ("shown", &shown.len().to_string()),
                ("total", &all.len().to_string()),
                ("directions", &directions.len().to_string()),
            ],
        ),
        String::new(),
    ];
    if filtered {
        let mut filters = Vec::new();
        if let Some(from) = given(request.from) {
            filters.push(writer.say("moviola-export-filter-from", &[("date", from)]));
        }
        if let Some(to) = given(request.to) {
            filters.push(writer.say("moviola-export-filter-to", &[("date", to)]));
        }
        if let Some(direction) = direction {
            filters.push(writer.say(
                "moviola-export-filter-direction",
                &[("direction", direction)],
            ));
        }
        out.push(writer.say(
            "moviola-export-filters",
            &[("filters", &filters.join(", "))],
        ));
        out.push(String::new());
    }
    out.push(writer.say("moviola-export-how", &[("absent", &writer.absent)]));
    out.push(String::new());

    out.push(writer.say("moviola-export-index", &[]));
    out.push(String::new());
    if shown.is_empty() {
        out.push(writer.say("moviola-export-index-empty", &[]));
    }
    for &index in &shown {
        let m = &all[index].milestone;
        out.push(format!(
            "- {} · {} · {} · `{}` · {}",
            writer.label(&m.id),
            m.ts,
            writer.say(kind_id(m.kind), &[]),
            m.direction,
            one_line(&m.title)
        ));
    }
    out.push(String::new());

    // The sections: the main direction, implicit, then the file's directions, then those only milestones name, each
    // by the instant of its first milestone shown; without one, last, in this order.
    let mut sections = vec![Section {
        id: main.to_owned(),
        title: writer.say("moviola-export-main", &[]),
        implicit: true,
        record: None,
    }];
    sections.extend(directions.iter().map(|record| Section {
        id: record.id.clone(),
        title: record.title.clone(),
        implicit: false,
        record: Some(record.clone()),
    }));
    let mut known: HashSet<String> = sections.iter().map(|section| section.id.clone()).collect();
    for read in &all {
        let id = &read.milestone.direction;
        if known.insert(id.clone()) {
            sections.push(Section {
                id: id.clone(),
                title: id.clone(),
                implicit: true,
                record: None,
            });
        }
    }
    let first = |section: &Section| {
        shown
            .iter()
            .map(|&index| &all[index].milestone)
            .filter(|m| m.direction == section.id)
            .map(|m| m.ts.as_str())
            .min()
            .map_or((1, ""), |ts| (0, ts))
    };
    let mut sections: Vec<(Section, (u8, String))> = sections
        .into_iter()
        .map(|section| {
            let (rank, ts) = first(&section);
            let key = (rank, ts.to_owned());
            (section, key)
        })
        .collect();
    sections.sort_by(|a, b| a.1.cmp(&b.1));
    for (section, _) in sections {
        let mine: Vec<usize> = shown
            .iter()
            .copied()
            .filter(|&index| all[index].milestone.direction == section.id)
            .collect();
        if mine.is_empty() && (filtered || section.implicit) {
            continue;
        }
        out.push(writer.say(
            "moviola-export-direction",
            &[("title", &one_line(&section.title)), ("id", &section.id)],
        ));
        out.push(String::new());
        match &section.record {
            None => {
                out.push(writer.say("moviola-export-implicit", &[]));
                out.push(String::new());
            }
            Some(record) => {
                out.push(writer.say(
                    "moviola-export-status",
                    &[("status", &writer.say(status_id(record.status), &[]))],
                ));
                let opener = record
                    .opened_by
                    .as_ref()
                    .and_then(|id| writer.by_id.get(id))
                    .map(|&index| &all[index].milestone);
                out.push(match opener {
                    Some(opener) => writer.say(
                        "moviola-export-opened-by",
                        &[
                            ("label", writer.label(&opener.id)),
                            ("title", &one_line(&opener.title)),
                            ("ts", &opener.ts),
                        ],
                    ),
                    None => writer.say(
                        "moviola-export-opened-by-missing",
                        &[("id", record.opened_by.as_deref().unwrap_or("None"))],
                    ),
                });
                out.push(writer.say(
                    "moviola-export-reason",
                    &[(
                        "reason",
                        &one_line(record.reason.as_deref().unwrap_or("None")),
                    )],
                ));
                out.push(String::new());
            }
        }
        if mine.is_empty() {
            out.push(writer.say("moviola-export-no-milestone", &[]));
            out.push(String::new());
        }
        for index in mine {
            out.extend(writer.card(&all[index], &all, &decisions)?);
        }
    }

    if !filtered && let Some(after) = decisions.get(&None).filter(|after| !after.is_empty()) {
        out.push(writer.say("moviola-export-decisions-after", &[]));
        out.push(String::new());
        out.extend(writer.decisions(Some(after)));
        out.push(String::new());
    }
    // The whole document through the normalization of texts (threat model T19): ids, directions and references are
    // written as the files have them, and a control or an invisible character among them would reach the reader. On a
    // document without them it changes nothing.
    let text = normalize(&out.join("\n"));
    Ok(format!("{}\n", text.trim_end_matches('\n')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_join_runs_with_an_en_dash() {
        assert_eq!(ranges(&[3, 4, 5, 9]), "3–5, 9");
        assert_eq!(ranges(&[7]), "7");
        assert_eq!(ranges(&[1, 3, 4]), "1, 3–4");
        assert_eq!(ranges(&[]), "");
    }

    #[test]
    fn one_line_collapses_python_s_whitespace() {
        assert_eq!(one_line("  a\nb \u{1f} c\t"), "a b c");
        assert_eq!(one_line(""), "");
    }

    #[test]
    fn an_entry_starts_with_its_date_after_any_whitespace() {
        let date = |line: &str| entry().captures(line).map(|c| c[1].to_owned());
        assert_eq!(date("- 2026-10-14 · a").as_deref(), Some("2026-10-14"));
        assert_eq!(date("   - 2026-10-14 · a").as_deref(), Some("2026-10-14"));
        assert_eq!(date("-  2026-10-14 · a"), None);
        assert_eq!(date("- 2026-10-14 - a"), None);
        assert_eq!(
            date("\u{feff}- 2026-10-14 · a"),
            None,
            "a BOM is not whitespace"
        );
    }

    #[test]
    fn the_summary_counts_the_cards_and_the_bytes() {
        let summary = export_summary("# a\n#### M01 · x\n####M02\n#### M03 · è\n");
        assert_eq!((summary.milestones, summary.bytes), (2, 41));
        assert_eq!(
            export_summary("").sha256,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}

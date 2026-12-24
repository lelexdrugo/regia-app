//! The harness files of a dossier and of its products (#541 of the dossier, decision A of #540): `harness-missing`,
//! `harness-claude-md`, `harness-path` and `harness-stale`. Only warnings. The caller reads the files, says whether
//! a path exists and gives the day of the last commit of a product's file: nothing here reads.

use std::fmt;

use serde::Deserialize;

use super::paths::{Kind, classified_lines};
use super::{CheckId, Finding, clean, found, pattern, why};
use crate::pystr;

/// What the checks read of the format: the two files, the line the dossier's second file is, and the extensions that
/// make a cited name a path.
#[derive(Deserialize)]
pub(super) struct HarnessWords {
    agents: String,
    claude: String,
    claude_line: String,
    extensions: Vec<String>,
    skipped_folders: Vec<String>,
}

fn words() -> &'static HarnessWords {
    &super::format().harness
}

/// Whether a path relative to a folder exists there.
pub type Exists<'a> = &'a (dyn Fn(&str) -> bool + 'a);

/// The dossier's harness files, read: their texts, `None` for one that is missing or does not read, and whether a path
/// relative to the dossier exists.
#[derive(Clone, Copy)]
pub struct DossierHarness<'a> {
    pub agents: Option<&'a str>,
    pub claude: Option<&'a str>,
    pub exists: Exists<'a>,
}

/// A product's harness file, read from its clone: its repo, its text, whether a path relative to the clone exists,
/// the day of the last commit that touched it, and whether the clone is the dossier's own folder, where the file is
/// the dossier's.
#[derive(Clone)]
pub struct ProductHarness<'a> {
    pub repo: String,
    pub agents: Option<String>,
    pub exists: Exists<'a>,
    pub last_commit: Option<String>,
    pub same_folder: bool,
}

/// What the four checks read: the dossier's files, `None` to skip the checks on them, and the products whose clone
/// was found.
#[derive(Clone, Copy)]
pub struct HarnessInputs<'a> {
    pub dossier: Option<DossierHarness<'a>>,
    pub products: &'a [ProductHarness<'a>],
}

impl fmt::Debug for DossierHarness<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DossierHarness")
            .field("agents", &self.agents.map(str::len))
            .field("claude", &self.claude.map(str::len))
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for ProductHarness<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProductHarness")
            .field("repo", &self.repo)
            .field("agents", &self.agents.as_ref().map(String::len))
            .field("last_commit", &self.last_commit)
            .field("same_folder", &self.same_folder)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for HarnessInputs<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HarnessInputs")
            .field("dossier", &self.dossier)
            .field("products", &self.products)
            .finish()
    }
}

/// The folders a search for a bare file name does not enter.
pub fn harness_skipped_folders() -> &'static [String] {
    &words().skipped_folders
}

/// The name of the harness file of the dossier and of a product.
pub fn agents_file() -> &'static str {
    &words().agents
}

/// The name of the dossier's second harness file.
pub fn claude_file() -> &'static str {
    &words().claude
}

/// `posixpath.normpath` of a relative path: no empty part and no `.`, a `..` taking the part before it away, and `.`
/// for nothing; parts joined with `/`.
fn posix_normpath(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        ".".to_owned()
    } else {
        parts.join("/")
    }
}

/// `percorsi_citati`: the relative paths cited between backticks in `text`, `(line from 1, path)` in the order met, each
/// once a line. Outside fenced blocks; with no blank, placeholder, glob, `key:value` or `a=b`; not absolute, no URL, not
/// out of the folder; and a folder (`/` at its end) or a known extension. A line number at the end is no part of it.
/// The caller says which of them exist.
pub fn cited_paths(text: &str) -> Vec<(usize, String)> {
    let (lines, _) = classified_lines(text);
    let mut out = Vec::new();
    for (n, line, kind) in &lines {
        if *kind == Kind::Block {
            continue;
        }
        let mut seen: Vec<String> = Vec::new();
        for captures in pattern("inline_code").captures_iter(line).flatten() {
            let Some(code) = captures.get(1) else {
                continue;
            };
            let stripped = pystr::strip(code.as_str());
            let token = match pattern("line_in_file").find(stripped) {
                Ok(Some(number)) => &stripped[..number.start()],
                _ => stripped,
            };
            if token.is_empty()
                || found("not_path", token)
                || token.starts_with(['/', '-'])
                || token.contains("://")
            {
                continue;
            }
            let normal = posix_normpath(token);
            if normal == "." || normal == ".." || normal.starts_with("../") {
                continue;
            }
            let last = normal.rsplit('/').next().unwrap_or_default();
            let extension = if last.chars().skip(1).any(|c| c == '.') {
                last.rsplit('.').next().unwrap_or_default().to_lowercase()
            } else {
                String::new()
            };
            if !(token.ends_with('/') || words().extensions.contains(&extension)) {
                continue;
            }
            if !seen.contains(&normal) {
                seen.push(normal.clone());
                out.push((*n, normal));
            }
        }
    }
    out
}

/// `_percorsi_mancanti`: a finding for each path cited in `agents` that does not exist, at the first line that cites
/// it; `place` is how the finding names the file.
fn missing_paths(agents: &str, exists: Exists, project: &str, place: &str) -> Vec<Finding> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for (n, path) in cited_paths(agents) {
        if seen.contains(&path) || exists(&path) {
            continue;
        }
        seen.push(path.clone());
        // The prototype's text is the path between backticks, which the cut of a finding's text takes away.
        out.push(Finding::new(
            CheckId::HarnessPath,
            project,
            format!("{place}:{n}"),
            &path,
            why("harness_path", &[]),
        ));
    }
    out
}

/// `_normalizza_claude_md`: cleaned, without the BOMs at its start, stripped.
fn normal_claude(text: &str) -> String {
    pystr::strip(clean(text).trim_start_matches('\u{feff}')).to_owned()
}

/// `harness_dossier`: `AGENTS.md` missing; `CLAUDE.md` missing, or not the line `@AGENTS.md` alone; a path cited in
/// `AGENTS.md` that does not exist.
///
/// **Declared difference from the prototype:** a `CLAUDE.md` of blanks the prototype does not strip (a BOM and nothing
/// else) makes it fail on the first of no lines; here its text is the format's word for an empty file.
pub fn harness_dossier(dossier: &DossierHarness, project: &str) -> Vec<Finding> {
    let w = words();
    let mut out = Vec::new();
    match dossier.agents {
        None => out.push(Finding::new(
            CheckId::HarnessMissing,
            project,
            w.agents.clone(),
            &w.agents,
            why("harness_dossier_agents", &[]),
        )),
        Some(agents) => out.extend(missing_paths(agents, dossier.exists, project, &w.agents)),
    }
    match dossier.claude {
        None => out.push(Finding::new(
            CheckId::HarnessClaudeMd,
            project,
            w.claude.clone(),
            &w.claude,
            why("harness_dossier_claude", &[("line", &w.claude_line)]),
        )),
        Some(claude) if normal_claude(claude) != w.claude_line => {
            let normal = normal_claude(claude);
            let first = if pystr::strip(claude).is_empty() {
                None
            } else {
                pystr::split_lines(&normal).into_iter().next()
            };
            let text = first.map_or_else(|| why("harness_claude_empty", &[]), str::to_owned);
            out.push(Finding::new(
                CheckId::HarnessClaudeMd,
                project,
                w.claude.clone(),
                &text,
                why("harness_claude_other", &[("line", &w.claude_line)]),
            ));
        }
        Some(_) => {}
    }
    out
}

/// The prototype's reader of the dated entries: those of the decisions' files `(path, text)`, `(date, path, line, text)`: an entry
/// is `- <date> · …` with the lines that go on after it, until another bullet in the first column or a title.
fn decision_entries(
    decisions: &[(String, Option<String>)],
) -> Vec<(String, String, usize, String)> {
    let mut out: Vec<(String, String, usize, Vec<String>)> = Vec::new();
    for (path, text) in decisions {
        let mut open = false;
        for (i, line) in clean(text.as_deref().unwrap_or_default())
            .split('\n')
            .enumerate()
        {
            if let Ok(Some(entry)) = pattern("decision_item").captures(line) {
                let date = entry.get(1).map_or("", |m| m.as_str()).to_owned();
                let rest = entry.get(2).map_or("", |m| m.as_str()).to_owned();
                out.push((date, path.clone(), i + 1, vec![rest]));
                open = true;
            } else if open && (line.starts_with('#') || found("other_entry", line)) {
                open = false;
            } else if open && let Some(last) = out.last_mut() {
                last.3.push(line.to_owned());
            }
        }
    }
    out.into_iter()
        .map(|(date, path, line, text)| (date, path, line, text.join(" ")))
        .collect()
}

/// Whether the text of an entry is on the product `repo` and changes a rule. On the product: the entry says its name,
/// the part after `/`, as a word in any case; or the project has one product and the entry cites `AGENTS.md`. The
/// change of a rule is looked for last: it is by far the slowest, and most entries are not on the product (#948).
fn changes_a_rule_of(repo: &str, products: usize) -> impl Fn(&str) -> bool {
    let name = repo.rsplit('/').next().unwrap_or(repo);
    let word = pystr::WORD;
    let name = fancy_regex::Regex::new(&format!(
        "(?i)(?<![{word}-]){}(?![{word}-])",
        regex::escape(name)
    ))
    .expect("an escaped name is a valid pattern");
    move |text| {
        (name.is_match(text).unwrap_or(false) || (products == 1 && found("agents_cited", text)))
            && found("rule_change", text)
    }
}

/// `_decisioni_sul_prodotto`: the entries of the decisions after the day `after` that are on the product `repo` and
/// change a rule, the most recent first.
fn decisions_on_product(
    repo: &str,
    decisions: &[(String, Option<String>)],
    products: usize,
    after: &str,
) -> Vec<(String, String, usize, String)> {
    let changes = changes_a_rule_of(repo, products);
    let mut out: Vec<_> = decision_entries(decisions)
        .into_iter()
        .filter(|(date, _, _, text)| date.as_str() > after && changes(text))
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out
}

/// Whether the file of the product `repo` can be stale: with no entry of the decisions on it that changes a rule,
/// whatever its day, [`harness_product`] finds no staleness for any last commit, and nobody needs to ask git for it.
pub fn harness_can_be_stale(
    repo: &str,
    decisions: &[(String, Option<String>)],
    products: usize,
) -> bool {
    let changes = changes_a_rule_of(repo, products);
    decision_entries(decisions)
        .iter()
        .any(|(_, _, _, text)| changes(text))
}

/// `harness_prodotto`: the product's `AGENTS.md` missing; a path it cites that does not exist in the clone; stale, an
/// entry of the decisions on the product that changes a rule and is later, by its day, than the last commit of the file:
/// one finding a product, the most recent entry with how many others. Nothing when the clone is the dossier's folder,
/// and no staleness without the day of the last commit or without decisions.
pub fn harness_product(
    product: &ProductHarness,
    project: &str,
    decisions: Option<&[(String, Option<String>)]>,
    products: usize,
) -> Vec<Finding> {
    if product.same_folder {
        return Vec::new();
    }
    let w = words();
    let place = format!("{}:{}", product.repo, w.agents);
    let Some(agents) = &product.agents else {
        return vec![Finding::new(
            CheckId::HarnessMissing,
            project,
            place,
            &w.agents,
            why("harness_product_agents", &[]),
        )];
    };
    let mut out = missing_paths(agents, product.exists, project, &place);
    if let (Some(last), Some(decisions)) = (product.last_commit.as_deref(), decisions)
        && !last.is_empty()
    {
        let found = decisions_on_product(&product.repo, decisions, products, last);
        if let Some((date, path, line, text)) = found.first() {
            let others = if found.len() > 1 {
                why(
                    "harness_stale_others",
                    &[("n", &(found.len() - 1).to_string())],
                )
            } else {
                String::new()
            };
            out.push(Finding::new(
                CheckId::HarnessStale,
                project,
                place.clone(),
                text,
                why(
                    "harness_stale",
                    &[
                        ("place", &format!("{path}:{line}")),
                        ("date", date),
                        ("last", last),
                        ("others", &others),
                    ],
                ),
            ));
        }
    }
    out
}

/// The four checks on `harness`, in the order the prototype runs them: the dossier's, then each product's.
pub(super) fn harness_checks(
    harness: &HarnessInputs,
    project: &str,
    decisions: Option<&[(String, Option<String>)]>,
) -> Vec<Finding> {
    let mut out = Vec::new();
    if let Some(dossier) = &harness.dossier {
        out.extend(harness_dossier(dossier, project));
    }
    for product in harness.products {
        out.extend(harness_product(
            product,
            project,
            decisions,
            harness.products.len(),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The last commit is asked for exactly when some last commit gives a finding: the oldest there can be stands for
    /// all of them, since an entry later than a commit is later than it too.
    #[test]
    fn a_file_can_be_stale_exactly_when_the_oldest_commit_makes_it_so() {
        let entries = [
            (
                "- 2026-01-10 · engine: a new policy, the rule changes in AGENTS.md",
                1,
                true,
            ),
            (
                "- 2026-01-10 · engine: a new policy, the rule changes in AGENTS.md",
                2,
                true,
            ),
            // One product: citing the file is enough. With two, the entry must name the product.
            (
                "- 2026-01-10 · a new policy, the rule changes in AGENTS.md",
                1,
                true,
            ),
            (
                "- 2026-01-10 · a new policy, the rule changes in AGENTS.md",
                2,
                false,
            ),
            ("- 2026-01-10 · engine: the build is faster", 1, false),
            ("- 2026-01-10 · engines: a new policy", 2, false),
            ("", 1, false),
        ];
        let exists = |_: &str| true;
        for (text, products, expected) in entries {
            let decisions = [("decisions.md".to_owned(), Some(text.to_owned()))];
            let product = ProductHarness {
                repo: "acme/engine".to_owned(),
                agents: Some(String::new()),
                exists: &exists,
                last_commit: Some("0001-01-01".to_owned()),
                same_folder: false,
            };
            let stale = harness_product(&product, "alpha", Some(&decisions), products)
                .iter()
                .any(|finding| finding.check == CheckId::HarnessStale);
            assert_eq!(stale, expected, "{products}: {text}");
            assert_eq!(
                harness_can_be_stale(&product.repo, &decisions, products),
                stale,
                "{products}: {text}"
            );
        }
    }

    #[test]
    fn a_relative_path_is_normal_as_posixpath_has_it() {
        assert_eq!(posix_normpath("a//b/./c"), "a/b/c");
        assert_eq!(posix_normpath("a/../b"), "b");
        assert_eq!(posix_normpath("../a"), "../a");
        assert_eq!(posix_normpath("a/.."), ".");
        assert_eq!(posix_normpath("src/"), "src");
    }

    /// The declared difference (`docs/contract/commands.md`, "The checks"): a `CLAUDE.md` of a BOM alone, or of BOMs
    /// and blanks, makes the prototype fail on the first of no lines; here it is the finding of an empty file, with the
    /// format's text for one. The empty file is the control: the prototype gives that text too.
    #[test]
    fn a_claude_file_of_a_bom_alone_is_an_empty_one() {
        let exists = |_: &str| true;
        let empty = why("harness_claude_empty", &[]);
        for claude in ["\u{feff}", "\u{feff}\n\n", "\u{feff}\u{feff} \r\n", ""] {
            let dossier = DossierHarness {
                agents: Some("# A\n"),
                claude: Some(claude),
                exists: &exists,
            };
            let found = harness_dossier(&dossier, "p");
            assert_eq!(found.len(), 1, "{claude:?}");
            assert_eq!(
                (found[0].check, found[0].text.as_str()),
                (CheckId::HarnessClaudeMd, empty.as_str()),
                "{claude:?}"
            );
        }
    }
}

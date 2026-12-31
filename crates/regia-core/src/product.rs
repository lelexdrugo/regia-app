//! The repo of a project's code (#697 of the dossier): what `product propose` writes for the owner to answer, and what
//! `product create` reads in the answer. Pure: `regia_runtime::product` reads the tracker and makes the repo.
//!
//! A repo is made only on a clear yes, so here a doubt is a no. The precheck reads a comment's author the other way
//! round (in doubt it is the owner's, because one step more costs less than an answer lost): this module has its own
//! reading, [`answer`], and shares with the precheck only the signature's words.
//!
//! - The proposal is the last memo of the issue, and it must be one that [`memo`] wrote: its hidden marker names the
//!   repo, the app's reader finds one question with the options A, B and C, and the title of A holds the repo's full
//!   name, so the owner has seen it ([`proposal`]).
//! - The answer is the owner's last comment after that memo. One that does not start with an option's letter stops the
//!   command, whatever the owner said before it.
//! - The repo's name is the one proposed only when the answer is A and nothing else. With other words, whoever runs the
//!   command says the name, and the answer must have it, letter for letter ([`chosen_name`]).
//!
//! The marker, and the spec's first block, are data of format v1 (`formats/tracker_v1.toml`, `[product]`).

use std::sync::OnceLock;

use regex::Regex;
use serde::Deserialize;

use crate::comment::{SignatureRole, names_the_signature, signature_role, without_signature};
use crate::decision::discarded_line;
use crate::memo::{MemoOption, MemoWords, answer_prefix, last_memo_at, memo_words, read_memo};
use crate::project::registry_key_count;
use crate::pystr;
use crate::registry::{Registry, full_repo, no_products, registry_key, registry_with};
use crate::tracker::RawComment;

/// What stands for the issue's own number in its body until the tracker has given it one.
pub const NUMBER_TO_COME: &str = "<N>";

/// The letters of the three options, in the memo's order.
const LETTERS: [&str; 3] = ["A", "B", "C"];

/// The opening of an answer written by hand in English; the one of format v1 is the memo's `answer_prefix`.
const ENGLISH_PREFIX: &str = "Decision:";

#[derive(Deserialize)]
struct File {
    product: ProductWords,
}

#[derive(Deserialize)]
struct ProductWords {
    marker: String,
    project_key: String,
    repo_key: String,
    consultation: String,
    spec: String,
    project_placeholder: String,
}

struct Patterns {
    words: ProductWords,
    marker: Regex,
}

fn patterns() -> &'static Patterns {
    static PATTERNS: OnceLock<Patterns> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        let file: File =
            toml::from_str(crate::v1::VOCABULARY).expect("the embedded v1 vocabulary is valid");
        let words = file.product;
        Patterns {
            marker: Regex::new(&format!(
                r"(?m)^<!-- {} {}=(\S+) {}=(\S+) -->[ \t]*\r?$",
                regex::escape(&words.marker),
                regex::escape(&words.project_key),
                regex::escape(&words.repo_key)
            ))
            .expect("a valid pattern"),
            words,
        }
    })
}

/// The hidden line that says a text proposes `repo` for `project`.
fn marker(project: &str, repo: &str) -> String {
    let words = &patterns().words;
    format!(
        "<!-- {} {}={project} {}={repo} -->",
        words.marker, words.project_key, words.repo_key
    )
}

/// What a text of a proposal proposes, by its marker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marked {
    pub project: String,
    /// `<owner>/<name>`.
    pub repo: String,
}

/// What the marker of `text` says, when it has exactly one: how the open proposal of a project is found, in any
/// language.
#[must_use]
pub fn marked(text: &str) -> Option<Marked> {
    let mut found = patterns().marker.captures_iter(text);
    let captures = found.next()?;
    found.next().is_none().then(|| Marked {
        project: captures[1].to_owned(),
        repo: captures[2].to_owned(),
    })
}

/// The sentences of the issue's body, in the user's language.
#[derive(Debug, Clone, Copy)]
pub struct SpecWords<'a> {
    pub goal: &'a str,
    pub target: &'a str,
    pub change: &'a str,
    pub constraints: &'a str,
    pub ownership: &'a str,
    pub acceptance: &'a str,
}

/// The body of the issue that proposes `repo` for `project`: a whole spec, and the marker.
#[must_use]
pub fn issue_body(project: &str, repo: &str, words: &SpecWords<'_>) -> String {
    let format = &patterns().words;
    let head = format
        .spec
        .trim()
        .replace("\r\n", "\n")
        .replace(&format.project_placeholder, project);
    format!(
        "{head}\n\n{}\n\n**Target:** {}\n**Change:** {}\n**Constraints:** {}\n**Ownership:** {}\n**Acceptance:** {}\n\n{}\n",
        words.goal,
        words.target,
        words.change,
        words.constraints,
        words.ownership,
        words.acceptance,
        marker(project, repo)
    )
}

/// The sentences of the memo, in the user's language: the names of its fields are format v1's.
#[derive(Debug, Clone, Copy)]
pub struct ProposalWords<'a> {
    pub question: &'a str,
    pub context: &'a str,
    pub fact: &'a str,
    pub proofs: &'a str,
    pub create: &'a str,
    pub other_name: &'a str,
    pub none: &'a str,
    pub advice: &'a str,
    pub silence: &'a str,
}

/// The memo that asks the owner for `repo`, the code of `project`, unsigned.
#[must_use]
pub fn memo(project: &str, repo: &str, words: &ProposalWords<'_>) -> String {
    let MemoWords {
        opening,
        context,
        fact,
        proofs,
        options,
        recommendation,
        silence,
        ..
    } = memo_words();
    let [a, b, c] = LETTERS;
    format!(
        "{opening}: {}**\n- **{context}:** {}\n- **{fact}:** {}\n- **{proofs}:** {}\n- **{options}:** {a}) {} · {b}) {} · {c}) {}\n- **{recommendation}:** {a}, {}\n- **{silence}:** {}\n\n{}",
        words.question,
        words.context,
        words.fact,
        words.proofs,
        words.create,
        words.other_name,
        words.none,
        words.advice,
        words.silence,
        marker(project, repo)
    )
}

/// A proposal as the owner sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub project: String,
    /// `<owner>/<name>`.
    pub repo: String,
    /// A, B and C.
    pub options: Vec<MemoOption>,
}

/// The proposal in the memo `text`, if [`memo`] wrote it and the app shows it whole: one question with the three
/// options, nothing left unread, and the title of A with the full name of the marker's repo.
#[must_use]
pub fn proposal(text: &str) -> Option<Proposal> {
    let Marked { project, repo } = marked(text)?;
    let read = read_memo(text).ok()?;
    let [question] = read.questions.as_slice() else {
        return None;
    };
    let letters = question.options.iter().map(|option| option.letter.as_str());
    let (owner, name) = repo.split_once('/')?;
    let shown = question
        .options
        .first()
        .is_some_and(|create| create.title.contains(&repo) && has_name(&create.title, name, owner));
    (letters.eq(LETTERS) && read.unread.is_empty() && shown).then(|| Proposal {
        project,
        repo,
        options: question.options.clone(),
    })
}

/// What the owner said after the last memo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnerAnswer {
    /// No comment of theirs after it.
    None,
    /// Their last comment does not start with an option's letter, or it is not sure that it is theirs. Its first line.
    Unreadable(String),
    /// The Decision was discarded (#972).
    Discarded,
    /// An option, by its place among the three, whether its text is repeated after the letter, and the other words.
    Option {
        index: usize,
        echoed: bool,
        words: String,
    },
}

/// Whose a comment is, for a command that needs the owner's yes.
enum Author {
    Owner,
    /// The regia's, or a consultation, which carries no decision.
    Other,
    /// Part of a signature that does not read: nobody can say.
    Unsure,
}

fn author(body: &str) -> Author {
    let consultation = patterns().words.consultation.as_str();
    if own_words(body)
        .trim_start_matches(|c| pystr::is_space(c) || c == '*')
        .starts_with(consultation)
    {
        return Author::Other;
    }
    // The signature is looked for in the whole body, a block of code left open included: a line that only starts with
    // the mark of a quote is someone else's.
    let lines: Vec<&str> = pystr::split_lines(pystr::rstrip(body))
        .into_iter()
        .filter(|line| !is_quote(line))
        .collect();
    let owner = SignatureRole::Owner.word();
    let (role, above) = match signature_role(body) {
        Some(role) => (Some(role), &lines[..lines.len().saturating_sub(1)]),
        None => (None, &lines[..]),
    };
    match role {
        Some(role) if role != owner => Author::Other,
        // Signed for the owner, or written by hand on the site: no other signature may be inside.
        _ if names_the_signature(&above.join("\n")) => Author::Unsure,
        _ => Author::Owner,
    }
}

fn is_quote(line: &str) -> bool {
    pystr::strip(line).starts_with('>')
}

/// What the author of `body` says in it: without the quotes, each up to the blank line that ends it, as Markdown reads
/// them, and without the blocks of code.
fn own_words(body: &str) -> String {
    let mut kept = Vec::new();
    let mut quoted = false;
    let mut fence: Option<&str> = None;
    for line in pystr::split_lines(body) {
        let text = pystr::strip(line);
        if let Some(mark) = fence {
            if text.starts_with(mark) {
                fence = None;
            }
            continue;
        }
        quoted = is_quote(line) || (quoted && !text.is_empty());
        fence = ["```", "~~~"]
            .into_iter()
            .find(|mark| text.starts_with(mark));
        if !quoted && fence.is_none() {
            kept.push(line);
        }
    }
    kept.join("\n")
}

/// The proposal of an issue, from its last memo, and the owner's last answer after it. The order is the tracker's: an
/// answer given before the memo is no answer to it. `None` when the last memo is not a proposal of this command.
#[must_use]
pub fn answer(comments: &[RawComment]) -> Option<(Proposal, OwnerAnswer)> {
    let at = last_memo_at(comments.iter().map(|comment| comment.body.as_str()))?;
    let proposal = proposal(&comments[at].body)?;
    let last = comments[at + 1..]
        .iter()
        .rev()
        .map(|comment| (comment.body.as_str(), author(&comment.body)))
        .find(|(_, author)| !matches!(author, Author::Other));
    let answer = match last {
        None => OwnerAnswer::None,
        Some((body, Author::Unsure)) => OwnerAnswer::Unreadable(first_line(body)),
        Some((body, _)) => read_answer(body, &proposal.options),
    };
    Some((proposal, answer))
}

fn first_line(text: &str) -> String {
    pystr::split_lines(text)
        .into_iter()
        .map(pystr::strip)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .to_owned()
}

/// `text` after `prefix`, in any case, if it starts with it.
fn after_prefix<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    (head.to_lowercase() == prefix.to_lowercase()).then(|| &text[prefix.len()..])
}

fn is_mark(c: char) -> bool {
    pystr::is_space(c) || matches!(c, '*' | '_' | '`')
}

/// The option a comment of the owner chooses. The letter counts alone or before a mark (`A`, `A)`, `A, …`, `A: …`,
/// `A — …`): «A» is a word in Italian and in English, so «A new name» chooses nothing.
fn read_answer(body: &str, options: &[MemoOption]) -> OwnerAnswer {
    let own = own_words(&without_signature(body));
    if body.contains(discarded_line()) {
        return OwnerAnswer::Discarded;
    }
    let unreadable = || OwnerAnswer::Unreadable(first_line(&own));
    let text = own.trim_start_matches(is_mark);
    let text = [answer_prefix(), ENGLISH_PREFIX]
        .iter()
        .find_map(|prefix| after_prefix(text, prefix))
        .unwrap_or(text)
        .trim_start_matches(is_mark);
    let mut chars = text.chars();
    let Some(letter) = chars.next() else {
        return unreadable();
    };
    let letter = letter.to_ascii_uppercase().to_string();
    let Some(index) = options.iter().position(|option| option.letter == letter) else {
        return unreadable();
    };
    let Some(rest) = after_the_letter(chars.as_str()) else {
        return unreadable();
    };
    let option = &options[index];
    let echo = [option.text.as_str(), option.title.as_str()]
        .into_iter()
        .filter(|text| !text.is_empty())
        .find_map(|text| rest.strip_prefix(text))
        .filter(|after| !after.starts_with(of_a_name));
    let words = pystr::strip(echo.unwrap_or(rest));
    let says_nothing = words.chars().all(|c| is_mark(c) || c == '.');
    OwnerAnswer::Option {
        index,
        echoed: echo.is_some(),
        words: if says_nothing { "" } else { words }.to_owned(),
    }
}

/// What follows an option's letter, if the letter stands as one: the end, a line break, or a mark and then a blank or
/// the end.
fn after_the_letter(rest: &str) -> Option<&str> {
    let bare = rest.trim_start_matches(['*', '_', '`']);
    if pystr::strip(bare).is_empty() || bare.starts_with(['\n', '\r']) {
        return Some(pystr::strip(bare));
    }
    let dashed = bare.trim_start_matches(' ');
    let after = bare
        .strip_prefix([')', '.', ',', ';', ':'])
        .or_else(|| dashed.strip_prefix(['—', '–', '-']))?;
    let after = after.trim_start_matches(['*', '_', '`']);
    after
        .chars()
        .next()
        .is_none_or(pystr::is_space)
        .then(|| pystr::strip(after))
}

/// Why an answer gives no name to make a repo with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoName {
    NoAnswer,
    Unreadable(String),
    Discarded,
    /// The answer is C.
    Declined,
    /// The answer has words of its own, these: whoever runs the command has to read them and say the name.
    Needed(String),
    /// The name given is not in the answer.
    NotInTheAnswer(String),
}

/// The name of the repo `answer` asks for: the one proposed when it is A alone; otherwise `given`, `<name>`, when the
/// answer has it letter for letter.
///
/// # Errors
///
/// Any other answer, and none.
pub fn chosen_name(
    proposal: &Proposal,
    answer: &OwnerAnswer,
    given: Option<&str>,
) -> Result<String, NoName> {
    let (owner, proposed) = proposal
        .repo
        .split_once('/')
        .unwrap_or(("", &proposal.repo));
    let (index, echoed, words) = match answer {
        OwnerAnswer::None => return Err(NoName::NoAnswer),
        OwnerAnswer::Unreadable(line) => return Err(NoName::Unreadable(line.clone())),
        OwnerAnswer::Discarded => return Err(NoName::Discarded),
        OwnerAnswer::Option {
            index,
            echoed,
            words,
        } => (*index, *echoed, words),
    };
    let creates = index == 0;
    if index > 1 {
        return Err(NoName::Declined);
    }
    match given {
        None if creates && words.is_empty() => Ok(proposed.to_owned()),
        None => Err(NoName::Needed(words.clone())),
        // The title of A holds the name proposed, and only that: the words of an option are not the owner's.
        Some(name) if creates && name == proposed && (words.is_empty() || echoed) => {
            Ok(name.to_owned())
        }
        Some(name) if has_name(words, name, owner) => Ok(name.to_owned()),
        Some(name) => Err(NoName::NotInTheAnswer(name.to_owned())),
    }
}

/// A character a repo's name can go on with; a full stop is one too, and [`has_name`] tells it from the end of a
/// sentence.
fn of_a_name(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-')
}

/// Whether `text` has the repo's name `name`, whole and letter for letter: alone, or after `<owner>/`. `app` is not in
/// `my-app`, nor in `app.js`, nor in `else/app`.
fn has_name(text: &str, name: &str, owner: &str) -> bool {
    let part = |c: char| of_a_name(c) || c == '.';
    let ends = |rest: &str| {
        let mut chars = rest.chars();
        match chars.next() {
            // A full stop ends a sentence, or goes on with the name.
            Some('.') => !chars.next().is_some_and(|c| part(c) || c == '/'),
            Some(c) => !of_a_name(c) && c != '/',
            None => true,
        }
    };
    let starts = |before: &str| match before.strip_suffix('/') {
        Some(path) => {
            let at = path
                .char_indices()
                .rev()
                .take_while(|(_, c)| part(*c))
                .last()
                .map_or(path.len(), |(at, _)| at);
            path[at..].eq_ignore_ascii_case(owner)
        }
        None => !before.ends_with(part),
    };
    !name.is_empty()
        && text
            .match_indices(name)
            .any(|(at, _)| starts(&text[..at]) && ends(&text[at + name.len()..]))
}

/// The Objective's body with a repo among its products.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registered {
    /// The new body; `None` when the registry lists the repo already.
    pub body: Option<String>,
    /// Every product, the repo included.
    pub products: Vec<String>,
}

/// Why a repo cannot be added to a registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotRegistrable {
    /// The body has no block of the registry.
    NoRegistry,
    /// The products' key is written more than once: the first would be rewritten and the last read.
    Twice,
    /// The products' value, which does not read as a list of repos: adding to it would lose it.
    Unreadable(String),
}

/// `body` with `repo` added to the products of its registry, after those that are there.
///
/// # Errors
///
/// A registry that would lose something, or that is not there.
pub fn register(body: &str, owner: &str, repo: &str) -> Result<Registered, NotRegistrable> {
    let key = registry_key("products");
    if registry_key_count(body, key) > 1 {
        return Err(NotRegistrable::Twice);
    }
    let registry = Registry::parse(body);
    let written = pystr::strip(registry.get(key).unwrap_or_default());
    let mut products = registry.products(owner);
    if products.is_empty() && !no_products().contains(&written.to_lowercase()) {
        return Err(NotRegistrable::Unreadable(written.to_owned()));
    }
    // A body with no block is refused even when there is nothing to write.
    registry_with(body, &[]).ok_or(NotRegistrable::NoRegistry)?;
    if products
        .iter()
        .any(|known| known.eq_ignore_ascii_case(repo))
    {
        return Ok(Registered {
            body: None,
            products,
        });
    }
    products.push(repo.to_owned());
    let body = registry_with(body, &[(key, &products.join(", "))]);
    Ok(Registered {
        body: Some(body.ok_or(NotRegistrable::NoRegistry)?),
        products,
    })
}

/// `<name>` or `<owner>/<name>` as a repo of `owner`, with the owner as the configuration spells it; `None` for a repo of
/// anyone else, or for what is not a repo's name.
#[must_use]
pub fn own_repo(value: &str, owner: &str) -> Option<String> {
    let full = full_repo(value, owner)?;
    let (whose, name) = full.split_once('/')?;
    whose
        .eq_ignore_ascii_case(owner)
        .then(|| format!("{owner}/{name}"))
}

#[cfg(test)]
mod tests;

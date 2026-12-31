//! The memo of a Decision, read as the prototype reads it: `memo_da_issue` and `leggi_memo` of the dossier's
//! `tools/matrice.py` (#477). The memo is the last comment that opens with the request's line; from it come the
//! question, the options with their letter in the memo's order, the recommendation, and the numbered questions when
//! there are more than one. The weighted matrix of `matrice.py` (its tables and totals) is not here: it is F079 of
//! the dossier's inventory, after v0.1.
//!
//! The app shows more of the memo than `matrice.py` reads: the fields of the template (context, what was done, the
//! gaps, the evidence, the criterion, what happens without an answer). Those are this module's own reading, one line
//! of the template each, with the lines indented under it.
//!
//! And two things an answer needs (#969): the number the memo gives each question, and the numbered points that are none
//! of the questions, in any form, so the app can say they are there before the owner confirms. Both are this module's own
//! too: which options a memo has, and of which question, stays the prototype's reading.
//!
//! A memo whose question has fewer than two lettered options is an error for `matrice.py`; here it is a memo with no
//! options, which the app answers in words. The words are data of format v1 (`formats/tracker_v1.toml`, `[memo]`).

use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::pystr;

#[derive(Deserialize)]
struct File {
    memo: MemoWords,
}

/// The memo's words, as format v1 writes them. Those a memo is written with are for `product` too.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct MemoWords {
    pub(crate) opening: String,
    question: String,
    pub(crate) options: String,
    pub(crate) recommendation: String,
    proposal: String,
    pub(crate) silence: String,
    numbered_question: String,
    first_level: Vec<String>,
    pub(crate) context: String,
    pub(crate) fact: String,
    gaps: String,
    pub(crate) proofs: String,
    criterion: String,
    answer_prefix: String,
    irreversible_key: String,
    irreversible_true: Vec<String>,
}

/// The patterns of `matrice.py`, with Python's `\s` and `\w` (`pystr`), and the fields' own.
struct Patterns {
    words: MemoWords,
    /// `domanda_del_memo`.
    question: Regex,
    /// `LETTERA`: a capital letter and `)`, not inside a word, a parenthesis or a path.
    letter: fancy_regex::Regex,
    /// `DOMANDA`: a numbered question, «1. …» or «Domanda 1», with its number.
    numbered: Regex,
    /// A numbered point in the forms `DOMANDA` does not know: «1) …», «(1) …», and a number in bold or in a heading.
    other_point: Regex,
    /// `CONSIGLIO_LETTERA`.
    advice_letter: fancy_regex::Regex,
    /// `TAGLIO`: where an option's text ends, at the recommendation or at the line on silence.
    cut: Regex,
    trailing_bullet: Regex,
    /// The split of an option into its title and its detail.
    title_split: fancy_regex::Regex,
    first_level_bold: Regex,
    first_level_named: Regex,
    options_line: Regex,
    option_continuation: Regex,
    advice_line: Regex,
    advice_head_letter: fancy_regex::Regex,
    question_prefix: Regex,
    letters_in_order: fancy_regex::Regex,
    spaces: Regex,
    /// A line of the template: `- **<field>:** …`, with an optional `*(…)*` before the name.
    fields: Vec<(Field, Regex)>,
    yaml_block: Regex,
    irreversible_line: Regex,
}

/// The class of `\s` inside a class, and of `\w`, as in `pystr`.
const SPACE_IN: &str = r"\s\x1C-\x1F";

fn pattern(text: &str) -> String {
    text.replace("{S}", pystr::SPACE)
        .replace("{SP}", SPACE_IN)
        .replace("{W}", pystr::WORD)
}

fn regex(text: &str) -> Regex {
    Regex::new(&pattern(text)).expect("a valid pattern")
}

fn fancy(text: &str) -> fancy_regex::Regex {
    fancy_regex::Regex::new(&pattern(text)).expect("a valid pattern")
}

fn alternatives(words: &[&str]) -> String {
    words
        .iter()
        .map(|word| regex::escape(word))
        .collect::<Vec<_>>()
        .join("|")
}

fn patterns() -> &'static Patterns {
    static PATTERNS: OnceLock<Patterns> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        let file: File =
            toml::from_str(crate::v1::VOCABULARY).expect("the embedded v1 vocabulary is valid");
        let words = file.memo;
        let advice = alternatives(&[&words.recommendation, &words.proposal]);
        let first_level: Vec<&str> = words.first_level.iter().map(String::as_str).collect();
        let field = |name: &str| {
            regex(&format!(
                r"^[-*]{{S}}+(?:\*\([^)]*\)\*{{S}}+)?\*\*{}{{S}}*:?\*\*{{S}}*:?{{S}}*(.*)$",
                regex::escape(name)
            ))
        };
        Patterns {
            question: regex(&format!(
                r"(?m)^{{S}}*\*\*{}[^:\n]*:{{S}}*(.+?)\*\*",
                regex::escape(&words.question)
            )),
            letter: fancy(r"(?<![{W}(/])\*{0,2}([A-Z])\)(?=\*{0,2}[{SP}])"),
            numbered: regex(&format!(
                r"^{{S}}*(?:[-*]{{S}}+)?(?:(?P<bold>\*{{0,2}}){{S}}*{}{{S}}+(?P<named>\d+)|(?P<listed>\d+)\.{{S}})",
                regex::escape(&words.numbered_question)
            )),
            other_point: regex(&format!(
                r"^{{S}}*(?:[-*+]{{S}}+)?(?P<heading>#{{1,6}}{{S}}+)?(?P<bold>\*\*|__)?{{S}}*(?:{}{{S}}+(?P<named>[0-9]+)|\(?(?P<listed>[0-9]{{1,3}})(?:\*\*|__)?[.)](?:{{S}}|\*|_|$))",
                regex::escape(&words.numbered_question)
            )),
            advice_letter: fancy(&format!(r"(?:{advice})\b[{{SP}}:*]*([A-Z])(?![A-Za-z0-9])")),
            cut: regex(&format!(
                r"(?:\n{{S}}*[-*]{{S}}*|{{S}})\*{{0,2}}{{S}}*(?:{advice})\b[{{SP}}:*]|{{S}}\*?{}\b",
                regex::escape(&words.silence)
            )),
            trailing_bullet: regex(r"\n{S}*[-*]{S}*$"),
            title_split: fancy(r"(?<=[a-zà-ù\)])\. |: | — "),
            first_level_bold: regex(r"^(?:[-*]{S}+)?\*\*[^*]+\*\*{S}*$"),
            first_level_named: regex(&format!(
                r"^[-*]{{S}}+\*\*(?:{})\b",
                alternatives(&first_level)
            )),
            options_line: regex(&format!(
                r"^({{S}}*)(?:[-*]{{S}}+)?\*{{0,2}}{}\b[^:\n]{{0,3}}[:.]?\*{{0,2}}{{S}}*(.*)$",
                regex::escape(&words.options)
            )),
            option_continuation: regex(r"^{S}*[-*]?{S}*\*{0,2}[A-Z]\)"),
            advice_line: regex(&format!(
                r"^{{S}}*(?:[-*]{{S}}+)?\*{{0,2}}{}\b[:.]?\*{{0,2}}[:.]?\*{{0,2}}{{S}}*(.+)$",
                regex::escape(&words.recommendation)
            )),
            advice_head_letter: fancy(r"^[^{W}]*([A-Z])(?![A-Za-z0-9])"),
            question_prefix: regex(r"^{S}*(?:[-*]{S}+)?(?:\d+\.{S}+)?"),
            letters_in_order: fancy(r"(?<![A-Za-z])\d?([A-Z])(?![A-Za-z])"),
            spaces: regex(r"{S}+"),
            fields: vec![
                (Field::Context, field(&words.context)),
                (Field::Fact, field(&words.fact)),
                (Field::Gaps, field(&words.gaps)),
                (Field::Proofs, field(&words.proofs)),
                (Field::Criterion, field(&words.criterion)),
                (Field::Silence, field(&words.silence)),
            ],
            yaml_block: Regex::new(r"(?s)```ya?ml[ \t]*\r?\n(.*?)```").expect("a valid pattern"),
            irreversible_line: Regex::new(&format!(
                r"(?m)^{}[ \t]*:[ \t]*(.*?)[ \t]*$",
                regex::escape(&words.irreversible_key)
            ))
            .expect("a valid pattern"),
            words,
        }
    })
}

/// The memo's words, for the memo the product writes itself.
pub(crate) fn memo_words() -> &'static MemoWords {
    &patterns().words
}

/// The words that open the comment of the owner's answer, in format v1.
pub fn answer_prefix() -> &'static str {
    &patterns().words.answer_prefix
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Context,
    Fact,
    Gaps,
    Proofs,
    Criterion,
    Silence,
}

/// An option of a question, with its letter: its text, and the text split into a title of at most 90 characters and
/// the rest (`estrai_opzioni`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MemoOption {
    pub letter: String,
    pub text: String,
    pub title: String,
    pub detail: String,
}

/// A question and its options, in the memo's order. `recommended` is the letter of the recommendation when it names
/// one of the options; `advice` is the recommendation's text when it names none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Question {
    /// The number the memo gives it, which an answer names it by («1: A; 2: B»), never its place among the questions.
    /// None of a memo's questions has one when an answer by number could be taken for another point's ([`numbers`],
    /// [`mixed`]).
    pub number: Option<u32>,
    pub title: String,
    pub options: Vec<MemoOption>,
    pub recommended: Option<String>,
    pub advice: Option<String>,
}

/// The fields of the template, as written, without the bold.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct MemoFields {
    pub context: Option<String>,
    pub fact: Option<String>,
    pub gaps: Option<String>,
    pub proofs: Option<String>,
    pub criterion: Option<String>,
    /// The recommendation's line, whole.
    pub advice: Option<String>,
    pub silence: Option<String>,
}

/// A memo read: the question of its first line, the questions with options (one, or one per numbered question that
/// has its own), the numbered questions left without options as the prototype lists them, and the fields. `unread` is
/// every numbered point that is none of `questions`, by its number as written: `skipped` names those of the forms the
/// prototype knows, and leaves out a point with options of its own when the memo's question has others.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Memo {
    pub question: String,
    pub questions: Vec<Question>,
    pub skipped: Vec<String>,
    pub unread: Vec<String>,
    pub fields: MemoFields,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MemoError {
    /// The text has no line of the request, the template's first.
    #[error("the memo has no line of the request")]
    NoQuestion,
}

/// The memo among `bodies`, in their order: the last one that opens with the request's line, left whitespace aside
/// (`memo_da_issue`).
pub fn last_memo<'a>(bodies: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    bodies.into_iter().filter(|body| opens_a_memo(body)).last()
}

/// The place of [`last_memo`] among `bodies`: what comes after it can be its answer.
pub(crate) fn last_memo_at<'a>(bodies: impl IntoIterator<Item = &'a str>) -> Option<usize> {
    let memos = bodies
        .into_iter()
        .enumerate()
        .filter(|(_, body)| opens_a_memo(body));
    memos.last().map(|(at, _)| at)
}

fn opens_a_memo(body: &str) -> bool {
    body.trim_start_matches(pystr::is_space)
        .starts_with(patterns().words.opening.as_str())
}

/// `domanda_del_memo`: the question of the request's line.
pub fn memo_question(text: &str) -> Option<String> {
    patterns()
        .question
        .captures(text)
        .map(|captures| pystr::strip(&captures[1]).to_owned())
}

/// `_pulisci`: the bold and the italics out, the spaces as one, and the separators at the ends out.
fn clean(text: &str) -> String {
    let replaced = text.replace("**", " ").replace('*', " ");
    let collapsed = patterns().spaces.replace_all(&replaced, " ");
    let stripped = pystr::strip(&collapsed).trim_matches([' ', '·', ';', '|']);
    pystr::strip(stripped).to_owned()
}

fn first_char(text: &str) -> char {
    text.chars().next().unwrap_or_default()
}

/// The first `n` characters of `text`.
fn prefix(text: &str, n: usize) -> &str {
    text.char_indices()
        .nth(n)
        .map_or(text, |(at, _)| &text[..at])
}

/// `estrai_opzioni`: the options with a letter, in the order A, B, C… A letter out of that order (an «V1 A)» inside a
/// text) is not one.
fn options(text: &str) -> Vec<MemoOption> {
    let p = patterns();
    let mut expected = 'A';
    let mut found: Vec<(usize, usize, char)> = Vec::new();
    for captures in p.letter.captures_iter(text) {
        let Ok(captures) = captures else { break };
        let (Some(whole), Some(letter)) = (captures.get(0), captures.get(1)) else {
            continue;
        };
        let letter = first_char(letter.as_str());
        if letter == expected {
            found.push((whole.start(), whole.end(), letter));
            expected = char::from_u32(u32::from(expected) + 1).unwrap_or(expected);
        }
    }
    let mut out = Vec::new();
    for (i, &(_, end, letter)) in found.iter().enumerate() {
        let stop = found.get(i + 1).map_or(text.len(), |next| next.0);
        let mut body = &text[end..stop];
        if let Some(cut) = p.cut.find(body) {
            body = &body[..cut.start()];
        }
        let body = clean(&p.trailing_bullet.replace(body, ""));
        out.push(option(letter, body));
    }
    out
}

/// An option's title, at the first «. », «: » or « — », and its detail.
fn option(letter: char, text: String) -> MemoOption {
    let head = match patterns().title_split.find(&text) {
        Ok(Some(found)) => &text[..found.start()],
        _ => text.as_str(),
    };
    let mut title = if head.is_empty() {
        text.clone()
    } else {
        head.to_owned()
    };
    if title.chars().count() > 90 {
        title = format!("{}…", pystr::rstrip(prefix(&title, 87)));
    }
    let detail = text
        .strip_prefix(title.as_str())
        .map(|rest| pystr::strip(rest.trim_start_matches([' ', ':', '—', '.'])).to_owned())
        .unwrap_or_default();
    MemoOption {
        letter: letter.to_string(),
        text,
        title,
        detail,
    }
}

/// `matrice.py`'s test of a first-level line: a line that is a field of the memo, not the text of a question.
fn is_first_level(line: &str) -> bool {
    let p = patterns();
    p.first_level_bold.is_match(line)
        || p.first_level_named.is_match(line)
        || line.starts_with('—')
        || line.starts_with("<!--")
}

fn starts_indented(line: &str) -> bool {
    line.starts_with([' ', '\t'])
}

/// `blocchi_domanda`: where each numbered question starts and ends, the end excluded.
fn question_blocks(lines: &[&str]) -> Vec<(usize, usize)> {
    let p = patterns();
    let starts: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| p.numbered.is_match(line))
        .map(|(i, _)| i)
        .collect();
    let mut blocks = Vec::new();
    for (k, &start) in starts.iter().enumerate() {
        let limit = starts.get(k + 1).copied().unwrap_or(lines.len());
        let end = (start + 1..limit)
            .find(|&j| {
                let line = lines[j];
                !pystr::strip(line).is_empty()
                    && !starts_indented(line)
                    && is_first_level(line)
                    && !p.numbered.is_match(line)
            })
            .unwrap_or(limit);
        blocks.push((start, end));
    }
    blocks
}

/// A numbered point: its line, its number as written, and whether that line is a heading of its own, in bold, with `#`,
/// or by the word for a question, and not an entry of a list.
struct Point<'a> {
    line: usize,
    number: &'a str,
    heading: bool,
}

/// Every numbered point of a memo, in any form. A line quoted is not one; one of a block of code is, since a notice too
/// many costs less than a question nobody sees.
fn points<'a>(lines: &[&'a str]) -> Vec<Point<'a>> {
    let p = patterns();
    let mut found = Vec::new();
    for (at, &line) in lines.iter().enumerate() {
        let read = p
            .numbered
            .captures(line)
            .or_else(|| p.other_point.captures(line));
        let Some(captures) = read else {
            continue;
        };
        let named = captures.name("named");
        let marked = |group: &str| captures.name(group).is_some_and(|m| !m.is_empty());
        if let Some(number) = named.or_else(|| captures.name("listed")) {
            found.push(Point {
                line: at,
                number: number.as_str(),
                heading: named.is_some() || marked("bold") || marked("heading"),
            });
        }
    }
    found
}

/// The point whose options are those of the line `at`: the numbered block that line is in, or the last point above it that
/// the line is under, further in than the point or below a heading. An entry of a list, as the facts of a memo often are,
/// has no options after it, and a point with options of its own before that line has no others.
fn point_of(
    at: usize,
    lines: &[&str],
    blocks: &[(usize, usize)],
    points: &[Point<'_>],
) -> Option<usize> {
    let depth = |line: usize| {
        let text = lines[line];
        text.len() - text.trim_start_matches(pystr::is_space).len()
    };
    let under = |point: &&Point<'_>| {
        let (point, above) = (depth(point.line), point.heading);
        point < depth(at) || (above && point == depth(at))
    };
    blocks
        .iter()
        .find(|(start, end)| (*start..*end).contains(&at))
        .map(|block| block.0)
        .or_else(|| {
            let mut above = points.iter().rev().filter(|point| point.line < at);
            above.find(under).map(|point| point.line)
        })
        .filter(|&line| options(&lines[line..at].join("\n")).len() < 2)
}

/// Whether a point of a form the prototype does not know is inside the block of a question, from `start` to `end`, with
/// letters from there on: the prototype gives the question options that may be that point's.
fn mixed(start: usize, end: usize, lines: &[&str], points: &[Point<'_>]) -> bool {
    let inside = points.iter().filter(|p| p.line > start && p.line < end);
    let lettered = |line: usize| {
        let text = lines[line..end].join("\n");
        patterns().letter.is_match(&text).unwrap_or(false)
    };
    inside.map(|point| point.line).any(lettered)
}

/// The number of each question, whose points are on the lines `own`. None for all of them when one has no number that
/// reads, or has the same as another point of the memo: the answer would not say which it is for.
fn numbers(points: &[Point<'_>], own: &[Option<usize>]) -> Vec<Option<u32>> {
    let read: Vec<Option<u32>> = points.iter().map(|p| p.number.parse().ok()).collect();
    let alone = |line: &Option<usize>| {
        let at = points.iter().position(|point| Some(point.line) == *line)?;
        let number = read[at]?;
        let same = read.iter().filter(|other| **other == Some(number));
        (same.count() == 1).then_some(number)
    };
    let found: Option<Vec<u32>> = own.iter().map(alone).collect();
    match found {
        Some(numbers) => numbers.into_iter().map(Some).collect(),
        None => vec![None; own.len()],
    }
}

/// `_blocco_opzioni`: the field of the options, its line and the list under it, as text; and where that line is.
fn options_block(lines: &[&str]) -> Option<(usize, String)> {
    let p = patterns();
    for (i, line) in lines.iter().enumerate() {
        let Some(captures) = p.options_line.captures(line) else {
            continue;
        };
        let base = captures[1].chars().count();
        let mut parts = vec![captures.get(2).map_or("", |m| m.as_str()).to_owned()];
        for next in &lines[i + 1..] {
            if pystr::strip(next).is_empty() {
                if p.letter.is_match(&parts.join("\n")).unwrap_or(false) {
                    break;
                }
                continue;
            }
            let indent =
                next.chars().count() - next.trim_start_matches(pystr::is_space).chars().count();
            if indent <= base && !p.option_continuation.is_match(next) {
                break;
            }
            parts.push((*next).to_owned());
        }
        return Some((i, parts.join("\n")));
    }
    None
}

/// `_consiglio_globale`: the recommendation's letter, if it opens with one, and its text.
fn global_advice(lines: &[&str]) -> (Option<char>, Option<String>) {
    let p = patterns();
    for line in lines {
        let Some(captures) = p.advice_line.captures(line) else {
            continue;
        };
        if starts_indented(line) {
            continue;
        }
        let text = pystr::strip(&captures[1]);
        let letter = p
            .advice_head_letter
            .captures(text)
            .ok()
            .flatten()
            .and_then(|captures| captures.get(1).map(|m| first_char(m.as_str())));
        return (letter, Some(clean(text)));
    }
    (None, None)
}

/// `_consiglio_blocco`: the first letter a recommendation or a proposal in `block` gives, among `allowed`.
fn block_advice(block: &str, allowed: &[char]) -> Option<char> {
    for captures in patterns().advice_letter.captures_iter(block) {
        let Ok(captures) = captures else { break };
        let letter = captures.get(1).map(|m| first_char(m.as_str()))?;
        if allowed.contains(&letter) {
            return Some(letter);
        }
    }
    None
}

/// `_titolo_domanda`: the first line of a question, before its options and without its number.
fn question_title(block: &str) -> String {
    let p = patterns();
    let first = pystr::split_lines(block).first().copied().unwrap_or("");
    let before = match p.letter.find(first) {
        Ok(Some(found)) => &first[..found.start()],
        _ => first,
    };
    let unnumbered = p.question_prefix.replace(before, "");
    let title = clean(&unnumbered).trim_end_matches(':').to_owned();
    if title.is_empty() {
        clean(first)
    } else {
        title
    }
}

/// `_lettere_in_ordine`: the letters of a short recommendation in sequence, one per question («A, B, A», «1A 2B»).
fn letters_in_order(text: Option<&str>) -> Vec<char> {
    let text = text.unwrap_or("").split(". ").next().unwrap_or("");
    if text.chars().count() > 120 {
        return Vec::new();
    }
    patterns()
        .letters_in_order
        .captures_iter(text)
        .filter_map(Result::ok)
        .filter_map(|captures| captures.get(1).map(|m| first_char(m.as_str())))
        .collect()
}

fn letters(options: &[MemoOption]) -> Vec<char> {
    options
        .iter()
        .map(|option| first_char(&option.letter))
        .collect()
}

fn skipped_line(line: &str) -> String {
    prefix(&clean(line), 120).to_owned()
}

/// `leggi_memo`, without the tables: the question, the questions with their options and recommendation, and the
/// numbered questions that have none. Plus the questions' numbers, the points left unread, and the fields of the
/// template.
pub fn read_memo(text: &str) -> Result<Memo, MemoError> {
    let lines = pystr::split_lines(text);
    let question = memo_question(text).ok_or(MemoError::NoQuestion)?;
    let blocks = question_blocks(&lines);
    let with_options: Vec<(usize, usize, Vec<MemoOption>)> = blocks
        .iter()
        .filter_map(|&(start, end)| {
            let found = options(&lines[start..end].join("\n"));
            (found.len() >= 2).then_some((start, end, found))
        })
        .collect();
    let points = points(&lines);
    let (options_line, global_options) = options_block(&lines)
        .map(|(at, block)| (at, options(&block)))
        .unwrap_or_default();
    let (advice_letter, advice_text) = global_advice(&lines);
    let mut questions = Vec::new();
    // The line of the numbered point each question comes from.
    let mut own: Vec<Option<usize>> = Vec::new();
    if with_options.len() >= 2 {
        let in_order = letters_in_order(advice_text.as_deref());
        let valid = with_options.len() <= in_order.len() && in_order.len() <= blocks.len();
        for (k, (start, end, found)) in with_options.iter().enumerate() {
            let block = lines[*start..*end].join("\n");
            let allowed = letters(found);
            let mut letter = block_advice(&block, &allowed);
            if letter.is_none()
                && k == with_options.len() - 1
                && advice_letter.is_some_and(|l| allowed.contains(&l))
            {
                letter = advice_letter;
            }
            if letter.is_none() && valid {
                let at = blocks.iter().position(|b| *b == (*start, *end));
                letter = at
                    .and_then(|at| in_order.get(at).copied())
                    .filter(|l| allowed.contains(l));
            }
            own.push(Some(*start));
            questions.push(Question {
                number: None,
                title: question_title(&block),
                options: found.clone(),
                recommended: letter.map(String::from),
                advice: None,
            });
        }
    } else {
        let chosen = if global_options.len() >= 2 {
            let point = point_of(options_line, &lines, &blocks, &points);
            Some((global_options, advice_letter, point))
        } else if let [(start, end, found)] = with_options.as_slice() {
            let block = lines[*start..*end].join("\n");
            let letter = block_advice(&block, &letters(found)).or(advice_letter);
            Some((found.clone(), letter, Some(*start)))
        } else {
            None
        };
        if let Some((found, letter, point)) = chosen {
            let letter = letter.filter(|l| letters(&found).contains(l));
            own.push(point);
            questions.push(Question {
                number: None,
                title: question.clone(),
                options: found,
                recommended: letter.map(String::from),
                advice: if letter.is_none() {
                    advice_text.clone()
                } else {
                    None
                },
            });
        }
    }
    let sure = with_options
        .iter()
        .all(|(start, end, _)| !mixed(*start, *end, &lines, &points));
    for (question, number) in questions.iter_mut().zip(numbers(&points, &own)) {
        question.number = number.filter(|_| sure);
    }
    let unread = points
        .iter()
        .filter(|point| !own.contains(&Some(point.line)))
        .map(|point| point.number.to_owned())
        .collect();
    let used: Vec<(usize, usize)> = with_options.iter().map(|(a, b, _)| (*a, *b)).collect();
    let skipped = blocks
        .iter()
        .filter(|block| !used.contains(block))
        .map(|&(start, _)| skipped_line(lines[start]))
        .collect();
    Ok(Memo {
        question,
        questions,
        skipped,
        unread,
        fields: MemoFields {
            advice: advice_text,
            ..fields(&lines)
        },
    })
}

/// The fields of the template: the first line of each, and the lines indented under it, without the bold.
fn fields(lines: &[&str]) -> MemoFields {
    let mut out = MemoFields::default();
    for (field, pattern) in &patterns().fields {
        let Some((at, captures)) = lines
            .iter()
            .enumerate()
            .find_map(|(at, line)| pattern.captures(line).map(|captures| (at, captures)))
        else {
            continue;
        };
        let mut parts = vec![captures.get(1).map_or("", |m| m.as_str()).to_owned()];
        parts.extend(
            lines[at + 1..]
                .iter()
                .take_while(|line| starts_indented(line) && !pystr::strip(line).is_empty())
                .map(|line| pystr::strip(line).to_owned()),
        );
        let text = parts
            .iter()
            .map(|part| pystr::strip(&part.replace("**", "")).to_owned())
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        let value = (!text.is_empty()).then_some(text);
        match field {
            Field::Context => out.context = value,
            Field::Fact => out.fact = value,
            Field::Gaps => out.gaps = value,
            Field::Proofs => out.proofs = value,
            Field::Criterion => out.criterion = value,
            Field::Silence => out.silence = value,
        }
    }
    out
}

/// Whether the spec in `body` declares its task irreversible: a line of its first YAML block, in the first column,
/// with one of the values that say so. Without the line, or with any other value, it does not.
pub fn is_irreversible(body: &str) -> bool {
    let p = patterns();
    let Some(block) = p.yaml_block.captures(body).and_then(|c| c.get(1)) else {
        return false;
    };
    let Some(written) = p
        .irreversible_line
        .captures(block.as_str())
        .and_then(|c| c.get(1))
    else {
        return false;
    };
    let value = written.as_str().split('#').next().unwrap_or_default();
    let value = pystr::strip(value).trim_matches(['"', '\'']).to_lowercase();
    p.words.irreversible_true.contains(&value)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The synthetic memos, in the template's words: data, like the vocabulary, so they stay out of the sources.
    fn memo(name: &str) -> &'static str {
        match name {
            "single" => include_str!("../corpus/memo/single.md"),
            "block" => include_str!("../corpus/memo/block.md"),
            "two-questions" => include_str!("../corpus/memo/two-questions.md"),
            "prose-advice" => include_str!("../corpus/memo/prose-advice.md"),
            "out-of-sequence" => include_str!("../corpus/memo/out-of-sequence.md"),
            "no-options" => include_str!("../corpus/memo/no-options.md"),
            "session" => include_str!("../corpus/memo/session.md"),
            "three-questions" => include_str!("../corpus/memo/three-questions.md"),
            "first-unlettered" => include_str!("../corpus/memo/first-unlettered.md"),
            "lettered-and-not" => include_str!("../corpus/memo/lettered-and-not.md"),
            "plain-list" => include_str!("../corpus/memo/plain-list.md"),
            "bold-headings" => include_str!("../corpus/memo/bold-headings.md"),
            "one-heading" => include_str!("../corpus/memo/one-heading.md"),
            "open-points" => include_str!("../corpus/memo/open-points.md"),
            "specs" => include_str!("../corpus/memo/specs.md"),
            _ => panic!("no memo {name}"),
        }
    }

    fn letters_of(question: &Question) -> Vec<&str> {
        question
            .options
            .iter()
            .map(|option| option.letter.as_str())
            .collect()
    }

    fn numbers_of(memo: &Memo) -> Vec<Option<u32>> {
        memo.questions.iter().map(|q| q.number).collect()
    }

    #[test]
    fn a_memo_with_one_question_has_its_options_in_order_and_the_recommended_one() {
        let read = read_memo(memo("single")).unwrap();
        assert_eq!(read.question, "keep the cache of the synthetic reports?");
        assert_eq!(read.questions.len(), 1);
        let question = &read.questions[0];
        assert_eq!(letters_of(question), ["A", "B", "C"]);
        assert_eq!(question.recommended.as_deref(), Some("B"));
        assert_eq!(question.advice, None);
        assert_eq!(question.options[1].title, "keep it for a week");
        assert_eq!(
            question.options[1].detail,
            "the reports load at once and a week is enough to compare"
        );
        assert_eq!(question.options[2].text, "drop it");
        assert!(read.skipped.is_empty());
        let fields = &read.fields;
        assert_eq!(
            fields.context.as_deref(),
            Some("The task wanted faster reports; the cache works.")
        );
        assert_eq!(
            fields.fact.as_deref(),
            Some("The cache is 40 MB.\nIt is rebuilt every night.")
        );
        assert_eq!(
            fields.proofs.as_deref(),
            Some("https://github.com/example/tracker/issues/7")
        );
        assert_eq!(fields.criterion.as_deref(), Some("disk against speed"));
        assert!(fields.advice.as_deref().unwrap().starts_with("B,"));
        assert!(fields.silence.is_some());
        assert_eq!(fields.gaps, None);
    }

    #[test]
    fn the_options_can_be_a_list_under_their_field() {
        let read = read_memo(memo("block")).unwrap();
        let question = &read.questions[0];
        assert_eq!(letters_of(question), ["A", "B"]);
        assert_eq!(question.options[0].text, "the short name");
        assert_eq!(question.options[1].text, "the long name");
        assert_eq!(question.recommended.as_deref(), Some("A"));
    }

    #[test]
    fn numbered_questions_with_their_own_options_are_one_question_each() {
        let read = read_memo(memo("two-questions")).unwrap();
        assert_eq!(read.questions.len(), 2);
        assert_eq!(read.questions[0].title, "Where does the file go?");
        assert_eq!(read.questions[0].recommended.as_deref(), Some("A"));
        assert_eq!(read.questions[1].title, "Who reads it?");
        assert_eq!(letters_of(&read.questions[1]), ["A", "B", "C"]);
        assert_eq!(read.questions[1].recommended.as_deref(), Some("C"));
        assert_eq!(read.skipped, ["3. A question with no options."]);
        assert_eq!(numbers_of(&read), [Some(1), Some(2)]);
        assert_eq!(read.unread, ["3"]);
    }

    /// #969: the number is the one the memo gives, so a first question with no letters does not shift the others.
    #[test]
    fn a_question_has_the_number_the_memo_gives_it() {
        let read = read_memo(memo("first-unlettered")).unwrap();
        assert_eq!(numbers_of(&read), [Some(2), Some(3)]);
        assert_eq!(read.questions[0].title, "The north bed.");
        assert_eq!(read.unread, ["1"]);
        let read = read_memo(memo("three-questions")).unwrap();
        assert_eq!(numbers_of(&read), [Some(1), Some(2), Some(3)]);
        assert!(read.unread.is_empty());
    }

    /// #969: an answer by number is not offered where the number could be taken for another point's, or does not read.
    #[test]
    fn a_number_that_two_points_have_or_that_does_not_read_numbers_no_question() {
        let three = memo("three-questions");
        for (what, text) in [
            ("two questions 1", three.replacen("\n2. ", "\n1. ", 1)),
            (
                "a point 3 before the questions",
                three.replacen("\n1. ", "\n**3)** A point.\n1. ", 1),
            ),
            ("too long", three.replacen("\n2. ", "\n99999999999. ", 1)),
            (
                "not a digit an answer writes",
                three.replacen("\n2. ", "\n\u{0662}. ", 1),
            ),
        ] {
            let read = read_memo(&text).unwrap();
            assert_eq!(numbers_of(&read), [None, None, None], "{what}");
            assert_eq!(read.questions.len(), 3, "{what}");
        }
    }

    /// #969: a numbered point that is none of the questions is told in whatever form it is written, the ones the
    /// prototype does not read included; the point whose options are the question's is not one of them.
    #[test]
    fn the_numbered_points_that_are_no_question_are_told() {
        for (name, unread) in [
            ("single", &[][..]),
            ("one-heading", &[]),
            ("lettered-and-not", &["2"]),
            ("plain-list", &["1", "2", "3"]),
            ("bold-headings", &["2", "3"]),
            ("open-points", &["1", "2"]),
        ] {
            assert_eq!(read_memo(memo(name)).unwrap().unread, unread, "{name}");
        }
        assert!(
            read_memo(memo("bold-headings")).unwrap().skipped.is_empty(),
            "the prototype does not see them"
        );
        let single = memo("single");
        for (line, told) in [
            ("1) a point", true),
            ("(1) a point", true),
            ("- **1.** a point", true),
            ("### 1. A point", true),
            ("__1. A point__", true),
            ("**1**. a point", true),
            ("1.5 GB more", false),
            ("2026) a year", false),
            ("> 1. a line quoted", false),
            ("a sentence with 1. inside", false),
        ] {
            let read = read_memo(&format!("{single}\n\n{line}\n")).unwrap();
            assert_eq!(!read.unread.is_empty(), told, "{line}");
        }
    }

    /// #969: which point the options on screen belong to. Where the prototype gives a question the options of a point
    /// written in a form it does not know, no question is answered by number; a point with options of its own does not
    /// take those of the memo's question; and one whose options are on a line under it is read.
    #[test]
    fn the_options_are_of_the_point_they_are_under() {
        let first = memo("single").lines().next().unwrap();
        let field = memo("plain-list")
            .lines()
            .find(|line| line.contains("A) open until one"))
            .unwrap();
        let read = |body: &str| read_memo(&format!("{first}\n{body}\n")).unwrap();

        let other = read(
            "1. Who signs?\n2) Which colour? A) red \u{b7} B) blue\n3. Which size? A) small \u{b7} B) large",
        );
        assert_eq!(numbers_of(&other), [None, None]);
        assert_eq!(other.unread, ["2"]);
        let after = read(
            "1. Which colour? A) red \u{b7} B) blue\n2. Which size? A) small \u{b7} B) large\n3) Who signs?",
        );
        assert_eq!(numbers_of(&after), [Some(1), Some(2)]);
        assert_eq!(after.unread, ["3"]);

        let dessert = read(&format!(
            "**1.** Which dessert? A) cake \u{b7} B) fruit\n\n{field}"
        ));
        assert_eq!(dessert.questions[0].options[0].text, "open until one");
        assert_eq!(dessert.unread, ["1"]);
        let under = read(&format!("1) When?\n  {field}"));
        assert_eq!(under.questions[0].options[0].text, "open until one");
        assert!(under.unread.is_empty(), "{:?}", under.unread);
    }

    /// #969: the memo's question has options of its own, and a numbered question has others. The prototype reads the
    /// first and leaves the second out of what it skipped too; here it is told.
    #[test]
    fn a_question_the_prototype_drops_in_silence_is_told() {
        let text = memo("plain-list").replacen(
            "  2. six cakes",
            "  2. More cakes? A) yes \u{b7} B) no; six cakes",
            1,
        );
        let read = read_memo(&text).unwrap();
        assert_eq!(read.questions.len(), 1);
        assert_eq!(read.questions[0].options[0].text, "open until one");
        assert_eq!(read.skipped.len(), 2, "{:?}", read.skipped);
        assert_eq!(read.unread, ["1", "2", "3"]);
    }

    #[test]
    fn a_recommendation_in_prose_stays_text() {
        let read = read_memo(memo("prose-advice")).unwrap();
        let question = &read.questions[0];
        assert_eq!(question.recommended, None);
        assert!(question.advice.as_deref().unwrap().starts_with("whichever"));
    }

    #[test]
    fn a_letter_out_of_sequence_is_not_an_option() {
        let read = read_memo(memo("out-of-sequence")).unwrap();
        let question = &read.questions[0];
        assert_eq!(letters_of(question), ["A", "B"]);
        assert_eq!(question.options[0].text, "rename it");
    }

    #[test]
    fn a_memo_without_options_is_a_question_to_answer_in_words() {
        let read = read_memo(memo("no-options")).unwrap();
        assert!(read.questions.is_empty());
        assert_eq!(read.question, "which name do you prefer?");
        assert_eq!(read_memo("no request here"), Err(MemoError::NoQuestion));
    }

    #[test]
    fn the_session_memo_has_its_gaps() {
        let read = read_memo(memo("session")).unwrap();
        assert_eq!(
            read.fields.gaps.as_deref(),
            Some("- the budget\n- the deadline\n- who reviews")
        );
        assert_eq!(letters_of(&read.questions[0]), ["A", "B", "C"]);
        assert_eq!(read.questions[0].recommended.as_deref(), Some("A"));
    }

    #[test]
    fn the_memo_is_the_last_comment_that_opens_with_the_request() {
        let first = memo("single");
        let second = memo("block");
        let bodies = [first, "A comment in between.", second, "A reply after."];
        assert_eq!(last_memo(bodies), Some(second));
        assert_eq!(last_memo(["no memo"]), None);
        let indented = format!("\n  {first}");
        assert_eq!(last_memo([indented.as_str()]), Some(indented.as_str()));
    }

    #[test]
    fn irreversible_is_a_line_of_the_first_yaml_block() {
        let specs: Vec<&str> = memo("specs").split("\n===\n").collect();
        let expected = [true, false, false, true, false];
        assert_eq!(specs.len(), expected.len());
        for (spec, irreversible) in specs.iter().zip(expected) {
            assert_eq!(is_irreversible(spec), irreversible, "{spec}");
        }
    }

    /// The oracle: `corpus/memo/oracle.json` is what the prototype's own `leggi_memo` read on these memos (recorded on
    /// 2026-12-22 from the dossier's `tools/matrice.py`, #969's on 2026-12-30), question by question and option by option. A memo it refuses
    /// for want of options is, here, a memo with no options.
    #[test]
    fn each_memo_reads_as_the_prototype_reads_it() {
        let oracle: serde_json::Value =
            serde_json::from_str(include_str!("../corpus/memo/oracle.json")).unwrap();
        let oracle = oracle.as_object().unwrap();
        assert_eq!(oracle.len(), 14);
        for (name, expected) in oracle {
            let read = read_memo(memo(name)).unwrap();
            assert_eq!(read.question, expected["question"], "{name}");
            if expected["error"] == true {
                assert!(read.questions.is_empty(), "{name}");
                continue;
            }
            let questions: Vec<serde_json::Value> = read
                .questions
                .iter()
                .map(|question| {
                    serde_json::json!({
                        "title": question.title,
                        "options": question.options.iter().map(|o| {
                            serde_json::json!([o.letter, o.text, o.title, o.detail])
                        }).collect::<Vec<_>>(),
                        "recommended": question.recommended,
                        "advice": question.advice,
                    })
                })
                .collect();
            assert_eq!(
                serde_json::json!(questions),
                expected["questions"],
                "{name}"
            );
            assert_eq!(
                serde_json::json!(read.skipped),
                expected["skipped"],
                "{name}"
            );
        }
    }

    #[test]
    fn the_answer_opens_with_the_word_of_format_v1() {
        assert!(answer_prefix().ends_with(':'));
        assert!(memo("single").contains(answer_prefix().trim_end_matches(':')));
    }
}

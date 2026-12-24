//! `report-fields` (#631 of the dossier, the case of #509): a field every worker's report must have, or one its type
//! asks for, that is missing or has a value it may not have, in the reports whose name is dated from the format's date.
//! Only a warning. The front matter is read by its keys of the first level, as the prototype's
//! `leggi_front_matter_report` reads it, and a front matter that does not read is one finding, with why.

use std::sync::OnceLock;

use super::{CheckId, Finding, files, found, pattern, truncate, why};
use crate::pystr;

/// What the check reads of the format: the date, the types, the stop reasons and the fields.
#[derive(serde::Deserialize)]
pub(super) struct ReportFields {
    from: String,
    types: Vec<String>,
    stop_reasons: Vec<String>,
    always: Vec<String>,
    type_field: String,
    outcome_field: String,
    stop_reason: String,
    remaining: String,
    empty: Vec<String>,
    by_type: std::collections::BTreeMap<String, Vec<String>>,
    valid_escapes: String,
}

fn words() -> &'static ReportFields {
    &super::format().report_fields
}

/// A field of the first level: its line from 1, its value without quotes or comment, and whether it has lines
/// that continue it (a list, or a text that goes on).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Field {
    line: usize,
    value: String,
    block: bool,
}

/// `_presente`: a field with a value, `0` and `nessuno` too, or with lines that continue it.
fn present(field: Option<&Field>) -> bool {
    field.is_some_and(|field| field.block || !words().empty.contains(&field.value))
}

/// Python's `str.isspace` of one character.
fn is_space(c: char) -> bool {
    pystr::is_space(c)
}

/// `_scalare_inline`: the value of a YAML text on one logical line, without quotes and without its comment, and
/// why it is not valid YAML, in four cases only, plus an escape a double quote does not allow and a reserved
/// character at the start. `colon` is for a key in the first column: a `: ` inside a value without quotes.
fn scalar(text: &str, colon: bool) -> (String, Option<String>) {
    let s: Vec<char> = pystr::strip(text).chars().collect();
    if s.is_empty() || s[0] == '#' {
        return (String::new(), None);
    }
    let from = |start: usize, end: usize| s[start..end.min(s.len())].iter().collect::<String>();
    if s[0] == '"' || s[0] == '\'' {
        let quote = s[0];
        let mut i = 1;
        let mut closed = false;
        while i < s.len() {
            if quote == '"' && s[i] == '\\' {
                let choice = s.get(i + 1).copied();
                let digits = match choice {
                    Some('x') => 2,
                    Some('u') => 4,
                    Some('U') => 8,
                    _ => 0,
                };
                let given: Vec<char> = s.iter().skip(i + 2).take(digits).copied().collect();
                let valid = choice.is_some_and(|c| words().valid_escapes.contains(c))
                    && given.len() >= digits
                    && given.iter().all(char::is_ascii_hexdigit);
                if !valid {
                    return (from(1, s.len()), Some(why("yaml_escape", &[])));
                }
                i += 2;
                continue;
            }
            if s[i] == quote {
                if quote == '\'' && s.get(i + 1) == Some(&'\'') {
                    i += 2;
                    continue;
                }
                closed = true;
                break;
            }
            i += 1;
        }
        if !closed {
            return (from(1, s.len()), Some(why("yaml_unclosed", &[])));
        }
        let after = from(i + 1, s.len());
        let after = pystr::strip(&after);
        if !after.is_empty() && !after.starts_with('#') {
            return (from(1, i), Some(why("yaml_after_quote", &[])));
        }
        return (from(1, i), None);
    }
    let mut plain = String::new();
    let mut open: Option<char> = None;
    for (k, &c) in s.iter().enumerate() {
        if let Some(quote) = open {
            if c == quote {
                open = None;
            }
        } else if (c == '"' || c == '\'') && (k == 0 || " \t[{,".contains(s[k - 1])) {
            open = Some(c);
        } else if c == '#' && k > 0 && (s[k - 1] == ' ' || s[k - 1] == '\t') {
            break;
        }
        plain.push(c);
    }
    let value = pystr::strip(&plain).to_owned();
    if value.starts_with(['[', '{']) {
        static QUOTED: OnceLock<regex::Regex> = OnceLock::new();
        let quoted = QUOTED.get_or_init(|| {
            regex::Regex::new(r#""(?:\\.|[^"\\])*"|'(?:''|[^'])*'"#).expect("a valid pattern")
        });
        let outside = quoted.replace_all(&value, "");
        let count = |c: char| outside.chars().filter(|x| *x == c).count();
        if count('[') != count(']') || count('{') != count('}') {
            return (value, Some(why("yaml_brackets", &[])));
        }
        return (value, None);
    }
    if value.starts_with(['@', '`']) {
        return (value, Some(why("yaml_reserved", &[])));
    }
    if colon && !value.starts_with(['|', '>']) && (value.contains(": ") || value.ends_with(':')) {
        return (value, Some(why("yaml_colon", &[])));
    }
    (value, None)
}

/// A line of the front matter: a key of the first level with what follows it, an item of a list, or a text that
/// continues the line before.
enum Continuation {
    Item(usize, String),
    Text(usize, String),
}

/// `_CHIAVE_REPORT_RE`: `key: value`, the key a letter or `_` and then word characters or `-`.
fn key_value(line: &str) -> Option<(String, String)> {
    let captures = pattern("report_key").captures(line).ok().flatten()?;
    let key = captures.get(1)?.as_str().to_owned();
    let value = captures.get(2).map_or("", |m| m.as_str()).to_owned();
    Some((key, value))
}

/// `leggi_front_matter_report`: the fields of the first level of a report's front matter, or why it does not read.
fn front_matter(text: &str) -> Result<Vec<(String, Field)>, String> {
    let text = text
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let lines: Vec<&str> = text.split('\n').collect();
    if lines
        .first()
        .is_none_or(|first| pystr::strip(first) != "---")
    {
        return Err(why("front_matter_missing", &[]));
    }
    let Some(end) = (1..lines.len()).find(|i| pystr::strip(lines[*i]) == "---") else {
        return Err(why("front_matter_unclosed", &[]));
    };
    let mut entries: Vec<(usize, String, String, Vec<Continuation>)> = Vec::new();
    for (i, line) in lines.iter().enumerate().take(end).skip(1) {
        let stripped = pystr::strip(line);
        let left = line.trim_start_matches(is_space);
        if stripped.is_empty() || left.starts_with('#') {
            continue;
        }
        let n = (i + 1).to_string();
        if !line.starts_with(is_space) && !line.starts_with('-') {
            let Some((key, value)) = key_value(line.trim_end_matches(is_space)) else {
                return Err(why("yaml_not_a_key", &[("n", &n)]));
            };
            entries.push((i + 1, key, value, Vec::new()));
        } else if let Some(last) = entries.last_mut() {
            if left.starts_with("- ") || stripped == "-" {
                let item = pystr::strip(&left[1..]).to_owned();
                last.3.push(Continuation::Item(i + 1, item));
            } else {
                last.3.push(Continuation::Text(i + 1, stripped.to_owned()));
            }
        } else {
            return Err(why("yaml_indented", &[("n", &n)]));
        }
    }
    let mut fields: Vec<(String, Field)> = Vec::new();
    for (line, key, rest, continuations) in entries {
        if let Some((_, first)) = fields.iter().find(|(known, _)| *known == key) {
            return Err(why(
                "yaml_repeated",
                &[
                    ("key", &key),
                    ("first", &first.line.to_string()),
                    ("line", &line.to_string()),
                ],
            ));
        }
        let mut head = rest.clone();
        if !pystr::strip(&rest).is_empty() {
            for continuation in &continuations {
                let Continuation::Text(_, text) = continuation else {
                    break;
                };
                head.push(' ');
                head.push_str(text);
            }
        }
        let (value, error) = scalar(&head, true);
        if let Some(error) = error {
            return Err(why(
                "yaml_field",
                &[
                    ("key", &key),
                    ("line", &line.to_string()),
                    ("error", &error),
                ],
            ));
        }
        for continuation in &continuations {
            let (item, n, text) = match continuation {
                Continuation::Item(n, text) => (true, *n, text),
                Continuation::Text(n, text) => (false, *n, text),
            };
            let pair = key_value(text);
            let opens = |text: &str| text.starts_with(['"', '\'', '[', '{']);
            let text = match &pair {
                Some((_, value)) if opens(value) => value.as_str(),
                _ => text.as_str(),
            };
            if (text.is_empty() || opens(text)) && (item || pair.is_some()) {
                let (_, error) = scalar(text, false);
                if let Some(error) = error {
                    return Err(why(
                        "yaml_item",
                        &[("key", &key), ("line", &n.to_string()), ("error", &error)],
                    ));
                }
            }
        }
        let block = !continuations.is_empty();
        fields.push((key, Field { line, value, block }));
    }
    Ok(fields)
}

/// The date of a report's name from which `report-fields` reads it.
pub fn report_fields_from() -> &'static str {
    &words().from
}

/// `report_campi`: a finding for each field that is missing or has a value it may not have, in each report
/// `(name, text)` whose name is dated from `from` (the format's date by default), in the order of the names: always
/// the type, one of the four, the task, the summary, the round and the subagents; then those the type asks for, and
/// for a gate or a failure a stop reason of the contract's. A front matter that does not read is one finding, with
/// why; a type that is not one of the four leaves the fields of a type out.
pub fn report_fields(
    reports: &[(String, String)],
    project: &str,
    from: Option<&str>,
) -> Vec<Finding> {
    let from = from.unwrap_or_else(|| report_fields_from());
    let w = words();
    let mut sorted: Vec<&(String, String)> = reports.iter().collect();
    sorted.sort();
    let mut out = Vec::new();
    for (name, text) in sorted {
        if !found("report_date", name) || name.chars().take(10).collect::<String>().as_str() < from
        {
            continue;
        }
        let place = format!("{}/{name}", files().reports);
        let mut push = |line: usize, text: String, reason: String| {
            out.push(Finding::new(
                CheckId::ReportFields,
                project,
                format!("{place}:{line}"),
                &text,
                reason,
            ));
        };
        let fields = match front_matter(text) {
            Ok(fields) => fields,
            Err(error) => {
                push(1, why("unreadable_text", &[]), error);
                continue;
            }
        };
        let get = |key: &str| {
            fields
                .iter()
                .find(|(known, _)| known == key)
                .map(|(_, field)| field)
        };
        let missing = |field: &str| why("missing_text", &[("field", field)]);
        let kind = get(&w.type_field)
            .filter(|field| present(Some(field)))
            .map(|field| field.value.clone());
        match &kind {
            None => {
                let hint = if get(&w.outcome_field).is_some() {
                    why("outcome_hint", &[])
                } else {
                    String::new()
                };
                push(1, missing(&w.type_field), why("always", &[]) + &hint);
            }
            Some(kind) if !w.types.contains(kind) => {
                let line = get(&w.type_field).map_or(1, |field| field.line);
                push(
                    line,
                    why("type_not_allowed_text", &[("value", kind)]),
                    why("allowed", &[("values", &w.types.join(", "))]),
                );
            }
            Some(_) => {}
        }
        for field in w.always.iter().skip(1) {
            if !present(get(field)) {
                push(1, missing(field), why("always", &[]));
            }
        }
        let own: &[String] = kind
            .as_ref()
            .and_then(|kind| w.by_type.get(kind))
            .map_or(&[], Vec::as_slice);
        for field in own {
            match get(field) {
                got if !present(got) => {
                    let mut reason =
                        why("of_type", &[("kind", kind.as_deref().unwrap_or_default())]);
                    if *field == w.remaining {
                        reason.push_str(&why("remaining_hint", &[]));
                    }
                    push(1, missing(field), reason);
                }
                Some(got) if *field == w.stop_reason && !w.stop_reasons.contains(&got.value) => {
                    push(
                        got.line,
                        why(
                            "stop_reason_not_allowed_text",
                            &[("value", &truncate(&got.value, 6))],
                        ),
                        why("allowed", &[("values", &w.stop_reasons.join(", "))]),
                    );
                }
                _ => {}
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scalar_reads_as_the_prototype_s() {
        assert_eq!(scalar("\"a: b\"", true), ("a: b".to_owned(), None));
        assert_eq!(scalar("'it''s'", true), ("it''s".to_owned(), None));
        assert!(scalar("a: b", true).1.is_some());
        assert!(scalar("a: b", false).1.is_none());
        assert!(scalar("\"end\\", true).1.is_some());
        assert_eq!(scalar("x # note", true), ("x".to_owned(), None));
    }
}

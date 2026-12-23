//! The schedule of the dailies' chat in the controller's configuration: read, and changed from the app's settings.
//!
//! - **Only the dailies' entry changes**, and in it only the hour, the days and whether it is on. Every other byte of
//!   the file stays: the other operations, the note, the order of the keys, the spacing and the line ends. A value is
//!   rewritten where it stands; a key the entry does not have is added after its last key, spaced as the entry spaces
//!   its keys.
//! - **The edit is read back** before anyone writes it: it must be the old document with only those keys changed, and
//!   its dailies entry must hold with the values asked. Otherwise there is nothing to write.
//! - **A file that does not read is refused**, never written over: not JSON, no list of operations, no dailies entry,
//!   an entry that does not hold or that repeats one of its keys.
//!
//! The controller reads the file at every tick, so a change holds from its next tick, without a restart.

use std::collections::BTreeSet;
use std::ops::Range;

use serde_json::Value;

use super::config::normalize;
use super::dailies_chat;
use super::words::format as words;

/// When the dailies' chat opens by itself: an hour of the machine's local time, the days (0 is Monday), and whether
/// the schedule is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailiesSchedule {
    pub hour: (u32, u32),
    pub days: BTreeSet<u32>,
    pub active: bool,
}

/// Why the schedule was not read, or not changed. Nothing was written in any case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingError {
    /// The file is not a configuration of the operations: the owner fixes it first.
    Unreadable(String),
    /// The configuration has no chat entry of the dailies.
    NoEntry(String),
    /// The dailies entry does not hold as it is, or repeats one of its keys: the owner fixes it by hand.
    Invalid { name: String, reason: String },
    /// The schedule asked does not hold: no day, or an hour past 23:59.
    Refused(String),
    /// The edit would change more than the schedule: the owner changes it by hand.
    Unsafe(String),
}

impl std::fmt::Display for SettingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SettingError::Unreadable(reason) => write!(
                f,
                "the configuration does not read, so it is not changed: {reason}"
            ),
            SettingError::NoEntry(name) => {
                write!(f, "the configuration has no chat entry `{name}`")
            }
            SettingError::Invalid { name, reason } => write!(
                f,
                "the entry `{name}` does not hold, so it is not changed: {reason}"
            ),
            SettingError::Refused(reason) => f.write_str(reason),
            SettingError::Unsafe(name) => write!(
                f,
                "the configuration writes the entry `{name}` in a way the app does not change: change it by hand"
            ),
        }
    }
}

impl std::error::Error for SettingError {}

/// The days as the configuration writes them: every day in the format's word, each run of days as a span (`lun-ven`,
/// or one that passes Sunday), runs apart joined by commas. `None` for no day, or a day past Sunday.
#[must_use]
pub fn days_text(days: &BTreeSet<u32>) -> Option<String> {
    let week = &words().days;
    if days.is_empty() || days.iter().any(|day| *day > 6) {
        return None;
    }
    if days.len() == 7 {
        return week.every.first().cloned();
    }
    let name = |day: u32| week.names.get(day as usize).cloned();
    // A day whose day before is off starts the week's walk, so no run is cut in two.
    let start = (0..7).find(|day| days.contains(day) && !days.contains(&((day + 6) % 7)))?;
    let mut pieces = Vec::new();
    let mut run: Vec<u32> = Vec::new();
    for day in (0..7).map(|step| (start + step) % 7) {
        if days.contains(&day) {
            run.push(day);
            continue;
        }
        if let (Some(first), Some(last)) = (run.first(), run.last()) {
            pieces.push((*first, *last));
        }
        run.clear();
    }
    if let (Some(first), Some(last)) = (run.first(), run.last()) {
        pieces.push((*first, *last));
    }
    let texts: Option<Vec<String>> = pieces
        .into_iter()
        .map(|(first, last)| {
            if first == last {
                name(first)
            } else {
                Some(format!("{}-{}", name(first)?, name(last)?))
            }
        })
        .collect();
    texts.map(|texts| texts.join(","))
}

/// The dailies' schedule of the configuration `text`.
///
/// # Errors
///
/// A configuration that does not read, without a dailies entry, or whose entry does not hold.
pub fn dailies_schedule(text: &str) -> Result<DailiesSchedule, SettingError> {
    let document: Value =
        serde_json::from_str(text).map_err(|error| SettingError::Unreadable(error.to_string()))?;
    read(&document).map(|(schedule, _)| schedule)
}

/// The schedule of the dailies entry of `document`, and the configuration's errors.
fn read(document: &Value) -> Result<(DailiesSchedule, Vec<String>), SettingError> {
    let w = words();
    let key = &w.config_keys.operations;
    if document
        .as_object()
        .and_then(|document| document.get(key))
        .and_then(Value::as_array)
        .is_none()
    {
        return Err(SettingError::Unreadable(format!(
            "the list `{key}` is missing"
        )));
    }
    let (operations, errors) = normalize(document);
    match dailies_chat(&operations) {
        Some(operation) => Ok((
            DailiesSchedule {
                hour: operation.hour,
                days: operation.days.clone(),
                active: operation.active,
            },
            errors,
        )),
        None => {
            let label = format!("operation {}: ", w.dailies);
            let reason = errors
                .iter()
                .find_map(|error| error.strip_prefix(&label))
                .map(str::to_owned);
            Err(match reason {
                Some(reason) => SettingError::Invalid {
                    name: w.dailies.clone(),
                    reason,
                },
                None => SettingError::NoEntry(w.dailies.clone()),
            })
        }
    }
}

/// A key of an object, and where it and its value lie in the text.
struct Member {
    name: String,
    key: Range<usize>,
    value: Range<usize>,
}

fn skip_blanks(bytes: &[u8], mut at: usize) -> usize {
    while bytes
        .get(at)
        .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'))
    {
        at += 1;
    }
    at
}

/// Where the JSON value that starts at `start` ends, as `serde_json` reads it.
fn value_end(text: &str, start: usize) -> Option<usize> {
    let mut stream =
        serde_json::Deserializer::from_str(text.get(start..)?).into_iter::<serde::de::IgnoredAny>();
    match stream.next() {
        Some(Ok(_)) => Some(start + stream.byte_offset()),
        _ => None,
    }
}

/// The members of the object that starts at `start`, in their order.
fn members(text: &str, start: usize) -> Option<Vec<Member>> {
    let bytes = text.as_bytes();
    if bytes.get(start) != Some(&b'{') {
        return None;
    }
    let mut at = skip_blanks(bytes, start + 1);
    let mut found = Vec::new();
    if bytes.get(at) == Some(&b'}') {
        return Some(found);
    }
    loop {
        if bytes.get(at) != Some(&b'"') {
            return None;
        }
        let key_end = value_end(text, at)?;
        let name: String = serde_json::from_str(&text[at..key_end]).ok()?;
        let colon = skip_blanks(bytes, key_end);
        if bytes.get(colon) != Some(&b':') {
            return None;
        }
        let value_start = skip_blanks(bytes, colon + 1);
        let value_end = value_end(text, value_start)?;
        found.push(Member {
            name,
            key: at..key_end,
            value: value_start..value_end,
        });
        at = skip_blanks(bytes, value_end);
        match bytes.get(at) {
            Some(b',') => at = skip_blanks(bytes, at + 1),
            Some(b'}') => return Some(found),
            _ => return None,
        }
    }
}

/// Where each value of the array that starts at `start` lies.
fn elements(text: &str, start: usize) -> Option<Vec<Range<usize>>> {
    let bytes = text.as_bytes();
    if bytes.get(start) != Some(&b'[') {
        return None;
    }
    let mut at = skip_blanks(bytes, start + 1);
    let mut found = Vec::new();
    if bytes.get(at) == Some(&b']') {
        return Some(found);
    }
    loop {
        let end = value_end(text, at)?;
        found.push(at..end);
        at = skip_blanks(bytes, end);
        match bytes.get(at) {
            Some(b',') => at = skip_blanks(bytes, at + 1),
            Some(b']') => return Some(found),
            _ => return None,
        }
    }
}

/// The dailies entry in `text`: its index in the list and its members, the first object of the list with the dailies'
/// name, which is the one the controller reads once the entry holds.
fn entry_in(text: &str) -> Option<(usize, Vec<Member>)> {
    let w = words();
    let top = members(text, skip_blanks(text.as_bytes(), 0))?;
    let lists: Vec<&Member> = top
        .iter()
        .filter(|member| member.name == w.config_keys.operations)
        .collect();
    let [list] = lists.as_slice() else {
        return None;
    };
    elements(text, list.value.start)?
        .into_iter()
        .enumerate()
        .find_map(|(index, element)| {
            let found = members(text, element.start)?;
            let named = found.iter().any(|member| {
                member.name == w.config_keys.name
                    && serde_json::from_str::<Value>(&text[member.value.clone()]).ok()
                        == Some(Value::String(w.dailies.clone()))
            });
            named.then_some((index, found))
        })
}

/// `text`, a configuration of the operations, with the dailies' schedule `schedule`. `None` when the file already
/// says it.
///
/// # Errors
///
/// A schedule that does not hold; a configuration that does not read, without a dailies entry, whose entry does not
/// hold or repeats a key; an edit that would change more than the schedule.
pub fn with_dailies_schedule(
    text: &str,
    schedule: &DailiesSchedule,
) -> Result<Option<String>, SettingError> {
    let w = words();
    let k = &w.config_keys;
    let (hour, minute) = schedule.hour;
    if hour > 23 || minute > 59 {
        return Err(SettingError::Refused(format!(
            "the hour is not valid: {hour:02}:{minute:02} (HH:MM, local time)"
        )));
    }
    let days = days_text(&schedule.days)
        .ok_or_else(|| SettingError::Refused("the days are not valid: none".to_owned()))?;
    let document: Value =
        serde_json::from_str(text).map_err(|error| SettingError::Unreadable(error.to_string()))?;
    let (current, _) = read(&document)?;
    if current == *schedule {
        return Ok(None);
    }
    let unsafe_edit = || SettingError::Unsafe(w.dailies.clone());
    let (index, found) = entry_in(text).ok_or_else(unsafe_edit)?;
    for key in [&k.name, &k.hour, &k.days, &k.active] {
        if found.iter().filter(|member| member.name == *key).count() > 1 {
            return Err(SettingError::Invalid {
                name: w.dailies.clone(),
                reason: format!("the key `{key}` repeats"),
            });
        }
    }
    // What changes: a value where it stands, or a key after the entry's last.
    let mut changes: Vec<(&str, Value)> = Vec::new();
    if current.hour != schedule.hour {
        changes.push((&k.hour, Value::String(format!("{hour:02}:{minute:02}"))));
    }
    if current.days != schedule.days {
        changes.push((&k.days, Value::String(days)));
    }
    if current.active != schedule.active {
        changes.push((&k.active, Value::Bool(schedule.active)));
    }
    let last = found.last().ok_or_else(unsafe_edit)?;
    let separator = match found.len() {
        0 | 1 => ", ".to_owned(),
        n => text[found[n - 2].value.end..found[n - 1].key.start].to_owned(),
    };
    let colon = &text[last.key.end..last.value.start];
    let mut replaced: Vec<(Range<usize>, String)> = Vec::new();
    let mut added = String::new();
    for (key, value) in &changes {
        let written = value.to_string();
        match found.iter().find(|member| member.name == *key) {
            Some(member) => replaced.push((member.value.clone(), written)),
            None => {
                let name = Value::String((*key).to_owned()).to_string();
                added.push_str(&format!("{separator}{name}{colon}{written}"));
            }
        }
    }
    if !added.is_empty() {
        replaced.push((last.value.end..last.value.end, added));
    }
    replaced.sort_by_key(|(range, _)| range.start);
    let mut edited = String::with_capacity(text.len() + 64);
    let mut at = 0;
    for (range, written) in &replaced {
        edited.push_str(&text[at..range.start]);
        edited.push_str(written);
        at = range.end;
    }
    edited.push_str(&text[at..]);
    // Read back: the old document with the changed keys only, and an entry that holds with the values asked.
    let mut expected = document;
    let object = expected
        .get_mut(&k.operations)
        .and_then(|list| list.get_mut(index))
        .and_then(Value::as_object_mut)
        .ok_or_else(unsafe_edit)?;
    for (key, value) in changes {
        object.insert(key.to_owned(), value);
    }
    let reread: Value = serde_json::from_str(&edited).map_err(|_| unsafe_edit())?;
    if reread != expected {
        return Err(unsafe_edit());
    }
    match read(&reread) {
        Ok((now, _)) if now == *schedule => Ok(Some(edited)),
        _ => Err(unsafe_edit()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_set_of_days_reads_back_as_written() {
        for mask in 1u32..128 {
            let days: BTreeSet<u32> = (0..7).filter(|day| mask & (1 << day) != 0).collect();
            let text = days_text(&days).unwrap();
            assert_eq!(super::super::parse_days(&text).unwrap(), days, "{text}");
        }
        assert_eq!(days_text(&BTreeSet::new()), None);
        assert_eq!(days_text(&BTreeSet::from([7])), None);
    }

    #[test]
    fn a_value_followed_by_a_comma_ends_where_it_ends() {
        let text = r#"{"a": 12, "b": true, "c": "x,y", "d": [1, {"e": null}]}"#;
        let found = members(text, 0).unwrap();
        let values: Vec<&str> = found
            .iter()
            .map(|member| &text[member.value.clone()])
            .collect();
        assert_eq!(values, ["12", "true", "\"x,y\"", "[1, {\"e\": null}]"]);
        assert_eq!(members("{}", 0).map(|found| found.len()), Some(0));
        assert!(members("{\"a\" 1}", 0).is_none());
    }
}

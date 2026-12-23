//! What the app reads of a session it started with no interface (#478): the lines of its log, the agent's stream, and
//! of its transcript, as entries of a kind and a text, a page at a time. The text is the agent's own, as it wrote it:
//! the caller normalizes it before it shows it (threat model T19), and labels it as an agent's.
//!
//! claude writes the same objects in its stream and in its transcript: a line of a `type` (`system`, `user`,
//! `assistant`, `result`) whose `message.content` is a text or a list of blocks (`text`, `tool_use`, `tool_result`).
//! codex's stream (`exec --json`) is a line per event, with the `item` it completed. A line that is not one of these is
//! skipped: the stream also holds lines that are not JSON, such as a warning printed before the first event.

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use serde_json::Value;

use crate::ServiceId;

/// What an entry is, for the label the view gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// What the agent was asked: the prompt, or the owner's message.
    Prompt,
    /// The agent's own words.
    Agent,
    /// A tool the agent called, with what it called it on.
    Tool,
    /// The agent's last answer, when the session ended.
    Result,
    /// A line of the session itself: its start, its end.
    Note,
}

impl EntryKind {
    pub fn id(self) -> &'static str {
        match self {
            EntryKind::Prompt => "prompt",
            EntryKind::Agent => "agent",
            EntryKind::Tool => "tool",
            EntryKind::Result => "result",
            EntryKind::Note => "note",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: EntryKind,
    pub text: String,
}

/// A page of entries, and where the next one starts.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Page {
    pub entries: Vec<Entry>,
    /// The line the next page starts at: the cursor to give back.
    pub next: u64,
    /// More complete lines were there after this page.
    pub more: bool,
}

/// At most this many characters of a tool's input are shown.
const TOOL_CHARS: usize = 200;

/// Lines of `path` from line `from`, at most `lines` of them, as entries of `service`. A line still being written, the
/// last one without its line break, waits for the next read. A file that is not there yet reads as an empty page.
pub fn read_page(service: ServiceId, path: &Path, from: u64, lines: usize) -> Page {
    let Ok(file) = File::open(path) else {
        return Page {
            next: from,
            ..Page::default()
        };
    };
    let mut reader = BufReader::new(file);
    let mut page = Page {
        next: from,
        ..Page::default()
    };
    let mut index = 0u64;
    let mut read = 0usize;
    let mut buffer = Vec::new();
    loop {
        buffer.clear();
        match reader.read_until(b'\n', &mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        if buffer.last() != Some(&b'\n') {
            break;
        }
        if index < from {
            index += 1;
            continue;
        }
        if read == lines {
            page.more = true;
            break;
        }
        let line = String::from_utf8_lossy(&buffer);
        page.entries.extend(entries_of(service, line.trim_end()));
        index += 1;
        read += 1;
        page.next = index;
    }
    page
}

/// The entries one line says: none, one, or one for each block of a message.
pub fn entries_of(service: ServiceId, line: &str) -> Vec<Entry> {
    let Ok(Value::Object(event)) = serde_json::from_str::<Value>(line) else {
        return Vec::new();
    };
    match service {
        ServiceId::Claude => claude(&event),
        ServiceId::Codex => codex(&event),
    }
}

fn entry(kind: EntryKind, text: impl Into<String>) -> Option<Entry> {
    let text = text.into();
    (!text.trim().is_empty()).then_some(Entry { kind, text })
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

/// A tool and the part of its input that says what it works on: the command, the file, the pattern.
fn tool(name: &str, input: Option<&Value>) -> String {
    let what = input
        .and_then(|input| {
            [
                "command",
                "file_path",
                "path",
                "pattern",
                "url",
                "description",
            ]
            .iter()
            .find_map(|key| text(input, key))
        })
        .unwrap_or_default();
    let what: String = what.chars().take(TOOL_CHARS).collect();
    if what.is_empty() {
        name.to_owned()
    } else {
        format!("{name}: {what}")
    }
}

fn claude(event: &serde_json::Map<String, Value>) -> Vec<Entry> {
    let kind = event
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let message = event.get("message");
    let content = message.and_then(|message| message.get("content"));
    match kind {
        "system" => text(&Value::Object(event.clone()), "subtype")
            .and_then(|subtype| entry(EntryKind::Note, subtype))
            .into_iter()
            .collect(),
        "result" => {
            let event = Value::Object(event.clone());
            text(&event, "result")
                .or_else(|| text(&event, "subtype"))
                .and_then(|said| entry(EntryKind::Result, said))
                .into_iter()
                .collect()
        }
        "user" | "assistant" => {
            let speaker = if kind == "user" {
                EntryKind::Prompt
            } else {
                EntryKind::Agent
            };
            match content {
                Some(Value::String(said)) => entry(speaker, said.as_str()).into_iter().collect(),
                Some(Value::Array(blocks)) => blocks
                    .iter()
                    .filter_map(|block| match text(block, "type") {
                        Some("text") => text(block, "text").and_then(|said| entry(speaker, said)),
                        Some("tool_use") => entry(
                            EntryKind::Tool,
                            tool(text(block, "name").unwrap_or("tool"), block.get("input")),
                        ),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            }
        }
        _ => Vec::new(),
    }
}

fn codex(event: &serde_json::Map<String, Value>) -> Vec<Entry> {
    let kind = event
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match kind {
        "thread.started" | "turn.completed" | "turn.failed" => {
            entry(EntryKind::Note, kind).into_iter().collect()
        }
        "item.completed" => {
            let Some(item) = event.get("item") else {
                return Vec::new();
            };
            match text(item, "type") {
                Some("agent_message") => text(item, "text")
                    .and_then(|said| entry(EntryKind::Agent, said))
                    .into_iter()
                    .collect(),
                Some("command_execution") => entry(
                    EntryKind::Tool,
                    tool("command", Some(item)).replacen("command: ", "", 1),
                )
                .into_iter()
                .collect(),
                _ => Vec::new(),
            }
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_s_lines_read_as_entries() {
        let lines = [
            r#"{"type":"system","subtype":"init","session_id":"s"}"#,
            r#"{"type":"user","message":{"role":"user","content":"work on #9"}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"I read the spec."},{"type":"tool_use","name":"Bash","input":{"command":"git status"}}]}}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"clean"}]}}"#,
            r#"{"type":"result","subtype":"success","result":"Done."}"#,
            "not json at all",
            r#"{"type":"summary","summary":"x"}"#,
        ];
        let entries: Vec<Entry> = lines
            .iter()
            .flat_map(|line| entries_of(ServiceId::Claude, line))
            .collect();
        let shown: Vec<(&str, &str)> = entries
            .iter()
            .map(|entry| (entry.kind.id(), entry.text.as_str()))
            .collect();
        assert_eq!(
            shown,
            [
                ("note", "init"),
                ("prompt", "work on #9"),
                ("agent", "I read the spec."),
                ("tool", "Bash: git status"),
                ("result", "Done."),
            ]
        );
    }

    #[test]
    fn codex_s_events_read_as_entries() {
        let lines = [
            r#"{"type":"thread.started","thread_id":"t"}"#,
            r#"{"type":"item.completed","item":{"type":"reasoning","text":"hidden"}}"#,
            r#"{"type":"item.completed","item":{"type":"command_execution","command":"ls"}}"#,
            r#"{"type":"item.completed","item":{"type":"agent_message","text":"Here it is."}}"#,
        ];
        let shown: Vec<(&str, String)> = lines
            .iter()
            .flat_map(|line| entries_of(ServiceId::Codex, line))
            .map(|entry| (entry.kind.id(), entry.text))
            .collect();
        assert_eq!(
            shown,
            [
                ("note", "thread.started".to_owned()),
                ("tool", "ls".to_owned()),
                ("agent", "Here it is.".to_owned()),
            ]
        );
    }

    #[test]
    fn a_page_stops_at_its_size_and_at_a_line_still_written() {
        // A scratch file, thrown away: the temporary folder is fine for it, as for suspension.rs's test.
        let dir = std::env::temp_dir().join(format!("regia-watch-page-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("1.log");
        let line = r#"{"type":"assistant","message":{"content":"one"}}"#;
        std::fs::write(
            &path,
            format!("{line}\n{line}\n{line}\n{{\"type\":\"assist"),
        )
        .unwrap();
        let first = read_page(ServiceId::Claude, &path, 0, 2);
        assert_eq!((first.entries.len(), first.next, first.more), (2, 2, true));
        let rest = read_page(ServiceId::Claude, &path, first.next, 2);
        assert_eq!((rest.entries.len(), rest.next, rest.more), (1, 3, false));
        let missing = read_page(ServiceId::Claude, &dir.join("none.log"), 4, 2);
        assert_eq!((missing.entries.len(), missing.next), (0, 4));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

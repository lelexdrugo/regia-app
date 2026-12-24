//! The user's answer to the usage probes, written in the agents' settings (`agents.toml`, the key `probes`; the owner's
//! decision on #396) as `crate::agents` writes the principal: the line that sets the key rewritten, or a line added at
//! the top of the file, and every other byte kept, comments and order included. A file that does not read is refused,
//! never written over, and the new text is read back before it replaces the old one: it must be the old file with only
//! the answer changed. Nothing here opens a credentials file.

use std::path::Path;

use regia_agents::{Policy, ProbeConsent, SETTINGS_FILE, Settings as AgentSettings};

use super::write_atomically;

/// The key of the answer in the settings.
const KEY: &str = "probes";

/// The answer as the settings spell it.
fn spelled(consent: ProbeConsent) -> &'static str {
    match consent {
        ProbeConsent::Granted => "granted",
        ProbeConsent::Refused => "refused",
    }
}

/// Whether `line` sets the top-level key [`KEY`]: the key bare or quoted, then `=`.
fn sets_key(line: &str) -> bool {
    let line = line.trim_start();
    [KEY.to_owned(), format!("\"{KEY}\""), format!("'{KEY}'")]
        .iter()
        .any(|key| {
            line.strip_prefix(key.as_str())
                .is_some_and(|rest| rest.trim_start().starts_with('='))
        })
}

/// What follows a quoted value on its line, a comment for instance: kept when the value is one plain string.
fn after_value(line: &str) -> &str {
    let Some((_, value)) = line.split_once('=') else {
        return "";
    };
    let value = value.trim_start();
    let Some(quote) = value.chars().next().filter(|c| *c == '"' || *c == '\'') else {
        return "";
    };
    let body = &value[1..];
    let mut escaped = false;
    for (at, c) in body.char_indices() {
        if quote == '"' && c == '\\' && !escaped {
            escaped = true;
            continue;
        }
        if c == quote && !escaped {
            return &body[at + 1..];
        }
        escaped = false;
    }
    ""
}

/// `text`, the content of `agents.toml`, with the answer `consent`; `None` when the file already says it.
///
/// # Errors
///
/// A file that does not read as the settings, or an edit that would change more than the answer.
pub(super) fn with_probes(text: &str, consent: ProbeConsent) -> Result<Option<String>, String> {
    let unreadable =
        |error: String| format!("{SETTINGS_FILE} does not read, so it is not changed: {error}");
    let settings = AgentSettings::parse(text).map_err(|error| unreadable(error.to_string()))?;
    let mut table: toml::Table = text
        .parse()
        .map_err(|error: toml::de::Error| unreadable(error.message().to_owned()))?;
    if settings.probes == Some(consent) {
        return Ok(None);
    }
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let line = format!("{KEY} = \"{}\"", spelled(consent));
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let top = lines
        .iter()
        .position(|line| line.trim_start().starts_with('['))
        .unwrap_or(lines.len());
    let edited = match lines[..top].iter().position(|line| sets_key(line)) {
        Some(at) => {
            let old = lines[at];
            let content = old.trim_end_matches(['\r', '\n']);
            let ending = &old[content.len()..];
            let indent = &content[..content.len() - content.trim_start().len()];
            let rest = after_value(content);
            format!(
                "{}{indent}{line}{rest}{ending}{}",
                lines[..at].concat(),
                lines[at + 1..].concat()
            )
        }
        None => format!("{line}{newline}{text}"),
    };
    // The edit is read back: the old file with the one key changed, or it is not written.
    table.insert(
        KEY.to_owned(),
        toml::Value::String(spelled(consent).to_owned()),
    );
    let unsafe_edit = || {
        format!(
            "{SETTINGS_FILE} writes `{KEY}` in a way the app does not change: change it by hand"
        )
    };
    let read: toml::Table = edited.parse().map_err(|_| unsafe_edit())?;
    if read != table {
        return Err(unsafe_edit());
    }
    let changed = AgentSettings::parse(&edited).map_err(|error| unreadable(error.to_string()))?;
    Policy::new(changed).map_err(|error| error.to_string())?;
    Ok(Some(edited))
}

/// The answer `consent` in the settings of `dir`, through a new file beside the old one; whether the file changed.
///
/// # Errors
///
/// As [`with_probes`], and a file that cannot be read or written.
pub(super) fn set_probes(dir: &Path, consent: ProbeConsent) -> Result<bool, String> {
    let path = dir.join(SETTINGS_FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    let Some(edited) = with_probes(&text, consent)? else {
        return Ok(false);
    };
    write_atomically(&path, &edited).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "# my agents\nprincipal = \"codex\" # mine\nprobes = \"refused\"   # for now\n\n[roles.code]\neffort = \"high\"\n";

    #[test]
    fn the_answer_s_line_changes_and_nothing_else() {
        let edited = with_probes(FILE, ProbeConsent::Granted).unwrap().unwrap();
        assert_eq!(edited, FILE.replace("\"refused\"", "\"granted\""));
        assert_eq!(with_probes(&edited, ProbeConsent::Granted).unwrap(), None);
    }

    #[test]
    fn without_the_key_a_line_comes_first_and_the_line_endings_stay() {
        let windows = "principal = \"claude\"\r\n[roles.code]\r\neffort = \"high\"\r\n";
        let edited = with_probes(windows, ProbeConsent::Refused)
            .unwrap()
            .unwrap();
        assert_eq!(edited, format!("probes = \"refused\"\r\n{windows}"));
        assert_eq!(
            with_probes("", ProbeConsent::Granted).unwrap().unwrap(),
            "probes = \"granted\"\n"
        );
        // A key of a table is not the answer: the edit would not read back as the old file with the answer.
        assert!(with_probes("[roles.code]\nprobes = \"x\"\n", ProbeConsent::Granted).is_err());
    }

    #[test]
    fn a_file_that_does_not_read_is_never_written_over() {
        for text in ["probes = [", "colour = \"red\"\n", "probes = \"maybe\"\n"] {
            assert!(
                with_probes(text, ProbeConsent::Granted).is_err(),
                "{text:?}"
            );
        }
    }
}

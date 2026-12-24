//! The agents' settings of the configuration folder, `agents.toml` (ADR 0001 §6): read as every command reads them,
//! and the principal changed from the app's settings.
//!
//! - **The reading** is the CLI's `Settings::load`, moved here so the CLI and the app read the file through one function:
//!   the configuration folder's file, or the defaults where there is no folder.
//! - **The change** writes the key `principal` and keeps every other byte of the file: the user writes this file, so its
//!   comments, its order and its other keys stay as they are. A file that does not read is refused, never written over;
//!   a change the policy refuses (a principal that is not among the enabled services) writes nothing. The new text is
//!   read back before it replaces the old one: it must be the old file with only the principal changed.
//! - **What the change does** ([`Jobs`]) is the policy's own answer, `agents show` for the roles the settings screen
//!   names, before and after: no rule of its own.

use std::path::Path;

use regia_agents::{Policy, Role, SETTINGS_FILE, ServiceId, Settings as AgentSettings};
use regia_identity::config_dir;

/// The agents' settings as every command reads them: the configuration folder's, or the defaults without one.
///
/// # Errors
///
/// A settings file that does not read.
pub fn agent_settings() -> Result<AgentSettings, String> {
    match config_dir() {
        Some(dir) => AgentSettings::load(&dir).map_err(|error| error.to_string()),
        None => Ok(AgentSettings::default()),
    }
}

/// Why the principal was not changed. Nothing was written in any case.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PrincipalError {
    /// The file does not read as the settings: the user fixes it first, and the app never writes over it.
    #[error("{SETTINGS_FILE} does not read, so it is not changed: {0}")]
    Unreadable(String),
    /// The policy refuses the settings with this principal.
    #[error("{0}")]
    Refused(String),
    /// The edit would change more than the principal, as a key written in a way this edit does not know: change it
    /// by hand.
    #[error(
        "{SETTINGS_FILE} writes `principal` in a way the app does not change: change it by hand"
    )]
    Unsafe,
    #[error("{0}")]
    Write(String),
    /// No configuration folder on this system.
    #[error("this system has no configuration folder")]
    NoFolder,
}

/// Who does what under some settings, as `agents show` answers for each role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jobs {
    /// The principal: the service the orchestrator starts.
    pub principal: ServiceId,
    /// The services the settings enable, in their order.
    pub enabled: Vec<ServiceId>,
    /// `replanning`: the orchestrator's steps.
    pub orchestrator: ServiceId,
    /// `writing` and `code`.
    pub writing: ServiceId,
    pub code: ServiceId,
    /// `adversarial_review`: another service than the writer's when there is one.
    pub review: ServiceId,
    /// With one service the review runs on the same, in a clean context.
    pub review_degraded: bool,
    /// Where the review goes past its deadline: the only role with a fallback in the product's defaults.
    pub review_fallback: Option<ServiceId>,
    pub review_deadline_minutes: Option<u32>,
}

/// What `settings` give each role the settings screen names.
///
/// # Errors
///
/// Settings the policy refuses.
pub fn jobs(settings: &AgentSettings) -> Result<Jobs, String> {
    let policy = Policy::new(settings.clone()).map_err(|error| error.to_string())?;
    let review = policy.assign(Role::AdversarialReview, None);
    Ok(Jobs {
        principal: policy.principal(),
        enabled: policy.enabled().to_vec(),
        orchestrator: policy.assign(Role::Replanning, None).service,
        writing: policy.assign(Role::Writing, None).service,
        code: policy.assign(Role::Code, None).service,
        review: review.service,
        review_degraded: review.clean_context,
        review_fallback: review.fallback.as_ref().map(|fallback| fallback.service),
        review_deadline_minutes: review.deadline_minutes,
    })
}

/// What `settings` would give each role with `principal` in place of theirs.
///
/// # Errors
///
/// Settings the policy refuses with that principal.
pub fn jobs_with(settings: &AgentSettings, principal: ServiceId) -> Result<Jobs, String> {
    let mut changed = settings.clone();
    changed.principal = Some(principal);
    jobs(&changed)
}

/// The services a principal may be, under `settings`: the enabled ones, as the policy reads them.
#[must_use]
pub fn candidates(settings: &AgentSettings) -> Vec<ServiceId> {
    let mut enabled = settings
        .services
        .clone()
        .unwrap_or_else(|| ServiceId::ALL.to_vec());
    enabled.sort();
    enabled.dedup();
    enabled
}

/// Whether `line` sets the top-level key `key`: the key bare or quoted, then `=`.
fn sets_key(line: &str, key: &str) -> bool {
    let line = line.trim_start();
    [key.to_owned(), format!("\"{key}\""), format!("'{key}'")]
        .iter()
        .any(|spelling| {
            line.strip_prefix(spelling.as_str())
                .is_some_and(|rest| rest.trim_start().starts_with('='))
        })
}

/// A table's header: `[table]` or `[[array]]`, after any blanks.
fn is_header(line: &str) -> bool {
    line.trim_start().starts_with('[')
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

/// `text`, the content of `agents.toml`, with the top-level key `key` set to the string `value`: the line that sets it
/// rewritten in place, its indent, line ending and trailing comment kept, or a line added at the top of the file; every
/// other byte is kept. The caller reads the edit back before it writes it. The one copy of this edit, for the principal
/// here and for the answer to the usage probes in `setup::consent`.
pub(crate) fn with_top_key(text: &str, key: &str, value: &str) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let line = format!("{key} = \"{value}\"");
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let top = lines
        .iter()
        .position(|line| is_header(line))
        .unwrap_or(lines.len());
    match lines[..top].iter().position(|line| sets_key(line, key)) {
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
    }
}

/// `text`, the content of `agents.toml`, with the principal `service`: the line that sets it rewritten, or a line
/// added at the top of the file. `None` when the file already says it.
///
/// # Errors
///
/// A file that does not read as the settings, an edit that would change more than the principal, or settings the
/// policy refuses with this principal.
pub fn with_principal(text: &str, service: ServiceId) -> Result<Option<String>, PrincipalError> {
    let settings = AgentSettings::parse(text)
        .map_err(|error| PrincipalError::Unreadable(error.to_string()))?;
    let mut table: toml::Table = text
        .parse()
        .map_err(|error: toml::de::Error| PrincipalError::Unreadable(error.message().to_owned()))?;
    if settings.principal == Some(service) {
        return Ok(None);
    }
    let edited = with_top_key(text, "principal", service.id());
    // The edit is read back: the old file with the one key changed, or it is not written.
    table.insert(
        "principal".to_owned(),
        toml::Value::String(service.id().to_owned()),
    );
    let read: toml::Table = edited.parse().map_err(|_| PrincipalError::Unsafe)?;
    if read != table {
        return Err(PrincipalError::Unsafe);
    }
    let changed = AgentSettings::parse(&edited)
        .map_err(|error| PrincipalError::Unreadable(error.to_string()))?;
    Policy::new(changed).map_err(|error| PrincipalError::Refused(error.to_string()))?;
    Ok(Some(edited))
}

/// The principal `service` in the settings of `dir`, through a new file beside the old one: a reader finds the old
/// file or the new one. Answers the settings as they are now, and whether the file changed.
///
/// # Errors
///
/// As [`with_principal`], and a file that cannot be read or written.
pub fn set_principal_in(
    dir: &Path,
    service: ServiceId,
) -> Result<(AgentSettings, bool), PrincipalError> {
    let path = dir.join(SETTINGS_FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            return Err(PrincipalError::Unreadable(format!(
                "{}: {error}",
                path.display()
            )));
        }
    };
    let Some(edited) = with_principal(&text, service)? else {
        let settings = AgentSettings::parse(&text)
            .map_err(|error| PrincipalError::Unreadable(error.to_string()))?;
        return Ok((settings, false));
    };
    std::fs::create_dir_all(dir)
        .map_err(|error| PrincipalError::Write(format!("{}: {error}", dir.display())))?;
    crate::idea::replace(&path, &edited)
        .map_err(|error| PrincipalError::Write(format!("{}: {error}", path.display())))?;
    let settings =
        AgentSettings::load(dir).map_err(|error| PrincipalError::Unreadable(error.to_string()))?;
    Ok((settings, true))
}

/// The principal `service` in the settings of this machine's configuration folder.
///
/// # Errors
///
/// As [`set_principal_in`], and a system with no configuration folder.
pub fn set_principal(service: ServiceId) -> Result<(AgentSettings, bool), PrincipalError> {
    let dir = config_dir().ok_or(PrincipalError::NoFolder)?;
    set_principal_in(&dir, service)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "# my agents\nprobes = \"granted\" # yes\nprincipal = \"claude\"   # the default, for now\n\n[roles.code]\neffort = \"high\"\n";

    #[test]
    fn the_principal_s_line_changes_and_nothing_else() {
        let edited = with_principal(FILE, ServiceId::Codex).unwrap().unwrap();
        assert_eq!(
            edited,
            "# my agents\nprobes = \"granted\" # yes\nprincipal = \"codex\"   # the default, for now\n\n[roles.code]\neffort = \"high\"\n"
        );
        assert_eq!(with_principal(&edited, ServiceId::Codex).unwrap(), None);
    }

    #[test]
    fn without_the_key_a_line_comes_first_and_the_line_endings_stay() {
        let windows = "probes = \"granted\"\r\n[roles.code]\r\neffort = \"high\"\r\n";
        let edited = with_principal(windows, ServiceId::Codex).unwrap().unwrap();
        assert_eq!(edited, format!("principal = \"codex\"\r\n{windows}"));
        assert_eq!(
            with_principal("", ServiceId::Codex).unwrap().unwrap(),
            "principal = \"codex\"\n"
        );
        // A key of a table is not the principal.
        let nested = "[roles.code]\nprincipal = \"x\"\n";
        assert!(with_principal(nested, ServiceId::Codex).is_err());
    }

    #[test]
    fn a_file_that_does_not_read_or_a_refused_principal_writes_nothing() {
        assert!(matches!(
            with_principal("principal = [", ServiceId::Codex),
            Err(PrincipalError::Unreadable(_))
        ));
        assert!(matches!(
            with_principal("colour = \"red\"\n", ServiceId::Codex),
            Err(PrincipalError::Unreadable(_))
        ));
        assert!(matches!(
            with_principal("services = [\"claude\"]\n", ServiceId::Codex),
            Err(PrincipalError::Refused(_))
        ));
    }

    #[test]
    fn the_jobs_follow_the_principal() {
        let both = AgentSettings::default();
        let now = jobs(&both).unwrap();
        assert_eq!(
            (now.orchestrator, now.review, now.review_fallback),
            (ServiceId::Claude, ServiceId::Codex, Some(ServiceId::Claude))
        );
        let after = jobs_with(&both, ServiceId::Codex).unwrap();
        assert_eq!(
            (
                after.orchestrator,
                after.writing,
                after.review,
                after.review_fallback
            ),
            (
                ServiceId::Codex,
                ServiceId::Codex,
                ServiceId::Claude,
                Some(ServiceId::Codex)
            )
        );
        let one = AgentSettings::parse("services = [\"claude\"]\n").unwrap();
        assert!(jobs(&one).unwrap().review_degraded);
        assert_eq!(candidates(&one), vec![ServiceId::Claude]);
        assert!(jobs_with(&one, ServiceId::Codex).is_err());
    }
}

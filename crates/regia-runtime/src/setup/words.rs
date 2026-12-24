//! The words of the plan (#483): an item's detail, why the skill cannot be rendered, why a write failed, in the
//! catalog's words, in Italian the prototype's. They were the CLI's (`regia-cli/src/init.rs`); the CLI and the app's
//! guided setup now say them with the same functions, and what `regia init` prints does not change.

use regia_core::init::{
    Detail, GhSaid, RenderError, SkillCopy, SkillHint, WriteFailure, skill_homes,
};
use regia_core::pystr;
use regia_i18n::Catalog;
use regia_identity::{BIN_NAME, prototype_env_var};

/// An item's detail in the catalog's words.
#[must_use]
pub fn item_detail(detail: &Detail, catalog: &Catalog) -> String {
    let message = |id: &str| catalog.message(id);
    let with = |id: &str, name: &str, value: &str| catalog.message_with(id, name, value);
    let said = |said: &GhSaid| match said {
        GhSaid::Text(text) => text.clone(),
        GhSaid::Exit(code) => with("init-gh-exit", "code", &code.to_string()),
    };
    let options = |count: usize| with("init-field-options", "count", &count.to_string());
    let extra = |names: &[String]| {
        if names.is_empty() {
            String::new()
        } else {
            with("init-status-options-extra", "names", &names.join(", "))
        }
    };
    let signed_in = |login: &str| with("init-gh-signed-in-as", "login", login);
    match detail {
        Detail::GhSignedOut { said: told, scopes } => {
            // On one line: what gh said may have line breaks.
            let told: Vec<String> = said(told)
                .split(pystr::is_space)
                .filter(|word| !word.is_empty())
                .map(str::to_owned)
                .collect();
            format!(
                "{}{}",
                with("init-gh-signed-out", "said", &told.join(" ")),
                with("init-gh-sign-in", "scopes", &scopes.join(","))
            )
        }
        Detail::GhUnreadable { error } => with("init-gh-unreadable", "error", error),
        Detail::GhScopesHidden { login } => {
            format!("{}{}", signed_in(login), message("init-gh-scopes-hidden"))
        }
        Detail::GhScopesMissing {
            login,
            missing,
            scopes,
            add,
        } => {
            let or = format!(" {} ", message("init-gh-scope-or"));
            let missing: Vec<String> = missing
                .iter()
                .map(|alternatives| alternatives.join(&or))
                .collect();
            format!(
                "{}{}{}{}",
                signed_in(login),
                with("init-gh-scope-missing", "scopes", &missing.join(", ")),
                with("init-gh-scopes-seen", "scopes", &scopes.join(", ")),
                with("init-gh-refresh", "scopes", &add.join(","))
            )
        }
        Detail::GhSignedIn { login, scopes } => format!(
            "{}{}",
            signed_in(login),
            with("init-gh-scopes", "scopes", &scopes.join(", "))
        ),
        Detail::UncheckedSignedOut => message("init-unchecked-signed-out"),
        Detail::RepoMissing { repo } => with("init-repo-missing", "repo", repo),
        Detail::RepoFailed { repo, said: told } => format!("{repo}: {}", said(told)),
        Detail::RepoPublic { repo } => with("init-repo-public", "repo", repo),
        Detail::RepoPrivate { repo } => with("init-repo-private", "repo", repo),
        Detail::ProjectFailed {
            title,
            owner,
            said: told,
        } => {
            format!(
                "{}{}: {}",
                with("init-project-named", "title", title),
                with("init-of-owner", "owner", owner),
                said(told)
            )
        }
        Detail::UncheckedProjectUnread => message("init-unchecked-project-unread"),
        Detail::ProjectMissing { title, owner } => {
            format!(
                "{}{}{}",
                with("init-project-none", "title", title),
                with("init-of-owner", "owner", owner),
                message("init-would-create")
            )
        }
        Detail::OwnerUnknown { owner } => format!(
            "{}{}",
            with("init-owner-unknown", "owner", owner),
            message("init-would-create")
        ),
        Detail::StatusNeedsProject => message("init-status-needs-project"),
        Detail::ProjectFieldWithFirstProject { field } => {
            with("init-project-field-born", "field", field)
        }
        Detail::ProjectsAmbiguous { title, numbers } => {
            let numbers: Vec<String> = numbers.iter().map(|number| format!("#{number}")).collect();
            format!(
                "{} ({}){}",
                with("init-projects-titled", "title", title),
                numbers.join(", "),
                message("init-projects-rename")
            )
        }
        Detail::UncheckedAmbiguous => message("init-unchecked-ambiguous"),
        Detail::ProjectFound { number, id, url } => format!("#{number} {id} {url}"),
        Detail::StatusFieldMissing => message("init-status-field-missing"),
        Detail::StatusFieldKind { kind } => with("init-status-field-kind", "kind", kind),
        Detail::StatusOptionsMissing {
            missing,
            found,
            extra: beyond,
        } => format!(
            "{}{}{}",
            with("init-status-options-missing", "names", &missing.join(", ")),
            with("init-status-options-found", "names", &found.join(", ")),
            extra(beyond)
        ),
        Detail::StatusPresent {
            field_id,
            options: count,
            extra: beyond,
        } => format!("{field_id}, {}{}", options(*count), extra(beyond)),
        Detail::ProjectFieldKind { field, kind } => format!(
            "{}{}",
            with("init-field-named", "field", field),
            with("init-field-kind", "kind", kind)
        ),
        Detail::ProjectFieldPresent {
            field_id,
            options: count,
        } => format!("{field_id}, {}", options(*count)),
        Detail::ProjectFieldToCreate { field, projects } => format!(
            "{}{}: {}",
            with("init-project-field-missing", "field", field),
            with(
                "init-would-create-with",
                "options",
                &options(projects.len())
            ),
            projects.join(", ")
        ),
        Detail::UncheckedRepoUnread => message("init-unchecked-repo-unread"),
        Detail::LabelNeedsRepo => message("init-label-needs-repo"),
        Detail::LabelsFailed { repo, said: told } => {
            format!("{}: {}", with("init-labels-of", "repo", repo), said(told))
        }
        Detail::LabelPresent { description } => description.clone(),
        Detail::LabelMissing { description, color } => {
            format!("{description}{}", with("init-label-color", "color", color))
        }
        Detail::NoHome => message("init-no-home"),
        Detail::SkillCopiesSame => message("init-skill-copies-same"),
        Detail::SkillCopies {
            name,
            claude,
            agents,
            hint,
        } => {
            let copies: Vec<String> = skill_homes()
                .into_iter()
                .zip([claude, agents])
                .map(|(agent, copy)| {
                    format!("~/.{agent}/skills/{name}: {}", message(copy_id(*copy)))
                })
                .collect();
            let hint = match hint {
                SkillHint::Install => with(
                    "init-skill-install",
                    "command",
                    &format!("{BIN_NAME} init apply"),
                ),
                SkillHint::Keep => message("init-skill-keep"),
                SkillHint::Unrenderable(error) => format!(". {}", render_error(error, catalog)),
            };
            format!("{}{hint}", copies.join(", "))
        }
        Detail::SkillUnrenderable { error } => render_error(error, catalog),
        Detail::ProjectViews => message("init-project-views"),
    }
}

fn copy_id(copy: SkillCopy) -> &'static str {
    match copy {
        SkillCopy::Missing => "init-copy-missing",
        SkillCopy::Same => "init-copy-same",
        SkillCopy::Older => "init-copy-older",
        SkillCopy::OtherValues => "init-copy-other-values",
        SkillCopy::Changed => "init-copy-changed",
        SkillCopy::Foreign => "init-copy-foreign",
    }
}

/// Why the writes stopped, in the catalog's words; what `gh` or GitHub said as it said it.
#[must_use]
pub fn write_failure(failure: &WriteFailure, catalog: &Catalog) -> String {
    match failure {
        WriteFailure::Gh(GhSaid::Text(text)) => text.clone(),
        WriteFailure::Gh(GhSaid::Exit(code)) => {
            catalog.message_with("init-gh-exit", "code", &code.to_string())
        }
        WriteFailure::Unavailable(cause) | WriteFailure::Unreadable(cause) => cause.clone(),
        WriteFailure::NoNodeId { repo } => {
            catalog.message_with("init-apply-no-node-id", "repo", repo)
        }
        WriteFailure::NoProject => catalog.message("init-apply-no-project"),
        WriteFailure::StatusFieldKind { kind } => {
            catalog.message_with("init-status-field-kind", "kind", kind)
        }
        WriteFailure::Skill { error, .. } => error.clone(),
    }
}

/// Why the skill cannot be rendered, in the catalog's words, with what gives the missing value.
#[must_use]
pub fn render_error(error: &RenderError, catalog: &Catalog) -> String {
    let braces = |name: &str| format!("{{{{{name}}}}}");
    let why = match error {
        RenderError::Unknown { file, name } => format!(
            "{file}: {}",
            catalog.message_with("init-skill-unknown", "name", &braces(name))
        ),
        RenderError::NoValue { file, name } => {
            let give = match name.as_str() {
                "DESK_PROJECT" => catalog.message("init-skill-give-desk"),
                "TRACKER_REPO" => catalog.message("init-skill-give-owner"),
                "REGIA_HOME" => {
                    catalog.message_with("init-skill-give-var", "var", &prototype_env_var("HOME"))
                }
                _ => String::new(),
            };
            format!(
                "{file}: {}{give}",
                catalog.message_with("init-skill-no-value", "name", &braces(name))
            )
        }
        RenderError::Malformed { file } => {
            format!("{file}: {}", catalog.message("init-skill-malformed"))
        }
    };
    catalog.message_with("init-skill-unrenderable", "error", &why)
}

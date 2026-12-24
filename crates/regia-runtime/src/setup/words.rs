//! The words of the plan (#483): an item's detail, why the skill cannot be rendered, why a write failed, in the
//! catalog's words, in Italian the prototype's. They were the CLI's (`regia-cli/src/init.rs`); the CLI and the app's
//! guided setup now say them with the same functions, and what `regia init` prints does not change.
//!
//! The app has words of its own (#944) where the command line's do not fit a window: a name to show for each item
//! ([`item_name`]), whose id stays the format's, and the details that name a command, an option or a document of the
//! command line ([`app_detail`]).

use regia_core::base_labels;
use regia_core::init::{
    Detail, GhSaid, RenderError, Scope, SkillCopy, SkillHint, WriteFailure, skill_homes,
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
            let hint = match hint {
                SkillHint::Install => with(
                    "init-skill-install",
                    "command",
                    &format!("{BIN_NAME} init apply"),
                ),
                SkillHint::Keep => message("init-skill-keep"),
                SkillHint::Unrenderable(error) => format!(". {}", render_error(error, catalog)),
            };
            format!("{}{hint}", skill_copies(name, *claude, *agents, catalog))
        }
        Detail::SkillUnrenderable { error } => render_error(error, catalog),
        Detail::ProjectViews => message("init-project-views"),
    }
}

/// The name the app shows for the item `item` of the plan, in the catalog's words. The id itself is the format's, and
/// stays what the code compares; the scope says what it names: one name each for the environment, the skill of this
/// machine and the steps by hand; in the tracker the repo, the Project and its status field by their ids, a label by
/// what follows the first colon, and the project field for the rest. A base label has the name the catalog's language
/// gives it, the one an empty tracker gets.
#[must_use]
pub fn item_name(scope: Scope, item: &str, catalog: &Catalog) -> String {
    let id = match scope {
        Scope::Environment => "setup-item-github",
        Scope::Local => "setup-item-skill",
        Scope::Manual => "setup-item-views",
        Scope::Tracker => match item {
            "repo" => "setup-item-repo",
            "project" => "setup-item-project",
            "status" => "setup-item-status",
            _ => {
                if let Some((_, label)) = item.split_once(':') {
                    let name = base_labels()
                        .iter()
                        .find(|base| base.name == label)
                        .map_or_else(
                            || label.to_owned(),
                            |base| {
                                catalog
                                    .message(&format!("label-{}-name", base.id.replace(':', "-")))
                            },
                        );
                    return catalog.message_with("setup-item-label", "name", &name);
                }
                "setup-item-project-field"
            }
        },
    };
    catalog.message(id)
}

/// An item's detail as the app says it: [`item_detail`], but for the details that name a command, an option or a
/// document of the command line, which say what to do in the app instead.
#[must_use]
pub fn app_detail(detail: &Detail, catalog: &Catalog) -> String {
    match detail {
        Detail::RepoPublic { repo } => {
            catalog.message_with("setup-detail-repo-public", "repo", repo)
        }
        Detail::SkillCopies {
            name,
            claude,
            agents,
            hint,
        } => {
            let hint = match hint {
                SkillHint::Install => catalog.message("setup-detail-skill-install"),
                SkillHint::Keep => catalog.message("setup-detail-skill-keep"),
                SkillHint::Unrenderable(error) => app_render_error(error, catalog),
            };
            format!("{}. {hint}", skill_copies(name, *claude, *agents, catalog))
        }
        Detail::SkillUnrenderable { error } => app_render_error(error, catalog),
        Detail::ProjectViews => catalog.message("setup-detail-views"),
        _ => item_detail(detail, catalog),
    }
}

/// Why the skill cannot be rendered, as the app says it: what gives the missing value in the app, or, for a mistake in
/// the skill the app carries, what it is.
fn app_render_error(error: &RenderError, catalog: &Catalog) -> String {
    let why = match error {
        RenderError::NoValue { name, .. } if name == "DESK_PROJECT" => {
            return catalog.message("setup-detail-skill-desk");
        }
        RenderError::NoValue { name, .. } if name == "TRACKER_REPO" => {
            return catalog.message("setup-detail-skill-tracker");
        }
        RenderError::NoValue { name, .. } if name == "REGIA_HOME" => {
            return catalog.message_with(
                "setup-detail-skill-var",
                "var",
                &prototype_env_var("HOME"),
            );
        }
        RenderError::NoValue { file, name } => format!(
            "{file}: {}",
            catalog.message_with("init-skill-no-value", "name", &braces(name))
        ),
        RenderError::Unknown { file, name } => format!(
            "{file}: {}",
            catalog.message_with("init-skill-unknown", "name", &braces(name))
        ),
        RenderError::Malformed { file } => {
            format!("{file}: {}", catalog.message("init-skill-malformed"))
        }
    };
    catalog.message_with("setup-detail-skill-broken", "why", &why)
}

/// The agents' copies of the skill `name`, each with its state.
fn skill_copies(name: &str, claude: SkillCopy, agents: SkillCopy, catalog: &Catalog) -> String {
    let copies: Vec<String> = skill_homes()
        .into_iter()
        .zip([claude, agents])
        .map(|(agent, copy)| {
            format!(
                "~/.{agent}/skills/{name}: {}",
                catalog.message(copy_id(copy))
            )
        })
        .collect();
    copies.join(", ")
}

/// A placeholder as the skill writes it.
fn braces(name: &str) -> String {
    format!("{{{{{name}}}}}")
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    use regia_core::init::{self, GhUser, InitError, InitReads, Item, ProjectNode, RepoFacts};
    use regia_i18n::Language;

    use super::super::{Machine, plan_options_on};
    use super::*;

    /// A `gh` that is not signed in: the plan names every item and reads nothing else.
    struct SignedOut;

    impl InitReads for SignedOut {
        fn user(&mut self) -> Result<GhUser, InitError> {
            Err(InitError::Gh {
                said: GhSaid::Exit(4),
                not_found: false,
            })
        }
        fn repository(&mut self, _owner: &str, _repo: &str) -> Result<RepoFacts, InitError> {
            unreachable!("gh is not signed in")
        }
        fn projects(&mut self, _owner: &str) -> Result<Option<Vec<ProjectNode>>, InitError> {
            unreachable!("gh is not signed in")
        }
        fn label_names(
            &mut self,
            _owner: &str,
            _repo: &str,
        ) -> Result<BTreeSet<String>, InitError> {
            unreachable!("gh is not signed in")
        }
        fn calls(&self) -> Vec<String> {
            Vec::new()
        }
    }

    /// Every item the plan can name: those of a machine with a home that holds no copy of the skill, and the one item
    /// of the skills on a machine with no home.
    fn items() -> Vec<Item> {
        let home = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("no-such-home");
        let mut items: Vec<Item> = Vec::new();
        for home in [Some(home), None] {
            let machine = Machine {
                home,
                ..Machine::default()
            };
            let words = Catalog::new(Language::En);
            let options = plan_options_on(&machine, None, None, None, Some("desk"), &words);
            for item in init::plan(&options, &mut SignedOut).unwrap().items {
                if !items.iter().any(|known| known.name == item.name) {
                    items.push(item);
                }
            }
        }
        items
    }

    /// The place of a detail's case in [`details`]: a new case stops the build here until the list has it.
    fn case(detail: &Detail) -> usize {
        match detail {
            Detail::GhSignedOut { .. } => 0,
            Detail::GhUnreadable { .. } => 1,
            Detail::GhScopesHidden { .. } => 2,
            Detail::GhScopesMissing { .. } => 3,
            Detail::GhSignedIn { .. } => 4,
            Detail::UncheckedSignedOut => 5,
            Detail::RepoMissing { .. } => 6,
            Detail::RepoFailed { .. } => 7,
            Detail::RepoPublic { .. } => 8,
            Detail::RepoPrivate { .. } => 9,
            Detail::ProjectFailed { .. } => 10,
            Detail::UncheckedProjectUnread => 11,
            Detail::ProjectMissing { .. } => 12,
            Detail::OwnerUnknown { .. } => 13,
            Detail::StatusNeedsProject => 14,
            Detail::ProjectFieldWithFirstProject { .. } => 15,
            Detail::ProjectsAmbiguous { .. } => 16,
            Detail::UncheckedAmbiguous => 17,
            Detail::ProjectFound { .. } => 18,
            Detail::StatusFieldMissing => 19,
            Detail::StatusFieldKind { .. } => 20,
            Detail::StatusOptionsMissing { .. } => 21,
            Detail::StatusPresent { .. } => 22,
            Detail::ProjectFieldKind { .. } => 23,
            Detail::ProjectFieldPresent { .. } => 24,
            Detail::ProjectFieldToCreate { .. } => 25,
            Detail::UncheckedRepoUnread => 26,
            Detail::LabelNeedsRepo => 27,
            Detail::LabelsFailed { .. } => 28,
            Detail::LabelPresent { .. } => 29,
            Detail::LabelMissing { .. } => 30,
            Detail::NoHome => 31,
            Detail::SkillCopiesSame => 32,
            Detail::SkillCopies { .. } => 33,
            Detail::SkillUnrenderable { .. } => 34,
            Detail::ProjectViews => 35,
        }
    }

    /// Every detail the plan can say, with values that hold none of the words the test looks for: what GitHub, gh and
    /// the tracker say of their own is data, and is shown as it is.
    fn details() -> Vec<Detail> {
        let text = |text: &str| text.to_owned();
        let said = || GhSaid::Exit(1);
        let names = || vec![text("One"), text("Two")];
        let file = || text("SKILL.md");
        let mut errors: Vec<RenderError> = ["DESK_PROJECT", "TRACKER_REPO", "REGIA_HOME", "HOME"]
            .map(|name| RenderError::NoValue {
                file: file(),
                name: text(name),
            })
            .into();
        errors.push(RenderError::Unknown {
            file: file(),
            name: text("OTHER"),
        });
        errors.push(RenderError::Malformed { file: file() });
        let hints = [SkillHint::Install, SkillHint::Keep]
            .into_iter()
            .chain(errors.iter().cloned().map(SkillHint::Unrenderable));
        let mut details: Vec<Detail> = hints
            .map(|hint| Detail::SkillCopies {
                name: text("s"),
                claude: SkillCopy::Foreign,
                agents: SkillCopy::Changed,
                hint,
            })
            .collect();
        details.extend(
            errors
                .into_iter()
                .map(|error| Detail::SkillUnrenderable { error }),
        );
        details.extend([
            Detail::GhSignedOut {
                said: said(),
                scopes: names(),
            },
            Detail::GhUnreadable { error: text("no") },
            Detail::GhScopesHidden { login: text("me") },
            Detail::GhScopesMissing {
                login: text("me"),
                missing: vec![names()],
                scopes: names(),
                add: names(),
            },
            Detail::GhSignedIn {
                login: text("me"),
                scopes: names(),
            },
            Detail::UncheckedSignedOut,
            Detail::RepoMissing { repo: text("a/b") },
            Detail::RepoFailed {
                repo: text("a/b"),
                said: said(),
            },
            Detail::RepoPublic { repo: text("a/b") },
            Detail::RepoPrivate { repo: text("a/b") },
            Detail::ProjectFailed {
                title: text("T"),
                owner: text("a"),
                said: said(),
            },
            Detail::UncheckedProjectUnread,
            Detail::ProjectMissing {
                title: text("T"),
                owner: text("a"),
            },
            Detail::OwnerUnknown { owner: text("a") },
            Detail::StatusNeedsProject,
            Detail::ProjectFieldWithFirstProject { field: text("F") },
            Detail::ProjectsAmbiguous {
                title: text("T"),
                numbers: vec![1, 2],
            },
            Detail::UncheckedAmbiguous,
            Detail::ProjectFound {
                number: 1,
                id: text("P"),
                url: text("https://example.test/1"),
            },
            Detail::StatusFieldMissing,
            Detail::StatusFieldKind { kind: text("K") },
            Detail::StatusOptionsMissing {
                missing: names(),
                found: names(),
                extra: names(),
            },
            Detail::StatusPresent {
                field_id: text("S"),
                options: 7,
                extra: names(),
            },
            Detail::ProjectFieldKind {
                field: text("F"),
                kind: text("K"),
            },
            Detail::ProjectFieldPresent {
                field_id: text("F"),
                options: 2,
            },
            Detail::ProjectFieldToCreate {
                field: text("F"),
                projects: names(),
            },
            Detail::UncheckedRepoUnread,
            Detail::LabelNeedsRepo,
            Detail::LabelsFailed {
                repo: text("a/b"),
                said: said(),
            },
            Detail::LabelPresent {
                description: text("D"),
            },
            Detail::LabelMissing {
                description: text("D"),
                color: text("C"),
            },
            Detail::NoHome,
            Detail::SkillCopiesSame,
            Detail::ProjectViews,
        ]);
        details
    }

    fn words(text: &str) -> BTreeSet<String> {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect()
    }

    /// Whether `text` speaks of the command line: its command `init`, an option, a document of the dossier.
    fn of_the_command_line(text: &str) -> bool {
        words(text).contains("init") || text.contains("--") || text.contains("ADR")
    }

    /// Every detail the plan can say, in both languages: the app's words name no command, option or document of the
    /// command line. The control: the command line's words on the same details do, on each the app words its own way.
    #[test]
    fn the_details_of_the_app_say_nothing_of_the_command_line() {
        let details = details();
        let cases: BTreeSet<usize> = details.iter().map(case).collect();
        assert_eq!(cases, (0..=35).collect(), "a detail of each case");
        for language in [Language::En, Language::It] {
            let catalog = Catalog::new(language);
            for detail in &details {
                let said = app_detail(detail, &catalog);
                assert!(!of_the_command_line(&said), "{detail:?}: {said}");
            }
            let of_init: BTreeSet<usize> = details
                .iter()
                .filter(|detail| of_the_command_line(&item_detail(detail, &catalog)))
                .map(case)
                .collect();
            let own: BTreeSet<usize> = details
                .iter()
                .filter(|detail| app_detail(detail, &catalog) != item_detail(detail, &catalog))
                .map(case)
                .collect();
            assert_eq!(of_init, own, "the app words what the command line cannot");
            assert_eq!(of_init, BTreeSet::from([8, 33, 34, 35]));
        }
    }

    /// Every item the plan can name, in both languages, has a name of the catalog's: none is the id, none speaks of the
    /// command line, and in English none holds a word of the format's names that is not English too.
    #[test]
    fn every_item_has_a_name_in_the_language_of_the_app() {
        /// The words of the format's names that are English too.
        const ENGLISH_TOO: [&str; 5] = ["gh", "project", "repo", "skill", "status"];
        let items = items();
        assert!(items.len() > base_labels().len() + 6, "{items:?}");
        let english = Catalog::new(Language::En);
        for item in &items {
            for language in [Language::En, Language::It] {
                let name = item_name(item.scope, &item.name, &Catalog::new(language));
                assert!(
                    !name.is_empty() && name != item.name && !of_the_command_line(&name),
                    "{}: {name}",
                    item.name
                );
                // A name the catalog lacks would be its id.
                assert!(!name.starts_with("setup-item-") && !name.contains("label-"));
            }
            let name = item_name(item.scope, &item.name, &english);
            let of_the_format: Vec<String> = words(&item.name)
                .intersection(&words(&name))
                .filter(|word| !ENGLISH_TOO.contains(&word.as_str()))
                .cloned()
                .collect();
            assert!(
                of_the_format.is_empty(),
                "{}: {name}: {of_the_format:?}",
                item.name
            );
        }
        // One name each, but for the skill's two items, which are never in one plan.
        let names: BTreeSet<String> = items
            .iter()
            .map(|item| item_name(item.scope, &item.name, &english))
            .collect();
        assert_eq!(names.len(), items.len() - 1, "{names:?}");
    }

    /// A label is what follows the first colon: a base one in the catalog's language, any other as it is. In Italian
    /// a base label's name is the format's own.
    #[test]
    fn a_label_is_named_by_what_follows_the_colon() {
        let (en, it) = (Catalog::new(Language::En), Catalog::new(Language::It));
        for label in base_labels() {
            let item = format!("x:{}", label.name);
            assert!(item_name(Scope::Tracker, &item, &en).ends_with(&format!(" {}", label.id)));
            assert!(item_name(Scope::Tracker, &item, &it).ends_with(&format!(" {}", label.name)));
        }
        assert!(item_name(Scope::Tracker, "x:a:b", &en).ends_with(" a:b"));
    }
}

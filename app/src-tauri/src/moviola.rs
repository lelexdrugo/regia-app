//! The moviola's commands (threat model §3.4): the portfolio, a project's timeline and one sidecar, in place of the
//! routes of the prototype's local viewer, which the product does not port (ADR 0001 §9). The core reads and builds
//! the answers in its own types, made for the view; this module asks `regia-runtime` for the projects and for the
//! settings of their links, and starts nothing and reads no tracker itself. The registry is composed there, and so
//! is the remote of each project's repo, which gives a commit its URL. The commands' names and their arguments' are
//! provisional until the gate of the names (#223 of the dossier); `get_snapshot` is the route of a sidecar that
//! #400 of the dossier turned into a command.

use std::sync::{Mutex, MutexGuard, PoisonError};

use regia_core::moviola::{
    self, ExportRequest, LinkSettings, Project, ProjectSummary, Range, Snapshot, Timeline,
};
use regia_i18n::Catalog;
use regia_runtime::{MoviolaError, config_message, moviola_projects, project_links, tracker_links};
use tauri::State;

use crate::settings::Store;

/// The longest id the webview may send, as the threat model's opaque tokens; an instant of a range is shorter.
const ID_LIMIT: usize = 64;

/// The reads of the tracker behind the moviola: the registry's projects and the tracker's part of the links'
/// settings, `regia-runtime`'s, or a test's.
#[derive(Debug, Clone, Copy)]
struct Reads {
    projects: fn() -> Result<Vec<Project>, MoviolaError>,
    links: fn() -> Result<LinkSettings, MoviolaError>,
}

/// The projects and the tracker's part of the links' settings of the last read. An id from the webview is compared with these
/// projects, never joined to a path (threat model T05).
#[derive(Debug)]
pub struct Moviola {
    projects: Mutex<Option<Vec<Project>>>,
    links: Mutex<Option<LinkSettings>>,
    reads: Reads,
}

impl Default for Moviola {
    fn default() -> Moviola {
        let reads = Reads {
            projects: moviola_projects,
            links: tracker_links,
        };
        Moviola {
            projects: Mutex::default(),
            links: Mutex::default(),
            reads,
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the webview hears of a read of the tracker that failed: an error of the tracker's configuration, such as a
/// `tracker.json` that does not match the anchor, in the catalog's words and in the language the app speaks
/// (`Settings::speaks`), read only then; any other as it is (#750, #685/V4). The CLI says it in the system's.
fn said(error: &MoviolaError, store: &Store) -> String {
    match error {
        MoviolaError::Format(error) => config_message(error, &Catalog::new(store.load().speaks())),
        other => other.to_string(),
    }
}

impl Moviola {
    /// A state that never reads the tracker: for the tests.
    #[cfg(test)]
    pub fn with(projects: Vec<Project>, links: LinkSettings) -> Moviola {
        Moviola {
            projects: Mutex::new(Some(projects)),
            links: Mutex::new(Some(links)),
            ..Moviola::default()
        }
    }

    /// A state whose reads of the tracker are `projects` and `links`: for the tests.
    #[cfg(test)]
    fn reading(
        projects: fn() -> Result<Vec<Project>, MoviolaError>,
        links: fn() -> Result<LinkSettings, MoviolaError>,
    ) -> Moviola {
        Moviola {
            reads: Reads { projects, links },
            ..Moviola::default()
        }
    }

    /// The project `id` names among those known, the registry read first if none is.
    fn project(&self, id: &str, store: &Store) -> Result<Project, String> {
        let valid = (1..=ID_LIMIT).contains(&id.len())
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'));
        if !valid {
            return Err("not a project id".to_owned());
        }
        let mut known = lock(&self.projects);
        if known.is_none() {
            *known = Some((self.reads.projects)().map_err(|error| said(&error, store))?);
        }
        known
            .iter()
            .flatten()
            .find(|project| project.id == id)
            .cloned()
            .ok_or_else(|| format!("unknown project: {id}"))
    }

    fn links(&self, store: &Store) -> Result<LinkSettings, String> {
        let mut known = lock(&self.links);
        if known.is_none() {
            *known = Some((self.reads.links)().map_err(|error| said(&error, store))?);
        }
        Ok(known.clone().unwrap_or_default())
    }
}

/// L0: the projects with a folder on this machine, by id, with the health and the last milestone of each.
/// Reads the tracker, so it runs off the main thread, and keeps the projects for the two commands below.
#[tauri::command(async)]
pub fn list_projects(
    state: State<'_, Moviola>,
    store: State<'_, Store>,
) -> Result<Vec<ProjectSummary>, String> {
    let projects = (state.reads.projects)().map_err(|error| said(&error, &store))?;
    let portfolio = moviola::portfolio(&projects).map_err(|error| error.to_string())?;
    *lock(&state.projects) = Some(projects);
    Ok(portfolio)
}

/// L1 to L3 of a project, its sidecars left out: the milestones from `from`, included, to `to`, excluded, each a
/// date or an ISO 8601 instant, as `moviola export` reads them; directions and aggregates whole.
#[tauri::command(async, rename_all = "snake_case")]
pub fn get_timeline(
    state: State<'_, Moviola>,
    store: State<'_, Store>,
    project_id: String,
    from: Option<String>,
    to: Option<String>,
) -> Result<Timeline, String> {
    let project = state.project(&project_id, &store)?;
    if [&from, &to]
        .into_iter()
        .flatten()
        .any(|instant| instant.len() > ID_LIMIT)
    {
        return Err("not a date or an instant".to_owned());
    }
    let range = Range::parse(from.as_deref(), to.as_deref()).map_err(|error| error.to_string())?;
    // The remote is the project's own: read in its folder at each call, as the prototype's view reads it.
    let settings = project_links(&state.links(&store)?, &project.folder);
    moviola::timeline(&project, &settings, &range).map_err(|error| error.to_string())
}

/// The sidecar of a project's milestone, on demand: `null` when the project has no milestone with that id, or the
/// milestone has no sidecar.
#[tauri::command(async, rename_all = "snake_case")]
pub fn get_snapshot(
    state: State<'_, Moviola>,
    store: State<'_, Store>,
    project_id: String,
    milestone_id: String,
) -> Result<Option<Snapshot>, String> {
    let project = state.project(&project_id, &store)?;
    let valid = (1..=ID_LIMIT).contains(&milestone_id.len())
        && milestone_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'));
    if !valid {
        return Err("not a milestone id".to_owned());
    }
    moviola::snapshot(&project.folder, &milestone_id).map_err(|error| error.to_string())
}

/// The story as text, the view's text alternative of the stage: `moviola export` of the whole project, the document
/// the CLI writes, composed by `regia-runtime` in the language the app speaks (`Settings::speaks`). It reads git and
/// the tracker's part of the links, so it runs off the main thread, and the view asks for it only when it opens.
#[tauri::command(async, rename_all = "snake_case")]
pub fn get_story(
    state: State<'_, Moviola>,
    store: State<'_, Store>,
    project_id: String,
) -> Result<String, String> {
    let project = state.project(&project_id, &store)?;
    let tracker = state.links(&store)?;
    let request = ExportRequest {
        project: &project.id,
        folder: &project.folder,
        from: None,
        to: None,
        direction: None,
    };
    regia_runtime::export_story(&request, &tracker, &Catalog::new(store.load().speaks()))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use regia_core::{TrackerNames, V1Error, anchor_file, local_config_file};
    use regia_i18n::Language;
    use tauri::Manager;
    use tauri::test::mock_app;

    use super::*;
    use crate::settings::{LanguageTag, SettingsChange};

    /// The error of a `tracker.json` that names another tracker than the app's anchor, as the runtime's reads give it.
    fn anchor_error() -> V1Error {
        let tracker = |owner: &str| {
            Box::new(TrackerNames {
                owner: owner.into(),
                repo: "tracker".into(),
                project_number: "1".into(),
                project_id: "PROJECT_FIXTURE".into(),
            })
        };
        let (file, anchor) = (
            local_config_file(Path::new("state")),
            anchor_file(Path::new("config")),
        );
        V1Error::AnchorMismatch {
            file,
            anchor,
            found: tracker("example"),
            anchored: tracker("example-other"),
        }
    }

    fn no_projects() -> Result<Vec<Project>, MoviolaError> {
        Err(MoviolaError::Format(anchor_error()))
    }

    fn no_links() -> Result<LinkSettings, MoviolaError> {
        Err(MoviolaError::Format(anchor_error()))
    }

    /// #750, #685/V4: with the app's settings in one language and the system's in the other, the moviola says an error
    /// of the tracker's configuration in the settings' language, through each of its commands and its read of the
    /// links, while the error's own `Display`, the CLI's, stays in the system's. A `<PRODUCT>_LANG` in the environment
    /// wins over the settings (`Settings::speaks`), and then the two languages are one.
    #[test]
    fn the_moviola_says_the_anchor_s_error_in_the_language_of_the_settings() {
        let detected = Language::detect();
        let chosen = if detected == Language::It {
            LanguageTag::En
        } else {
            LanguageTag::It
        };
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-settings/moviola-language");
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(Some(dir));
        let spoken = store
            .change(SettingsChange {
                language: Some(chosen),
                ..SettingsChange::default()
            })
            .unwrap()
            .speaks();
        let asked =
            std::env::var(regia_identity::env_var("LANG")).is_ok_and(|value| !value.is_empty());
        assert_eq!(
            spoken == chosen.language(),
            !asked,
            "the settings' language, unless the variable asks for one"
        );
        let expected = config_message(&anchor_error(), &Catalog::new(spoken));
        if !asked {
            assert_ne!(
                expected,
                MoviolaError::Format(anchor_error()).to_string(),
                "the system's language is the other one"
            );
        }

        let app = mock_app();
        app.manage(store.clone());
        app.manage(Moviola::reading(no_projects, no_links));
        let milestone = "01JCM100000000000000000000".to_owned();
        let commands = [
            (
                "list_projects",
                list_projects(app.state(), app.state()).err(),
            ),
            (
                "get_timeline",
                get_timeline(app.state(), app.state(), "alpha".to_owned(), None, None).err(),
            ),
            (
                "get_snapshot",
                get_snapshot(app.state(), app.state(), "alpha".to_owned(), milestone).err(),
            ),
        ];
        for (command, said) in commands {
            assert_eq!(said.as_deref(), Some(expected.as_str()), "{command}");
        }
        let links = Moviola::reading(no_projects, no_links).links(&store).err();
        assert_eq!(
            links.as_deref(),
            Some(expected.as_str()),
            "the read of the links"
        );
    }
}

//! #767, #750/V2: a `tracker.json` that names another tracker than the app's anchor makes the maintenance's cleaning of
//! the work folder say the catalog's sentence, with both sides and what to do, in the language the user asked for, as
//! the precheck says it, and not the error's English `Display`. One test only in this binary: it sets variables of its
//! own process, which no other thread may be reading meanwhile.

use std::fs;
use std::path::PathBuf;

use regia_controller::schedule::Maintenance;
use regia_core::{
    TrackerAnchor, TrackerConfigV1, V1Error, anchor_file, local_config_file, status_option_names,
};
use regia_i18n::{Catalog, Language, config_message};
use regia_identity::{config_dir_var, env_var, prototype_env_var};
use regia_store::{WallTime, WorkError, work_folder};
use serde_json::{Map, Value, json};

#[test]
fn the_maintenance_says_the_anchor_s_error_in_the_catalog_s_words() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("maintenance-anchor-language");
    let _ = fs::remove_dir_all(&root);
    let (state, config) = (root.join("state"), root.join("config"));
    fs::create_dir_all(&state).unwrap();
    fs::create_dir_all(&config).unwrap();
    // A task's folder in a work folder of the test's own: the cleaning reads the closed tasks only when there is one.
    let work = work_folder(&root.join("cache"));
    let task = work.join("alpha").join("31");
    fs::create_dir_all(&task).unwrap();
    // A synthetic tracker, every status bound to an invented option, and an anchor that names another owner.
    let options: Map<String, Value> = status_option_names()
        .into_iter()
        .enumerate()
        .map(|(index, name)| (name, json!(format!("OPTION_{index}"))))
        .collect();
    let tracker = json!({
        "owner": "example", "repo": "tracker", "project_number": 1, "project_id": "PROJECT_FIXTURE",
        "project_url": "https://tracker.invalid/projects/1", "status_field_id": "FIELD_FIXTURE", "status_options": options,
    });
    fs::write(local_config_file(&state), tracker.to_string()).unwrap();
    let anchor = TrackerAnchor {
        owner: "example-other".into(),
        repo: "tracker".into(),
        project_number: 1,
        project_id: "PROJECT_FIXTURE".into(),
        statuses: None,
    };
    fs::write(anchor_file(&config), anchor.file_text()).unwrap();
    // SAFETY: the only test of this binary: no other thread reads the environment meanwhile.
    unsafe { std::env::set_var(config_dir_var(), &config) };
    // The shell's dossier is never read: the state folder's file is the one the anchor stops.
    // SAFETY: as above.
    unsafe { std::env::set_var(prototype_env_var("HOME"), "") };

    // The anchor stops the load before any read of the tracker, so no `gh` is ever asked.
    let error = TrackerConfigV1::load(Some(&state), None, Some(&config))
        .expect_err("the anchor names another tracker");
    assert!(matches!(error, V1Error::AnchorMismatch { .. }), "{error:?}");
    let now = WallTime::parse_iso("2026-01-10T09:00:00Z").unwrap();
    for (language, tag) in [(Language::It, "it"), (Language::En, "en")] {
        // SAFETY: as above.
        unsafe { std::env::set_var(env_var("LANG"), tag) };
        assert_eq!(Language::detect(), language);
        let catalog = Catalog::new(language);
        let sentence = config_message(&error, &catalog);
        assert_ne!(
            sentence,
            error.to_string(),
            "the catalog's words, not the error's Display"
        );

        let run = Maintenance::live(&state)
            .with_work(work.clone())
            .run(now, true);
        assert_eq!(
            run.errors,
            vec![catalog.message_with("controller-maintenance-closures", "error", &sentence)],
            "the maintenance's errors, in {tag}"
        );
        // The words in front of the sentence are the language's too (#768), not the store's English.
        let store = WorkError::Closures(String::new()).to_string();
        assert!(!run.errors[0].starts_with(&store), "{}", run.errors[0]);
        assert!(task.exists(), "nothing removed");
    }
}

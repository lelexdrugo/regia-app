//! #750, #685/V2 and V3: a `tracker.json` that names another tracker than the app's anchor makes the precheck and the
//! tick's folders say the catalog's sentence, with both sides and what to do, in the language the user asked for, as
//! the CLI says it, and not the error's English `Display`. One test only in this binary: it sets variables of its own
//! process, which no other thread may be reading meanwhile.

use std::fs;
use std::path::PathBuf;

use regia_controller::engine::native::{NativePrecheck, TrackerFolders};
use regia_controller::engine::{Folders, Precheck, PrecheckRun};
use regia_controller::precheck::{Fault, Verdict, error_payload, live_sources_in};
use regia_core::{
    TrackerAnchor, TrackerConfigV1, anchor_file, local_config_file, status_option_names,
};
use regia_i18n::{Catalog, Language, config_message};
use regia_identity::{config_dir_var, env_var, prototype_env_var};
use regia_store::WallTime;
use serde_json::{Map, Value, json};

#[test]
fn the_precheck_and_the_tick_s_folders_say_the_anchor_s_error_in_the_catalog_s_words() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("anchor-language");
    let _ = fs::remove_dir_all(&root);
    let (state, config) = (root.join("state"), root.join("config"));
    fs::create_dir_all(&state).unwrap();
    fs::create_dir_all(&config).unwrap();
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

    let error = TrackerConfigV1::load(Some(&state), None, Some(&config))
        .expect_err("the anchor names another tracker");
    let now = WallTime::parse_iso("2026-01-10T09:00:00Z").unwrap();
    for (language, tag) in [(Language::It, "it"), (Language::En, "en")] {
        // SAFETY: as above.
        unsafe { std::env::set_var(env_var("LANG"), tag) };
        assert_eq!(Language::detect(), language);
        let catalog = Catalog::new(language);
        let sentence = config_message(&error, &catalog);
        let head = catalog.message_with(
            "init-anchor-mismatch",
            "file",
            &local_config_file(&state).display().to_string(),
        );
        assert!(
            sentence.starts_with(&head)
                && sentence.ends_with(&catalog.message("init-anchor-again")),
            "{sentence}"
        );
        assert_ne!(
            sentence,
            error.to_string(),
            "the catalog's words, not the error's Display"
        );

        let sources = live_sources_in(Some(&state), 30.0, Some(now)).err();
        assert_eq!(
            sources.as_deref(),
            Some(sentence.as_str()),
            "the precheck's sources, in {tag}"
        );
        let run = NativePrecheck {
            fixed: Some(now),
            folder: Some(state.clone()),
        }
        .run(&[], 30.0);
        let (exit, line) = Verdict::of_fault(&Fault::internal(sentence.clone())).line(now);
        assert_eq!(
            run,
            PrecheckRun {
                error: Some(sentence.clone()),
                ..PrecheckRun::from_output(Some(i32::from(exit)), &line)
            },
            "the precheck's line, and beside it the whole sentence (#768), in {tag}"
        );
        let payload = run.line.as_ref().and_then(|line| line.get("payload"));
        assert_eq!(
            payload,
            Some(&error_payload(&sentence)),
            "the line's detail is the sentence, cut as the format cuts it"
        );

        let folders = TrackerFolders {
            folder: Some(state.clone()),
        }
        .folders()
        .expect_err("the anchor stops the tick's folders");
        assert_eq!(folders, sentence, "the tick's folders, in {tag}");
    }
}

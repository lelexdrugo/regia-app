//! Where Orca keeps the Claude Code folder of each of its profiles (#804 and #898 of the dossier): the usage probes
//! read every Claude account in use, and a session Orca starts on a profile gets that profile's folder as its
//! `CLAUDE_CONFIG_DIR`, with its own credentials. Only this adapter knows where the folders are.
//!
//! It lists folders and looks whether a credentials file is there: it opens no file and creates nothing, and the
//! paths never leave the process (threat model §3.12). The probes ask it only with the user's consent.

use std::path::{Path, PathBuf};

use regia_identity::prototype_env_var;

use crate::Env;

/// The folder of the profiles in Orca's data folder.
const PROFILES: &str = "claude-profiles";
/// The Claude Code folder inside a profile.
const HOME: &str = "home";
/// Orca's folder in the user's data folder.
const ORCA: &str = "orca";

/// Orca's data folder: the prototype's variable when it is set (the tests; an empty value means no profile at all),
/// otherwise Orca's folder in the user's data folder of the system. `None` when there is no way to know it.
fn data_folder(env: &Env) -> Option<PathBuf> {
    if let Some(moved) = env.get_set(&prototype_env_var("ORCA_DATI")) {
        return (!moved.is_empty()).then(|| PathBuf::from(moved));
    }
    if cfg!(windows) {
        return match env.get("APPDATA") {
            Some(roaming) => Some(PathBuf::from(roaming).join(ORCA)),
            None => env
                .home()
                .map(|home| home.join("AppData").join("Roaming").join(ORCA)),
        };
    }
    if cfg!(target_os = "macos") {
        return env
            .home()
            .map(|home| home.join("Library").join("Application Support").join(ORCA));
    }
    env.get("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env.home().map(|home| home.join(".config")))
        .map(|config| config.join(ORCA))
}

/// The Claude Code folders of Orca's profiles that hold `credentials` (the service's file name), in a stable order:
/// the prototype's `orca_profili.profili_claude`. A missing folder, a file beside the profiles or a profile never
/// signed in gives nothing, and no error.
pub(crate) fn claude_profile_homes(env: &Env, credentials: &str) -> Vec<PathBuf> {
    let Some(profiles) = data_folder(env).map(|data| data.join(PROFILES)) else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&profiles) else {
        return Vec::new();
    };
    let mut profiles: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    profiles.sort_by_key(|path| order_key(path));
    profiles
        .into_iter()
        .map(|profile| profile.join(HOME))
        .filter(|home| home.join(credentials).is_file())
        .collect()
}

/// The order of the prototype's `sorted` on paths: without case on Windows, as its paths compare there.
fn order_key(path: &Path) -> String {
    let text = path.to_string_lossy();
    if cfg!(windows) {
        text.to_lowercase()
    } else {
        text.into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(label: &str) -> PathBuf {
        let dir = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join("orca-profiles")
            .join(label);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The prototype's `test_l_adapter_da_solo` and `test_orca_dati_vuota_vuol_dire_nessun_profilo`: the profiles
    /// with credentials, in order; one never signed in and a file beside them give nothing; an empty variable means
    /// no profile, and a folder that is not there none either.
    #[test]
    fn the_profiles_with_credentials_in_order() {
        let data = folder("listed");
        for (profile, signed_in) in [("a2", true), ("B1", true), ("c3", false)] {
            let home = data.join(PROFILES).join(profile).join(HOME);
            std::fs::create_dir_all(&home).unwrap();
            if signed_in {
                std::fs::write(home.join(".credentials.json"), "{}").unwrap();
            }
        }
        std::fs::write(data.join(PROFILES).join("selected-host"), "x").unwrap();
        let variable = prototype_env_var("ORCA_DATI");
        let env = Env::from_pairs([(variable.as_str(), data.as_os_str())]);
        let names: Vec<String> = claude_profile_homes(&env, ".credentials.json")
            .iter()
            .map(|home| {
                home.parent()
                    .unwrap()
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        // Without case on Windows, as the prototype's paths compare there.
        let expected = if cfg!(windows) {
            ["a2", "B1"]
        } else {
            ["B1", "a2"]
        };
        assert_eq!(names, expected);
        let empty = Env::from_pairs([(variable.as_str(), "")]);
        assert!(claude_profile_homes(&empty, ".credentials.json").is_empty());
        let missing = Env::from_pairs([(variable.as_str(), data.join("nowhere").as_os_str())]);
        assert!(claude_profile_homes(&missing, ".credentials.json").is_empty());
    }

    /// Without the variable the data folder is the system's: on Windows the roaming folder, elsewhere the
    /// configuration folder; never anywhere when neither it nor the home is known.
    #[test]
    fn the_data_folder_is_the_system_s() {
        let home = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
        let env = Env::from_pairs([(home, "/h"), ("APPDATA", "/r"), ("XDG_CONFIG_HOME", "/x")]);
        let expected = if cfg!(windows) {
            PathBuf::from("/r").join(ORCA)
        } else if cfg!(target_os = "macos") {
            PathBuf::from("/h")
                .join("Library")
                .join("Application Support")
                .join(ORCA)
        } else {
            PathBuf::from("/x").join(ORCA)
        };
        assert_eq!(data_folder(&env), Some(expected));
        assert_eq!(data_folder(&Env::default()), None);
    }
}

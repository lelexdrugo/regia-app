//! The user's thresholds (ADR 0003): one file of the configuration folder, beside `agents.toml`, written by hand.
//! Here it is only found and read; `regia-core` parses and checks its bytes, for the budget policy and for the
//! checks alike, so the four places that read the thresholds read this file one way.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The file's name, in the configuration folder.
pub const USER_THRESHOLDS_FILE: &str = "thresholds.toml";

/// The user's file as it was read.
#[derive(Debug)]
pub struct UserThresholds {
    /// Where it is, or would be.
    pub path: PathBuf,
    /// Its bytes; `None` when there is no file, the normal case; or why the system did not let it be read.
    pub read: io::Result<Option<Vec<u8>>>,
}

/// The user's file of the configuration folder `config`.
#[must_use]
pub fn read_user_thresholds(config: &Path) -> UserThresholds {
    let path = config.join(USER_THRESHOLDS_FILE);
    let read = match fs::read(&path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    };
    UserThresholds { path, read }
}

/// The user's file of this process's configuration folder, which `REGIA_CONFIG_DIR` moves; `None` when there is
/// no configuration folder.
#[must_use]
pub fn user_thresholds() -> Option<UserThresholds> {
    regia_identity::config_dir().map(|config| read_user_thresholds(&config))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_is_none_and_a_folder_does_not_read() {
        let folder =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-user-thresholds");
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let missing = read_user_thresholds(&folder);
        assert_eq!(missing.path, folder.join(USER_THRESHOLDS_FILE));
        assert!(matches!(missing.read, Ok(None)));
        fs::write(folder.join(USER_THRESHOLDS_FILE), b"[budget]\n").unwrap();
        assert_eq!(
            read_user_thresholds(&folder).read.unwrap(),
            Some(b"[budget]\n".to_vec())
        );
        fs::remove_file(folder.join(USER_THRESHOLDS_FILE)).unwrap();
        fs::create_dir_all(folder.join(USER_THRESHOLDS_FILE)).unwrap();
        assert!(read_user_thresholds(&folder).read.is_err());
        let _ = fs::remove_dir_all(&folder);
    }
}

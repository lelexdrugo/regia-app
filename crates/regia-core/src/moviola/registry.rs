//! The projects' registry from a file, as the prototype's moviola reads it with its registry option or its variable
//! (`cli.py` of `tools/moviola/`): a JSON list of entries, and the folder of the first entry whose id is the project.
//! The words are those of the prototype's `projects` (`formats/moviola_v1.toml`, `[registry]`), so the file the
//! prototype reads is the file this reads. Read from the tracker, the registry is `regia-runtime`'s: this is its form
//! without the network.

use std::path::PathBuf;

use super::format::format;
use super::pyjson::{self, Json};

/// The variable that names the registry's file, in the prototype's name: both implementations read one file.
pub fn registry_variable() -> &'static str {
    &format().registry.variable
}

/// Why a registry's text names no folder for the project, where the prototype stops too.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RegistryError {
    /// Not JSON, with the reader's reason.
    #[error("{0}")]
    NotJson(String),
    /// JSON, but not a list.
    #[error("not a list")]
    NotAList,
    /// An entry before the project's that is not an object, at this position from 0: the prototype cannot ask it its
    /// id, and raises.
    #[error("entry {0} is not an object")]
    NotAnEntry(usize),
    /// The project's entry names its folder with a value that is not text, which the prototype cannot use as a path.
    #[error("the folder of the project's entry is not text")]
    NotText,
}

/// The folder of `project` in the registry `text`: the first entry whose id is the project, with its folder when that
/// is not empty. `None` for a project the registry does not have, or has with no folder, which the prototype tells
/// apart from neither. The entries after the project's are not read, as the prototype does not read them.
pub fn registry_folder(text: &str, project: &str) -> Result<Option<PathBuf>, RegistryError> {
    let keys = &format().registry;
    let registry =
        pyjson::loads(text).map_err(|error| RegistryError::NotJson(error.to_string()))?;
    let Json::List(entries) = registry else {
        return Err(RegistryError::NotAList);
    };
    for (at, entry) in entries.iter().enumerate() {
        let Json::Object(entry) = entry else {
            return Err(RegistryError::NotAnEntry(at));
        };
        if entry.value(&keys.id).as_str() != Some(project) {
            continue;
        }
        let folder = entry.value(&keys.folder);
        if !folder.truthy() {
            return Ok(None);
        }
        return match folder {
            Json::Str(folder) => Ok(Some(PathBuf::from(folder))),
            _ => Err(RegistryError::NotText),
        };
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An entry in the prototype's keys, from the format: the sources hold none of them.
    fn entry(id: &str, folder: &str) -> String {
        let keys = &format().registry;
        format!("{{\"{}\": {id}, \"{}\": {folder}}}", keys.id, keys.folder)
    }

    #[test]
    fn the_first_entry_of_the_project_gives_its_folder() {
        let text = format!(
            "[{}, {}, {}]",
            entry("\"a\"", "\"/x/a\""),
            entry("\"b\"", "\"/x/b\""),
            entry("\"b\"", "\"/x/other\"")
        );
        assert_eq!(registry_folder(&text, "b"), Ok(Some(PathBuf::from("/x/b"))));
        assert_eq!(
            registry_folder(&text, "c"),
            Ok(None),
            "a project the registry does not have"
        );
        assert_eq!(registry_folder("[]", "a"), Ok(None));
        // An id that is not text is never the project's, as in Python, where 5 == "5" is false.
        assert_eq!(
            registry_folder(&format!("[{}]", entry("5", "\"/x\"")), "5"),
            Ok(None)
        );
    }

    #[test]
    fn a_folder_that_is_not_there_or_empty_is_no_folder() {
        let keys = &format().registry;
        for folder in ["\"\"", "null", "0", "false", "[]", "{}"] {
            assert_eq!(
                registry_folder(&format!("[{}]", entry("\"a\"", folder)), "a"),
                Ok(None),
                "{folder}"
            );
        }
        assert_eq!(
            registry_folder(&format!("[{{\"{}\": \"a\"}}]", keys.id), "a"),
            Ok(None),
            "no folder key"
        );
        for folder in ["7", "true", "[\"/x\"]", "{\"a\": 1}"] {
            assert_eq!(
                registry_folder(&format!("[{}]", entry("\"a\"", folder)), "a"),
                Err(RegistryError::NotText),
                "{folder}"
            );
        }
    }

    #[test]
    fn what_the_prototype_cannot_read_is_an_error() {
        assert!(matches!(
            registry_folder("not json", "a"),
            Err(RegistryError::NotJson(_))
        ));
        assert!(
            matches!(
                registry_folder("\u{feff}[]", "a"),
                Err(RegistryError::NotJson(_))
            ),
            "a byte order mark, as json.loads"
        );
        assert_eq!(registry_folder("{}", "a"), Err(RegistryError::NotAList));
        assert_eq!(registry_folder("\"a\"", "a"), Err(RegistryError::NotAList));
        // An entry that is not an object stops the reading only before the project's.
        let text = format!("[{}, 3]", entry("\"a\"", "\"/x/a\""));
        assert_eq!(registry_folder(&text, "a"), Ok(Some(PathBuf::from("/x/a"))));
        assert_eq!(
            registry_folder(&text, "b"),
            Err(RegistryError::NotAnEntry(1))
        );
    }
}

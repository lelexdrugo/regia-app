//! `credential-in-evidence` (#704 of the dossier, a child of #626): a file new or changed under the dossier's
//! evidence that looks like a credential, by its name or by its content. Only a warning, with false positives known;
//! the finding says the path and the kinds of what matched, never the value.
//!
//! The patterns are the prototype's, on bytes. The `regex` crate has no lookaround, so each is written with what it
//! looks behind or ahead as a character it consumes, or the start or the end of the text: for whether a file holds
//! one, which is all the check asks, the two read alike, and the vectors hold them to the prototype's.

use std::fmt;
use std::sync::OnceLock;

use serde::Deserialize;

use super::{CheckId, Finding, why};

/// A file among the evidence: its path relative to the dossier, as git gives it, and its bytes, at most the format's
/// limit, `None` when it did not read. Its `Debug` shows the path and the length, never the bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct Evidence {
    pub path: String,
    pub bytes: Option<Vec<u8>>,
}

impl fmt::Debug for Evidence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Evidence")
            .field("path", &self.path)
            .field("len", &self.bytes.as_ref().map(Vec::len))
            .finish()
    }
}

/// What the check reads of the format: the evidence's folder, the names of a credential's files, how much of a file
/// is read and how much of it says whether it is binary, and the patterns of a credential's content with their labels.
#[derive(Deserialize)]
pub(super) struct EvidenceWords {
    folder: String,
    names: Vec<String>,
    read_limit: usize,
    binary_probe: usize,
    schemes: Vec<Scheme>,
}

#[derive(Deserialize)]
struct Scheme {
    label: String,
    pattern: String,
}

fn words() -> &'static EvidenceWords {
    &super::format().evidence
}

fn schemes() -> &'static [(String, regex::bytes::Regex)] {
    static COMPILED: OnceLock<Vec<(String, regex::bytes::Regex)>> = OnceLock::new();
    COMPILED.get_or_init(|| {
        words()
            .schemes
            .iter()
            .map(|scheme| {
                let regex = regex::bytes::Regex::new(&scheme.pattern)
                    .unwrap_or_else(|error| panic!("scheme {}: {error}", scheme.label));
                (scheme.label.clone(), regex)
            })
            .collect()
    })
}

/// The evidence's folder, relative to the dossier.
pub fn evidence_folder() -> &'static str {
    &words().folder
}

/// How many bytes of a file of the evidence the check reads.
pub fn evidence_read_limit() -> usize {
    words().read_limit
}

/// `fnmatchcase` of a pattern whose only wildcard is `*`, which the format's names are.
fn glob(pattern: &str, name: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    let (Some(first), Some(last)) = (parts.first(), parts.last()) else {
        return false;
    };
    if parts.len() == 1 {
        return name == pattern;
    }
    if name.len() < first.len() + last.len() || !name.starts_with(first) || !name.ends_with(last) {
        return false;
    }
    let mut rest = &name[first.len()..name.len() - last.len()];
    for middle in &parts[1..parts.len() - 1] {
        match rest.find(middle) {
            Some(at) => rest = &rest[at + middle.len()..],
            None => return false,
        }
    }
    true
}

/// `credenziale_in_prove`: a finding for each file of `evidence` that looks like a credential, in the order given. By
/// its name, the file's own without its folders and in lowercase, against the format's names; by its content, unless
/// a NUL in its first bytes makes it binary, against the format's patterns, in at most the format's limit of its
/// bytes. One finding a file, with every reason, names first.
pub fn credential_in_evidence(evidence: &[Evidence], project: &str) -> Vec<Finding> {
    let w = words();
    let mut out = Vec::new();
    for file in evidence {
        let unix = file.path.replace('\\', "/");
        let base = unix.rsplit('/').next().unwrap_or_default().to_lowercase();
        let mut reasons: Vec<String> = w
            .names
            .iter()
            .filter(|name| glob(name, &base))
            .map(|name| why("evidence_name", &[("name", name)]))
            .collect();
        if let Some(bytes) = &file.bytes {
            let head = &bytes[..bytes.len().min(w.read_limit)];
            if !head[..head.len().min(w.binary_probe)].contains(&0) {
                reasons.extend(
                    schemes()
                        .iter()
                        .filter(|(_, regex)| regex.is_match(head))
                        .map(|(label, _)| why("evidence_content", &[("label", label)])),
                );
            }
        }
        if !reasons.is_empty() {
            out.push(Finding::new(
                CheckId::CredentialInEvidence,
                project,
                file.path.clone(),
                &why("evidence_text", &[]),
                why("evidence", &[("reasons", &reasons.join("; "))]),
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glob_with_stars_matches_as_fnmatchcase() {
        assert!(glob("*.pem", "a.pem"));
        assert!(glob("*.pem", ".pem"));
        assert!(!glob("*.pem", "a.pem.txt"));
        assert!(glob("token*", "token"));
        assert!(glob(".netrc", ".netrc"));
        assert!(!glob(".netrc", "a.netrc"));
        assert!(glob("a*b*c", "axxbyyc"));
        assert!(!glob("a*b*c", "ac"));
    }

    /// A value is composed at run time, never written whole: the finding names the scheme and not the value, and the
    /// debug form of the file shows its length only.
    #[test]
    fn the_value_found_is_never_shown() {
        let value = ["gh", "p_", &"Z".repeat(24)].concat();
        let file = Evidence {
            path: "e/nota.txt".to_owned(),
            bytes: Some(format!("x {value}\n").into_bytes()),
        };
        let found = credential_in_evidence(std::slice::from_ref(&file), "p");
        assert_eq!(found.len(), 1);
        let shown = format!("{found:?} {file:?}");
        assert!(!shown.contains(&value[3..]), "{shown}");
    }
}

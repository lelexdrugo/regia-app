//! Compiles in the skills of the workspace's `skills/` (#224), which `init apply` and the app's guided setup install
//! (`src/setup.rs`, #928): each folder that holds a `SKILL.md`, with every file of it but Python's caches. A file added
//! to a skill is picked up here without a change to the code, and a change to any file of `skills/` builds the binary
//! again, so the skill it carries is always the one of its sources.

use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

/// The entries of `dir`, in name order.
fn sorted(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("{}: {error}", dir.display()))
        .map(|entry| entry.expect("an entry").path())
        .collect();
    paths.sort();
    paths
}

/// Every file under `dir`, by its path relative to `root` with `/`, but Python's caches.
fn files(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    for path in sorted(dir) {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a file name in UTF-8");
        if path.is_dir() {
            if name != "__pycache__" {
                files(root, &path, out);
            }
        } else if !name.ends_with(".pyc") {
            let relative: Vec<&str> = path
                .strip_prefix(root)
                .expect("under the skill")
                .components()
                .map(|part| part.as_os_str().to_str().expect("a path in UTF-8"))
                .collect();
            out.push((relative.join("/"), path));
        }
    }
}

fn main() {
    let skills = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("skills");
    // A directory: Cargo reruns this when any file in it changes, is added or goes.
    println!("cargo:rerun-if-changed={}", skills.display());
    let folders: Vec<PathBuf> = sorted(&skills)
        .into_iter()
        .filter(|path| path.join("SKILL.md").is_file())
        .collect();
    assert!(!folders.is_empty(), "no skill in {}", skills.display());
    let mut out = String::from(
        "/// A file of a skill: its path relative to the skill's folder with `/`, and its bytes.\n\
         type SkillFile = (&'static str, &'static [u8]);\n\
         /// The skills of the workspace's `skills/`: each folder's name, and its files.\n\
         const EMBEDDED_SKILLS: &[(&str, &[SkillFile])] = &[\n",
    );
    for folder in folders {
        let name = folder
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a skill's name in UTF-8");
        writeln!(out, "    ({name:?}, &[").unwrap();
        let mut list = Vec::new();
        files(&folder, &folder, &mut list);
        for (relative, path) in list {
            writeln!(
                out,
                "        ({relative:?}, include_bytes!({:?})),",
                path.display().to_string()
            )
            .unwrap();
        }
        out.push_str("    ]),\n");
    }
    out.push_str("];\n");
    let target = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("skills.rs");
    fs::write(target, out).expect("skills.rs");
}

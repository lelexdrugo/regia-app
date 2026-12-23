//! `moviola export`: the prototype's `python -m tools.moviola esporta`, with the ratified names (`--from`, `--to`,
//! `--direction`, `--output`; `--folder` for its option of the folder). It reads and writes nothing of the dossier: the
//! document goes to stdout as it is, or to the file `--output` names, with a summary in JSON on stdout. An error is the
//! catalog's sentence on stderr with exit 1, as the other commands of the moviola.
//!
//! In the prototype's order:
//! - **the project's folder**: `--folder`, else the registry's, as `consolidate` finds it; one that is not a folder is
//!   an error;
//! - **the document**: `regia_runtime::export_story`, as the app composes it: the tracker's owner and repo for the
//!   issues, by the prototype's rule; the remote of the dossier's repo for the commits, and whether each is on this
//!   machine; the catalog's words in the language the CLI speaks, the prototype's bytes in Italian.

use std::path::Path;

use regia_core::moviola::{self, ExportRequest};
use regia_i18n::{Arg, Catalog};
use serde_json::json;

use super::{project_folder_of, registry_file};

/// What `moviola export` was asked: the prototype's options, in the ratified names.
pub(crate) struct Asked<'a> {
    pub project: &'a str,
    pub registry: Option<&'a Path>,
    pub folder: Option<&'a Path>,
    pub from: Option<&'a str>,
    pub to: Option<&'a str>,
    pub direction: Option<&'a str>,
    pub output: Option<&'a Path>,
}

/// `moviola export`: the document, or the JSON of the file written; each without its last line end, which the printer
/// adds (`run`), so stdout has the document's bytes.
pub(super) fn export(asked: &Asked<'_>, catalog: &Catalog) -> Result<String, String> {
    let folder = match asked.folder.filter(|folder| !folder.as_os_str().is_empty()) {
        Some(folder) => folder.to_path_buf(),
        None => project_folder_of(
            asked.project,
            registry_file(
                asked.registry,
                std::env::var_os(moviola::registry_variable()),
            )
            .as_deref(),
            catalog,
        )?,
    };
    if !folder.is_dir() {
        return Err(catalog.message_args(
            "moviola-export-no-folder",
            &[
                ("project", Arg::Text(asked.project)),
                ("folder", Arg::Text(&folder.display().to_string())),
            ],
        ));
    }
    let tracker = regia_runtime::tracker_links().map_err(|error| error.to_string())?;
    let request = ExportRequest {
        project: asked.project,
        folder: &folder,
        from: asked.from,
        to: asked.to,
        direction: asked.direction,
    };
    let text = regia_runtime::export_story(&request, &tracker, catalog)?;
    let Some(output) = asked.output.filter(|output| !output.as_os_str().is_empty()) else {
        return Ok(text.strip_suffix('\n').unwrap_or(&text).to_owned());
    };
    write(output, &text)?;
    // The summary of the file written: the prototype's `uscita`, `sha256`, `milestone` and `byte`, in provisional names.
    let summary = moviola::export_summary(&text);
    let written = json!({
        "output": output.display().to_string(),
        "sha256": summary.sha256,
        "milestones": summary.milestones,
        "bytes": summary.bytes,
    });
    serde_json::to_string_pretty(&written).map_err(|error| error.to_string())
}

/// `scrivi`: the document's bytes, `\n` everywhere, in `output`, its folders made first.
fn write(output: &Path, text: &str) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("{}: {error}", output.display());
    if let Some(parent) = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent).map_err(failed)?;
    }
    std::fs::write(output, text.as_bytes()).map_err(failed)
}

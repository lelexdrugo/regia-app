//! The controller engine (ADR 0001, section 7).
//!
//! - [`precheck`]: from the tracker, the state and the reports on disk, what happened in each project since its
//!   last step, and whether a step has work. It reads through [`precheck::Sources`], so the prototype's cases
//!   run on fixed answers; the words of its outcome line are data of format v1, in `formats/precheck_v1.toml`.
//! - [`engine`]: the tick, [`engine::Controller::tick`], with its clock, precheck, launch surface, lock and
//!   registry injected; the words of its line, of the postponements and of the registry are data of format
//!   v1, in `formats/controller_v1.toml`.
//! - [`resident`]: the tick's host, [`resident::Resident::run`]: the controller's lock, the registry read after
//!   it, the restart, the ticks and the wait between them, the log and the state file.
//! - [`schedule`]: the scheduled operations, once a day at the first tick after their hour, as a hook before
//!   the precheck; the words of their configuration and cursors are data of format v1, in
//!   `formats/operations_v1.toml`.
//! - [`shadow`]: the shadow run's fresh copy of the state folder, so a run that launches nothing never writes
//!   the live files; [`interrupt`]: Ctrl+C for a command line's resident.
//! - [`formats`]: the texts of the format files, for whoever reads the controller's files outside this crate.

pub mod engine;
pub mod formats;
pub mod interrupt;
pub mod precheck;
pub mod resident;
pub mod resume;
pub mod schedule;
pub mod shadow;

/// An error of the tracker's configuration as the user reads it, as the CLI says it: a `tracker.json` that does not
/// match the app's anchor, with both sides and what to do, in the catalog's words and in the language the user asked
/// for, which this crate detects as the CLI does, having no settings of the app; any other error as it is. The
/// precheck's sources and the tick's folders say it (#750, #685/V2 and V3).
pub(crate) fn detected(error: &regia_core::V1Error) -> String {
    regia_i18n::config_message(
        error,
        &regia_i18n::Catalog::new(regia_i18n::Language::detect()),
    )
}

//! The texts of the controller's four format files, as this crate reads them: whoever reads its files outside it (the
//! console of `regia-runtime`) takes the words from here, not from the files of another crate's folder (#821).

/// The controller's tick, its log, its state file and its steps registry.
pub const CONTROLLER_V1: &str = include_str!("../formats/controller_v1.toml");

/// The precheck's outcome line.
pub const PRECHECK_V1: &str = include_str!("../formats/precheck_v1.toml");

/// The scheduled operations' configuration and cursors.
pub const OPERATIONS_V1: &str = include_str!("../formats/operations_v1.toml");

/// The resume of the sessions the usage limit stopped.
pub const RESUME_V1: &str = include_str!("../formats/resume_v1.toml");

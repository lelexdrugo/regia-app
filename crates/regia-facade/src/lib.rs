//! The facade between the English contract and the Python prototype (ADR 0017 §4, ADR 0001 §11). The
//! CLI's passthrough and the conformance harness both go through [`Table::python_argv`] and
//! [`Table::translate_output`]: that is what "the same table" means.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use regia_exec::{AbsolutePath, DossierPath, ExecError, Launch, Limits, Pin, Program, Search};
use serde::Deserialize;
use serde_json::{Map, Value};

/// Every file of `table/`, by name, embedded by the build script.
const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/tables.rs"));

/// The prototype's entry point, relative to the dossier.
pub const SCRIPT: &str = "tools/regia.py";

/// A command of the prototype reads the tracker and may write: generous, but bounded.
pub const PROTOTYPE_LIMITS: Limits = Limits {
    timeout: Duration::from_secs(600),
    stdout: 64 << 20,
    stderr: 4 << 20,
};

#[derive(Debug, thiserror::Error)]
pub enum FacadeError {
    #[error("the facade table does not know command `{0}`")]
    UnknownCommand(String),
    #[error("the facade table does not know argument `{argument}` of command `{command}`")]
    UnknownArgument { command: String, argument: String },
    #[error("argument `{argument}` of command `{command}` needs a value")]
    MissingValue { command: String, argument: String },
    #[error("argument `{argument}` of command `{command}` takes no value")]
    FlagWithValue { command: String, argument: String },
    #[error("command `{command}` takes no further argument, and got `{argument}`")]
    UnexpectedArgument { command: String, argument: String },
    #[error("command `{0}` has no JSON output in the facade table")]
    NoOutputShape(String),
    #[error("key `{key}` at `{path}` is not in the facade table")]
    UnknownKey { path: String, key: String },
    #[error("two keys at `{path}` translate to `{key}`")]
    KeyCollision { path: String, key: String },
    #[error("value `{value}` at `{path}` is not in the enum `{name}` of the facade table")]
    UnknownEnumValue {
        path: String,
        name: String,
        value: String,
    },
    #[error("expected {expected} at `{path}`")]
    WrongType {
        path: String,
        expected: &'static str,
    },
    #[error("`{0}` is not ported, and there is no prototype to run it")]
    NotPorted(String),
    #[error("`{0}` was sent to the prototype, and there is no prototype here")]
    NoPrototype(String),
    #[error("the prototype could not run: {0}")]
    Exec(#[from] ExecError),
    #[error("the caller's folder or the prototype's path cannot be read: {0}")]
    CallersPath(std::io::Error),
    #[error("the prototype ended without an exit code ({0})")]
    NoExitCode(String),
    #[error("the prototype printed invalid JSON: {0}")]
    BadJson(serde_json::Error),
}

/// Why a text could not be taken from the file an option names ([`Table::texts_from_files`]). Nothing has run.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TextFileError {
    #[error("{option}: {file}: {reason}")]
    Unreadable {
        option: String,
        file: String,
        reason: String,
    },
    #[error("{option}: {file} is empty")]
    Empty { option: String, file: String },
    #[error("{option}: no file named")]
    NoFile { option: String },
    #[error("{option} and {file_option} give the same text")]
    Twice { option: String, file_option: String },
}

/// A table file that does not load, or a table whose files do not fit together.
#[derive(Debug, thiserror::Error)]
#[error("facade table, {file}: {problem}")]
pub struct TableError {
    pub file: String,
    pub problem: String,
}

fn problem<T>(file: &str, problem: String) -> Result<T, TableError> {
    Err(TableError {
        file: file.to_owned(),
        problem,
    })
}

/// Where a command runs: in this binary, or on the prototype through the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    Native,
    Prototype,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TableFile {
    schema: u32,
    #[serde(default)]
    groups: BTreeMap<String, Group>,
    #[serde(default)]
    commands: BTreeMap<String, CommandEntry>,
    #[serde(default)]
    enums: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    shapes: BTreeMap<String, Shape>,
}

/// A switch of `groups.toml`: where a ported command of the group runs while the prototype exists.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    route: Engine,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CommandEntry {
    python: Vec<String>,
    group: String,
    output: Option<String>,
    #[serde(default)]
    args: BTreeMap<String, Arg>,
    #[serde(default)]
    positionals: Vec<Positional>,
}

/// An option: a new name, with a value that passes, or the whole spec.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Arg {
    Rename(String),
    Spec(ArgSpec),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ArgSpec {
    to: String,
    /// It takes no value.
    #[serde(default)]
    flag: bool,
    /// It takes every value that follows, zero or more, up to the next option.
    #[serde(default)]
    many: bool,
    /// Its value translates through this enum, from English to the prototype's.
    #[serde(rename = "enum")]
    enum_name: Option<String>,
    /// Its value is a list separated by commas, and each item translates through the enum.
    #[serde(default)]
    list: bool,
    /// Its value translates through this enum when it is one of its words, and passes as it is
    /// otherwise: a free value with a word of its own, such as `none`.
    keywords: Option<String>,
    /// It names a UTF-8 file whose text is the value of this other option of the command. The binary reads it before it
    /// chooses the engine ([`Table::texts_from_files`]), so neither engine knows the option.
    text_of: Option<String>,
}

impl Arg {
    fn to(&self) -> &str {
        match self {
            Arg::Rename(to) => to,
            Arg::Spec(spec) => &spec.to,
        }
    }

    fn flag(&self) -> bool {
        matches!(self, Arg::Spec(ArgSpec { flag: true, .. }))
    }

    fn many(&self) -> bool {
        matches!(self, Arg::Spec(ArgSpec { many: true, .. }))
    }

    fn enum_name(&self) -> Option<&str> {
        match self {
            Arg::Rename(_) => None,
            Arg::Spec(spec) => spec.enum_name.as_deref(),
        }
    }

    fn list(&self) -> bool {
        matches!(self, Arg::Spec(ArgSpec { list: true, .. }))
    }

    fn keywords(&self) -> Option<&str> {
        match self {
            Arg::Rename(_) => None,
            Arg::Spec(spec) => spec.keywords.as_deref(),
        }
    }

    fn text_of(&self) -> Option<&str> {
        match self {
            Arg::Rename(_) => None,
            Arg::Spec(spec) => spec.text_of.as_deref(),
        }
    }
}

/// A positional argument: its value passes, or translates through an enum.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Positional {
    #[serde(rename = "enum")]
    enum_name: Option<String>,
}

/// An object with known keys, or an object whose keys are an enum, or a list of a shape.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shape {
    fields: Option<BTreeMap<String, Field>>,
    key_enum: Option<String>,
    items_of: Option<String>,
    /// Keys not in `fields` pass as data instead of failing.
    #[serde(default)]
    open: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Field {
    to: String,
    #[serde(rename = "enum")]
    enum_name: Option<String>,
    /// The value is an object of this shape.
    shape: Option<String>,
    /// The value is a list of objects of this shape.
    items: Option<String>,
    /// The value is an object with data as keys and this shape as values.
    values: Option<String>,
}

/// What the table says of an option, for a check that reads the table instead of running it: whether it takes a
/// value, how many, and the enum its value translates through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionShape<'a> {
    /// It takes no value.
    pub flag: bool,
    /// It takes every value that follows, zero or more, up to the next option.
    pub many: bool,
    /// Its value translates through this enum, item by item when it is a `list`.
    pub enum_name: Option<&'a str>,
    /// Its value is a list separated by commas.
    pub list: bool,
    /// Its value translates through this enum when it is one of its words, and passes as it is otherwise.
    pub keywords: Option<&'a str>,
}

/// What the prototype printed on stdout, in English where the table says how.
pub enum Printed {
    Json(Value),
    /// Text passes as it is: the agents read `--json` and the exit code (ADR 0001 §11).
    Text(Vec<u8>),
}

/// A run of the prototype through the table.
pub struct Run {
    pub exit: u8,
    pub stdout: Printed,
    /// Its warnings and errors, as it wrote them.
    pub stderr: Vec<u8>,
}

#[derive(Debug)]
pub struct Table {
    groups: BTreeMap<String, Group>,
    commands: BTreeMap<String, CommandEntry>,
    enums: BTreeMap<String, BTreeMap<String, String>>,
    shapes: BTreeMap<String, Shape>,
    /// Each enum read backwards, from English to the prototype's, for argument values.
    reverse: BTreeMap<String, BTreeMap<String, String>>,
}

/// A word of a command's name: lowercase letters, with a hyphen only between two of them, as in
/// `compact-decisions`.
fn is_command_word(word: &str) -> bool {
    !word.is_empty()
        && word
            .split('-')
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase()))
}

fn merge<V>(
    into: &mut BTreeMap<String, V>,
    from: BTreeMap<String, V>,
    what: &str,
    file: &str,
) -> Result<(), TableError> {
    for (name, value) in from {
        if into.contains_key(&name) {
            return problem(
                file,
                format!("{what} `{name}` is defined in another file too"),
            );
        }
        into.insert(name, value);
    }
    Ok(())
}

impl Table {
    /// The table compiled into the binary.
    pub fn embedded() -> Self {
        Self::from_files(FILES.iter().copied()).unwrap_or_else(|error| panic!("{error}"))
    }

    /// The names of the files compiled into the binary.
    pub fn embedded_files() -> Vec<&'static str> {
        FILES.iter().map(|(name, _)| *name).collect()
    }

    /// The files of a table, merged and checked: a name defined twice, a reference to nothing, or an enum
    /// two values of which read the same in English is an error.
    pub fn from_files<'a>(
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Self, TableError> {
        let mut table = Table {
            groups: BTreeMap::new(),
            commands: BTreeMap::new(),
            enums: BTreeMap::new(),
            shapes: BTreeMap::new(),
            reverse: BTreeMap::new(),
        };
        for (name, text) in files {
            let file: TableFile =
                toml::from_str(text).or_else(|error| problem(name, error.to_string()))?;
            if file.schema != 1 {
                return problem(name, format!("unsupported schema {}", file.schema));
            }
            merge(&mut table.groups, file.groups, "group", name)?;
            merge(&mut table.commands, file.commands, "command", name)?;
            merge(&mut table.enums, file.enums, "enum", name)?;
            merge(&mut table.shapes, file.shapes, "shape", name)?;
        }
        table.check()?;
        Ok(table)
    }

    fn check(&mut self) -> Result<(), TableError> {
        let file = "the merged table";
        let has_enum = |name: &Option<String>| {
            name.as_ref()
                .is_none_or(|name| self.enums.contains_key(name))
        };
        let has_shape = |name: &Option<String>| {
            name.as_ref()
                .is_none_or(|name| self.shapes.contains_key(name))
        };
        for (name, command) in &self.commands {
            let words: Vec<&str> = name.split(' ').collect();
            if words.len() > 2 || !words.iter().all(|word| is_command_word(word)) {
                return problem(
                    file,
                    format!(
                        "command `{name}` is not one or two lowercase words, with hyphens only inside them"
                    ),
                );
            }
            if !self.groups.contains_key(&command.group) {
                return problem(
                    file,
                    format!(
                        "command `{name}` is in group `{}`, which does not exist",
                        command.group
                    ),
                );
            }
            if !has_shape(&command.output) || command.python.is_empty() {
                return problem(
                    file,
                    format!(
                        "command `{name}` names an output shape that does not exist, or no prototype command"
                    ),
                );
            }
            for (argument, spec) in &command.args {
                let enums = has_enum(&spec.enum_name().map(str::to_owned))
                    && has_enum(&spec.keywords().map(str::to_owned));
                if !argument.starts_with("--")
                    || argument.contains('=')
                    || !spec.to().starts_with("--")
                    || !enums
                {
                    return problem(
                        file,
                        format!(
                            "argument `{argument}` of `{name}` is not an option, or names an unknown enum"
                        ),
                    );
                }
                let text_of_nothing = spec.text_of().is_some_and(|option| {
                    let same = |of: &Arg| of.to() == spec.to() && of.text_of().is_none();
                    spec.flag() || spec.many() || !command.args.get(option).is_some_and(same)
                });
                if text_of_nothing {
                    return problem(
                        file,
                        format!("argument `{argument}` of `{name}` is the text of no option"),
                    );
                }
                if spec.flag() && spec.many() {
                    return problem(
                        file,
                        format!(
                            "argument `{argument}` of `{name}` cannot be a flag and take many values"
                        ),
                    );
                }
                if (spec.list() && spec.enum_name().is_none())
                    || (spec.keywords().is_some() && spec.enum_name().is_some())
                {
                    return problem(
                        file,
                        format!(
                            "argument `{argument}` of `{name}` has a list without an enum, or two enums"
                        ),
                    );
                }
            }
            if !command
                .positionals
                .iter()
                .all(|positional| has_enum(&positional.enum_name))
            {
                return problem(
                    file,
                    format!("a positional argument of `{name}` names an unknown enum"),
                );
            }
        }
        for (name, shape) in &self.shapes {
            let kinds = [
                shape.fields.is_some(),
                shape.key_enum.is_some(),
                shape.items_of.is_some(),
            ];
            if kinds.iter().filter(|kind| **kind).count() != 1
                || (shape.open && shape.fields.is_none())
            {
                return problem(
                    file,
                    format!(
                        "shape `{name}` needs exactly one of fields, key_enum, items_of, and only fields can be open"
                    ),
                );
            }
            if !has_enum(&shape.key_enum) || !has_shape(&shape.items_of) {
                return problem(
                    file,
                    format!("shape `{name}` refers to something that does not exist"),
                );
            }
            for (key, field) in shape.fields.iter().flatten() {
                let kinds = [
                    field.enum_name.is_some(),
                    field.shape.is_some(),
                    field.items.is_some(),
                    field.values.is_some(),
                ];
                let resolved = has_enum(&field.enum_name)
                    && has_shape(&field.shape)
                    && has_shape(&field.items)
                    && has_shape(&field.values);
                if kinds.iter().filter(|kind| **kind).count() > 1 || !resolved {
                    return problem(
                        file,
                        format!(
                            "field `{key}` of shape `{name}` refers to something that does not exist, or to two things"
                        ),
                    );
                }
            }
        }
        for (name, values) in &self.enums {
            let mut reverse = BTreeMap::new();
            for (python, english) in values {
                if reverse.insert(english.clone(), python.clone()).is_some() {
                    return problem(
                        file,
                        format!("enum `{name}` has two values that read `{english}` in English"),
                    );
                }
            }
            self.reverse.insert(name.clone(), reverse);
        }
        Ok(())
    }

    fn command(&self, command: &str) -> Result<&CommandEntry, FacadeError> {
        self.commands
            .get(command)
            .ok_or_else(|| FacadeError::UnknownCommand(command.to_owned()))
    }

    pub fn knows_command(&self, command: &str) -> bool {
        self.commands.contains_key(command)
    }

    /// Whether `command` prints JSON that the table translates, when `--json` is asked.
    pub fn has_output(&self, command: &str) -> bool {
        self.commands
            .get(command)
            .is_some_and(|entry| entry.output.is_some())
    }

    /// The names of the commands, in order: for a check that reads the table instead of running it.
    pub fn command_names(&self) -> impl Iterator<Item = &str> {
        self.commands.keys().map(String::as_str)
    }

    /// The options of `command`, by their English name, without the global `--json`; `None` for a command the
    /// table does not know.
    pub fn options(&self, command: &str) -> Option<BTreeMap<&str, OptionShape<'_>>> {
        let entry = self.commands.get(command)?;
        Some(
            entry
                .args
                .iter()
                .map(|(name, arg)| {
                    let shape = OptionShape {
                        flag: arg.flag(),
                        many: arg.many(),
                        enum_name: arg.enum_name(),
                        list: arg.list(),
                        keywords: arg.keywords(),
                    };
                    (name.as_str(), shape)
                })
                .collect(),
        )
    }

    /// The enum of each positional argument of `command`, in order, `None` for a value that passes as it is; `None`
    /// for a command the table does not know.
    pub fn positionals(&self, command: &str) -> Option<Vec<Option<&str>>> {
        let entry = self.commands.get(command)?;
        Some(
            entry
                .positionals
                .iter()
                .map(|positional| positional.enum_name.as_deref())
                .collect(),
        )
    }

    /// The English values of the enum `name`, in order; `None` for an enum the table does not have.
    pub fn enum_values(&self, name: &str) -> Option<Vec<&str>> {
        self.reverse
            .get(name)
            .map(|values| values.keys().map(String::as_str).collect())
    }

    /// The command named by the first one or two words of `argv`, the longer name first, and the rest.
    pub fn split_command<'a>(&self, argv: &'a [String]) -> Option<(String, &'a [String])> {
        if let [first, second, rest @ ..] = argv {
            let name = format!("{first} {second}");
            if self.knows_command(&name) {
                return Some((name, rest));
            }
        }
        let (first, rest) = argv.split_first()?;
        self.knows_command(first).then(|| (first.clone(), rest))
    }

    /// Where `command` runs. `native` says whether this binary implements it, `prototype` whether this
    /// machine has the prototype, and `forced` comes from `REGIA_ENGINE`. Without a choice forced, the
    /// switch of the command's group decides, and falls back to the other side when its own is not there.
    pub fn engine(
        &self,
        command: &str,
        native: bool,
        prototype: bool,
        forced: Option<Engine>,
    ) -> Result<Engine, FacadeError> {
        let entry = self.command(command)?;
        let switch = self.groups[&entry.group].route;
        let not_ported = || FacadeError::NotPorted(command.to_owned());
        match (forced, switch) {
            (Some(Engine::Prototype), _) if prototype => Ok(Engine::Prototype),
            (Some(Engine::Prototype), _) => Err(FacadeError::NoPrototype(command.to_owned())),
            (Some(Engine::Native), _) => native.then_some(Engine::Native).ok_or_else(not_ported),
            (None, Engine::Prototype) if prototype => Ok(Engine::Prototype),
            (None, Engine::Native) if native => Ok(Engine::Native),
            (None, _) if native => Ok(Engine::Native),
            (None, _) if prototype => Ok(Engine::Prototype),
            (None, _) => Err(not_ported()),
        }
    }

    /// `regia <command> <args…>` in English → the argv of `regia.py`. Options are renamed, values pass
    /// untouched unless the table names an enum for them, and the global `--json` goes first, where the
    /// prototype's parser wants it. An option that takes `many` values takes those that follow, as the
    /// prototype's `nargs="*"` does: repeating it there would keep only the last list. An option or a
    /// positional argument the table does not know is an error, and so is a value that starts with a
    /// dash, unless it is written `--name=value`: that form passes joined, the one form in which the
    /// prototype's parser takes such a value, and gives an option exactly one value.
    pub fn python_argv(&self, command: &str, args: &[String]) -> Result<Vec<String>, FacadeError> {
        let entry = self.command(command)?;
        let error = |argument: &str| (command.to_owned(), argument.to_owned());
        let mut json = false;
        let mut rest = Vec::new();
        let mut positionals = entry.positionals.iter();
        let mut args = args.iter().peekable();
        while let Some(arg) = args.next() {
            if arg == "--json" {
                json = true;
            } else if arg.starts_with("--") {
                let (name, joined) = match arg.split_once('=') {
                    Some((name, value)) => (name, Some(value)),
                    None => (arg.as_str(), None),
                };
                let spec = entry.args.get(name).ok_or_else(|| {
                    let (command, argument) = error(name);
                    FacadeError::UnknownArgument { command, argument }
                })?;
                let path = format!("{command} {name}");
                if let Some(value) = joined {
                    if spec.flag() {
                        let (command, argument) = error(name);
                        return Err(FacadeError::FlagWithValue { command, argument });
                    }
                    rest.push(format!(
                        "{}={}",
                        spec.to(),
                        self.option_value(spec, value, &path)?
                    ));
                    continue;
                }
                rest.push(spec.to().to_owned());
                if spec.many() {
                    while let Some(value) = args.next_if(|value| !value.starts_with('-')) {
                        rest.push(self.option_value(spec, value, &path)?);
                    }
                } else if !spec.flag() {
                    let value = args
                        .next()
                        .filter(|value| !value.starts_with('-'))
                        .ok_or_else(|| {
                            let (command, argument) = error(name);
                            FacadeError::MissingValue { command, argument }
                        })?;
                    rest.push(self.option_value(spec, value, &path)?);
                }
            } else {
                let Some(positional) = positionals.next().filter(|_| !arg.starts_with('-')) else {
                    let (command, argument) = error(arg);
                    return Err(FacadeError::UnexpectedArgument { command, argument });
                };
                rest.push(self.argument_value(positional.enum_name.as_deref(), arg, command)?);
            }
        }
        let json = json.then(|| "--json".to_owned());
        Ok(json
            .into_iter()
            .chain(entry.python.iter().cloned())
            .chain(rest)
            .collect())
    }

    /// `args` of `command` with the text of a file in place of each option that names one (`--objective-file <file>`
    /// becomes `--objective=<text>`), so that whichever engine answers is given the text as if it were written on the
    /// line. The joined form takes a text that starts with a dash. Line ends become `\n`, and the blanks at the end go:
    /// they are the file's, not the text's. `read` gives the bytes of a file named by the caller.
    ///
    /// # Errors
    ///
    /// A file that does not read, or with no text; and the same text asked for twice, on the line and by a file.
    pub fn texts_from_files(
        &self,
        command: &str,
        args: &[String],
        read: &dyn Fn(&str) -> std::io::Result<Vec<u8>>,
    ) -> Result<Vec<String>, TextFileError> {
        let Some(entry) = self.commands.get(command) else {
            return Ok(args.to_vec());
        };
        if entry.args.values().all(|arg| arg.text_of().is_none()) {
            return Ok(args.to_vec());
        }
        let mut out = Vec::with_capacity(args.len());
        // Each text's option, for each time it is given, and the file's option when it came from one.
        let mut given: Vec<(&str, Option<&str>)> = Vec::new();
        let mut rest = args.iter();
        while let Some(arg) = rest.next() {
            let (name, joined) = match arg.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (arg.as_str(), None),
            };
            let Some((name, spec)) = entry.args.get_key_value(name) else {
                out.push(arg.clone());
                continue;
            };
            let Some(option) = spec.text_of() else {
                given.push((name, None));
                out.push(arg.clone());
                if joined.is_none() && !spec.flag() {
                    out.extend(rest.next().cloned());
                }
                continue;
            };
            let file = joined
                .or_else(|| rest.next().map(String::as_str))
                .filter(|file| !file.is_empty())
                .ok_or_else(|| TextFileError::NoFile {
                    option: name.clone(),
                })?;
            let unreadable = |reason: String| TextFileError::Unreadable {
                option: name.clone(),
                file: file.to_owned(),
                reason,
            };
            let bytes = read(file).map_err(|error| unreadable(error.to_string()))?;
            let text = String::from_utf8(bytes).map_err(|error| unreadable(error.to_string()))?;
            let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
            let text = text.replace('\r', "\n");
            if text.trim().is_empty() {
                return Err(TextFileError::Empty {
                    option: name.clone(),
                    file: file.to_owned(),
                });
            }
            given.push((option, Some(name)));
            out.push(format!("{option}={}", text.trim_end()));
        }
        for (option, file_option) in &given {
            let times = given.iter().filter(|(other, _)| other == option).count();
            if let Some(file_option) = file_option.filter(|_| times > 1) {
                return Err(TextFileError::Twice {
                    option: (*option).to_owned(),
                    file_option: file_option.to_owned(),
                });
            }
        }
        Ok(out)
    }

    /// The value of an option: through its enum, item by item for a list, or as it is unless it is one
    /// of the words of its keywords.
    fn option_value(&self, spec: &Arg, value: &str, path: &str) -> Result<String, FacadeError> {
        if let Some(name) = spec.keywords() {
            return Ok(self.reverse[name]
                .get(value)
                .cloned()
                .unwrap_or_else(|| value.to_owned()));
        }
        if spec.list() {
            let items: Result<Vec<String>, FacadeError> = value
                .split(',')
                .map(|item| self.argument_value(spec.enum_name(), item.trim(), path))
                .collect();
            return Ok(items?.join(","));
        }
        self.argument_value(spec.enum_name(), value, path)
    }

    fn argument_value(
        &self,
        enum_name: Option<&str>,
        value: &str,
        path: &str,
    ) -> Result<String, FacadeError> {
        let Some(name) = enum_name else {
            return Ok(value.to_owned());
        };
        self.reverse[name]
            .get(value)
            .cloned()
            .ok_or_else(|| FacadeError::UnknownEnumValue {
                path: path.to_owned(),
                name: name.to_owned(),
                value: value.to_owned(),
            })
    }

    /// The prototype's JSON → the English contract.
    pub fn translate_output(&self, command: &str, value: &Value) -> Result<Value, FacadeError> {
        let entry = self.command(command)?;
        let shape = entry
            .output
            .as_deref()
            .ok_or_else(|| FacadeError::NoOutputShape(command.to_owned()))?;
        self.translate_shape(shape, value, "$")
    }

    fn translate_shape(&self, name: &str, value: &Value, path: &str) -> Result<Value, FacadeError> {
        let shape = &self.shapes[name];
        if let Some(item) = &shape.items_of {
            return self.translate_items(item, value, path);
        }
        let Value::Object(object) = value else {
            return Err(FacadeError::WrongType {
                path: path.to_owned(),
                expected: "an object",
            });
        };
        let mut output = Map::new();
        for (key, inner) in object {
            let (to, translated) = match (&shape.key_enum, &shape.fields) {
                (Some(enum_name), _) => (self.translate_enum(enum_name, key, path)?, inner.clone()),
                (None, Some(fields)) => match fields.get(key) {
                    Some(field) => (
                        field.to.clone(),
                        self.translate_field(field, inner, &format!("{path}.{key}"))?,
                    ),
                    None if shape.open => (key.clone(), inner.clone()),
                    None => {
                        return Err(FacadeError::UnknownKey {
                            path: path.to_owned(),
                            key: key.clone(),
                        });
                    }
                },
                (None, None) => unreachable!("a checked shape has fields, key_enum or items_of"),
            };
            if output.insert(to.clone(), translated).is_some() {
                return Err(FacadeError::KeyCollision {
                    path: path.to_owned(),
                    key: to,
                });
            }
        }
        Ok(Value::Object(output))
    }

    fn translate_field(
        &self,
        field: &Field,
        value: &Value,
        path: &str,
    ) -> Result<Value, FacadeError> {
        if value.is_null() {
            return Ok(Value::Null);
        }
        if let Some(enum_name) = &field.enum_name {
            let Value::String(text) = value else {
                return Err(FacadeError::WrongType {
                    path: path.to_owned(),
                    expected: "a string",
                });
            };
            return self
                .translate_enum(enum_name, text, path)
                .map(Value::String);
        }
        if let Some(shape) = &field.shape {
            return self.translate_shape(shape, value, path);
        }
        if let Some(item) = &field.items {
            return self.translate_items(item, value, path);
        }
        if let Some(values) = &field.values {
            let Value::Object(object) = value else {
                return Err(FacadeError::WrongType {
                    path: path.to_owned(),
                    expected: "an object",
                });
            };
            let mut output = Map::new();
            for (key, inner) in object {
                let inner_path = format!("{path}[{key}]");
                output.insert(
                    key.clone(),
                    self.translate_shape(values, inner, &inner_path)?,
                );
            }
            return Ok(Value::Object(output));
        }
        Ok(value.clone())
    }

    fn translate_items(
        &self,
        shape: &str,
        value: &Value,
        path: &str,
    ) -> Result<Value, FacadeError> {
        let Value::Array(items) = value else {
            return Err(FacadeError::WrongType {
                path: path.to_owned(),
                expected: "a list",
            });
        };
        items
            .iter()
            .enumerate()
            .map(|(i, item)| self.translate_shape(shape, item, &format!("{path}[{i}]")))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array)
    }

    fn translate_enum(&self, name: &str, value: &str, path: &str) -> Result<String, FacadeError> {
        self.enums
            .get(name)
            .and_then(|values| values.get(value))
            .cloned()
            .ok_or_else(|| FacadeError::UnknownEnumValue {
                path: path.to_owned(),
                name: name.to_owned(),
                value: value.to_owned(),
            })
    }

    /// Runs `command` on the prototype and carries back its exit code, its stderr, and its stdout: JSON
    /// translated when `--json` was asked and the command has an output shape, even on a refusal, and
    /// text as it is otherwise.
    pub fn run_prototype(
        &self,
        prototype: &PythonPrototype,
        command: &str,
        args: &[String],
    ) -> Result<Run, FacadeError> {
        let args = &if keeps_folders_as_written(command) {
            let here = std::env::current_dir().map_err(FacadeError::CallersPath)?;
            absolute_folders(command, args, &here)
        } else {
            args.to_vec()
        };
        let argv = self.python_argv(command, args)?;
        let json = argv.first().is_some_and(|arg| arg == "--json")
            && self.command(command)?.output.is_some();
        let output = if reads_the_callers_folder(command, args) {
            prototype.launch_in_callers_folder(&argv)?
        } else {
            prototype.launch(&argv)?
        }
        .run()?;
        let exit = output
            .status
            .code()
            .and_then(|code| u8::try_from(code).ok())
            .ok_or_else(|| FacadeError::NoExitCode(output.status.to_string()))?;
        let stdout = if json && !output.stdout.trim_ascii().is_empty() {
            let value = serde_json::from_slice(&output.stdout).map_err(FacadeError::BadJson)?;
            Printed::Json(self.translate_output(command, &value)?)
        } else {
            Printed::Text(output.stdout)
        };
        Ok(Run {
            exit,
            stdout,
            stderr: output.stderr,
        })
    }
}

/// Whether the prototype's answer to `command` depends on the folder it starts in, which must then be the caller's, so
/// that a relative path means what it means to the caller (#908, which went through every argument of the table):
/// - `path` with no `--project` resolves a reference in the working folder, as the native `path` does (#448/V3, #701);
/// - `compact-decisions` with no `--project` takes the working folder for the dossier, and a relative `--folder` from
///   it, which wins over `--project`: always started there, since with `--project` alone it reads no folder at all;
/// - `lighten` resolves a relative worktree and `--external-target` from it, and `task archive-children` a relative
///   `--moves-file`;
/// - `comment` and `task new` read a relative `--body-file` there;
/// - `checkpoint` and `step finish` take a relative `--folder` from it for the dossier (their `--file` is relative to
///   the dossier, and the names of `--reports-processed` to its reports, whatever the folder);
/// - `init derive` and `init apply` write a relative `--destination` there.
///
/// Every other command is started in the dossier's root: none of them reads a path of the caller. Neither do these when
/// started in the caller's folder, apart from that path: they ask `gh` for an explicit repository, `git` for an
/// explicit folder, and find their state, configuration and modules from the environment and the script's own path,
/// which the facade names in full. `project new --folder` is the exception: see [`absolute_folders`]. The conformance
/// harness and the recorder read the same rule.
pub fn reads_the_callers_folder(command: &str, args: &[String]) -> bool {
    let has = |name: &str| {
        args.iter().any(|arg| {
            arg == name
                || arg
                    .strip_prefix(name)
                    .is_some_and(|rest| rest.starts_with('='))
        })
    };
    match command {
        "path" => !has("--project"),
        "compact-decisions" | "lighten" | "task archive-children" => true,
        "comment" | "task new" => has("--body-file"),
        "checkpoint" | "step finish" => has("--folder"),
        "init derive" | "init apply" => has("--destination"),
        _ => false,
    }
}

/// The commands with an option whose value the prototype keeps as it is written, so that a relative one would mean
/// another folder to whoever reads it later: `project new --folder`, which the registry records (#908).
const FOLDERS_KEPT_AS_WRITTEN: [(&str, &str); 1] = [("project new", "--folder")];

/// Whether `command` has an option that [`absolute_folders`] makes absolute.
pub fn keeps_folders_as_written(command: &str) -> bool {
    FOLDERS_KEPT_AS_WRITTEN
        .iter()
        .any(|(name, _)| *name == command)
}

/// `args` with the value of each option of [`FOLDERS_KEPT_AS_WRITTEN`] made absolute against `here`, the caller's
/// folder, in both forms, `--folder dir` and `--folder=dir`; every other argument as it is. The prototype is not
/// started in the caller's folder for such a command: it would scaffold the right folder and record the relative
/// path, which the commands started in the dossier's root would then read from there. An empty value, an absolute
/// one and a value that starts with a dash stay as they are: the prototype and the table judge them.
pub fn absolute_folders(command: &str, args: &[String], here: &Path) -> Vec<String> {
    let Some((_, option)) = FOLDERS_KEPT_AS_WRITTEN
        .iter()
        .find(|(name, _)| *name == command)
    else {
        return args.to_vec();
    };
    let absolute = |value: &str| absolute_folder(value, here);
    let mut out = Vec::with_capacity(args.len());
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == option {
            out.push(arg.clone());
            out.extend(args.next().map(|value| absolute(value)));
        } else if let Some(value) = arg
            .strip_prefix(option)
            .and_then(|rest| rest.strip_prefix('='))
        {
            out.push(format!("{option}={}", absolute(value)));
        } else {
            out.push(arg.clone());
        }
    }
    out
}

/// A folder as [`absolute_folders`] writes it: absolute against `here`, the caller's folder; an empty value, an absolute
/// one and one that starts with a dash as they are. The native `project new` records its `--folder` by the same rule, so
/// the registry holds the same path whichever engine wrote it (#908/V4 of the dossier).
pub fn absolute_folder(value: &str, here: &Path) -> String {
    if value.is_empty() || value.starts_with('-') || Path::new(value).is_absolute() {
        return value.to_owned();
    }
    std::path::absolute(here.join(value))
        .map_or_else(|_| value.to_owned(), |path| path.display().to_string())
}

/// Where the prototype lives: `tools/regia.py` of the dossier.
pub struct PythonPrototype {
    pub dossier: PathBuf,
    pub script: PathBuf,
    /// An absolute path, or a name to look up; without it, the search finds `python` or `python3`.
    interpreter: Option<String>,
}

impl PythonPrototype {
    pub fn in_dossier(dossier: &Path, interpreter: Option<String>) -> Self {
        Self {
            dossier: dossier.to_path_buf(),
            script: dossier.join("tools").join("regia.py"),
            interpreter,
        }
    }

    /// The prototype of `dossier`, if there is a dossier and it has the prototype's entry point.
    pub fn find(dossier: Option<&Path>, interpreter: Option<String>) -> Option<Self> {
        let prototype = Self::in_dossier(dossier?, interpreter);
        prototype.script.is_file().then_some(prototype)
    }

    /// The interpreter at its absolute path: the one named at construction, or the search's.
    pub fn interpreter(&self) -> Result<Pin, FacadeError> {
        Ok(match &self.interpreter {
            Some(name) => Pin::named(Program::Python, Path::new(name), &Search::of_this_process())?,
            None => Pin::resolve(Program::Python)?,
        })
    }

    /// The prototype on `argv`, started from the root of the dossier through `regia-exec`: an
    /// absolute interpreter, the environment of [`Program::Python`] and [`prototype_env`], and limits.
    pub fn launch(&self, argv: &[String]) -> Result<Launch, FacadeError> {
        let script = DossierPath::parse(SCRIPT).map_err(ExecError::from)?;
        let args = regia_exec::python::prototype(&script, argv).map_err(ExecError::from)?;
        let dossier = std::path::absolute(&self.dossier).map_err(FacadeError::CallersPath)?;
        Ok(prototype_env(
            self.interpreter()?.launch(args, &dossier),
            &dossier,
        ))
    }

    /// As [`launch`](Self::launch), but started in the folder of the caller, with the script named in full: for
    /// the commands that read their working folder (see `reads_the_callers_folder`).
    pub fn launch_in_callers_folder(&self, argv: &[String]) -> Result<Launch, FacadeError> {
        let here = std::env::current_dir().map_err(FacadeError::CallersPath)?;
        let script = std::path::absolute(&self.script).map_err(FacadeError::CallersPath)?;
        let script = AbsolutePath::new(&script).map_err(ExecError::from)?;
        let args = regia_exec::python::prototype_at(&script, argv).map_err(ExecError::from)?;
        let dossier = std::path::absolute(&self.dossier).map_err(FacadeError::CallersPath)?;
        Ok(prototype_env(
            self.interpreter()?.launch(args, &here),
            &dossier,
        ))
    }
}

/// Windows' variable that keeps the working folder out of the search for a program named without a folder.
pub const NO_WORKING_FOLDER_IN_EXE_SEARCH: &str = "NoDefaultCurrentDirectoryInExePath";

/// The prototype's process as the facade starts it, wherever it starts (#908/V5 and V6 of the dossier), with its limits:
/// - the dossier's variable holds `dossier` made absolute: the prototype resolves a relative value against the folder it
///   starts in, the dossier's root or the caller's, and the binary resolved it against the caller's, so a relative
///   value would name another folder, or none;
/// - on Windows, [`NO_WORKING_FOLDER_IN_EXE_SEARCH`]: the prototype's `subprocess` starts `gh` and `git` by their bare
///   names, and Windows looks for such a name in the working folder before `PATH`. With the variable in the process's
///   own environment it does not, so a `gh.exe` in the caller's folder, or in the dossier's, never runs in place of the
///   one on `PATH`; tried with a harmless executable in that folder, for Python's `subprocess` too.
///
/// The recorder starts the prototype through it as well, so a recording is made as the binary would run it.
pub fn prototype_env(launch: Launch, dossier: &Path) -> Launch {
    let launch = launch
        .env(&regia_identity::prototype_env_var("HOME"), dossier)
        .limits(PROTOTYPE_LIMITS);
    if cfg!(windows) {
        launch.env(NO_WORKING_FOLDER_IN_EXE_SEARCH, "1")
    } else {
        launch
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|arg| (*arg).to_owned()).collect()
    }

    #[test]
    fn data_used_as_keys_is_never_translated() {
        let input = json!({"per_progetto": {"pronti": {"Approvato": 1, "—": 2}}});
        let output = Table::embedded().translate_output("brief", &input).unwrap();
        assert_eq!(
            output,
            json!({"by_project": {"pronti": {"approved": 1, "unset": 2}}})
        );
    }

    #[test]
    fn it_fails_closed_on_unknown_keys_and_values() {
        let table = Table::embedded();
        let key = table.translate_output("brief", &json!({"chiave_nuova": 1}));
        assert!(matches!(key, Err(FacadeError::UnknownKey { .. })));
        let value = table.translate_output("brief", &json!({"in_corso": [{"stato": "Boh"}]}));
        assert!(matches!(value, Err(FacadeError::UnknownEnumValue { .. })));
        let lock = table.translate_output(
            "lock renew",
            &json!({"ok": false, "stato": "altrui", "nuova": 1}),
        );
        assert!(matches!(lock, Err(FacadeError::UnknownKey { .. })));
    }

    #[test]
    fn null_fields_stay_null() {
        let input = json!({"pronti": [{"stato": null, "maturita": null, "sblocca": null}]});
        let output = Table::embedded().translate_output("brief", &input).unwrap();
        assert_eq!(
            output,
            json!({"ready": [{"status": null, "maturity": null, "unblocks": null}]})
        );
    }

    #[test]
    fn local_machine_sections_translate_too() {
        let input = json!({
            "controller": {
                "ultimo_giro": "t", "vecchio": false,
                "budget": {"giri": 3, "da": "t", "motivo": "m", "allarme": true},
                "da_aprire": [{"nome": "n", "giorno": "g", "esito": "e", "cartella": "c", "prompt": "p", "motivo": "m", "tentativi": 2}],
                "da_riprendere": [{
                    "progetto": "x", "sessione": "s", "riprende": "t", "come": "c", "comando_orca": "o", "motivo": "m",
                    "cartella": "c", "origine": "o", "adapter": "a", "agente": "g", "sessione_orca": "so", "transcript": "t",
                }],
            },
            "dossier": [{"progetto": "x", "cartella": "c", "problema": "non-pushati", "branch": "b", "avanti": 1}],
            "fuori_dal_tracker": {"x": {"totale": 1, "altre": 0, "voci": [{"controllo": "commento-dopo-chiusura", "progetto": "x", "dove": "d", "testo": "t", "perche": "p"}]}},
        });
        let output = Table::embedded().translate_output("brief", &input).unwrap();
        assert_eq!(output["dossier"][0]["problem"], "not_pushed");
        assert_eq!(output["outside_tracker"]["x"]["items"][0]["why"], "p");
        // A finding's check is `check`'s, by the contract's id (#450).
        assert_eq!(
            output["outside_tracker"]["x"]["items"][0]["check"],
            "comment-after-close"
        );
        assert_eq!(output["controller"]["stale"], false);
        assert_eq!(output["controller"]["to_open"][0]["attempts"], 2);
        assert_eq!(output["controller"]["to_resume"][0]["host_session"], "so");
        assert_eq!(output["controller"]["to_resume"][0]["host_command"], "o");
        assert_eq!(output["controller"]["to_resume"][0]["surface"], "a");
        assert_eq!(output["controller"]["to_resume"][0]["service"], "g");
        assert_eq!(output["controller"]["budget"]["alarm"], true);
    }

    /// The last standup (#605): its outcome through the prototype's `STANDUP_ESITI`, every value of it, and `audio`,
    /// null unless the standup is done; an outcome the table does not know fails closed. The folders are made up.
    #[test]
    fn the_standup_translates_with_its_outcome() {
        let table = Table::embedded();
        let done = json!({"standup": {"data": "2026-01-09", "esito": "fatto", "cartella": "/fake/standup/2026-01-09", "audio": "/fake/standup/2026-01-09/standup.mp3"}});
        assert_eq!(
            table.translate_output("brief", &done).unwrap(),
            json!({"standup": {"date": "2026-01-09", "outcome": "done", "folder": "/fake/standup/2026-01-09", "audio": "/fake/standup/2026-01-09/standup.mp3"}})
        );
        let failed = [
            ("controlli-falliti", "checks_failed"),
            ("sintesi-fallita", "summary_failed"),
            ("copione-fallito", "script_failed"),
            ("raccolta-fallita", "collection_failed"),
            ("saltato-budget", "skipped_for_budget"),
        ];
        assert_eq!(
            table.enums["standup_outcome"].len(),
            failed.len() + 1,
            "the six outcomes of the prototype"
        );
        for (python, english) in failed {
            let input = json!({"standup": {"data": "2026-01-09", "esito": python, "cartella": "/fake/standup/2026-01-09", "audio": null}});
            let output = table.translate_output("brief", &input).unwrap();
            assert_eq!(
                (&output["standup"]["outcome"], &output["standup"]["audio"]),
                (&json!(english), &Value::Null),
                "{python}"
            );
        }
        let unknown = json!({"standup": {"data": "2026-01-09", "esito": "rimandato", "cartella": "/fake/standup/2026-01-09", "audio": null}});
        assert!(matches!(
            table.translate_output("brief", &unknown),
            Err(FacadeError::UnknownEnumValue { .. })
        ));
    }

    /// Codex's token warning (#550): a sentence in the prototype's language, which passes as data under the
    /// contract's name.
    #[test]
    fn the_codex_token_warning_passes_as_data() {
        let warning = "token scade tra 2 giorni (il 12/01 10:00): fai girare Codex per rinnovarlo";
        assert_eq!(
            Table::embedded()
                .translate_output("brief", &json!({"token_codex": warning}))
                .unwrap(),
            json!({"codex_token": warning})
        );
    }

    /// The scheduled chats of today that did not start because the one before has no closing file (#209): the
    /// controller's block has the list whenever it is there, empty or not, by the ratified names.
    #[test]
    fn the_controller_s_chats_held_by_the_previous_one_translate() {
        let table = Table::embedded();
        let held = json!({"controller": {
            "ultimo_giro": "t", "vecchio": false, "budget": null, "da_aprire": [], "da_riprendere": [],
            "precedente_aperta": [{"nome": "giornalieri", "giorno": "2026-01-10", "aperta_dal": "2026-01-09T08:00:00Z"}],
        }});
        let output = table.translate_output("brief", &held).unwrap();
        assert_eq!(
            output["controller"]["held_by_previous"],
            json!([{"name": "giornalieri", "day": "2026-01-10", "open_since": "2026-01-09T08:00:00Z"}])
        );
        assert!(output["controller"].get("precedente_aperta").is_none());
        assert_eq!(output["controller"]["last_round"], "t");
        let none = json!({"controller": {"ultimo_giro": "t", "vecchio": false, "budget": null, "da_aprire": [], "precedente_aperta": [], "da_riprendere": [{"progetto": "x"}]}});
        assert_eq!(
            table.translate_output("brief", &none).unwrap()["controller"]["held_by_previous"],
            json!([])
        );
        let unknown = json!({"controller": {"precedente_aperta": [{"nome": "giornalieri", "chiave_nuova": 1}]}});
        assert!(matches!(
            table.translate_output("brief", &unknown),
            Err(FacadeError::UnknownKey { .. })
        ));
    }

    /// A product repo without its clone says whether the registry declares where the clone is (#646): the prototype's
    /// `sede` is the contract's `location_declared`.
    #[test]
    fn a_product_without_its_clone_says_whether_the_registry_declares_the_place() {
        let input = json!({"dossier": [{
            "progetto": "x", "cartella": "/fake/x", "problema": "prodotto-senza-clone", "branch": null, "avanti": null, "repo": "o/r", "sede": true, "dettaglio": "d",
        }]});
        let output = Table::embedded().translate_output("brief", &input).unwrap();
        assert_eq!(
            (
                &output["dossier"][0]["problem"],
                &output["dossier"][0]["location_declared"]
            ),
            (&json!("product_without_clone"), &json!(true))
        );
        assert!(output["dossier"][0].get("sede").is_none());
        assert_eq!(output["dossier"][0]["folder"], "/fake/x");
    }

    /// `project set --json --dry-run` as the prototype prints it, with no `--locations`: its output has the key of the
    /// locations whenever it runs, an empty map when the registry has none. Synthetic.
    #[test]
    fn project_set_translates_the_locations_it_always_prints() {
        let python = json!({
            "progetto": "beta", "obiettivo": 2, "repo": "example/beta-dossier", "prodotti": [], "sedi": {},
            "wip": null, "priorita": null, "scritto": false, "commento": null,
        });
        let output = Table::embedded()
            .translate_output("project set", &python)
            .unwrap();
        assert_eq!(
            output,
            json!({
                "project": "beta", "objective": 2, "repo": "example/beta-dossier", "products": [], "locations": {},
                "wip": null, "priority": null, "written": false, "comment": null,
            })
        );
    }

    /// `--locations` is the prototype's `--sedi`, its value data with the aliases in it, and `none` its word for none;
    /// the map of the locations keeps its repos as keys, and `agents_md`, there with `--products`, translates its
    /// outcome and its action and keeps its reason as data. Synthetic.
    #[test]
    fn project_set_takes_locations_and_reports_the_products_line() {
        let table = Table::embedded();
        assert_eq!(
            table
                .python_argv(
                    "project set",
                    &strings(&[
                        "--project",
                        "x",
                        "--locations",
                        "o/a=radice/a, o/b=progetti/b"
                    ])
                )
                .unwrap(),
            strings(&[
                "progetto",
                "set",
                "--progetto",
                "x",
                "--sedi",
                "o/a=radice/a, o/b=progetti/b"
            ])
        );
        assert_eq!(
            table
                .python_argv(
                    "project set",
                    &strings(&["--project", "x", "--locations=none"])
                )
                .unwrap(),
            strings(&["progetto", "set", "--progetto", "x", "--sedi=nessuna"])
        );
        let python = json!({
            "progetto": "x", "obiettivo": 1, "repo": null, "prodotti": ["o/a"], "sedi": {"o/a": "radice/a"},
            "wip": 2, "priorita": 1, "scritto": true, "commento": null,
            "agents_md": {"file": "/fake/x/AGENTS.md", "esito": "riallineato", "azione": "sostituita", "motivo": null},
        });
        let output = table.translate_output("project set", &python).unwrap();
        assert_eq!(output["locations"], json!({"o/a": "radice/a"}));
        assert_eq!(
            output["agents_md"],
            json!({"file": "/fake/x/AGENTS.md", "outcome": "realigned", "action": "replaced", "reason": null})
        );
        for (python, english) in [
            ("riallineato", "realigned"),
            ("invariato", "unchanged"),
            ("dry-run", "dry_run"),
            ("non-scritto", "not_written"),
        ] {
            let value = json!({"agents_md": {"file": null, "esito": python, "azione": null, "motivo": "m"}});
            assert_eq!(
                table.translate_output("project set", &value).unwrap()["agents_md"],
                json!({"file": null, "outcome": english, "action": null, "reason": "m"}),
                "{python}"
            );
        }
        let unknown =
            json!({"agents_md": {"file": null, "esito": "boh", "azione": null, "motivo": null}});
        assert!(matches!(
            table.translate_output("project set", &unknown),
            Err(FacadeError::UnknownEnumValue { .. })
        ));
    }

    /// `projects` names the locations of a registry as the block writes them, their text, the word for none included.
    #[test]
    fn projects_read_the_locations_as_written() {
        let python = json!([
            {"id": "x", "obiettivo": 1, "titolo": "t", "stato": null, "sedi": "o/a=radice/a", "repo": null, "prodotti": []},
            {"id": "y", "obiettivo": 2, "titolo": "u", "stato": null, "sedi": "nessuna", "repo": null, "prodotti": []},
        ]);
        let output = Table::embedded()
            .translate_output("projects", &python)
            .unwrap();
        assert_eq!(
            (&output[0]["locations"], &output[1]["locations"]),
            (&json!("o/a=radice/a"), &json!("nessuna"))
        );
        assert!(output[0].get("sedi").is_none());
    }

    #[test]
    fn arguments_translate_and_values_do_not() {
        let table = Table::embedded();
        assert!(matches!(
            table.python_argv("brief", &strings(&["--json", "--strana"])),
            Err(FacadeError::UnknownArgument { .. })
        ));
        assert!(matches!(
            table.python_argv("brief", &strings(&["--project", "--json"])),
            Err(FacadeError::MissingValue { .. })
        ));
        assert_eq!(
            table
                .python_argv("brief", &strings(&["--json", "--project", "alpha"]))
                .unwrap(),
            ["--json", "brief", "--progetto", "alpha"]
        );
        // `--json` goes first wherever it was written, and a project called like an enum value stays.
        let renew = strings(&["alpha", "--holder", "ready", "--ttl", "60", "--json"]);
        assert_eq!(
            table.python_argv("lock renew", &renew).unwrap(),
            [
                "--json",
                "lock",
                "rinnova",
                "alpha",
                "--proprietario",
                "ready",
                "--ttl",
                "60"
            ]
        );
    }

    /// `--reports-processed a b` is one list for the prototype's `nargs="*"`, which would keep only the
    /// last of two repeated options; no value is a list too.
    #[test]
    fn an_option_with_many_values_takes_those_that_follow() {
        let table = Table::embedded();
        let argv = strings(&[
            "--project",
            "alpha",
            "--reports-processed",
            "a.md",
            "b.md",
            "--no-push",
            "--json",
        ]);
        assert_eq!(
            table.python_argv("step finish", &argv).unwrap(),
            [
                "--json",
                "passo",
                "fine",
                "--progetto",
                "alpha",
                "--report-elaborati",
                "a.md",
                "b.md",
                "--no-push"
            ]
        );
        let empty = strings(&["--reports-processed", "--project", "alpha"]);
        assert_eq!(
            table.python_argv("step finish", &empty).unwrap(),
            ["passo", "fine", "--report-elaborati", "--progetto", "alpha"]
        );
        let both = "schema = 1\n[commands.x]\npython = [\"x\"]\ngroup = \"reads\"\n[commands.x.args]\n\"--y\" = { to = \"--y\", flag = true, many = true }\n";
        let files = [FILES.to_vec(), vec![("x.toml", both)]].concat();
        assert!(
            Table::from_files(files)
                .unwrap_err()
                .problem
                .contains("many values")
        );
    }

    /// `--name=value` carries a value that starts with a dash, joined, as the prototype's parser takes
    /// it; the value still goes through its enum, and a flag takes none (#440/V10).
    #[test]
    fn a_joined_value_passes_joined_and_may_start_with_a_dash() {
        let table = Table::embedded();
        let body = strings(&["12", "--body=- a list item", "--json"]);
        assert_eq!(
            table.python_argv("comment", &body).unwrap(),
            ["--json", "commento", "12", "--corpo=- a list item"]
        );
        let status = strings(&["--project=alpha", "--title", "t", "--status=approved"]);
        assert_eq!(
            table.python_argv("task new", &status).unwrap(),
            [
                "task",
                "new",
                "--progetto=alpha",
                "--titolo",
                "t",
                "--stato=Approvato"
            ]
        );
        let empty = strings(&["12", "--body="]);
        assert_eq!(
            table.python_argv("comment", &empty).unwrap(),
            ["commento", "12", "--corpo="]
        );
        let flag = table.python_argv("comment", &strings(&["12", "--on-behalf-of-owner=yes"]));
        assert!(matches!(flag, Err(FacadeError::FlagWithValue { .. })));
        assert!(matches!(
            table.python_argv("comment", &strings(&["12", "--body", "-x"])),
            Err(FacadeError::MissingValue { .. })
        ));
        let refused = table.python_argv("task new", &strings(&["--status=pronto"]));
        assert!(matches!(refused, Err(FacadeError::UnknownEnumValue { .. })));
        let reports = strings(&["--project", "alpha", "--reports-processed=-odd.md"]);
        assert_eq!(
            table.python_argv("step finish", &reports).unwrap(),
            [
                "passo",
                "fine",
                "--progetto",
                "alpha",
                "--report-elaborati=-odd.md"
            ]
        );
    }

    /// A list of statuses translates item by item, and a keyword translates only when it is one.
    #[test]
    fn lists_and_keywords_translate_their_items() {
        let table = Table::embedded();
        let list = strings(&["--status", "approved, in_progress", "--project", "alpha"]);
        assert_eq!(
            table.python_argv("task list", &list).unwrap(),
            [
                "task",
                "list",
                "--stato",
                "Approvato,In corso",
                "--progetto",
                "alpha"
            ]
        );
        assert!(
            table
                .python_argv("task list", &strings(&["--status", "approved,Fatto"]))
                .is_err()
        );
        let none = strings(&["--project", "alpha", "--products", "none"]);
        assert_eq!(
            table.python_argv("project set", &none).unwrap(),
            [
                "progetto",
                "set",
                "--progetto",
                "alpha",
                "--prodotti",
                "nessuno"
            ]
        );
        let repos = strings(&["--project", "alpha", "--products", "o/a,o/b"]);
        assert_eq!(
            table.python_argv("project set", &repos).unwrap()[5],
            "o/a,o/b"
        );
        let both = "schema = 1\n[commands.x]\npython = [\"x\"]\ngroup = \"reads\"\n[commands.x.args]\n\"--y\" = { to = \"--y\", list = true }\n";
        assert!(
            Table::from_files([FILES.to_vec(), vec![("x.toml", both)]].concat())
                .unwrap_err()
                .problem
                .contains("list")
        );
    }

    /// Each command of the tracker reaches the prototype's argv: the subcommands, their options, their
    /// positional values and their flags.
    #[test]
    fn the_tracker_commands_build_the_prototype_argv() {
        let table = Table::embedded();
        let cases: &[(&str, &[&str], &[&str])] = &[
            ("projects", &["--json"], &["--json", "progetti"]),
            ("setup", &[], &["setup"]),
            (
                "task status",
                &["12", "done", "--comment", "c", "--on-behalf-of-owner"],
                &[
                    "task",
                    "stato",
                    "12",
                    "Fatto",
                    "--commento",
                    "c",
                    "--per-conto-del-titolare",
                ],
            ),
            (
                "task block",
                &["12", "--by", "3,#4"],
                &["task", "blocca", "12", "--da", "3,#4"],
            ),
            (
                "task unblock",
                &[
                    "12", "--by", "3", "--reason", "r", "--role", "worker", "--json",
                ],
                &[
                    "--json", "task", "sblocca", "12", "--da", "3", "--motivo", "r", "--ruolo",
                    "worker",
                ],
            ),
            ("task parent", &["12", "3"], &["task", "padre", "12", "3"]),
            (
                "task move",
                &["12", "--project", "beta", "--parent", "7"],
                &["task", "sposta", "12", "--progetto", "beta", "--padre", "7"],
            ),
            (
                "task show",
                &[
                    "12",
                    "--comments",
                    "--since",
                    "2026-01-09T00:00:00Z",
                    "--short",
                ],
                &[
                    "task",
                    "show",
                    "12",
                    "--commenti",
                    "--dal",
                    "2026-01-09T00:00:00Z",
                    "--breve",
                ],
            ),
            (
                "task list",
                &[
                    "--ready",
                    "--waiting-on-owner",
                    "--objectives",
                    "--include-closed",
                    "--order",
                    "graph",
                ],
                &[
                    "task",
                    "list",
                    "--pronti",
                    "--aspetta-me",
                    "--obiettivi",
                    "--anche-chiusi",
                    "--ordine",
                    "grafo",
                ],
            ),
            (
                "plan",
                &["--root", "1", "--mermaid", "--max-nodes", "5"],
                &["piano", "--radice", "1", "--mermaid", "--max-nodi", "5"],
            ),
            (
                "project new",
                &[
                    "--id",
                    "x",
                    "--title",
                    "t",
                    "--objective",
                    "o",
                    "--definition-of-done",
                    "d",
                    "--mandate",
                    "m",
                    "--auto-defaults",
                    "no",
                    "--color",
                    "aaaaaa",
                    "--folder",
                    "f",
                ],
                &[
                    "progetto",
                    "new",
                    "--id",
                    "x",
                    "--titolo",
                    "t",
                    "--obiettivo",
                    "o",
                    "--fatto",
                    "d",
                    "--mandato",
                    "m",
                    "--default-automatici",
                    "no",
                    "--colore",
                    "aaaaaa",
                    "--cartella",
                    "f",
                ],
            ),
            (
                "project mirror",
                &["--dry-run", "--pause", "0"],
                &["progetto", "riempi", "--dry-run", "--pausa", "0"],
            ),
            ("init", &["--json"], &["--json", "init"]),
            (
                "init plan",
                &["--owner", "o", "--project-title", "P"],
                &["init", "piano", "--owner", "o", "--progetto-titolo", "P"],
            ),
            (
                "init derive",
                &["--destination", "d", "--overwrite"],
                &["init", "ricava", "--destinazione", "d", "--sovrascrivi"],
            ),
            (
                "init apply",
                &["--dry-run", "--json"],
                &["--json", "init", "applica", "--a-secco"],
            ),
        ];
        for (command, args, python) in cases {
            assert_eq!(
                table.python_argv(command, &strings(args)).unwrap(),
                *python,
                "{command}"
            );
        }
        let (command, _) = table
            .split_command(&strings(&["init", "apply", "--dry-run"]))
            .unwrap();
        assert_eq!(command, "init apply");
        assert!(
            table
                .python_argv("init", &strings(&["--owner", "o"]))
                .is_err(),
            "options belong to `init plan`"
        );
    }

    /// Every shape of the table that lists its keys refuses one it does not list, and an open shape lets
    /// it through as data: each shape has its negative control, whether or not a case reaches it.
    #[test]
    fn every_shape_fails_closed_on_an_unknown_key() {
        let table = Table::embedded();
        let unknown = json!({"chiave_nuova": 1});
        for (name, shape) in &table.shapes {
            let item = shape.items_of.as_ref().map(|item| &table.shapes[item]);
            let value = if item.is_some() {
                json!([unknown])
            } else {
                unknown.clone()
            };
            let output = table.translate_shape(name, &value, "$");
            if shape.open || item.is_some_and(|item| item.open) {
                assert_eq!(output.unwrap(), value, "{name} is open");
            } else if shape.key_enum.is_some() {
                assert!(
                    matches!(output, Err(FacadeError::UnknownEnumValue { .. })),
                    "{name}: {output:?}"
                );
            } else {
                assert!(
                    matches!(output, Err(FacadeError::UnknownKey { .. })),
                    "{name}: {output:?}"
                );
            }
        }
        assert!(
            table.shapes.len() >= 50,
            "only {} shapes",
            table.shapes.len()
        );
    }

    #[test]
    fn positional_values_translate_through_their_enum() {
        let table = Table::embedded();
        assert_eq!(
            table
                .python_argv("task maturity", &strings(&["3", "ready"]))
                .unwrap(),
            ["task", "maturita", "3", "pronto"]
        );
        assert_eq!(
            table
                .python_argv("task maturity", &strings(&["3", "draft"]))
                .unwrap(),
            ["task", "maturita", "3", "abbozzo"]
        );
        for refused in [&["3", "pronto"][..], &["3", "ready", "4"], &["3", "-x"]] {
            assert!(
                table
                    .python_argv("task maturity", &strings(refused))
                    .is_err(),
                "{refused:?}"
            );
        }
    }

    #[test]
    fn the_longest_command_name_wins() {
        let table = Table::embedded();
        let argv = strings(&["lock", "renew", "alpha"]);
        let (command, rest) = table.split_command(&argv).unwrap();
        assert_eq!((command.as_str(), rest), ("lock renew", &argv[2..]));
        let argv = strings(&["brief", "--json"]);
        assert_eq!(table.split_command(&argv).unwrap().0, "brief");
        assert!(table.split_command(&strings(&["lock", "steal"])).is_none());
    }

    /// The routing rules, with the switch of the group at its default, the prototype.
    #[test]
    fn a_command_runs_where_the_switch_and_the_machine_allow() {
        let table = Table::embedded();
        let engine = |native, prototype, forced| table.engine("brief", native, prototype, forced);
        assert_eq!(
            engine(true, true, None).unwrap(),
            Engine::Prototype,
            "the default is the prototype, where there is one"
        );
        assert_eq!(
            engine(true, false, None).unwrap(),
            Engine::Native,
            "a colleague's machine runs what is ported"
        );
        assert_eq!(
            engine(true, true, Some(Engine::Native)).unwrap(),
            Engine::Native
        );
        assert!(matches!(
            engine(true, false, Some(Engine::Prototype)),
            Err(FacadeError::NoPrototype(_))
        ));
        let renew =
            |native, prototype, forced| table.engine("lock renew", native, prototype, forced);
        assert_eq!(renew(false, true, None).unwrap(), Engine::Prototype);
        assert!(matches!(
            renew(false, false, None),
            Err(FacadeError::NotPorted(_))
        ));
        assert!(matches!(
            renew(false, true, Some(Engine::Native)),
            Err(FacadeError::NotPorted(_))
        ));
    }

    /// A switch flipped to native keeps a ported command in the binary even where the prototype is.
    #[test]
    fn a_flipped_switch_keeps_the_command_native() {
        let mut files: Vec<(&str, &str)> = FILES
            .iter()
            .copied()
            .filter(|(name, _)| *name != "groups.toml")
            .collect();
        let groups = "schema = 1\n[groups.reads]\nroute = \"prototype\"\n[groups.writes]\nroute = \"prototype\"\n[groups.state]\nroute = \"native\"\n";
        files.push(("groups.toml", groups));
        let table = Table::from_files(files).unwrap();
        assert_eq!(
            table.engine("brief", true, true, None).unwrap(),
            Engine::Native
        );
        assert_eq!(
            table.engine("lock renew", false, true, None).unwrap(),
            Engine::Prototype,
            "not ported: the prototype still runs it"
        );
    }

    /// The registry of a project is a free block: an open shape lets its keys through as data, and still
    /// refuses two keys that would land on one name.
    #[test]
    fn an_open_shape_passes_unknown_keys_as_data() {
        let test = r#"
            schema = 1
            [groups.reads]
            route = "prototype"
            [commands.things]
            python = ["cose"]
            group = "reads"
            output = "things"
            [shapes.things]
            items_of = "thing"
            [shapes.thing]
            open = true
            [shapes.thing.fields]
            id = { to = "id" }
            titolo = { to = "title" }
        "#;
        let table = Table::from_files([("test.toml", test)]).unwrap();
        let input = json!([{"id": "alpha", "titolo": "A", "colore_a_mano": "blu"}]);
        let output = table.translate_output("things", &input).unwrap();
        assert_eq!(
            output,
            json!([{"id": "alpha", "title": "A", "colore_a_mano": "blu"}])
        );
        let collision = table.translate_output("things", &json!([{"titolo": "A", "title": "B"}]));
        assert!(matches!(collision, Err(FacadeError::KeyCollision { .. })));
        let closed = Table::embedded().translate_output("brief", &json!({"colore_a_mano": "blu"}));
        assert!(
            matches!(closed, Err(FacadeError::UnknownKey { .. })),
            "a shape that is not open stays closed"
        );
    }

    #[test]
    fn a_table_that_does_not_fit_together_is_refused() {
        let base: Vec<(&str, &str)> = FILES.to_vec();
        let twice = [
            base.clone(),
            vec![(
                "again.toml",
                "schema = 1\n[enums.maturity]\nabbozzo = \"draft\"\n",
            )],
        ]
        .concat();
        assert!(
            Table::from_files(twice)
                .unwrap_err()
                .problem
                .contains("another file")
        );
        let ambiguous = [
            base.clone(),
            vec![(
                "x.toml",
                "schema = 1\n[enums.both]\nuno = \"one\"\nuna = \"one\"\n",
            )],
        ]
        .concat();
        assert!(
            Table::from_files(ambiguous)
                .unwrap_err()
                .problem
                .contains("two values")
        );
        let dangling = [
            base.clone(),
            vec![(
                "x.toml",
                "schema = 1\n[commands.x]\npython = [\"x\"]\ngroup = \"nowhere\"\n",
            )],
        ]
        .concat();
        assert!(
            Table::from_files(dangling)
                .unwrap_err()
                .problem
                .contains("does not exist")
        );
        let typo = [base, vec![("x.toml", "schema = 1\n[commands.x]\npython = [\"x\"]\ngroup = \"reads\"\noutptu = \"brief\"\n")]].concat();
        assert!(
            Table::from_files(typo).is_err(),
            "an unknown field of the table is an error"
        );
    }

    /// The build embeds the whole folder: a file added for a group is never left out.
    #[test]
    fn every_file_of_the_folder_is_embedded() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("table");
        let mut on_disk: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        on_disk.sort();
        assert_eq!(on_disk, Table::embedded_files());
    }

    /// A word of a command's name may have hyphens inside it, as `compact-decisions`, and nowhere else.
    #[test]
    fn a_command_word_may_have_hyphens_inside_it() {
        for good in ["lighten", "compact-decisions", "archive-children", "a-b-c"] {
            assert!(is_command_word(good), "{good}");
        }
        for bad in ["", "-x", "x-", "a--b", "Compact", "a_b", "a b", "a1"] {
            assert!(!is_command_word(bad), "{bad:?}");
        }
        let table = |name: &str| {
            format!("schema = 1\n[commands.\"{name}\"]\npython = [\"x\"]\ngroup = \"reads\"\n")
        };
        for name in ["-x", "task -archive", "task archive-", "one two three"] {
            let text = table(name);
            let files = [FILES.to_vec(), vec![("x.toml", text.as_str())]].concat();
            assert!(
                Table::from_files(files)
                    .unwrap_err()
                    .problem
                    .contains("lowercase words"),
                "{name}"
            );
        }
        let text = table("tidy-up now");
        let files = [FILES.to_vec(), vec![("x.toml", text.as_str())]].concat();
        assert!(Table::from_files(files).is_ok());
    }

    /// The four commands of the prototype that the table lacked, with every option, by the ratified names: each
    /// reaches the prototype's argv, and the prototype's own names are not the interface.
    #[test]
    fn the_commands_the_table_lacked_build_the_prototype_argv() {
        let table = Table::embedded();
        let cases: &[(&str, &[&str], &[&str])] = &[
            (
                "compact-decisions",
                &[
                    "--project",
                    "alpha",
                    "--dry-run",
                    "--list",
                    "--date",
                    "2026-01-10",
                ],
                &[
                    "compatta-decisioni",
                    "--progetto",
                    "alpha",
                    "--prova",
                    "--elenco",
                    "--data",
                    "2026-01-10",
                ],
            ),
            (
                "compact-decisions",
                &["--folder", "/fake/alpha", "--json"],
                &["--json", "compatta-decisioni", "--cartella", "/fake/alpha"],
            ),
            (
                "lighten",
                &[
                    "/fake/worktree",
                    "--external-target",
                    "/fake/target-a",
                    "--external-target",
                    "/fake/target-b",
                    "--dry-run",
                    "--json",
                ],
                &[
                    "--json",
                    "alleggerisci",
                    "/fake/worktree",
                    "--target-esterno",
                    "/fake/target-a",
                    "--target-esterno",
                    "/fake/target-b",
                    "--prova",
                ],
            ),
            ("lighten", &["wt"], &["alleggerisci", "wt"]),
            (
                "task archive-children",
                &["--parent", "7", "--dry-run", "--json"],
                &[
                    "--json",
                    "task",
                    "archivia-figli",
                    "--padre",
                    "7",
                    "--prova",
                ],
            ),
            (
                "task archive-children",
                &[
                    "--parent",
                    "7",
                    "--moves-file",
                    "moves.jsonl",
                    "--limit",
                    "1",
                    "--pause",
                    "0.5",
                ],
                &[
                    "task",
                    "archivia-figli",
                    "--padre",
                    "7",
                    "--elenco",
                    "moves.jsonl",
                    "--limite",
                    "1",
                    "--pausa",
                    "0.5",
                ],
            ),
            (
                "budget",
                &["--account", "--json"],
                &["--json", "budget", "--account"],
            ),
        ];
        for (command, args, python) in cases {
            assert_eq!(
                table.python_argv(command, &strings(args)).unwrap(),
                *python,
                "{command} {args:?}"
            );
        }
        let argv = strings(&["task", "archive-children", "--parent", "7"]);
        let (command, rest) = table.split_command(&argv).unwrap();
        assert_eq!((command.as_str(), rest.len()), ("task archive-children", 2));
        let (command, _) = table
            .split_command(&strings(&["compact-decisions", "--dry-run"]))
            .unwrap();
        assert_eq!(command, "compact-decisions");
        let refused: &[(&str, &[&str])] = &[
            ("compact-decisions", &["--prova"]),
            ("compact-decisions", &["--list=yes"]),
            ("compact-decisions", &["extra"]),
            ("lighten", &["wt", "--prova"]),
            ("lighten", &["wt", "--target-esterno", "t"]),
            ("lighten", &["wt", "--external-target"]),
            ("lighten", &["wt", "other"]),
            ("task archive-children", &["--padre", "7"]),
            ("task archive-children", &["--parent"]),
            ("task archive-children", &["7"]),
            ("budget", &["--account=yes"]),
        ];
        for (command, args) in refused {
            assert!(
                table.python_argv(command, &strings(args)).is_err(),
                "{command} {args:?}"
            );
        }
    }

    /// `lighten --json`: the folders with their outcome, each of the prototype's four, and an outcome the table does
    /// not know fails closed. The paths are made up.
    #[test]
    fn lighten_translates_its_folders_and_their_outcomes() {
        let table = Table::embedded();
        let folder = |outcome: &str| json!({"percorso": "/fake/wt/target", "rel": "target", "esterno": false, "esito": outcome, "motivo": "", "bytes": 2048, "gb": 0.0});
        let python = json!({
            "worktree": "/fake/wt", "prova": true, "cartelle": [folder("da-cancellare")],
            "totale_bytes": 2048, "totale_gb": 0.0, "errori": [],
        });
        assert_eq!(
            table.translate_output("lighten", &python).unwrap(),
            json!({
                "worktree": "/fake/wt", "dry_run": true,
                "folders": [{"path": "/fake/wt/target", "name": "target", "external": false, "outcome": "to_delete", "reason": "", "bytes": 2048, "gb": 0.0}],
                "total_bytes": 2048, "total_gb": 0.0, "errors": [],
            })
        );
        for (python, english) in [
            ("cancellata", "deleted"),
            ("lasciata", "kept"),
            ("errore", "failed"),
        ] {
            let value = json!({"cartelle": [folder(python)]});
            assert_eq!(
                table.translate_output("lighten", &value).unwrap()["folders"][0]["outcome"],
                english
            );
        }
        assert_eq!(table.enums["lighten_outcome"].len(), 4);
        let unknown = json!({"cartelle": [folder("rimandata")]});
        assert!(matches!(
            table.translate_output("lighten", &unknown),
            Err(FacadeError::UnknownEnumValue { .. })
        ));
    }

    /// `task archive-children --json`: the plan, whose new parent is a number or a placeholder, both data, and the
    /// keys only a run that wrote adds, which a dry run never shows.
    #[test]
    fn task_archive_children_translates_its_plan_and_what_it_created() {
        let python = json!({
            "padre": 7, "figli": 3, "chiuse_da_spostare": 2, "contenitori_esistenti": [9], "contenitori_nuovi": 1, "prova": false,
            "spostamenti": [
                {"figlio": 8, "padre_vecchio": 7, "padre_nuovo": 9},
                {"figlio": 10, "padre_vecchio": 7, "padre_nuovo": "nuovo-1"},
            ],
            "contenitori_creati": [11], "elenco": "/fake/moves.jsonl",
        });
        assert_eq!(
            Table::embedded()
                .translate_output("task archive-children", &python)
                .unwrap(),
            json!({
                "parent": 7, "children": 3, "closed_to_move": 2, "existing_containers": [9], "new_containers": 1, "dry_run": false,
                "moves": [
                    {"child": 8, "old_parent": 7, "new_parent": 9},
                    {"child": 10, "old_parent": 7, "new_parent": "nuovo-1"},
                ],
                "created_containers": [11], "moves_file": "/fake/moves.jsonl",
            })
        );
    }

    /// `budget --account --json`: the account's plan and organization, or nulls and the reason. Made-up values: the
    /// prototype reads them from this machine's credentials, so they are never recorded.
    #[test]
    fn budget_account_translates_the_account() {
        let table = Table::embedded();
        assert_eq!(
            table
                .translate_output(
                    "budget",
                    &json!({"piano": "pro", "organizzazione": "0000abcd"})
                )
                .unwrap(),
            json!({"plan": "pro", "organization": "0000abcd"})
        );
        let unknown = json!({"piano": null, "organizzazione": null, "motivo": "credenziali Claude non leggibili"});
        assert_eq!(
            table.translate_output("budget", &unknown).unwrap(),
            json!({"plan": null, "organization": null, "reason": "credenziali Claude non leggibili"})
        );
    }

    /// `dailies start --json`: each of the prototype's four outcomes, with the keys it carries; an outcome the table
    /// does not know fails closed. The values are made up; the outputs the prototype builds are in the conformance tests.
    #[test]
    fn dailies_start_translates_its_four_outcomes() {
        let table = Table::embedded();
        let cases = [
            (
                json!({"ok": true, "esito": "lanciata", "adapter": "orca", "sessione": "s-1", "giorno": "2026-01-10"}),
                json!({"ok": true, "outcome": "launched", "surface": "orca", "session": "s-1", "day": "2026-01-10"}),
            ),
            (
                json!({"ok": false, "esito": "precedente-aperta", "lanciata_t": "2026-01-10T07:00:00+00:00", "chiusura": "/fake/closings/2026-01-10-0700.md"}),
                json!({"ok": false, "outcome": "held_by_previous", "launched_at": "2026-01-10T07:00:00+00:00", "closing_file": "/fake/closings/2026-01-10-0700.md"}),
            ),
            (
                json!({"ok": false, "esito": "non-disponibile", "motivo": "m"}),
                json!({"ok": false, "outcome": "unavailable", "reason": "m"}),
            ),
            (
                json!({"ok": false, "esito": "errore-lancio", "motivo": "m"}),
                json!({"ok": false, "outcome": "launch_failed", "reason": "m"}),
            ),
        ];
        for (python, english) in cases {
            assert_eq!(
                table.translate_output("dailies start", &python).unwrap(),
                english
            );
        }
        assert_eq!(table.enums["dailies_outcome"].len(), 4);
        assert!(matches!(
            table.translate_output("dailies start", &json!({"ok": false, "esito": "rimandata"})),
            Err(FacadeError::UnknownEnumValue { .. })
        ));
    }

    /// Claude's reading by account, as the prototype prints it since it reads every account (#908): each account with its
    /// status, `not_in_use` included, its windows when they are read, and the worst account of each window. Synthetic.
    #[test]
    fn budget_translates_claude_s_accounts() {
        let python = json!({"generato": "t", "provider": {"claude": {
            "provider": "claude", "stato": "ok", "piano": "pro",
            "finestre": {"5h": {"stato": "ok", "usato_pct": 54.0, "residuo_pct": 46.0, "reset": "r", "reset_tra_s": 60}},
            "account": [
                {"organizzazione": "00000001", "piano": "pro", "origine": "default", "stato": "ok", "uso_extra_locale": true,
                 "uso_extra": false, "finestre": {"5h": {"stato": "ok", "usato_pct": 54.0, "residuo_pct": 46.0}}},
                {"organizzazione": "00000002", "piano": "enterprise", "origine": "ambiente", "stato": "non_in_uso",
                 "uso_extra_locale": null, "motivo": "a reason of the test"},
            ],
            "peggiore": {"organizzazione": "00000001", "piano": "pro", "origine": "default"},
            "nota": "account 00000002 (enterprise) left out, a note of the test",
        }}});
        let table = Table::embedded();
        let english = table.translate_output("budget", &python).unwrap();
        let claude = &english["provider"]["claude"];
        assert_eq!(
            claude["accounts"][0],
            json!({"organization": "00000001", "plan": "pro", "origin": "default", "status": "ok", "extra_usage_local": true,
                   "extra_usage": false, "windows": {"5h": {"status": "ok", "used_pct": 54.0, "remaining_pct": 46.0}}})
        );
        assert_eq!(claude["accounts"][1]["status"], "not_in_use");
        assert_eq!(claude["accounts"][1]["reason"], "a reason of the test");
        assert_eq!(claude["worst"]["origin"], "default");
        assert!(claude["note"].as_str().unwrap().contains("00000002"));
        let unknown = json!({"provider": {"claude": {"account": [{"stato": "boh"}]}}});
        assert!(matches!(
            table.translate_output("budget", &unknown),
            Err(FacadeError::UnknownEnumValue { .. })
        ));
    }

    /// The commands whose prototype resolves paths in its working folder are started in the caller's: `path` without
    /// `--project`; `compact-decisions`, `lighten` and `task archive-children` always; `comment` and `task new` with
    /// `--body-file`, `checkpoint` and `step finish` with `--folder`, `init derive` and `init apply` with
    /// `--destination`, in either form. Every other command is started in the dossier's root.
    #[test]
    fn the_commands_that_read_the_working_folder_start_in_the_caller_s() {
        let caller =
            |command: &str, args: &[&str]| reads_the_callers_folder(command, &strings(args));
        assert!(caller("path", &[".regia/stato.md"]));
        assert!(!caller("path", &[".regia/stato.md", "--project", "alpha"]));
        assert!(caller("compact-decisions", &["--dry-run"]));
        assert!(caller("compact-decisions", &["--folder", "copy"]));
        assert!(caller("compact-decisions", &["--project", "alpha"]));
        assert!(caller(
            "compact-decisions",
            &["--project=alpha", "--folder=copy"]
        ));
        assert!(caller("lighten", &["wt"]));
        assert!(caller("task archive-children", &["--parent", "7"]));
        for (command, option) in [
            ("comment", "--body-file"),
            ("task new", "--body-file"),
            ("checkpoint", "--folder"),
            ("step finish", "--folder"),
            ("init derive", "--destination"),
            ("init apply", "--destination"),
        ] {
            assert!(caller(command, &[option, "x"]), "{command} {option}");
            assert!(
                caller(command, &[&format!("{option}=x")]),
                "{command} {option}="
            );
            // Another option that starts with the same letters is another option.
            assert!(
                !caller(command, &[&format!("{option}-x=1")]),
                "{command} {option}-x"
            );
        }
        assert!(!caller("comment", &["5", "--body", "text"]));
        assert!(!caller("task new", &["--project", "alpha", "--title", "t"]));
        assert!(!caller(
            "checkpoint",
            &["--project", "alpha", "--file", "x"]
        ));
        assert!(!caller(
            "step finish",
            &["--project", "alpha", "--file", "x"]
        ));
        assert!(!caller("init derive", &["--owner", "o"]));
        assert!(!caller("brief", &[]));
        assert!(!caller("project new", &["--folder", "copy"]));
    }

    /// Where the prototype resolves an argument of the table that names a file or a folder (#908): in the folder it
    /// starts in, which the facade makes the caller's (`Caller`); in the dossier's folder, whatever folder it starts
    /// in (`Dossier`); as it is written, which the facade makes absolute (`Absolute`); for `path`'s reference, the
    /// caller's folder without `--project` and the project's dossier with it (`CallerOrProject`); or nowhere, because
    /// the binary has read the file by then, in the caller's folder, and passes its text (`Read`, #697).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Base {
        Caller,
        Dossier,
        Absolute,
        CallerOrProject,
        Read,
    }

    /// Every argument of the table that names a file or a folder, a positional by its place (`#1`), with where it is
    /// resolved: the review of #908, which the next test holds the table to.
    const PATH_ARGUMENTS: [(&str, &str, Base); 17] = [
        ("comment", "--body-file", Base::Caller),
        ("task new", "--body-file", Base::Caller),
        ("compact-decisions", "--folder", Base::Caller),
        ("checkpoint", "--folder", Base::Caller),
        ("checkpoint", "--file", Base::Dossier),
        ("step finish", "--folder", Base::Caller),
        ("step finish", "--file", Base::Dossier),
        ("step finish", "--reports-processed", Base::Dossier),
        ("project new", "--folder", Base::Absolute),
        ("project new", "--objective-file", Base::Read),
        ("project new", "--definition-of-done-file", Base::Read),
        ("init derive", "--destination", Base::Caller),
        ("init apply", "--destination", Base::Caller),
        ("lighten", "#1", Base::Caller),
        ("lighten", "--external-target", Base::Caller),
        ("task archive-children", "--moves-file", Base::Caller),
        ("path", "#1", Base::CallerOrProject),
    ];

    /// Each entry of [`PATH_ARGUMENTS`] is an argument of the table, every option whose name says it is a path is an
    /// entry, and each is resolved where the entry says: a `Caller` one starts the prototype in the caller's folder
    /// with either form, a `Dossier` one alone does not, an `Absolute` one is made absolute and does not either, and a
    /// `Read` one is gone before the prototype starts.
    #[test]
    fn every_path_argument_of_the_table_is_resolved_where_the_review_says() {
        let table = Table::embedded();
        for (command, argument, _) in PATH_ARGUMENTS {
            let known = match argument.strip_prefix('#') {
                Some(place) => table
                    .positionals(command)
                    .is_some_and(|positionals| positionals.len() >= place.parse().unwrap()),
                None => table
                    .options(command)
                    .is_some_and(|options| options.contains_key(argument)),
            };
            assert!(known, "{command} {argument} is not in the table");
        }
        let pathlike = ["file", "folder", "destination", "target", "dir", "path"];
        for command in table.command_names() {
            for option in table.options(command).unwrap().keys() {
                if pathlike.iter().any(|word| option.contains(word)) {
                    assert!(
                        PATH_ARGUMENTS
                            .iter()
                            .any(|(name, argument, _)| *name == command && argument == option),
                        "{command} {option} names a path the review does not have"
                    );
                }
            }
        }
        let here = Path::new(if cfg!(windows) {
            r"C:\caller"
        } else {
            "/caller"
        });
        for (command, argument, base) in PATH_ARGUMENTS {
            let args = |value: &str| match argument.strip_prefix('#') {
                Some(_) => strings(&[value]),
                None => strings(&[argument, value]),
            };
            let caller = reads_the_callers_folder(command, &args("x"));
            match base {
                Base::Caller => {
                    assert!(caller, "{command} {argument}");
                    if !argument.starts_with('#') {
                        assert!(
                            reads_the_callers_folder(
                                command,
                                &strings(&[&format!("{argument}=x")])
                            ),
                            "{command} {argument}="
                        );
                    }
                }
                Base::Dossier => assert!(!caller, "{command} {argument}"),
                Base::Read => {
                    assert!(!caller, "{command} {argument}");
                    let read = |file: &str| Ok(format!("the text of {file}").into_bytes());
                    let passed = table.texts_from_files(command, &args("x"), &read);
                    let option = argument.strip_suffix("-file").unwrap();
                    let text = format!("{option}=the text of x");
                    assert_eq!(passed, Ok(strings(&[&text])), "{command} {argument}");
                }
                Base::Absolute => {
                    assert!(!caller, "{command} {argument}");
                    assert!(keeps_folders_as_written(command), "{command}");
                    assert_eq!(
                        absolute_folders(command, &args("x"), here),
                        args(&here.join("x").display().to_string()),
                        "{command} {argument}"
                    );
                }
                Base::CallerOrProject => {
                    assert!(caller, "{command} {argument}");
                    let mut with_project = args("x");
                    with_project.extend(strings(&["--project", "alpha"]));
                    assert!(!reads_the_callers_folder(command, &with_project));
                }
            }
        }
    }

    /// Only an option in the place of an option is one: a value that looks like it stays a value, and a command with no
    /// such option reads no file.
    #[test]
    fn a_value_that_looks_like_a_file_s_option_stays_a_value() {
        let table = Table::embedded();
        let read = |file: &str| -> std::io::Result<Vec<u8>> { panic!("{file} is read") };
        for (command, args) in [
            (
                "project new",
                &["--title", "--objective-file", "--json"][..],
            ),
            (
                "project new",
                &["--title=--objective-file", "--objective", "o"],
            ),
            ("project set", &["--objective-file", "x"]),
            ("comment", &["5", "--body-file", "x"]),
        ] {
            let args = strings(args);
            assert_eq!(table.texts_from_files(command, &args, &read), Ok(args));
        }
    }

    /// `project new --folder` made absolute against the caller's folder, in both forms, and nothing else: an absolute
    /// folder, an empty one, a value that starts with a dash, the other options and every other command stay as
    /// they are.
    #[test]
    fn project_new_gets_its_folder_absolute() {
        let here = Path::new(if cfg!(windows) {
            r"C:\caller"
        } else {
            "/caller"
        });
        let inside = here.join("dossiers").join("beta").display().to_string();
        let absolute = |args: &[&str]| absolute_folders("project new", &strings(args), here);
        assert_eq!(
            absolute(&[
                "--id",
                "beta",
                "--folder",
                "dossiers/beta",
                "--title",
                "dossiers/x"
            ]),
            strings(&["--id", "beta", "--folder", &inside, "--title", "dossiers/x"])
        );
        assert_eq!(
            absolute(&["--folder=dossiers/beta"]),
            strings(&[&format!("--folder={inside}")])
        );
        let elsewhere = here.parent().unwrap().join("other").display().to_string();
        assert_eq!(
            absolute(&["--folder", &elsewhere]),
            strings(&["--folder", &elsewhere])
        );
        assert_eq!(absolute(&["--folder", ""]), strings(&["--folder", ""]));
        assert_eq!(absolute(&["--folder", "-x"]), strings(&["--folder", "-x"]));
        assert_eq!(absolute(&["--folder"]), strings(&["--folder"]));
        assert_eq!(
            absolute_folders("checkpoint", &strings(&["--folder", "copy"]), here),
            strings(&["--folder", "copy"])
        );
        assert!(!keeps_folders_as_written("checkpoint"));
    }

    /// What the table says of a command's arguments, for the checks that read it: the options with their shape, the
    /// enum of each positional, and the English values of an enum.
    #[test]
    fn the_table_describes_its_arguments() {
        let table = Table::embedded();
        assert!(
            table
                .command_names()
                .any(|name| name == "task archive-children")
        );
        let options = table.options("task list").unwrap();
        assert_eq!(
            options["--status"],
            OptionShape {
                flag: false,
                many: false,
                enum_name: Some("status"),
                list: true,
                keywords: None
            }
        );
        assert!(options["--ready"].flag);
        assert!(!options.contains_key("--json"));
        assert!(table.options("step finish").unwrap()["--reports-processed"].many);
        assert_eq!(
            table.options("project set").unwrap()["--products"].keywords,
            Some("no_products")
        );
        assert_eq!(
            table.positionals("task status").unwrap(),
            vec![None, Some("status")]
        );
        assert!(table.enum_values("status").unwrap().contains(&"approved"));
        assert!(table.options("no such command").is_none());
        assert!(table.positionals("no such command").is_none());
        assert!(table.enum_values("no_such_enum").is_none());
    }
}

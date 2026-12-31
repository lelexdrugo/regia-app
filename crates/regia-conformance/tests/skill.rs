//! The skill against the CLI (#908). Every call `regia …` that `skills/regia/` writes, in a code span or a block, with
//! its options and the literal values the table translates through an enum, is one the CLI takes: the facade's table
//! for the commands that go through it, judged by the table's own parser (`Table::python_argv`), and the binary's
//! parser for the subcommands it parses itself, whose options are those their `--help` lists. The binary is the one
//! `cargo build` left in the target folder: after a change to the table or to the CLI's arguments, build it first.
//! Every exit code the skill declares for a command is one the command has: neither the table nor the parser holds
//! them, so they are read in the Exit column of `docs/contract/commands.md`, and in the `--help` of a subcommand with
//! no row there. Every phrase of the skill's table of chat commands has its English and its Italian form, as many of
//! one as of the other.
//!
//! What the skill names of other programs, and the few attributions read by hand, are closed lists with a reason
//! each; an entry that matches nothing is stale, and the test says so. The first comparison was a script of #861,
//! kept in that task's evidence (178 calls); this test is its permanent form. The three negative controls of its
//! acceptance run below on altered copies: a table without one of its rows, a skill with an option that does not
//! exist, and a phrase without one of its two forms.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use regia_conformance::{own_folders, prepare_state_dir, regia_binary, workspace_root};
use regia_facade::{FacadeError, OptionShape, Table};
use regia_identity::BIN_NAME;

/// Where the skill is, from the workspace's root.
const SKILL: &str = "skills/regia";

/// An option written apart after a call, which belongs to another command of the same sentence, or a call that names
/// a group of commands with a placeholder: by file, command and option, read by hand (#861).
const REVIEWED: [(&str, &str, Option<&str>, &str); 7] = [
    (
        "references/chronicler.md",
        "moviola",
        Some("--project"),
        "`<command>` is a placeholder: every subcommand of `moviola` takes `--project` (its `--help`, each)",
    ),
    (
        "references/new-project.md",
        "product create",
        Some("--products"),
        "the option of `project new`, the command of the same step, named after it",
    ),
    (
        "references/protocol.md",
        "comment",
        Some("--remove-label"),
        "the option of `gh issue edit`, named in the same sentence",
    ),
    (
        "references/reconnaissance.md",
        "task",
        None,
        "`regia task …` names the group of commands, not a command",
    ),
    (
        "SKILL.md",
        "projects",
        Some("--project"),
        "the option of the helper's commands in general, said after `regia projects`",
    ),
    (
        "SKILL.md",
        "checkpoint",
        Some("--on-behalf-of-owner"),
        "the option of `comment`, in the same line",
    ),
    (
        "SKILL.md",
        "compact-decisions",
        Some("--file"),
        "the option of `step finish` and `checkpoint`, named after them",
    ),
];

/// Options of other programs that the skill names alone in a code span, on a line with no call: by name, with the
/// program (#861).
const FOREIGN_OPTIONS: [(&str, &str); 6] = [
    (
        "--uscita",
        "of the dossier's Python tools run by hand (`tools.moviola esporta`, `tools.ricognizione materiale`)",
    ),
    ("--agent", "of Orca's `orchestration worker-start`"),
    ("--keep-open", "of Orca's `orchestration worker-start`"),
    ("--terminal", "of Orca's CLI"),
    ("--run", "of Orca's `orchestration worker-start`"),
    ("--task-title", "of Orca's `orchestration worker-start`"),
];

/// Whose exit code a sentence of the skill declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Subject {
    /// A command of the CLI: its code must be one the command has.
    Command(&'static str),
    /// Another program, with the reason.
    Other(&'static str),
}

/// Every exit code the skill declares, by file, a fragment of its line and the code, with whose it is: a declaration
/// says "it" or "the command" as often as it names one, so each is read by hand once, and the code is checked.
const EXIT_DECLARATIONS: [(&str, &str, u8, Subject); 15] = [
    (
        "SKILL.md",
        "a project with no milestone exits with 1",
        1,
        Subject::Command("moviola export"),
    ),
    (
        "SKILL.md",
        "with no milestone it exits with 1",
        1,
        Subject::Command("moviola export"),
    ),
    (
        "SKILL.md",
        "If `step start` exits with **3**",
        3,
        Subject::Command("step start"),
    ),
    (
        "SKILL.md",
        "without it, it exits with 1 and opens nothing",
        1,
        Subject::Command("dailies start"),
    ),
    (
        "references/dailies.md",
        "or without Orca, it exits with 1 and opens nothing",
        1,
        Subject::Command("dailies start"),
    ),
    (
        "references/dailies.md",
        "the command exits with 3",
        3,
        Subject::Command("dailies start"),
    ),
    (
        "references/deep-dive.md",
        "without milestones it exits with 1",
        1,
        Subject::Command("moviola export"),
    ),
    (
        "references/deep-dive.md",
        "If it exits with 3, an orchestrator is active",
        3,
        Subject::Command("lock acquire"),
    ),
    (
        "references/idea-search.md",
        "It exits 1 if a candidate repeats",
        1,
        Subject::Other("`python -m tools.cerca_idee duplicati`, the dossier's Python"),
    ),
    (
        "references/protocol.md",
        "If it exits with **3**, another orchestrator is already active",
        3,
        Subject::Command("step start"),
    ),
    (
        "references/protocol.md",
        "If it exits 0, keep in mind the `holder`",
        0,
        Subject::Command("step start"),
    ),
    (
        "references/protocol.md",
        "If the command exits with 1, Orca is not responding",
        1,
        Subject::Command("workers"),
    ),
    (
        "references/protocol.md",
        "(the command exits with 1)",
        1,
        Subject::Other("Orca's `worker-stop`"),
    ),
    (
        "references/protocol.md",
        "If it exits with **3**, the lock is no longer yours",
        3,
        Subject::Command("step finish"),
    ),
    (
        "references/protocol.md",
        "If it exits with 1, your session does not appear",
        1,
        Subject::Other("`python tools/costo.py misura`, the dossier's Python"),
    ),
];

/// Rows of the table of chat commands whose two forms are not as many, by a fragment of the row, with the counts and
/// the reason. None today: the row «parliamone» once had one English phrase for two Italian ones.
const UNEVEN_PHRASES: &[(&str, usize, usize, &str)] = &[];

/// The title of the section of SKILL.md with the table of chat commands.
const CHAT_COMMANDS: &str = "## 2. Chat commands";

/// The skill's files, by their path in it with `/`, in order.
fn skill_files() -> Vec<(String, String)> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, String)>) {
        let mut entries: Vec<_> = fs::read_dir(dir)
            .unwrap_or_else(|error| panic!("{}: {error}", dir.display()))
            .map(|entry| entry.expect("an entry of the skill").path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                walk(&path, root, out);
            } else if path.extension().is_some_and(|extension| extension == "md") {
                let name = path
                    .strip_prefix(root)
                    .expect("inside the skill")
                    .to_string_lossy()
                    .replace('\\', "/");
                let text = fs::read_to_string(&path)
                    .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
                out.push((name, text));
            }
        }
    }
    let root = workspace_root().join(SKILL);
    let mut out = Vec::new();
    walk(&root, &root, &mut out);
    assert!(
        out.iter().any(|(name, _)| name == "SKILL.md"),
        "the skill is in {SKILL}"
    );
    out
}

/// The facade's table as its files are on disk, with `alter` applied to them: the embedded table is the same files.
fn table_on_disk(alter: impl Fn(&str, String) -> String) -> Table {
    let dir = workspace_root().join("crates/regia-facade/table");
    let mut files: Vec<(String, String)> = fs::read_dir(&dir)
        .expect("the table's folder")
        .map(|entry| entry.expect("a file of the table").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "toml")
        })
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let text = fs::read_to_string(&path).expect("a file of the table");
            let text = alter(&name, text);
            (name, text)
        })
        .collect();
    files.sort();
    Table::from_files(
        files
            .iter()
            .map(|(name, text)| (name.as_str(), text.as_str())),
    )
    .expect("the table loads")
}

/// The code spans of a line, as the regular expression `` `([^`]+)` `` finds them.
fn code_spans(line: &str) -> Vec<&str> {
    let mut spans = Vec::new();
    let mut at = 0;
    while let Some(open) = line[at..].find('`').map(|found| at + found) {
        match line[open + 1..].find('`').map(|found| open + 1 + found) {
            Some(close) if close > open + 1 => {
                spans.push(&line[open + 1..close]);
                at = close + 1;
            }
            Some(_) => at = open + 1,
            None => break,
        }
    }
    spans
}

/// Every option name in `text`: `--` and a lowercase letter, then letters, digits and dashes, not right after a word
/// character or a dash.
fn long_options(text: &str) -> BTreeSet<String> {
    let bytes = text.as_bytes();
    let mut out = BTreeSet::new();
    let mut at = 0;
    while let Some(found) = text[at..].find("--").map(|found| at + found) {
        let before = found
            .checked_sub(1)
            .map(|i| bytes[i])
            .filter(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-');
        let rest = &bytes[found + 2..];
        if before.is_none() && rest.first().is_some_and(u8::is_ascii_lowercase) {
            let len = rest
                .iter()
                .take_while(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || **b == b'-')
                .count();
            out.insert(text[found..found + 2 + len].to_owned());
            at = found + 2 + len;
        } else {
            at = found + 2;
        }
    }
    out
}

/// Every exit code `text` declares: `exit` or `exits`, case aside, at the start of a word, then ` with` or ` code` or
/// neither, a blank, bold or not, and the number.
fn exit_codes(text: &str) -> Vec<(usize, u8)> {
    let lower = text.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(found) = lower[at..].find("exit").map(|found| at + found) {
        at = found + 4;
        if lower[..found]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric())
        {
            continue;
        }
        let mut rest = &lower[found + 4..];
        rest = rest
            .strip_prefix("ing")
            .or_else(|| rest.strip_prefix('s'))
            .unwrap_or(rest);
        rest = rest
            .strip_prefix(" with")
            .or_else(|| rest.strip_prefix(" code"))
            .unwrap_or(rest);
        let Some(rest) = rest.strip_prefix(' ') else {
            continue;
        };
        let rest = rest.trim_start_matches('*');
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if let Ok(code) = digits.parse() {
            out.push((found, code));
        }
    }
    out
}

/// What the binary parses itself: each subcommand by its words, with the options and the exit codes its `--help`
/// gives.
#[derive(Debug, Clone, Default)]
struct Native {
    options: BTreeMap<Vec<String>, BTreeSet<String>>,
    exits: BTreeMap<Vec<String>, BTreeSet<u8>>,
}

/// `regia <words> --help`, with its folders moved into a state folder of its own; `None` when it does not answer.
fn help(words: &[String]) -> Option<String> {
    let state = prepare_state_dir(&format!("skill-help-{}", words.join("-")));
    let mut args = words.to_vec();
    args.push("--help".to_owned());
    let output = own_folders(
        regia_exec::harness::launch(&regia_binary(), &args, &state),
        &state,
    )
    .run()
    .expect("run regia");
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The names in the section `Commands:` of a help, but `help`.
fn subcommands(help: &str) -> Vec<String> {
    help.lines()
        .skip_while(|line| line.trim() != "Commands:")
        .skip(1)
        .take_while(|line| !line.trim().is_empty())
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| *name != "help")
        .map(str::to_owned)
        .collect()
}

/// The binary's own subcommands, from `regia --help` down, once for every test of this file.
fn native() -> &'static Native {
    static NATIVE: OnceLock<Native> = OnceLock::new();
    NATIVE.get_or_init(|| {
        fn walk(words: Vec<String>, native: &mut Native) {
            let text = help(&words)
                .unwrap_or_else(|| panic!("`regia {} --help` does not answer", words.join(" ")));
            if !words.is_empty() {
                let mut options = long_options(&text);
                options.insert("--help".to_owned());
                native.options.insert(words.clone(), options);
                let codes = exit_codes(&text).into_iter().map(|(_, code)| code);
                native.exits.insert(words.clone(), codes.collect());
            }
            for name in subcommands(&text) {
                let mut longer = words.clone();
                longer.push(name);
                walk(longer, native);
            }
        }
        let mut native = Native::default();
        walk(Vec::new(), &mut native);
        assert!(
            native.options.contains_key(&vec!["budget".to_owned()]),
            "the binary's subcommands are read"
        );
        native
    })
}

/// The exit codes of each command in the contract: in its tables (`| Command | Prototype | Arguments | Exit |`), every
/// number of the last cell, for each command its first cell names; and for the commands that have a section of their
/// own instead (`### \`moviola export\``), every number of the line `Exit: …` of that section, for each command its
/// title names.
fn contract_exits(text: &str) -> BTreeMap<String, BTreeSet<u8>> {
    let mut out: BTreeMap<String, BTreeSet<u8>> = BTreeMap::new();
    let mut in_table = false;
    let mut section: Vec<String> = Vec::new();
    for line in text.lines() {
        if let Some(title) = line.strip_prefix("### ") {
            section = code_spans(title).into_iter().map(str::to_owned).collect();
        } else if let Some(exits) = line.strip_prefix("Exit:") {
            let codes: Vec<u8> = exits
                .split(|c: char| !c.is_ascii_digit())
                .filter_map(|digits| digits.parse().ok())
                .collect();
            for command in &section {
                out.entry(command.clone())
                    .or_default()
                    .extend(codes.iter().copied());
            }
        }
        if line.starts_with("| Command | Prototype | Arguments | Exit |") {
            in_table = true;
            continue;
        }
        if !line.starts_with('|') {
            in_table = false;
            continue;
        }
        if !in_table || line.starts_with("|---") {
            continue;
        }
        let cells: Vec<&str> = line.trim_end().trim_end_matches('|').split('|').collect();
        let (Some(first), Some(last)) = (cells.get(1), cells.last()) else {
            continue;
        };
        let codes: BTreeSet<u8> = last
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|digits| digits.parse().ok())
            .collect();
        for span in code_spans(first) {
            let name: Vec<&str> = span
                .split_whitespace()
                .take_while(|word| !word.starts_with('<'))
                .collect();
            out.entry(name.join(" "))
                .or_default()
                .extend(codes.iter().copied());
        }
    }
    out
}

/// The CLI the skill is judged against.
struct Cli {
    table: Table,
    native: Native,
    contract_exits: BTreeMap<String, BTreeSet<u8>>,
}

impl Cli {
    fn of(table: Table) -> Cli {
        let contract = fs::read_to_string(workspace_root().join("docs/contract/commands.md"))
            .expect("the contract of the commands");
        Cli {
            table,
            native: native().clone(),
            contract_exits: contract_exits(&contract),
        }
    }

    fn native_heads(&self) -> BTreeSet<&str> {
        self.native
            .options
            .keys()
            .map(|words| words[0].as_str())
            .collect()
    }

    /// The exit codes of a command: the contract's, or those its `--help` declares; 0 always.
    fn exits(&self, command: &str) -> BTreeSet<u8> {
        let words: Vec<String> = command.split(' ').map(str::to_owned).collect();
        let mut codes = self
            .contract_exits
            .get(command)
            .cloned()
            .unwrap_or_default();
        codes.extend(self.native.exits.get(&words).into_iter().flatten());
        codes.insert(0);
        codes
    }
}

/// A call `regia …` of the skill: where, its text, and the options written apart after it on its line.
#[derive(Debug, Clone)]
struct Call {
    file: String,
    line: usize,
    text: String,
    apart: Vec<String>,
}

/// Every call of the skill: each code span that starts with `regia` and a lowercase word, outside a block, and each
/// line of a block that does; an option alone in a later span of the same line belongs to the last call of the line.
fn calls_of(files: &[(String, String)]) -> Vec<Call> {
    let mut calls = Vec::new();
    for (file, text) in files {
        let mut fenced = false;
        for (index, line) in text.lines().enumerate() {
            if line.trim().starts_with("```") {
                fenced = !fenced;
                continue;
            }
            let spans = if fenced {
                vec![line.trim()]
            } else {
                code_spans(line)
            };
            let mut last: Option<usize> = None;
            for span in spans {
                let span = span.trim();
                if is_call(span) {
                    calls.push(Call {
                        file: file.clone(),
                        line: index + 1,
                        text: span.to_owned(),
                        apart: Vec::new(),
                    });
                    last = Some(calls.len() - 1);
                } else if let Some(last) = last.filter(|_| is_option(span)) {
                    calls[last].apart.push(span.to_owned());
                }
            }
        }
    }
    calls
}

/// `regia`, blanks, and a lowercase letter.
fn is_call(span: &str) -> bool {
    span.strip_prefix(BIN_NAME).is_some_and(|rest| {
        let words = rest.trim_start();
        words.len() < rest.len() && words.starts_with(|c: char| c.is_ascii_lowercase())
    })
}

/// `--` and a lowercase letter.
fn is_option(span: &str) -> bool {
    span.strip_prefix("--")
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_lowercase()))
}

/// The value that stands for a quoted text or a placeholder.
const VALUE: &str = "VALUE";
/// An ellipsis alone: a value after an option that takes one, nothing elsewhere.
const ELLIPSIS: &str = "…";

/// The words of a call after `regia`: a quoted text and a placeholder in angle brackets, blanks and all, are one value;
/// the brackets, parentheses and punctuation around a word are not part of it.
fn tokens(call: &str) -> Vec<String> {
    let mut text = String::new();
    let mut chars = call.chars().peekable();
    while let Some(c) = chars.next() {
        let close = match c {
            '"' => '"',
            '<' if chars.peek().is_some_and(|next| *next != '<') => '>',
            _ => {
                text.push(c);
                continue;
            }
        };
        let rest: String = chars.clone().collect();
        match rest.find(close) {
            Some(end) if close == '"' || !rest[..end].contains('<') => {
                text.push_str(VALUE);
                for _ in 0..rest[..end].chars().count() + 1 {
                    chars.next();
                }
            }
            _ => text.push(c),
        }
    }
    text.split_whitespace()
        .skip(1)
        .filter_map(|word| {
            let stripped = word.trim_matches(|c| "[]()…,;.".contains(c));
            if !stripped.is_empty() {
                Some(stripped.to_owned())
            } else if word.contains('…') || word.contains("...") {
                Some(ELLIPSIS.to_owned())
            } else {
                None
            }
        })
        .collect()
}

/// A literal value, as the skill writes an enum's: a lowercase word, with underscores.
fn literal(value: &str) -> bool {
    value.starts_with(|c: char| c.is_ascii_lowercase())
        && value.chars().all(|c| c.is_ascii_lowercase() || c == '_')
}

/// A placeholder's first word, as the skill writes one where a command would be: `<…>`, a capital letter, `N`, `…`.
fn placeholder(word: &str) -> bool {
    word == VALUE
        || word == ELLIPSIS
        || word.starts_with(['<', '[', '"', '\''])
        || (word.len() <= 2 && word.starts_with(|c: char| c.is_ascii_uppercase()))
        || word.trim_start_matches('#').trim_matches(['<', '>']) == "N"
}

/// Something the CLI does not take, where the skill writes it.
#[derive(Debug, Clone)]
struct Finding {
    file: String,
    line: usize,
    /// The command, or the first word when there is none.
    command: String,
    option: Option<String>,
    what: String,
    call: String,
}

impl std::fmt::Display for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}:{}: {} — in `{}`",
            self.file, self.line, self.what, self.call
        )
    }
}

/// How a call was judged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Table,
    Binary,
    Placeholder,
    Unknown,
}

/// What the check found: the calls with how each was judged, the findings, and which exceptions it used.
#[derive(Debug, Default)]
struct Report {
    calls: Vec<(Call, Option<Kind>)>,
    options_checked: usize,
    findings: Vec<Finding>,
    reviewed: BTreeSet<usize>,
    foreign: BTreeSet<usize>,
    second_pass: usize,
}

/// The value an option of the table gets for the judge: a literal stays, for the table to judge; a placeholder of an
/// enum's value becomes the enum's first English value.
fn value_for(table: &Table, shape: &OptionShape<'_>, value: &str) -> String {
    let Some(name) = shape.enum_name else {
        return value.to_owned();
    };
    let first = table.enum_values(name).expect("the enum")[0];
    let one = |item: &str| {
        if literal(item) {
            item.to_owned()
        } else {
            first.to_owned()
        }
    };
    if shape.list {
        value.split(',').map(one).collect::<Vec<_>>().join(",")
    } else {
        one(value)
    }
}

/// The arguments of a call of a table command as the table's parser takes them: its options as written, an ellipsis
/// as a value after an option that waits for one and as nothing elsewhere, and the placeholders of an enum's values as
/// one of its values. An option that takes a value, written last without one, names the option in a sentence
/// (`regia project set --products`): it gets a placeholder. One followed by another option is still refused.
fn table_argv(table: &Table, command: &str, rest: &[String]) -> Vec<String> {
    let options = table.options(command).expect("a command of the table");
    let positionals = table.positionals(command).expect("a command of the table");
    let mut argv = Vec::new();
    let mut waiting: Option<OptionShape<'_>> = None;
    let mut many: Option<OptionShape<'_>> = None;
    let mut place = 0;
    for token in rest {
        if token.starts_with("--") {
            let (name, joined) = match token.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (token.as_str(), None),
            };
            (waiting, many) = (None, None);
            match (options.get(name), joined) {
                (Some(shape), Some(value)) => {
                    argv.push(format!("{name}={}", value_for(table, shape, value)));
                }
                (Some(shape), None) => {
                    argv.push(name.to_owned());
                    if shape.many {
                        many = Some(*shape);
                    } else if !shape.flag {
                        waiting = Some(*shape);
                    }
                }
                (None, _) => argv.push(token.clone()),
            }
        } else if token == ELLIPSIS {
            if let Some(shape) = waiting.take() {
                argv.push(value_for(table, &shape, VALUE));
            }
        } else if let Some(shape) = waiting.take().or(many) {
            argv.push(value_for(table, &shape, token));
        } else {
            let value = match positionals.get(place).copied().flatten() {
                Some(name) if !literal(token) => {
                    table.enum_values(name).expect("the enum")[0].to_owned()
                }
                _ => token.clone(),
            };
            argv.push(value);
            place += 1;
        }
    }
    if let Some(shape) = waiting {
        argv.push(value_for(table, &shape, VALUE));
    }
    argv
}

/// What the table's parser said, as a finding's sentence and the option it is about.
fn refusal(error: &FacadeError) -> (String, Option<String>) {
    match error {
        FacadeError::UnknownArgument { command, argument } => (
            format!("option `{argument}` of `{command}`"),
            Some(argument.clone()),
        ),
        FacadeError::MissingValue { argument, .. }
        | FacadeError::FlagWithValue { argument, .. } => {
            (error.to_string(), Some(argument.clone()))
        }
        other => (other.to_string(), None),
    }
}

/// The skill's calls against `cli`.
fn check(files: &[(String, String)], cli: &Cli) -> Report {
    let mut report = Report::default();
    let heads = cli.native_heads();
    let mut findings = Vec::new();
    for call in calls_of(files) {
        let words = tokens(&call.text);
        let head: Vec<&str> = words
            .iter()
            .map(String::as_str)
            .filter(|word| !word.starts_with('-'))
            .collect();
        let finding = |command: &str, option: Option<String>, what: String| Finding {
            file: call.file.clone(),
            line: call.line,
            command: command.to_owned(),
            option,
            what,
            call: call.text.clone(),
        };
        let apart: Vec<String> = call
            .apart
            .iter()
            .filter_map(|span| span.split_whitespace().next())
            .map(|option| option.split('=').next().unwrap().to_owned())
            .collect();
        let written: Vec<String> = words
            .iter()
            .filter(|word| word.starts_with("--"))
            .map(|word| word.split('=').next().unwrap().to_owned())
            .collect();
        report.options_checked += written.len() + apart.len();
        let kind = if head.first().is_some_and(|word| heads.contains(word)) {
            let sub: Vec<String> = head
                .iter()
                .take_while(|word| word.chars().all(|c| c.is_ascii_lowercase() || c == '-'))
                .take(3)
                .map(|word| (*word).to_owned())
                .collect();
            let known = (1..=sub.len())
                .rev()
                .map(|n| sub[..n].to_vec())
                .find(|words| cli.native.options.contains_key(words));
            match known {
                Some(words) => {
                    let name = words.join(" ");
                    let options = &cli.native.options[&words];
                    for option in written.iter().chain(&apart) {
                        if !options.contains(option) {
                            findings.push(finding(
                                &name,
                                Some(option.clone()),
                                format!("option `{option}` of `{name}`"),
                            ));
                        }
                    }
                }
                None => findings.push(finding(
                    &sub.join(" "),
                    None,
                    format!("the binary does not know `{}`", sub.join(" ")),
                )),
            }
            Some(Kind::Binary)
        } else if let Some((name, rest)) = cli.table.split_command(&words) {
            let argv = table_argv(&cli.table, &name, rest);
            if let Err(error) = cli.table.python_argv(&name, &argv) {
                let (what, option) = refusal(&error);
                findings.push(finding(&name, option, what));
            }
            let options = cli.table.options(&name).expect("a command of the table");
            for option in &apart {
                if option != "--json" && !options.contains_key(option.as_str()) {
                    findings.push(finding(
                        &name,
                        Some(option.clone()),
                        format!("option `{option}` of `{name}`"),
                    ));
                }
            }
            Some(Kind::Table)
        } else if head.first().is_none_or(|word| placeholder(word)) {
            Some(Kind::Placeholder)
        } else {
            let first = head[0];
            let shown = head.iter().take(2).copied().collect::<Vec<_>>().join(" ");
            findings.push(finding(
                first,
                None,
                format!("command `{shown}` is neither in the table nor the binary's"),
            ));
            Some(Kind::Unknown)
        };
        report.calls.push((call, kind));
    }
    findings.extend(second_pass(files, cli, &mut report));
    for finding in findings {
        let key = (finding.command.as_str(), finding.option.as_deref());
        match REVIEWED.iter().position(|(file, command, option, _)| {
            finding.file == *file && (*command, *option) == key
        }) {
            Some(index) => {
                report.reviewed.insert(index);
            }
            None => report.findings.push(finding),
        }
    }
    report
}

/// What the first pass does not see: a call written without `regia` (`step finish --project …`) in a span that starts
/// with a command of the table and holds an option; `regia` inside a line of a block, not at its start; and an option
/// in a span of its own on a line with no call, which must be an option of the table or of the binary, or one of
/// [`FOREIGN_OPTIONS`].
fn second_pass(files: &[(String, String)], cli: &Cli, report: &mut Report) -> Vec<Finding> {
    let mut known: BTreeSet<String> = cli.native.options.values().flatten().cloned().collect();
    known.insert("--json".to_owned());
    for command in cli.table.command_names() {
        known.extend(
            cli.table
                .options(command)
                .unwrap()
                .keys()
                .map(|option| (*option).to_owned()),
        );
    }
    let mut findings = Vec::new();
    for (file, text) in files {
        let mut fenced = false;
        for (index, line) in text.lines().enumerate() {
            if line.trim().starts_with("```") {
                fenced = !fenced;
                continue;
            }
            let finding = |command: &str, option: &str, what: String, call: &str| Finding {
                file: file.clone(),
                line: index + 1,
                command: command.to_owned(),
                option: Some(option.to_owned()),
                what,
                call: call.to_owned(),
            };
            if fenced {
                if let Some(inner) = line
                    .find(&format!("{BIN_NAME} "))
                    .filter(|inner| *inner > 0)
                    && is_call(&line[inner..])
                {
                    report.second_pass += 1;
                    findings.extend(prefixless(
                        cli,
                        &line[inner..],
                        "a line of a block",
                        &finding,
                    ));
                }
                continue;
            }
            let spans = code_spans(line);
            let has_call = spans.iter().any(|span| is_call(span.trim()));
            for span in spans {
                let text = span.trim();
                let words: Vec<&str> = text.split_whitespace().collect();
                let named = words.first().is_some_and(|first| {
                    cli.table.knows_command(first)
                        || words.get(1).is_some_and(|second| {
                            cli.table.knows_command(&format!("{first} {second}"))
                        })
                });
                if !text.starts_with(BIN_NAME) && text.contains("--") && named {
                    report.second_pass += 1;
                    findings.extend(prefixless(
                        cli,
                        &format!("{BIN_NAME} {text}"),
                        "a call without `regia`",
                        &finding,
                    ));
                } else if is_option(text) && words.len() <= 2 && !has_call {
                    let option = words[0].split('=').next().unwrap();
                    if known.contains(option) {
                        continue;
                    }
                    // Counted as the script of #861 counted it: the options alone that are not the CLI's.
                    report.second_pass += 1;
                    match FOREIGN_OPTIONS.iter().position(|(name, _)| *name == option) {
                        Some(index) => {
                            report.foreign.insert(index);
                        }
                        None => findings.push(finding(
                            "",
                            option,
                            format!(
                                "option `{text}` in a span of its own is no option of the table nor of the binary"
                            ),
                            text,
                        )),
                    }
                }
            }
        }
    }
    findings
}

/// A call the first pass does not attribute, judged on its options alone against its command of the table.
fn prefixless(
    cli: &Cli,
    call: &str,
    kind: &str,
    finding: &dyn Fn(&str, &str, String, &str) -> Finding,
) -> Vec<Finding> {
    let words = tokens(call);
    let Some((name, rest)) = cli.table.split_command(&words) else {
        return Vec::new();
    };
    let options = cli.table.options(&name).unwrap();
    rest.iter()
        .filter(|word| word.starts_with("--"))
        .map(|word| word.split('=').next().unwrap())
        .filter(|option| *option != "--json" && !options.contains_key(option))
        .map(|option| {
            finding(
                &name,
                option,
                format!("option `{option}` of `{name}` ({kind})"),
                call,
            )
        })
        .collect()
}

/// Every exit code the skill declares: by file, line and its text, and the code.
fn declarations(files: &[(String, String)]) -> Vec<(String, usize, String, u8)> {
    let mut out = Vec::new();
    for (file, text) in files {
        for (index, line) in text.lines().enumerate() {
            for (_, code) in exit_codes(line) {
                out.push((file.clone(), index + 1, line.to_owned(), code));
            }
        }
    }
    out
}

/// The declarations against [`EXIT_DECLARATIONS`] and the CLI: each must be in the list once, with a code its command
/// has; returns the problems and the entries used.
fn check_exits(files: &[(String, String)], cli: &Cli) -> (Vec<String>, BTreeSet<usize>) {
    let mut problems = Vec::new();
    let mut used = BTreeSet::new();
    for (file, line, text, code) in declarations(files) {
        let entries: Vec<usize> = EXIT_DECLARATIONS
            .iter()
            .enumerate()
            .filter(|(_, (name, fragment, declared, _))| {
                *name == file && text.contains(fragment) && *declared == code
            })
            .map(|(index, _)| index)
            .collect();
        let [index] = entries[..] else {
            problems.push(format!(
                "{file}:{line}: exit {code} matches {} entries of the list of declarations, not one",
                entries.len()
            ));
            continue;
        };
        used.insert(index);
        if let Subject::Command(command) = EXIT_DECLARATIONS[index].3 {
            let codes = cli.exits(command);
            if !codes.contains(&code) {
                problems.push(format!(
                    "{file}:{line}: `{command}` exits with {code}, says the skill, and its codes are {codes:?}"
                ));
            }
        }
    }
    (problems, used)
}

/// The rows of the table of chat commands in SKILL.md: the first cell of each, by its line.
fn chat_rows(skill: &str) -> Vec<(usize, String)> {
    skill
        .lines()
        .enumerate()
        .skip_while(|(_, line)| line.trim() != CHAT_COMMANDS)
        .skip(1)
        .take_while(|(_, line)| !line.starts_with("## "))
        .filter(|(_, line)| line.starts_with('|') && !line.starts_with("|---"))
        .skip(1)
        .filter_map(|(index, line)| {
            line.split('|')
                .nth(1)
                .map(|cell| (index + 1, cell.trim().to_owned()))
        })
        .collect()
}

/// How many times `open` … `close` encloses some text in `cell`.
fn quoted(cell: &str, open: char, close: char) -> usize {
    let mut count = 0;
    let mut rest = cell;
    while let Some(start) = rest.find(open) {
        let after = &rest[start + open.len_utf8()..];
        match after.find(close) {
            Some(end) if end > 0 => {
                count += 1;
                rest = &after[end + close.len_utf8()..];
            }
            Some(end) => rest = &after[end + close.len_utf8()..],
            None => break,
        }
    }
    count
}

/// Each row of the chat commands with as many English phrases ("…") as Italian ones («…»), at least one, unless
/// [`UNEVEN_PHRASES`] has it with those very counts; returns the problems and the exceptions used.
fn check_phrases(skill: &str) -> (Vec<String>, BTreeSet<usize>) {
    let rows = chat_rows(skill);
    let mut problems = Vec::new();
    let mut used = BTreeSet::new();
    if rows.is_empty() {
        problems.push(format!("SKILL.md has no table under `{CHAT_COMMANDS}`"));
    }
    for (line, cell) in rows {
        let english = quoted(&cell, '"', '"');
        let italian = quoted(&cell, '«', '»');
        let uneven = UNEVEN_PHRASES
            .iter()
            .position(|(fragment, _, _, _)| cell.contains(fragment));
        match uneven {
            Some(index)
                if (UNEVEN_PHRASES[index].1, UNEVEN_PHRASES[index].2) == (english, italian) =>
            {
                used.insert(index);
            }
            _ if english == italian && english > 0 => {}
            _ => problems.push(format!(
                "SKILL.md:{line}: {english} English and {italian} Italian phrases in `{cell}`"
            )),
        }
    }
    (problems, used)
}

#[test]
fn every_call_of_the_skill_is_one_the_cli_takes() {
    let files = skill_files();
    let cli = Cli::of(Table::embedded());
    let report = check(&files, &cli);
    let count = |kind: Kind| {
        report
            .calls
            .iter()
            .filter(|(_, judged)| *judged == Some(kind))
            .count()
    };
    let apart: usize = report.calls.iter().map(|(call, _)| call.apart.len()).sum();
    println!(
        "calls: {} (table {}, binary {}, placeholder {}, unknown {}); options checked: {}, of which written apart: {}; \
         second pass: {} spans; reviewed by hand: {} entries, foreign options: {} entries",
        report.calls.len(),
        count(Kind::Table),
        count(Kind::Binary),
        count(Kind::Placeholder),
        count(Kind::Unknown),
        report.options_checked,
        apart,
        report.second_pass,
        report.reviewed.len(),
        report.foreign.len(),
    );
    assert!(
        report.calls.len() > 100,
        "the skill's calls are read: {}",
        report.calls.len()
    );
    assert!(
        report.findings.is_empty(),
        "what the CLI does not take:\n{}",
        report
            .findings
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn every_exit_code_the_skill_declares_is_one_its_command_has() {
    let files = skill_files();
    let cli = Cli::of(Table::embedded());
    let (problems, _) = check_exits(&files, &cli);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn every_phrase_of_the_chat_commands_has_both_forms() {
    let files = skill_files();
    let skill = &files.iter().find(|(name, _)| name == "SKILL.md").unwrap().1;
    let (problems, _) = check_phrases(skill);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// An exception that no longer matches anything is stale: the closed lists hold only what the skill still needs.
#[test]
fn every_exception_is_still_needed() {
    let files = skill_files();
    let cli = Cli::of(Table::embedded());
    let report = check(&files, &cli);
    let (_, exits) = check_exits(&files, &cli);
    let skill = &files.iter().find(|(name, _)| name == "SKILL.md").unwrap().1;
    let (_, phrases) = check_phrases(skill);
    let mut stale = Vec::new();
    for (index, (file, command, option, reason)) in REVIEWED.iter().enumerate() {
        if !report.reviewed.contains(&index) {
            stale.push(format!("REVIEWED {file} `{command}` {option:?} ({reason})"));
        }
    }
    for (index, (option, reason)) in FOREIGN_OPTIONS.iter().enumerate() {
        if !report.foreign.contains(&index) {
            stale.push(format!("FOREIGN_OPTIONS `{option}` ({reason})"));
        }
    }
    for (index, (file, fragment, code, _)) in EXIT_DECLARATIONS.iter().enumerate() {
        if !exits.contains(&index) {
            stale.push(format!("EXIT_DECLARATIONS {file} `{fragment}` exit {code}"));
        }
    }
    for (index, (fragment, _, _, reason)) in UNEVEN_PHRASES.iter().enumerate() {
        if !phrases.contains(&index) {
            stale.push(format!("UNEVEN_PHRASES `{fragment}` ({reason})"));
        }
    }
    assert!(
        stale.is_empty(),
        "stale exceptions, to remove:\n{}",
        stale.join("\n")
    );
}

/// The negative controls of the acceptance of #908, on altered copies: a table without the row of `task new
/// --status`, a skill with an option that neither the table nor the binary has, and a row of the chat commands
/// without one of its Italian phrases. Each turns the check red; the unaltered copies are green.
#[test]
fn a_missing_row_an_unknown_option_or_a_missing_form_turns_it_red() {
    let files = skill_files();
    let row = "\"--status\" = { to = \"--stato\", enum = \"status\" }";
    let without_row = table_on_disk(|name, text| {
        if name == "task.toml" {
            assert_eq!(
                text.matches(row).count(),
                1,
                "the row of `task new --status`"
            );
            text.replacen(row, "", 1)
        } else {
            text
        }
    });
    assert!(
        check(&files, &Cli::of(table_on_disk(|_, text| text)))
            .findings
            .is_empty()
    );
    let report = check(&files, &Cli::of(without_row));
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.command == "task new"
                && finding.option.as_deref() == Some("--status")),
        "{:?}",
        report.findings
    );

    let cli = Cli::of(Table::embedded());
    for (call, altered) in [
        (
            "`regia task list --project X`",
            "`regia task list --project X --no-such-option`",
        ),
        ("`regia brief`", "`regia brief --no-such-option`"),
    ] {
        let skill: Vec<(String, String)> = files
            .iter()
            .map(|(name, text)| {
                let text = if name == "SKILL.md" {
                    assert!(text.contains(call), "{call}");
                    text.replacen(call, altered, 1)
                } else {
                    text.clone()
                };
                (name.clone(), text)
            })
            .collect();
        let report = check(&skill, &cli);
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.option.as_deref() == Some("--no-such-option")),
            "{altered}: {:?}",
            report.findings
        );
    }

    let skill = &files.iter().find(|(name, _)| name == "SKILL.md").unwrap().1;
    assert!(check_phrases(skill).0.is_empty());
    let form = " / «scarta #N»";
    assert!(skill.contains(form));
    let (problems, _) = check_phrases(&skill.replacen(form, "", 1));
    assert!(
        problems
            .iter()
            .any(|problem| problem.contains("approve #N")),
        "{problems:?}"
    );
}

/// The scanners on the forms the skill writes: code spans, options, exit codes, calls and their words.
#[test]
fn the_scanners_read_what_the_skill_writes() {
    assert_eq!(code_spans("a `b` c `d e` ``f`"), vec!["b", "d e", "f"]);
    assert_eq!(code_spans("no `end"), Vec::<&str>::new());
    assert_eq!(
        long_options("  --min-interval <S>  with `--cache`, not x--y nor ---z; --a1-b"),
        ["--a1-b", "--cache", "--min-interval"]
            .into_iter()
            .map(str::to_owned)
            .collect()
    );
    let codes: Vec<u8> = exit_codes(
        "If it exits with **3**; exit 0; Exits 1 when; exit code 2; exiting 5; unexits 7; exits",
    )
    .into_iter()
    .map(|(_, code)| code)
    .collect();
    assert_eq!(codes, [3, 0, 1, 2, 5]);
    assert!(
        is_call("regia task list")
            && !is_call(BIN_NAME)
            && !is_call("regia Task")
            && !is_call("regiax a")
    );
    assert_eq!(
        tokens("regia step finish --project <id> --holder <your id> [--file <path>]…"),
        [
            "step",
            "finish",
            "--project",
            VALUE,
            "--holder",
            VALUE,
            "--file",
            VALUE
        ]
    );
    assert_eq!(
        tokens("regia task new … --body \"<raw text>\" --status inbox"),
        [
            "task", "new", ELLIPSIS, "--body", VALUE, "--status", "inbox"
        ]
    );
    assert_eq!(
        tokens("regia moviola record milestone --file - <<'JSON'"),
        ["moviola", "record", "milestone", "--file", "-", "<<'JSON'"]
    );
    let table = Table::embedded();
    // A placeholder of an enum's value is the enum's first English value, in the table's order.
    let first = table.enum_values("status").unwrap()[0];
    assert_eq!(
        table_argv(
            &table,
            "task new",
            &tokens("regia task new --title … --status <s>")[2..]
        ),
        ["--title", VALUE, "--status", first]
    );
    assert_eq!(
        table_argv(
            &table,
            "task status",
            &tokens("regia task status N done")[2..]
        ),
        ["N", "done"]
    );
    assert_eq!(
        table_argv(
            &table,
            "task status",
            &tokens("regia task status N <status>")[2..]
        ),
        ["N", first]
    );
    assert_eq!(
        table_argv(
            &table,
            "task status",
            &tokens("regia task status --comment")[2..]
        ),
        ["--comment", VALUE]
    );
    // An option followed by another one has no value: the table refuses it.
    let argv = table_argv(
        &table,
        "task status",
        &tokens("regia task status N done --comment --role worker")[2..],
    );
    assert!(matches!(
        table.python_argv("task status", &argv),
        Err(FacadeError::MissingValue { .. })
    ));
    // A literal that is no value of the enum stays, and the table refuses it.
    let argv = table_argv(
        &table,
        "task status",
        &tokens("regia task status N approve")[2..],
    );
    assert!(matches!(
        table.python_argv("task status", &argv),
        Err(FacadeError::UnknownEnumValue { .. })
    ));
}

/// The contract's exit codes, read from its tables, for the commands the skill names.
#[test]
fn the_contract_gives_the_exit_codes_of_the_commands() {
    let contract = fs::read_to_string(workspace_root().join("docs/contract/commands.md")).unwrap();
    let exits = contract_exits(&contract);
    let codes = |command: &str| exits.get(command).cloned().unwrap_or_default();
    assert_eq!(codes("step start"), [0, 3].into());
    assert_eq!(codes("step finish"), [0, 1, 3].into());
    assert!(codes("lock acquire").contains(&3));
    assert!(
        codes("moviola export").contains(&1),
        "the line `Exit:` of its section"
    );
    assert_eq!(codes("dailies start"), [0, 1, 3].into());
    assert_eq!(codes("task status"), [0, 1].into());
    assert!(exits.contains_key("init plan") && exits.contains_key("init"));
    assert!(
        !exits.contains_key("REGIA_ENGINE"),
        "only the tables of the commands"
    );
    let workers = native().exits.get(&vec!["workers".to_owned()]);
    assert!(
        workers.is_some_and(|codes| codes.contains(&1)),
        "{workers:?}"
    );
}

/// The words that go before each command or file of the prototype, as SKILL.md §1 says.
const MARK: &str = "only with the prototype";

/// What asks for the prototype: its scripts, its controller's configuration, and the `regia` commands only it answers
/// (`docs/contract/commands.md`, «Where a command runs»).
const PROTOTYPE_ONLY: [&str; 7] = [
    "python -m tools.",
    "python tools/",
    "config/controller.json",
    "regia compact-decisions",
    "regia lighten",
    "regia task archive-children",
    "budget --account",
];

/// The skill's bytes once the adoption of a project born elsewhere (`references/adoption.md`) entered it: it may grow
/// 3 % at most.
const BYTES_BEFORE: usize = 296_165;

/// The skill as `init` renders it, with these values for the prototype's folder.
fn rendered(files: &[(String, String)], regia_home: Option<&str>) -> Vec<(String, String)> {
    let skill = regia_core::init::Skill {
        name: SKILL.rsplit('/').next().unwrap().to_owned(),
        files: files
            .iter()
            .map(|(name, text)| (name.clone(), text.clone().into_bytes()))
            .collect(),
    };
    let values = regia_core::init::SkillValues {
        regia_home: regia_home.map(str::to_owned),
        home: Some("H:\\people\\ann".to_owned()),
        tracker_repo: Some("example/tracker".to_owned()),
        desk_project: Some("desk".to_owned()),
    };
    regia_core::init::render(&skill, &values, '\\')
        .expect("the skill renders")
        .into_iter()
        .map(|(name, bytes)| (name, String::from_utf8(bytes).expect("UTF-8")))
        .collect()
}

/// Every line that asks for the prototype without the mark before it: earlier on its line; for a line of a block, in
/// the last line before the block; or in the file's opening paragraph, which then holds for the whole file.
fn unmarked(files: &[(String, String)]) -> Vec<String> {
    let mut out = Vec::new();
    for (file, text) in files {
        let lines: Vec<&str> = text.lines().collect();
        let opening = lines
            .iter()
            .find(|line| !line.trim().is_empty() && !line.starts_with('#'))
            .is_some_and(|line| line.to_lowercase().contains(MARK));
        let mut fenced = false;
        let mut before_block = String::new();
        for (index, line) in lines.iter().enumerate() {
            if line.trim().starts_with("```") {
                if !fenced {
                    before_block = lines[..index]
                        .iter()
                        .rev()
                        .find(|line| !line.trim().is_empty())
                        .map(|line| line.to_lowercase())
                        .unwrap_or_default();
                }
                fenced = !fenced;
                continue;
            }
            let lower = line.to_lowercase();
            for wanted in PROTOTYPE_ONLY {
                let Some(at) = lower.find(wanted) else {
                    continue;
                };
                let marked = opening
                    || lower[..at].contains(MARK)
                    || (fenced && before_block.contains(MARK));
                if !marked {
                    out.push(format!(
                        "{file}:{}: `{wanted}` with no «{MARK}» before it",
                        index + 1
                    ));
                }
            }
        }
    }
    out
}

/// Rendered without the prototype, the skill has no placeholder left and no empty path, and each
/// command or file of the prototype comes after the words that say so. The source has the placeholder once, alone, and
/// the skill grew at most 3 %. A negative control without one mark turns the check red.
#[test]
fn without_the_prototype_the_skill_renders_whole_and_says_so_before_each_command() {
    let files = skill_files();
    let places: Vec<(String, usize)> = files
        .iter()
        .flat_map(|(name, text)| {
            text.match_indices("{{REGIA_HOME}}")
                .map(move |(at, _)| (name.clone(), at))
        })
        .collect();
    assert_eq!(
        places.len(),
        1,
        "one place for the prototype's folder: {places:?}"
    );
    let (name, at) = &places[0];
    let text = &files.iter().find(|(file, _)| file == name).unwrap().1;
    let after = text[at + "{{REGIA_HOME}}".len()..].chars().next();
    assert!(
        name == "SKILL.md" && !matches!(after, Some('/' | '\\')),
        "alone, in SKILL.md, with no path after it: {name}, {after:?}"
    );
    let bytes: usize = files.iter().map(|(_, text)| text.len()).sum();
    assert!(
        bytes * 100 <= BYTES_BEFORE * 103,
        "the skill grew past 3 %: {bytes} bytes"
    );

    let without = rendered(&files, None);
    for (file, text) in &without {
        assert!(!text.contains("{{") && !text.contains("}}"), "{file}");
    }
    let skill = &without
        .iter()
        .find(|(file, _)| file == "SKILL.md")
        .unwrap()
        .1;
    assert!(
        skill.contains("on this machine: none."),
        "the line reads `none`"
    );
    let missing = unmarked(&without);
    assert!(missing.is_empty(), "{}", missing.join("\n"));
    // The dailies' note goes in the desk's folder, as `notes_home` of the runtime puts the app's (#975).
    let dailies = &without
        .iter()
        .find(|(file, _)| file == "references/dailies.md")
        .unwrap()
        .1;
    assert!(
        dailies.contains("without it, the folder of the project `desk`"),
        "where the note goes without the prototype"
    );

    let row = "| Only with the prototype (§5). Reconnaissance role";
    assert!(skill.contains(row));
    let altered: Vec<(String, String)> = without
        .iter()
        .map(|(file, text)| {
            let text = if file == "SKILL.md" {
                text.replacen(row, "| Reconnaissance role", 1)
            } else {
                text.clone()
            };
            (file.clone(), text)
        })
        .collect();
    let found = unmarked(&altered);
    assert!(
        found.iter().any(|line| line.contains("python -m tools.")),
        "{found:?}"
    );
}

/// Rendered with the prototype, its folder is in SKILL.md, and each of its policy files is named
/// where it applies with the words that say it prevails.
#[test]
fn with_the_prototype_its_policies_are_named_and_prevail() {
    let with = rendered(&skill_files(), Some("P:\\regia"));
    let skill = &with.iter().find(|(file, _)| file == "SKILL.md").unwrap().1;
    let line = skill
        .lines()
        .find(|line| line.contains("on this machine: P:\\regia."))
        .expect("the prototype's folder");
    assert!(line.contains("`<prototype>/policies/` prevail"), "{line}");
    for policy in [
        "models.yaml",
        "gates.yaml",
        "fine-worker.yaml",
        "worker.yaml",
        "budget.yaml",
    ] {
        let named = format!("`<prototype>/policies/{policy}`");
        assert!(
            with.iter().any(|(_, text)| text
                .lines()
                .any(|line| line.contains(&named) && line.contains("prevail"))),
            "{named} prevails somewhere"
        );
    }
}

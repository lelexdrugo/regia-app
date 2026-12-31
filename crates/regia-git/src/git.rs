//! One call of the user's git: a typed argv on the pinned program, and what it gave, read as the
//! prototype's `_git` reads it.

use std::path::Path;
use std::time::Duration;

use regia_exec::{Args, DossierPath, ExecError, GitRef, Limits, Pin, Program, Text};

/// The deadline of every call, the prototype's `GIT_TIMEOUT_S`.
pub const TIMEOUT: Duration = Duration::from_secs(120);

/// The calls that write to the repo or its remote, and run the user's hooks or other tools of the user's
/// choosing: they do not get the settings of a read (regia-exec, rule 8). `fetch` is one: it writes
/// the remote-tracking refs.
const WRITES: [&str; 5] = ["fetch", "merge", "add", "commit", "push"];

/// The deadline of the reads of the checks of a dossier's files, the prototype's in `tools/prove_git.py`.
pub const LOCAL_TIMEOUT: Duration = Duration::from_secs(30);

/// Why the files under a folder of a repo were not listed: the folder is no repo, or git did not answer; or git did
/// not list them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unlisted {
    NoRepo,
    NotListed,
}

/// The exit codes the prototype gives a call past its deadline, and a git that could not start.
pub(crate) const TIMED_OUT: i32 = 124;
pub(crate) const NOT_RUN: i32 = 127;

/// The user's git at its pinned path.
#[derive(Debug, Clone)]
pub struct Git {
    pin: Pin,
}

/// What a call gave: its exit code, its stdout without the line breaks at its end, and its stderr
/// trimmed. Both are decoded as the prototype decodes them: UTF-8 with invalid bytes replaced, and
/// every line break read as `\n`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Run {
    pub fn ok(&self) -> bool {
        self.code == 0
    }
}

/// A commit's date as git reads it from `GIT_AUTHOR_DATE` and `GIT_COMMITTER_DATE`: seconds since the
/// epoch, and the offset from UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GitDate {
    epoch: i64,
    offset_minutes: i32,
}

impl GitDate {
    pub fn new(epoch: i64, offset_seconds: i32) -> Self {
        Self {
            epoch,
            offset_minutes: offset_seconds / 60,
        }
    }

    /// `@<epoch> +hhmm`, git's own form.
    pub fn as_env(&self) -> String {
        let sign = if self.offset_minutes < 0 { '-' } else { '+' };
        let minutes = self.offset_minutes.unsigned_abs();
        format!(
            "@{} {sign}{:02}{:02}",
            self.epoch,
            minutes / 60,
            minutes % 60
        )
    }
}

impl Git {
    /// `REGIA_GIT` when it is set, otherwise the search of this process (regia-exec).
    pub fn resolve() -> Result<Git, ExecError> {
        Ok(Git {
            pin: Pin::resolve(Program::Git)?,
        })
    }

    /// The git at `pin`.
    pub fn at(pin: Pin) -> Git {
        Git { pin }
    }

    /// The URL of the remote `origin` of the repo in `folder`, as git gives it: the prototype's `url_remote` reads
    /// it the same way. `None` when there is no such remote, when `folder` is no repo, or when git does not answer:
    /// a failure is an absence here, never an error, and its message is not kept, so nothing of the call can reach
    /// a log. The URL may carry credentials (`https://user:token@host/…`): it is for the caller to reduce to what
    /// it shows, as `regia_core::moviola::normalize_remote` does, and not to print or to store.
    pub fn origin_url(&self, folder: &Path) -> Option<String> {
        let run = self.run(folder, call::origin_url(), None);
        Some(run.stdout.trim().to_owned()).filter(|url| run.ok() && !url.is_empty())
    }

    /// The text of `path` as the commit `rev` has it (`git show <rev>:<path>`), read as the prototype reads the state
    /// of a step before: a run that fails is a version that is not there, with git's stderr.
    pub fn file_at(&self, folder: &Path, rev: &GitRef, path: &DossierPath) -> Run {
        match Text::parse(&format!("{}:{}", rev.as_str(), path.as_str())) {
            Ok(spec) => self.run(folder, call::show_file(&spec), None),
            Err(error) => Run {
                code: NOT_RUN,
                stdout: String::new(),
                stderr: error.to_string(),
            },
        }
    }

    /// The last two commits that touched `path`, newest first, one hash a line (`git log -2 --format=%H -- <path>`).
    pub fn last_two_commits_of(&self, folder: &Path, path: &DossierPath) -> Run {
        self.run(folder, call::last_two_commits_of(path), None)
    }

    /// The commits of the repo in `folder`, newest first, one a line: its hash, a tab, its committer's instant (`git log
    /// --format=%H%x09%cI`), as the moviola's `commit_dal` reads them. `None` when git fails, `folder` is no repo or the
    /// repo has no commit: the prototype's `_git` gives nothing then.
    pub fn commit_log(&self, folder: &Path) -> Option<String> {
        let run = self.run(folder, call::commit_log(), None);
        run.ok().then_some(run.stdout)
    }

    /// Whether `name` names a commit of the repo in `folder` (`git cat-file -e <name>^{commit}`), as the moviola's
    /// `commit_esiste` asks. A name that is no value of an argument names none.
    pub fn has_commit(&self, folder: &Path, name: &str) -> bool {
        Text::parse(&format!("{name}^{{commit}}"))
            .is_ok_and(|spec| self.run(folder, call::object_exists(&spec), None).ok())
    }

    /// The full hash of the commit `name` names (`git rev-parse --verify --quiet <name>^{commit}`), as the moviola's
    /// `commit_completo` asks; `None` when it names none.
    pub fn commit_hash(&self, folder: &Path, name: &str) -> Option<String> {
        let spec = Text::parse(&format!("{name}^{{commit}}")).ok()?;
        let run = self.run(folder, call::verify(&spec), None);
        Some(run.stdout.trim().to_owned()).filter(|hash| run.ok() && !hash.is_empty())
    }

    /// The files under `under` of the repo in `folder` that are new or changed since the last commit pushed, as the
    /// prototype's `prove_da_controllare` lists them: those of the commits since the branch left its upstream, as the
    /// remote-tracking ref already fetched has it, the changed ones and the untracked ones git does not ignore; a file
    /// deleted is none. Without an upstream, every file tracked or untracked. Sorted, each once, relative to `folder`.
    /// Local git only, each call within [`LOCAL_TIMEOUT`].
    ///
    /// # Errors
    ///
    /// [`Unlisted`]: the folder is no repo or git did not answer, or git did not list the files.
    pub fn changed_since_pushed(
        &self,
        folder: &Path,
        under: &DossierPath,
    ) -> Result<Vec<String>, Unlisted> {
        let run = |args: Args| self.run_within(folder, args, None, LOCAL_TIMEOUT);
        // Two reads at once, the others only when one fails (#894/V8): the files changed since the commit the branch
        // left its upstream at, in one call, and the untracked ones. Whether the folder is a repo is asked only when the
        // untracked ones were not listed, as listing them needs one.
        let (since_pushed, untracked) = std::thread::scope(|scope| {
            let since = scope.spawn(|| run(call::changed_since_upstream(under)));
            let untracked = run(call::untracked(under));
            let since = since.join().unwrap_or_else(|_| Run {
                code: NOT_RUN,
                stdout: String::new(),
                stderr: "the read stopped".to_owned(),
            });
            (since, untracked)
        });
        if !untracked.ok() && !run(call::git_dir()).ok() {
            return Err(Unlisted::NoRepo);
        }
        let tracked = if since_pushed.ok() {
            since_pushed
        } else {
            // No upstream, no single commit in common with it, or a git without `--merge-base`: the prototype's steps.
            let merge_base = run(call::merge_base_upstream());
            let base = Some(merge_base.stdout.trim().to_owned())
                .filter(|base| merge_base.ok() && !base.is_empty());
            match base.as_deref().map(Text::parse) {
                Some(Ok(base)) => run(call::changed_since(&base, under)),
                Some(Err(error)) => Run {
                    code: NOT_RUN,
                    stdout: String::new(),
                    stderr: error.to_string(),
                },
                None => run(call::tracked(under)),
            }
        };
        if !tracked.ok() || !untracked.ok() {
            return Err(Unlisted::NotListed);
        }
        let names: std::collections::BTreeSet<String> = tracked
            .stdout
            .split('\0')
            .chain(untracked.stdout.split('\0'))
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect();
        Ok(names.into_iter().collect())
    }

    /// The day of the last commit that touched `path` in the repo in `folder`, as its committer's instant
    /// (`git log -1 --format=%cI -- <path>`); `None` when no commit did, or git did not answer. Within
    /// [`LOCAL_TIMEOUT`].
    pub fn last_commit_instant(&self, folder: &Path, path: &DossierPath) -> Option<String> {
        let run = self.run_within(folder, call::last_commit_of(path), None, LOCAL_TIMEOUT);
        Some(run.stdout.trim().to_owned()).filter(|instant| run.ok() && !instant.is_empty())
    }

    /// Runs `args` in `folder`. `date`, when given, is the date of the commit the call makes.
    pub(crate) fn run(&self, folder: &Path, args: Args, date: Option<GitDate>) -> Run {
        self.run_within(folder, args, date, TIMEOUT)
    }

    /// [`Git::run`] with a deadline of its own, `limit`, in place of [`TIMEOUT`].
    pub(crate) fn run_within(
        &self,
        folder: &Path,
        args: Args,
        date: Option<GitDate>,
        limit: Duration,
    ) -> Run {
        let subcommand = args
            .tokens()
            .next()
            .map_or_else(String::new, |token| token.to_string_lossy().into_owned());
        let mut launch = self.pin.launch(args, folder).limits(Limits {
            timeout: limit,
            ..Limits::default()
        });
        if WRITES.contains(&subcommand.as_str()) {
            launch = launch.writing();
        }
        if let Some(date) = date {
            launch = launch
                .env("GIT_AUTHOR_DATE", date.as_env())
                .env("GIT_COMMITTER_DATE", date.as_env());
        }
        match launch.run() {
            Ok(output) => Run {
                code: output.status.code().unwrap_or(-1),
                stdout: decoded(&output.stdout)
                    .trim_end_matches(['\r', '\n'])
                    .to_owned(),
                stderr: decoded(&output.stderr).trim().to_owned(),
            },
            Err(ExecError::TimedOut { limit, .. }) => Run {
                code: TIMED_OUT,
                stdout: String::new(),
                stderr: format!(
                    "git {subcommand}: no answer within {} s",
                    limit.as_secs_f64()
                ),
            },
            Err(error) => Run {
                code: NOT_RUN,
                stdout: String::new(),
                stderr: format!("git cannot run: {error}"),
            },
        }
    }
}

/// Python's text mode: invalid UTF-8 replaced, `\r\n` and `\r` read as `\n`.
fn decoded(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

/// The last line of `text` that is not blank, trimmed: the prototype's `_ultima`, the part of git's
/// stderr a reason quotes.
pub(crate) fn last_line(text: &str) -> String {
    text.split(is_line_break)
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .unwrap_or("(no message)")
        .to_owned()
}

/// The line boundaries of Python's `str.splitlines`.
pub(crate) fn is_line_break(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r'
            | '\u{b}'
            | '\u{c}'
            | '\u{1c}'
            | '\u{1d}'
            | '\u{1e}'
            | '\u{85}'
            | '\u{2028}'
            | '\u{2029}'
    )
}

/// The argv of each call, in the prototype's order. Values are typed; paths come after `--`.
pub(crate) mod call {
    use super::*;

    pub fn show_toplevel() -> Args {
        Args::new().word("rev-parse").word("--show-toplevel")
    }

    /// The current branch, short; fails on a detached HEAD.
    pub fn branch() -> Args {
        Args::new()
            .word("symbolic-ref")
            .word("--short")
            .word("-q")
            .word("HEAD")
    }

    /// The current branch as the warnings read it: nothing, and no failure, on a detached HEAD.
    pub fn show_current() -> Args {
        Args::new().word("branch").word("--show-current")
    }

    /// Every local branch and every ref of the remote `origin`, one a line: whether it is `HEAD`'s, its name, its
    /// commit and the ref it points to, separated by tabs.
    pub fn refs() -> Args {
        Args::new()
            .word("for-each-ref")
            .word("--format=%(HEAD)%09%(refname)%09%(objectname)%09%(symref)")
            .word("refs/heads")
            .word("refs/remotes/origin")
    }

    /// How many commits of `branch` none of `against` has.
    pub fn count_not(branch: &Text, against: &[Text]) -> Args {
        against.iter().fold(
            Args::new()
                .word("rev-list")
                .word("--count")
                .value(branch)
                .word("--not"),
            Args::value,
        )
    }

    pub fn upstream() -> Args {
        Args::new()
            .word("rev-parse")
            .word("--abbrev-ref")
            .word("--symbolic-full-name")
            .word("@{u}")
    }

    pub fn fetch() -> Args {
        Args::new().word("fetch")
    }

    /// How many commits of the upstream the branch lacks.
    pub fn behind() -> Args {
        Args::new()
            .word("rev-list")
            .word("--count")
            .word("HEAD..@{u}")
    }

    /// How many commits of the branch the upstream lacks.
    pub fn ahead() -> Args {
        Args::new()
            .word("rev-list")
            .word("--count")
            .word("@{u}..HEAD")
    }

    pub fn fast_forward() -> Args {
        Args::new().word("merge").word("--ff-only").word("@{u}")
    }

    /// What changed under `paths`, untracked files one by one, separated by NUL.
    pub fn status(paths: &[DossierPath]) -> Args {
        with_paths(
            Args::new()
                .word("status")
                .word("--porcelain=v1")
                .word("-z")
                .word("--untracked-files=all"),
            paths,
        )
    }

    /// What is not committed in the whole repo, untracked files one by one, separated by NUL. A renamed file is one entry
    /// whatever `status.renames` says.
    pub fn uncommitted() -> Args {
        Args::new()
            .word("status")
            .word("--porcelain=v1")
            .word("-z")
            .word("--untracked-files=all")
            .word("--find-renames")
    }

    pub fn add(paths: &[DossierPath]) -> Args {
        with_literal_paths(Args::new().word("add"), paths)
    }

    /// A commit of `paths` alone, whatever else is staged.
    pub fn commit(message: &Text, paths: &[DossierPath]) -> Args {
        with_literal_paths(
            Args::new()
                .word("commit")
                .word("--only")
                .opt("--message", message),
            paths,
        )
    }

    pub fn head() -> Args {
        Args::new().word("rev-parse").word("HEAD")
    }

    /// A file at a commit, `<rev>:<path>`: a read.
    pub fn show_file(spec: &Text) -> Args {
        Args::new().word("show").value(spec)
    }

    /// Every commit with its committer's instant, newest first: a read.
    pub fn commit_log() -> Args {
        Args::new().word("log").word("--format=%H%x09%cI")
    }

    /// Whether an object exists: a read.
    pub fn object_exists(spec: &Text) -> Args {
        Args::new().word("cat-file").word("-e").value(spec)
    }

    /// The object a name gives, checked, and nothing on stderr when there is none: a read.
    pub fn verify(spec: &Text) -> Args {
        Args::new()
            .word("rev-parse")
            .word("--verify")
            .word("--quiet")
            .value(spec)
    }

    /// The last two commits that touched `path`: a read.
    pub fn last_two_commits_of(path: &DossierPath) -> Args {
        with_paths(
            Args::new().word("log").word("-2").word("--format=%H"),
            std::slice::from_ref(path),
        )
    }

    /// Whether the folder is in a repo: a read.
    pub fn git_dir() -> Args {
        Args::new().word("rev-parse").word("--git-dir")
    }

    /// The files under `path` changed since the commit the branch left its upstream at, in one call (git 2.30 on): those
    /// of the commits since, and those changed and not committed; the deleted ones left out, relative to the folder.
    pub fn changed_since_upstream(path: &DossierPath) -> Args {
        with_paths(
            Args::new()
                .word("diff")
                .word("--name-only")
                .word("-z")
                .word("--no-renames")
                .word("--diff-filter=d")
                .word("--relative")
                .word("--merge-base")
                .word("@{u}"),
            std::slice::from_ref(path),
        )
    }

    /// Where the branch left its upstream: a read.
    pub fn merge_base_upstream() -> Args {
        Args::new().word("merge-base").word("@{u}").word("HEAD")
    }

    /// The files under `path` changed since `base`, the deleted ones left out, relative to the folder: a read.
    pub fn changed_since(base: &Text, path: &DossierPath) -> Args {
        with_paths(
            Args::new()
                .word("diff")
                .word("--name-only")
                .word("-z")
                .word("--no-renames")
                .word("--diff-filter=d")
                .word("--relative")
                .value(base),
            std::slice::from_ref(path),
        )
    }

    /// The files under `path` git tracks: a read.
    pub fn tracked(path: &DossierPath) -> Args {
        with_paths(
            Args::new().word("ls-files").word("-z"),
            std::slice::from_ref(path),
        )
    }

    /// The files under `path` git does not track nor ignore: a read.
    pub fn untracked(path: &DossierPath) -> Args {
        with_paths(
            Args::new()
                .word("ls-files")
                .word("-z")
                .word("--others")
                .word("--exclude-standard"),
            std::slice::from_ref(path),
        )
    }

    /// The instant of the last commit that touched `path`: a read.
    pub fn last_commit_of(path: &DossierPath) -> Args {
        with_paths(
            Args::new().word("log").word("-1").word("--format=%cI"),
            std::slice::from_ref(path),
        )
    }

    pub fn remotes() -> Args {
        Args::new().word("remote")
    }

    /// The URL of the remote `origin`; fails when there is none.
    pub fn origin_url() -> Args {
        Args::new().word("remote").word("get-url").word("origin")
    }

    /// The value of a configuration key, such as `branch.main.remote`.
    pub fn config(key: &Text) -> Args {
        Args::new().word("config").value(key)
    }

    /// `HEAD` to `refspec` of `remote`: never `--force`, never a `+` (the refspec starts with `HEAD:`).
    pub fn push(remote: &Text, refspec: &Text) -> Args {
        Args::new()
            .word("push")
            .word("--end-of-options")
            .value(remote)
            .value(refspec)
    }

    /// A read: the environment makes the pathspecs literal.
    fn with_paths(args: Args, paths: &[DossierPath]) -> Args {
        paths.iter().fold(args.word("--"), Args::value)
    }

    /// A write: it does not have that environment, so each pathspec says it is literal (#571/V4). The
    /// alternative, `--pathspec-from-file` with `--pathspec-file-nul`, reads each entry as a pathspec with
    /// its magic, so it is not literal by itself, and `git --literal-pathspecs` sets the very variable that
    /// would reach the hooks.
    fn with_literal_paths(args: Args, paths: &[DossierPath]) -> Args {
        paths.iter().fold(args.word("--"), Args::pathspec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(args: &Args) -> Vec<String> {
        args.tokens()
            .map(|token| token.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn a_date_is_git_s_own_form() {
        assert_eq!(GitDate::new(1_768_035_600, 0).as_env(), "@1768035600 +0000");
        assert_eq!(
            GitDate::new(1_768_035_600, 5400).as_env(),
            "@1768035600 +0130"
        );
        assert_eq!(
            GitDate::new(1_768_035_600, -3600).as_env(),
            "@1768035600 -0100"
        );
    }

    #[test]
    fn the_last_line_is_the_last_that_is_not_blank() {
        assert_eq!(
            last_line("fatal: one\n\n  and the repository exists.  \n\n"),
            "and the repository exists."
        );
        assert_eq!(
            last_line("a\rb"),
            "b",
            "a bare \\r breaks a line, as in Python"
        );
        assert_eq!(last_line(" \n "), "(no message)");
        assert_eq!(last_line(""), "(no message)");
    }

    /// The push names its remote and `HEAD:<ref>` and nothing that forces; the commit takes the named
    /// paths after `--` and the message as one token.
    #[test]
    fn the_writes_never_force_and_name_only_their_paths() {
        let push = tokens(&call::push(
            &Text::parse("origin").unwrap(),
            &Text::parse("HEAD:refs/heads/main").unwrap(),
        ));
        assert_eq!(
            push,
            ["push", "--end-of-options", "origin", "HEAD:refs/heads/main"]
        );
        assert!(
            !push.iter().any(|token| token == "-f"
                || token.starts_with("--force")
                || token.starts_with('+'))
        );
        let paths = [
            DossierPath::parse(".regia/journal").unwrap(),
            DossierPath::parse("docs/plan.md").unwrap(),
        ];
        let commit = tokens(&call::commit(
            &Text::parse("alpha: checkpoint 2026-01-10T09:00:00Z").unwrap(),
            &paths,
        ));
        assert_eq!(
            commit,
            [
                "commit",
                "--only",
                "--message=alpha: checkpoint 2026-01-10T09:00:00Z",
                "--",
                ":(literal).regia/journal",
                ":(literal)docs/plan.md"
            ]
        );
        assert_eq!(
            tokens(&call::add(&paths[..1])),
            ["add", "--", ":(literal).regia/journal"]
        );
        let status = tokens(&call::status(&paths[1..]));
        assert_eq!(
            status,
            [
                "status",
                "--porcelain=v1",
                "-z",
                "--untracked-files=all",
                "--",
                "docs/plan.md"
            ]
        );
    }

    /// The URL of `origin` is asked with `get-url`, a read: no `--push`, no other remote, nothing from the folder.
    #[test]
    fn the_origin_url_is_a_read_of_origin_alone() {
        let args = tokens(&call::origin_url());
        assert_eq!(args, ["remote", "get-url", "origin"]);
        assert!(!WRITES.contains(&args[0].as_str()));
    }

    #[test]
    fn decoding_is_python_s_text_mode() {
        assert_eq!(decoded(b"a\r\nb\rc\xff"), "a\nb\nc\u{fffd}");
    }
}

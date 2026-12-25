//! The lock of the moviola's writers (threat model T12, V15). `record`, `undo` and `consolidate` read a file of the
//! moviola, change it and write it again whole: two of them at once would each write what they read, and the second
//! would lose what the first added. Each takes this lock first and holds it for its whole sequence. The prototype has
//! none.
//!
//! The lock is a file of the moviola's folder, made with an exclusive create, which one writer alone can win, and
//! removed when the writer lets it go: the folder stays as git knows it. A writer that finds it waits, and past
//! [`WAIT`] gives up with an error that names the file. One that died holding it leaves it there: no writer breaks
//! it, because two that broke it at once could both believe they hold it; the error says who wrote it and when.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::MoviolaError;
use super::format::format;

/// How long a writer waits for the lock before it gives up.
pub(crate) const WAIT: Duration = Duration::from_secs(30);

/// The lock, held until it is dropped.
#[derive(Debug)]
pub(crate) struct WriteLock {
    path: PathBuf,
    file: Option<File>,
}

impl WriteLock {
    /// Takes the lock of the moviola's folder `dir`, which must exist, waiting for another writer to let it go.
    /// `shown` names the folder in an error.
    pub(crate) fn take(dir: &Path, shown: &str) -> Result<WriteLock, MoviolaError> {
        let path = dir.join(&format().lock);
        let file_shown = format!("{shown}/{}", format().lock);
        let deadline = Instant::now() + WAIT;
        let mut pause = Duration::from_millis(1);
        loop {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    // Who holds it, for the error of a writer that waits in vain: the process and the instant.
                    let holder = format!(
                        "{} {}\n",
                        std::process::id(),
                        jiff::Timestamp::now().strftime("%Y-%m-%dT%H:%M:%SZ")
                    );
                    let _ = file.write_all(holder.as_bytes());
                    return Ok(WriteLock {
                        path,
                        file: Some(file),
                    });
                }
                // Held; on Windows also a lock file that its holder is removing.
                Err(error)
                    if matches!(
                        error.kind(),
                        ErrorKind::AlreadyExists | ErrorKind::PermissionDenied
                    ) => {}
                Err(source) => {
                    return Err(MoviolaError::Write {
                        file: file_shown,
                        source,
                    });
                }
            }
            if fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
                return Err(MoviolaError::Link(file_shown));
            }
            if Instant::now() >= deadline {
                let holder = fs::read_to_string(&path)
                    .map(|text| text.trim().to_owned())
                    .unwrap_or_default();
                return Err(MoviolaError::Busy {
                    file: file_shown,
                    holder,
                });
            }
            std::thread::sleep(pause);
            pause = (pause * 2).min(Duration::from_millis(20));
        }
    }
}

impl Drop for WriteLock {
    fn drop(&mut self) {
        drop(self.file.take());
        let _ = fs::remove_file(&self.path);
    }
}

/// The moviola's folder in the project's, as git names it: what the chronicler's commit takes, and nothing else
/// (#492 of the dossier, S3 of `da-decidere.md`).
#[must_use]
pub fn versioned_folder() -> String {
    format().folder.join("/")
}

/// Whether a file of the moviola, as git names it, is a writer's while it writes: this lock, or the file a writer
/// fills beside its target before it moves it there (`<name>.<process>.tmp`). The chronicler's commit leaves them out:
/// a lock in the repo would stop every writer of every clone.
#[must_use]
pub fn is_transient(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name == format().lock || name.ends_with(super::store::TEMPORARY)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "regia-core-moviola-lock-{}-{tag}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The chronicler's commit takes the moviola's folder and leaves out the files a writer holds while it writes.
    #[test]
    fn the_writers_own_files_are_transient_and_the_moviola_s_are_not() {
        let dir = versioned_folder();
        assert_eq!(dir, ".regia/moviola");
        let snapshots = format!("{dir}/{}", format().snapshots);
        assert!(is_transient(&format!("{dir}/{}", format().lock)));
        assert!(is_transient(&format!(
            "{snapshots}/01M5AN40800000000000000001.json.7{}",
            super::super::store::TEMPORARY
        )));
        assert!(is_transient(&format!(
            "{dir}/{}.7{}",
            format().milestones,
            super::super::store::TEMPORARY
        )));
        for kept in [
            format!("{dir}/{}", format().milestones),
            format!("{dir}/{}", format().directions),
            format!("{snapshots}/01M5AN40800000000000000001.json"),
        ] {
            assert!(!is_transient(&kept), "{kept}");
        }
    }

    #[test]
    fn one_writer_at_a_time_and_nothing_left_behind() {
        let dir = folder("one");
        let first = WriteLock::take(&dir, "m").unwrap();
        assert!(dir.join(&format().lock).is_file());
        let (sender, receiver) = std::sync::mpsc::channel();
        let waiting = {
            let dir = dir.clone();
            std::thread::spawn(move || {
                let second = WriteLock::take(&dir, "m").unwrap();
                sender.send(()).unwrap();
                drop(second);
            })
        };
        std::thread::sleep(Duration::from_millis(100));
        assert!(
            receiver.try_recv().is_err(),
            "the second writer went in while the first held the lock"
        );
        drop(first);
        waiting.join().unwrap();
        receiver.recv().unwrap();
        assert_eq!(
            fs::read_dir(&dir).unwrap().count(),
            0,
            "the lock is not left in the folder"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}

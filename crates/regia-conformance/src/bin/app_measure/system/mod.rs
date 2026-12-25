//! What the tool reads of the system: the processes, their memory, the processor's load and the machine, on each of the
//! three. Each file gives the same functions; what is common to them is here.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as own;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as own;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as own;

#[cfg(windows)]
pub use own::Children;
pub use own::{MEMORY, machine, memory, window_shown};

/// A process as the system lists it.
#[derive(Debug, Clone)]
pub struct Listed {
    pub pid: u32,
    pub parent: u32,
    /// Its file's name, without `.exe`; the system may cut it.
    pub name: String,
}

/// A process of the app's: its pid and when it started, since a pid is given again.
#[derive(Debug, Clone)]
pub struct Member {
    pub pid: u32,
    pub name: String,
    started: u64,
}

impl Member {
    pub fn runs(&self) -> bool {
        own::started(self.pid) == Some(self.started)
    }

    /// Whether it is one of the webview's, by the name each system gives them.
    pub fn is_webview(&self) -> bool {
        self.name.contains("webview2") || self.name.contains("WebKit")
    }
}

/// What the machine is, for the table: no user, no host name, no path.
pub struct Machine {
    pub system: String,
    pub processor: String,
    pub memory_gb: f64,
    /// Why no number of this machine is a reference, whatever its load.
    pub not_a_reference: Vec<String>,
}

/// `root` and what it started, down to the last: a process whose parent's pid is one of theirs, and that is not older
/// than that parent, as one left by an earlier process with the same pid would be. On macOS the webview's processes
/// too, which the system starts on the app's behalf.
pub fn family(root: u32) -> Vec<Member> {
    let all = own::processes();
    family_of(root, &all, &own::started, &own::on_behalf)
}

fn family_of(
    root: u32,
    all: &[Listed],
    started: &dyn Fn(u32) -> Option<u64>,
    on_behalf: &dyn Fn(u32, &Listed) -> bool,
) -> Vec<Member> {
    let mut family: Vec<Member> = Vec::new();
    let mut parents = vec![root];
    let Some(first) = all.iter().find(|process| process.pid == root) else {
        return family;
    };
    let Some(born) = started(root) else {
        return family;
    };
    family.push(Member {
        pid: root,
        name: first.name.clone(),
        started: born,
    });
    while let Some(parent) = parents.pop() {
        let after = family
            .iter()
            .find(|member| member.pid == parent)
            .map_or(born, |member| member.started);
        for process in all {
            let child = process.parent == parent || (parent == root && on_behalf(root, process));
            if !child || family.iter().any(|member| member.pid == process.pid) {
                continue;
            }
            if let Some(at) = started(process.pid).filter(|at| *at >= after) {
                family.push(Member {
                    pid: process.pid,
                    name: process.name.clone(),
                    started: at,
                });
                parents.push(process.pid);
            }
        }
    }
    family
}

/// The compilers, linkers and build tools running now, by name, but for the processes this tool runs under: `cargo run`
/// is one of them.
pub fn builds() -> Vec<String> {
    builds_in(&own::processes(), std::process::id())
}

const BUILDERS: [&str; 22] = [
    "cargo",
    "rustc",
    "rustdoc",
    "clippy-driver",
    "link",
    "lld-link",
    "rust-lld",
    "lld",
    "ld",
    "ld.lld",
    "mold",
    "cc1",
    "cc1plus",
    "clang",
    "cl",
    "msbuild",
    "ninja",
    "cmake",
    "swift-frontend",
    "xcodebuild",
    "javac",
    "go",
];

fn builds_in(all: &[Listed], own: u32) -> Vec<String> {
    let mut above = vec![own];
    while let Some(parent) = above
        .last()
        .and_then(|pid| all.iter().find(|process| process.pid == *pid))
        .map(|process| process.parent)
        .filter(|parent| !above.contains(parent))
    {
        above.push(parent);
    }
    let mut names: Vec<String> = all
        .iter()
        .filter(|process| !above.contains(&process.pid))
        .map(|process| process.name.to_lowercase())
        .filter(|name| BUILDERS.contains(&name.as_str()))
        .collect();
    names.sort();
    names.dedup();
    names
}

/// How busy the processor was during `wait`, in percent of all its threads.
pub fn processor_load(wait: std::time::Duration) -> Option<f64> {
    let (busy, total) = own::processor_times()?;
    std::thread::sleep(wait);
    let (busy_after, total_after) = own::processor_times()?;
    let total = total_after.checked_sub(total).filter(|total| *total > 0)?;
    Some(busy_after.saturating_sub(busy) as f64 * 100.0 / total as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(pid: u32, parent: u32, name: &str) -> Listed {
        Listed {
            pid,
            parent,
            name: name.to_owned(),
        }
    }

    /// The app is 10, started at 100. 11 and 12 are its webview's; 13 has the pid of the app as its parent and is older,
    /// so its parent was another process; 14 is somebody else's; 15 the system started on the app's behalf.
    #[test]
    fn the_family_is_the_app_s_and_nobody_else_s() {
        let all = [
            listed(1, 0, "init"),
            listed(10, 1, "app"),
            listed(11, 10, "msedgewebview2"),
            listed(12, 11, "msedgewebview2"),
            listed(13, 10, "old"),
            listed(14, 1, "other"),
            listed(15, 1, "com.apple.WebKit.GPU"),
        ];
        let started = |pid: u32| match pid {
            13 => Some(50),
            16.. => None,
            pid => Some(u64::from(pid) * 10),
        };
        let pids = |on_behalf: &dyn Fn(u32, &Listed) -> bool| {
            let mut pids: Vec<u32> = family_of(10, &all, &started, on_behalf)
                .iter()
                .map(|member| member.pid)
                .collect();
            pids.sort_unstable();
            pids
        };
        assert_eq!(pids(&|_, _| false), [10, 11, 12]);
        assert_eq!(
            pids(&|_, process| process.name.contains("WebKit")),
            [10, 11, 12, 15]
        );
        assert!(family_of(99, &all, &started, &|_, _| false).is_empty());
    }

    /// `cargo run` started this tool: it is no build under way, and another `cargo` is.
    #[test]
    fn a_build_counts_unless_this_tool_runs_under_it() {
        let mut all = vec![
            listed(1, 0, "init"),
            listed(2, 1, "terminal"),
            listed(3, 2, "cargo"),
            listed(4, 3, "app-measure"),
            listed(5, 1, "node"),
        ];
        assert!(builds_in(&all, 4).is_empty());
        all.push(listed(6, 2, "cargo"));
        all.push(listed(7, 6, "Rustc"));
        assert_eq!(builds_in(&all, 4), ["cargo", "rustc"]);
    }

    /// The readings of this very system, on this very process: it runs, it has memory, and the processor has a load.
    #[test]
    fn the_system_answers_about_this_process() {
        let own = std::process::id();
        let family = family(own);
        assert!(
            family
                .iter()
                .any(|member| member.pid == own && member.runs())
        );
        assert!(memory(own).is_some_and(|bytes| bytes > 100_000));
        let load = processor_load(std::time::Duration::from_millis(200)).expect("a load");
        assert!((0.0..=100.0).contains(&load), "{load}");
        let machine = machine();
        assert!(
            machine.memory_gb > 0.5 && !machine.processor.is_empty(),
            "{}",
            machine.system
        );
    }
}

//! Linux: everything is a file of `/proc`, and the machine's model one of `/sys`.

use std::fs;

use super::{Listed, Machine};

/// The proportional share: a page that n processes share counts for a n-th in each, so a sum counts it once.
pub const MEMORY: &str = "PSS";

/// The name of `/proc/<pid>/stat`, which is in brackets and may hold any character, and the fields after it.
fn stat(pid: u32) -> Option<(String, Vec<String>)> {
    let text = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let (head, tail) = text.rsplit_once(')')?;
    let name = head.split_once('(')?.1.to_owned();
    Some((name, tail.split_whitespace().map(str::to_owned).collect()))
}

pub fn processes() -> Vec<Listed> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
        .filter_map(|pid| {
            let (name, fields) = stat(pid)?;
            Some(Listed {
                pid,
                parent: fields.get(1)?.parse().ok()?,
                name,
            })
        })
        .collect()
}

/// When a process that still runs started, in ticks since the boot. One that ended and that nobody reaped is a zombie:
/// it runs no more.
pub fn started(pid: u32) -> Option<u64> {
    let (_, fields) = stat(pid)?;
    (fields.first()? != "Z").then(|| fields.get(19)?.parse().ok())?
}

/// Nothing here starts on another's behalf: the webview's processes are the app's children.
pub fn on_behalf(_root: u32, _process: &Listed) -> bool {
    false
}

fn field(text: &str, name: &str) -> Option<u64> {
    let line = text.lines().find(|line| line.starts_with(name))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

pub fn memory(pid: u32) -> Option<u64> {
    let text = fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok()?;
    field(&text, "Pss:").map(|kib| kib * 1024)
}

/// Busy and total time of every processor since the boot, in ticks.
pub fn processor_times() -> Option<(u64, u64)> {
    let text = fs::read_to_string("/proc/stat").ok()?;
    // user, nice, system, idle, iowait, irq, softirq, steal: the guests' two after them are in user and nice already.
    let times: Vec<u64> = text
        .lines()
        .next()?
        .split_whitespace()
        .skip(1)
        .take(8)
        .filter_map(|time| time.parse().ok())
        .collect();
    let total: u64 = times.iter().sum();
    Some((total.saturating_sub(times.get(3)? + times.get(4)?), total))
}

/// Which window is whose depends on the display's server here, so nothing is read.
pub fn window_shown(_pid: u32) -> Option<bool> {
    None
}

/// Whether the processor says it is a guest's: Linux shows the flag in a virtual machine, and never on the machine that
/// hosts one. A cloud's model names no virtual machine.
fn is_a_guest(processors: &str) -> bool {
    processors
        .lines()
        .filter(|line| line.starts_with("flags"))
        .any(|line| line.split_whitespace().any(|flag| flag == "hypervisor"))
}

pub fn machine() -> Machine {
    let read = |path: &str| fs::read_to_string(path).unwrap_or_default();
    let (release, processors, kernel) = (
        read("/etc/os-release"),
        read("/proc/cpuinfo"),
        read("/proc/version"),
    );
    let model =
        read("/sys/class/dmi/id/sys_vendor") + " " + &read("/sys/class/dmi/id/product_name");
    let after = |text: &str, name: &str, sign: char| {
        text.lines()
            .find(|line| line.starts_with(name))
            .and_then(|line| line.split_once(sign))
            .map(|(_, value)| value.trim().trim_matches('"').to_owned())
    };
    let mut not_a_reference = Vec::new();
    if kernel.to_lowercase().contains("microsoft") {
        not_a_reference.push("WSL".to_owned());
    } else if crate::is_virtual(&model) || is_a_guest(&processors) {
        not_a_reference.push("a virtual machine".to_owned());
    }
    Machine {
        system: after(&release, "PRETTY_NAME", '=').unwrap_or_else(|| "Linux".to_owned()),
        processor: after(&processors, "model name", ':')
            .unwrap_or_else(|| std::env::consts::ARCH.to_owned()),
        memory_gb: field(&read("/proc/meminfo"), "MemTotal:").unwrap_or(0) as f64
            / f64::from(1 << 20),
        not_a_reference,
    }
}

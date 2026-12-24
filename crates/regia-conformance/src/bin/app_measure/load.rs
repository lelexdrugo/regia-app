//! How busy the machine was around a series: the processor's load just before and just after it, when none of the app's
//! processes run, and the builds seen at any point of it.

use std::collections::BTreeSet;
use std::fmt;
use std::time::Duration;

use crate::system;

/// Over this much of the processor taken by others, a number is no reference. A desktop at rest with its programs open
/// stays well below; a build under way is seen by name, whatever it takes.
const BUSY_PERCENT: f64 = 20.0;

const SAMPLE: Duration = Duration::from_millis(1500);

pub struct Load {
    before: Option<f64>,
    after: Option<f64>,
    builds: BTreeSet<String>,
}

impl Load {
    pub fn start() -> Load {
        let mut load = Load {
            before: system::processor_load(SAMPLE),
            after: None,
            builds: BTreeSet::new(),
        };
        load.look();
        load
    }

    /// The builds running now, between two launches.
    pub fn look(&mut self) {
        self.builds.extend(system::builds());
    }

    pub fn end(mut self) -> Load {
        self.after = system::processor_load(SAMPLE);
        self.look();
        self
    }

    /// Why this load makes a number no reference. A load that could not be read is a reason too.
    pub fn reasons(&self) -> Vec<String> {
        let mut reasons = Vec::new();
        match (self.before, self.after) {
            (Some(before), Some(after)) if before.max(after) > BUSY_PERCENT => {
                reasons.push(format!("a busy machine, CPU {:.0} %", before.max(after)));
            }
            (Some(_), Some(_)) => {}
            _ => reasons.push("a load that was not read".to_owned()),
        }
        if !self.builds.is_empty() {
            let names: Vec<&str> = self.builds.iter().map(String::as_str).collect();
            reasons.push(format!("builds under way: {}", names.join(" ")));
        }
        reasons
    }
}

impl fmt::Display for Load {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let percent = |load: Option<f64>| load.map_or("?".to_owned(), |load| format!("{load:.0}"));
        write!(
            f,
            "CPU {} % before, {} % after; {}",
            percent(self.before),
            percent(self.after),
            if self.builds.is_empty() {
                "no build".to_owned()
            } else {
                self.builds.iter().cloned().collect::<Vec<_>>().join(" ")
            }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(before: Option<f64>, after: Option<f64>, builds: &[&str]) -> Load {
        Load {
            before,
            after,
            builds: builds.iter().map(|name| (*name).to_owned()).collect(),
        }
    }

    #[test]
    fn a_quiet_machine_gives_no_reason_and_a_busy_one_says_why() {
        assert!(load(Some(3.0), Some(19.9), &[]).reasons().is_empty());
        for busy in [
            load(Some(20.1), Some(1.0), &[]),
            load(Some(1.0), Some(60.0), &[]),
            load(Some(1.0), Some(1.0), &["rustc"]),
            load(None, Some(1.0), &[]),
        ] {
            assert_eq!(busy.reasons().len(), 1, "{busy}");
        }
        assert_eq!(
            load(Some(3.2), Some(41.0), &["rustc", "cargo"]).to_string(),
            "CPU 3 % before, 41 % after; cargo rustc"
        );
    }
}

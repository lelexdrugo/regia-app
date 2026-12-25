//! The instant the brief and the checks read: `REGIA_NOW` when it is set, which fixes it, the machine's clock
//! otherwise. The CLI's own clock reads the same variable by the same rule, and adds what only its commands need
//! (`regia-cli/src/clock.rs`).

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
use regia_core::time::{self, Zone};
use regia_identity::env_var;
use regia_store::{ManualClock, Store, WallTime};

/// The instant, and whether `REGIA_NOW` fixes it.
#[derive(Debug, Clone)]
pub struct Now {
    pub instant: Zoned,
    pub fixed: bool,
}

impl Now {
    /// A `REGIA_NOW` that is not an instant with its offset is an error, never the machine's clock in its place.
    ///
    /// # Errors
    ///
    /// The variable's value, when it is not such an instant.
    pub fn read() -> Result<Now, String> {
        let name = env_var("NOW");
        Now::of(&name, std::env::var(&name).ok())
    }

    /// The rule of [`Now::read`] on the variable `name` and its value.
    ///
    /// # Errors
    ///
    /// A value that is not an instant with its offset.
    pub fn of(name: &str, value: Option<String>) -> Result<Now, String> {
        match value.filter(|value| !value.is_empty()) {
            Some(value) => time::rfc3339(&value)
                .map(|instant| Now {
                    instant,
                    fixed: true,
                })
                .ok_or_else(|| {
                    format!("{name} is `{value}`, not an ISO 8601 instant with its offset")
                }),
            None => Ok(Now {
                instant: Timestamp::now().to_zoned(TimeZone::UTC),
                fixed: false,
            }),
        }
    }

    /// The instant in UTC.
    #[must_use]
    pub fn utc(&self) -> Timestamp {
        self.instant.timestamp()
    }

    /// Today: the instant's own day when the clock is fixed, which stands for the zone of its instant; otherwise the
    /// machine's day in its zone, as the prototype dates what it reads.
    #[must_use]
    pub fn today(&self) -> Date {
        if self.fixed {
            self.instant.date()
        } else {
            Zone::System.now().date()
        }
    }

    /// The machine's state database, on this clock: fixed, the state's clock stands still at its instant; otherwise it
    /// is the system's.
    ///
    /// # Errors
    ///
    /// A state database that does not open, or an instant out of the range of its dates.
    pub fn store(&self) -> Result<Store, String> {
        let store = Store::open().map_err(|error| error.to_string())?;
        if !self.fixed {
            return Ok(store);
        }
        let wall = WallTime::from_unix_micros(self.utc().as_microsecond()).ok_or_else(|| {
            format!(
                "{} is out of the range of the state's dates",
                time::with_offset(&self.instant)
            )
        })?;
        Ok(store.with_clock(ManualClock::fixed(wall)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `REGIA_NOW` fixes the instant and today is its own day, in its own offset; a value that is not an instant is an
    /// error; without it, the machine's clock.
    #[test]
    fn the_variable_fixes_the_instant() {
        let fixed = Now::of("REGIA_NOW", Some("2026-01-10T23:30:00-02:00".to_owned())).unwrap();
        assert!(fixed.fixed);
        assert_eq!(fixed.today().to_string(), "2026-01-10");
        assert_eq!(
            fixed.utc().strftime("%Y-%m-%dT%H:%M:%S+00:00").to_string(),
            "2026-01-11T01:30:00+00:00"
        );
        assert!(
            Now::of("REGIA_NOW", Some("2026-01-10".to_owned()))
                .unwrap_err()
                .contains("REGIA_NOW")
        );
        assert!(!Now::of("REGIA_NOW", None).unwrap().fixed);
        assert!(!Now::of("REGIA_NOW", Some(String::new())).unwrap().fixed);
    }
}

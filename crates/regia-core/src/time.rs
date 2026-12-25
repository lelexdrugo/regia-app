//! What the product asks of a date library beside `jiff`'s own types: which texts read as a date or as an instant, and
//! the zone a local time is in.
//!
//! **The readers** take what the product has always taken, from a tracker, a state file or a transcript, which is not what
//! `jiff`'s take: they cut a fraction past nine digits, let blanks and single digits by, and refuse an offset of a day or
//! more and a zone's name in brackets.
//!
//! **The machine's zone** is asked of the system at every use. `jiff`'s own `TimeZone::system` would not give the same on
//! Windows: it follows `TZ`, which Windows ignores, and translates the zone's name by a table of its own; for a name the
//! table does not know, such as `Alberta Standard Time`, it says UTC, in silence. So `clippy.toml` refuses it, and
//! whatever else in `jiff` asks for the machine's zone, everywhere but here.

use jiff::civil::{Date, DateTime};
use jiff::tz::{AmbiguousOffset, Offset, TimeZone};
use jiff::{SignedDuration, Timestamp, Zoned};

// ---------------------------------------------------------------------------------------------------------------
// The readers.

/// The fields of a text, as numbers that may still be out of their range.
#[derive(Default)]
struct Fields {
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
    nanos: i32,
    offset: Option<Offset>,
}

impl Fields {
    fn date(&self) -> Option<Date> {
        Date::new(
            i16::try_from(self.year).ok()?,
            i8::try_from(self.month).ok()?,
            i8::try_from(self.day).ok()?,
        )
        .ok()
    }

    /// The time since midnight. A sixtieth second, a leap one, is the first of the next minute.
    fn since_midnight(&self) -> Option<SignedDuration> {
        (self.hour < 24 && self.minute < 60 && self.second <= 60).then(|| {
            SignedDuration::new(
                self.hour * 3600 + self.minute * 60 + self.second,
                self.nanos,
            )
        })
    }

    fn local(&self) -> Option<DateTime> {
        let midnight = self.date()?.at(0, 0, 0, 0);
        midnight.checked_add(self.since_midnight()?).ok()
    }
}

/// Between `least` and `most` ASCII digits at the start of `rest`, taken off it.
fn digits(rest: &mut &str, least: usize, most: usize) -> Option<i64> {
    let found = rest
        .bytes()
        .take(most)
        .take_while(u8::is_ascii_digit)
        .count();
    let (number, after) = rest.split_at(found);
    *rest = after;
    (found >= least).then(|| number.parse().ok()).flatten()
}

/// A number of at most `most` digits, after any blanks.
fn number(rest: &mut &str, most: usize) -> Option<i64> {
    *rest = rest.trim_start();
    digits(rest, 1, most)
}

/// A year: four digits at most, or any number of them after a sign.
fn year(rest: &mut &str) -> Option<i64> {
    *rest = rest.trim_start();
    if let Some(after) = rest.strip_prefix('-') {
        *rest = after;
        digits(rest, 1, usize::MAX).map(|year| -year)
    } else if let Some(after) = rest.strip_prefix('+') {
        *rest = after;
        digits(rest, 1, usize::MAX)
    } else {
        digits(rest, 1, 4)
    }
}

/// The nanoseconds of a fraction, none without its point; the digits past the ninth are cut.
fn fraction(rest: &mut &str) -> Option<i32> {
    let Some(mut after) = rest.strip_prefix('.') else {
        return Some(0);
    };
    let length = after.len();
    let value = digits(&mut after, 1, 9)?;
    let missing = u32::try_from(9 - (length - after.len())).ok()?;
    *rest = after.trim_start_matches(|c: char| c.is_ascii_digit());
    i32::try_from(value * 10_i64.pow(missing)).ok()
}

/// An offset of less than a day, hours and minutes: `+01:30`, also with the minus sign of typography. Between the two,
/// a colon when `strict`, any colons and blanks or none otherwise.
fn offset(rest: &mut &str, strict: bool) -> Option<Offset> {
    let (sign, after) = if let Some(after) = rest.strip_prefix('+') {
        (1, after)
    } else {
        (-1, rest.strip_prefix(['-', '\u{2212}'])?)
    };
    *rest = after;
    let hours = digits(rest, 2, 2)?;
    *rest = if strict {
        rest.strip_prefix(':')?
    } else {
        rest.trim_start_matches(|c: char| c == ':' || c.is_whitespace())
    };
    let minutes = digits(rest, 2, 2)?;
    if minutes > 59 {
        return None;
    }
    east(i32::try_from(sign * (hours * 3600 + minutes * 60)).ok()?)
}

/// `seconds` east of UTC, less than a day, as a text may give them: `jiff` takes two hours more.
#[must_use]
pub fn east(seconds: i32) -> Option<Offset> {
    (seconds.abs() < 86_400)
        .then(|| Offset::from_seconds(seconds).ok())
        .flatten()
}

/// Reads the whole of `text` by `format`, whose directives are `%Y`, `%m`, `%d`, `%H`, `%M`, `%S`, `%.f` and `%:z`; a
/// blank of the format is any blanks or none.
fn fields(text: &str, format: &str) -> Option<Fields> {
    let (mut found, mut rest) = (Fields::default(), text);
    let mut format = format.chars();
    while let Some(c) = format.next() {
        if c == ' ' {
            rest = rest.trim_start();
            continue;
        }
        if c != '%' {
            rest = rest.strip_prefix(c)?;
            continue;
        }
        match format.next()? {
            'Y' => found.year = year(&mut rest)?,
            'm' => found.month = number(&mut rest, 2)?,
            'd' => found.day = number(&mut rest, 2)?,
            'H' => found.hour = number(&mut rest, 2)?,
            'M' => found.minute = number(&mut rest, 2)?,
            'S' => found.second = number(&mut rest, 2)?,
            '.' => {
                format.next().filter(|c| *c == 'f')?;
                found.nanos = fraction(&mut rest)?;
            }
            ':' => {
                format.next().filter(|c| *c == 'z')?;
                rest = rest.trim_start();
                found.offset = Some(offset(&mut rest, false)?);
            }
            _ => return None,
        }
    }
    rest.is_empty().then_some(found)
}

/// The date `text` is, by a format such as `%Y-%m-%d`.
#[must_use]
pub fn date(text: &str, format: &str) -> Option<Date> {
    fields(text, format)?.date()
}

/// The time since midnight `text` is, by a format such as `%H:%M:%S%.f`.
#[must_use]
pub fn clock(text: &str, format: &str) -> Option<SignedDuration> {
    fields(text, format)?.since_midnight()
}

/// The date and time `text` is, with no offset, by a format such as `%Y-%m-%dT%H:%M:%S%.f`.
#[must_use]
pub fn datetime(text: &str, format: &str) -> Option<DateTime> {
    fields(text, format)?.local()
}

/// The instant `text` is, by a format that ends in `%:z`.
#[must_use]
pub fn instant(text: &str, format: &str) -> Option<Timestamp> {
    let found = fields(text, format)?;
    Some(at(found.local()?, found.offset?))
}

/// The instant `text` is by RFC 3339, with the offset it gives: `2026-01-10T10:30:00+01:30`. A blank or a small `t` may
/// stand for the `T`, a small `z` for the `Z`, and nothing follows the offset.
#[must_use]
pub fn rfc3339(text: &str) -> Option<Zoned> {
    let (mut found, mut rest) = (Fields::default(), text);
    found.year = digits(&mut rest, 4, 4)?;
    rest = rest.strip_prefix('-')?;
    found.month = digits(&mut rest, 2, 2)?;
    rest = rest.strip_prefix('-')?;
    found.day = digits(&mut rest, 2, 2)?;
    rest = rest.strip_prefix(['T', 't', ' '])?;
    found.hour = digits(&mut rest, 2, 2)?;
    rest = rest.strip_prefix(':')?;
    found.minute = digits(&mut rest, 2, 2)?;
    rest = rest.strip_prefix(':')?;
    found.second = digits(&mut rest, 2, 2)?;
    found.nanos = fraction(&mut rest)?;
    let offset = match rest.strip_prefix(['Z', 'z']) {
        Some(after) => {
            rest = after;
            Offset::UTC
        }
        None => offset(&mut rest, true)?,
    };
    rest.is_empty()
        .then(|| zoned(found.local(), offset))
        .flatten()
}

fn zoned(local: Option<DateTime>, offset: Offset) -> Option<Zoned> {
    Some(at(local?, offset).to_zoned(TimeZone::fixed(offset)))
}

/// The instant of `local` at `offset`. `jiff` holds no instant past 9999-12-30T22:00:00Z: a later one is that one, so a
/// `9999-12-31` that says "never" still reads, and comes after every other.
#[must_use]
pub fn at(local: DateTime, offset: Offset) -> Timestamp {
    let past = if local.year() < 0 {
        Timestamp::MIN
    } else {
        Timestamp::MAX
    };
    offset.to_timestamp(local).unwrap_or(past)
}

/// The instant `micros` microseconds after 1970, with the same rule past the last one.
#[must_use]
pub fn from_micros(micros: i64) -> Timestamp {
    let past = if micros < 0 {
        Timestamp::MIN
    } else {
        Timestamp::MAX
    };
    Timestamp::from_microsecond(micros).unwrap_or(past)
}

/// An instant as a message shows it, with its offset and with three, six or nine digits of a fraction when it has one:
/// `2026-01-10T10:30:00.500+01:30`.
#[must_use]
pub fn with_offset(at: &Zoned) -> String {
    let fraction = match at.subsec_nanosecond() {
        0 => "",
        nanos if nanos % 1_000_000 == 0 => "%.3f",
        nanos if nanos % 1000 == 0 => "%.6f",
        _ => "%.9f",
    };
    at.strftime(&format!("%Y-%m-%dT%H:%M:%S{fraction}%:z"))
        .to_string()
}

// ---------------------------------------------------------------------------------------------------------------
// The zone of a local time.

/// The zone a local time is read and shown in.
#[derive(Debug, Clone)]
pub enum Zone {
    /// The machine's, asked of its system at every use.
    System,
    /// A given one.
    Of(TimeZone),
}

impl Zone {
    /// `offset` all year round.
    #[must_use]
    pub fn fixed(offset: Offset) -> Zone {
        Zone::Of(TimeZone::fixed(offset))
    }

    /// The offset from UTC at an instant.
    #[must_use]
    pub fn offset(&self, at: Timestamp) -> Offset {
        match self {
            Zone::System => system(Offset::UTC.to_datetime(at).year()).0.to_offset(at),
            Zone::Of(zone) => zone.to_offset(at),
        }
    }

    /// The local date and time at an instant.
    #[must_use]
    pub fn local(&self, at: Timestamp) -> DateTime {
        self.offset(at).to_datetime(at)
    }

    /// Now, with the offset it has here.
    #[must_use]
    pub fn now(&self) -> Zoned {
        let at = Timestamp::now();
        at.to_zoned(TimeZone::fixed(self.offset(at)))
    }

    /// A date and time in UTC as it is here, for one that may be past the last [`Timestamp`]: an expiry.
    #[must_use]
    pub fn shown(&self, utc: DateTime) -> DateTime {
        let offset = self.offset(at(utc, Offset::UTC));
        utc.saturating_add(SignedDuration::from_secs(offset.seconds().into()))
    }

    /// The offset a local time is read with: the first of the two for one the clock repeats, none for one it skips.
    ///
    /// The first instant of what the clock skips reads with the offset before the change. So does the first one after
    /// what it repeats, `03:00` when `02:00` to `03:00` comes twice, except in the zone of a Linux or macOS machine: it
    /// comes once, after the change, and there it reads with the offset it has then, as in the prototype.
    #[must_use]
    pub fn offset_of_local(&self, local: DateTime) -> Option<Offset> {
        match self {
            Zone::System => {
                let (zone, ends) = system(local.year());
                offset_of_local(&zone, local, ends)
            }
            Zone::Of(zone) => offset_of_local(zone, local, Ends::BOTH),
        }
    }
}

/// Which of two local times read with the offset before a change of the clock: the first instant of what it skips, and
/// the first one after what it repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ends {
    skipped: bool,
    repeated: bool,
}

impl Ends {
    const BOTH: Ends = Ends {
        skipped: true,
        repeated: true,
    };
}

/// [`Zone::offset_of_local`] in `zone`.
fn offset_of_local(zone: &TimeZone, local: DateTime, ends: Ends) -> Option<Offset> {
    use AmbiguousOffset::{Fold, Gap, Unambiguous};
    let read = |local| zone.to_ambiguous_timestamp(local).offset();
    let just_before = local.saturating_sub(SignedDuration::from_nanos(1));
    match (read(just_before), read(local)) {
        (_, Fold { before, .. }) => Some(before),
        (Fold { before, .. }, Unambiguous { .. }) if ends.repeated => Some(before),
        (Unambiguous { offset }, Gap { .. }) if ends.skipped => Some(offset),
        (_, Gap { .. }) => None,
        (_, Unambiguous { offset }) => Some(offset),
    }
}

/// The machine's zone as `jiff` finds it: the one call of the workspace that asks it, which `clippy.toml` refuses
/// everywhere else.
#[allow(clippy::disallowed_methods)]
fn found_by_jiff() -> Option<TimeZone> {
    TimeZone::try_system().ok()
}

/// The machine's zone: the one `TZ` names, or the system's own. A `TZ` that names nothing leaves the system's, and a
/// system that has none is on UTC.
#[cfg(not(windows))]
fn system(_year: i16) -> (TimeZone, Ends) {
    let own = || {
        let data = std::fs::read("/etc/localtime").ok()?;
        TimeZone::tzif("Local", &data).ok()
    };
    let zone = if std::env::var_os("TZ").is_some() {
        found_by_jiff().or_else(own)
    } else {
        own().or_else(found_by_jiff)
    };
    let ends = Ends {
        skipped: true,
        repeated: false,
    };
    (zone.unwrap_or(TimeZone::UTC), ends)
}

/// The machine's zone in `year`, as Windows has it: it keeps a rule for each year.
///
/// # Panics
///
/// If Windows does not say its own zone: every hour shown would be a guess.
#[cfg(windows)]
fn system(year: i16) -> (TimeZone, Ends) {
    windows::Rule::of_year(year)
        .and_then(|rule| Some((rule.zone()?, rule.ends())))
        .or_else(|| Some((found_by_jiff()?, Ends::BOTH)))
        .expect("Windows says the machine's time zone")
}

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;

    use jiff::tz::TimeZone;

    use super::Ends;

    /// `SYSTEMTIME`. In a rule, the `day`-th `day_of_week` of `month`, the fifth being the last, at a time of the clock
    /// before the change; a month of zero is no change at all.
    #[repr(C)]
    #[derive(Debug, Clone, Copy, Default)]
    pub(super) struct Change {
        pub year: u16,
        pub month: u16,
        pub day_of_week: u16,
        pub day: u16,
        pub hour: u16,
        pub minute: u16,
        pub second: u16,
        pub milliseconds: u16,
    }

    impl Change {
        /// The change as a POSIX rule writes it: `M3.5.0/2:00:00`. A change in the last millisecond of a day is the
        /// midnight after it.
        fn posix(self) -> String {
            let seconds = u32::from(self.hour) * 3600
                + u32::from(self.minute) * 60
                + u32::from(self.second)
                + u32::from(self.milliseconds > 0);
            format!(
                "M{}.{}.{}/{}:{:02}:{:02}",
                self.month,
                self.day,
                self.day_of_week,
                seconds / 3600,
                seconds / 60 % 60,
                seconds % 60
            )
        }
    }

    /// `TIME_ZONE_INFORMATION`: the minutes to add to a local time to have UTC, and when they change.
    #[repr(C)]
    #[derive(Debug, Clone, Copy, Default)]
    pub(super) struct Rule {
        pub bias: i32,
        pub standard_name: [u16; 32],
        pub standard_date: Change,
        pub standard_bias: i32,
        pub daylight_name: [u16; 32],
        pub daylight_date: Change,
        pub daylight_bias: i32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetTimeZoneInformationForYear(year: u16, zone: *const c_void, rule: *mut Rule) -> i32;
    }

    impl Rule {
        /// The rule this machine follows in `year`; before 1601, which Windows does not take, that year's.
        pub(super) fn of_year(year: i16) -> Option<Rule> {
            let mut rule = Rule::default();
            let year = u16::try_from(year).unwrap_or(0).max(1601);
            // SAFETY: a null zone is the machine's current one, and `rule` is a `TIME_ZONE_INFORMATION` the call fills.
            let read = unsafe { GetTimeZoneInformationForYear(year, std::ptr::null(), &mut rule) };
            (read != 0).then_some(rule)
        }

        /// Both, save at a change in the last millisecond of a day, which is how Windows writes the midnight after it: no
        /// local time is the very end of what the clock skips or repeats there.
        pub(super) fn ends(&self) -> Ends {
            let to_daylight = self.daylight_date.milliseconds == 0;
            let to_standard = self.standard_date.milliseconds == 0;
            // The clock skips time when it goes ahead, to daylight time in every zone but those that count it backwards.
            let (skipped, repeated) = if self.daylight_bias <= self.standard_bias {
                (to_daylight, to_standard)
            } else {
                (to_standard, to_daylight)
            };
            Ends { skipped, repeated }
        }

        /// The rule as a zone, the same every year; none for one that does not make sense.
        pub(super) fn zone(&self) -> Option<TimeZone> {
            let offset = |bias: i32| {
                let minutes = self.bias + bias;
                let sign = if minutes < 0 { "-" } else { "" };
                let minutes = minutes.unsigned_abs();
                format!("{sign}{}:{:02}", minutes / 60, minutes % 60)
            };
            let winter = format!("<winter>{}", offset(self.standard_bias));
            if self.standard_date.month == 0 || self.daylight_date.month == 0 {
                return TimeZone::posix(&winter).ok();
            }
            TimeZone::posix(&format!(
                "{winter}<summer>{},{},{}",
                offset(self.daylight_bias),
                self.daylight_date.posix(),
                self.standard_date.posix()
            ))
            .ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_instant_is_shown_with_its_offset_and_the_digits_it_needs() {
        for (text, shown) in [
            ("2026-01-10T10:30:00+01:30", "2026-01-10T10:30:00+01:30"),
            ("2026-01-10T10:30:00.5Z", "2026-01-10T10:30:00.500+00:00"),
            (
                "2026-01-10T10:30:00.0005-02:00",
                "2026-01-10T10:30:00.000500-02:00",
            ),
            (
                "2026-01-10T10:30:00.0000005Z",
                "2026-01-10T10:30:00.000000500+00:00",
            ),
        ] {
            assert_eq!(
                rfc3339(text).map(|at| with_offset(&at)).as_deref(),
                Some(shown)
            );
        }
    }

    /// Windows' rules of zones this machine is not in, as `GetTimeZoneInformationForYear` gives them.
    #[test]
    #[cfg(windows)]
    fn a_rule_of_windows_is_the_zone_it_says() {
        use windows::{Change, Rule};
        let change = |month, day, hour| Change {
            month,
            day,
            hour,
            ..Change::default()
        };
        let offsets = |rule: &Rule, instants: &[&str]| -> Vec<i32> {
            let zone = rule.zone().expect("a zone");
            instants
                .iter()
                .map(|at| zone.to_offset(at.parse().expect("an instant")).seconds())
                .collect()
        };
        let central_europe = Rule {
            bias: -60,
            standard_date: change(10, 5, 3),
            daylight_date: change(3, 5, 2),
            daylight_bias: -60,
            ..Rule::default()
        };
        assert_eq!(
            offsets(
                &central_europe,
                &[
                    "2026-03-29T00:59:59Z",
                    "2026-03-29T01:00:00Z",
                    "2026-10-25T00:59:59Z",
                    "2026-10-25T01:00:00Z"
                ]
            ),
            [3600, 7200, 7200, 3600]
        );
        let new_york = Rule {
            bias: 300,
            standard_date: change(11, 1, 2),
            daylight_date: change(3, 2, 2),
            daylight_bias: -60,
            ..Rule::default()
        };
        assert_eq!(
            offsets(
                &new_york,
                &[
                    "2026-03-08T06:59:59Z",
                    "2026-03-08T07:00:00Z",
                    "2026-11-01T05:59:59Z",
                    "2026-11-01T06:00:00Z"
                ]
            ),
            [-18000, -14400, -14400, -18000]
        );
        // South of the equator summer spans the new year.
        let sydney = Rule {
            bias: -600,
            standard_date: change(4, 1, 3),
            daylight_date: change(10, 1, 2),
            daylight_bias: -60,
            ..Rule::default()
        };
        assert_eq!(
            offsets(
                &sydney,
                &[
                    "2026-01-10T00:00:00Z",
                    "2026-04-04T15:59:59Z",
                    "2026-04-04T16:00:00Z",
                    "2026-10-03T15:59:59Z",
                    "2026-10-03T16:00:00Z"
                ]
            ),
            [39600, 39600, 36000, 36000, 39600]
        );
        // No summer time, half an hour off; and the setting that ignores it leaves no change either.
        let mumbai = Rule {
            bias: -330,
            ..Rule::default()
        };
        assert_eq!(
            offsets(&mumbai, &["2026-01-10T00:00:00Z", "2026-07-10T00:00:00Z"]),
            [19800, 19800]
        );
        // The last millisecond of a Thursday is the midnight that ends it.
        let end_of_day = Change {
            month: 10,
            day: 5,
            day_of_week: 4,
            hour: 23,
            minute: 59,
            second: 59,
            milliseconds: 999,
            ..Change::default()
        };
        let cairo = Rule {
            bias: -120,
            standard_date: end_of_day,
            daylight_date: Change {
                day_of_week: 5,
                ..change(4, 5, 0)
            },
            daylight_bias: -60,
            ..Rule::default()
        };
        assert_eq!(
            offsets(
                &cairo,
                &[
                    "2026-04-23T21:59:59Z",
                    "2026-04-23T22:00:00Z",
                    "2026-10-29T20:59:59Z",
                    "2026-10-29T21:00:00Z"
                ]
            ),
            [7200, 10800, 10800, 7200]
        );
        assert_eq!(central_europe.ends(), Ends::BOTH);
        let ends = cairo.ends();
        assert_eq!((ends.skipped, ends.repeated), (true, false));
        let read = |local: &str| {
            let zone = cairo.zone().expect("a zone");
            offset_of_local(&zone, local.parse().expect("a local time"), ends).map(Offset::seconds)
        };
        assert_eq!(
            [
                "2026-04-23T23:59:59",
                "2026-04-24T00:00:00",
                "2026-04-24T01:00:00",
                "2026-10-29T23:59:59",
                "2026-10-30T00:00:00"
            ]
            .map(read),
            [Some(7200), Some(7200), Some(10800), Some(10800), Some(7200)]
        );
    }
}

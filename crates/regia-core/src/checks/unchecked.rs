//! What the checks could not look at, typed (#932). The app's brief says it where the section outside the tracker
//! would be, so that a section that is not there means «nothing to report» only when every check ran. The commands say
//! it in the prototype's sentences, as before; here is the cause alone, never read back from those sentences, and the
//! app has its own words for each. The type is made for the view, which sends it as it is.

use serde::Serialize;

use crate::text::normalize_title;

/// Why a check did not run, or ran with less than it reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum UncheckedCause {
    /// The thresholds' file did not read: every check ran, with the defaults.
    Thresholds,
    /// None of the checks ran: the tracker did not give the recent comments, which one read gives to all.
    Checks,
    /// The app of agents is on this computer and did not answer: nobody looked at its dispatches.
    Host,
    /// Git is not on this computer, or did not answer: nobody looked at the files not pushed yet and at what the state
    /// file said before.
    Git,
    /// The tracker did not give the closed tasks: nobody looked at what the reports leave to do.
    ClosedTasks,
    /// The state database did not give the reservations: nobody looked for the tasks in progress that stand still.
    Reservations,
}

/// Why git did not give the checks what they read, when it is one a person can do something about (#954). It comes from
/// a type or an exit code, never from a sentence, and whatever is none of these has none: nothing is guessed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum UncheckedWhy {
    /// The program is not on this computer, or not where a variable says it is.
    ProgramMissing,
    /// The program is there, and the app does not start it: nobody confirmed it yet, or its file changed since.
    ProgramUnconfirmed,
    /// The project's folder is no repo: it never was one, or has lost what makes it one.
    NotARepo,
    /// The repo keeps the older versions of its files on its remote alone, and the remote did not give the one asked for.
    RemoteSilent,
}

/// A cause, and where it was met: a cause is said once, whatever the projects it touched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Unchecked {
    pub cause: UncheckedCause,
    pub places: Vec<UncheckedPlace>,
}

/// A project the cause touched, `null` when it touched them all; why, when a person can do something about it; and what
/// the source said, as it came but on one line, capped, with nothing hidden: a text of others for the view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct UncheckedPlace {
    pub project: Option<String>,
    pub why: Option<UncheckedWhy>,
    pub reason: Option<String>,
}

impl Unchecked {
    /// Adds to `list` that `cause` was met in `project`, or in all of them, with the source's `reason`: under the cause
    /// when `list` has it already, and the same place once.
    pub fn add(
        list: &mut Vec<Unchecked>,
        cause: UncheckedCause,
        project: Option<&str>,
        reason: Option<&str>,
    ) {
        Unchecked::add_because(list, cause, project, None, reason);
    }

    /// [`Unchecked::add`], with why it was met there, when it is known.
    pub fn add_because(
        list: &mut Vec<Unchecked>,
        cause: UncheckedCause,
        project: Option<&str>,
        why: Option<UncheckedWhy>,
        reason: Option<&str>,
    ) {
        let place = UncheckedPlace {
            project: project.and_then(line),
            why,
            reason: reason.and_then(line),
        };
        let at = list
            .iter()
            .position(|known| known.cause == cause)
            .unwrap_or_else(|| {
                list.push(Unchecked {
                    cause,
                    places: Vec::new(),
                });
                list.len() - 1
            });
        let said = place.project.is_some() || place.why.is_some() || place.reason.is_some();
        if said && !list[at].places.contains(&place) {
            list[at].places.push(place);
        }
    }

    /// Gives `reason` to the place of `project` that `cause` left without one in `list`: what another read of the same
    /// source heard from it.
    pub fn explain(list: &mut [Unchecked], cause: UncheckedCause, project: &str, reason: &str) {
        let project = line(project);
        list.iter_mut()
            .filter(|entry| entry.cause == cause)
            .flat_map(|entry| entry.places.iter_mut())
            .filter(|place| place.reason.is_none() && place.project == project)
            .for_each(|place| place.reason = line(reason));
    }
}

/// A text on one line, capped, nothing hidden; none when it says nothing.
fn line(text: &str) -> Option<String> {
    Some(normalize_title(text).text).filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One entry a cause, in the order they were met, the same place once, the source's text on one line.
    #[test]
    fn a_cause_is_said_once_with_every_place_it_was_met_in() {
        let mut list = Vec::new();
        Unchecked::add(&mut list, UncheckedCause::Git, Some("alpha"), None);
        Unchecked::add(
            &mut list,
            UncheckedCause::Host,
            None,
            Some("no\nanswer\u{202E}"),
        );
        Unchecked::add(&mut list, UncheckedCause::Git, Some("beta"), Some("fatal"));
        Unchecked::add(&mut list, UncheckedCause::Git, Some("alpha"), None);
        Unchecked::add(&mut list, UncheckedCause::ClosedTasks, None, Some(" "));
        let lost = Some(UncheckedWhy::NotARepo);
        for _ in 0..2 {
            Unchecked::add_because(&mut list, UncheckedCause::Git, Some("gamma"), lost, None);
        }
        assert_eq!(
            serde_json::to_value(&list).unwrap(),
            serde_json::json!([
                {"cause": "git", "places": [
                    {"project": "alpha", "why": null, "reason": null},
                    {"project": "beta", "why": null, "reason": "fatal"},
                    {"project": "gamma", "why": "not_a_repo", "reason": null},
                ]},
                {"cause": "host", "places": [{"project": null, "why": null, "reason": "no answer‹U+202E›"}]},
                {"cause": "closed_tasks", "places": []},
            ])
        );
        Unchecked::explain(&mut list, UncheckedCause::Git, "alpha", "no\nrepo");
        Unchecked::explain(&mut list, UncheckedCause::Git, "beta", "another");
        let reasons: Vec<Option<&str>> = list[0]
            .places
            .iter()
            .map(|place| place.reason.as_deref())
            .collect();
        assert_eq!(
            reasons,
            [Some("no repo"), Some("fatal"), None],
            "only the one without"
        );
    }
}

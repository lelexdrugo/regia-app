//! The table of the targets, in Markdown.

/// What a row says of its threshold.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Met,
    Missed,
    /// A number with no verdict: why, and whether it is within the threshold all the same.
    NotAReference(bool, Vec<String>),
    /// Not asked for in full: what is missing from the command.
    NotMeasured(String),
    /// Asked for, and it could not be measured.
    Failed(String),
}

pub struct Row {
    pub target: &'static str,
    pub what: String,
    pub threshold: String,
    pub value: String,
    pub verdict: Verdict,
    pub load: String,
}

impl Row {
    /// A target with no number: `failed` when it was asked for and went wrong.
    pub fn missing(
        target: &'static str,
        what: &str,
        threshold: String,
        why: String,
        failed: bool,
    ) -> Row {
        Row {
            target,
            what: what.to_owned(),
            threshold,
            value: "none".to_owned(),
            verdict: if failed {
                Verdict::Failed(why)
            } else {
                Verdict::NotMeasured(why)
            },
            load: String::new(),
        }
    }
}

/// A verdict only where there is no reason against one.
pub fn judge(within: bool, reasons: Vec<String>) -> Verdict {
    match (reasons.is_empty(), within) {
        (true, true) => Verdict::Met,
        (true, false) => Verdict::Missed,
        (false, within) => Verdict::NotAReference(within, reasons),
    }
}

fn words(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Met => "met".to_owned(),
        Verdict::Missed => "MISSED".to_owned(),
        Verdict::NotAReference(within, reasons) => format!(
            "not a reference ({}); {} the threshold",
            reasons.join(", "),
            if *within { "within" } else { "over" }
        ),
        Verdict::NotMeasured(why) => format!("not measured: {why}"),
        Verdict::Failed(why) => format!("FAILED: {why}"),
    }
}

pub fn markdown(rows: &[Row], machine: &str, command: &str) -> String {
    let mut text = String::from(
        "| Target | What | Threshold | Value | Verdict | Machine | Load | Command |\n|---|---|---|---|---|---|---|---|\n",
    );
    for row in rows {
        let cells = [
            row.target,
            &row.what,
            &row.threshold,
            &row.value,
            &words(&row.verdict),
            machine,
            &row.load,
            &format!("`{command}`"),
        ]
        .map(|cell| cell.replace('|', "/"));
        text.push_str(&format!("| {} |\n", cells.join(" | ")));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A missed threshold is a verdict only on a reference; elsewhere it is written and nothing more.
    #[test]
    fn a_verdict_is_only_a_reference_s() {
        let busy = || vec!["a busy machine, CPU 60 %".to_owned()];
        assert_eq!(judge(true, Vec::new()), Verdict::Met);
        assert_eq!(judge(false, Vec::new()), Verdict::Missed);
        for (within, end) in [
            (true, "within the threshold"),
            (false, "over the threshold"),
        ] {
            let verdict = judge(within, busy());
            assert!(!matches!(verdict, Verdict::Met | Verdict::Missed));
            let words = words(&verdict);
            assert!(
                words.starts_with("not a reference (a busy machine") && words.ends_with(end),
                "{words}"
            );
        }
    }
}

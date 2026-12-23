//! «Copy for chat» (R08, #477): the context pack the app puts on the clipboard, for the owner to paste into a chat.
//! The form of the moviola's (`pacchetto` and `accorcia` of the dossier's viewer, which the webview ports for the
//! moviola in `app/ui/src/lib/moviola/pack.ts`): five lines under 1,500 characters, pointers only. The moment, what it
//! is about, its references, the question to complete, the instruction to read the references first. When they do
//! not fit, the summary is shortened first, then the references are dropped from the last, whole (never half an
//! address), with a line that counts them. The words come from the caller, in the user's language.

/// The longest pack, in characters.
pub const PACK_LIMIT: usize = 1500;

/// The pack's fixed words, with their arguments.
pub struct PackWords<'a> {
    /// The first line, whole: the product, the project, the task and its moment.
    pub head: String,
    pub looking: &'a dyn Fn(&str) -> String,
    pub references: &'a dyn Fn(&str) -> String,
    pub none: String,
    pub more: &'a dyn Fn(usize) -> String,
    pub question: String,
    pub skill: String,
}

/// `accorcia`: at most `n` characters, cut at a whole word (never in the middle) and closed with «…».
pub fn shorten(text: &str, n: usize) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= n {
        return collapsed;
    }
    let cut: String = collapsed.chars().take(n.saturating_sub(1)).collect();
    let head = match cut.rfind(' ') {
        Some(space) if cut[..space].chars().count() > n / 2 => &cut[..space],
        _ => cut.as_str(),
    };
    let head =
        head.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '.'));
    format!("{head}…")
}

/// `pacchetto`: the pack of a task titled `title`, about `summary`, with its references in order.
pub fn pack(title: &str, summary: &str, refs: &[String], words: &PackWords<'_>) -> String {
    let build = |title: &str, summary: &str, n: usize| -> String {
        let mut items: Vec<String> = refs.iter().take(n).cloned().collect();
        if n < refs.len() {
            items.push((words.more)(refs.len() - n));
        }
        let seen = if !title.is_empty() && !title.ends_with(['.', '!', '?', '…']) {
            format!("{title}.")
        } else {
            title.to_owned()
        };
        let looking = if summary.is_empty() {
            seen
        } else {
            format!("{seen} {summary}")
        };
        let references = if items.is_empty() {
            words.none.clone()
        } else {
            items.join(", ")
        };
        [
            words.head.clone(),
            (words.looking)(&looking),
            (words.references)(&references),
            words.question.clone(),
            words.skill.clone(),
        ]
        .join("\n")
    };
    for (title_room, summary_room) in [(200, 260), (200, 160), (200, 100), (120, 0)] {
        let title = shorten(title, title_room);
        let summary = shorten(summary, summary_room);
        for n in (0..=refs.len()).rev() {
            let text = build(&title, &summary, n);
            if text.chars().count() <= PACK_LIMIT {
                return text;
            }
            // The summary is shortened first, then the references go.
            if n == refs.len() && summary_room > 100 {
                break;
            }
        }
    }
    build(&shorten(title, 60), "", 0)
}

/// The references a memo's evidence names: its addresses and paths, in order, each once. A word without a `/` is not
/// one.
pub fn references_in(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text
        .split(|c: char| c.is_whitespace() || matches!(c, '·' | ',' | ';' | '<' | '>' | '(' | ')'))
    {
        let word = word
            .trim_matches(|c: char| matches!(c, '`' | '.' | ':' | '[' | ']' | '*' | '"' | '\''));
        if word.contains('/') && !out.iter().any(|seen| seen == word) {
            out.push(word.to_owned());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words<'a>(
        looking: &'a dyn Fn(&str) -> String,
        references: &'a dyn Fn(&str) -> String,
        more: &'a dyn Fn(usize) -> String,
    ) -> PackWords<'a> {
        PackWords {
            head: "product · alpha · #5 (decision, 2026-01-10)".into(),
            looking,
            references,
            none: "none".into(),
            more,
            question: "Question: <to complete>".into(),
            skill: "Load the skill and read the references before answering.".into(),
        }
    }

    #[test]
    fn shorten_cuts_at_a_word_and_closes_with_an_ellipsis() {
        assert_eq!(shorten("  a   b  ", 10), "a b");
        assert_eq!(shorten("one two three four", 10), "one two…");
        assert_eq!(shorten("abcdefghijklmnop", 6), "abcde…");
        assert_eq!(shorten("one, two, three", 10), "one, two…");
    }

    #[test]
    fn the_pack_is_five_lines_with_the_references_in_order() {
        let looking = |what: &str| format!("Looking at: {what}");
        let references = |list: &str| format!("References: {list}");
        let more = |n: usize| format!("… and {n} more");
        let words = words(&looking, &references, &more);
        let refs = vec![
            "https://github.com/example/tracker/issues/5".to_owned(),
            "docs/synthetic.md".to_owned(),
        ];
        let text = pack("Keep the cache", "keep the cache?", &refs, &words);
        assert_eq!(
            text,
            "product · alpha · #5 (decision, 2026-01-10)\nLooking at: Keep the cache. keep the cache?\n\
             References: https://github.com/example/tracker/issues/5, docs/synthetic.md\n\
             Question: <to complete>\nLoad the skill and read the references before answering."
        );
        let empty = pack("Done.", "", &[], &words);
        assert!(empty.contains("Looking at: Done.\nReferences: none\n"));
    }

    #[test]
    fn a_pack_too_long_shortens_the_summary_then_drops_references_whole() {
        let looking = |what: &str| format!("Looking at: {what}");
        let references = |list: &str| format!("References: {list}");
        let more = |n: usize| format!("… and {n} more");
        let words = words(&looking, &references, &more);
        let refs: Vec<String> = (0..40)
            .map(|i| format!("https://github.com/example/tracker/issues/{i}"))
            .collect();
        let text = pack(&"title ".repeat(80), &"summary ".repeat(80), &refs, &words);
        assert!(
            text.chars().count() <= PACK_LIMIT,
            "{}",
            text.chars().count()
        );
        assert_eq!(text.lines().count(), 5);
        let references = text.lines().nth(2).unwrap();
        assert!(references.contains("more"));
        for part in references.trim_start_matches("References: ").split(", ") {
            assert!(
                part.starts_with("https://github.com/example/tracker/issues/")
                    || part.starts_with('…'),
                "{part}"
            );
        }
    }

    #[test]
    fn the_references_of_the_evidence_are_its_addresses_and_paths() {
        assert_eq!(
            references_in(
                "see `docs/a.md` · https://github.com/example/x/pull/3, and docs/a.md again; no word"
            ),
            ["docs/a.md", "https://github.com/example/x/pull/3"]
        );
    }
}

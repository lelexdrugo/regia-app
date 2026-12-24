//! GitHub's cap on the sub-issues of an issue, in one place: the cap, the count from which a write warns, and the
//! words of the refusal at the cap (#505 and #624 of the dossier). The CLI's writes that give an issue a parent
//! (`task new`, `task parent`, `task move`) and the app's idea count the parent's sub-issues before writing; this
//! module says what the count means. The warning's words are the catalog's, with the CLI's other lines.
//!
//! The way out of a full parent is `task archive-children`, which moves the closed sub-issues under an archive. It
//! runs only where the prototype does, so the caller says whether it can: the words name it only then, and else say
//! that the closed sub-issues count too.

use std::fmt;

/// The sub-issues GitHub lets an issue have, closed ones included.
pub const SUB_ISSUE_CAP: u64 = 100;

/// From this many sub-issues on, below the cap, a write that adds one warns and goes on, as the prototype does.
pub const SUB_ISSUE_WARNING: u64 = 90;

/// What a count of sub-issues leaves for one more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParentRoom {
    /// Below [`SUB_ISSUE_WARNING`]: nothing to say.
    Free,
    /// From [`SUB_ISSUE_WARNING`] to one below the cap: the write warns, then goes on.
    Near,
    /// At the cap or over it: the write stops before writing anything.
    Full,
}

impl ParentRoom {
    pub fn of(count: u64) -> Self {
        if count >= SUB_ISSUE_CAP {
            Self::Full
        } else if count >= SUB_ISSUE_WARNING {
            Self::Near
        } else {
            Self::Free
        }
    }
}

/// The command that frees room under `parent`, as `bin` spells it: the command of the facade table.
pub fn archive_children_command(bin: &str, parent: u64) -> String {
    format!("{bin} task archive-children --parent {parent}")
}

/// The refusal of a write whose parent is full. `archive` is the command that frees room, when it runs on this
/// machine ([`archive_children_command`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParentFull {
    pub parent: u64,
    pub count: u64,
    pub archive: Option<String>,
}

impl fmt::Display for ParentFull {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            parent,
            count,
            archive,
        } = self;
        write!(
            f,
            "#{parent} has {count} sub-issues already, GitHub's cap ({SUB_ISSUE_CAP}): "
        )?;
        match archive {
            Some(command) => write!(
                f,
                "choose another parent; nothing was changed. To free room: `{command}`"
            ),
            None => write!(
                f,
                "the closed ones count too, so choose another parent; nothing was changed"
            ),
        }
    }
}

impl std::error::Error for ParentFull {}

#[cfg(test)]
mod tests {
    use super::*;

    /// 89 is free, 90 and 99 near, 100 and over full: the bounds of the prototype's warning and of its check at the cap.
    #[test]
    fn a_count_is_free_near_or_full_at_the_prototype_s_bounds() {
        assert_eq!(ParentRoom::of(0), ParentRoom::Free);
        assert_eq!(ParentRoom::of(89), ParentRoom::Free);
        assert_eq!(ParentRoom::of(90), ParentRoom::Near);
        assert_eq!(ParentRoom::of(99), ParentRoom::Near);
        assert_eq!(ParentRoom::of(100), ParentRoom::Full);
        assert_eq!(ParentRoom::of(101), ParentRoom::Full);
    }

    /// The refusal names the way out only when it is given, and else says that the closed sub-issues count too.
    #[test]
    fn the_refusal_names_the_archive_only_when_it_runs() {
        let with = ParentFull {
            parent: 5,
            count: 100,
            archive: Some(archive_children_command("tool", 5)),
        };
        assert_eq!(
            with.to_string(),
            "#5 has 100 sub-issues already, GitHub's cap (100): choose another parent; nothing was changed. \
             To free room: `tool task archive-children --parent 5`"
        );
        let without = ParentFull {
            archive: None,
            ..with
        };
        let text = without.to_string();
        assert!(!text.contains("archive-children"), "{text}");
        assert!(text.contains("the closed ones count too"), "{text}");
        assert!(text.contains("choose another parent"), "{text}");
    }
}

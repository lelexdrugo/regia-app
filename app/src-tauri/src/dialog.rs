//! The text of the system's message windows, handed to `rfd` here and nowhere else (#1002).
//!
//! On Linux `rfd` 0.17.2 passes that text to GTK as a `printf` format (`gtk_message_dialog_format_secondary_text` in its
//! `gtk3/message_dialog.rs`), where a `%` starts a directive: a task's title holding `50 %s` could show another question or
//! end the app. Doubled, each `%` is the `%` it was. The title needs nothing, since `rfd` passes it as the argument of a
//! `"%s"`, and Windows and macOS take the text as it is.
//!
//! **When to remove the doubling:** with the move to `rfd` 0.18, which passes the text through a `"%s"` too; left in place
//! there, every `%` would be seen twice. `tests/dialog.rs` fails when the locked version of `rfd` changes, and when the text
//! of a window is set anywhere but here.

/// A message window of the system that shows `text` as it is written.
pub fn message(text: &str) -> rfd::MessageDialog {
    rfd::MessageDialog::new().set_description(as_rfd_takes_it(text))
}

/// [`message`], for a window whose answer is awaited.
pub fn async_message(text: &str) -> rfd::AsyncMessageDialog {
    rfd::AsyncMessageDialog::new().set_description(as_rfd_takes_it(text))
}

/// `text` as `rfd` must get it, so that the window of this system shows `text`.
pub fn as_rfd_takes_it(text: &str) -> String {
    escaped(text, cfg!(target_os = "linux"))
}

/// The rule, apart from the system it holds on: where the text is read as a format, every `%` is doubled.
fn escaped(text: &str, read_as_format: bool) -> String {
    if read_as_format {
        text.replace('%', "%%")
    } else {
        text.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WRITTEN: &str = "Ripen 50 %s of the pears, %n, 100%% of the figs, at a%20b?";
    const DOUBLED: &str = "Ripen 50 %%s of the pears, %%n, 100%%%% of the figs, at a%%20b?";

    #[test]
    fn every_percent_is_doubled_only_where_the_text_is_read_as_a_format() {
        assert_eq!(escaped(WRITTEN, true), DOUBLED);
        assert_eq!(escaped(WRITTEN, false), WRITTEN);
    }

    /// `rfd`'s builders show what they hold in their `Debug`: no window opens.
    #[test]
    fn both_windows_hold_the_text_this_system_shows_as_written() {
        let held = if cfg!(target_os = "linux") {
            DOUBLED
        } else {
            WRITTEN
        };
        let held = format!("description: {held:?}");
        for window in [
            format!("{:?}", message(WRITTEN)),
            format!("{:?}", async_message(WRITTEN)),
        ] {
            assert!(window.contains(&held), "{window}");
        }
    }
}

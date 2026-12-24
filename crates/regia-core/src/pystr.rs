//! Python's rules for text, where the v1 formats depend on them: the prototype reads the tracker with
//! `str.strip()`, `str.splitlines()` and the regex classes `\s` and `\w`. Its whitespace is Unicode's plus
//! the four separators U+001C–U+001F, and its line breaks are more than `\n` and `\r`.

/// `str.isspace()`.
pub fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// `str.strip()`.
pub fn strip(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// `str.rstrip()`.
pub fn rstrip(text: &str) -> &str {
    text.trim_end_matches(is_space)
}

/// A boundary of `str.splitlines()`: U+001F is whitespace but not a line break.
pub fn is_line_break(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r'
            | '\u{0b}'
            | '\u{0c}'
            | '\u{1c}'
            | '\u{1d}'
            | '\u{1e}'
            | '\u{85}'
            | '\u{2028}'
            | '\u{2029}'
    )
}

/// `str.splitlines()`: `\r\n` is one break, and a break at the end makes no empty last line.
pub fn split_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if !is_line_break(c) {
            continue;
        }
        lines.push(&text[start..at]);
        start = at + c.len_utf8();
        if c == '\r' && chars.peek().is_some_and(|(_, next)| *next == '\n') {
            chars.next();
            start += 1;
        }
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

/// A whole number as Python's `int()` reads one: blanks around it, a sign, `_` between digits.
pub fn python_int(text: &str) -> Option<i64> {
    let text = strip(text);
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    if !well_formed_digits(digits, |c| c.is_ascii_digit()) {
        return None;
    }
    let value: i64 = digits.replace('_', "").parse().ok()?;
    Some(if negative { -value } else { value })
}

/// Digits with `_` only between two of them.
fn well_formed_digits(text: &str, digit: impl Fn(char) -> bool) -> bool {
    !text.is_empty()
        && !text.starts_with('_')
        && !text.ends_with('_')
        && !text.contains("__")
        && text.chars().all(|c| digit(c) || c == '_')
}

/// A number as Python's `float()` reads one: blanks around it, a sign, a fraction, an exponent, `_`
/// between digits, and the words of infinity and of not a number in any case.
pub fn python_float(text: &str) -> Option<f64> {
    let text = strip(text);
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    let word = unsigned.to_ascii_lowercase();
    if ["inf", "infinity", "nan"].contains(&word.as_str()) {
        return text.parse().ok();
    }
    let (mantissa, exponent) = match unsigned.find(['e', 'E']) {
        Some(at) => (&unsigned[..at], Some(&unsigned[at + 1..])),
        None => (unsigned, None),
    };
    let (whole, fraction) = mantissa
        .split_once('.')
        .map_or((mantissa, None), |(whole, fraction)| {
            (whole, Some(fraction))
        });
    let part = |part: &str| part.is_empty() || well_formed_digits(part, |c| c.is_ascii_digit());
    let mantissa_ok = part(whole)
        && fraction.is_none_or(part)
        && !(whole.is_empty() && fraction.is_none_or(str::is_empty));
    let exponent_ok = exponent.is_none_or(|exponent| {
        well_formed_digits(exponent.strip_prefix(['+', '-']).unwrap_or(exponent), |c| {
            c.is_ascii_digit()
        })
    });
    if !(mantissa_ok && exponent_ok) {
        return None;
    }
    text.replace('_', "").parse().ok()
}

/// The class of `\s` in a pattern of the prototype, for the `regex` crate.
pub const SPACE: &str = r"[\s\x1C-\x1F]";

/// The members of `\w` in a pattern of the prototype, to put inside a class: letters, numbers and `_`.
/// The `regex` crate's own `\w` also takes combining marks and connector punctuation.
pub const WORD: &str = r"\p{L}\p{N}_";

#[cfg(test)]
mod tests {
    use super::*;

    /// The values `python -c "print(repr(s.splitlines()))"` gives for each.
    #[test]
    fn lines_split_as_in_python() {
        let cases: [(&str, &[&str]); 9] = [
            ("", &[]),
            ("\n", &[""]),
            ("a\n", &["a"]),
            ("a\n\n", &["a", ""]),
            ("a\r\nb", &["a", "b"]),
            ("a\r\rb", &["a", "", "b"]),
            ("a\u{85}b\u{2028}c\u{2029}d", &["a", "b", "c", "d"]),
            (
                "a\u{1c}b\u{1d}c\u{1e}d\u{1f}e",
                &["a", "b", "c", "d\u{1f}e"],
            ),
            ("a\u{0b}b\u{0c}c", &["a", "b", "c"]),
        ];
        for (text, lines) in cases {
            assert_eq!(split_lines(text), lines, "{text:?}");
        }
    }

    #[test]
    fn whitespace_is_python_s() {
        assert_eq!(strip("\u{1f}\u{a0} a b\u{3000}\u{1c}"), "a b");
        assert_eq!(rstrip(" a \u{2029}"), " a");
        assert!(
            !is_space('\u{200b}'),
            "a zero-width space is not whitespace in Python"
        );
    }

    #[test]
    fn numbers_read_as_python_reads_them() {
        assert_eq!(python_int("+1_000"), Some(1000));
        assert_eq!(python_int(" -7 "), Some(-7));
        assert_eq!(python_int("1.0"), None);
        assert_eq!(python_int("_1"), None);
        assert_eq!(python_int("1__0"), None);
        assert_eq!(python_int(""), None);
        for (text, value) in [
            ("1_0.5", 10.5),
            ("1_800", 1800.0),
            (".5", 0.5),
            ("5.", 5.0),
            ("-1E2", -100.0),
            (" 7 ", 7.0),
            ("1e1_0", 1e10),
        ] {
            assert_eq!(python_float(text), Some(value), "{text}");
        }
        assert!(python_float("nan").is_some_and(f64::is_nan));
        assert!(python_float("+NaN").is_some_and(f64::is_nan));
        assert_eq!(python_float("-Infinity"), Some(f64::NEG_INFINITY));
        assert_eq!(python_float("INF"), Some(f64::INFINITY));
        for bad in [
            "", ".", "e5", "1e", "1_", "_1", "1__0", "x", "1 0", "0x10", "infinit",
        ] {
            assert_eq!(python_float(bad), None, "{bad:?}");
        }
    }
}

//! Pure validation of wanted values (spec 5.3). A failing value refuses the
//! whole apply; the page shows the rule inline.

use super::catalog::{PictureKind, RegionId, RfControl};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RfRule {
    TooLong { max: usize },
    Nul,
    Control,
    Empty,
    Digit,
    NotInRange,
    SameSymbols,
    UnbalancedQuote,
    Letter(char),
    NoDatePart,
    NoHour,
    Semicolon,
}

/// The length in UTF-16 units, without a terminating NUL.
pub fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// The first rule `value` breaks for `id`, `None` when it may be written.
pub fn check_value(id: RegionId, value: &str) -> Option<RfRule> {
    if value.contains('\0') {
        return Some(RfRule::Nul);
    }
    if value.chars().any(char::is_control) {
        return Some(RfRule::Control);
    }
    let max = id.max_units();
    if utf16_len(value) > max {
        return Some(RfRule::TooLong { max });
    }
    match id.control() {
        RfControl::Choice | RfControl::Toggle | RfControl::Segmented => {
            (!id.choices().contains(&value)).then_some(RfRule::NotInRange)
        }
        RfControl::Symbol => check_symbol(id, value),
        RfControl::Picture(kind) => check_picture(id, kind, value),
    }
}

fn check_symbol(id: RegionId, value: &str) -> Option<RfRule> {
    use RegionId::*;
    if value.is_empty()
        && matches!(
            id,
            DecimalSymbol | CurrencyDecimalSymbol | ListSeparator | CurrencySymbol
        )
    {
        return Some(RfRule::Empty);
    }
    if matches!(
        id,
        DecimalSymbol
            | GroupingSymbol
            | CurrencyDecimalSymbol
            | CurrencyGroupingSymbol
            | ListSeparator
    ) && value.chars().any(|c| c.is_ascii_digit())
    {
        return Some(RfRule::Digit);
    }
    None
}

fn check_picture(id: RegionId, kind: PictureKind, value: &str) -> Option<RfRule> {
    if value.is_empty() {
        return Some(RfRule::Empty);
    }
    let letters = match unquoted_letters(value) {
        Ok(letters) => letters,
        Err(rule) => return Some(rule),
    };
    let allowed = match kind {
        PictureKind::Date => "dMyg",
        PictureKind::Time => "hHmst",
    };
    if let Some(c) = letters.chars().find(|c| !allowed.contains(*c)) {
        return Some(RfRule::Letter(c));
    }
    match kind {
        PictureKind::Date => {
            if !letters.contains(['d', 'M', 'y']) {
                return Some(RfRule::NoDatePart);
            }
        }
        PictureKind::Time => {
            if !letters.contains(['h', 'H']) {
                return Some(RfRule::NoHour);
            }
        }
    }
    if id == RegionId::ShortTime && value.contains(';') {
        return Some(RfRule::Semicolon);
    }
    None
}

/// `SameSymbols` when the two texts of a decimal / grouping pair are equal.
pub fn check_pair(first: &str, second: &str) -> Option<RfRule> {
    (first == second).then_some(RfRule::SameSymbols)
}

/// A stored original is written back with no check beyond NUL.
pub fn check_restore(value: &str) -> Option<RfRule> {
    value.contains('\0').then_some(RfRule::Nul)
}

/// The quote scan of spec 5.3: outside a quoted run `''` is a literal quote
/// and a single `'` opens a run; inside a run `''` is a literal quote and a
/// single `'` closes it. Returns the unquoted ASCII letters in order, or
/// `UnbalancedQuote` when the scan ends inside a run.
pub(crate) fn unquoted_letters(picture: &str) -> Result<String, RfRule> {
    let mut letters = String::new();
    let in_run = scan_unquoted(picture, |_, c| {
        if c.is_ascii_alphabetic() {
            letters.push(c);
        }
        true
    });
    if in_run {
        Err(RfRule::UnbalancedQuote)
    } else {
        Ok(letters)
    }
}

/// The first pattern of a time picture list: the text before the first `;`
/// outside a quoted run, or the whole picture when it has none (spec 5.2,
/// pre-flight ruling P14).
pub fn first_pattern(picture: &str) -> &str {
    let mut end = picture.len();
    scan_unquoted(picture, |i, c| {
        if c == ';' {
            end = i;
            return false;
        }
        true
    });
    &picture[..end]
}

/// Walks `picture` with the quote scan, calling `visit(byte index, char)`
/// for every character outside a quoted run (the quotes themselves are not
/// visited) until it returns false. Returns whether the walk ended inside a
/// run.
fn scan_unquoted(picture: &str, mut visit: impl FnMut(usize, char) -> bool) -> bool {
    let mut in_run = false;
    let mut chars = picture.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == '\'' {
            if chars.peek().map(|&(_, next)| next) == Some('\'') {
                chars.next();
            } else {
                in_run = !in_run;
            }
        } else if !in_run && !visit(i, c) {
            break;
        }
    }
    in_run
}

#[cfg(test)]
mod tests {
    use super::*;
    use RegionId::*;

    #[test]
    fn lengths_are_counted_in_utf16_units() {
        assert_eq!(check_value(DecimalSymbol, ",,,"), None);
        assert_eq!(
            check_value(DecimalSymbol, ",,,,"),
            Some(RfRule::TooLong { max: 3 })
        );
        let date = |n: usize| format!("d '{}'", "x".repeat(n));
        assert_eq!(utf16_len(&date(75)), 79);
        assert_eq!(check_value(ShortDate, &date(75)), None);
        assert_eq!(
            check_value(ShortDate, &date(76)),
            Some(RfRule::TooLong { max: 79 })
        );
        let cur = |n: usize| format!("{}😀", "€".repeat(n));
        assert_eq!(utf16_len(&cur(10)), 12);
        assert_eq!(check_value(CurrencySymbol, &cur(10)), None);
        assert_eq!(
            check_value(CurrencySymbol, &cur(11)),
            Some(RfRule::TooLong { max: 12 })
        );
    }

    #[test]
    fn u202f_is_a_separator_and_controls_and_nul_are_not() {
        assert_eq!(check_value(GroupingSymbol, "\u{202F}"), None);
        assert_eq!(check_value(GroupingSymbol, "\t"), Some(RfRule::Control));
        assert_eq!(check_value(GroupingSymbol, "a\0"), Some(RfRule::Nul));
    }

    #[test]
    fn separators_refuse_digits_and_some_refuse_empty() {
        assert_eq!(check_value(DecimalSymbol, "1"), Some(RfRule::Digit));
        for id in [
            DecimalSymbol,
            CurrencyDecimalSymbol,
            ListSeparator,
            CurrencySymbol,
        ] {
            assert_eq!(check_value(id, ""), Some(RfRule::Empty), "{}", id.key());
        }
        for id in [GroupingSymbol, CurrencyGroupingSymbol, AmSymbol, PmSymbol] {
            assert_eq!(check_value(id, ""), None, "{}", id.key());
        }
        for id in [
            GroupingSymbol,
            CurrencyDecimalSymbol,
            CurrencyGroupingSymbol,
            ListSeparator,
        ] {
            assert_eq!(check_value(id, "7"), Some(RfRule::Digit), "{}", id.key());
        }
    }

    #[test]
    fn enumerations_take_canonical_text_only() {
        for v in ["07", " 1", "+1", "7"] {
            assert_eq!(
                check_value(FirstDayOfWeek, v),
                Some(RfRule::NotInRange),
                "{v:?}"
            );
        }
        assert_eq!(
            check_value(CurrencyNegativeFormat, "16"),
            Some(RfRule::NotInRange)
        );
        assert_eq!(check_value(CurrencyNegativeFormat, "15"), None);
        assert_eq!(check_value(DigitGrouping, "3;1"), Some(RfRule::NotInRange));
        assert_eq!(check_value(DigitGrouping, "3;2;0"), None);
        assert_eq!(check_value(LeadingZero, "2"), Some(RfRule::NotInRange));
    }

    #[test]
    fn the_quote_scan_accepts_learns_examples() {
        assert_eq!(unquoted_letters("'abc''bar'"), Ok(String::new()));
        assert_eq!(unquoted_letters("MMMM ''''yy"), Ok("MMMMyy".into()));
        assert_eq!(
            unquoted_letters("dddd, dd' de 'MMMM' de 'yyyy"),
            Ok("ddddddMMMMyyyy".into())
        );
        assert_eq!(unquoted_letters("dd 'x"), Err(RfRule::UnbalancedQuote));
    }

    #[test]
    fn the_first_pattern_ends_at_the_first_unquoted_semicolon() {
        assert_eq!(first_pattern("h:mm tt;H:mm"), "h:mm tt");
        assert_eq!(first_pattern("HH:mm"), "HH:mm");
        assert_eq!(first_pattern("HH';'mm;H:mm"), "HH';'mm");
        assert_eq!(first_pattern("HH'';mm"), "HH''");
        assert_eq!(first_pattern(";H:mm"), "");
    }

    #[test]
    fn pictures_follow_spec_5_3() {
        assert_eq!(
            check_value(ShortDate, "yyyy-MM-ddT"),
            Some(RfRule::Letter('T'))
        );
        assert_eq!(check_value(ShortDate, "yyyy-MM-dd'T'"), None);
        assert_eq!(check_value(ShortDate, "g"), Some(RfRule::NoDatePart));
        assert_eq!(check_value(ShortDate, ""), Some(RfRule::Empty));
        assert_eq!(
            check_value(ShortDate, "dd 'x"),
            Some(RfRule::UnbalancedQuote)
        );
        assert_eq!(check_value(LongTime, "mm:ss"), Some(RfRule::NoHour));
        assert_eq!(check_value(LongTime, "HH:mm d"), Some(RfRule::Letter('d')));
        assert_eq!(
            check_value(ShortTime, "HH:mm;H:mm"),
            Some(RfRule::Semicolon)
        );
        for id in [ShortDate, LongDate, LongTime, ShortTime] {
            for p in id.fixed_pictures() {
                assert_eq!(check_value(id, p), None, "{} {p}", id.key());
            }
        }
    }

    #[test]
    fn pairs_and_restore() {
        assert_eq!(check_pair(",", ","), Some(RfRule::SameSymbols));
        assert_eq!(check_pair(",", "."), None);
        // The currency pair uses the same rule on its own two texts.
        assert_eq!(
            check_pair("\u{202F}", "\u{202F}"),
            Some(RfRule::SameSymbols)
        );
        assert_eq!(check_restore("h:mm tt;H:mm"), None);
        assert_eq!(check_restore("a\0"), Some(RfRule::Nul));
    }
}

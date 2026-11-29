//! Format samples rendered in pure Rust (spec 5.2). The sample number is
//! 1.1, the sign is ASCII `-` and the space is U+0020.

/// Unicode format characters (general category Cf).
const FORMAT_CHARS: &[(u32, u32)] = &[
    (0x00AD, 0x00AD),
    (0x0600, 0x0605),
    (0x061C, 0x061C),
    (0x06DD, 0x06DD),
    (0x070F, 0x070F),
    (0x0890, 0x0891),
    (0x08E2, 0x08E2),
    (0x180E, 0x180E),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x2064),
    (0x2066, 0x206F),
    (0xFEFF, 0xFEFF),
    (0xFFF9, 0xFFFB),
    (0x110BD, 0x110BD),
    (0x110CD, 0x110CD),
    (0x13430, 0x1343F),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0xE0001, 0xE0001),
    (0xE0020, 0xE007F),
];

/// `#` is the number 1.1, `$` the currency symbol; every other character is
/// copied.
const NEGATIVE_NUMBER: [&str; 5] = ["(#)", "-#", "- #", "#-", "# -"];
const CURRENCY_POSITIVE: [&str; 4] = ["$#", "#$", "$ #", "# $"];
const CURRENCY_NEGATIVE: [&str; 16] = [
    "($#)", "-$#", "$-#", "$#-", "(#$)", "-#$", "#-$", "#$-", "-# $", "-$ #", "# $-", "$ #-",
    "$ -#", "#- $", "($ #)", "(# $)",
];

fn render(template: &str, decimal: &str, symbol: &str) -> String {
    let mut out = String::new();
    for c in template.chars() {
        match c {
            '#' => {
                out.push('1');
                out.push_str(decimal);
                out.push('1');
            }
            '$' => out.push_str(symbol),
            c => out.push(c),
        }
    }
    out
}

fn pick(table: &[&'static str], mode: &str) -> Option<&'static str> {
    let canonical = mode
        .parse::<usize>()
        .ok()
        .filter(|n| n.to_string() == mode)?;
    table.get(canonical).copied()
}

pub fn negative_number_sample(mode: &str, decimal: &str) -> Option<String> {
    pick(&NEGATIVE_NUMBER, mode).map(|t| render(t, decimal, ""))
}

pub fn currency_positive_sample(mode: &str, decimal: &str, symbol: &str) -> Option<String> {
    pick(&CURRENCY_POSITIVE, mode).map(|t| render(t, decimal, symbol))
}

pub fn currency_negative_sample(mode: &str, decimal: &str, symbol: &str) -> Option<String> {
    pick(&CURRENCY_NEGATIVE, mode).map(|t| render(t, decimal, symbol))
}

/// 123456789 grouped by `grouping` (one of the four `digit_grouping`
/// values) with `symbol` between the groups.
pub fn grouping_sample(grouping: &str, symbol: &str) -> Option<String> {
    let groups: &[&str] = match grouping {
        "3;0" => &["123", "456", "789"],
        "3;2;0" => &["12", "34", "56", "789"],
        "3" => &["123456", "789"],
        "3;2" => &["1234", "56", "789"],
        _ => return None,
    };
    Some(groups.join(symbol))
}

/// `1` followed by the decimal symbol and `digits` zeros (0..9).
pub fn digits_sample(digits: &str, decimal: &str) -> Option<String> {
    let n = digits
        .parse::<usize>()
        .ok()
        .filter(|n| *n <= 9 && n.to_string() == digits)?;
    Some(if n == 0 {
        "1".to_string()
    } else {
        format!("1{decimal}{}", "0".repeat(n))
    })
}

pub fn leading_zero_sample(on: bool, decimal: &str) -> String {
    format!("{}{decimal}7", if on { "0" } else { "" })
}

fn is_format_char(c: char) -> bool {
    let n = c as u32;
    FORMAT_CHARS.iter().any(|&(lo, hi)| (lo..=hi).contains(&n))
}

/// A symbol shown outside its field: in quotes, followed by the code points
/// of every character when any is whitespace or a format character. `None`
/// for an empty value.
pub fn symbol_text(value: &str) -> Option<String> {
    if value.is_empty() {
        return None;
    }
    let mut out = format!("\"{value}\"");
    if value
        .chars()
        .any(|c| c.is_whitespace() || is_format_char(c))
    {
        let points: Vec<String> = value
            .chars()
            .map(|c| format!("U+{:04X}", c as u32))
            .collect();
        out.push_str(&format!(" ({})", points.join(" ")));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all<F: Fn(usize) -> Option<String>>(n: usize, f: F) -> Vec<String> {
        (0..n).map(|i| f(i).unwrap()).collect()
    }

    #[test]
    fn with_learns_symbols_every_sample_is_learns_example() {
        assert_eq!(
            all(5, |i| negative_number_sample(&i.to_string(), ".")),
            ["(1.1)", "-1.1", "- 1.1", "1.1-", "1.1 -"]
        );
        assert_eq!(
            all(4, |i| currency_positive_sample(&i.to_string(), ".", "$")),
            ["$1.1", "1.1$", "$ 1.1", "1.1 $"]
        );
        assert_eq!(
            all(16, |i| currency_negative_sample(&i.to_string(), ".", "$")),
            [
                "($1.1)", "-$1.1", "$-1.1", "$1.1-", "(1.1$)", "-1.1$", "1.1-$", "1.1$-", "-1.1 $",
                "-$ 1.1", "1.1 $-", "$ 1.1-", "$ -1.1", "1.1- $", "($ 1.1)", "(1.1 $)"
            ]
        );
        assert_eq!(currency_negative_sample("16", ".", "$"), None);
        assert_eq!(negative_number_sample("5", "."), None);
        assert_eq!(currency_positive_sample("4", ".", "$"), None);
        assert_eq!(negative_number_sample("01", "."), None);
        assert_eq!(negative_number_sample("", "."), None);
    }

    #[test]
    fn fr_fr_samples_follow_spec_5_2() {
        assert_eq!(
            all(5, |i| negative_number_sample(&i.to_string(), ",")),
            ["(1,1)", "-1,1", "- 1,1", "1,1-", "1,1 -"]
        );
        assert_eq!(
            all(4, |i| currency_positive_sample(&i.to_string(), ",", "€")),
            ["€1,1", "1,1€", "€ 1,1", "1,1 €"]
        );
        assert_eq!(
            all(16, |i| currency_negative_sample(&i.to_string(), ",", "€")),
            [
                "(€1,1)",
                "-€1,1",
                "€-1,1",
                "€1,1-",
                "(1,1€)",
                "-1,1€",
                "1,1-€",
                "1,1€-",
                "-1,1 €",
                "-€ 1,1",
                "1,1 €-",
                "€ 1,1-",
                "€ -1,1",
                "1,1- €",
                "(€ 1,1)",
                "(1,1 €)"
            ]
        );
    }

    #[test]
    fn grouping_samples() {
        let four = ["3;0", "3;2;0", "3", "3;2"];
        assert_eq!(
            four.map(|g| grouping_sample(g, ",").unwrap()),
            ["123,456,789", "12,34,56,789", "123456,789", "1234,56,789"]
        );
        assert_eq!(
            four.map(|g| grouping_sample(g, "").unwrap()),
            ["123456789"; 4]
        );
        assert_eq!(grouping_sample("3;1", ","), None);
    }

    #[test]
    fn digit_and_leading_zero_samples() {
        assert_eq!(digits_sample("0", ","), Some("1".into()));
        assert_eq!(digits_sample("2", ","), Some("1,00".into()));
        assert_eq!(digits_sample("9", "."), Some("1.000000000".into()));
        assert_eq!(digits_sample("10", "."), None);
        assert_eq!(leading_zero_sample(true, ","), "0,7");
        assert_eq!(leading_zero_sample(false, ","), ",7");
    }

    #[test]
    fn symbol_text_lists_code_points_for_invisible_characters() {
        assert_eq!(symbol_text(",").as_deref(), Some("\",\""));
        assert_eq!(symbol_text(" ").as_deref(), Some("\" \" (U+0020)"));
        assert_eq!(
            symbol_text("\u{202F}").as_deref(),
            Some("\"\u{202F}\" (U+202F)")
        );
        assert_eq!(
            symbol_text("\u{00A0}").as_deref(),
            Some("\"\u{00A0}\" (U+00A0)")
        );
        assert_eq!(
            symbol_text("\u{200B}").as_deref(),
            Some("\"\u{200B}\" (U+200B)")
        );
        assert_eq!(
            symbol_text(".\u{202F}").as_deref(),
            Some("\".\u{202F}\" (U+002E U+202F)")
        );
        assert_eq!(symbol_text(""), None);
    }
}

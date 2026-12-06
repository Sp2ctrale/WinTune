//! The path normal form and comparison (spec 5.2). Pure string work.

use super::UfRule;

pub const MAX_PATH_UNITS: usize = 259;

/// The accepted form `X:\a\b`, or the rule that refuses `raw`.
pub fn normalize_path(raw: &str) -> Result<String, UfRule> {
    let s = raw.replace('/', "\\");
    if s.is_empty() {
        return Err(UfRule::Empty);
    }
    if s.starts_with(r"\\?\") || s.starts_with(r"\\.\") {
        return Err(UfRule::NotAbsolute);
    }
    if s.starts_with(r"\\") {
        return Err(UfRule::NetworkPath);
    }
    let mut chars = s.chars();
    let letter = match (chars.next(), chars.next(), chars.next()) {
        (Some(l), Some(':'), Some('\\')) if l.is_ascii_alphabetic() => l.to_ascii_uppercase(),
        _ => return Err(UfRule::NotAbsolute),
    };
    let mut out = format!("{letter}:\\");
    let mut first = true;
    for part in s[3..].split('\\').filter(|p| !p.is_empty()) {
        if part == "." || part == ".." {
            return Err(UfRule::RelativeComponent);
        }
        if part.ends_with(' ') || part.ends_with('.') {
            return Err(UfRule::TrailingSpaceOrDot);
        }
        if !first {
            out.push('\\');
        }
        out.push_str(part);
        first = false;
    }
    if out.encode_utf16().count() > MAX_PATH_UNITS {
        return Err(UfRule::TooLong);
    }
    Ok(out)
}

/// The comparison key: `/` as `\`, no trailing `\` (except in `X:\`),
/// lower-cased per character. Never refuses.
pub fn path_key(path: &str) -> String {
    let mut s = path.replace('/', "\\");
    let is_root = s.len() == 3 && s.ends_with(":\\");
    if s.ends_with('\\') && !is_root {
        s.pop();
    }
    s.chars().flat_map(char::to_lowercase).collect()
}

pub fn same_path(a: &str, b: &str) -> bool {
    path_key(a) == path_key(b)
}

/// Strictly inside: `child` is below `parent`, not equal to it.
pub fn is_inside(child: &str, parent: &str) -> bool {
    let (c, p) = (path_key(child), path_key(parent));
    let prefix = if p.ends_with('\\') {
        p
    } else {
        format!("{p}\\")
    };
    c.len() > prefix.len() && c.starts_with(&prefix)
}

/// `D:\` from an accepted form.
pub fn drive_root_of(path: &str) -> String {
    let letter = path.chars().next().unwrap_or('C').to_ascii_uppercase();
    format!("{letter}:\\")
}

/// What `canonicalize` returned, for rule checks only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FinalForm {
    Local(String),
    Network,
    Other,
}

pub fn final_form(canonical: &str) -> FinalForm {
    if canonical.starts_with(r"\\?\UNC\") {
        return FinalForm::Network;
    }
    if let Some(rest) = canonical.strip_prefix(r"\\?\") {
        return if is_drive_path(rest) {
            FinalForm::Local(rest.to_string())
        } else {
            FinalForm::Other
        };
    }
    if canonical.starts_with(r"\\") {
        return FinalForm::Network;
    }
    if is_drive_path(canonical) {
        FinalForm::Local(canonical.to_string())
    } else {
        FinalForm::Other
    }
}

fn is_drive_path(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_form() {
        for (raw, want) in [
            ("d:/x/", r"D:\x"),
            (r"D:\", r"D:\"),
            (r"D:\x\", r"D:\x"),
            (r"C:\\a\\\\b", r"C:\a\b"),
            (r"c:\Users", r"C:\Users"),
        ] {
            assert_eq!(normalize_path(raw), Ok(want.to_string()), "{raw}");
        }
    }

    #[test]
    fn refusals_name_their_rule() {
        for (raw, rule) in [
            ("", UfRule::Empty),
            (r"\\server\share", UfRule::NetworkPath),
            ("//server/share", UfRule::NetworkPath),
            (r"\\?\C:\x", UfRule::NotAbsolute),
            (r"\\.\C:", UfRule::NotAbsolute),
            ("C:x", UfRule::NotAbsolute),
            ("x", UfRule::NotAbsolute),
            (r"\x", UfRule::NotAbsolute),
            (r"C:\a\..\b", UfRule::RelativeComponent),
            (r"C:\a\.\b", UfRule::RelativeComponent),
            (r"C:\a \b", UfRule::TrailingSpaceOrDot),
            (r"C:\a.\b", UfRule::TrailingSpaceOrDot),
            (r"C:\a\b.", UfRule::TrailingSpaceOrDot),
        ] {
            assert_eq!(normalize_path(raw), Err(rule), "{raw}");
        }
    }

    #[test]
    fn length_counts_utf16_units() {
        let ok = format!(r"C:\{}", "a".repeat(256));
        assert_eq!(normalize_path(&ok), Ok(ok.clone()));
        let long = format!(r"C:\{}", "a".repeat(257));
        assert_eq!(normalize_path(&long), Err(UfRule::TooLong));
        let emoji_ok = format!(r"C:\{}😀", "a".repeat(254));
        assert_eq!(normalize_path(&emoji_ok), Ok(emoji_ok.clone()));
        let emoji_long = format!(r"C:\{}😀", "a".repeat(255));
        assert_eq!(normalize_path(&emoji_long), Err(UfRule::TooLong));
    }

    #[test]
    fn keys_ignore_case_and_inside_needs_a_separator() {
        assert!(same_path(r"C:\Users\Me", r"c:\users\me"));
        assert!(same_path(r"D:\x\", r"d:\X"));
        assert!(is_inside(r"D:\Music\a", r"D:\Music"));
        assert!(!is_inside(r"D:\Music", r"D:\Mus"));
        assert!(!is_inside(r"D:\Music", r"D:\Music"));
        assert!(is_inside(r"D:\x", r"D:\"));
        assert!(!is_inside(r"D:\", r"D:\"));
        assert_eq!(drive_root_of(r"d:\a\b"), r"D:\");
    }

    #[test]
    fn final_forms() {
        assert_eq!(final_form(r"\\?\C:\x"), FinalForm::Local(r"C:\x".into()));
        assert_eq!(final_form(r"\\?\UNC\srv\share\x"), FinalForm::Network);
        assert_eq!(final_form(r"\\srv\share"), FinalForm::Network);
        assert_eq!(
            final_form(r"\\?\Volume{0b4c0000-0000-0000-0000-000000000000}\x"),
            FinalForm::Other
        );
        assert_eq!(final_form(r"C:\x"), FinalForm::Local(r"C:\x".into()));
    }
}

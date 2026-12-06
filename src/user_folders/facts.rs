//! What the engine learns from the system about paths and policy, as plain
//! data the pure rules read (spec 5.3 and 5.4).

use super::path_key;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKind {
    Dir,
    NotDir,
    Missing,
    /// The drive is neither fixed nor removable, so the path was not
    /// probed.
    NotProbed,
    Unreadable(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathFacts {
    pub kind: PathKind,
    pub drive: u32,
    pub volume_root: Option<String>,
    /// The raw `canonicalize` output.
    pub final_path: Option<String>,
}

/// Locations a folder must not be (or sit inside).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    pub profile: String,
    pub protected: Vec<String>,
    pub onedrive: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PolicyState {
    pub personal_dir_change_disabled: bool,
    pub kfm_block_opt_out: bool,
}

/// Why Windows or an organisation controls a folder's location.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UfLock {
    OneDrive { by_policy: bool },
    Network,
}

/// SkyDrive first, then the environment values; empty values and
/// duplicates (by `path_key`) are dropped.
pub fn onedrive_folders(skydrive: Option<String>, env: &[Option<String>]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for value in std::iter::once(&skydrive).chain(env) {
        let Some(v) = value.as_deref().filter(|v| !v.is_empty()) else {
            continue;
        };
        if !out.iter().any(|o| path_key(o) == path_key(v)) {
            out.push(v.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onedrive_folders_dedupe_and_skip_empty() {
        let got = onedrive_folders(
            Some(r"C:\Users\U\OneDrive".into()),
            &[
                Some(r"C:\Users\U\OneDrive\".into()),
                Some(String::new()),
                None,
                Some(r"C:\Users\U\OneDrive - Contoso".into()),
            ],
        );
        assert_eq!(
            got,
            [r"C:\Users\U\OneDrive", r"C:\Users\U\OneDrive - Contoso"]
        );
    }
}

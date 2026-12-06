//! The snapshot store (`user-folders-backups.json`) and the `.reg` net taken
//! before every Apply (spec 5.11).

use crate::backups::RegTarget;
use crate::models::app_data_dir;
use crate::persist::LoadError;
use crate::sysparams::{export_values, SnapshotStore};
use std::path::{Path, PathBuf};

/// Original paths, per user then per `UfId::key`.
pub type UfBackupStore = SnapshotStore<String>;

pub fn default_uf_store_path() -> PathBuf {
    app_data_dir().join("user-folders-backups.json")
}

pub fn load_uf_store(path: &Path) -> Result<UfBackupStore, LoadError> {
    crate::persist::load_json(path)
}

/// Atomic save. The error is the bare cause.
pub fn save_uf_store(store: &UfBackupStore, path: &Path) -> Result<(), String> {
    crate::persist::save_json(store, path)
}

pub const USER_SHELL_FOLDERS_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders";
pub const SHELL_FOLDERS_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders";

/// Exports the values directly in `User Shell Folders` and `Shell Folders`
/// (never a subkey, never a key delete line; a missing key is skipped) to
/// `<reg_dir>\<file_stamp>-user-folders.reg`. Read only. The error is the
/// bare cause.
pub fn export_user_folders(source: &RegTarget, reg_dir: &Path) -> Result<PathBuf, String> {
    export_values(
        source,
        &[USER_SHELL_FOLDERS_KEY, SHELL_FOLDERS_KEY],
        reg_dir,
        "user-folders",
    )
}

#[cfg(test)]
pub(crate) mod test_support {
    pub(crate) use crate::sysparams::test_support::Fixture;
    use std::path::PathBuf;
    use winreg::enums::REG_EXPAND_SZ;
    use winreg::RegValue;

    pub(crate) const USER: &str = "TEST\\user";

    fn expand(text: &str) -> RegValue {
        let bytes: Vec<u8> = text
            .encode_utf16()
            .chain(Some(0))
            .flat_map(u16::to_le_bytes)
            .collect();
        RegValue {
            vtype: REG_EXPAND_SZ,
            bytes,
        }
    }

    fn seed_user_shell_folders(f: &Fixture) {
        let usf = f.key(super::USER_SHELL_FOLDERS_KEY);
        usf.set_raw_value("Personal", &expand(r"%USERPROFILE%\Documents"))
            .unwrap();
        usf.set_raw_value(
            "{374DE290-123F-4565-9164-39C4925E467B}",
            &expand(r"%USERPROFILE%\Downloads"),
        )
        .unwrap();
    }

    /// `User Shell Folders` with two expandable values and a subkey the net
    /// leaves out, plus `Shell Folders` with the resolved `Personal`.
    pub(crate) fn fixture() -> Fixture {
        let f = Fixture::new();
        seed_user_shell_folders(&f);
        f.key(&format!(r"{}\Sub", super::USER_SHELL_FOLDERS_KEY))
            .set_value("X", &"y")
            .unwrap();
        f.key(super::SHELL_FOLDERS_KEY)
            .set_value("Personal", &r"C:\Users\Demo\Documents")
            .unwrap();
        f
    }

    /// Like [`fixture`] but with no `Shell Folders` key.
    pub(crate) fn bare_fixture() -> Fixture {
        let f = Fixture::new();
        seed_user_shell_folders(&f);
        f
    }

    pub(crate) fn store_path(f: &Fixture) -> PathBuf {
        f.tmp.join("user-folders-backups.json")
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::{bare_fixture, fixture, store_path, USER};
    use super::*;

    fn utf16_file(path: &Path) -> String {
        let bytes = std::fs::read(path).unwrap();
        assert_eq!(&bytes[..2], &[0xFF, 0xFE], "UTF-16LE BOM");
        let (pairs, rest) = bytes[2..].as_chunks::<2>();
        assert!(rest.is_empty());
        let units: Vec<u16> = pairs.iter().map(|&p| u16::from_le_bytes(p)).collect();
        String::from_utf16(&units).unwrap()
    }

    #[test]
    fn the_store_has_the_spec_shape() {
        let f = fixture();
        assert_eq!(
            load_uf_store(&f.tmp.join("none.json")).unwrap(),
            UfBackupStore::default()
        );
        let mut store = UfBackupStore::default();
        store.record_first(USER, "downloads", "x", r"C:\Users\U\Downloads".into());
        assert_eq!(
            serde_json::to_string(&store).unwrap(),
            r#"{"users":{"TEST\\user":{"downloads":{"timestamp":"x","value":"C:\\Users\\U\\Downloads"}}}}"#
        );
        save_uf_store(&store, &store_path(&f)).unwrap();
        assert_eq!(load_uf_store(&store_path(&f)).unwrap(), store);
        assert!(default_uf_store_path().ends_with("user-folders-backups.json"));
    }

    #[test]
    fn the_reg_net_exports_both_keys_direct_values() {
        let f = fixture();

        let file = export_user_folders(&f.source, &f.reg_dir()).unwrap();

        assert_eq!(f.reg_files(), std::slice::from_ref(&file));
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.ends_with("-user-folders.reg"), "{name}");
        let text = utf16_file(&file);
        assert!(text.contains(r"\User Shell Folders]"), "{text}");
        assert!(text.contains(r#""Personal""#), "{text}");
        assert!(
            text.contains(r#""{374DE290-123F-4565-9164-39C4925E467B}""#),
            "{text}"
        );
        assert!(text.contains(r"\Shell Folders]"), "{text}");
        assert!(!text.contains(r"Sub]"), "{text}");
        assert!(!text.contains(r#""X""#), "{text}");
        assert!(!text.contains("[-"), "{text}");
    }

    #[test]
    fn a_missing_shell_folders_key_is_skipped() {
        let f = bare_fixture();

        let file = export_user_folders(&f.source, &f.reg_dir()).unwrap();

        let text = utf16_file(&file);
        assert!(text.contains(r"\User Shell Folders]"), "{text}");
        assert!(!text.contains(r"\Shell Folders]"), "{text}");
    }
}

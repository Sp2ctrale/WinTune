//! The snapshot store (`accessibility-keys-backups.json`) and the `.reg` net
//! taken before every Apply (spec 5.11).

use super::AkValue;
use crate::backups::RegTarget;
use crate::models::app_data_dir;
use crate::persist::LoadError;
use crate::sysparams::{export_values, SnapshotStore};
use std::path::{Path, PathBuf};

/// Original values, per user then per `AkId::key`.
pub type AkBackupStore = SnapshotStore<AkValue>;

pub fn default_ak_store_path() -> PathBuf {
    app_data_dir().join("accessibility-keys-backups.json")
}

pub fn load_ak_store(path: &Path) -> Result<AkBackupStore, LoadError> {
    crate::persist::load_json(path)
}

/// Atomic save. The error is the bare cause.
pub fn save_ak_store(store: &AkBackupStore, path: &Path) -> Result<(), String> {
    crate::persist::save_json(store, path)
}

/// The keys whose own values the `.reg` net exports.
pub const ACCESSIBILITY_KEYS: [&str; 6] = [
    r"Control Panel\Accessibility",
    r"Control Panel\Accessibility\StickyKeys",
    r"Control Panel\Accessibility\Keyboard Response",
    r"Control Panel\Accessibility\ToggleKeys",
    r"Control Panel\Accessibility\MouseKeys",
    r"Control Panel\Desktop",
];

/// Exports the values directly in each of [`ACCESSIBILITY_KEYS`] (never
/// another subkey, never a key delete line) to
/// `<reg_dir>\<file_stamp>-accessibility-keys.reg`. Read only. The error is
/// the bare cause.
pub fn export_accessibility(source: &RegTarget, reg_dir: &Path) -> Result<PathBuf, String> {
    export_values(source, &ACCESSIBILITY_KEYS, reg_dir, "accessibility-keys")
}

#[cfg(test)]
pub(crate) mod test_support {
    pub(crate) use crate::sysparams::test_support::Fixture;
    use std::path::PathBuf;

    #[allow(
        dead_code,
        reason = "used by the apply and restore tests of later tasks"
    )]
    pub(crate) const USER: &str = "TEST\\user";

    /// The shared sandbox, seeded with the six keys; `HighContrast` (which
    /// the net leaves out) sits beside them.
    pub(crate) fn fixture() -> Fixture {
        let f = Fixture::new();
        f.key(r"Control Panel\Accessibility")
            .set_value("MessageDuration", &"5")
            .unwrap();
        for (sub, flags) in [
            ("StickyKeys", "510"),
            ("Keyboard Response", "126"),
            ("ToggleKeys", "62"),
            ("MouseKeys", "62"),
            ("HighContrast", "126"),
        ] {
            f.key(&format!(r"Control Panel\Accessibility\{sub}"))
                .set_value("Flags", &flags)
                .unwrap();
        }
        f.key(r"Control Panel\Desktop")
            .set_raw_value(
                "UserPreferencesMask",
                &winreg::RegValue {
                    vtype: winreg::enums::REG_BINARY,
                    bytes: vec![0x9E, 0x3E, 0x07, 0x80, 0x12, 0x00, 0x00, 0x00],
                },
            )
            .unwrap();
        f
    }

    pub(crate) fn store_path(f: &Fixture) -> PathBuf {
        f.tmp.join("accessibility-keys-backups.json")
    }

    /// Everything under the sandbox `Control Panel\Accessibility`.
    pub(crate) fn accessibility(f: &Fixture) -> crate::regsnap::RegistryKeySnapshot {
        crate::regsnap::snapshot_key(&f.sb.root, &f.source.path(r"Control Panel\Accessibility"))
            .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::{accessibility, fixture, store_path};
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
            load_ak_store(&f.tmp.join("none.json")).unwrap(),
            AkBackupStore::default()
        );
        let mut store = AkBackupStore::default();
        store.record_first("U", "sticky_shortcut", "x", AkValue::Flag(true));
        assert_eq!(
            serde_json::to_string(&store).unwrap(),
            r#"{"users":{"U":{"sticky_shortcut":{"timestamp":"x","value":{"kind":"Flag","data":true}}}}}"#
        );
        save_ak_store(&store, &store_path(&f)).unwrap();
        assert_eq!(load_ak_store(&store_path(&f)).unwrap(), store);
        assert!(default_ak_store_path().ends_with("accessibility-keys-backups.json"));
    }

    #[test]
    fn the_reg_net_exports_the_six_keys_own_values() {
        let f = fixture();
        let before = accessibility(&f);

        let file = export_accessibility(&f.source, &f.reg_dir()).unwrap();

        assert_eq!(f.reg_files(), std::slice::from_ref(&file));
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.ends_with("-accessibility-keys.reg"), "{name}");
        let text = utf16_file(&file);
        assert!(text.contains(r#""MessageDuration"="5""#), "{text}");
        assert!(text.contains(r"\Accessibility\StickyKeys]"), "{text}");
        assert!(text.contains(r#""Flags"="510""#), "{text}");
        assert!(
            text.contains(r"\Accessibility\Keyboard Response]"),
            "{text}"
        );
        assert!(text.contains(r"\Accessibility\ToggleKeys]"), "{text}");
        assert!(text.contains(r"\Accessibility\MouseKeys]"), "{text}");
        assert!(text.contains(r#""UserPreferencesMask""#), "{text}");
        assert!(!text.contains("HighContrast"), "{text}");
        assert!(!text.contains("[-"), "{text}");
        assert_eq!(accessibility(&f), before);
    }
}

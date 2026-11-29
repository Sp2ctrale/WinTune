//! The snapshot store (`region-formats-backups.json`) and the `.reg` net
//! taken before every Apply (spec 5.6).

use crate::backups::RegTarget;
use crate::models::app_data_dir;
use crate::persist::LoadError;
use crate::sysparams::{export_values, SnapshotStore};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// One original: the text of the setting and the locale it was read under.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionOriginal {
    pub value: String,
    pub locale: String,
}

/// Original values, per user then per `RegionId::key`.
pub type RfBackupStore = SnapshotStore<RegionOriginal>;

pub fn default_rf_store_path() -> PathBuf {
    app_data_dir().join("region-formats-backups.json")
}

pub fn load_rf_store(path: &Path) -> Result<RfBackupStore, LoadError> {
    crate::persist::load_json(path)
}

/// Atomic save. The error is the bare cause.
pub fn save_rf_store(store: &RfBackupStore, path: &Path) -> Result<(), String> {
    crate::persist::save_json(store, path)
}

/// The key whose values the `.reg` net exports (spec 5.6).
pub const INTERNATIONAL_KEY: &str = r"Control Panel\International";

/// Exports every value directly in [`INTERNATIONAL_KEY`] (never a subkey such
/// as `Geo`, never a key delete line) to
/// `<reg_dir>\<file_stamp>-region-formats.reg`. Read only. The error is the
/// bare cause.
pub fn export_international(source: &RegTarget, reg_dir: &Path) -> Result<PathBuf, String> {
    export_values(source, &[INTERNATIONAL_KEY], reg_dir, "region-formats")
}

#[cfg(test)]
pub(crate) mod test_support {
    pub(crate) use crate::sysparams::test_support::Fixture;
    use std::path::PathBuf;

    pub(crate) const USER: &str = "TEST\\user";

    /// The shared sandbox, seeded: `Control Panel\International` holds
    /// `Locale`, `LocaleName` and `sShortDate`; its subkey `Geo` (which the
    /// net leaves out) holds `Nation`.
    pub(crate) fn fixture() -> Fixture {
        let f = Fixture::new();
        let intl = f.key(r"Control Panel\International");
        intl.set_value("Locale", &"0000040C").unwrap();
        intl.set_value("LocaleName", &"fr-FR").unwrap();
        intl.set_value("sShortDate", &"dd/MM/yyyy").unwrap();
        f.key(r"Control Panel\International\Geo")
            .set_value("Nation", &"84")
            .unwrap();
        f
    }

    pub(crate) fn store_path(f: &Fixture) -> PathBuf {
        f.tmp.join("region-formats-backups.json")
    }

    /// Everything under the sandbox `Control Panel\International`.
    pub(crate) fn international(f: &Fixture) -> crate::regsnap::RegistryKeySnapshot {
        crate::regsnap::snapshot_key(&f.sb.root, &f.source.path(r"Control Panel\International"))
            .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::{fixture, international, store_path};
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
    fn the_region_store_has_the_spec_shape() {
        let f = fixture();
        assert_eq!(
            load_rf_store(&f.tmp.join("none.json")).unwrap(),
            RfBackupStore::default()
        );
        let mut store = RfBackupStore::default();
        store.record_first(
            "U",
            "short_date",
            "x",
            RegionOriginal {
                value: "dd/MM/yyyy".into(),
                locale: "fr-FR".into(),
            },
        );
        assert_eq!(
            serde_json::to_string(&store).unwrap(),
            r#"{"users":{"U":{"short_date":{"timestamp":"x","value":{"value":"dd/MM/yyyy","locale":"fr-FR"}}}}}"#
        );
        save_rf_store(&store, &store_path(&f)).unwrap();
        assert_eq!(load_rf_store(&store_path(&f)).unwrap(), store);
        assert!(default_rf_store_path().ends_with("region-formats-backups.json"));
    }

    #[test]
    fn the_reg_net_exports_the_international_values_only() {
        let f = fixture();
        let before = international(&f);

        let file = export_international(&f.source, &f.reg_dir()).unwrap();

        assert_eq!(f.reg_files(), std::slice::from_ref(&file));
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.ends_with("-region-formats.reg"), "{name}");
        let text = utf16_file(&file);
        assert!(text.contains(r#""sShortDate"="dd/MM/yyyy""#), "{text}");
        assert!(text.contains(r#""LocaleName"="fr-FR""#), "{text}");
        assert!(!text.contains("Geo"), "{text}");
        assert!(!text.contains("Nation"), "{text}");
        assert!(!text.contains("[-"), "{text}");
        assert_eq!(international(&f), before);
    }
}

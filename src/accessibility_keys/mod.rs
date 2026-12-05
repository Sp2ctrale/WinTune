//! Accessibility keys: the Sticky Keys, Filter Keys, Toggle Keys and Mouse
//! Keys options, plus keyboard cues and the notification time, that Windows
//! keeps for the signed-in user.
//!
//! Hard rule: WinTune never writes `HKCU\Control Panel\Accessibility`; only
//! `SystemParametersInfoW` changes these settings (the registry is read for
//! the `.reg` backup only).

mod backend;
mod blocks;
mod catalog;
mod engine;
mod store;
mod validate;

pub use backend::{AccessKeysApi, ApiError, SpiAccessKeys};
#[cfg(test)]
pub(crate) use backend::{AkCall, FakeAccessKeys};
pub use blocks::*;
pub use catalog::*;
pub use engine::*;
pub use store::*;
pub use validate::*;

#[cfg(test)]
mod tests {
    use super::*;

    /// The `## Accessibility keys` section of `doc`, up to the next `## `
    /// heading: other sections name `Control Panel` keys and backup files
    /// too. The checkout may end lines with CRLF.
    fn ak_section(doc: &str) -> &str {
        let start = doc
            .find("\n## Accessibility keys\n")
            .or_else(|| doc.find("\n## Accessibility keys\r\n"))
            .expect("no `## Accessibility keys` section");
        let body = &doc[start + 1..];
        let end = body[3..].find("\n## ").map_or(body.len(), |i| i + 4);
        &body[..end]
    }

    /// Whether the Accessibility keys section of `doc` names every setting
    /// id, every SET action in uppercase hex, every row bit, the six keys
    /// of the `.reg` net, the store file, the API call, the flag and the
    /// pre-merge checklist. The first missing text, if any.
    fn first_missing(doc: &str) -> Option<String> {
        let section = ak_section(doc);
        let mut wanted: Vec<String> = AkId::ALL
            .iter()
            .map(|id| format!("`{}`", id.key()))
            .collect();
        wanted.extend(
            Block::ALL
                .iter()
                .map(|b| format!("0x{:04X}", b.set_action())),
        );
        wanted.extend(
            AkId::ALL
                .iter()
                .filter_map(|id| id.bit())
                .map(|bit| format!("0x{bit:08X}")),
        );
        wanted.extend(
            ACCESSIBILITY_KEYS
                .iter()
                .map(|key| format!("`HKCU\\{key}`")),
        );
        for text in [
            "`accessibility-keys-backups.json`",
            "`SystemParametersInfoW`",
            "`SPIF_UPDATEINIFILE`",
            "Pre-merge checklist (Accessibility keys)",
        ] {
            wanted.push(text.to_string());
        }
        wanted
            .into_iter()
            .find(|text| !section.contains(text.as_str()))
    }

    /// The reference page's Accessibility keys section must name everything
    /// `first_missing` checks, so the tables and the catalog cannot drift
    /// apart.
    #[test]
    fn the_registry_reference_names_every_accessibility_setting() {
        let doc = include_str!("../../docs/registry-reference.md");
        assert_eq!(first_missing(doc), None, "registry-reference.md lacks it");
    }

    /// The check reads only the Accessibility keys section, and it fails
    /// when an id is missing from the table there.
    #[test]
    fn the_drift_check_reads_only_the_accessibility_keys_section() {
        let doc = include_str!("../../docs/registry-reference.md");
        let section = ak_section(doc);
        assert!(section.starts_with("## Accessibility keys"));
        assert!(
            !section[3..].contains("\n## "),
            "runs into the next section"
        );
        assert!(section.contains("Pre-merge checklist (Accessibility keys)"));

        // An id gone from the table, even if a section before it names it.
        let key = format!("`{}`", AkId::MouseSpeed.key());
        let without = section.replace(&key, "`gone`");
        let doc = format!("# Doc\n\n## Visual effects\n\n{key}\n\n{without}");
        assert!(doc.contains(&key), "a whole-page check would miss it");
        assert_eq!(first_missing(&doc), Some(key));

        // A registry key gone from the section, even if another names it.
        let reg = format!("`HKCU\\{}`", ACCESSIBILITY_KEYS[3]);
        let without = section.replace(&reg, "`gone`");
        let doc = format!("# Doc\n\n## Region formats\n\n{reg}\n\n{without}");
        assert_eq!(first_missing(&doc), Some(reg));
    }

    /// The slice ends at the next `## ` heading with LF and CRLF endings.
    #[test]
    fn the_section_slice_is_crlf_aware() {
        for nl in ["\n", "\r\n"] {
            let doc = [
                "# Doc",
                "## Accessibility keys",
                "`sticky_keys`",
                "## Next",
                "x",
            ]
            .join(nl);
            let section = ak_section(&doc);
            assert!(section.starts_with("## Accessibility keys"), "{section:?}");
            assert!(section.contains("`sticky_keys`"), "{section:?}");
            assert!(!section.contains("## Next"), "{section:?}");
        }
    }
}

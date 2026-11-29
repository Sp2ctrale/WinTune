//! Region formats: the 22 per-user number, date, time and currency formats
//! Windows keeps for the signed-in user (short date, decimal symbol, ...).
//!
//! Hard rule: WinTune never writes `HKCU\Control Panel\International`. The
//! values live there, but only `SetLocaleInfoW` changes these values (and
//! tells running programs); the registry is read for the `.reg` backup only.

mod backend;
mod catalog;
mod engine;
mod samples;
mod store;
mod validate;

pub use backend::*;
pub use catalog::*;
pub use engine::*;
pub use samples::*;
pub use store::*;
pub use validate::*;

#[cfg(test)]
mod tests {
    use super::*;

    /// The `## Region formats` section of `doc`, up to the next `## `
    /// heading: other sections name `Control Panel` keys and backup files
    /// too. The checkout may end lines with CRLF.
    fn rf_section(doc: &str) -> &str {
        let start = doc
            .find("\n## Region formats\n")
            .or_else(|| doc.find("\n## Region formats\r\n"))
            .expect("no `## Region formats` section");
        let body = &doc[start + 1..];
        let end = body[3..].find("\n## ").map_or(body.len(), |i| i + 4);
        &body[..end]
    }

    /// Whether the Region formats section of `doc` names every format id,
    /// every `LCTYPE` in the table's uppercase hex, the backing key, the
    /// store file, the two calls, the flag and the pre-merge checklist. The first
    /// missing text, if any.
    fn first_missing(doc: &str) -> Option<String> {
        let section = rf_section(doc);
        let mut wanted: Vec<String> = RegionId::ALL
            .iter()
            .map(|id| format!("`{}`", id.key()))
            .collect();
        wanted.extend(RF_DESCRIPTORS.iter().map(|d| format!("0x{:04X}", d.lctype)));
        wanted.push(format!("`HKCU\\{INTERNATIONAL_KEY}`"));
        for text in [
            "`region-formats-backups.json`",
            "`SetLocaleInfoW`",
            "`GetLocaleInfoEx`",
            "`LOCALE_NOUSEROVERRIDE`",
            "Pre-merge checklist (Region formats)",
        ] {
            wanted.push(text.to_string());
        }
        wanted
            .into_iter()
            .find(|text| !section.contains(text.as_str()))
    }

    /// The reference page's Region formats section must name everything
    /// `first_missing` checks, so the table and the catalog cannot drift
    /// apart.
    #[test]
    fn the_registry_reference_names_every_region_format() {
        let doc = include_str!("../../docs/registry-reference.md");
        assert_eq!(first_missing(doc), None, "registry-reference.md lacks it");
    }

    /// The check reads only the Region formats section, and it fails when
    /// an id is missing from the table there.
    #[test]
    fn the_drift_check_reads_only_the_region_formats_section() {
        let doc = include_str!("../../docs/registry-reference.md");
        let section = rf_section(doc);
        assert!(section.starts_with("## Region formats"));
        assert!(
            !section[3..].contains("\n## "),
            "runs into the next section"
        );
        assert!(section.contains("Pre-merge checklist (Region formats)"));

        // An id gone from the table, even if a section before it names it.
        let key = format!("`{}`", RegionId::ListSeparator.key());
        let without = section.replace(&key, "`gone`");
        let doc = format!("# Doc\n\n## Visual effects\n\n{key}\n\n{without}");
        assert!(doc.contains(&key), "a whole-page check would miss it");
        assert_eq!(first_missing(&doc), Some(key));
    }

    /// The slice ends at the next `## ` heading with LF and CRLF endings.
    #[test]
    fn the_section_slice_is_crlf_aware() {
        for nl in ["\n", "\r\n"] {
            let doc = ["# Doc", "## Region formats", "`short_date`", "## Next", "x"].join(nl);
            let section = rf_section(&doc);
            assert!(section.starts_with("## Region formats"), "{section:?}");
            assert!(section.contains("`short_date`"), "{section:?}");
            assert!(!section.contains("## Next"), "{section:?}");
        }
    }
}

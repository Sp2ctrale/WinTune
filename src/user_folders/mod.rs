//! User folders: where Windows keeps Desktop, Documents, Downloads, Music,
//! Pictures and Videos for the signed-in user.
//!
//! Hard rule: WinTune never writes `User Shell Folders` or `Shell Folders`;
//! only `SHSetKnownFolderPath` changes these locations, and files are never
//! moved.

mod backend;
mod catalog;
mod engine;
mod facts;
#[cfg(test)]
mod fake;
mod issues;
mod paths;
mod pending;
mod policy;
mod restore;
mod steps;
mod store;
mod validate;

pub use backend::*;
pub use catalog::*;
pub use engine::*;
pub use facts::*;
#[cfg(test)]
pub(crate) use fake::*;
pub use issues::*;
pub use paths::*;
pub use pending::*;
pub use policy::*;
pub use restore::*;
pub use steps::*;
pub use store::*;
pub use validate::*;
#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Shell::{
        FOLDERID_LocalAppData, FOLDERID_Profile, FOLDERID_ProgramData, FOLDERID_ProgramFiles,
        FOLDERID_ProgramFilesX86, FOLDERID_RoamingAppData, FOLDERID_SkyDrive, FOLDERID_Windows,
    };

    /// The `## User folders` section of `doc`, up to the next `## ` heading:
    /// other sections name `User Shell Folders` values and backup files too.
    /// The checkout may end lines with CRLF.
    fn uf_section(doc: &str) -> &str {
        let start = doc
            .find("\n## User folders\n")
            .or_else(|| doc.find("\n## User folders\r\n"))
            .expect("no `## User folders` section");
        let body = &doc[start + 1..];
        let end = body[3..].find("\n## ").map_or(body.len(), |i| i + 4);
        &body[..end]
    }

    /// Whether the User folders section of `doc` names every folder id, its
    /// GUID in braces and upper case, its `User Shell Folders` value name,
    /// the eight place GUIDs, the two registry keys of the `.reg` net, the
    /// four flags, the store file, the three API names, the two policy
    /// values, the pre-merge checklist title and its items 1 to 16. The first
    /// missing text, if any.
    fn first_missing(doc: &str) -> Option<String> {
        let section = uf_section(doc);
        let mut wanted: Vec<String> = UfId::ALL
            .iter()
            .map(|id| format!("`{}`", id.key()))
            .collect();
        wanted.extend(UfId::ALL.iter().map(|id| guid_string(&id.guid())));
        wanted.extend(UfId::ALL.iter().map(|id| format!("`{}`", id.value_name())));
        wanted.extend(
            [
                &FOLDERID_Profile,
                &FOLDERID_Windows,
                &FOLDERID_ProgramFiles,
                &FOLDERID_ProgramFilesX86,
                &FOLDERID_ProgramData,
                &FOLDERID_RoamingAppData,
                &FOLDERID_LocalAppData,
                &FOLDERID_SkyDrive,
            ]
            .map(guid_string),
        );
        wanted.push(format!("`HKCU\\{USER_SHELL_FOLDERS_KEY}`"));
        wanted.push(format!("`HKCU\\{SHELL_FOLDERS_KEY}`"));
        for text in [
            "`KF_FLAG_DONT_VERIFY`",
            "`KF_FLAG_NOT_PARENT_RELATIVE`",
            "`KF_FLAG_CREATE`",
            "`KF_FLAG_DONT_UNEXPAND`",
            "`user-folders-backups.json`",
            "`SHSetKnownFolderPath`",
            "`SHGetKnownFolderPath`",
            "`KF_FLAG_DEFAULT_PATH`",
            "`DisablePersonalDirChange`",
            "`KFMBlockOptOut`",
            "Pre-merge checklist (User folders)",
        ] {
            wanted.push(text.to_string());
        }
        wanted.extend((1..=16).map(|n| format!("- [ ] {n}.")));
        wanted
            .into_iter()
            .find(|text| !section.contains(text.as_str()))
    }

    /// The reference page's User folders section must name everything
    /// `first_missing` checks, so the tables and the catalog cannot drift
    /// apart.
    #[test]
    fn the_registry_reference_names_every_user_folder() {
        let doc = include_str!("../../docs/registry-reference.md");
        assert_eq!(first_missing(doc), None, "registry-reference.md lacks it");
    }

    /// The check reads only the User folders section, and it fails when an
    /// id, a GUID or a registry key is missing from the section.
    #[test]
    fn the_drift_check_reads_only_the_user_folders_section() {
        let doc = include_str!("../../docs/registry-reference.md");
        let section = uf_section(doc);
        assert!(section.starts_with("## User folders"));
        assert!(
            !section[3..].contains("\n## "),
            "runs into the next section"
        );
        assert!(section.contains("Pre-merge checklist (User folders)"));

        // An id gone from the table, even if a section before it names it.
        let key = format!("`{}`", UfId::Music.key());
        let without = section.replace(&key, "`gone`");
        let doc = format!("# Doc\n\n## Accessibility keys\n\n{key}\n\n{without}");
        assert!(doc.contains(&key), "a whole-page check would miss it");
        assert_eq!(first_missing(&doc), Some(key));

        // A GUID gone from the section, even if another section names it.
        let guid = guid_string(&UfId::Pictures.guid());
        let without = section.replace(&guid, "{gone}");
        let doc = format!("# Doc\n\n## Region formats\n\n{guid}\n\n{without}");
        assert_eq!(first_missing(&doc), Some(guid));

        // The registry key gone from the section, even if another names it.
        let reg = format!("`HKCU\\{USER_SHELL_FOLDERS_KEY}`");
        let without = section.replace(&reg, "`gone`");
        let doc = format!("# Doc\n\n## Startup apps\n\n{reg}\n\n{without}");
        assert_eq!(first_missing(&doc), Some(reg));
    }

    /// The slice ends at the next `## ` heading with LF and CRLF endings.
    #[test]
    fn the_section_slice_is_crlf_aware() {
        for nl in ["\n", "\r\n"] {
            let doc = ["# Doc", "## User folders", "`desktop`", "## Next", "x"].join(nl);
            let section = uf_section(&doc);
            assert!(section.starts_with("## User folders"), "{section:?}");
            assert!(section.contains("`desktop`"), "{section:?}");
            assert!(!section.contains("## Next"), "{section:?}");
        }
    }
}

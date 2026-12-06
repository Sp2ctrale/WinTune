//! The pure catalog: the six folders in write order, their GUIDs, registry
//! value names, the flags and drive types the engine uses (spec 3.3, 3.4).

use windows_sys::core::GUID;
use windows_sys::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures,
    FOLDERID_Videos, KF_FLAG_CREATE, KF_FLAG_DEFAULT_PATH, KF_FLAG_DONT_VERIFY,
    KF_FLAG_NOT_PARENT_RELATIVE,
};

/// One of the six folders. `Ord` is catalog order, which is write order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UfId {
    Desktop,
    Documents,
    Downloads,
    Music,
    Pictures,
    Videos,
}

/// A folder with its known-folder GUID and its `User Shell Folders` value
/// name (read for the `.reg` backup only, never written).
pub struct UfDescriptor {
    pub id: UfId,
    pub guid: GUID,
    pub value_name: &'static str,
}

/// Catalog order; `UfId::guid` and `UfId::value_name` read it.
pub const UF_DESCRIPTORS: [UfDescriptor; 6] = [
    UfDescriptor {
        id: UfId::Desktop,
        guid: FOLDERID_Desktop,
        value_name: "Desktop",
    },
    UfDescriptor {
        id: UfId::Documents,
        guid: FOLDERID_Documents,
        value_name: "Personal",
    },
    UfDescriptor {
        id: UfId::Downloads,
        guid: FOLDERID_Downloads,
        value_name: "{374DE290-123F-4565-9164-39C4925E467B}",
    },
    UfDescriptor {
        id: UfId::Music,
        guid: FOLDERID_Music,
        value_name: "My Music",
    },
    UfDescriptor {
        id: UfId::Pictures,
        guid: FOLDERID_Pictures,
        value_name: "My Pictures",
    },
    UfDescriptor {
        id: UfId::Videos,
        guid: FOLDERID_Videos,
        value_name: "My Video",
    },
];

impl UfId {
    pub const ALL: [UfId; 6] = [
        UfId::Desktop,
        UfId::Documents,
        UfId::Downloads,
        UfId::Music,
        UfId::Pictures,
        UfId::Videos,
    ];

    pub fn key(self) -> &'static str {
        match self {
            UfId::Desktop => "desktop",
            UfId::Documents => "documents",
            UfId::Downloads => "downloads",
            UfId::Music => "music",
            UfId::Pictures => "pictures",
            UfId::Videos => "videos",
        }
    }

    pub fn from_key(key: &str) -> Option<UfId> {
        UfId::ALL.into_iter().find(|id| id.key() == key)
    }

    pub fn english_title(self) -> &'static str {
        self.default_leaf()
    }

    pub fn guid(self) -> GUID {
        UF_DESCRIPTORS[self as usize].guid
    }

    pub fn value_name(self) -> &'static str {
        UF_DESCRIPTORS[self as usize].value_name
    }

    /// The on-disk folder name under the profile, English whatever the
    /// Windows language (spec 3.3).
    pub fn default_leaf(self) -> &'static str {
        match self {
            UfId::Desktop => "Desktop",
            UfId::Documents => "Documents",
            UfId::Downloads => "Downloads",
            UfId::Music => "Music",
            UfId::Pictures => "Pictures",
            UfId::Videos => "Videos",
        }
    }

    /// The folders OneDrive Known Folder Move can take over.
    pub fn kfm_folder(self) -> bool {
        matches!(self, UfId::Desktop | UfId::Documents | UfId::Pictures)
    }
}

/// `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}`, upper-case hex (`GUID` has no
/// `PartialEq` or `Debug`).
pub fn guid_string(g: &GUID) -> String {
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        g.data1,
        g.data2,
        g.data3,
        g.data4[0],
        g.data4[1],
        g.data4[2],
        g.data4[3],
        g.data4[4],
        g.data4[5],
        g.data4[6],
        g.data4[7]
    )
}

/// Every read: no existence check.
pub const GET_FLAGS: u32 = KF_FLAG_DONT_VERIFY as u32;
/// The Windows default path, not relative to a parent (spec 5.7).
pub const DEFAULT_FLAGS: u32 =
    (KF_FLAG_DEFAULT_PATH | KF_FLAG_NOT_PARENT_RELATIVE | KF_FLAG_DONT_VERIFY) as u32;
/// The create GET after a reset to the Windows default (spec 5.7).
pub const CREATE_FLAGS: u32 = KF_FLAG_CREATE as u32;

/// `GetDriveTypeW` result for a fixed disk (Learn `GetDriveTypeW`; spec 5.3
/// rule 3). `Win32_System_WindowsProgramming` stays off.
pub const DRIVE_FIXED: u32 = 3;
/// `GetDriveTypeW` result for a removable disk (USB stick, SD card).
pub const DRIVE_REMOVABLE: u32 = 2;
/// `GetDriveTypeW` result for a network drive (Learn `GetDriveTypeW`).
pub const DRIVE_REMOTE: u32 = 4;

/// What the user wants for a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UfChoice {
    Folder(String),
    WindowsDefault,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UfChange {
    pub id: UfId,
    pub choice: UfChoice,
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Shell::*;

    #[test]
    fn ids_are_the_spec_table_in_order() {
        let keys: Vec<&str> = UfId::ALL.iter().map(|id| id.key()).collect();
        assert_eq!(
            keys,
            [
                "desktop",
                "documents",
                "downloads",
                "music",
                "pictures",
                "videos"
            ]
        );
        for id in UfId::ALL {
            assert_eq!(UfId::from_key(id.key()), Some(id));
        }
        assert_eq!(UfId::from_key("Desktop"), None);
        let kfm: Vec<UfId> = UfId::ALL.into_iter().filter(|i| i.kfm_folder()).collect();
        assert_eq!(kfm, [UfId::Desktop, UfId::Documents, UfId::Pictures]);
        let values: Vec<&str> = UfId::ALL.iter().map(|id| id.value_name()).collect();
        assert_eq!(
            values,
            [
                "Desktop",
                "Personal",
                "{374DE290-123F-4565-9164-39C4925E467B}",
                "My Music",
                "My Pictures",
                "My Video"
            ]
        );
        let titles: Vec<&str> = UfId::ALL.iter().map(|id| id.english_title()).collect();
        assert_eq!(
            titles,
            [
                "Desktop",
                "Documents",
                "Downloads",
                "Music",
                "Pictures",
                "Videos"
            ]
        );
        assert_eq!(UfId::Videos.default_leaf(), "Videos");
        assert!(UfId::Desktop < UfId::Videos);
    }

    #[test]
    fn each_guid_is_the_spec_text() {
        let wanted = [
            "{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}",
            "{FDD39AD0-238F-46AF-ADB4-6C85480369C7}",
            "{374DE290-123F-4565-9164-39C4925E467B}",
            "{4BD8D571-6D19-48D3-BE97-422220080E43}",
            "{33E28130-4E1E-4676-835A-98395C3BC3BB}",
            "{18989B1D-99B5-455B-841C-AB7C74E4DDFC}",
        ];
        for (id, text) in UfId::ALL.iter().zip(wanted) {
            assert_eq!(guid_string(&id.guid()), text, "{}", id.key());
        }
        let others = [
            (&FOLDERID_Profile, "{5E6C858F-0E22-4760-9AFE-EA3317B67173}"),
            (&FOLDERID_Windows, "{F38BF404-1D43-42F2-9305-67DE0B28FC23}"),
            (
                &FOLDERID_ProgramFiles,
                "{905E63B6-C1BF-494E-B29C-65B732D3D21A}",
            ),
            (
                &FOLDERID_ProgramFilesX86,
                "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}",
            ),
            (
                &FOLDERID_ProgramData,
                "{62AB5D82-FDC1-4DC3-A9DD-070D1D495D97}",
            ),
            (
                &FOLDERID_RoamingAppData,
                "{3EB685DB-65F9-4CF6-A03A-E3EF65729F3D}",
            ),
            (
                &FOLDERID_LocalAppData,
                "{F1B32785-6FBA-4FCF-9D55-7B8E7F157091}",
            ),
            (&FOLDERID_SkyDrive, "{A52BBA46-E9E1-435F-B3D9-28DAA648C0F6}"),
        ];
        for (guid, text) in others {
            assert_eq!(guid_string(guid), text);
        }
        for (i, d) in UF_DESCRIPTORS.iter().enumerate() {
            assert_eq!(d.id, UfId::ALL[i]);
        }
    }

    #[test]
    fn flag_values_are_the_documented_ones() {
        assert_eq!(KF_FLAG_DEFAULT_PATH as u32, 0x400);
        assert_eq!(KF_FLAG_NOT_PARENT_RELATIVE as u32, 0x200);
        assert_eq!(KF_FLAG_DONT_UNEXPAND as u32, 0x2000);
        assert_eq!(KF_FLAG_DONT_VERIFY as u32, 0x4000);
        assert_eq!(KF_FLAG_CREATE as u32, 0x8000);
        assert_eq!(GET_FLAGS, 0x4000);
        assert_eq!(DEFAULT_FLAGS, 0x4600);
        assert_eq!(CREATE_FLAGS, 0x8000);
        assert_eq!(DRIVE_FIXED, 3);
        assert_eq!(DRIVE_REMOVABLE, 2);
        assert_eq!(DRIVE_REMOTE, 4);
    }
}

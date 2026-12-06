//! The two policies that lock folder locations (spec 3.6, 5.4, ruling R8):
//! read with `KEY_READ` only, on injectable targets.

use super::PolicyState;
use crate::backups::RegTarget;
use crate::sysparams::ApiError;
use winreg::enums::{RegType, KEY_READ};
use winreg::RegValue;

/// HKCU: "Prohibit User from manually redirecting Profile Folders".
pub const POLICY_EXPLORER_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";
/// HKLM: OneDrive's `KFMBlockOptOut`.
pub const ONEDRIVE_POLICY_KEY: &str = r"SOFTWARE\Policies\Microsoft\OneDrive";

fn io_error(err: &std::io::Error) -> ApiError {
    ApiError {
        code: err.raw_os_error().unwrap_or(0) as u32,
    }
}

/// Whether `value` under `key` is set.
pub fn policy_flag(target: &RegTarget, key: &str, value: &str) -> Result<bool, ApiError> {
    match target
        .root
        .open_subkey_with_flags(target.path(key), KEY_READ)
    {
        Ok(k) => classify_value(k.get_raw_value(value)),
        Err(e) => classify_policy_open(&e),
    }
}

/// A failed key open: absent = not set; anything else is an error, never
/// "not set" (an unreadable key, project rule).
pub fn classify_policy_open(err: &std::io::Error) -> Result<bool, ApiError> {
    if err.kind() == std::io::ErrorKind::NotFound {
        Ok(false)
    } else {
        Err(io_error(err))
    }
}

/// A value read: absent or DWORD 0 = not set; any other DWORD, or any
/// other type or size, = set (spec 5.4 spec call: never fight a policy).
pub fn classify_value(read: std::io::Result<RegValue>) -> Result<bool, ApiError> {
    match read {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(io_error(&e)),
        Ok(v) => match (&v.vtype, <[u8; 4]>::try_from(v.bytes.as_slice())) {
            (RegType::REG_DWORD, Ok(bytes)) => Ok(u32::from_le_bytes(bytes) != 0),
            _ => Ok(true),
        },
    }
}

/// `DisablePersonalDirChange` under HKCU and `KFMBlockOptOut` under HKLM;
/// the first error wins.
pub fn read_policy(hkcu: &RegTarget, hklm: &RegTarget) -> Result<PolicyState, ApiError> {
    Ok(PolicyState {
        personal_dir_change_disabled: policy_flag(
            hkcu,
            POLICY_EXPLORER_KEY,
            "DisablePersonalDirChange",
        )?,
        kfm_block_opt_out: policy_flag(hklm, ONEDRIVE_POLICY_KEY, "KFMBlockOptOut")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysparams::test_support::Fixture;
    use crate::user_folders::PolicyState;
    use std::io;
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    /// The sandbox HKCU, and a sandbox key standing for HKLM.
    fn targets(f: &Fixture) -> RegTarget {
        RegTarget {
            root: RegKey::predef(HKEY_CURRENT_USER),
            root_name: "HKEY_LOCAL_MACHINE".into(),
            base: f.sb.key("HKLM"),
        }
    }

    fn hklm_key(f: &Fixture, hklm: &RegTarget, rel: &str) -> RegKey {
        f.sb.root.create_subkey(hklm.path(rel)).unwrap().0
    }

    #[test]
    fn no_key_and_no_value_mean_not_set() {
        let f = Fixture::new();
        let hklm = targets(&f);
        assert_eq!(read_policy(&f.source, &hklm), Ok(PolicyState::default()));
        f.key(POLICY_EXPLORER_KEY);
        hklm_key(&f, &hklm, ONEDRIVE_POLICY_KEY);
        assert_eq!(read_policy(&f.source, &hklm), Ok(PolicyState::default()));
    }

    #[test]
    fn dword_zero_is_off_anything_else_is_on() {
        let f = Fixture::new();
        let hklm = targets(&f);
        let explorer = f.key(POLICY_EXPLORER_KEY);
        let personal = |v: &dyn Fn(&RegKey)| {
            v(&explorer);
            read_policy(&f.source, &hklm)
                .unwrap()
                .personal_dir_change_disabled
        };
        let name = "DisablePersonalDirChange";
        assert!(!personal(&|k| k.set_value(name, &0u32).unwrap()));
        assert!(personal(&|k| k.set_value(name, &1u32).unwrap()));
        assert!(personal(&|k| k.set_value(name, &2u32).unwrap()));
        assert!(personal(&|k| k.set_value(name, &"0").unwrap()));

        explorer.delete_value(name).unwrap();
        hklm_key(&f, &hklm, ONEDRIVE_POLICY_KEY)
            .set_value("KFMBlockOptOut", &1u32)
            .unwrap();
        assert_eq!(
            read_policy(&f.source, &hklm),
            Ok(PolicyState {
                personal_dir_change_disabled: false,
                kfm_block_opt_out: true,
            })
        );
    }

    /// Only a 4-byte `REG_DWORD` 0 is off: zero bytes of another type or
    /// size count as set (never fight a policy).
    #[test]
    fn only_a_four_byte_dword_zero_is_off() {
        let read = |vtype: RegType, bytes: &[u8]| {
            classify_value(Ok(RegValue {
                bytes: bytes.to_vec(),
                vtype,
            }))
        };
        assert_eq!(read(RegType::REG_DWORD, &[0, 0, 0, 0]), Ok(false));
        assert_eq!(read(RegType::REG_BINARY, &[0, 0, 0, 0]), Ok(true));
        assert_eq!(read(RegType::REG_DWORD, &[0; 8]), Ok(true));
        assert_eq!(read(RegType::REG_QWORD, &[0; 8]), Ok(true));
    }

    #[test]
    fn an_unreadable_value_is_an_error() {
        assert_eq!(
            classify_value(Err(io::Error::from_raw_os_error(5))),
            Err(ApiError { code: 5 })
        );
        assert_eq!(
            classify_value(Err(io::ErrorKind::NotFound.into())),
            Ok(false)
        );
    }

    #[test]
    fn an_unreadable_key_is_an_error() {
        assert_eq!(
            classify_policy_open(&io::ErrorKind::NotFound.into()),
            Ok(false)
        );
        assert_eq!(
            classify_policy_open(&io::Error::from_raw_os_error(5)),
            Err(ApiError { code: 5 })
        );
    }
}

//! The known-folder backend: `SHGetKnownFolderPath` / `SHSetKnownFolderPath`
//! behind the `FoldersApi` trait, the COM scope they run in, the path probe
//! and the policy read (spec 5.4). The only file of the module with
//! `unsafe`.

use super::{
    drive_root_of, onedrive_folders, read_policy, PathFacts, PathKind, Places, PolicyState, UfId,
    CREATE_FLAGS, DEFAULT_FLAGS, DRIVE_FIXED, DRIVE_REMOVABLE, GET_FLAGS,
};
use crate::backups::RegTarget;
use crate::sysparams::{last_error, ApiError};
use std::marker::PhantomData;
use windows_sys::core::{GUID, PWSTR};
use windows_sys::Win32::Foundation::{
    ERROR_INVALID_DATA, ERROR_INVALID_NAME, MAX_PATH, RPC_E_CHANGED_MODE, S_FALSE, S_OK,
};
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetVolumePathNameW};
use windows_sys::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_DISABLE_OLE1DDE, COINIT_MULTITHREADED,
};
use windows_sys::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_Profile, FOLDERID_ProgramData, FOLDERID_ProgramFiles,
    FOLDERID_ProgramFilesX86, FOLDERID_RoamingAppData, FOLDERID_SkyDrive, FOLDERID_Windows,
    SHGetKnownFolderPath, SHSetKnownFolderPath,
};

pub trait FoldersApi: Send + Sync {
    /// The folder's current path (`KF_FLAG_DONT_VERIFY`).
    fn get(&self, id: UfId) -> Result<String, ApiError>;
    /// The Windows default path, independent of the parent's location.
    fn get_default(&self, id: UfId) -> Result<String, ApiError>;
    /// Redirects the folder (flags 0, NULL token). Never called by tests.
    fn set(&self, id: UfId, path: &str) -> Result<(), ApiError>;
    /// The `KF_FLAG_CREATE` GET: creates the current path when missing.
    /// Never called by tests.
    fn create_current(&self, id: UfId) -> Result<String, ApiError>;
    fn places(&self) -> Result<Places, ApiError>;
    fn policy(&self) -> Result<PolicyState, ApiError>;
    /// Only ever called on a path `normalize_path` accepted.
    fn probe(&self, path: &str) -> PathFacts;
}

/// What a `CoInitializeEx` result means for the scope: `Ok(true)` when the
/// scope must call `CoUninitialize` (S_OK, S_FALSE: every successful call
/// is balanced), `Ok(false)` when the thread already has COM in the other
/// model (enough for the known-folder calls), else the error.
pub fn com_outcome(hr: i32) -> Result<bool, ApiError> {
    match hr {
        S_OK | S_FALSE => Ok(true),
        RPC_E_CHANGED_MODE => Ok(false),
        _ => Err(ApiError { code: hr as u32 }),
    }
}

/// COM initialised (MTA) for the length of one known-folder call (spec 5.4
/// "COM scope"). Not `Send`: `CoUninitialize` must run on the thread that
/// initialised.
pub struct ComScope {
    uninit: bool,
    _thread: PhantomData<*const ()>,
}

impl ComScope {
    pub fn enter() -> Result<ComScope, ApiError> {
        // SAFETY: the reserved pointer must be NULL; the flags are the
        // documented COINIT values, cast once from i32 (ruling R12).
        let hr = unsafe {
            CoInitializeEx(
                std::ptr::null(),
                (COINIT_MULTITHREADED | COINIT_DISABLE_OLE1DDE) as u32,
            )
        };
        Ok(ComScope {
            uninit: com_outcome(hr)?,
            _thread: PhantomData,
        })
    }
}

impl Drop for ComScope {
    fn drop(&mut self) {
        if self.uninit {
            // SAFETY: balances the successful `CoInitializeEx` of `enter`,
            // on the same thread (the scope is not `Send`).
            unsafe { CoUninitialize() };
        }
    }
}

/// A string the COM task allocator gave us, freed on drop: on every path,
/// success, error or panic (E1). NULL is fine (`CoTaskMemFree` ignores it).
struct TaskMem(PWSTR);

impl Drop for TaskMem {
    fn drop(&mut self) {
        // SAFETY: the pointer is NULL or the one `SHGetKnownFolderPath`
        // returned, freed exactly once, here.
        unsafe { CoTaskMemFree(self.0 as *const core::ffi::c_void) };
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// The NUL-terminated text `set` hands to `SHSetKnownFolderPath`. An
/// interior NUL would end the string early, so Windows would redirect to
/// a prefix of the validated path: `ERROR_INVALID_NAME` instead.
fn set_text(path: &str) -> Result<Vec<u16>, ApiError> {
    if path.contains('\0') {
        return Err(ApiError {
            code: ERROR_INVALID_NAME,
        });
    }
    Ok(wide(path))
}

/// The text up to the first NUL; bad UTF-16 is `ERROR_INVALID_DATA`.
fn decode(units: &[u16]) -> Result<String, ApiError> {
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    String::from_utf16(&units[..end]).map_err(|_| ApiError {
        code: ERROR_INVALID_DATA,
    })
}

fn known_folder(guid: &GUID, flags: u32) -> Result<String, ApiError> {
    let mut p: PWSTR = std::ptr::null_mut();
    // SAFETY: `guid` is a live GUID, `p` a live out pointer; a NULL token
    // means the current user (E1).
    let hr = unsafe { SHGetKnownFolderPath(guid, flags, std::ptr::null_mut(), &mut p) };
    let mem = TaskMem(p);
    if hr < 0 {
        return Err(ApiError { code: hr as u32 });
    }
    if mem.0.is_null() {
        return Err(ApiError {
            code: ERROR_INVALID_DATA,
        });
    }
    // SAFETY: on success `mem.0` is a NUL-terminated UTF-16 string that
    // stays allocated until `mem` drops at the end of this function; the
    // scan stops at that NUL.
    let units = unsafe {
        let mut len = 0usize;
        while *mem.0.add(len) != 0 {
            len += 1;
        }
        std::slice::from_raw_parts(mem.0, len)
    };
    decode(units)
}

/// `GetDriveTypeW` of a root that ends with `\`.
fn drive_type(root: &str) -> u32 {
    let text = wide(root);
    // SAFETY: `text` is a NUL-terminated UTF-16 string that outlives the call.
    unsafe { GetDriveTypeW(text.as_ptr()) }
}

/// The volume root (mount point included) of `path`, trailing `\` kept.
fn volume_path(path: &str) -> Result<String, ApiError> {
    let text = wide(path);
    let mut buf = [0u16; MAX_PATH as usize];
    // SAFETY: `text` is NUL-terminated and outlives the call; `buf` is
    // writable for the MAX_PATH units passed as its length.
    let ok = unsafe { GetVolumePathNameW(text.as_ptr(), buf.as_mut_ptr(), MAX_PATH) };
    if ok == 0 {
        return Err(last_error());
    }
    decode(&buf)
}

/// Whether `probe` looks past the drive type (ruling R5, amended): fixed
/// and removable drives are local, so a stored original on a USB disk can
/// be checked and restored; every other type (network, CD, RAM disk,
/// unknown, no root) is `NotProbed`.
pub fn probes_drive(drive: u32) -> bool {
    matches!(drive, DRIVE_FIXED | DRIVE_REMOVABLE)
}

fn io_code(err: &std::io::Error) -> u32 {
    err.raw_os_error().unwrap_or(0) as u32
}

/// The facts of an accepted path (spec 5.4, ruling R5). The drive type of
/// `X:\` first: off a fixed or removable drive (`probes_drive`) nothing
/// else is touched. Never creates, writes or lists anything.
pub fn probe_path(path: &str) -> PathFacts {
    let drive = drive_type(&drive_root_of(path));
    let mut facts = PathFacts {
        kind: PathKind::NotProbed,
        drive,
        volume_root: None,
        final_path: None,
    };
    if !probes_drive(drive) {
        return facts;
    }
    facts.kind = match std::fs::metadata(path) {
        Ok(m) if m.is_dir() => PathKind::Dir,
        Ok(_) => PathKind::NotDir,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound || e.raw_os_error() == Some(3) => {
            PathKind::Missing
        }
        Err(e) => PathKind::Unreadable(io_code(&e)),
    };
    match volume_path(path) {
        Ok(root) => {
            facts.drive = drive_type(&root);
            facts.volume_root = Some(root);
        }
        Err(e) => facts.kind = PathKind::Unreadable(e.code),
    }
    if matches!(facts.kind, PathKind::Dir | PathKind::NotDir) {
        match std::fs::canonicalize(path).map(|p| p.into_os_string().into_string()) {
            Ok(Ok(text)) => facts.final_path = Some(text),
            Ok(Err(_)) => facts.kind = PathKind::Unreadable(ERROR_INVALID_DATA),
            Err(e) => facts.kind = PathKind::Unreadable(io_code(&e)),
        }
    }
    facts
}

/// The real backend. Only in `AppEnv::system`.
pub struct ShellFolders;

impl FoldersApi for ShellFolders {
    fn get(&self, id: UfId) -> Result<String, ApiError> {
        let _com = ComScope::enter()?;
        known_folder(&id.guid(), GET_FLAGS)
    }

    fn get_default(&self, id: UfId) -> Result<String, ApiError> {
        let _com = ComScope::enter()?;
        known_folder(&id.guid(), DEFAULT_FLAGS)
    }

    fn set(&self, id: UfId, path: &str) -> Result<(), ApiError> {
        let text = set_text(path)?;
        let _com = ComScope::enter()?;
        let guid = id.guid();
        // SAFETY: `guid` and the NUL-terminated `text` outlive the call;
        // flags 0 and a NULL token (current user) as spec 3.2 documents.
        let hr = unsafe { SHSetKnownFolderPath(&guid, 0, std::ptr::null_mut(), text.as_ptr()) };
        if hr < 0 {
            Err(ApiError { code: hr as u32 })
        } else {
            Ok(())
        }
    }

    fn create_current(&self, id: UfId) -> Result<String, ApiError> {
        let _com = ComScope::enter()?;
        known_folder(&id.guid(), CREATE_FLAGS)
    }

    fn places(&self) -> Result<Places, ApiError> {
        let _com = ComScope::enter()?;
        let profile = known_folder(&FOLDERID_Profile, GET_FLAGS)?;
        let protected = [
            FOLDERID_Windows,
            FOLDERID_ProgramFiles,
            FOLDERID_ProgramFilesX86,
            FOLDERID_ProgramData,
            FOLDERID_RoamingAppData,
            FOLDERID_LocalAppData,
        ]
        .iter()
        .map(|guid| known_folder(guid, GET_FLAGS))
        .collect::<Result<Vec<_>, _>>()?;
        let env = ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"]
            .map(|name| std::env::var(name).ok());
        let onedrive = onedrive_folders(known_folder(&FOLDERID_SkyDrive, GET_FLAGS).ok(), &env);
        Ok(Places {
            profile,
            protected,
            onedrive,
        })
    }

    fn policy(&self) -> Result<PolicyState, ApiError> {
        read_policy(&RegTarget::current_user(), &RegTarget::local_machine())
    }

    fn probe(&self, path: &str) -> PathFacts {
        probe_path(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::user_folders::{is_inside, normalize_path};
    use windows_sys::Win32::Foundation::E_OUTOFMEMORY;
    use windows_sys::Win32::System::Com::COINIT_APARTMENTTHREADED;

    #[test]
    fn a_path_with_a_nul_never_reaches_set() {
        for path in ["D:\\Data\0Evil", "\0", "D:\\Data\0"] {
            assert_eq!(set_text(path), Err(ApiError { code: 123 }), "{path:?}");
        }
        let text = set_text(r"D:\Data").unwrap();
        assert_eq!(text, wide(r"D:\Data"));
        assert_eq!(text.iter().filter(|&&u| u == 0).count(), 1);
        assert_eq!(text.last(), Some(&0));
    }

    #[test]
    fn only_fixed_and_removable_drives_are_probed() {
        assert!(probes_drive(3), "fixed");
        assert!(
            probes_drive(2),
            "removable: local, so its originals restore"
        );
        for drive in [0, 1, 4, 5, 6] {
            assert!(!probes_drive(drive), "{drive}");
        }
    }

    #[test]
    fn com_outcomes() {
        assert_eq!(com_outcome(S_OK), Ok(true));
        assert_eq!(com_outcome(S_FALSE), Ok(true));
        assert_eq!(com_outcome(RPC_E_CHANGED_MODE), Ok(false));
        assert_eq!(
            com_outcome(E_OUTOFMEMORY),
            Err(ApiError { code: 0x8007_000E })
        );
    }

    #[test]
    fn a_scope_on_an_sta_thread_is_enough() {
        std::thread::spawn(|| {
            // SAFETY: the reserved pointer is NULL and the flag is a
            // documented COINIT value; this fresh thread has no COM yet.
            let hr = unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
            assert_eq!(hr, S_OK);
            let scope = ComScope::enter().expect("an STA thread is enough");
            assert!(!scope.uninit, "the scope must not undo the STA init");
            drop(scope);
            // SAFETY: balances this thread's own successful init above.
            unsafe { CoUninitialize() };
        })
        .join()
        .unwrap();
    }

    fn unique(stem: &str) -> String {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        format!("wintune-uf-{stem}-{}-{nanos}", std::process::id())
    }

    /// The one real test (spec 7.1): reads only. Never `set`, never
    /// `create_current`.
    #[test]
    fn every_real_read_succeeds() {
        let api = ShellFolders;
        let places = api.places().expect("places");
        assert_eq!(places.protected.len(), 6, "{:?}", places.protected);
        assert!(!places.profile.is_empty());
        for id in UfId::ALL {
            let live = api.get(id).unwrap_or_else(|e| panic!("get {id:?}: {e:?}"));
            let default = api
                .get_default(id)
                .unwrap_or_else(|e| panic!("get_default {id:?}: {e:?}"));
            assert!(!live.is_empty(), "{id:?}");
            assert!(!default.is_empty(), "{id:?}");
            if !live.starts_with(r"\\") {
                assert!(normalize_path(&live).is_ok(), "{id:?}: {live}");
            }
            assert!(normalize_path(&default).is_ok(), "{id:?}: {default}");
            assert!(
                default.ends_with(&format!(r"\{}", id.default_leaf())),
                "{id:?}: {default}"
            );
            assert!(is_inside(&default, &places.profile), "{id:?}: {default}");
        }
        api.policy().expect("policy");

        let temp = normalize_path(&std::env::temp_dir().to_string_lossy()).unwrap();
        let facts = api.probe(&temp);
        assert_eq!(facts.kind, PathKind::Dir, "{facts:?}");
        assert_eq!(facts.drive, 3, "{facts:?}");
        assert!(
            facts
                .volume_root
                .as_deref()
                .is_some_and(|r| r.ends_with('\\')),
            "{facts:?}"
        );
        assert!(facts.final_path.is_some(), "{facts:?}");

        let missing = normalize_path(&format!(r"{temp}\{}", unique("missing"))).unwrap();
        let facts = probe_path(&missing);
        assert_eq!(facts.kind, PathKind::Missing, "{facts:?}");
        assert!(facts.volume_root.is_some(), "{facts:?}");
        assert_eq!(facts.final_path, None, "{facts:?}");

        let file = normalize_path(&format!(r"{temp}\{}", unique("file"))).unwrap();
        std::fs::write(&file, b"x").unwrap();
        let facts = probe_path(&file);
        std::fs::remove_file(&file).unwrap();
        assert_eq!(facts.kind, PathKind::NotDir, "{facts:?}");
        assert!(facts.final_path.is_some(), "{facts:?}");
    }
}

# User folders module: design

Date: 2026-12-06. Status: design approved by delegation. The owner delegated
every choice to the controller, whose decisions (`uf-decisions.md`) are
binding and are restated here without change. Every call this spec makes
that the decisions do not cover, or leave open, is marked **(spec call)**,
with what it costs if it is wrong. A decision that disagrees with a
DOCUMENTED fact is kept in intent and carries a **Conflict:** note (all
listed in 8.1). Evidence: `recon-next-module.md` (candidate A), each claim
tagged DOCUMENTED / OBSERVED / FOLKLORE, summarised in section 3, plus the
Learn pages fetched for this spec (3.10) and the windows-sys 0.59.0 sources
in the cargo registry. Learn pages are named by their path under
`https://learn.microsoft.com/en-us/`; the evidence table of 3.10 gives every
URL in full. French name: "Dossiers personnels". Section 9.1 holds the
builder-check rulings R1 to R12 (controller calls), folded into the
sections they touch and marked **(ruling Rn)** there.

## 1. Intent

People want Downloads, Documents, Pictures, Music, Videos or Desktop on
another drive: a small SSD for Windows and a data drive for files. Windows
11 hides this in each folder's Properties > Location tab. There is no
Settings page, nothing records where the folder was, and nothing undoes it.
The Location tab also makes it easy to point a folder at a drive root or at
another personal folder, two mistakes Microsoft's own support pages
describe how to repair by hand in the registry (3.10, E12).

The module shows where Windows keeps the six user folders, lets the user
pick a new location for each, and undoes the change from the row or from
History. Every change is snapshotted first.

Why this module next: Windows documents a flat, per-user read and write
API (`SHGetKnownFolderPath`, `SHSetKnownFolderPath`) that needs only user
privileges for these folders, and a documented way to get each folder's
Windows default (`KF_FLAG_DEFAULT_PATH`). So the module fits the pattern
of Mouse & keyboard, Visual effects, Region formats and Accessibility
keys: documented API, readback after every write, semantic snapshots in
the module's own store, a read-only `.reg` as the last-resort net, and
nothing written from a process that runs as another account.

**Files are never moved (decision, key call).** WinTune changes only the
path Windows uses. Files already in the old folder stay where they are.
The page says so on every changed row ("Files already in the old folder
stay there"), offers "Open old folder" after a change, and the Apply
confirmation lists each folder as old → new with the same sentence.

## 2. Goals, non-goals, anti-goals

Goals (decisions):
- Show the current location of six folders: Desktop, Documents, Downloads,
  Music, Pictures, Videos.
- Change each to a folder the user picks, restore the original, or reset it
  to the Windows default.
- Snapshot every folder on first touch; undo from its row ("Restore
  original") and from History; a Home tile.
- The same safety order as Region formats (5.5), with a confirmation before
  every Apply (5.6).

Non-goals (decisions):
- Moving or copying files. The API does not move them (3.2), and the only
  documented API that does (`IKnownFolderManager::Redirect` with
  `KF_REDIRECT_COPY_CONTENTS`) is COM and out of scope.
- Other known folders: Saved Games, Favorites, Contacts, Links, Searches,
  3D Objects.
- Public (common) folders: they are machine-wide.
- Managing OneDrive Known Folder Move (KFM). WinTune reads it to stay out
  of its way (5.9) and never starts, stops or imitates it.
- Library membership (the Documents library and the others).

Anti-goals (decisions):
- Touching user files in any way: no copy, move, delete, and no creating
  anything inside the user's data. The one folder Windows may create is
  the folder's own Windows default inside the profile (5.7).
- Pointing a folder at a location that does not exist or at a drive root.
- Leaving two of the six folders on the same path, or one inside another.
- Writing `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\User
  Shell Folders` (or any key) directly. The registry is read only, for the
  `.reg` net and the two policy checks.
- Acting when a policy manages the folder.
- A test that calls a real `SHSetKnownFolderPath`.

## 3. What Windows does

### 3.1 The read API

- `SHGetKnownFolderPath(rfid, dwFlags, hToken, &ppszPath)` "retrieves the
  full path of a known folder"; `hToken` NULL "requests the known folder
  for the current user" (DOCUMENTED, E1).
- The caller frees `*ppszPath` with `CoTaskMemFree` "whether
  SHGetKnownFolderPath succeeds or not". The returned path has no trailing
  backslash ("C:\Users", not "C:\Users\") (DOCUMENTED, E1).
- Without `KF_FLAG_DONT_VERIFY`, the call verifies that the folder exists
  and fails when it is "absent or inaccessible"; with it, the path comes
  back anyway (DOCUMENTED, E3). WinTune always passes `KF_FLAG_DONT_VERIFY`
  when it reads, so a missing folder shows as missing instead of as an
  error (decision).
- `KF_FLAG_DEFAULT_PATH` retrieves "the default path for a known folder"
  instead of the current, possibly redirected one, and verifies existence
  unless `KF_FLAG_DONT_VERIFY` is set; `KF_FLAG_NOT_PARENT_RELATIVE`
  retrieves the default "independent of the current location of its
  parent" and needs `KF_FLAG_DEFAULT_PATH` (DOCUMENTED, E3).
- `KF_FLAG_CREATE` forces "the creation of the specified folder if that
  folder doesn't already exist. The security provisions predefined for
  that folder are applied." It "can be used only with" the GET functions
  (`SHGetKnownFolderPath`, `SHGetKnownFolderIDList`, `IKnownFolder::GetIDList`,
  `GetPath`, `GetShellItem`), not with `SHSetKnownFolderPath` (DOCUMENTED,
  E3). See the Conflict of 5.7.
- Learn's Known Folders overview says the caller "must call CoInitializeEx
  before using this function (COM must be initialized on the calling
  thread)" (DOCUMENTED, E5). The `SHGetKnownFolderPath` page itself does
  not say so. Hence the COM scope of 5.4.
- Errors: `E_FAIL` (for example a virtual folder with no path),
  `E_INVALIDARG` (a `KNOWNFOLDERID` not present on the system)
  (DOCUMENTED, E1).

### 3.2 The write API

- `SHSetKnownFolderPath(rfid, dwFlags, hToken, pszPath)` "redirects a known
  folder to a new location" (DOCUMENTED, E2). Nothing on the page says it
  moves or copies the folder's contents; moving contents is a separate,
  explicit flag of the COM `IKnownFolderManager::Redirect`
  (`KF_REDIRECT_COPY_CONTENTS`, recon). So after a redirect the old files
  stay at the old path (DOCUMENTED by contrast; checklist item 3).
- `dwFlags`: "Either 0 or" `KF_FLAG_DONT_UNEXPAND` (DOCUMENTED, E2). The
  two pages disagree on what that flag means: the SET page says that with
  it, "portions of the path ... may be represented by environment strings
  such as %USERPROFILE%"; the flag enum page says it stores "the full path
  in the registry without using environment strings", and that without it
  "portions of the path might be represented by environment strings"
  (DOCUMENTED, E2 vs E3). WinTune passes 0 and never relies on either
  reading **(spec call: 0 is what both pages allow; cost: the registry
  form of the stored path is Windows' choice, checklist item 9)**.
- `pszPath`: "a null-terminated Unicode string of length MAX_PATH. This path
  cannot be of zero length" (DOCUMENTED, E2). So at most 259 UTF-16 units
  plus the NUL.
- `hToken` NULL: "the API tries to access the calling application's
  instance of the folder, which is that of the current user" (DOCUMENTED,
  E2). See 5.5 step 1 for why that is the signed-in user.
- Privileges: the page first says "The caller of this function must have
  Administrator privileges", then "For per-user known folders the caller
  only requires User privileges" (DOCUMENTED, E2, self-contradictory). The
  six folders are `PERUSER` (DOCUMENTED, E4), and WinTune runs elevated
  anyway, so either reading is met.
- It "cannot be called on folders of type KF_CATEGORY_FIXED and
  KF_CATEGORY_VIRTUAL" (DOCUMENTED, E2). None of the six is.
- Whether the SET itself refuses a target that does not exist is not
  stated (OBSERVED, checklist item 4). WinTune never asks it to, except for
  the Windows default (5.7).
- Redirection to a network location is supported by Windows (DOCUMENTED,
  E6). WinTune v1 does not offer it (5.3).

### 3.3 The six folders

From the `KNOWNFOLDERID` page (DOCUMENTED, E4) and windows-sys 0.59
(`Win32/UI/Shell/mod.rs` lines 2065 to 2174, OBSERVED). The "User Shell
Folders value" column is the registry value name Microsoft's support
article gives for each folder, with the same default (DOCUMENTED, E12);
WinTune never writes it.

| Id | `KNOWNFOLDERID` | GUID | Type | Default path | User Shell Folders value |
| --- | --- | --- | --- | --- | --- |
| `desktop` | `FOLDERID_Desktop` | `{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}` | PERUSER | `%USERPROFILE%\Desktop` | `Desktop` |
| `documents` | `FOLDERID_Documents` | `{FDD39AD0-238F-46AF-ADB4-6C85480369C7}` | PERUSER | `%USERPROFILE%\Documents` | `Personal` |
| `downloads` | `FOLDERID_Downloads` | `{374DE290-123F-4565-9164-39C4925E467B}` | PERUSER | `%USERPROFILE%\Downloads` | `{374DE290-123F-4565-9164-39C4925E467B}` |
| `music` | `FOLDERID_Music` | `{4BD8D571-6D19-48D3-BE97-422220080E43}` | PERUSER | `%USERPROFILE%\Music` | `My Music` |
| `pictures` | `FOLDERID_Pictures` | `{33E28130-4E1E-4676-835A-98395C3BC3BB}` | PERUSER | `%USERPROFILE%\Pictures` | `My Pictures` |
| `videos` | `FOLDERID_Videos` | `{18989B1D-99B5-455B-841C-AB7C74E4DDFC}` | PERUSER | `%USERPROFILE%\Videos` | `My Video` |

Also read, never written (DOCUMENTED, E4; all in windows-sys
`Win32_UI_Shell`): `FOLDERID_Profile` `{5E6C858F-0E22-4760-9AFE-EA3317B67173}`
(FIXED, `%USERPROFILE%`), `FOLDERID_Windows`
`{F38BF404-1D43-42F2-9305-67DE0B28FC23}` (FIXED, `%windir%`),
`FOLDERID_ProgramFiles` `{905E63B6-C1BF-494E-B29C-65B732D3D21A}`,
`FOLDERID_ProgramFilesX86` `{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}`,
`FOLDERID_ProgramData` `{62AB5D82-FDC1-4DC3-A9DD-070D1D495D97}`,
`FOLDERID_RoamingAppData` `{3EB685DB-65F9-4CF6-A03A-E3EF65729F3D}`,
`FOLDERID_LocalAppData` `{F1B32785-6FBA-4FCF-9D55-7B8E7F157091}`, and
`FOLDERID_SkyDrive` `{A52BBA46-E9E1-435F-B3D9-28DAA648C0F6}` (PERUSER,
display name "OneDrive", default `%USERPROFILE%\OneDrive`).

The on-disk folder names are the English ones above whatever the Windows
language; Explorer shows a localised name (for example "Téléchargements")
from the folder's `desktop.ini` (OBSERVED). WinTune shows the full path as
the API returns it, and its own translated title for each row.

### 3.4 Flags

| Flag | Value | windows-sys 0.59 | Used for |
| --- | --- | --- | --- |
| `KF_FLAG_DEFAULT_PATH` | 0x00000400 | line 2587, `1024i32` | the Windows default (5.7) |
| `KF_FLAG_NOT_PARENT_RELATIVE` | 0x00000200 | line 2594, `512i32` | the Windows default (5.7) |
| `KF_FLAG_DONT_UNEXPAND` | 0x00002000 | line 2588, `8192i32` | never passed (3.2) |
| `KF_FLAG_DONT_VERIFY` | 0x00004000 | line 2589, `16384i32` | every read |
| `KF_FLAG_CREATE` | 0x00008000 | line 2585, `32768i32` | the create GET after a reset to the Windows default (5.7) |

Values DOCUMENTED (E3); `KNOWN_FOLDER_FLAG` is `i32` in windows-sys while
both functions take `dwflags: u32` (OBSERVED, lines 540 and 679): the
backend casts once, and a catalog test pins each value.

### 3.5 COM, memory and threads

- `CoTaskMemFree(pv)` frees memory from the COM task allocator; NULL has
  no effect (DOCUMENTED, E7).
- `CoInitializeEx(NULL, dwCoInit)`: S_OK when it initialised COM, S_FALSE
  when COM was already initialised on the thread, `RPC_E_CHANGED_MODE`
  when an earlier call chose the other concurrency model. "Each successful
  call ... including any call that returns S_FALSE, must be balanced by a
  corresponding call to CoUninitialize" (DOCUMENTED, E8). Learn advises
  `COINIT_MULTITHREADED` for threads that create no window and
  `COINIT_DISABLE_OLE1DDE` in general (DOCUMENTED, E8).
- windows-sys 0.59: `CoTaskMemFree`, `CoInitializeEx`, `CoUninitialize`,
  `COINIT_MULTITHREADED` (0), `COINIT_DISABLE_OLE1DDE` (4) are in
  `Win32/System/Com/mod.rs` (lines 84, 52, 88, 210, 209), behind the
  feature **`Win32_System_Com`** (its `Cargo.toml` line 189, depends on
  `Win32_System`). `COINIT` is `i32` while `CoInitializeEx` takes
  `dwcoinit: u32`, so the backend casts the two `COINIT_*` values once, as
  it does the `KF_FLAG_*` values of 3.4 **(ruling R12)**. `RPC_E_CHANGED_MODE` (0x80010106) and `S_FALSE` are in
  `Win32_Foundation` (already on). `SHGetKnownFolderPath` (line 540),
  `SHSetKnownFolderPath` (line 679), every `FOLDERID_*` and `KF_FLAG_*`
  are in `Win32_UI_Shell` (already on), with no extra `cfg` gate
  (OBSERVED).
- Elsewhere in the process: winit calls `OleInitialize` on the window
  thread for drag and drop, and rfd initialises COM for its dialogs
  (OBSERVED, winit 0.30.13 `window.rs` line 1168, rfd 0.15.4
  `win_cid/utils.rs`). WinTune calls the known-folder API only on job
  threads (5.10), never on the UI thread.

### 3.6 Policies

- **"Prohibit User from manually redirecting Profile Folders"**
  (`DisablePersonalDirChange`): User scope, registry key
  `Software\Microsoft\Windows\CurrentVersion\Policies\Explorer`, value
  `DisablePersonalDirChange`, ADMX `Desktop.admx`; "If you enable this
  setting, users are unable to type a new location in the Target box"
  (DOCUMENTED, E9). User scope means the key is under HKCU (DOCUMENTED by
  the scope; the value data of "enabled" is not stated, so WinTune treats
  any non-zero DWORD as set, 5.9).
- **OneDrive "Prevent users from redirecting their Windows known folders to
  their PC"** (`KFMBlockOptOut`):
  `[HKLM\SOFTWARE\Policies\Microsoft\OneDrive]"KFMBlockOptOut"=dword:00000001`;
  it "forces users to keep their Documents, Pictures, and Desktop folders
  directed to OneDrive" (DOCUMENTED, E10).
- OneDrive's silent move needs `DisablePersonalDirChange` disabled or not
  configured: "Folders will not move to OneDrive if set to Enabled"
  (DOCUMENTED, E10).
- Folder Redirection set by Group Policy, usually to a network share, has
  no single documented value a program can read to say "this folder is
  managed" (DOCUMENTED by absence on E6 and E11). WinTune treats a folder
  that currently points at a network path as managed (5.9).
- `IKnownFolder::GetRedirectionCapabilities` would say whether a folder can
  be redirected and why not (DOCUMENTED, E6), but it is COM; not used.

### 3.7 OneDrive Known Folder Move

- "To redirect the Documents, Pictures, or Desktop folders to OneDrive, use
  OneDrive Known Folder Move instead of the redirection method described in
  this article" (DOCUMENTED, E6). So WinTune never points a folder into a
  OneDrive folder (5.3).
- Users stop KFM in OneDrive: settings, the Backup tab, Manage backup
  (DOCUMENTED, E11). WinTune points there instead of redirecting a folder
  OneDrive manages (5.9).
- Where OneDrive keeps its folder: `FOLDERID_SkyDrive` (DOCUMENTED, E4),
  and the environment variables `OneDrive`, `OneDriveConsumer`,
  `OneDriveCommercial` (OBSERVED, not on Learn). A work OneDrive folder
  ("OneDrive - Contoso") may be found only through `OneDriveCommercial`
  (OBSERVED; checklist item 12).

### 3.8 After a change: who sees it

- No notification is documented for a known-folder redirect. `SHChangeNotify`
  has no event for it; `SHCNE_ASSOCCHANGED` means "a file type association
  has changed" (DOCUMENTED, E13). So WinTune sends none (decision: "spec
  decides from docs") **(spec call: an undocumented broadcast is not
  sent; cost: Explorer may show the old location until it restarts,
  checklist item 7)**.
- Microsoft's support article, after a direct registry edit, says to
  restart Explorer, sign out or restart (DOCUMENTED, E12). What Explorer
  and running programs do after `SHSetKnownFolderPath` is not stated:
  FOLKLORE says new Explorer windows use the new path at once, while open
  programs keep the path they read until they restart (checklist item 7).
  The page header says so (5.12).
- The same article: when a personal folder was mapped to another personal
  folder ("Documents was mapped to Videos"), "after the operation, the two
  folders' locations aren't separated" (DOCUMENTED, E12). This is the
  reason for the overlap rules of 5.3.

### 3.9 Path facts

- A file or directory name must not end with a space or a period: "the
  Windows shell and user interface does not" support it (DOCUMENTED, E14).
- A fully qualified local path starts with a disk designator and a
  backslash (`C:\`); `C:tmp.txt` is relative to the drive's current
  directory; a UNC name starts with two backslashes; `..` makes a path
  relative (DOCUMENTED, E14). The `\\?\` prefix turns off path parsing
  (DOCUMENTED, E14).
- `MAX_PATH` is 260 characters including the NUL (DOCUMENTED, E15).
- `GetDriveTypeW(root)` needs a trailing backslash and returns
  `DRIVE_UNKNOWN` 0, `DRIVE_NO_ROOT_DIR` 1, `DRIVE_REMOVABLE` 2,
  `DRIVE_FIXED` 3, `DRIVE_REMOTE` 4, `DRIVE_CDROM` 5, `DRIVE_RAMDISK` 6
  (DOCUMENTED, E16). The function is in windows-sys `Win32_Storage_FileSystem`
  (already on, `Storage/FileSystem/mod.rs` line 171); the `DRIVE_*`
  constants are in `Win32_System_WindowsProgramming` (line 491, not on)
  (OBSERVED).
- `GetVolumePathNameW(path)` returns "the root of the volume where the end
  point of the specified path is located", a mounted folder included
  (`C:\Mnt\Ddrive\`), follows junction points, and succeeds for a missing
  trailing element when the volume exists (DOCUMENTED, E17). In windows-sys
  `Win32_Storage_FileSystem` (line 241, OBSERVED).
- A USB hard disk usually reports `DRIVE_FIXED` and a thumb drive
  `DRIVE_REMOVABLE` (FOLKLORE; Learn's example list says "flash drive" for
  fixed media; checklist item 13).

### 3.10 Evidence

| # | Claim | Tag | Source |
| --- | --- | --- | --- |
| E1 | GET signature, NULL token = current user, `CoTaskMemFree` whether it succeeds or not, no trailing backslash, `E_FAIL` / `E_INVALIDARG` | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shgetknownfolderpath |
| E2 | SET redirects; flags 0 or `KF_FLAG_DONT_UNEXPAND`; MAX_PATH, not empty; NULL token = calling application's user; per-user folders need User privileges; not for FIXED / VIRTUAL | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shsetknownfolderpath |
| E3 | `KF_FLAG_*` values and meanings; `KF_FLAG_CREATE` only with GET functions; `KF_FLAG_DONT_UNEXPAND` only with SET | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/ne-shlobj_core-known_folder_flag |
| E4 | The GUIDs, types and default paths of 3.3 | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid |
| E5 | Call `CoInitializeEx` before `SHGetKnownFolderPath`; free with `CoTaskMemFree` | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/shell/known-folders |
| E6 | PERUSER and COMMON folders are redirectable, also to the network; use SET or `IKnownFolder::SetPath`; use OneDrive KFM for Documents, Pictures, Desktop to OneDrive | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/shell/working-with-known-folders |
| E7 | `CoTaskMemFree` | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/api/combaseapi/nf-combaseapi-cotaskmemfree |
| E8 | `CoInitializeEx` return values and balancing; MTA for windowless threads; `COINIT_DISABLE_OLE1DDE` | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/api/combaseapi/nf-combaseapi-coinitializeex , https://learn.microsoft.com/en-us/windows/win32/learnwin32/initializing-the-com-library |
| E9 | `DisablePersonalDirChange`, User scope, `Software\Microsoft\Windows\CurrentVersion\Policies\Explorer` | DOCUMENTED | https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-desktop |
| E10 | `KFMBlockOptOut` under `HKLM\SOFTWARE\Policies\Microsoft\OneDrive`; KFM needs `DisablePersonalDirChange` off | DOCUMENTED | https://learn.microsoft.com/en-us/sharepoint/use-group-policy |
| E11 | KFM policies; users stop KFM in OneDrive > Backup > Manage backup | DOCUMENTED | https://learn.microsoft.com/en-us/sharepoint/redirect-known-folders |
| E12 | `User Shell Folders` value names and defaults; mapping one personal folder to another leaves them joined; restart Explorer after a registry edit | DOCUMENTED | https://learn.microsoft.com/en-us/troubleshoot/windows-client/shell-experience/change-personal-folder-location-fails |
| E13 | `SHChangeNotify` events; `SHCNE_ASSOCCHANGED` is about file associations | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shchangenotify |
| E14 | Names must not end with a space or period; fully qualified vs relative paths; UNC; `\\?\` | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file |
| E15 | `MAX_PATH` = 260 including the NUL | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/fileio/maximum-file-path-limitation |
| E16 | `GetDriveTypeW` and the `DRIVE_*` values | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getdrivetypew |
| E17 | `GetVolumePathNameW`: volume root, mounted folders, junctions, missing trailing element | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getvolumepathnamew |
| O1 | The SET does not check that the target exists | OBSERVED (to test) | checklist item 4 |
| O2 | Explorer and open programs pick up the new path at once / after restart | FOLKLORE | checklist item 7 |
| O3 | `OneDrive`, `OneDriveConsumer`, `OneDriveCommercial` environment variables locate OneDrive folders | OBSERVED | checklist item 12 |
| O4 | `HKCU\...\Explorer\Shell Folders` mirrors the expanded paths for old programs | FOLKLORE | read only, for the `.reg` |
| O5 | A drive-root target makes Explorer show the whole drive as that folder (`desktop.ini` at the root) | FOLKLORE (recon) | the drive-root rule, 5.3 |
| O6 | Lower-casing per character matches the file system's case-insensitive comparison | FOLKLORE (close, not exact) | 5.2 |

## 4. Approaches considered

- **A. Flat Win32 API through windows-sys (chosen, decision).** New
  `src/user_folders/`: catalog, paths (pure), validate (pure), backend
  (trait, real, fake), engine, restore, store. Values are path `String`s;
  the store is `SnapshotStore<String>`. One windows-sys feature,
  `Win32_System_Com`. Cost if wrong: none known.
- **B. COM `IKnownFolderManager` / `IKnownFolder`.** Would add
  `GetRedirectionCapabilities` and `Redirect` with copy flags. Rejected
  (decision): moving files is a non-goal, and windows-sys has no vtables
  for these interfaces, so they would be hand-declared `unsafe` code.
- **C. Write `User Shell Folders` directly.** Rejected (anti-goal): Learn
  says redirection "should be accomplished through IKnownFolder::SetPath or
  SHSetKnownFolderPath" (E6), and its own registry workaround needs an
  Explorer restart (E12).
- **D. Validate with `std::fs` only (spec call, recorded for
  completeness).** `std::path` cannot tell a fixed drive from a mapped
  network drive, nor see a mounted folder's volume root. Rejected: two
  documented, flat calls (`GetDriveTypeW`, `GetVolumePathNameW`) in an
  already-enabled feature do it. `std::fs::canonicalize` is still used for
  the final path (5.2). Cost: none.

## 5. Design

### 5.1 Settings

Ids are stable keys (store, History, drift test). Rows are in catalog
order, which is also the write order: desktop, documents, downloads,
music, pictures, videos (decision; the order of the Windows navigation pane
is not documented, **(spec call: Desktop first as in the decisions; cost:
cosmetic)**). One section, "Folders". Each row's value is one path.

| Id | `KNOWNFOLDERID` | Title (en / fr) | OneDrive KFM folder |
| --- | --- | --- | --- |
| `desktop` | `FOLDERID_Desktop` | Desktop / Bureau | yes |
| `documents` | `FOLDERID_Documents` | Documents / Documents | yes |
| `downloads` | `FOLDERID_Downloads` | Downloads / Téléchargements | no |
| `music` | `FOLDERID_Music` | Music / Musique | no |
| `pictures` | `FOLDERID_Pictures` | Pictures / Images | yes |
| `videos` | `FOLDERID_Videos` | Videos / Vidéos | no |

"OneDrive KFM folder" is the set `KFMBlockOptOut` names (E10). One static
descriptor table (`UF_DESCRIPTORS`: id, GUID, `User Shell Folders` value
name) feeds the real backend, the catalog, the `.reg` documentation and
the drift test. A catalog test pins each GUID against its windows-sys
constant and against the GUID text of 3.3.

### 5.2 Paths: normal form and comparison

Pure functions in `src/user_folders/paths.rs` **(spec call: the whole
section; cost if wrong: a refused path that was harmless, never a write of
a bad one)**.

- **Accepted form:** a drive-absolute path: an ASCII letter, `:`, `\`, then
  components. `/` is read as `\`. Repeated `\` are collapsed, a trailing `\`
  is dropped except after the drive (`D:\` stays `D:\`). The drive letter is
  upper-cased for display.
- **Refused before any probe** (each a rule of 5.3): empty; a path starting
  with `\\` (UNC, `\\?\`, `\\.\`, so no network or device path reaches a
  filesystem call); a drive-relative path (`C:foo`) or no drive; a `.` or
  `..` component (not resolved: E14 calls such a path relative); a
  component ending with a space or a period (E14); more than 259 UTF-16
  units after normalising (E2, E15).
- **Comparison key:** the normal form with every character lower-cased
  (`char::to_lowercase`), the same rule as `compare_accounts`. NTFS
  compares with its own upcase table; the two agree except for rare
  characters (O6). "Same path" is key equality; "A inside B" is key(A)
  starting with key(B) followed by `\` (or key(B) being a drive root).
- **Final form:** `std::fs::canonicalize` on an existing path resolves
  junctions, symbolic links and 8.3 short names (`PROGRA~1`). Its `\\?\`
  prefix is removed; a `\\?\UNC\` result means a network path. Any other
  final form (for example `\\?\Volume{GUID}\…`, a volume with no drive
  letter) is refused as `NotAbsolute` and never compared **(ruling R6)**.
  Every overlap and protected-location rule of 5.3 is checked on both the
  accepted form and the final form, and a hit in either refuses. A path
  that does not exist (only the Windows default, 5.7) has no final form.
- **Which form is used where (ruling R1):** the SET receives the accepted
  normal form; the pending choice, the confirmation, the snapshot and the
  readback comparison (by key) all use it too. The final form is used only
  to check the rules of 5.3, never written, shown or stored. So a folder
  picked through a junction or an 8.3 name is written as the user picked
  it.
- **Environment strings:** WinTune never expands or writes `%…%` forms.
  The GET returns full paths (E1); the SET receives full paths, and Windows
  decides whether to store an environment-string form (3.2).

### 5.3 Validation

Pure functions in `validate.rs` over the scan's paths and a `PathFacts`
value per target (5.4). A failure refuses the whole Apply with nothing
written, and is shown inline under the row while it is pending
(`SettingRow::show_with_note`), as Region formats does. The Apply button
is disabled while any pending choice fails, with the reason "Fix the
folders marked in red first". Each failure is an enum (`UfRule`)
translated in `i18n/messages.rs`.

For a target path T of folder F (decisions; details are spec calls as
marked):
1. **Form** (5.2): `Empty`, `NotAbsolute`, `NetworkPath`,
   `RelativeComponent` (a `.` or `..` component; the earlier name
   `NotCanonical` is gone, ruling R1), `TrailingSpaceOrDot`, `TooLong`.
2. **Exists and is a directory:** `Missing`, `NotADirectory`. Only
   `Missing` is waived, and only when T is F's Windows default (5.7);
   `NotADirectory` always refuses, so a file at the default path is never
   made a folder's location **(ruling R3)**.
3. **Fixed drive:** `GetDriveTypeW` on T's volume root must return
   `DRIVE_FIXED`; anything else is `NotFixedDrive` (removable, network,
   CD-ROM, RAM disk, unknown, no root) **(spec call: decisions "refuse
   network paths in v1", extended to mapped drive letters, which
   `GetDriveTypeW` reports as `DRIVE_REMOTE`, and to removable media, which
   can be absent at sign-in (recon); cost: a folder on a thumb drive or a
   NAS cannot be set from WinTune in v1)**. `DRIVE_FIXED` = 3 is defined
   locally with a Learn citation and a test **(spec call: avoids enabling
   `Win32_System_WindowsProgramming` for one constant; cost: none)**.
4. **Not a drive root:** `GetVolumePathNameW(T)` equal to T (keys) is
   `DriveRoot`. This also refuses the root of a volume mounted in a folder
   (E17) **(spec call; cost: none)**.
5. **Not another folder's place** (decisions): for every other folder G of
   the six, with P = G's live path and Q = G's pending path when it has
   one: T equal to P or Q is `SameAsOther { other }`, T inside P or Q is
   `InsideOther { other }`, P or Q inside T is `ContainsOther { other }`.
   Checking the live path as well as the pending one means two folders
   cannot swap places in one Apply, since for a moment both would point at
   the same path, the state E12 says Windows does not undo **(spec call:
   the decisions' "current or pending" read literally; cost: a swap takes
   two Applies through a third folder)**. T inside or equal to F's own live
   path is allowed.
6. **Not the profile itself:** T equal to the profile folder
   (`FOLDERID_Profile`) or containing it is `ProfileRoot`. T inside the
   profile is allowed: that is where the defaults live **(spec call, from
   the recon's "not ... the profile root"; cost: none)**.
7. **Not a system location:** T equal to, inside or containing the Windows
   folder, Program Files, Program Files (x86), ProgramData, Roaming
   AppData or Local AppData (read with `SHGetKnownFolderPath`, 3.3) is
   `SystemLocation` **(spec call: decisions "refuse %WINDIR%,
   %ProgramFiles%, %ProgramFiles(x86)%", read through the documented
   known-folder IDs instead of environment variables, and extended to
   ProgramData (machine-wide, holds WinTune's own store) and the two
   AppData folders (other known folders live there); cost: none known)**.
8. **Not inside OneDrive:** T equal to or inside a OneDrive folder (3.7) is
   `InsideOneDrive`, because Learn says to use KFM for that (E6) **(spec
   call; cost: a user who wants Music inside OneDrive must do it in
   OneDrive)**.
9. **Probe failed:** a `PathFacts` read that failed is `Unreadable(code)`.

Rules 2 to 9 need facts about the filesystem. The page computes them when
the user picks a folder; the engine computes them again before any write
(5.5 step 4). A choice equal to F's live path is not a change (the pending
entry is removed).

### 5.4 Backend: an injectable trait

```text
trait FoldersApi: Send + Sync {
    fn get(&self, id: UfId) -> Result<String, ApiError>;
    fn get_default(&self, id: UfId) -> Result<String, ApiError>;
    fn set(&self, id: UfId, path: &str) -> Result<(), ApiError>;
    fn create_current(&self, id: UfId) -> Result<String, ApiError>;
    fn places(&self) -> Result<Places, ApiError>;
    fn policy(&self) -> Result<PolicyState, ApiError>;
    fn probe(&self, path: &str) -> PathFacts;
}
```

**(spec call: the shape; names to the builder.)**
- `get`: `SHGetKnownFolderPath(&guid, KF_FLAG_DONT_VERIFY, NULL, &p)`.
  `get_default`: the same with `KF_FLAG_DEFAULT_PATH |
  KF_FLAG_NOT_PARENT_RELATIVE | KF_FLAG_DONT_VERIFY` (decision).
  `create_current`: the same with `KF_FLAG_CREATE` only, which creates the
  folder's current path when it is missing and returns it (5.7). Each frees
  `p` with `CoTaskMemFree` on every path, success or not (E1). A failed
  HRESULT is an `ApiError` with that code (`hr as u32`); a path whose
  UTF-16 does not decode is `ERROR_INVALID_DATA` (13), as Region formats
  does. The module's English and translated texts print a code with the
  high bit set (a failed HRESULT) as `0x{:08X}` (0x80070005), and any
  other code (a Win32 code: 13, `GetLastError`, an I/O error) in decimal
  as the other modules do **(ruling R9)**.
- `set`: `SHSetKnownFolderPath(&guid, 0, NULL, wide(path))` (3.2). A
  failed HRESULT is an `ApiError`.
- `places`: the profile, the six protected locations of 5.3 rule 7, and the
  OneDrive folders: `FOLDERID_SkyDrive` (a failed read means none) plus the
  non-empty values of the process environment variables `OneDrive`,
  `OneDriveConsumer` and `OneDriveCommercial` (3.7). A failed read of the
  profile or of a protected location fails the whole call.
- `policy`: `PolicyState { personal_dir_change_disabled: bool,
  kfm_block_opt_out: bool }`, read with winreg, `KEY_READ` only:
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer`
  `DisablePersonalDirChange` and `HKLM\SOFTWARE\Policies\Microsoft\OneDrive`
  `KFMBlockOptOut`. A missing key or value is "not set". A DWORD 0 is not
  set, any other DWORD is set, and a value of another type is set
  **(spec call: the data for "enabled" is not documented, so anything but
  0 is read as on; never fight a policy; cost: a stray value blocks the
  page)**. A key that exists but cannot be read is an error, never "not
  set" (project rule, `regsnap`) **(spec call: HKCU only for
  `DisablePersonalDirChange`, its documented scope; cost: a machine-scope
  copy of the value under HKLM, if one exists, is ignored)**. These rules
  live in a function `read_policy(hkcu: &RegTarget, hklm: &RegTarget)` that
  the real backend calls with `RegTarget::current_user()` and
  `RegTarget::local_machine()`; tests call it with two sandbox targets under
  `HKCU\Software\WinTuneTest\<unique>` (the HKLM key simulated under the
  sandbox base), so every case (missing key, missing value, 0, non-zero,
  another type, unreadable key) is tested without the real hives
  **(ruling R8)**.
- `probe`: `PathFacts { kind: Dir | NotDir | Missing | NotProbed | Unreadable(code),
  drive: u32 (GetDriveTypeW), volume_root: Option<String>, final_path:
  Option<String> }` from `std::fs::metadata`, `GetVolumePathNameW` (buffer
  of `MAX_PATH` units, the volume root keeps its trailing backslash for
  `GetDriveTypeW`, E16, E17) and `std::fs::canonicalize` (5.2). It never
  creates, opens for writing or lists anything. The engine and the page
  only call it on a path that passed the form rules of 5.2, so it never
  sees a UNC or device path. It calls `GetDriveTypeW` on the drive root
  (`X:\`) first; when that is not `DRIVE_FIXED` it returns at once with the
  drive type, `kind: NotProbed`, no volume root and no final form: no
  metadata, no volume path, no canonicalize, so a mapped network drive is
  never touched. Validation checks rule 3 (fixed drive) before rule 2, so
  such a path is refused as `NotFixedDrive`, never as `Missing`
  **(ruling R5)**.
- **COM scope (spec call):** every real method that calls a known-folder
  function opens a guard: `CoInitializeEx(NULL, COINIT_MULTITHREADED |
  COINIT_DISABLE_OLE1DDE)`; on S_OK or S_FALSE the guard calls
  `CoUninitialize` when dropped (E8); on `RPC_E_CHANGED_MODE` the thread
  already has COM in the other model, which is enough, and the guard calls
  nothing; any other failure is an `ApiError`. MTA because job threads
  have no window or message loop (E8). Cost: one init per call, a few
  dozen per scan.
- `unsafe` lives in the real backend file (`backend.rs`), as in Region
  formats, each block with a `SAFETY:` comment. The real backend
  (`ShellFolders`) is only in `AppEnv::system`.
- The fake (`FakeFolders`): a map id → path behind a mutex, a defaults map,
  `Places`, `PolicyState`, a map path → `PathFacts` (missing entry =
  `Missing`, drive fixed), a call log, and switches to fail a GET, a
  default GET, a SET, a create, `places`, `policy`, to keep another path
  after a SET (readback mismatch), and to change a folder from outside
  (`put`).

### 5.5 Apply (engine order)

On the job worker thread (decisions, mirroring Region formats):
1. **Account check:** `sysparams::session_account_check`, mapped to
   `WrongAccount { process, session }` / `AccountUnknown`. Refuses with
   nothing written. Why this makes the NULL token the signed-in user:
   with `hToken` NULL the API acts on "the calling application's instance
   of the folder, which is that of the current user" (E2), that is the
   user of WinTune's process token, whose HKCU holds the per-user
   locations. WinTune always runs elevated. When the signed-in user is an
   administrator, the elevated token is that same user's, so the folders
   changed are theirs. When a standard user typed another administrator's
   credentials at the UAC prompt, the process runs as that administrator,
   and a NULL token would redirect the administrator's folders. The check
   compares `GetUserNameExW` on the process token with the session's user
   from `WTSQuerySessionInformationW` and refuses in that case, so
   whenever a write happens the process user is the signed-in user.
   Passing the session user's token instead is not possible: getting it
   (`WTSQueryUserToken`) needs the SYSTEM account. (Account check as the
   SPI modules; the reasoning is a spec call, cost: none.)
2. **Policy:** `policy()`; a read error is `PolicyUnknown(code)`;
   `DisablePersonalDirChange` set is `PolicyBlocked`. Both refuse.
3. **Read:** `get` of all six folders (the overlap rules need the
   untouched ones), `places()`, and `get_default` of every touched folder
   **(ruling R4)**. A failed `get` or `places()` is `Unreadable { what,
   code }` and refuses **(spec call: an untouched folder that cannot be
   read blocks the Apply, since an overlap with it cannot be ruled out;
   cost: one locked row blocks the others)**. A failed `get_default`
   refuses only a `WindowsDefault` choice (`Unreadable`); for a picked
   folder it only means the choice is not treated as the default (5.7)
   **(ruling R4)**. Then the probes: each touched folder's live path,
   unless it starts with `\\` (already a network lock), and each target
   **(ruling R2)**.
4. **Validate** every change (5.3) against these fresh reads and fresh
   probes, and the locks of 5.9: a touched folder whose live path is in a
   OneDrive folder is `ManagedByOneDrive { id, by_policy }`, one whose live
   path is a network path is `ManagedNetwork { id }`. Unknown id:
   `UnknownSetting`. Any problem refuses.
5. **Snapshot on first touch:** `record_first(user, id, now, live_path)`;
   an existing snapshot is kept as it is. The value is the expanded path
   as `get` returned it **(spec call, from the decisions' "unexpanded form
   if available else expanded": no documented API returns the unexpanded
   form, only the registry, which is not a source here; cost: a snapshot
   inside the profile does not follow a later rename of the profile
   folder)**.
6. **Save** `user-folders-backups.json` (failure: `NotSaved`, in-memory
   store restored, nothing written), then export the `.reg` net (5.11). A
   failed `.reg` rolls the store back and saves it again, as Region
   formats does; nothing is written.
7. **Write** in catalog order: `set(id, target)`; for a Windows default
   target, then `create_current(id)` (5.7); then `get` as readback,
   compared by key (5.2). A failed SET is `SetFailed { id, code }`, a
   failed create `NotCreated { id, code }` (the redirect stays; the row
   then shows "Folder missing"), a failed readback `Unverified { id,
   code }`, another path `Mismatch { id, wanted, read }`. Keep going with
   the next folder. Progress callback per folder with its title.
8. **Forget** each snapshot whose readback key equals its original's key;
   save the store if it changed (failure: `StoreNotSaved`). A refused SET
   has no readback: its after value is the step-3 live path, so a
   first-touch snapshot taken by this Apply is forgotten, as Region formats'
   ruling R6 **(spec call; cost: none)**.
9. **No notification** (3.8).

The report (`UfReport { report: OperationReport, issues: Vec<UfIssue> }`)
lists every change as "Downloads: C:\Users\me\Downloads → D:\Downloads"
and every failure; `report.errors[i]` is the English text of `issues[i]`
for History. Pending choices: cleared after a clean Apply, kept after a
refused or partial one; each scan drops those the live path already
matches.

### 5.6 The Apply confirmation

Apply always opens a confirmation, unlike Region formats **(spec call: a
folder change empties what the user sees in Explorer, which reads like
data loss; cost: one click)**. Decisions: each folder as old → new, and the
"files stay" sentence. Content:
- Title: "Change {0} folders?" / "Change 1 folder?".
- One line per change, in catalog order: "{title}: {old} → {new}". A
  Windows default target adds "(Windows default)", and "(Windows will
  create it)" when the scan found it missing.
- "Files already in the old folders stay there. WinTune does not move,
  copy or delete any file."
- "Programs that are open may keep using the old folders until you
  restart them." (3.8)
- When Desktop changes: "Your desktop will show the new folder. Shortcuts
  and files on your desktop now stay in the old folder." **(spec call;
  cost: one string)**
- Buttons "Change folders" and Cancel. Cancel writes nothing.

`ConfirmAction::ApplyUserFolders` **(spec call: the name)**. The Restore
confirmation (5.8) has the same layout with "Restore {0} folders?" and
"→ {original}".

### 5.7 Windows default

- **What it is (decision):** the path `get_default` returns, read at scan
  time for the menu and again at Apply (5.5 step 3). It is
  `%USERPROFILE%\<Name>` expanded by Windows (3.3), so it follows the
  profile actually loaded: on a machine whose profiles live on `D:\Users`,
  or whose profile folder is `C:\Users\me.CONTOSO`, the default is under
  that folder, not under `C:\Users\<user name>`. WinTune never builds a
  default from the user name **(spec call; cost: none)**. For the six
  folders the parent is the profile, which cannot be redirected (FIXED,
  E4), so `KF_FLAG_NOT_PARENT_RELATIVE` changes nothing today; it is
  passed as decided, and would matter if a parent were a redirectable
  folder. Desktop is no exception: `FOLDERID_Desktop` is the file-system
  Desktop under the profile (E4).
- **The menu item** reads "Windows default ({path})". It is disabled when
  the shown path already equals it, when its GET failed (hover: the error)
  or when the row is locked (5.9). Choosing it sets a pending
  `UfChoice::WindowsDefault`; nothing is written until Apply.
- **Validation:** the rules of 5.3 apply to the default path, except that
  it may be missing **(spec call: the default is Windows' own folder
  inside the profile; cost: none)**. Only `Missing` is waived: a default
  path that exists but is not a directory is refused `NotADirectory`
  **(ruling R3)**. Rule 5 still applies: a default that
  another folder occupies is refused.
- **Creating it (decision, with Conflict):** the decisions say to pass
  `KF_FLAG_CREATE` only for the Windows default path. **Conflict:** Learn
  allows `KF_FLAG_CREATE` only with the GET functions, not with
  `SHSetKnownFolderPath` (E3). The intent is kept: after the SET of a
  Windows default, the engine calls `create_current(id)`, a GET with
  `KF_FLAG_CREATE`, which creates the folder at its (now default) path
  with "the security provisions predefined for that folder" (E3) when it
  is missing, and does nothing when it exists. It is called only for a
  Windows default target, never for a folder the user picked (which must
  exist) and never on Restore. A `UfChoice::Folder(path)` whose key equals
  the fresh default path is treated as a Windows default **(spec call: one
  rule for the same place; cost: none)**.

### 5.8 Restore

From a row or History, after the confirmation of 5.6 (decisions):
1. Account check and policy, as 5.5 steps 1 and 2 (whole refusal).
2. `get` of all six and `places()`; a failure refuses the whole restore
   (`Unreadable`).
3. Per id, in catalog order, each problem reported while the other ids are
   still restored (as Region formats' rulings R5 and R7): `NoOriginal`,
   `UnknownSetting`; a locked row (5.9) `ManagedByOneDrive` /
   `ManagedNetwork`; the stored path not an existing directory
   `OriginalMissing { id, path }`, whose text is "The original folder no
   longer exists: {path}. Choose Windows default instead." (decision: no
   recreating); overlap with another folder (rule 5 of 5.3, with the
   restored ids' stored paths as their pending paths) as `Invalid { id,
   rule }`. This also refuses an original that was nested in another
   folder (Music at `D:\Docs\Music` with Documents at `D:\Docs`): the E12
   risk outweighs "not a new choice"; the rule's text names the other
   folder, and the reference doc records the case **(ruling R11)**.
4. **Reduced rules (spec call):** a restore checks only existence, overlap
   and the locks. It does not apply the network, fixed-drive, drive-root,
   system-location or OneDrive-target rules: the stored path is where the
   user's folder was before WinTune touched it, so putting it back is not
   a new choice. Cost: an original that broke one of those rules is
   restored as it was.
5. SET the stored path exactly, no `create_current`, readback, forget on a
   match, save the store if it changed. No `.reg` for a restore (as Region
   formats). Restored ids lose their pending choices.

### 5.9 Locked rows and policies

- **`DisablePersonalDirChange` set (decision):** a `kit::banner` at the top
  of the page: "Your organization doesn't allow changing these folders."
  Every row stays visible, read-only: no Change…, no Windows default, no
  Restore original; Open folder stays. Apply and Restore refuse
  (`PolicyBlocked`), History restores included.
- **Policy unreadable:** the same banner with "WinTune couldn't read your
  organization's folder policy, so changes are blocked." (`PolicyUnknown`)
  **(spec call; cost: a broken key blocks the page)**.
- **A folder inside OneDrive** (its live path equal to or inside a OneDrive
  folder of 3.7): the row is read-only. Pill "Managed by your
  organization" when `KFMBlockOptOut` is set and the row is a KFM folder
  (5.1, decision), else pill "Backed up by OneDrive" and the note "To move
  it, stop its backup in OneDrive: Settings > Sync and backup > Manage
  backup." (E11) **(spec call: the lock follows the folder's location, not
  the policy alone, so a Desktop that is not in OneDrive stays editable
  under `KFMBlockOptOut`, which forces only folders kept in OneDrive, E10;
  cost: a OneDrive folder that 3.7 cannot locate is not locked, checklist
  item 12)**. Because reads pass `KF_FLAG_DONT_VERIFY`, `FOLDERID_SkyDrive`
  still returns `%USERPROFILE%\OneDrive` after OneDrive is unlinked or
  uninstalled, so a folder left inside it stays locked and the note's
  advice cannot be followed. v1 keeps the rule; the reference doc names
  the case and checklist item 11 records it for the owner **(ruling
  R10)**.
- **A folder on a network path** (its live path starts with `\\`, or its
  volume is `DRIVE_REMOTE`): read-only, pill "On a network location", note
  "Change it with the tools your organization provides." **(spec call:
  usually Folder Redirection by Group Policy, 3.6, which WinTune does not
  fight; and v1 cannot write network paths back; cost: a home user whose
  folder is on a NAS cannot change it from WinTune in v1)**.
- A locked row keeps "Open folder" and, when a snapshot exists, its
  History entry; restoring it is refused with the lock's reason.

### 5.10 Scan

A background job like the other scans: at startup, on page open and after
each job, never while a job runs. It returns `UfScan { folders, places,
policy, account }`: per folder `get`, `get_default`, the `probe` of the
live path (for the "Folder missing" pill and the network lock), and the
`probe` of the snapshot path when one exists (for the menu items of 5.12)
**(spec call; cost: one probe per snapshot)**; `places()`; `policy()`;
the account check; and the `probe` of each default path that was read
(job thread), for rules 3, 4 and 6 to 8 on the page and the "(Windows will
create it)" line of 5.6 **(ruling R2)**. A failed `get` locks the row
(control disabled, error on hover); a failed `get_default` disables only
the "Windows default" item. A failed `places()` means rules 6 to 8 cannot
run: every pending choice shows an "Unreadable" note and Apply is
disabled with that reason; a Restore still goes to the engine, which
refuses with `Unreadable` **(ruling R7)**. A
scan drops the pending choices of rows it locks, and those equal to the
live path, as Accessibility keys' ruling R6. No change listener
**(spec call, as the other modules; cost: a change made in Explorer while
WinTune is open shows at the next scan)**.

**Folder missing (decision):** when the live path's probe is `Missing`,
the row shows a warning pill "Folder missing" and the note "Windows keeps
{title} in a folder that no longer exists. Programs that save here may
fail." Change…, Windows default and Restore original stay available; Apply
of other rows is not blocked. A probe that fails for another reason shows
no pill **(spec call; cost: an unreadable folder looks normal)**.

**Picking a folder (spec call):** "Change…" opens the injected
`pick_folder` (real: `rfd::FileDialog::new().set_directory(shown path if
it exists).pick_folder()`, already a dependency, on the UI thread as
Environment variables and Settings do today). The page then runs the form
rules and `probe` on the UI thread: the picker already blocked it, and
the probe makes only local calls on a non-network path (5.2). Cost: a
slow disk delays the page briefly once. The engine probes again.

### 5.11 Store and shared code

- **Store (decision):** `SnapshotStore<String>` in
  `user-folders-backups.json` under `app_data_dir()`, the value being the
  original path. A pinned example:
  `{"users":{"U":{"downloads":{"timestamp":"…","value":"C:\\Users\\U\\Downloads"}}}}`.
  An unreadable store blocks Apply and Restore (toast `tweaks.blocked`).
  A key this version does not know is listed with its raw id and its
  restore fails `UnknownSetting`.
- **The `.reg` net (decision):** before the first write of each Apply,
  `export_values(reg_source, &[USER_SHELL_FOLDERS_KEY, SHELL_FOLDERS_KEY],
  reg_dir, "user-folders")` with
  `USER_SHELL_FOLDERS_KEY = Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders`
  and `SHELL_FOLDERS_KEY = Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders`,
  under HKCU (the `mk_reg_source` target). It holds every value directly in
  the two keys (all the user's known folders, not only the six), no
  subkey, no delete line, a missing key skipped. Read only. The reference
  doc warns that importing it by hand writes the registry behind the API,
  needs an Explorer restart or a sign-out (E12), and puts back every value
  of both keys, AppData included **(spec call: the warning text)**.
- **Reused as is:** `ApiError` / `last_error`, `export_values`,
  `session_account_check`, the test `Fixture`, `persist::{load_json,
  save_json}`, `clock::now_local`, `RegTarget`, `SnapshotStore<V>`,
  `kit::path_label`, `AppEnv::open_folder`.
- **`AppEnv`:** `folders: Arc<dyn FoldersApi>`, `uf_store_path`, and
  `pick_folder: Arc<dyn Fn(Option<&Path>) -> Option<PathBuf> + Send +
  Sync>` **(spec call: injectable so headless tests and the screenshot
  mode pick without a dialog; cost: none)**. The account and `.reg` source
  reuse `input_account` and `mk_reg_source`. "Open folder" and "Open old
  folder" use the existing `open_folder` (`explorer.exe <path>`).
- **Cargo.toml (decision):** windows-sys feature `"Win32_System_Com"`. No
  new crate. Everything else is in `Win32_UI_Shell`, `Win32_Foundation` and
  `Win32_Storage_FileSystem`, already on (3.5, 3.9).

### 5.12 Page

- **Nav (decision):** "User folders" (fr "Dossiers personnels") in the
  Customize group after Accessibility keys, its own Segoe Fluent glyph: a
  new `kit::Icon::UserFolders`, distinct from the existing `Icon::Folder`,
  checked by the glyph test.
- **Header:** `kit::page_header` with the note "WinTune changes where
  Windows keeps these folders. It never moves your files: files already in
  a folder stay where they are. Programs that are open may keep using the
  old folder until you restart them." **(spec call: wording)**
- **Banners:** the account banner (as the other modules: "WinTune runs as
  {0}, but {1} is signed in. User folders would be changed for the wrong
  account."), which replaces the section; the policy banner of 5.9, above
  read-only rows.
- **Section** "Folders", six rows in catalog order. Each row
  (`kit::SettingRow`): the title and a one-line description ("Where
  Windows saves your downloads"); the shown path (pending, else live) in
  `kit::path_label`; when a choice is pending, a second line "Now: {live}"
  and the pill "Not applied"; the "Change…" button; the `…` menu
  (`kit::overflow_menu`, decision): "Restore original" (when a snapshot
  exists; disabled with "The original folder no longer exists" when its
  probe says missing), "Windows default ({path})" (5.7), "Open folder"
  (the live path; disabled when missing), "Open old folder" (when a
  snapshot exists; opens the snapshot's path, which is where the files
  were before WinTune's first change **(spec call: the original, not the
  path before the last Apply; the History report has each step; cost:
  none)**; disabled when missing). Pills: "Not applied", "Folder missing"
  (5.10), "Managed by your organization", "Backed up by OneDrive", "On a
  network location" (5.9). Under a row whose live path differs from its
  snapshot: the note "Files already in the old folder stay there."
  (decision). An invalid pending choice shows its rule in the note (5.3).
- **Search** (Ctrl+F) filters rows by title, search-box id `uf.search`.
- **Action bar** (`owns_action_bar`): "N changes not applied", Discard,
  Apply (disabled reasons: no changes, invalid choices, store unreadable,
  policy, job running). Apply opens the confirmation of 5.6.
- **Wiring** as Accessibility keys: `ActiveTab::UserFolders` (the test-only
  `ALL` array grows to 15), `history_module` "User folders",
  `ui/user_folders_state.rs` and `ui/user_folders_tab.rs`,
  `RunningJob::UserFolders { job, restore }`, `ReportKind::AppliedUserFolders`
  / `RestoredUserFolders`, `open_page` reload and scan,
  `ConfirmAction::ApplyUserFolders` and `RestoreUserFolders(Vec<String>)`,
  `reload_uf_store` and `request_uf_scan` at boot and in the jobs finish
  block, the search-box id, the shell tests that draw every page.
- **File sizes (spec call, project rule):** the job spawn and finish code
  for this module goes in a new `ui/user_folders_jobs.rs` (an `impl
  WinTuneApp` block), not in `ui/jobs.rs` (~3900 lines), which gets only
  the enum variants and the dispatch lines; the confirmation body in
  `ui/user_folders_confirm.rs` if the tab file would pass ~400 lines. Every
  new file stays under ~400 lines. Cost: none.

### 5.13 History and Home

- **History (decision):** module "User folders" (`record_history` with the
  English report), a filter chip, a Saved originals group
  (`OriginalsModule::UserFolders`), one row per snapshot named by the
  folder's title and described "Original: {path}, saved on {date}". Item
  and group restore run the restore job (5.8) after the confirmation.
- **Home tile:** "{0} folders changed by WinTune" / "1 folder changed by
  WinTune", this user's snapshot count, opening the page. No drift or
  missing-folder count on Home **(spec call, as the other modules; cost:
  a missing folder shows only on the page)**.

### 5.14 i18n

English and French for every text (decision), as literal `tr.t("…")` keys
in `i18n/strings.resx` and `i18n/strings.fr.resx`; engine reasons are enums
translated in `i18n/messages.rs`; report detail lines stay English.
- Keys **(spec call: the `uf.` prefix and these names; the builder may
  rename)**: `nav.user_folders`, `history.module.user_folders`,
  `job.apply_user_folders`, `job.restore_user_folders`,
  `home.user_folders_status`, `home.user_folders_status_one`,
  `report.applied_user_folders`, `report.applied_user_folders_one`,
  `report.restored_user_folders`, `report.restored_user_folders_one`,
  `uf.header_note`, `uf.search`, `uf.section.folders`, `uf.title.<id>` and
  `uf.desc.<id>` for the six ids, `uf.change`, `uf.now`,
  `uf.files_stay`, `uf.restore_original`, `uf.original_missing`,
  `uf.windows_default`, `uf.default_same`, `uf.open_folder`,
  `uf.open_old_folder`, `uf.pill.{not_applied,missing,managed,onedrive,network}`,
  `uf.note.{missing,onedrive,network}`, `uf.banner.{wrong_account,policy,policy_unknown}`,
  `uf.confirm.{title,title_one,restore_title,restore_title_one,line,default,will_create,files_stay,open_programs,desktop,button,restore_button}`,
  `uf.apply_blocked_invalid`, `uf.rule.*` (5.3), `uf.problem.*` (5.5,
  5.8), `uf.failure.*` (5.5).
- `messages.rs`: `uf_title`, `uf_description`, `uf_rule`, `uf_problem`,
  `uf_failure`, `uf_issue`; `history_module` and `history_action` learn
  "User folders".
- Paths are data and are never translated. The French titles are those
  Windows uses in Explorer (5.1).

## 6. Constraints

- Rust 1.88, egui/eframe 0.29.1, windows-sys 0.59 with `Win32_System_Com`
  added, winreg 0.52 for the read-only policy reads and `.reg`. No new
  crate.
- Never write `User Shell Folders`, `Shell Folders` or any other key;
  every `SHSetKnownFolderPath` and `create_current` on the job worker
  thread. The only calls on the UI thread are the folder picker, `probe`
  (5.10) and `open_folder`.
- Tests use `FakeFolders` and temp folders; nothing calls a real SET or a
  `KF_FLAG_CREATE` GET. The `.reg` export reads a sandbox under
  `HKCU\Software\WinTuneTest\<unique>` and writes to a temp folder.
- Follow CONTRIBUTING.md "Adding a tweak or a module" (the `regsnap` step
  is replaced by the API layer, as in the four API modules):
  `src/user_folders/` registered in `src/lib.rs`, the state and tab files,
  jobs, `history_panel.rs`, `originals.rs`, `confirm.rs`, `home.rs`,
  `shell.rs`, `test_support.rs`, the page in
  `shell_pages_draw_no_english_only_text_in_french`.
- Files under ~400 lines (project rule): `src/user_folders/` is split into
  `mod.rs` (doc comment, drift tests), `catalog.rs`, `paths.rs`,
  `validate.rs`, `backend.rs` (trait, real backend, COM guard), `fake.rs`,
  `engine.rs` (scan, apply), `restore.rs`, `store.rs` **(spec call: the
  split; the builder may cut differently within the limit)**.
- README module count (ten to eleven) and an ARCHITECTURE.md chapter
  "User folders engine" (catalog, paths, validation, backend and COM
  scope, scan, apply, restore, locks, a store table row) (decision).

## 7. Delivery

**Two PRs (spec call: the global rule of one concern and ~400 lines per
PR; the earlier modules shipped as one PR each; cost: the engine lands
one PR before anyone can use it):**
1. `feat/user-folders-1`: the windows-sys feature, `src/user_folders/`
   (catalog, paths, validate, backend, fake, engine, restore, store) with
   their tests, and the `## User folders` section of
   `docs/registry-reference.md` with its drift test. No UI.
2. `feat/user-folders-2`: the page, its state, jobs, confirmation and
   wiring, History and Home, i18n, the icon, screenshots, README and
   ARCHITECTURE.

Commit titles in Conventional Commits (`feat(user-folders): …`). Each PR
passes `.\scripts\check.ps1` before it is pushed.

### 7.1 Tests

Fake backend and temp folders only; never a real SET (decision).
- **Catalog:** six ids in catalog order; keys unique and pinned; `from_key`
  round trip; each GUID equals its windows-sys constant and the GUID text
  of 3.3 (`windows_sys::core::GUID` has no `PartialEq` or `Debug`, so the
  test compares `data1` to `data4`, or `u128`s, through a local helper,
  ruling R12); the five flag values of 3.4 equal their windows-sys constants;
  local `DRIVE_FIXED` is 3.
- **Paths (pure):** `/` read as `\`; `D:\` kept, `D:\x\` trimmed; doubled
  `\` collapsed; drive letter upper-cased; `\\server\share`, `\\?\C:\x`,
  `\\.\C:`, `C:x`, `x`, `C:\a\..\b`, `C:\a\.\b`, `C:\a \b`, `C:\a.\b`
  refused with the right rule; 259 units accepted, 260 refused, a
  character outside the BMP counting 2; key equality ignores case
  (`C:\Users\Me` = `c:\users\me`); inside / containing with and without a
  shared prefix (`D:\Music` is not inside `D:\Mus`); a `\\?\` final path
  stripped, a `\\?\UNC\` final path read as network.
- **Validation (pure):** each rule of 5.3 accepted and refused at its edge,
  with `PathFacts` built by hand: missing, not a directory, each drive type
  (only 3 passes), drive root and mounted-folder root, equal / inside /
  containing another folder's live path and its pending path, a swap of
  two folders refused, T inside F's own live path accepted, the profile
  and its parent refused and a profile subfolder accepted, each protected
  location equal / inside / containing, inside a OneDrive folder, a hit on
  the final form only (a junction into Program Files), a Windows default
  that is missing accepted and one that is a file refused `NotADirectory`
  (ruling R3), a `NotProbed` path on a non-fixed drive refused
  `NotFixedDrive` (ruling R5), a `\\?\Volume{…}` final form refused
  `NotAbsolute` (ruling R6).
- **Store:** the JSON shape pinned (5.11); the other modules' byte pins
  unchanged.
- **Engine (`FakeFolders`):** each refusal (account, policy set, policy
  unreadable, invalid choice, unreadable live or default, `places`
  failure, a locked OneDrive or network row, store not saved, `.reg`
  failure with rollback) writes nothing; first touch snapshots the live
  path and a second Apply keeps it; write order is catalog order; SET
  failure, readback failure, mismatch and create failure are reported and
  the next folder is still written; `create_current` is called once for a
  Windows default target and never for a picked folder; a picked folder
  equal to the default is treated as default; readback compared by key
  (a case-only difference is a match); forget on match; a refused SET
  forgets the first-touch snapshot it took. Restore: whole refusal on
  account, policy, unreadable; per-id `NoOriginal`, `UnknownSetting`,
  `OriginalMissing`, overlap and lock while the others are restored; no
  network, drive or system rule; no `create_current`; no `.reg`; forget on
  match.
- **`.reg`:** the export holds the direct values of both keys in the
  sandbox, no subkey, no delete line; a missing `Shell Folders` key is
  skipped.
- **UI (headless, `TempIcons`):** the page draws in both languages; a
  picked folder becomes pending with "Now: …" and "Not applied"; an
  invalid pick shows its rule and disables Apply; Apply opens the
  confirmation with old → new lines, the files sentence and the Desktop
  line when Desktop changes; Cancel writes nothing; "Folder missing" pill;
  the three lock pills and their disabled controls; the policy and
  account banners; "Windows default" disabled cases; "Restore original"
  and "Open old folder" disabled when the snapshot path is missing; "Open
  folder" calls `open_folder` with the live path; a scan drops pending
  choices of rows it locks; History rows and the Home tile.
- **Icons:** the new glyph in the icon list and distinct from the others.
- **One real read-only test** (as the other modules): every real `get` and
  `get_default`, `places()` and `policy()` once, inside the COM guard;
  each path is absolute (drive-absolute, or UNC for a live path on a
  managed machine) and non-empty; each default ends with its 3.3 leaf
  (`\Desktop`, `\Documents`, …) and is inside the profile; `probe` of the
  temp folder is a directory with a volume root. Never `set`, never
  `create_current`. Not `#[ignore]`d; `#[ignore]` only if CI shows it
  flaky.

### 7.2 Docs and drift test

- `docs/registry-reference.md` gets a `## User folders` section
  (decision): what WinTune reads (`SHGetKnownFolderPath` with
  `KF_FLAG_DONT_VERIFY`, with `KF_FLAG_DEFAULT_PATH`, the two policy
  values, the `.reg` read of both keys), what it writes (only through
  `SHSetKnownFolderPath`, flags 0, NULL token; the `KF_FLAG_CREATE` GET
  after a reset to the Windows default; never the registry), the 3.3
  table with every GUID and `User Shell Folders` value name, the rules of
  5.3, the store file, the `.reg` net and its import warning, an Evidence
  table (3.10) with the Conflicts of 8.1, the non-goals, and "#### Pre-merge
  checklist (User folders)".
- A drift test in `src/user_folders/mod.rs` like Region formats': it
  slices the `## User folders` section up to the next `## ` (CRLF aware)
  and asserts it names every id in backticks, every GUID in braces in
  upper case, `` `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders` ``,
  `` `user-folders-backups.json` ``, `` `SHSetKnownFolderPath` ``,
  `` `SHGetKnownFolderPath` ``, `` `KF_FLAG_DEFAULT_PATH` ``,
  `` `DisablePersonalDirChange` ``, `` `KFMBlockOptOut` `` and "Pre-merge
  checklist (User folders)". A second test proves it reads only that
  section; a third that the slice is CRLF aware.

### 7.3 Screenshot test

- `src/ui/screenshots.rs`: `slug()` gains `ActiveTab::UserFolders =>
  "user-folders"`; the page appears in the four variants through
  `ActiveTab::ALL` (decision).
- The fake is seeded **(spec call; cost: none)**: Desktop, Documents and
  Music at their defaults under `C:\Users\Demo`; Downloads at
  `D:\Downloads` with a snapshot `C:\Users\Demo\Downloads` (shows "Files
  already in the old folder stay there", the `…` menu, a History row and
  the Home tile); Pictures at `C:\Users\Demo\OneDrive\Pictures` with
  `C:\Users\Demo\OneDrive` as a OneDrive folder ("Backed up by OneDrive");
  Videos at `E:\Videos`, missing ("Folder missing"). Policy not set.
- `add_pending_changes` adds Documents → `D:\Documents` (a fake probe entry
  makes it a fixed-drive directory), so the plain shots show "Not
  applied". One `Extra` scenario, `en-light-user-folders-confirm`, presses
  Apply to capture the 5.6 dialog; `Driver::setup` clears that pending
  choice and the confirmation, as it does for the Filter Keys extra.
  `busy()` also waits for `uf_scan_needed || uf_scan_job.is_some()`. The
  page joins the French drawing test (decision).

### 7.4 Pre-merge checklist

To verify on a real PC; the owner records each result. Items 1 to 3, 5 to
8, 10, 11, 14 and 15 are the decided candidates; items 4, 9, 12 and 13 are
spec calls.

1. Change Downloads to `D:\Test`, Apply: the readback matches (no
   Mismatch); Explorer's Downloads (navigation pane and Quick access) opens
   `D:\Test`. Result: ______
2. With Downloads at `D:\Test`, download a file in a browser: it lands in
   `D:\Test` (record whether the browser needed a restart). Result: ______
3. The files that were in the old Downloads are still there, untouched,
   and "Open old folder" opens it. Result: ______
4. On a test account, from PowerShell (`Add-Type` with a P/Invoke of
   `SHSetKnownFolderPath`), redirect Music to a path that does not exist:
   record whether the call returns an error. Put Music back the same way.
   WinTune never relies on it (O1). Result: ______
5. Restore original from the row: Downloads is back at the profile path,
   the snapshot is gone, History shows the restore. Result: ______
6. Windows default after renaming the default Downloads folder away: the
   confirmation says Windows will create it; after Apply it exists, with
   its Explorer name ("Downloads" / "Téléchargements") and icon. Rename the
   old folder back afterwards. Result: ______
7. After a change, record when Explorer shows the new location: open
   windows, new windows, after an Explorer restart, after sign-out (O2).
   Result: ______
8. Set Videos to a test folder, Apply, delete that test folder: the scan
   shows "Folder missing"; Restore original works. Result: ______
9. After a change, `reg query "HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders"`
   shows the new value; after Restore original of a folder inside the
   profile, record whether it is stored as `%USERPROFILE%\…` again (3.2).
   Result: ______
10. Set `DisablePersonalDirChange`=1 under the HKCU policy key (test
    machine), rescan: the banner shows, every change is blocked, History
    restore is refused. Remove the value. Result: ______
11. On a machine with OneDrive backing up Desktop, Documents or Pictures:
    those rows show "Backed up by OneDrive" and cannot be changed; record
    what OneDrive shows. With `KFMBlockOptOut`=1 (test machine) the pill
    reads "Managed by your organization". Then unlink OneDrive (test
    account) and rescan: record whether the rows stay "Backed up by
    OneDrive" (expected in v1, ruling R10). Result: ______
12. With a work or school OneDrive: the folder is found (its path matches
    `OneDriveCommercial`) and rows inside it are locked (O3). Result:
    ______
13. Pick a folder on a USB thumb drive, then on a USB hard disk: record
    `GetDriveTypeW` for each (the first refused, the second probably
    accepted, 3.9). Result: ______
14. Sign out and in after a change: WinTune, Explorer and the Location tab
    of the folder's Properties show the new path. Restore it. Result:
    ______
15. Open the `.reg` of an Apply: it holds the direct values of `User Shell
    Folders` and `Shell Folders`, no subkey, no delete line. Result: ______

## 8. Conflicts and open questions

### 8.1 Conflicts with the decisions

- **`KF_FLAG_CREATE` on the SET (5.7).** The decisions say to pass
  `KF_FLAG_CREATE` for the Windows default. Learn allows it only with the
  GET functions (E3). Kept in intent: a GET with `KF_FLAG_CREATE` right
  after the SET, only for a Windows default target.
- **"Unexpanded form if available" (5.5 step 5).** No documented API
  returns the unexpanded form, so the snapshot is the expanded path. Not a
  disagreement with a fact, recorded because the decision's first choice
  does not happen.
- **`SHChangeNotify(SHCNE_ASSOCCHANGED?)` (3.8).** The decisions left it
  to the docs: that event is documented for file associations only, and
  no event is documented for a redirect, so nothing is sent.
- **`KF_FLAG_DONT_UNEXPAND` (3.2).** Not a decision conflict but a Learn
  one: the SET page and the flag page say opposite things. WinTune passes
  0.

### 8.2 Open questions for the owner

None. The OBSERVED and FOLKLORE items stay tagged in the reference doc
until the checklist is run.

## 9. Left to the builder

- Module layout within the ~400-line limit (6) and the names of types,
  enums, keys and functions, including `UfId`, `UfChoice`, `PathFacts`,
  `Places`, `PolicyState`, `UfRule`, `UfProblem`, `UfFailure`, `UfIssue`.
- The nav glyph, checked against the Fluent icon list and distinct from
  the others (decision).
- The GET buffer for `GetVolumePathNameW` (a `MAX_PATH` buffer, or a size
  from the path length as Learn suggests, E17).
- English and French wording, within the meanings given here.
- Whether the COM guard is one type shared by every real method or a
  helper that wraps a closure.

### 9.1 Builder-check rulings

The builder check (2026-12-06) found no blocking gap and eleven minor
ones, each with a default. Every ruling below is a **controller call**: R1
to R11 take the check's default as written, R12 records two code facts.
Each is folded into the section it touches and marked there.

- **R1 (5.2, 5.3 rule 1): the accepted form is what is written.** The SET
  receives the accepted normal form; the pending choice, the confirmation,
  the snapshot and the readback key use it too. The final form
  (`canonicalize`) is used only for the rule checks. `NotCanonical` is
  renamed `RelativeComponent`: the refusal of a `.` or `..` component.
- **R2 (5.5 step 3, 5.10): probes of the default and of live paths.** The
  scan also probes each default path it read (job thread), so the page can
  check rules 3, 4 and 6 to 8 on a "Windows default" choice and show
  "(Windows will create it)". The engine probes each touched folder's live
  path (unless it starts with `\\`) and each target before validating.
- **R3 (5.3 rule 2, 5.7): the Windows-default waiver covers only
  `Missing`.** `NotADirectory` always refuses, the default included, so a
  file named like the default never becomes a folder's location.
- **R4 (5.5 step 3): `get_default` of every touched folder.** A failure
  refuses only a `WindowsDefault` choice; for a picked folder it only means
  the choice is not treated as the default.
- **R5 (5.4 `probe`, 5.10): drive type first.** `probe` calls
  `GetDriveTypeW` on the drive root first and, when it is not
  `DRIVE_FIXED`, returns at once (`kind: NotProbed`, the drive type only):
  no metadata, no volume path, no canonicalize, so a mapped network drive
  never stalls the UI thread. Validation checks rule 3 before rule 2, so
  such a path reads `NotFixedDrive`.
- **R6 (5.2): other final forms are refused.** A final form that is
  neither `\\?\X:\…` nor `\\?\UNC\…` (for example `\\?\Volume{GUID}\…`) is
  refused as `NotAbsolute` and never compared. (The check's default named
  `Unreadable` or `NotAbsolute`; `NotAbsolute` is chosen because no error
  code exists to report.)
- **R7 (5.10): `places()` failure at scan time.** Rules 6 to 8 cannot run:
  every pending choice shows an "Unreadable" note and Apply is disabled
  with that reason; a Restore still goes to the engine, which refuses with
  `Unreadable`. (Page behaviour, PR 2; the scan keeps the `Result`.)
- **R8 (5.4 `policy`): `read_policy(hkcu, hklm)`.** The policy rules
  (missing key or value, 0, non-zero, another type, unreadable key) live
  in `read_policy(hkcu: &RegTarget, hklm: &RegTarget) -> Result<PolicyState,
  ApiError>`; the real backend passes `RegTarget::current_user()` and
  `RegTarget::local_machine()`, tests pass two targets under the HKCU
  sandbox.
- **R9 (5.4): HRESULT codes print in hex.** `ApiError { code: hr as u32 }`;
  this module's English and translated texts print a code with the high
  bit set as `0x{:08X}`, every other code (Win32: 13, `GetLastError`, I/O)
  in decimal.
- **R10 (5.9, 7.4 item 11): the OneDrive lock after OneDrive is gone.**
  Kept as specified for v1; the reference doc names the case (a folder
  left in `%USERPROFILE%\OneDrive` stays locked after unlinking) and
  checklist item 11 records it for the owner.
- **R11 (5.8): a nested original is still refused on Restore.** The
  rule-5 overlap check stays (E12 risk); the `Invalid` text names the
  other folder, and the reference doc records the case.
- **R12 (3.5, 7.1): two code facts.** `COINIT_*` are `i32` in windows-sys
  and need a cast to `u32` like the `KF_FLAG_*` values;
  `windows_sys::core::GUID` has no `PartialEq` (nor `Debug`), so tests
  compare its fields (or a local helper that turns it into a `u128`).

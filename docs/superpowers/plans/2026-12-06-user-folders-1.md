# User folders PR 1 (engine) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Execution method (chosen): **subagent-driven**.

**Goal:** The engine of the "User folders" module (French "Dossiers personnels"): read, validate, change, snapshot and restore the location of Desktop, Documents, Downloads, Music, Pictures and Videos through `SHGetKnownFolderPath` / `SHSetKnownFolderPath`, with the `.reg` net and the `## User folders` section of the registry reference. No UI (PR 2).

**Architecture:** A new `src/user_folders/`, registered as `pub mod user_folders;` in `src/lib.rs`:
- `catalog.rs` (pure): `UfId`, the descriptor table, the flag and drive constants, `UfChoice` / `UfChange`.
- `issues.rs` (pure): `UfRule`, `UfProblem`, `UfFailure`, `UfIssue`, their English text, `code_text` (ruling R9).
- `paths.rs` (pure): accepted normal form, comparison key, inside / same, final form (spec 5.2).
- `facts.rs` (pure data): `PathKind`, `PathFacts`, `Places`, `PolicyState`, `UfLock`.
- `validate.rs` (pure): the rules of spec 5.3 and the locks of 5.9.
- `backend.rs`: `FoldersApi`, the real `ShellFolders`, the COM scope; the only file with `unsafe`.
- `policy.rs`: `read_policy` over two `RegTarget`s (ruling R8), winreg read-only.
- `fake.rs` (`#[cfg(test)]`): `FakeFolders`.
- `store.rs`: `user-folders-backups.json` and the `.reg` of the two shell-folder keys.
- `engine.rs`: scan and Apply. `restore.rs`: Restore.
- `mod.rs`: `//!` doc, `pub use` of each submodule, the drift tests.

Apply mirrors Region formats (`src/region_formats/engine.rs`): account → policy → fresh reads and probes → validate and locks → snapshot → store + `.reg` → SET per folder in catalog order with readback → forget.

**Tech Stack:** Rust 1.88, windows-sys 0.59 (+ `Win32_System_Com`), winreg 0.52 (read-only policy reads and `.reg`), serde. No new crate.

**Spec:** `docs/superpowers/specs/2026-12-06-user-folders-design.md` (binding: every **(spec call)**, every Conflict of 8.1, every ruling R1-R12 of 9.1). This plan covers spec 7 item 1 (`feat/user-folders-1`) only.

## Global Constraints

- Run cargo and `.\scripts\check.ps1` only from the PowerShell tool, never from the Bash tool (the Bash sandbox virtualizes the registry). Write files with the Write/Edit tools, never Bash heredocs (they mangle backslashes).
- Tests touch only `HKCU\Software\WinTuneTest\<unique>` (`sysparams::test_support::Fixture`, `regsnap::test_support::Sandbox`) and temp folders. No test calls the real `SHSetKnownFolderPath` or a `KF_FLAG_CREATE` GET (`ShellFolders::set` / `create_current`), writes HKCU or HKLM outside the sandbox, or opens Explorer. One real read-only test is allowed (Task 3: every `get` and `get_default`, `places()`, `policy()` (a read-only winreg read of the real HKCU / HKLM policy keys, allowed by spec 7.1), and `probe` of temp folders), plus the STA-thread COM scope test (real `CoInitializeEx` / `CoUninitialize`, no known-folder call). Neither writes anything.
- No new crate. The only `Cargo.toml` change is the windows-sys feature `"Win32_System_Com"` (Task 3). `Cargo.lock` must not change (`git diff --stat` checks it in Task 3).
- The existing store byte-pin tests (`the_store_file_bytes_do_not_change` in `src/mouse_keyboard/store.rs` and `src/visual_effects/store.rs`) stay green and unchanged. No file outside `Cargo.toml`, `src/lib.rs`, `src/user_folders/` and `docs/registry-reference.md` changes.
- Files under ~400 lines of non-test code (the precedent of `src/region_formats/` and `src/accessibility_keys/`: the inline `mod tests` may take a file past it). `unsafe` only in `src/user_folders/backend.rs`, each block with a `// SAFETY:` comment.
- **Dead code (decided once):** `pub mod user_folders;` in `lib.rs` and `pub use <sub>::*;` in `mod.rs` for every non-test submodule, so every `pub` item is reachable from outside the crate and never dead. A non-test item with no non-test caller is `pub`, never `pub(crate)`; test-only items live under `#[cfg(test)]` and are exempt from the `pub` rule (the fake's `pub(crate)` items and `test_support`), but each must be used by a test in the task that adds it, or clippy `--all-targets` reports dead code at that commit. No `#[expect(dead_code)]` / `#[allow(dead_code)]` in this PR; if clippy reports dead code, make the item `pub` (or move it under `#[cfg(test)]`), do not add an attribute.
- `probe` is only ever called on a string `normalize_path` accepted (spec 5.4: it never sees a UNC or device path). The engine probes a live, default or stored path only after `normalize_path` accepts it.
- Small per-module helper copies follow the house pattern, as in earlier modules (`account_problem`, `utf16_file`, a private `wide`, UTF-16 decoding, the drift section slicers): module independence over a shared-helper refactor, which is a separate change. A reviewer's "duplication" finding on these is settled by this line.
- The SET receives the accepted normal form; pending choices, snapshots and readback comparison use it; the final form is for rule checks only (ruling R1).
- Never write `User Shell Folders`, `Shell Folders` or any key (spec 6). `SHSetKnownFolderPath` flags 0, token NULL; reads `KF_FLAG_DONT_VERIFY`; no notification broadcast (spec 3.8).
- Conventional Commits, one commit per task, in task order, on `feat/user-folders-1`. No attribution lines. lefthook hooks run; never `--no-verify`.
- Show TDD RED (the failing run, its output pasted in the task report) before GREEN for every test-first step.
- Definition of done per task: `.\scripts\check.ps1` passes (fmt, clippy `-D warnings`, tests). Task 7 also runs `cargo build --release --locked` once.
- Never launch `WinTune.exe` (it requests elevation).

## Review Focus

1. **The same folder written differently** (`d:/downloads/`, `D:\\Downloads\`, `d:\DOWNLOADS`) as another folder's live or pending path: refused `SameAsOther`, never written. (Task 2: `a_differently_written_path_is_the_same_folder`.)
2. **A file where the Windows default should be** (a file named `Downloads` in the profile): `NotADirectory`, nothing written, no `create_current` (ruling R3). (Task 5: `a_file_at_the_default_path_writes_nothing`.)
3. **A folder changed in Explorer between the scan and Apply** so that it now equals another folder's target: the fresh step-3 reads see it, `SameAsOther`, nothing written. (Task 5: `a_change_made_outside_after_the_scan_is_seen`.)
4. **A folder picked through a junction** (`D:\Link` → `D:\Data\Music`): the SET receives `D:\Link` as picked, the readback of `D:\Link` is a match, the rules ran on both forms (ruling R1). (Task 5: `a_junction_is_written_as_picked`.)
5. **A hand-edited or old store** (unknown id; an original that is UNC, relative or on a non-fixed drive): `UnknownSetting` / `Invalid { rule }` for that id, no probe of a UNC path, the other ids restored. (Task 6: `a_stored_unc_or_relative_original_is_refused_without_a_probe`.)

---

## File Structure

- **Create (Task 1):** `src/user_folders/{mod,catalog,issues,paths,facts}.rs`. **Modify:** `src/lib.rs`.
- **Create (Task 2):** `src/user_folders/validate.rs`. **Modify:** `mod.rs`.
- **Create (Task 3):** `src/user_folders/{backend,policy}.rs`. **Modify:** `Cargo.toml`, `mod.rs`.
- **Create (Task 4):** `src/user_folders/{fake,store}.rs`. **Modify:** `mod.rs`.
- **Create (Task 5):** `src/user_folders/engine.rs`. **Modify:** `mod.rs`.
- **Create (Task 6):** `src/user_folders/restore.rs`. **Modify:** `mod.rs`, `engine.rs` (shared helpers become `pub(super)` if needed).
- **Modify (Task 7):** `src/user_folders/mod.rs` (drift tests), `docs/registry-reference.md`.

---

### Task 1: Catalog, issues and the path normal form (model: sonnet)

**Files:**
- Create: `src/user_folders/{mod,catalog,issues,paths,facts}.rs`
- Modify: `src/lib.rs` (`pub mod user_folders;` in alphabetical order, after `ui`, before `visual_effects`)

**Interfaces — Consumes:** `crate::sysparams::AccountCheck`; `windows_sys::Win32::UI::Shell::{FOLDERID_*, KF_FLAG_*}`; `windows_sys::core::GUID`.

**Interfaces — Produces (`catalog.rs`):**
- `#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)] pub enum UfId { Desktop, Documents, Downloads, Music, Pictures, Videos }` (`Ord` = catalog = write order) with `pub const ALL: [UfId; 6]`, `key()` (`"desktop"` … `"videos"`), `from_key(&str) -> Option<UfId>`, `english_title()` (`"Desktop"`, `"Documents"`, `"Downloads"`, `"Music"`, `"Pictures"`, `"Videos"`), `guid() -> GUID` (the windows-sys `FOLDERID_*`), `value_name() -> &'static str` (spec 3.3 last column: `Desktop`, `Personal`, `{374DE290-123F-4565-9164-39C4925E467B}`, `My Music`, `My Pictures`, `My Video`), `default_leaf() -> &'static str` (`"Desktop"` … `"Videos"`), `kfm_folder() -> bool` (Desktop, Documents, Pictures).
- `pub struct UfDescriptor { pub id: UfId, pub guid: GUID, pub value_name: &'static str }` and `pub const UF_DESCRIPTORS: [UfDescriptor; 6]` (catalog order; `guid()` and `value_name()` read it).
- `pub fn guid_string(g: &GUID) -> String`: `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}`, upper-case hex (used by the tests and the drift test; ruling R12: `GUID` has no `PartialEq` / `Debug`).
- `pub const GET_FLAGS: u32` (`KF_FLAG_DONT_VERIFY as u32`), `pub const DEFAULT_FLAGS: u32` (`(KF_FLAG_DEFAULT_PATH | KF_FLAG_NOT_PARENT_RELATIVE | KF_FLAG_DONT_VERIFY) as u32`), `pub const CREATE_FLAGS: u32` (`KF_FLAG_CREATE as u32`).
- `pub const DRIVE_FIXED: u32 = 3;` and `pub const DRIVE_REMOTE: u32 = 4;` with a doc line citing Learn `GetDriveTypeW` (spec 5.3 rule 3; `Win32_System_WindowsProgramming` stays off).
- `#[derive(Debug, Clone, PartialEq, Eq)] pub enum UfChoice { Folder(String), WindowsDefault }`; `#[derive(Debug, Clone, PartialEq, Eq)] pub struct UfChange { pub id: UfId, pub choice: UfChoice }`.

**Interfaces — Produces (`issues.rs`):**
- `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum UfRule { Empty, NotAbsolute, NetworkPath, RelativeComponent, TrailingSpaceOrDot, TooLong, Missing, NotADirectory, NotFixedDrive, DriveRoot, SameAsOther { other: UfId }, InsideOther { other: UfId }, ContainsOther { other: UfId }, ProfileRoot, SystemLocation, InsideOneDrive, Unreadable(u32) }`.
- `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum UfRead { Folder(UfId), Default(UfId), Places }`.
- `UfProblem { Invalid { id: UfId, rule: UfRule }, UnknownSetting(String), Unreadable { what: UfRead, code: u32 }, WrongAccount { process: String, session: String }, AccountUnknown(String), PolicyUnknown(u32), PolicyBlocked, ManagedByOneDrive { id: UfId, by_policy: bool }, ManagedNetwork { id: UfId }, NotSaved(String), NoOriginal(String), OriginalMissing { id: UfId, path: String } }`.
- `UfFailure { SetFailed { id: UfId, code: u32 }, NotCreated { id: UfId, code: u32 }, Unverified { id: UfId, code: u32 }, Mismatch { id: UfId, wanted: String, read: String }, StoreNotSaved(String) }`; `UfIssue { Problem(UfProblem), Failure(UfFailure) }` (all `Debug, Clone, PartialEq, Eq`).
- `pub fn account_problem(check: &AccountCheck) -> Option<UfProblem>` (as Region formats').
- `pub fn code_text(code: u32) -> String` (ruling R9): `code & 0x8000_0000 != 0` → `format!("0x{code:08X}")`, else decimal.
- `pub fn english_rule(rule: UfRule) -> String` and `pub fn english_issue(issue: &UfIssue) -> String`: worded like Region formats' (`src/region_formats/engine.rs` `english_issue`), every code through `code_text`, folders by `english_title()`. Fixed texts: `SameAsOther` → `Same folder as {other}`; `InsideOther` → `Inside the {other} folder`; `ContainsOther` → `Contains the {other} folder` (ruling R11: the other folder is named); `OriginalMissing` → `{title}: The original folder no longer exists: {path}. Choose Windows default instead.`; `Mismatch` → `{title}: Windows kept {read} instead of {wanted}`.

**Interfaces — Produces (`paths.rs`):**
- `pub const MAX_PATH_UNITS: usize = 259;`
- `pub fn normalize_path(raw: &str) -> Result<String, UfRule>` (spec 5.2, accepted form). In order: `/` → `\`; empty → `Empty`; starts with `\\?\` or `\\.\` → `NotAbsolute` (plan call 1); other `\\` start → `NetworkPath`; not `<ASCII letter>:\` → `NotAbsolute` (covers `C:x`, `x`, `\x`); split the rest on `\`, drop empty components (collapses `\\`, drops the trailing `\`); a `.` or `..` component → `RelativeComponent`; a component ending in `' '` or `'.'` → `TrailingSpaceOrDot`; join as `X:\a\b` with the letter upper-cased (`D:\` stays `D:\`); UTF-16 length > 259 → `TooLong`.
- `pub fn path_key(path: &str) -> String`: `/` → `\`, a trailing `\` dropped except in `X:\`, every char `to_lowercase` (spec 5.2; never refuses, so it also keys Windows' own paths such as an environment variable with a trailing `\`).
- `pub fn same_path(a: &str, b: &str) -> bool` (keys equal); `pub fn is_inside(child: &str, parent: &str) -> bool` (strictly inside: key(child) starts with key(parent) + `\`, or key(parent) is a drive root `x:\` and key(child) is longer and starts with it).
- `pub fn drive_root_of(path: &str) -> String` (`"D:\\"` from an accepted form).
- `#[derive(Debug, Clone, PartialEq, Eq)] pub enum FinalForm { Local(String), Network, Other }` and `pub fn final_form(canonical: &str) -> FinalForm`: `\\?\UNC\…` → `Network`; `\\?\X:\…` → `Local("X:\…")`; another `\\` start → `Network`; `X:\…` → `Local` as is; anything else (`\\?\Volume{…}\…`) → `Other` (ruling R6).

**Interfaces — Produces (`facts.rs`):**
- `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum PathKind { Dir, NotDir, Missing, NotProbed, Unreadable(u32) }` (`NotProbed`: drive not fixed, ruling R5).
- `#[derive(Debug, Clone, PartialEq, Eq)] pub struct PathFacts { pub kind: PathKind, pub drive: u32, pub volume_root: Option<String>, pub final_path: Option<String> }` (`final_path` = raw `canonicalize` output).
- `#[derive(Debug, Clone, PartialEq, Eq)] pub struct Places { pub profile: String, pub protected: Vec<String>, pub onedrive: Vec<String> }`.
- `#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)] pub struct PolicyState { pub personal_dir_change_disabled: bool, pub kfm_block_opt_out: bool }`.
- `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum UfLock { OneDrive { by_policy: bool }, Network }`.
- `pub fn onedrive_folders(skydrive: Option<String>, env: &[Option<String>]) -> Vec<String>`: SkyDrive first, then the env values; empty values dropped; duplicates (by `path_key`) dropped.

- [ ] **Step 1: Write the failing tests.**
  `catalog.rs`:
  - `ids_are_the_spec_table_in_order`: `ALL.map(key) == ["desktop", "documents", "downloads", "music", "pictures", "videos"]`, unique; `from_key` round-trips; `from_key("Desktop") == None`; `kfm_folder` true for exactly Desktop, Documents, Pictures; `value_name` per spec 3.3.
  - `each_guid_is_the_spec_text`: `guid_string(&id.guid())` equals the 3.3 GUID for all six (`{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}`, `{FDD39AD0-238F-46AF-ADB4-6C85480369C7}`, `{374DE290-123F-4565-9164-39C4925E467B}`, `{4BD8D571-6D19-48D3-BE97-422220080E43}`, `{33E28130-4E1E-4676-835A-98395C3BC3BB}`, `{18989B1D-99B5-455B-841C-AB7C74E4DDFC}`); and for `FOLDERID_Profile`, `Windows`, `ProgramFiles`, `ProgramFilesX86`, `ProgramData`, `RoamingAppData`, `LocalAppData`, `SkyDrive` the texts of spec 3.3. `UF_DESCRIPTORS[i].id == ALL[i]`.
  - `flag_values_are_the_documented_ones`: `KF_FLAG_DEFAULT_PATH as u32 == 0x400`, `KF_FLAG_NOT_PARENT_RELATIVE == 0x200`, `KF_FLAG_DONT_UNEXPAND == 0x2000`, `KF_FLAG_DONT_VERIFY == 0x4000`, `KF_FLAG_CREATE == 0x8000`; `GET_FLAGS == 0x4000`, `DEFAULT_FLAGS == 0x4600`, `CREATE_FLAGS == 0x8000`; `DRIVE_FIXED == 3`, `DRIVE_REMOTE == 4`.
  `issues.rs`:
  - `code_text_prints_hresults_in_hex`: `0x8007_0005` → `"0x80070005"`, `13` → `"13"`, `5` → `"5"`.
  - `english_texts_name_the_folder`: `Invalid { Music, InsideOther { other: Documents } }` → `"Music: Inside the Documents folder"`; `Failure(SetFailed { Downloads, 0x80070005 })` contains `"Downloads"` and `"0x80070005"`; `OriginalMissing` text as above; `account_problem(&AccountCheck::Same) == None`, `Different` → `WrongAccount`, `Unknown` → `AccountUnknown`.
  `paths.rs` (spec 7.1 "Paths"):
  - `normal_form`: `"d:/x/"` → `"D:\x"`; `"D:\"` → `"D:\"`; `"D:\x\"` → `"D:\x"`; `"C:\\a\\\\b"` (doubled) → `"C:\a\b"`; `"c:\Users"` → `"C:\Users"`.
  - `refusals_name_their_rule`: `""` → `Empty`; `\\server\share` → `NetworkPath`; `//server/share` → `NetworkPath`; `\\?\C:\x` and `\\.\C:` → `NotAbsolute`; `C:x`, `x`, `\x` → `NotAbsolute`; `C:\a\..\b`, `C:\a\.\b` → `RelativeComponent`; `C:\a \b`, `C:\a.\b`, `C:\a\b.` → `TrailingSpaceOrDot`.
  - `length_counts_utf16_units`: `C:\` + 256 `a` (259 units) accepted; 257 `a` (260) → `TooLong`; `C:\` + 254 `a` + `"😀"` (259 units) accepted; `C:\` + 255 `a` + `"😀"` (260 units) → `TooLong`.
  - `keys_ignore_case_and_inside_needs_a_separator`: `same_path(r"C:\Users\Me", r"c:\users\me")`; `same_path(r"D:\x\", r"d:\X")`; `is_inside(r"D:\Music\a", r"D:\Music")`; `!is_inside(r"D:\Music", r"D:\Mus")`; `!is_inside(r"D:\Music", r"D:\Music")`; `is_inside(r"D:\x", r"D:\")`; `!is_inside(r"D:\", r"D:\")`.
  - `final_forms`: `\\?\C:\x` → `Local("C:\x")`; `\\?\UNC\srv\share\x` → `Network`; `\\?\Volume{0b4c…}\x` → `Other`; `C:\x` → `Local`.
  `facts.rs`:
  - `onedrive_folders_dedupe_and_skip_empty`: `(Some(r"C:\Users\U\OneDrive"), [Some(r"C:\Users\U\OneDrive\"), Some(""), None, Some(r"C:\Users\U\OneDrive - Contoso")])` → `[r"C:\Users\U\OneDrive", r"C:\Users\U\OneDrive - Contoso"]`.
- [ ] **Step 2: Run** `cargo test --locked user_folders::` (PowerShell) — Expected: FAIL to compile (module missing). Paste the output.
- [ ] **Step 3: Implement** the five files and `mod.rs`: `//!` doc with the hard rule "WinTune never writes `User Shell Folders` or `Shell Folders`; only `SHSetKnownFolderPath` changes these locations, and files are never moved"; `mod` + `pub use` of each file; the `lib.rs` line.
- [ ] **Step 4: Run** `.\scripts\check.ps1` — Expected: `check: OK`.
- [ ] **Step 5: Commit** — `feat(user-folders): catalog, issues and path normal form`.

### Task 2: Validation rules and row locks (pure) (model: sonnet)

**Files:**
- Create: `src/user_folders/validate.rs`
- Modify: `src/user_folders/mod.rs`

**Interfaces — Consumes:** Task 1 (`UfId`, `UfRule`, `PathFacts`, `PathKind`, `Places`, `PolicyState`, `UfLock`, `path_key`, `same_path`, `is_inside`, `final_form`, `FinalForm`, `DRIVE_FIXED`, `DRIVE_REMOTE`).

**Interfaces — Produces:**
- `pub struct UfContext<'a> { pub live: &'a BTreeMap<UfId, String>, pub pending: &'a BTreeMap<UfId, String>, pub places: &'a Places }` (`pending`: the targets of the other changes in this Apply, or the stored paths of the other pass-1 survivors in a Restore).
- `pub fn check_forms(target: &str, facts: &PathFacts) -> Vec<String>`: `[target]` plus `f` when `final_form(final_path)` is `Local(f)` (shared with Restore, Task 6).
- `pub fn check_target(id: UfId, target: &str, facts: &PathFacts, is_default: bool, ctx: &UfContext) -> Option<UfRule>`: `target` is already an accepted form. Forms checked = `check_forms(target, facts)`. Order (plan call 7, spec 5.3, the first hit is returned):
  1. `kind == Unreadable(c)` → `Unreadable(c)`.
  2. `drive != DRIVE_FIXED` → `NotFixedDrive` (before existence, ruling R5).
  3. `Missing` → `Missing` unless `is_default` (ruling R3); `NotDir` → `NotADirectory` (always); `NotProbed` with a fixed drive → `Unreadable(0)`.
  4. `final_path` whose `final_form` is `Network` → `NetworkPath`; `Other` → `NotAbsolute` (ruling R6).
  5. `target` is `X:\`, or `volume_root` same as any form → `DriveRoot`.
  6. `check_overlap` on each form.
  7. any form same as `profile`, or `profile` inside it → `ProfileRoot`.
  8. any form same as, inside, or containing a `protected` entry → `SystemLocation`.
  9. any form same as or inside a `onedrive` entry → `InsideOneDrive`.
- `pub fn check_overlap(id: UfId, form: &str, ctx: &UfContext) -> Option<UfRule>`: for each other `g` in catalog order, for `p` in `[live[g], pending[g]]` (those present): same → `SameAsOther { other: g }`, `form` inside `p` → `InsideOther`, `p` inside `form` → `ContainsOther`. `id`'s own live path is never checked.
- `pub fn lock_of(id: UfId, live: &str, live_facts: Option<&PathFacts>, places: &Places, policy: &PolicyState) -> Option<UfLock>`: `live` starts with `\\` or `live_facts.drive == DRIVE_REMOTE` → `Network`; else `live` same as or inside a `onedrive` entry → `OneDrive { by_policy: policy.kfm_block_opt_out && id.kfm_folder() }`; else `None`.

Test helpers (in `mod tests`): `dir(path)` = `PathFacts { kind: Dir, drive: 3, volume_root: Some(drive root), final_path: Some(format!(r"\\?\{path}")) }`; `places()` = profile `C:\Users\U`, protected `[C:\Windows, C:\Program Files, C:\Program Files (x86), C:\ProgramData, C:\Users\U\AppData\Roaming, C:\Users\U\AppData\Local]`, onedrive `[C:\Users\U\OneDrive]`; `live()` = the six at `C:\Users\U\<Leaf>`.

- [ ] **Step 1: Write the failing tests** (spec 7.1 "Validation"):
  - `existence_and_drive_type`: `Missing` → `Missing`; `NotDir` → `NotADirectory`; drive 0, 1, 2, 4, 5, 6 → `NotFixedDrive`, 3 passes; `NotProbed` with drive 4 → `NotFixedDrive` (ruling R5); `Unreadable(5)` → `Unreadable(5)`.
  - `the_windows_default_waives_only_missing` (ruling R3): `is_default` + `Missing` → `None`; `is_default` + `NotDir` → `NotADirectory`.
  - `drive_roots`: `D:\` → `DriveRoot`; `C:\Mnt\Vol` with `volume_root: Some(r"C:\Mnt\Vol\")` → `DriveRoot`; `D:\Data` with root `D:\` → `None`.
  - `overlap_with_live_and_pending`: Downloads → `C:\Users\U\Music` → `SameAsOther { Music }`; → `C:\Users\U\Music\x` → `InsideOther { Music }`; Music pending `D:\M\Sub` and Downloads → `D:\M` → `ContainsOther { Music }`; Downloads → its own `C:\Users\U\Downloads\Sub` → `None`; a swap (Music pending `C:\Users\U\Videos`, Videos pending `C:\Users\U\Music`) → each refused `SameAsOther`.
  - `a_differently_written_path_is_the_same_folder` (Review Focus 1): Music pending `D:\Downloads`; Downloads targets `normalize_path("d:/downloads/")` and `normalize_path(r"d:\DOWNLOADS")` → `SameAsOther { Music }`.
  - `profile_system_and_onedrive`: the spec 5.3 rule order is kept (overlap, rule 6, runs before profile, rule 7), so the `ProfileRoot` cases use an empty `live` and `pending` (with the `live()` helper both targets would contain `C:\Users\U\Desktop` and hit `ContainsOther` first): `C:\Users\U` and `C:\Users` → `ProfileRoot`; (the other cases below use `live()`) `C:\Users\U\Stuff` → `None`; for each protected entry: equal and inside (`<entry>\x`) → `SystemLocation`; containing: `C:\Users\U\AppData` (holds Roaming and Local, and is inside the profile, which is allowed) → `SystemLocation`; `C:\Users\U\OneDrive\Music` → `InsideOneDrive`.
  - `forms_add_the_local_final_form`: `check_forms` of `D:\Link` with `final_path` `\\?\C:\x` → `[D:\Link, C:\x]`; with `\\?\UNC\s\x`, `\\?\Volume{..}\x` or no final path → `[D:\Link]`.
  - `a_hit_on_the_final_form_only`: target `D:\Link` with `final_path: Some(r"\\?\C:\Program Files\X")` → `SystemLocation`; `final_path: Some(r"\\?\UNC\srv\s")` → `NetworkPath`; `Some(r"\\?\Volume{0b4c}\x")` → `NotAbsolute` (ruling R6).
  - `locks`: live `\\srv\home\Docs` → `Network`; live `Z:\Docs` with facts drive 4 → `Network`; Pictures in `C:\Users\U\OneDrive\Pictures` → `OneDrive { by_policy: false }`, with `kfm_block_opt_out` → `by_policy: true`; Music there with `kfm_block_opt_out` → `by_policy: false`; Desktop outside OneDrive with `kfm_block_opt_out` → `None`.
- [ ] **Step 2: Run** `cargo test --locked user_folders::validate` — Expected: FAIL. Paste the output.
- [ ] **Step 3: Implement** `validate.rs`; `pub use validate::*;` in `mod.rs`.
- [ ] **Step 4: Run** `.\scripts\check.ps1` — Expected: `check: OK`.
- [ ] **Step 5: Commit** — `feat(user-folders): validation rules and row locks`.

### Task 3: Known-folder backend, COM scope, probe and policy read (model: opus)

**Files:**
- Create: `src/user_folders/backend.rs`, `src/user_folders/policy.rs`
- Modify: `Cargo.toml` (add `"Win32_System_Com",` after `"Win32_UI_Accessibility",`), `src/user_folders/mod.rs`

**Interfaces — Consumes:** Task 1; `crate::sysparams::{ApiError, last_error}`; `crate::backups::RegTarget`; windows-sys `SHGetKnownFolderPath`, `SHSetKnownFolderPath` (`Win32_UI_Shell`), `CoInitializeEx`, `CoUninitialize`, `CoTaskMemFree`, `COINIT_MULTITHREADED`, `COINIT_DISABLE_OLE1DDE`, `COINIT_APARTMENTTHREADED` (tests) (`Win32_System_Com`), `S_OK`, `S_FALSE`, `RPC_E_CHANGED_MODE`, `E_OUTOFMEMORY` (tests), `ERROR_INVALID_DATA`, `MAX_PATH` (`Win32_Foundation`), `GetDriveTypeW`, `GetVolumePathNameW` (`Win32_Storage_FileSystem`).

**Interfaces — Produces (`backend.rs`):**
- `pub trait FoldersApi: Send + Sync { fn get(&self, id: UfId) -> Result<String, ApiError>; fn get_default(&self, id: UfId) -> Result<String, ApiError>; fn set(&self, id: UfId, path: &str) -> Result<(), ApiError>; fn create_current(&self, id: UfId) -> Result<String, ApiError>; fn places(&self) -> Result<Places, ApiError>; fn policy(&self) -> Result<PolicyState, ApiError>; fn probe(&self, path: &str) -> PathFacts; }`.
- `pub fn com_outcome(hr: i32) -> Result<bool, ApiError>` (pure; `true` = the scope must call `CoUninitialize`): `S_OK`, `S_FALSE` → `Ok(true)`; `RPC_E_CHANGED_MODE` → `Ok(false)`; other → `Err(ApiError { code: hr as u32 })`.
- `pub struct ComScope { uninit: bool }` with `pub fn enter() -> Result<ComScope, ApiError>` (`CoInitializeEx(null, (COINIT_MULTITHREADED | COINIT_DISABLE_OLE1DDE) as u32)`, ruling R12 cast) and `Drop` calling `CoUninitialize` when `uninit` (spec 5.4 "COM scope").
- Private `fn known_folder(guid: &GUID, flags: u32) -> Result<String, ApiError>`: `SHGetKnownFolderPath(guid, flags, null_mut(), &mut p)`; decode up to the NUL (`ERROR_INVALID_DATA` on bad UTF-16); `CoTaskMemFree(p)` on every path, success or not (E1); failed HRESULT → `ApiError { code: hr as u32 }`.
- `pub struct ShellFolders;` implementing `FoldersApi`: each known-folder method opens a `ComScope` first. `get` = `known_folder(guid, GET_FLAGS)`; `get_default` = `DEFAULT_FLAGS`; `create_current` = `CREATE_FLAGS`; `set` = `SHSetKnownFolderPath(guid, 0, null_mut(), wide(path).as_ptr())`; `places` = profile + the six protected (`FOLDERID_Windows`, `ProgramFiles`, `ProgramFilesX86`, `ProgramData`, `RoamingAppData`, `LocalAppData`; any failure fails the call) + `onedrive_folders(known_folder(&FOLDERID_SkyDrive, GET_FLAGS).ok(), [env OneDrive, OneDriveConsumer, OneDriveCommercial])`; `policy` = `read_policy(&RegTarget::current_user(), &RegTarget::local_machine())`; `probe` = `probe_path(path)`.
- `pub fn probe_path(path: &str) -> PathFacts` (spec 5.4 + ruling R5): `GetDriveTypeW(drive_root_of(path))`; not `probes_drive(drive)` (only `DRIVE_FIXED` 3 and `DRIVE_REMOVABLE` 2 are probed, plan call 3) → `PathFacts { kind: NotProbed, drive, volume_root: None, final_path: None }` at once. Else `std::fs::metadata`: dir → `Dir`, file → `NotDir`, `NotFound` or raw 3 → `Missing`, other → `Unreadable(raw_os_error or 0)`. Then `GetVolumePathNameW` (buffer `MAX_PATH` units): `Ok` → `volume_root` (keeps its trailing `\`), and `drive = GetDriveTypeW(volume_root)`; failure → `kind = Unreadable(last_error().code)`. Then for `Dir` / `NotDir` only, `std::fs::canonicalize` → `final_path`; failure → `Unreadable(code)`. Never creates, writes or lists.

**Interfaces — Produces (`policy.rs`):**
- `pub const POLICY_EXPLORER_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";` `pub const ONEDRIVE_POLICY_KEY: &str = r"SOFTWARE\Policies\Microsoft\OneDrive";`
- `pub fn policy_flag(target: &RegTarget, key: &str, value: &str) -> Result<bool, ApiError>`: `open_subkey_with_flags(target.path(key), KEY_READ)`: an open error goes through `classify_policy_open`; then `classify_value(key.get_raw_value(value))`.
- `pub fn classify_policy_open(err: &std::io::Error) -> Result<bool, ApiError>` (pure, ruling R8): `NotFound` → `Ok(false)` (key absent = policy not set); any other error → `Err(ApiError { code: raw_os_error or 0 })` (an unreadable key is an error, never "not set").
- `pub fn classify_value(read: std::io::Result<winreg::RegValue>) -> Result<bool, ApiError>`: `NotFound` → `false`; other error → `Err`; `REG_DWORD` of 4 bytes → `!= 0`; any other type or size → `true` (spec 5.4 spec call).
- `pub fn read_policy(hkcu: &RegTarget, hklm: &RegTarget) -> Result<PolicyState, ApiError>` (ruling R8): `DisablePersonalDirChange` under `hkcu` + `POLICY_EXPLORER_KEY`, `KFMBlockOptOut` under `hklm` + `ONEDRIVE_POLICY_KEY`; first error wins. `KEY_READ` only.

- [ ] **Step 1: Write the failing tests.** `backend.rs`:
  - `com_outcomes`: `com_outcome(S_OK) == Ok(true)`, `S_FALSE` → `Ok(true)`, `RPC_E_CHANGED_MODE` → `Ok(false)`, `windows_sys::Win32::Foundation::E_OUTOFMEMORY` (an `HRESULT`, no `as i32` literal cast: `overflowing_literals` would reject it) → `Err(ApiError { code: 0x8007_000E })`.
  - `a_scope_on_an_sta_thread_is_enough`: on a new thread, `CoInitializeEx(null, COINIT_APARTMENTTHREADED as u32)` (`// SAFETY:` comment), then `ComScope::enter()` is `Ok` with `uninit == false`; drop it, then `CoUninitialize` once (the thread's own init). No known-folder call.
  - `every_real_read_succeeds` (spec 7.1 "One real read-only test"): for each `UfId`, `get` and `get_default` `Ok`, non-empty, `normalize_path` accepts each default and each live path that does not start with `\\`; each default ends with `\{default_leaf}` and `is_inside(default, places.profile)`; `places()` `Ok` with 6 protected; `policy()` `Ok`; `probe_path(normalize_path(temp_dir))` → `Dir`, `drive == 3`, `volume_root` `Some` ending in `\`, `final_path` `Some`; `probe_path(normalize_path(temp_dir\wintune-uf-missing-<pid>))` → `Missing`, `volume_root` `Some`; `probe_path` of a temp file the test creates (path normalized first) → `NotDir` (the test removes it). Every path handed to `probe_path` went through `normalize_path` (Global Constraints). **Never `set`, never `create_current`.** Not `#[ignore]`d (only if CI shows it flaky, with a comment).
  `policy.rs` (sandbox only: `Fixture::new()` gives `f.source` = sandbox HKCU; a second `RegTarget { root: HKCU, root_name: "HKEY_LOCAL_MACHINE".into(), base: f.sb.key("HKLM") }` stands for HKLM):
  - `no_key_and_no_value_mean_not_set`: empty sandbox → `PolicyState::default()`; key without value → same.
  - `dword_zero_is_off_anything_else_is_on`: `DisablePersonalDirChange` `0u32` → false; `1u32` → true; `2u32` → true; a `REG_SZ` `"0"` → true; `KFMBlockOptOut` `1u32` under the HKLM stand-in → `kfm_block_opt_out`.
  - `an_unreadable_value_is_an_error`: `classify_value(Err(io::Error::from_raw_os_error(5))) == Err(ApiError { code: 5 })`; `classify_value(Err(io::ErrorKind::NotFound.into())) == Ok(false)`.
  - `an_unreadable_key_is_an_error` (ruling R8, the open-key branch of `policy_flag`): `classify_policy_open(&io::ErrorKind::NotFound.into()) == Ok(false)` (absent); `classify_policy_open(&io::Error::from_raw_os_error(5)) == Err(ApiError { code: 5 })` (unreadable, not "not set").
- [ ] **Step 2: Run** `cargo test --locked user_folders::` — Expected: FAIL to compile (`Com` module missing). Paste the output.
- [ ] **Step 3: Implement** the feature line, both files and the `pub use`s. Every `unsafe` block in `backend.rs` has a `// SAFETY:` comment (pointer validity, the NUL-terminated `wide` buffer living across the call, `CoTaskMemFree` on the pointer the API gave).
- [ ] **Step 4: Run** `.\scripts\check.ps1` — Expected: `check: OK`. `git diff --stat` lists `Cargo.toml`, `src/user_folders/*` only; no `Cargo.lock`.
- [ ] **Step 5: Commit** — `feat(user-folders): known-folder backend, COM scope, probe and policy read`.

### Task 4: Fake backend, store and the `.reg` net (model: sonnet)

**Files:**
- Create: `src/user_folders/fake.rs` (`#[cfg(test)] mod fake;` in `mod.rs`), `src/user_folders/store.rs`
- Modify: `src/user_folders/mod.rs`

**Interfaces — Consumes:** Tasks 1-3; `SnapshotStore`, `export_values`, `persist::{load_json, save_json, LoadError}`, `models::app_data_dir`, `sysparams::test_support::Fixture`.

**Interfaces — Produces (`fake.rs`, all `pub(crate)`, test only: `#[cfg(test)]` items are exempt from the `pub` rule of Global Constraints, but every one is exercised by a Task 4 test so clippy finds no dead code at this commit):**
- `pub(crate) const FAKE_ERROR: ApiError = ApiError { code: 0x8007_0005 };`
- `#[derive(Debug, Clone, PartialEq, Eq)] pub(crate) enum UfCall { Get(UfId), GetDefault(UfId), Set(UfId, String), Create(UfId), Places, Policy, Probe(String) }`.
- `pub(crate) struct FakeFolders` (state behind a `Mutex`), `new()` seeded: profile `C:\Users\Demo`; each folder live and default `C:\Users\Demo\<Leaf>`; protected `C:\Windows`, `C:\Program Files`, `C:\Program Files (x86)`, `C:\ProgramData`, `C:\Users\Demo\AppData\Roaming`, `C:\Users\Demo\AppData\Local`; onedrive empty; `PolicyState::default()`; `add_dir` for the six live paths.
- Methods: `value(id) -> String`; `put(id, path)` (a change from outside); `put_default(id, path)`; `set_places(Result<Places, ApiError>)`; `set_policy(Result<PolicyState, ApiError>)`; `put_facts(path, PathFacts)`; `add_dir(path)` (`Dir`, drive 3, root `drive_root_of`, final `\\?\{path}`); `fail_get(id)`, `fail_default(id)`, `fail_set(id)`, `fail_create(id)`, `fail_readback(id)` (every `get(id)` after a SET of `id` fails); `keep_on_set(id, path)` (after a SET of `id` the live value becomes `path`); `calls() -> Vec<UfCall>`; `sets() -> Vec<(UfId, String)>`. The facts map (`put_facts`, `add_dir`, `probe`) is keyed by `path_key(path)`, so lookups are case-insensitive and ignore a trailing `\`, like the real file system (`normalize_path` upper-cases only the drive letter). `probe` of an unknown path → `Missing`, drive 3, root `drive_root_of(path)`, no final. `create_current` returns the live path and `add_dir`s it when its facts are `Missing`. Every failure is `FAKE_ERROR`.

**Interfaces — Produces (`store.rs`):**
- `pub type UfBackupStore = SnapshotStore<String>;` (per user, then `UfId::key`, value = original path); `default_uf_store_path()` (`app_data_dir().join("user-folders-backups.json")`); `load_uf_store(&Path) -> Result<UfBackupStore, LoadError>`; `save_uf_store(&UfBackupStore, &Path) -> Result<(), String>`.
- `pub const USER_SHELL_FOLDERS_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders";` `pub const SHELL_FOLDERS_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders";`
- `pub fn export_user_folders(source: &RegTarget, reg_dir: &Path) -> Result<PathBuf, String>` = `export_values(source, &[USER_SHELL_FOLDERS_KEY, SHELL_FOLDERS_KEY], reg_dir, "user-folders")`.
- `#[cfg(test)] pub(crate) mod test_support`: `USER = "TEST\\user"`; `fixture()` (sandbox `User Shell Folders` with `Personal` = `%USERPROFILE%\Documents` (`REG_EXPAND_SZ`) and `{374DE290-123F-4565-9164-39C4925E467B}` = `%USERPROFILE%\Downloads`; a subkey `User Shell Folders\Sub` with `X` = `"y"`; `Shell Folders` with `Personal` = `C:\Users\Demo\Documents`); `bare_fixture()` (a bare `Fixture::new()` plus `User Shell Folders` only, no `Shell Folders` key); `store_path(&Fixture)`.

- [ ] **Step 1: Write the failing tests.** `fake.rs`:
  - `the_fake_starts_seeded_and_logs_calls`: `get(Music) == Ok(r"C:\Users\Demo\Music")`; `probe(r"C:\Users\Demo\Music").kind == Dir`; `probe(r"E:\Nope").kind == Missing`; `keep_on_set(Videos, "E:\\Other")` then `set(Videos, "E:\\V")` → `value(Videos) == "E:\\Other"`; `fail_readback(Music)` → `get(Music)` ok before the SET, `Err(FAKE_ERROR)` after; `calls()` in order.
  - `create_makes_a_missing_default_exist`: `put(Downloads, D)` with `D` unknown to the facts → `create_current(Downloads) == Ok(D)` and `probe(D).kind == Dir`.
  - `every_switch_acts_once` (so no fake item is dead at this commit): `put_default(Music, P)` → `get_default(Music) == Ok(P)`; `set_places(Err(FAKE_ERROR))` → `places() == Err(FAKE_ERROR)`; `set_policy(Ok(PolicyState { personal_dir_change_disabled: true, .. }))` → `policy()` returns it, `set_policy(Err(FAKE_ERROR))` → `Err`; `put_facts(P, NotDir facts)` → `probe(P)` returns them; `fail_get(Pictures)` → `get(Pictures) == Err(FAKE_ERROR)`; `fail_default(Videos)` → `get_default(Videos) == Err`; `fail_set(Desktop)` → `set(Desktop, ..) == Err` and the live value is unchanged; `fail_create(Downloads)` → `create_current(Downloads) == Err`; a successful `set` appears in `sets()`, a failed one does not.
  - `facts_match_case_insensitively`: `add_dir(r"D:\Downloads")` → `probe(r"d:\DOWNLOADS").kind == Dir` and `probe(r"D:\Downloads\").kind == Dir`; `put_facts(r"D:\Link", ..)` is found by `probe(r"d:\link")`.
  `store.rs`:
  - `the_store_has_the_spec_shape` (spec 5.11): `record_first(USER, "downloads", "x", r"C:\Users\U\Downloads".into())` serialises to `{"users":{"TEST\\user":{"downloads":{"timestamp":"x","value":"C:\\Users\\U\\Downloads"}}}}` (this is where `test_support::USER` is used); save / load round-trip; `default_uf_store_path()` ends with `user-folders-backups.json`.
  - `the_reg_net_exports_both_keys_direct_values`: file name ends `-user-folders.reg`; text (read as UTF-16 by a file-private `utf16_file` helper, the precedent of the other `store.rs` files) has a `…\User Shell Folders]` header, `"Personal"`, the Downloads GUID value, a `…\Shell Folders]` header; no `Sub]`, no `"X"`, no `[-`.
  - `a_missing_shell_folders_key_is_skipped`: `bare_fixture()` (no `Shell Folders` key) → `Ok`, no `Shell Folders]` header.
- [ ] **Step 2: Run** `cargo test --locked user_folders::` — Expected: FAIL. Paste the output.
- [ ] **Step 3: Implement** both files; `pub use store::*;`.
- [ ] **Step 4: Run** `.\scripts\check.ps1` — Expected: `check: OK`, the two `the_store_file_bytes_do_not_change` included.
- [ ] **Step 5: Commit** — `feat(user-folders): fake backend, store and .reg net`.

### Task 5: Scan and Apply (model: opus)

**Files:**
- Create: `src/user_folders/engine.rs`
- Modify: `src/user_folders/mod.rs`

**Interfaces — Consumes:** Tasks 1-4; `clock::now_local`; `associations::OperationReport`; `backups::RegTarget`; `sysparams::AccountCheck`. Model: `src/region_formats/engine.rs` (`RfOptions`, `RfReport::push`, the save / `.reg` rollback).

**Interfaces — Produces:**
- `#[derive(Debug, Clone, PartialEq)] pub struct UfFolderScan { pub live: Result<String, ApiError>, pub default: Result<String, ApiError>, pub live_facts: Option<PathFacts>, pub default_facts: Option<PathFacts>, pub original_facts: Option<PathFacts> }`.
- `#[derive(Debug, Clone, PartialEq)] pub struct UfScan { pub folders: BTreeMap<UfId, UfFolderScan>, pub places: Result<Places, ApiError>, pub policy: Result<PolicyState, ApiError>, pub account: AccountCheck }` with `live(id) -> Option<&str>`, `default(id) -> Option<&str>`, `read_error(id) -> Option<ApiError>`, `default_error(id) -> Option<ApiError>`, `lock(id) -> Option<UfLock>` (`lock_of` when the live path, places and policy are `Ok`; else `None`), `account_ok() -> bool`.
- `pub fn scan_user_folders(api: &dyn FoldersApi, store: &UfBackupStore, user: &str, account: &dyn Fn() -> AccountCheck) -> UfScan` (spec 5.10 + ruling R2): per id in catalog order `get`, `get_default`, then `probe` of the live path, of the default and of the stored original, each only when `normalize_path` accepts it (`None` otherwise); then `places()`, `policy()`, the account. Never `set` or `create_current`.
- `pub struct UfOptions<'a> { pub user: String, pub store_path: PathBuf, pub reg_backup_dir: PathBuf, pub reg_source: &'a RegTarget, pub account: &'a dyn Fn() -> AccountCheck, pub progress: &'a dyn Fn(usize, usize, &str) }`.
- `#[derive(Debug, Default)] pub struct UfReport { pub report: OperationReport, pub issues: Vec<UfIssue>, pub done: Vec<UfId> }`: invariant `report.errors[i] == english_issue(&issues[i])`; `done` = ids whose readback matched; `report.succeeded` = one English line per change, `"{title}: {old} → {new}"` (spec 5.5, plan call 4).
- `pub fn apply_user_folders(api: &dyn FoldersApi, store: &mut UfBackupStore, changes: &[UfChange], opts: &UfOptions) -> UfReport` (spec 5.5):
  0. A later change of an id replaces an earlier one. No change → empty report, no call.
  1. Account (`account_problem`), before any call.
  2. `policy()`: `Err(e)` → `PolicyUnknown(e.code)`; `personal_dir_change_disabled` → `PolicyBlocked`.
  3. `get` of all six (`Unreadable { what: Folder(id), .. }`), `places()` (`Unreadable { what: Places, .. }`), `get_default` of every touched id (ruling R4: a failure is `Unreadable { what: Default(id), .. }` only for a `WindowsDefault` choice). Resolve each choice: `Folder(raw)` → `normalize_path` (`Invalid { id, rule }`); `WindowsDefault` → `normalize_path(default)` (a refusal is `Invalid { id, rule }`; on success the target is the accepted form, never the raw `get_default` string); a `Folder` whose key equals the default's key is a default (spec 5.7), and its target stays the user's accepted form (the SET receives the accepted form, ruling R1), not the `get_default` string. A target same as the live path is dropped (not a change); when nothing is left, return the report as it is (no snapshot, no `.reg`). Probes: each touched live path that `normalize_path` accepts and each target (ruling R2).
  4. For each touched id: `lock_of` → `ManagedByOneDrive { id, by_policy }` / `ManagedNetwork { id }`, and a locked id skips `check_target`; otherwise `check_target(id, target, facts, is_default, ctx)` with `pending` = the other targets → `Invalid { id, rule }`. Any problem from 1-4 refuses everything and writes nothing.
  5. `record_first(user, key, now_local(), live)` per touched id.
  6. `save_uf_store` (`NotSaved`, in-memory store put back), then `export_user_folders` (failure: store put back in memory and saved again, `NotSaved` with both causes; Region formats' wording).
  7. Per touched id in catalog order: `progress(i, n, english_title)`; `set` (`SetFailed`; after value = step-3 live, next id); for a default target `create_current` (`NotCreated`, the readback still runs, plan call 5); `get` readback (`Unverified`) compared by `same_path` (`Mismatch { wanted: target, read }`); a match pushes `done` and the `succeeded` line.
  8. Forget each touched id whose after value (readback, or the step-3 live after a refused SET) is `same_path` as its stored original; `Unverified` keeps; save if the store changed (`StoreNotSaved`, once). No notification.

Test setup: `FakeFolders::new()`, `fixture()`, `account = || AccountCheck::Same`, `add_dir(r"D:\Downloads")` and the like for targets.

- [ ] **Step 1: Write the failing tests** in `engine.rs` (spec 7.1 "Engine"):
  - `the_scan_reads_probes_and_never_writes`: `fail_default(Music)` → `default_error(Music) == Some(FAKE_ERROR)`, `live(Music)` `Some`; `put(Pictures, r"\\srv\p")` → `folders[Pictures].live_facts == None` and `lock(Pictures) == Some(Network)`; with a snapshot of Downloads the original is probed; `calls()` has no `Set`/`Create`; each `Probe` argument passed `normalize_path`.
  - `apply_snapshots_writes_and_reads_back`: Downloads → `D:\Downloads` → `sets() == [(Downloads, r"D:\Downloads")]`; `original(USER, "downloads") == Some(r"C:\Users\Demo\Downloads")`; one `.reg`; `done == [Downloads]`; `succeeded == [r"Downloads: C:\Users\Demo\Downloads → D:\Downloads"]`; no `Create`.
  - `every_refusal_writes_nothing`: one case per fresh fake and fixture, each giving exactly that one problem, `sets()` empty, no `Create`, store file and `.reg` folder unchanged: `Different` account → `WrongAccount` with `calls()` empty; `set_policy(Ok(disabled))` → `PolicyBlocked`; `set_policy(Err)` → `PolicyUnknown(0x80070005)`; `Folder("C:x")` → `Invalid { Downloads, NotAbsolute }`; target `E:\Nope` (missing) → `Invalid { Downloads, Missing }`; `fail_get(Videos)` (untouched) → `Unreadable { Folder(Videos), .. }`; `set_places(Err)` → `Unreadable { Places, .. }`; Pictures live in a OneDrive folder → `ManagedByOneDrive { Pictures, by_policy: false }`; Music live `\\srv\m` → `ManagedNetwork { Music }`; `store_path` a directory → `NotSaved(_)`; `reg_backup_dir` a file → `NotSaved(_)`, store in memory and on disk as before.
  - `writes_follow_catalog_order` (changes given Videos, Desktop, Music → `sets()` Desktop, Music, Videos).
  - `failures_are_reported_and_the_next_folder_is_still_written`: `fail_set(Desktop)`, `fail_readback(Documents)`, `keep_on_set(Music, r"D:\Other")`; four changes incl. Videos → issues `[SetFailed { Desktop, .. }, Unverified { Documents, .. }, Mismatch { Music, wanted: r"D:\M", read: r"D:\Other" }]`, `done == [Videos]`.
  - `windows_default_creates_once_and_never_for_a_pick`: Downloads live `D:\Downloads`, choice `WindowsDefault`, default `C:\Users\Demo\Downloads` made missing with `put_facts(.., PathFacts { kind: Missing, drive: 3, volume_root: Some("C:\\"), final_path: None })` → accepted (ruling R3), `calls()` has exactly one `Create(Downloads)` after `Set(Downloads, …)`, and the SET argument is `normalize_path(default)`; a picked `D:\X` → no `Create`; `fail_create` → `NotCreated` and the readback still runs, and with a second touched folder (Music → `D:\M`, an existing dir) in the same Apply, Music is still written and read back (spec 7.1: the next folder is still written).
  - `a_pick_equal_to_the_default_is_a_default`: Downloads live `D:\Downloads`, `Folder(r"c:\users\demo\downloads")` → one `Create(Downloads)` and the SET argument is the accepted form `C:\users\demo\downloads` (not the `get_default` string); with `fail_default(Downloads)` the same pick is a plain folder (it exists: the seed made it a dir) and no `Create` (ruling R4); with `fail_default` and `WindowsDefault` → `Unreadable { Default(Downloads), .. }`.
  - `a_file_at_the_default_path_writes_nothing` (Review Focus 2): first `put(Downloads, r"D:\Downloads")` + `add_dir` (as above, so the live path is not already the default and the change is not dropped in step 3), then `put_facts(default, NotDir)` + `WindowsDefault` → `Invalid { Downloads, NotADirectory }`, no `Set`, no `Create`.
  - `a_locked_id_reports_only_its_lock`: a locked id given a target that would also fail `check_target` (for example a missing path) yields only `ManagedByOneDrive` / `ManagedNetwork`, no `Invalid` (a locked id skips `check_target`).
  - `a_change_made_outside_after_the_scan_is_seen` (Review Focus 3): scan; then `put(Music, r"D:\Target")`; Apply Downloads → `D:\Target` → `Invalid { Downloads, SameAsOther { other: Music } }`, nothing written.
  - `a_junction_is_written_as_picked` (Review Focus 4, ruling R1): `put_facts(r"D:\Link", Dir, final \\?\D:\Data\Music)` → `sets() == [(Music, r"D:\Link")]`, `done == [Music]`; a second case with final `\\?\C:\Program Files\X` → `Invalid { Music, SystemLocation }`.
  - `the_readback_is_compared_by_key`: `keep_on_set(Downloads, r"d:\downloads")` for target `D:\Downloads` → no issue, `done == [Downloads]`.
  - `a_second_apply_keeps_the_first_snapshot`, `a_folder_back_at_its_original_is_forgotten` (Apply to `D:\X`, then Apply back to the default → snapshot gone, store saved), `a_refused_set_forgets_the_snapshot_it_took`.
  - `english_lines_match_the_issues` (the invariant, for a report with three issues).
- [ ] **Step 2: Run** `cargo test --locked user_folders::engine` — Expected: FAIL. Paste the output.
- [ ] **Step 3: Implement** `engine.rs`; the helpers that Task 6 reuses are `pub(super)` so `restore.rs` holds no copy of them: `read_live`, `probe_if_local`, the forget-and-save step, the `UfReport` methods (`pub(super) fn push`, `problem`, `failure`; Region formats' are private), the SET + readback + `Mismatch` / `Unverified` step (`pub(super) fn write_and_read_back`, after `src/region_formats/engine.rs`), and the account + policy gate (Apply steps 1-2 = Restore step 1, `pub(super) fn gate`).
- [ ] **Step 4: Run** `.\scripts\check.ps1` — Expected: `check: OK`.
- [ ] **Step 5: Commit** — `feat(user-folders): scan and apply`.

### Task 6: Restore (model: sonnet)

**Files:**
- Create: `src/user_folders/restore.rs`
- Modify: `src/user_folders/mod.rs`, `src/user_folders/engine.rs` (only if a helper listed in Task 5 step 3 is still private)

**Interfaces — Consumes:** Tasks 1-5 (`UfOptions`, `UfReport` and its `pub(super)` `push` / `problem` / `failure`, the `pub(super)` helpers `read_live`, `probe_if_local`, `write_and_read_back`, the account + policy `gate`, the forget-and-save step; `check_forms` of Task 2).

**Interfaces — Produces:**
- `pub fn restore_user_folders(api: &dyn FoldersApi, store: &mut UfBackupStore, ids: &[String], opts: &UfOptions) -> UfReport` (spec 5.8):
  1. Account, then policy (`PolicyUnknown` / `PolicyBlocked`): whole refusal.
  2. `get` of all six and `places()`: whole refusal (`Unreadable`).
  3. Two passes over the keys, deduplicated, in catalog order (unknown keys first, in the order given). Pass 1, per key, each refused key skipped while the others continue: unknown → `UnknownSetting(key)`; no snapshot → `NoOriginal(key)`; `normalize_path(live)` accepted → `probe` of the live path (the same facts the scan and Apply give `lock_of`, so a mapped network drive, `DRIVE_REMOTE`, is locked on Restore too; a live path `normalize_path` refuses, such as UNC, is not probed and `lock_of` reads only its `\\` test); `lock_of(id, live, live_facts, ..)` → `ManagedByOneDrive` / `ManagedNetwork`; `normalize_path(stored)` fails → `Invalid { id, rule }` (plan call 6, Review Focus 5: no probe); `probe` (of the accepted form): `NotProbed` → `Invalid { id, NotFixedDrive }` (plan call 3), `Missing` / `NotDir` → `OriginalMissing { id, path: stored }`, `Unreadable(c)` → `Invalid { id, Unreadable(c) }`. Pass 2, over the ids that survived pass 1: `check_overlap` on the accepted form and, when the probe's `final_path` has `final_form` `Local(f)`, on `f` too (spec 5.2: both forms; reuse the forms helper of `check_target`, made `pub`), with `ctx.live` = the live paths of all six and `pending` = the stored paths of the pass-1 survivors other than the id → `Invalid { id, rule }` (ruling R11). An id refused in pass 2 still counts as pending for the others (the set is fixed after pass 1, so the order of checks cannot change a result). No network, fixed-drive (beyond plan call 3), drive-root, system or OneDrive-target rule.
  4. `set(id, stored)` exactly as stored, no `create_current`, readback and compare through the shared `write_and_read_back`, `done` + succeeded line `"{title}: {live} → {stored}"`, forget on a key match (shared forget-and-save); a mismatch or failure keeps the snapshot. Save if changed (`StoreNotSaved`). No `.reg`, no snapshot taken. Steps 1-2 use the shared account + policy gate and `UfReport` methods of Task 5 (no copy in `restore.rs`).
- [ ] **Step 1: Write the failing tests** in `restore.rs`:
  - `restore_reports_bad_ids_and_restores_the_rest`: snapshots `downloads` = `C:\Users\Demo\Downloads` (live `D:\Downloads`), `music` = `E:\Gone` (missing); ids `["nope", "documents", "music", "downloads"]` → issues, in that order (unknown keys first, then catalog order), `[UnknownSetting("nope"), NoOriginal("documents"), OriginalMissing { Music, r"E:\Gone" }]`, `sets() == [(Downloads, r"C:\Users\Demo\Downloads")]`, `downloads` snapshot forgotten.
  - `whole_refusals_call_no_set`: wrong account (`calls()` empty), policy set, policy unreadable, `fail_get(Videos)`, `set_places(Err)`.
  - `a_locked_row_is_refused_and_the_others_restored`: Pictures live in OneDrive with a snapshot, plus Downloads → `ManagedByOneDrive { Pictures, .. }`, Downloads restored. A second case: Music live on a mapped drive (`put_facts(live, PathFacts { drive: 4, .. })`, a non-UNC letter path) with a snapshot → `ManagedNetwork { Music }`, no `Set` (ruling F11: Restore probes the live path).
  - `overlap_is_checked_on_both_forms_and_among_survivors`: Music snapshot `D:\Link` (a dir) whose `final_path` is `\\?\C:\Users\Demo\Documents\M` (inside Documents' live path) → `Invalid { Music, InsideOther { other: Documents } }` (final form checked, spec 5.2); two snapshots that overlap each other (`downloads` = `D:\A`, `music` = `D:\A\M`, both dirs) → both are refused (`ContainsOther { Music }` for Downloads, `InsideOther { Downloads }` for Music) and the order of ids given changes nothing; a snapshot whose only overlap is with an id refused in pass 1 (for example an `OriginalMissing` one) is not blocked by that id's stored path.
  - `a_nested_original_is_refused` (ruling R11): Documents live `D:\Docs`, Music snapshot `D:\Docs\Music` (a dir) → `Invalid { Music, InsideOther { other: Documents } }`; its English line names "Documents".
  - `no_new_choice_rules_on_restore`: an original `C:\Users\Demo\OneDrive\Music` (dir, inside a OneDrive place, Music live elsewhere and not locked) is restored; so is an original that is a drive root `F:\` (dir).
  - `a_stored_unc_or_relative_original_is_refused_without_a_probe` (Review Focus 5): snapshots `music` = `\\srv\m`, `videos` = `rel\v`, `downloads` = `F:\Data` with `put_facts` `NotProbed` drive 4 → issues in catalog order `Invalid { Downloads, NotFixedDrive }`, `Invalid { Music, NetworkPath }`, `Invalid { Videos, NotAbsolute }`; `calls()` has no `Probe(\\srv\m)` and no `Probe("rel\v")`.
  - `a_removable_original_is_checked_and_restored` (plan call 3): Documents snapshot `F:\Docs` on a removable drive (drive 2, a dir) → `Set` then `Get` readback, snapshot forgotten; the same original `Missing` → `OriginalMissing`. `an_original_on_a_network_drive_is_not_probed_and_refused`: an original on drive 4 → the fake's probe gives `NotProbed` → `Invalid { Documents, NotFixedDrive }`, no `Set`.
  - `restore_never_creates_and_writes_no_reg`; `a_restore_mismatch_keeps_the_snapshot` (`keep_on_set`).
- [ ] **Step 2: Run** `cargo test --locked user_folders::restore` — Expected: FAIL. Paste the output.
- [ ] **Step 3: Implement** `restore.rs`; `pub use restore::*;`.
- [ ] **Step 4: Run** `.\scripts\check.ps1` — Expected: `check: OK`.
- [ ] **Step 5: Commit** — `feat(user-folders): restore`.

### Task 7: Registry reference and drift test (model: sonnet)

**Files:**
- Modify: `src/user_folders/mod.rs` (drift tests), `docs/registry-reference.md`

**Interfaces — Consumes:** `UfId::ALL`, `guid_string`, `USER_SHELL_FOLDERS_KEY`.

- [ ] **Step 1: Write the failing drift tests** in `mod.rs`, shaped like `src/region_formats/mod.rs`: `uf_section(doc)` slices `## User folders` up to the next `## ` (CRLF aware); `first_missing(doc)` wants `` `{key}` `` for every `UfId::ALL`, `guid_string(&id.guid())` for every id, `` `HKCU\{USER_SHELL_FOLDERS_KEY}` ``, `` `user-folders-backups.json` ``, `` `SHSetKnownFolderPath` ``, `` `SHGetKnownFolderPath` ``, `` `KF_FLAG_DEFAULT_PATH` ``, `` `DisablePersonalDirChange` ``, `` `KFMBlockOptOut` `` and `Pre-merge checklist (User folders)`. Tests: `the_registry_reference_names_every_user_folder`; `the_drift_check_reads_only_the_user_folders_section` (an id replaced in the section is found missing even when a `## Accessibility keys` section before it names it); `the_section_slice_is_crlf_aware`. Run `cargo test --locked the_registry_reference_names_every_user_folder` — Expected: FAIL (no section). Paste the output.
- [ ] **Step 2: Write `## User folders`** in `docs/registry-reference.md`, after `## Accessibility keys` and before `## Sources`, per spec 7.2: what WinTune reads (`SHGetKnownFolderPath` with `KF_FLAG_DONT_VERIFY`, with `KF_FLAG_DEFAULT_PATH | KF_FLAG_NOT_PARENT_RELATIVE`, the two policy values and their keys, the `.reg` read of both keys); what it writes (only `SHSetKnownFolderPath`, flags 0, NULL token, the accepted form (ruling R1); the `KF_FLAG_CREATE` GET after a reset to the Windows default; never the registry); the spec 3.3 table (id, `KNOWNFOLDERID`, GUID, default, `User Shell Folders` value name) and the read-only GUIDs; the rules of spec 5.3 incl. rulings R3, R5, R6; the locks of 5.9 with the OneDrive-gone case (ruling R10); the Restore rules of 5.8 with the nested-original case (ruling R11), stating that plan calls 3 and 6 (a stored original on a non-fixed drive is refused; the stored path goes through `normalize_path` as a guard) are accepted controller calls that go beyond 5.8 step 4, so the doc does not repeat 5.8 verbatim; the store file `user-folders-backups.json`; the `.reg` net and its import warning (writes the registry behind the API, needs an Explorer restart or sign-out, puts back every value of both keys, AppData included); an Evidence table (claim, DOCUMENTED / OBSERVED / FOLKLORE, Learn URL: spec 3.10 E1-E17 and O1-O6) with the four Conflicts of spec 8.1; the non-goals; `#### Pre-merge checklist (User folders)` with spec 7.4 items 1-15 as checkboxes, each with "Result: ______" (item 11 as extended by ruling R10).
- [ ] **Step 3: Run** `cargo test --locked registry_reference` and `cargo test --locked drift` — Expected: PASS for the new tests and every other module's drift test.
- [ ] **Step 4: Run** `.\scripts\check.ps1 -Release` (adds `cargo build --release --locked`) — Expected: `check: OK`.
- [ ] **Step 5: Commit** — `docs(user-folders): registry reference and drift test`.

## Plan calls

Each gives the decision, then what it costs if it is wrong.

1. **`\\?\` and `\\.\` inputs are `NotAbsolute`; only `\\server\…` is `NetworkPath`.** Spec 5.2 refuses all three without naming the rule; a device path is not a network location. If wrong: one message.
2. **Extra files `issues.rs`, `facts.rs`, `policy.rs`** beyond spec 6's split (allowed: "the builder may cut differently"), so the pure validator compiles before the backend and every file stays under ~400 lines. If wrong: none.
3. **`probe` looks past the drive type on fixed (3) and removable (2) drives only; a stored original on any other drive is refused on Restore (`Invalid { NotFixedDrive }`).** Ruling R5, amended by the final review: a removable drive is local, so Apply can snapshot a live path on an SD card or a USB disk, and Restore must be able to put it back. `probes_drive` (backend.rs) decides; the fake models the same split. Apply is unchanged in outcome (`check_target` still refuses a non-fixed target with `NotFixedDrive` before existence). Restore checks a removable original like a fixed one (`Dir` → restored, `Missing` / `NotDir` → `OriginalMissing`, `Unreadable` → `Unreadable`). An original on a network, CD, RAM-disk, unknown or rootless drive stays `NotProbed`, since 5.8 needs existence and writing a path whose existence is unknown is the riskier side; the user puts that folder back from Explorer (folder Properties > Location tab). If wrong: a slow USB disk may delay one probe by its spin-up time.
4. **`report.succeeded` holds the spec's English lines (`"Downloads: A → B"`), and `UfReport.done` the ids** (PR 2 drops pending choices from `done`). If wrong: one field.
5. **After `NotCreated`, the readback still runs** (the redirect stayed, 5.5 step 7), so a matching path can still be forgotten correctly. If wrong: none.
6. **Restore passes the stored path through `normalize_path` as a guard** (no probe of a UNC or relative string), then writes the stored string exactly (5.8 step 5). If wrong: a hand-edited original is refused.
7. **Validation order** (Task 2): unreadable, drive type, existence, final form, drive root, overlap, profile, system, OneDrive. Every hit refuses; the order only picks the message. If wrong: a different message.
8. **Dead code through `pub`, no `expect(dead_code)`** (Global Constraints), since nothing outside tests calls the module until PR 2. If wrong: none.
9. **The fake's error is `0x80070005`**, an HRESULT, so the tests exercise ruling R9's hex printing. If wrong: none.

## Not in this PR

- Everything of spec 7 item 2: the page, its state and jobs, `AppEnv` fields (`folders`, `uf_store_path`, `pick_folder`), the confirmations of 5.6, History and Home, i18n (`uf.*` keys, `messages.rs`), the icon, screenshots, README and ARCHITECTURE. Ruling R7 (page behaviour on a failed `places()`) lands there; the scan already keeps the `Result`.
- Spec 2 non-goals: moving files, other known folders, public folders, OneDrive KFM management, libraries; spec 3.8: no change notification.

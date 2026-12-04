# Accessibility keys Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Execution method (chosen): **subagent-driven**.

**Goal:** An "Accessibility keys" page (French "Touches d'accessibilité") that shows and changes the 18 settings of spec 5.1 (Sticky Keys, Filter Keys, Toggle Keys, Mouse Keys, keyboard cues, notification time) through `SystemParametersInfoW` with a read-modify-write per structure and a readback that checks every other bit and field, and undoes each row from the page or from History.

**Architecture:** First two sized SPI helpers in `sysparams` (the existing `spi_get` passes `uiParam` 0, which these GETs refuse). Then a new `src/accessibility_keys/`:
- `catalog.rs`: pure. The 18 ids, five sections, six blocks (four structures and two plain values), bits, fields, actions, ignore masks, `AkValue`, the problem / failure enums.
- `blocks.rs`: pure. `BlockValue` and the three read-modify-write functions of spec 5.3 (`row_value`, `with_row`, `other_changes`).
- `validate.rs`: pure. The rules of spec 5.6.
- `backend.rs`: `AccessKeysApi`, the real `SpiAccessKeys`, the test `FakeAccessKeys`.
- `store.rs`: `accessibility-keys-backups.json` (`SnapshotStore<AkValue>`) and the `.reg` of the six keys.
- `engine.rs`: scan, Apply (account → validate → read → snapshot → store + `.reg` → per block: fresh GET, SET, readback → forget) and Restore.

The UI follows Region formats and Visual effects (the four private text helpers of the Region formats tab move to `src/ui/polish.rs` and both pages share them, P10; background scan, pending values until Apply, one `RunningJob` variant, a Saved originals group, a Home tile), plus the Filter Keys confirmation, which copies Mouse & keyboard's swap-buttons question (`start_mk_apply` → `request_apply_mouse_keyboard` → `run_mk_apply`). `AkId::key` is the join key between row, pending value, store and History.

**Tech Stack:** Rust 1.88, egui/eframe 0.29.1, windows-sys 0.59 (+ `Win32_UI_Accessibility`), winreg 0.52 (read-only `.reg`), serde. No new crate.

**Spec:** `docs/superpowers/specs/2026-12-04-accessibility-keys-design.md` (binding: every **(spec call)**, every Conflict and every ruling R1-R10 of its 9.1). Evidence: its section 3. The owner's real-machine checklist: its 7.4 (13 items).

## Global Constraints

- Run cargo only from PowerShell, never from the Bash tool (the Bash sandbox makes registry value-name case sticky). After a big refactor, run `cargo clean -p wintune` if a test result looks stale.
- Write files with the Write/Edit tools, never Bash heredocs (they mangle backslashes).
- Temporary `expect(dead_code)` scheme (P4, P5): an item with no non-test caller yet carries `#[expect(dead_code, reason = "first used by … (Task N)")]` (as `#[cfg_attr(not(test), expect(…))]` where a test uses it); the task that first uses it removes the attribute (an unfulfilled `expect` fails clippy). A `pub(crate) use` is never added before its first use (`unused_imports`).
- Tests touch only `HKCU\Software\WinTuneTest`; no test makes a real SPI SET, `SetLocaleInfoW`, broadcast or `ShellExecute`. The one real read-only GET test is allowed (here: Task 1's sized GET and Task 3's trait-level GETs, both read only).
- No new crate; the only `Cargo.toml` change is adding the windows-sys feature `"Win32_UI_Accessibility"`. (`Cargo.lock` does not record features and must not change.)
- The Mouse & keyboard and Visual effects store byte-pin tests (`the_store_file_bytes_do_not_change` in `src/mouse_keyboard/store.rs` and `src/visual_effects/store.rs`) stay green and unchanged. No file under `src/mouse_keyboard/` or `src/visual_effects/` changes (Mouse & keyboard's page, `src/ui/mouse_keyboard_tab.rs`, changes only in Task 7).
- No attribution lines in commits.
- Every UI string uses a literal `tr.t("key")` (or `t_args` / `plural` with literal keys) present in both `i18n/strings.resx` and `i18n/strings.fr.resx`. Engine reasons are enums translated in `src/i18n/messages.rs`; `OperationReport` lines written to History stay English.
- Show TDD RED (the failing run, its output pasted in the task report) before GREEN for every test-first step.
- Local CI before finishing each task: `cargo fmt --check`; `cargo clippy --all-targets --locked -- -D warnings`; `cargo test --locked`; `cargo build --release --locked`.
- Never launch `WinTune.exe` (it needs UAC and the terminal is not elevated). The screenshot check is `cargo test --locked capture_every_page -- --ignored --test-threads=1` with `WINTUNE_SHOTS_DIR` set; it is run by the controller, not by tasks.
- From the spec (6): never write `HKCU\Control Panel\Accessibility`, `HKCU\Control Panel\Desktop` or any other key; every SET on the job worker thread, always `SPIF_UPDATEINIFILE | SPIF_SENDCHANGE`, no separate broadcast.
- From the spec (6): tests use `FakeAccessKeys`; the `.reg` export reads a sandbox under `HKCU\Software\WinTuneTest\<unique>` and writes to a temp folder.
- From the spec (6): follow CONTRIBUTING.md "Adding a tweak or a module" (the `regsnap` step is replaced by the SPI layer, as in the two SPI modules).
- From the spec (6): README module count (nine to ten) and an ARCHITECTURE.md chapter (catalog, backend, the read-modify-write and its masks, store, scan, apply, restore, the sized SPI helpers, a store table row).
- **History:** module label `Accessibility keys`; actions `Apply` / `Restore`; store `accessibility-keys-backups.json` in `models::app_data_dir()`; `.reg` `reg-backups\<stamp>-accessibility-keys.reg`.
- **Page:** kit only, no colors, sizes or fonts on the page (the shared text helpers live in `src/ui/polish.rs`, P10). Nav "Accessibility keys" in the Customize group, after Region formats (plan call 1).
- **Commits:** on `feat/accessibility-keys-1`, one per task, in task order (spec 7: helpers first, then the module, then the page and wiring, then the Mouse & keyboard action and the docs).

## Review Focus

1. **A hot key (Shift five times, right Shift 8 s, Num Lock) changes a structure after WinTune read it and before it writes.** The change survives: the SET is built from the fresh GET of step 6, not from the scan or the step-3 read. (Task 4: `a_hot_key_between_the_read_and_the_write_is_kept`.)
2. **A live value outside the documented range or off a slider step** (`mouse_speed` 400 or 85, `mouse_acceleration` 3333, `notification_time` 0 or 10). Shown as it is ("400", "3.3 s", "Current: 0 s"), never marked, never blocking Apply, never written unless the user moves the control; Restore writes it back. (Task 5: `a_live_value_outside_the_range_never_blocks_apply`; Task 6: `an_off_step_live_value_is_shown_as_it_is`.)
3. **A restore from History while another row of the same structure has a pending choice.** The restore writes only the original; the other row stays pending and unwritten; the restored row's pending choice is dropped. (Task 5: `a_restore_keeps_other_rows_pending_and_unwritten`.)
4. **The Filter Keys warning when the timings are unknown** (Filter Keys block unreadable at the last scan, or no scan yet, while a restore puts `filter_keys` back on). The warning is the generic line plus the "shortcut off" line, never "0 s" and never a panic. (Task 5: `the_filter_warning_without_timings_is_the_generic_line`.)
5. **The Mouse & keyboard Filter Keys note after an Accessibility keys job.** It follows without visiting another page: every job end rescans Mouse & keyboard. (Task 7: `an_accessibility_keys_job_rescans_mouse_keyboard`.)

Pre-flight rulings P1-P24 (see the SDD ledger) are folded into the task text below.

---

## File Structure

- **Modify (Task 1):** `Cargo.toml`, `src/sysparams/spi.rs` (P4: not `mod.rs`; the re-export moves to Task 3).
- **Create (Tasks 2-4):** `src/accessibility_keys/{mod,catalog,blocks,validate,backend,store,engine}.rs`. **Modify:** `src/lib.rs`, `src/sysparams/{spi,mod}.rs` (Task 3 drops the temporary `expect`s and adds the re-export of `spi_get_sized`, `spi_set_sized`, `SpiStruct`).
- **Create (Task 5):** `src/ui/accessibility_keys_state.rs`. **Modify:** `src/ui/{mod,jobs,confirm,test_support}.rs`, `src/i18n/{messages,tests}.rs`, both `.resx`.
- **Create (Task 6):** `src/ui/accessibility_keys_tab.rs`. **Modify:** `src/ui/{mod,shell,polish,home,screenshots,region_formats_tab}.rs`, `src/ui/kit/{icons,tests}.rs`, both `.resx`.
- **Modify (Task 7):** `src/ui/{originals,history_panel,home,shell,mouse_keyboard_tab,screenshots,jobs}.rs`, both `.resx`.
- **Modify (Task 8):** `src/accessibility_keys/mod.rs` (drift tests), `docs/registry-reference.md`, `README.md`, `ARCHITECTURE.md`.

---

### Task 1: Sized SPI helpers and the windows-sys feature (model: sonnet)

**Files:**
- Modify: `Cargo.toml` (add `"Win32_UI_Accessibility"` after `"Win32_Globalization"`), `src/sysparams/spi.rs`

**Interfaces — Produces (`crate::sysparams`, all `pub(crate)`):**
- `pub(crate) unsafe trait SpiStruct { fn set_cb_size(&mut self); }` — safety contract in its doc: "the type is `#[repr(C)]` and starts with a `u32` `cbSize`". `unsafe impl` for `windows_sys::Win32::UI::Accessibility::{STICKYKEYS, FILTERKEYS, TOGGLEKEYS, MOUSEKEYS}` only, each setting `cbSize = size_of::<Self>() as u32`.
- `pub(crate) fn spi_get_sized<T: SpiStruct>(action: u32, value: &mut T) -> Result<(), ApiError>`: `set_cb_size`, then `SystemParametersInfoW(action, size_of::<T>() as u32, ptr, 0)`.
- `pub(crate) fn spi_set_sized<T: SpiStruct>(action: u32, value: &mut T) -> Result<(), ApiError>`: `set_cb_size`, then the same call with `SET_FLAGS`.
- Private `const SET_FLAGS: u32 = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;`, now also used by `spi_set` (its behaviour does not change). Each `unsafe` block has a `// SAFETY:` comment.
- `mod.rs` is **not** touched in this task (P4): the `pub(crate) use spi::{…, spi_get_sized, spi_set_sized, SpiStruct};` re-export is added by Task 3, in the commit of its first use (an unused re-export trips `unused_imports`, which `expect(dead_code)` does not cover).

- [ ] **Step 1: Write the failing tests** in `spi.rs` `mod tests`, next to `animation_info_is_eight_bytes`:
  - `accessibility_structs_have_their_documented_sizes`: `size_of` `STICKYKEYS` 8, `FILTERKEYS` 24, `TOGGLEKEYS` 8, `MOUSEKEYS` 28.
  - `set_cb_size_writes_the_size`: each struct zeroed (`unsafe { std::mem::zeroed() }`), `set_cb_size()` → `cbSize == size_of`.
  - `every_real_sized_get_returns_its_size` (ruling R4): `spi_get_sized(SPI_GETSTICKYKEYS / SPI_GETFILTERKEYS / SPI_GETTOGGLEKEYS / SPI_GETMOUSEKEYS, &mut zeroed)` each `Ok(())` and `cbSize == size_of` (P14: `spi_get_sized` writes `cbSize` itself, so the `cbSize` assertion alone proves little; a comment in the test says the `Ok(())`, meaning Windows accepted `uiParam` = size, is the check that matters). Read only, **never `spi_set_sized`**; not `#[ignore]`d (mark it `#[ignore]` with a comment only if CI shows it flaky).
- [ ] **Step 2: Run** `cargo test --locked sysparams::spi` — Expected: FAIL to compile (`Accessibility` module and helpers missing). Paste the output.
- [ ] **Step 3: Implement** the feature, trait, helpers and `SET_FLAGS`. Until Task 3 uses them outside tests, clippy reports the helpers as dead: put on each reported item the narrowest `#[expect(dead_code, reason = "first used by accessibility_keys (Task 3)")]`, as `#[cfg_attr(not(test), expect(…))]` where a test uses the item. Task 3 removes them (an unfulfilled `expect` fails clippy, so none can be forgotten).
- [ ] **Step 4: Run** `cargo test --locked` — Expected: PASS, including both `the_store_file_bytes_do_not_change`. Then the four local-CI commands — clean. `git diff --stat` lists only `Cargo.toml` and `src/sysparams/spi.rs` (no `src/sysparams/mod.rs`, no `Cargo.lock`).
- [ ] **Step 5: Commit** — `feat(sysparams): sized SPI GET and SET for the accessibility structures`.

### Task 2: Catalog, blocks and validation (pure) (model: sonnet)

**Files:**
- Create: `src/accessibility_keys/{mod,catalog,blocks,validate}.rs`
- Modify: `src/lib.rs` (`pub mod accessibility_keys;`)

**Interfaces — Consumes:** `crate::sysparams::{AccountCheck, ApiError}`.

**Interfaces — Produces (`catalog.rs`):**
- `#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)] pub enum AkId { StickyKeys, StickyShortcut, StickyLock, StickyTwoKeysOff, StickySound, FilterKeys, FilterShortcut, FilterBeep, ToggleKeys, ToggleShortcut, MouseKeys, MouseShortcut, MouseSpeed, MouseAcceleration, MouseModifiers, MouseNumlock, KeyboardCues, NotificationTime }` (spec 5.1 order; `Ord` is catalog order), with `ALL: [AkId; 18]`, `key()` (the spec ids), `from_key(&str) -> Option<AkId>`, `section() -> AkSection`, `block() -> Block`, `bit() -> Option<u32>` (the 5.1 hex for the 14 flag rows: 5 sticky + 3 filter + 2 toggle + 4 mouse; `None` for the other four: `MouseSpeed`, `MouseAcceleration`, `KeyboardCues`, `NotificationTime`) (P12), `field() -> Option<&'static str>` (`"iMaxSpeed"`, `"iTimeToMaxSpeed"` for the two Mouse Keys numbers; `None` otherwise), `is_number() -> bool` (`MouseSpeed`, `MouseAcceleration`, `NotificationTime`), `control() -> AkControl`.
- `#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)] pub enum AkSection { Sticky, Filter, Toggle, Mouse, Keyboard }`, `ALL: [AkSection; 5]`.
- `#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)] pub enum Block { StickyKeys, FilterKeys, ToggleKeys, MouseKeys, KeyboardCues, MessageDuration }` (write order, spec 5.5 step 6), `ALL: [Block; 6]`, `get_action() -> u32` / `set_action() -> u32` (0x003A/0x003B, 0x0032/0x0033, 0x0034/0x0035, 0x0036/0x0037, 0x100A/0x100B, 0x2016/0x2017), `ignore_mask() -> u32` (0xFFFF0002, 0x2, 0x2, 0xB3000002, 0, 0), `section() -> AkSection` (the two values: `Keyboard`), `rows() -> impl Iterator<Item = AkId>` (catalog order).
- `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum AkControl { Toggle, NumLock, Slider { min: u32, max: u32, step: u32 }, Duration }`: `MouseNumlock` → `NumLock` (segmented); `MouseSpeed` → `Slider { 10, 360, 10 }`; `MouseAcceleration` → `Slider { 1000, 5000, 100 }`; `NotificationTime` → `Duration`; the rest `Toggle`.
- `pub const DURATIONS: [u32; 6] = [5, 7, 15, 30, 60, 300];`
- `#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)] #[serde(tag = "kind", content = "data")] pub enum AkValue { Flag(bool), Number(u32) }`.
- `#[derive(Debug, Clone, PartialEq, Eq)] pub struct AkChange { pub id: AkId, pub value: AkValue }`.
- `AkProblem { Invalid { id: AkId, rule: AkRule }, UnknownSetting(String), Unreadable { block: Block, code: u32 }, WrongAccount { process: String, session: String }, AccountUnknown(String), NotSaved(String), NoOriginal(String) }`.
- `AkFailure { SetFailed { block: Block, code: u32 }, Unreadable { block: Block, code: u32 }, Unverified { block: Block, code: u32 }, Mismatch { id: AkId, wanted: AkValue, read: AkValue }, OtherBitsChanged { block: Block, changes: OtherChanges }, HeldByUiEffects, StoreNotSaved(String) }`; `AkIssue { Problem(AkProblem), Failure(AkFailure) }` (all `Debug, Clone, PartialEq, Eq`).
- `pub fn account_problem(check: &AccountCheck) -> Option<AkProblem>`.

**Interfaces — Produces (`blocks.rs`):**
- `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum BlockValue { Sticky { flags: u32 }, Filter { flags: u32, wait: u32, delay: u32, repeat: u32, bounce: u32 }, Toggle { flags: u32 }, Mouse { flags: u32, max_speed: u32, time_to_max: u32, ctrl_speed: u32, reserved1: u32, reserved2: u32 }, Cues(bool), Duration(u32) }` with `block() -> Block` and `flags() -> Option<u32>`. No `cbSize`.
- `#[derive(Debug, Clone, PartialEq, Eq)] pub struct OtherChanges { pub bits: u32, pub fields: Vec<&'static str>, pub rows: Vec<(AkId, AkValue, AkValue)> }` (`rows`: untouched rows of the block whose value changed, `(id, before, after)`, catalog order; `fields` use the windows names `iWaitMSec`, `iDelayMSec`, `iRepeatMSec`, `iBounceMSec`, `iMaxSpeed`, `iTimeToMaxSpeed`, `iCtrlSpeed`, `dwReserved1`, `dwReserved2`).
- `pub fn row_value(block: &BlockValue, id: AkId) -> Option<AkValue>` (`None` when `id` is not in this block).
- `pub fn with_row(block: &BlockValue, id: AkId, value: AkValue) -> Option<BlockValue>` (`None` when `id` is not in this block or the shape is wrong; one bit or field changed, nothing else).
- `pub fn other_changes(written: &BlockValue, read: &BlockValue, touched: &[AkId]) -> Option<OtherChanges>`: `bits = (written ^ read) & !ignore_mask & !(bits of touched rows)`; every field not owned by a touched row compared; `None` when nothing differs.

**Interfaces — Produces (`validate.rs`):**
- `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum AkRule { WrongShape, OutOfRange { min: u32, max: u32 }, NotAChoice }`.
- `pub fn check_shape(id: AkId, value: &AkValue) -> Option<AkRule>` (`Number` for `is_number()` rows, `Flag` for the rest).
- `pub fn check_value(id: AkId, value: &AkValue) -> Option<AkRule>`: shape first; `MouseSpeed` outside 10..=360 → `OutOfRange { 10, 360 }`; `MouseAcceleration` outside 1000..=5000 → `OutOfRange { 1000, 5000 }`; `NotificationTime` 0 or > 300 → `OutOfRange { min: 1, max: 300 }`, else not in `DURATIONS` → `NotAChoice`; flags pass.

- [ ] **Step 1: Write the failing tests.** `catalog.rs`:
  - `ids_are_the_spec_table_in_order`: `ALL.map(key)` is the 18 spec ids in order, unique; `from_key` round-trips; `from_key("sticky") == None`; sections `[Sticky ×5, Filter ×3, Toggle ×2, Mouse ×6, Keyboard ×2]`; blocks match.
  - `each_bit_is_its_windows_sys_constant`: every `bit()` equals `SKF_STICKYKEYSON`, `SKF_HOTKEYACTIVE`, `SKF_TRISTATE`, `SKF_TWOKEYSOFF`, `SKF_AUDIBLEFEEDBACK` (`windows_sys::Win32::UI::Accessibility`), `FKF_FILTERKEYSON`, `FKF_HOTKEYACTIVE`, `FKF_CLICKON`, `TKF_TOGGLEKEYSON`, `TKF_HOTKEYACTIVE`, `MKF_MOUSEKEYSON`, `MKF_HOTKEYACTIVE`, `MKF_MODIFIERS`, `MKF_REPLACENUMBERS` (`…::WindowsAndMessaging`), and the 5.1 hex literal.
  - `each_action_is_its_windows_sys_constant`: the twelve `SPI_GET*/SPI_SET*` constants (`STICKYKEYS`, `FILTERKEYS`, `TOGGLEKEYS`, `MOUSEKEYS`, `KEYBOARDCUES`, `MESSAGEDURATION`) and the hex of spec 5.1.
  - `ignore_masks_are_the_or_of_their_constants`: sticky = `SKF_AVAILABLE` | the twelve Shift/Ctrl/Alt latched and locked | the four Win-key bits = 0xFFFF0002; filter `FKF_AVAILABLE` = 0x2; toggle `TKF_AVAILABLE` = 0x2; mouse `MKF_AVAILABLE | MKF_LEFTBUTTONDOWN | MKF_RIGHTBUTTONDOWN | MKF_LEFTBUTTONSEL | MKF_RIGHTBUTTONSEL | MKF_MOUSEMODE` = 0xB3000002; the two values 0.
  - `the_value_serialises_like_setting_value`: `AkValue::Flag(true)` → `{"kind":"Flag","data":true}`, `Number(80)` → `{"kind":"Number","data":80}`.
  - `account_problem_maps_both_cases`.

  `blocks.rs` (seed `Sticky 0x1FE`, `Filter 0x7E/1000/1000/500/0`, `Toggle 0x3E`, `Mouse 0x1000003E/80/3000/0/0/0`):
  - `row_values_read_the_observed_seed`: `StickyShortcut` → `Flag(true)`, `StickyKeys` → `Flag(false)`, `MouseSpeed` → `Number(80)`, `MouseNumlock` → `Flag(false)`; `row_value(Sticky, FilterKeys) == None`.
  - `with_row_changes_only_its_own_bit` (spec 7.1): for each flag row, for each of the 32 bits `b`, inputs `1 << b` and `!(1 << b)` (fields seeded non-zero), both `Flag(true)` and `Flag(false)`: every bit except the row's keeps its input value; every field unchanged.
  - `with_row_changes_only_its_own_field`: `MouseSpeed Number(120)` changes `max_speed` only; `MouseAcceleration` `time_to_max` only; `ctrl_speed`, reserved and flags unchanged; `with_row(Mouse, FilterKeys, …) == None`; `with_row(Mouse, MouseSpeed, Flag(true)) == None`.
  - `ignored_bits_are_not_changes`: for each set bit of each mask (incl. `MKF_LEFTBUTTONSEL` 0x10000000, the Win-key bits 0x00C00000 / 0xC0000000), `other_changes(written, read_with_bit_flipped, &[]) == None`.
  - `preserved_bits_and_fields_are_changes`: sticky `SKF_CONFIRMHOTKEY` flipped → `bits == 0x8`; filter `iWaitMSec` 1000 → 0 → `fields == ["iWaitMSec"]`; mouse `iCtrlSpeed` and `dwReserved2` changed → both named; sticky undefined 0x200 flipped → `bits == 0x200`.
  - `an_untouched_row_that_changed_is_named`: touched `[StickySound]`, read has `SKF_HOTKEYACTIVE` cleared → `rows == [(StickyShortcut, Flag(true), Flag(false))]`, `bits == 0x4`; a touched row's own bit differing is not in `bits`.

  `validate.rs`:
  - `ranges_at_their_edges` (spec 7.1): speed 9 / 10 / 360 / 361; acceleration 999 / 1000 / 5000 / 5001; notification 0 → `OutOfRange { 1, 300 }`, 1 → `NotAChoice`, 4 → `NotAChoice`, 5 → `None`, 6 → `NotAChoice`, 300 → `None`, 301 → `OutOfRange`.
  - `the_wrong_shape_is_refused`: `check_value(StickyKeys, &Number(1)) == Some(WrongShape)`, `check_shape(MouseSpeed, &Flag(true)) == Some(WrongShape)`, `check_shape(MouseSpeed, &Number(9999)) == None`; flags pass.
- [ ] **Step 2: Run** `cargo test --locked accessibility_keys::` — Expected: FAIL. Paste the output.
- [ ] **Step 3: Implement** the three files and `mod.rs` (`//!` docs with the rule "WinTune never writes `HKCU\Control Panel\Accessibility`; only `SystemParametersInfoW` changes these settings"; `pub use` of each), and the `lib.rs` line.
- [ ] **Step 4: Run** `cargo test --locked accessibility_keys::` — Expected: PASS; then local CI.
- [ ] **Step 5: Commit** — `feat(accessibility-keys): catalog, bit mapping and validation`.

### Task 3: Backend, fake, store and the `.reg` net (model: sonnet)

**Files:**
- Create: `src/accessibility_keys/backend.rs`, `src/accessibility_keys/store.rs`
- Modify: `src/accessibility_keys/mod.rs`, `src/sysparams/spi.rs` (remove Task 1's `expect(dead_code)` attributes), `src/sysparams/mod.rs` (add `spi_get_sized`, `spi_set_sized`, `SpiStruct` to the existing `pub(crate) use spi::{…}` line, P4)

**Interfaces — Consumes:** Task 1 (`spi_get_sized`, `spi_set_sized`, plus `spi_get`, `spi_set`, `SetCall::PvValue`), Task 2, `SnapshotStore`, `export_values`, `sysparams::test_support::Fixture`, `persist::{load_json, save_json, LoadError}`.

**Interfaces — Produces (`backend.rs`):**
- `pub trait AccessKeysApi: Send + Sync { fn get(&self, block: Block) -> Result<BlockValue, ApiError>; fn set(&self, value: &BlockValue) -> Result<(), ApiError>; fn ui_effects(&self) -> Result<bool, ApiError>; }`.
- `pub struct SpiAccessKeys;`: the four structures through `spi_get_sized` / `spi_set_sized` with the block's actions; `KeyboardCues` GET into a `u32` (`!= 0`), SET `SetCall::PvValue { action: 0x100B, pv: 0 | 1 }`; `MessageDuration` GET into a `u32`, SET `PvValue { action: 0x2017, pv: secs }`; `ui_effects` = `spi_get(SPI_GETUIEFFECTS)` into a `u32`. Private conversions between `BlockValue` and the windows-sys structs.
- `#[cfg(test)] #[derive(Debug, Clone, PartialEq, Eq)] pub(crate) enum AkCall { Get(Block), Set(BlockValue), UiEffects }`.
- `#[cfg(test)] pub(crate) struct FakeAccessKeys` (state behind a `Mutex`), `new()` seeded with the OBSERVED values of spec 3.8 (as in Task 2's tests, `Cues(false)`, `Duration(5)`, UI effects `Ok(true)`). Methods: `value(Block) -> BlockValue`, `put(BlockValue)`, `fail_get(Block)` (every GET), `fail_get_from(Block, nth: usize)` (the `nth` GET of that block, 1-based, and every later one), `fail_set(Block)`, `fail_readback(Block)` (GETs after a SET of that block fail), `alter_on_set(Block, impl Fn(&mut BlockValue) + Send + Sync + 'static)` (applied to the stored value after each SET: mismatch, `OtherBitsChanged`, ignored state bits), `alter_after_get(Block, nth: usize, impl Fn(&mut BlockValue) + …)` (applied once, right after the `nth` GET returns: a hot key between read and write), `set_ui_effects(Result<bool, ApiError>)`, `calls() -> Vec<AkCall>`, `sets() -> Vec<BlockValue>`. Every failure is `ApiError { code: 5 }`.

**Interfaces — Produces (`store.rs`):**
- `pub type AkBackupStore = SnapshotStore<AkValue>;`, `default_ak_store_path()` (`app_data_dir().join("accessibility-keys-backups.json")`), `load_ak_store(&Path) -> Result<AkBackupStore, LoadError>`, `save_ak_store(&AkBackupStore, &Path) -> Result<(), String>`.
- `pub const ACCESSIBILITY_KEYS: [&str; 6] = [r"Control Panel\Accessibility", r"Control Panel\Accessibility\StickyKeys", r"Control Panel\Accessibility\Keyboard Response", r"Control Panel\Accessibility\ToggleKeys", r"Control Panel\Accessibility\MouseKeys", r"Control Panel\Desktop"];`, `export_accessibility(source: &RegTarget, reg_dir: &Path) -> Result<PathBuf, String>` = one `export_values(source, &ACCESSIBILITY_KEYS, reg_dir, "accessibility-keys")`.
- `#[cfg(test)] pub(crate) mod test_support`: `USER = "TEST\\user"`, `fixture()` (sandbox `Control Panel\Accessibility` with `MessageDuration` `"5"`; subkeys `StickyKeys` `Flags` `"510"`, `Keyboard Response` `Flags` `"126"`, `ToggleKeys` `Flags` `"62"`, `MouseKeys` `Flags` `"62"`, `HighContrast` `Flags` `"126"`; `Control Panel\Desktop` `UserPreferencesMask` binary), `store_path(&Fixture)`, `accessibility(&Fixture) -> RegistryKeySnapshot`.

- [ ] **Step 1: Write the failing tests.** `backend.rs`:
  - `blocks_round_trip_through_the_windows_structs`: each seeded `BlockValue` → struct → `BlockValue` equal; the struct's `cbSize` is not part of it.
  - `the_fake_starts_observed_and_logs_every_call`: seed values; `alter_on_set(StickyKeys, |v| set 0x8)` then `set(Sticky { flags: 0 })` → `value(StickyKeys) == Sticky { flags: 0x8 }` (P6: the seed 0x1FE already has 0x8, so the SET must start from a value without it); `fail_get_from(FilterKeys, 2)` → first GET `Ok`, second `Err(ApiError { code: 5 })`; `alter_after_get(ToggleKeys, 1, …)` changes the stored value after the first GET only; `calls()` in order.
  - `every_real_read_succeeds` (ruling R4, trait level): `SpiAccessKeys.get(b)` `Ok` for the six blocks; when `max_speed != 0`, `max_speed` in 10..=360 and `time_to_max` in 1000..=5000; `Duration(n)` with `n >= 1`; `ui_effects()` `Ok`. **Never calls `set`.** Not `#[ignore]`d. The range checks are mandated by spec 7.1 / R4 (P24); if they fail on the owner's PC or in CI because a live value is outside the documented range, mark the test `#[ignore]` with the observed values in a comment, as R4 allows.

  `store.rs`:
  - `the_store_has_the_spec_shape` (spec 5.11): `record_first("U", "sticky_shortcut", "x", AkValue::Flag(true))` serialises to `{"users":{"U":{"sticky_shortcut":{"timestamp":"x","value":{"kind":"Flag","data":true}}}}}`; save / load round-trip; `default_ak_store_path()` ends with `accessibility-keys-backups.json`.
  - `the_reg_net_exports_the_six_keys_own_values`: file name ends `-accessibility-keys.reg`; text has `"MessageDuration"="5"`, a `…\Accessibility\StickyKeys]` header with `"Flags"="510"`, `Keyboard Response`, `ToggleKeys`, `MouseKeys`, `"UserPreferencesMask"`; no `HighContrast`, no `[-`; `accessibility(&f)` unchanged. P23: the test reads the `.reg` through a local file-private `utf16_file` helper, a fifth copy following the precedent of `src/{mouse_keyboard,region_formats,sysparams,visual_effects}/store.rs` (those two modules are frozen, so no shared helper); the reviewer does not flag the duplicate.
- [ ] **Step 2: Run** `cargo test --locked accessibility_keys::` — Expected: FAIL. Paste the output.
- [ ] **Step 3: Implement.** Remove every `expect(dead_code)` Task 1 added, and add the three names to the `pub(crate) use spi::{…}` line of `src/sysparams/mod.rs` (P4).
- [ ] **Step 4: Run** `cargo test --locked`, then local CI — Expected: PASS and clean (clippy proves no `expect` is left).
- [ ] **Step 5: Commit** — `feat(accessibility-keys): SPI backend, fake, store and .reg net`.

### Task 4: Scan, Apply and Restore (model: opus)

**Files:**
- Create: `src/accessibility_keys/engine.rs`
- Modify: `src/accessibility_keys/mod.rs`

**Interfaces — Consumes:** Tasks 2-3; `clock::now_local`; `associations::OperationReport`; `backups::RegTarget`.

**Interfaces — Produces (`engine.rs`):**
- `#[derive(Debug, Clone, PartialEq)] pub struct AkScan { pub blocks: BTreeMap<Block, Result<BlockValue, ApiError>>, pub account: AccountCheck }` with `live(id) -> Option<AkValue>`, `block(b) -> Option<&BlockValue>`, `read_error(id) -> Option<ApiError>` (its block's), `account_ok() -> bool`.
- `pub fn scan_accessibility_keys(api: &dyn AccessKeysApi, account: &dyn Fn() -> AccountCheck) -> AkScan`: one GET per block in `Block::ALL` order, then the account. Never a SET.
- `pub struct AkOptions<'a> { pub user: String, pub store_path: PathBuf, pub reg_backup_dir: PathBuf, pub reg_source: &'a RegTarget, pub account: &'a dyn Fn() -> AccountCheck, pub progress: &'a dyn Fn(usize, usize, &str) }`.
- `#[derive(Debug, Default)] pub struct AkReport { pub report: OperationReport, pub issues: Vec<AkIssue> }`, invariant `report.errors[i] == english_issue(&issues[i])`; `succeeded` holds `AkId::key` strings.
- `pub fn english_block(b: Block) -> &'static str` ("Sticky Keys", "Filter Keys", "Toggle Keys", "Mouse Keys", "Keyboard cues", "Notification time") and `pub fn english_issue(issue: &AkIssue) -> String`: worded as Visual effects'; `Mismatch` → `{key}: Windows kept {read} instead of {wanted}` (`on` / `off` / number); `OtherBitsChanged` → `{block}: Windows changed other options (bits 0x{bits:08X}; fields …; {key} {before} -> {after} …)`; `HeldByUiEffects` → `keyboard_cues: Windows may keep this off while UI effects is off`.
- **Shared write (P11):** one private `fn write_block(api: &dyn AccessKeysApi, block: Block, rows: &[(AkId, AkValue)]) -> BlockOutcome` in `engine.rs`: fresh GET (`Unreadable`), `with_row` per row, SET (`SetFailed`), readback GET (`Unverified`), each row compared (`Mismatch`; the `keyboard_cues` `ui_effects` path of ruling R2), then `other_changes` (`OtherBitsChanged`). `BlockOutcome` carries the issues and which ids matched. Apply (step 6) and Restore both call it; Apply adds `progress` and the step-7 forget rules around it, Restore adds its own forget-on-match. The logic is written once.
- `pub fn apply_accessibility_keys(api: &dyn AccessKeysApi, store: &mut AkBackupStore, changes: &[AkChange], opts: &AkOptions) -> AkReport`, spec 5.5 steps 1-7: a later change of an id replaces an earlier one; no change, no call; step 2 `check_value`; step 3 one GET per touched block (catalog order); step 5 store then `export_accessibility`, rollback as Visual effects; step 6 per touched block in `Block` order: `progress(i, n, english_block)`, fresh GET (failure → `AkFailure::Unreadable`, next block still tried), `with_row` for each touched row, SET (`SetFailed`), readback GET (`Unverified`), each touched row compared (`Mismatch`; for `keyboard_cues` → `api.ui_effects()`: `Ok(false)` → `HeldByUiEffects`, `Ok(true)` → `Mismatch`, `Err` → `Unverified { block: KeyboardCues, .. }` (ruling R2)), then `other_changes(written, read, touched)` → `OtherBitsChanged` (one per block, after the row checks); step 7 forget per spec 5.5 (a refused SET or failed fresh GET: after value = step-3 value; `Unverified` and `HeldByUiEffects` keep), save if changed (`StoreNotSaved`, reported once).
- `pub fn restore_accessibility_keys(api: &dyn AccessKeysApi, store: &mut AkBackupStore, ids: &[String], opts: &AkOptions) -> AkReport`, spec 5.9: account first; per key in `ids` order: unknown → `UnknownSetting`, no snapshot → `NoOriginal`, `check_shape` fails → `Invalid { id, rule: WrongShape }`, each skipped while the rest are restored; then per block `write_block` (the same read-modify-write and readback as Apply) with the originals (no range check, no `.reg`); forget on match; save if changed.

Test setup: `FakeAccessKeys::new()`, `fixture()`, `account = || AccountCheck::Same`.

- [ ] **Step 1: Write the failing tests** in `engine.rs` (spec 7.1 "Engine" and "Restore"):
  - `the_scan_reads_every_block_once`: `fail_get(ToggleKeys)` → `read_error(ToggleShortcut) == Some(ApiError { code: 5 })`, `live(MouseSpeed) == Some(Number(80))`; `calls()` six `Get`s in `Block::ALL` order, no `Set`.
  - `apply_reads_snapshots_writes_and_reads_back`: `sticky_shortcut Flag(false)` → `value(StickyKeys) == Sticky { flags: 0x1FA }`; `original(USER, "sticky_shortcut") == Some(&Flag(true))`; one `.reg`; `calls() == [Get(StickyKeys), Get(StickyKeys), Set(Sticky { flags: 0x1FA }), Get(StickyKeys)]`.
  - `two_rows_of_one_structure_give_one_set` and `rows_of_two_structures_are_written_in_catalog_order` (changes given mouse first, sticky second → `sets()` sticky then mouse).
  - `the_set_carries_preserved_bits_and_fields_as_read`: `put(Filter { flags: 0x7E | 0x100, wait: 1500, delay: 800, repeat: 300, bounce: 0 })` (values off the seed, P7), change `filter_beep Flag(false)` → the SET is `Filter { flags: 0x13E, wait: 1500, delay: 800, repeat: 300, bounce: 0 }`; `put(Mouse { ctrl_speed: 7, reserved2: 0, flags: 0x1000003E, .. })`, `mouse_speed 120` → the SET keeps `ctrl_speed 7` and `flags 0x1000003E`.
  - `a_hot_key_between_the_read_and_the_write_is_kept` (Review Focus 1): `alter_after_get(StickyKeys, 1, |v| set SKF_STICKYKEYSON)`, change `sticky_sound Flag(false)` → the SET has bit 0x1 set and 0x40 clear; no issue.
  - `every_refusal_writes_nothing`: one case per line from a fresh fake and fixture, each giving exactly that one problem, `sets()` empty, store file and `.reg` folder as before: `Different` → `WrongAccount` with `calls()` empty; `mouse_speed 361` → `Invalid { MouseSpeed, OutOfRange { 10, 360 } }`; `notification_time 6` → `Invalid { NotificationTime, NotAChoice }`; `sticky_keys Number(1)` → `Invalid { StickyKeys, WrongShape }`; `fail_get(MouseKeys)` → `Unreadable { MouseKeys, 5 }`; `store_path` a directory → `NotSaved(_)`; `reg_backup_dir` a file → `NotSaved(_)`, store in memory and on disk as before.
  - `failures_are_reported_and_the_next_block_is_still_written`: `fail_set(StickyKeys)`, `fail_readback(FilterKeys)`, `alter_on_set(ToggleKeys, keep TKF_HOTKEYACTIVE set)`; changes `sticky_shortcut off`, `filter_beep off`, `toggle_shortcut off`, `notification_time 30` → issues `[SetFailed { StickyKeys, 5 }, Unverified { FilterKeys, 5 }, Mismatch { ToggleShortcut, Flag(false), Flag(true) }]`, `succeeded == ["notification_time"]`.
  - `a_failed_fresh_get_writes_nothing_to_that_structure`: `fail_get_from(MouseKeys, 2)` with `mouse_speed 120` and `sticky_sound off` → `AkFailure::Unreadable { MouseKeys, 5 }`, no `Set(Mouse…)`, the sticky SET made; the `mouse_speed` snapshot taken by this Apply is forgotten.
  - `other_bits_changed_is_reported_once_and_names_untouched_rows`: `alter_on_set(StickyKeys, |v| v.flags &= !0x14)` (clears 0x10, which the seed 0x1FE has set, and 0x4; P1), change `sticky_sound off` → one `OtherBitsChanged { StickyKeys, OtherChanges { bits: 0x14, fields: [], rows: [(StickyShortcut, Flag(true), Flag(false))] } }`; `sticky_sound` still `succeeded` and its snapshot kept; no snapshot for `sticky_shortcut`.
  - `a_state_bit_windows_sets_is_not_a_failure`: `alter_on_set(MouseKeys, |v| flip MKF_LEFTBUTTONSEL and set MKF_LEFTBUTTONDOWN)`, `alter_on_set(StickyKeys, |v| set 0x00400000)`; change `mouse_speed 120` and `sticky_sound off` (P8: a SET must happen for the closures to run) → `sets().len() == 2`, `issues` empty, both ids in `succeeded`.
  - `keyboard_cues_held_unverified_or_mismatch`: `alter_on_set(KeyboardCues, |v| *v = Cues(false))`, change `Flag(true)`: `set_ui_effects(Ok(false))` → `HeldByUiEffects`, snapshot kept; `Ok(true)` → `Mismatch`; `Err` → `Unverified { KeyboardCues, 5 }`, snapshot kept (ruling R2); the snapshot holds the step-3 value `Flag(false)` (ruling R1).
  - `a_second_apply_keeps_the_first_snapshot`, `a_value_back_at_its_original_is_forgotten`, `a_refused_set_forgets_the_snapshot_it_took`.
  - Restore: `restore_reports_bad_ids_and_restores_the_rest` (snapshots `sticky_shortcut Flag(true)`, `mouse_speed Flag(true)`; ids `["sticky", "filter_keys", "sticky_shortcut", "mouse_speed"]` → `[UnknownSetting("sticky"), NoOriginal("filter_keys"), Invalid { MouseSpeed, WrongShape }]`, one sticky SET); `restore_leaves_the_other_rows_as_they_are_live` (snapshot `sticky_sound Flag(true)`; live then `put(Sticky { flags: 0x1FE & !0x4 & !0x40 })` → the SET is `0x1FE & !0x4`); `restore_writes_an_out_of_range_original` (`mouse_speed Number(400)` → written); `restore_uses_one_set_per_structure_and_no_reg`; `a_restore_mismatch_keeps_the_snapshot`; `restore_as_the_wrong_account_calls_nothing`.
- [ ] **Step 2: Run** `cargo test --locked accessibility_keys::engine` — Expected: FAIL. Paste the output.
- [ ] **Step 3: Implement** `engine.rs`.
- [ ] **Step 4: Run** `cargo test --locked accessibility_keys`, then local CI — Expected: PASS, clean.
- [ ] **Step 5: Commit** — `feat(accessibility-keys): scan, apply and restore with a read-modify-write per structure`.

### Task 5: App state, jobs, confirmations and messages (model: opus)

**Files:**
- Create: `src/ui/accessibility_keys_state.rs`
- Modify: `src/ui/mod.rs`, `jobs.rs`, `confirm.rs`, `test_support.rs`, `src/i18n/messages.rs`, `src/i18n/tests.rs`, both `.resx`

**Interfaces — Consumes:** Tasks 2-4; the Region formats state as the model (`reload_rf_store`, `pump_rf_scan`, `spawn_rf_job`, `finish_rf_job`); Mouse & keyboard's `start_mk_apply` / `run_mk_apply` / `request_apply_mouse_keyboard` for the question before the write.

**Interfaces — Produces:**
- **`AppEnv` gains** `access_keys: Arc<dyn AccessKeysApi>` (`Arc::new(SpiAccessKeys)`), `ak_store_path: PathBuf` (`default_ak_store_path()`). Account and `.reg` source reuse `input_account` and `mk_reg_source`. `ReportKind` gains `AppliedAccessibilityKeys` / `RestoredAccessibilityKeys` (toast keys `report.applied_accessibility_keys[_one]`, `report.restored_accessibility_keys[_one]`, ruling R8); the `ReportKind` match in `show_report` (`src/ui/mod.rs`) gets the two arms, each choosing the `_one` key with `tr.plural` (P13).
- **`TempIcons`** gains `access_keys: Arc<FakeAccessKeys>`, `fake_access_keys()` and `dir/accessibility-keys-backups.json`. A free `pub(super) fn run_until_ak_scanned(app: &mut WinTuneApp, ctx: &egui::Context)` goes next to `run_until_rf_scanned` in `test_support.rs`, not a `TempIcons` method (P15).
- **`WinTuneApp` fields:** `ak_store: AkBackupStore`, `ak_store_error: Option<LoadError>`, `ak_scan: Option<AkScan>`, `ak_scan_job: Option<BackgroundJob<AkScan>>`, `ak_scan_needed: bool`, `ak_pending: BTreeMap<AkId, AkValue>`. (`ak_search: String` is added by Task 6, where the search box first reads it, P5.) `boot` calls `reload_ak_store()` and `request_ak_scan()` (ruling R8); `ui()` calls `pump_ak_scan(ctx)` after `pump_rf_scan`.
- **`accessibility_keys_state.rs`:**
  - `reload_ak_store`, `request_ak_scan`, `pump_ak_scan(ctx)` like Region formats' (never while busy; panic → `ak.scan_failed`). A finished scan drops pending values that equal the live one or whose block is unreadable (ruling R6).
  - `ak_display(id) -> Option<AkValue>` (pending, else live); `ak_original(id) -> Option<AkValue>`; `ak_locked(id) -> bool`.
  - `set_ak_wanted(&mut self, id, v: AkValue)`: removes the entry when `v` equals live, else inserts; nothing on a locked row or before the first scan.
  - `ak_row_rule(&self, id) -> Option<AkRule>`: `check_value` of a pending value only; `ak_any_invalid() -> bool`.
  - `apply_ak_shortcuts_off(&mut self)` (spec 5.8, ruling R5): for `StickyShortcut`, `FilterShortcut`, `ToggleShortcut`, `MouseShortcut`: when not locked and `ak_display == Some(Flag(true))`, `set_ak_wanted(id, Flag(false))`; never touches another row.
  - `ak_filter_note(&self) -> bool` (spec 5.7): `filter_keys` shown on and `FilterShortcut` pending `Flag(false)`.
  - `ak_needs_filter_confirm(&self) -> bool`: `filter_keys` pending `Flag(true)` and live `Flag(false)`.
  - `ak_filter_warning(&self) -> String` (spec 5.7, ruling R3): `ak.confirm.filter_on.intro`; then, from the scan's `FilterKeys` block, either `…bounce` (bounce ≠ 0) or each of `…wait`, `…delay`, `…repeat` whose value ≠ 0, each with `messages::ak_seconds`; then `…shortcut` when `FilterShortcut` (pending, else live) is `Flag(true)`, else `…shortcut_off` (also when unknown). Lines joined by `" "`. No block → intro plus the shortcut line.
  - `ak_changes() -> Vec<AkChange>` (empty before the first scan or when `!account_ok()`; pending, unlocked, differing, catalog order), `ak_pending_count()`, `discard_ak_changes()`, `ak_slot_name(key) -> String` (`ak_title`, else the raw key).
- **`jobs.rs`:** `AkOutcome { report: AkReport, store: AkBackupStore, restored: bool }`; `RunningJob::AccessibilityKeys { job, restore }` in every arm, plus an `AccessibilityKeys(AkOutcome)` variant of the private `enum Finished` that `poll_job` matches (P13) (`job.apply_accessibility_keys` / `job.restore_accessibility_keys`, `job.name.*`, history `("Accessibility keys", "Apply" | "Restore")`); `ak_blocked_reason()`; `start_ak_apply(ctx)` (busy → blocked → invalid (`ak.apply_blocked_invalid`) → no changes → `ak_needs_filter_confirm()` → `request_apply_ak_filter_on()`; else `run_ak_apply`); `run_ak_apply(ctx)` re-checks and recomputes `ak_changes()`, then spawns; `start_ak_restore(ctx, ids: Vec<String>)`; `spawn_ak_job`; `finish_ak_job` (a clean apply clears `ak_pending`; a restore drops the pending value of each succeeded key only; toast with `ak_issue`; History gets the English report). The finish block of `poll_job` adds `reload_ak_store()` (panic branch) and `request_ak_scan()` (ruling R8); it already calls `request_mk_scan()`.
- **`confirm.rs`:** `ConfirmAction::ApplyAccessibilityKeysFilterOn` → `run_ak_apply`; `request_apply_ak_filter_on()`: title `ak.confirm.filter_on.title`, message `ak_filter_warning()`, button `ak.confirm.filter_on.button`; Cancel writes nothing and keeps pending. `ConfirmAction::RestoreAccessibilityKeys(Vec<String>)`; `request_restore_accessibility_keys(ids)`: empty → nothing; `ak.restore_title`, `ak.restore_message_one` when one distinct id is restored, else `ak.restore_message`, with `named_list(.., ak_slot_name, "ak.restore_many")` (chosen as the twins do in `confirm.rs`, P9), plus `"\n\n"` + `ak_filter_warning()` when `filter_keys` is among `ids` with original `Flag(true)` and live not `Flag(true)` (spec 5.7 "Restore").
- **`messages.rs`:** `ak_title(tr, AkId)`, `ak_description(tr, AkId)`, `ak_section(tr, AkSection)`, `ak_block(tr, Block)` (sections, the two values by their titles), `ak_seconds(tr, ms: u32) -> String` (one decimal, `ak.decimal_point` as separator, `ak.value.seconds_short`; 3000 → "3.0 s" / "3,0 s", ruling R9), `ak_duration(tr, secs: u32) -> String` (multiples of 60 from 60 → `ak.value.minutes_one` when `tr.is_one(n)` else `ak.value.minutes`, with `n = secs / 60`; else `ak.value.seconds_one` when `tr.is_one(secs)` else `ak.value.seconds`; P3, P21), `ak_value(tr, id: Option<AkId>, v: &AkValue) -> String` (History form: `MouseNumlock` → `numlock_on/off`; other flags → `on/off`; `MouseSpeed` raw; `MouseAcceleration` → `ak_seconds`; `NotificationTime` → `ak_duration`; unknown id: flag `on/off`, number raw), `ak_rule`, `ak_problem`, `ak_failure`, `ak_issue`; `history_module` maps `"Accessibility keys"`.

**Keys added in this task (EN / FR):**

| Key | English | French |
|---|---|---|
| `job.apply_accessibility_keys` / `job.restore_accessibility_keys` | Applying accessibility keys… / Restoring accessibility keys… | Application des touches d'accessibilité… / Restauration des touches d'accessibilité… |
| `job.name.apply_accessibility_keys` / `job.name.restore_accessibility_keys` | Applying accessibility keys / Restoring accessibility keys | L'application des touches d'accessibilité / La restauration des touches d'accessibilité |
| `report.applied_accessibility_keys` / `_one` | {0} settings applied / {0} setting applied | {0} paramètres appliqués / {0} paramètre appliqué |
| `report.restored_accessibility_keys` / `_one` | {0} settings restored / {0} setting restored | {0} paramètres restaurés / {0} paramètre restauré |
| `history.module.accessibility_keys` | Accessibility keys | Touches d'accessibilité |
| `ak.scan_failed` / `ak.apply_blocked_invalid` | Could not read the accessibility settings: {0} / Fix the values marked in red first | Impossible de lire les paramètres d'accessibilité : {0} / Corrigez d'abord les valeurs en rouge |
| `ak.section.sticky` / `.filter` / `.toggle` / `.mouse` / `.keyboard` | Sticky Keys / Filter Keys / Toggle Keys / Mouse Keys / Keyboard and notifications | Touches rémanentes / Touches filtres / Touches bascules / Touches souris / Clavier et notifications |
| `ak.title.<id>` (18, catalog order) | Sticky Keys / Sticky Keys shortcut / Lock modifier keys when pressed twice / Turn off Sticky Keys when two keys are pressed together / Play a sound for modifier keys / Filter Keys / Filter Keys shortcut / Beep when keys are pressed or accepted / Toggle Keys / Toggle Keys shortcut / Mouse Keys / Mouse Keys shortcut / Pointer top speed / Time to reach top speed / Ctrl speeds up, Shift slows down / Keypad moves the pointer when / Underline access keys / Dismiss notifications after | Touches rémanentes / Raccourci des touches rémanentes / Verrouiller une touche de modification pressée deux fois / Désactiver les touches rémanentes quand deux touches sont pressées ensemble / Son pour les touches de modification / Touches filtres / Raccourci des touches filtres / Bip quand une touche est pressée ou acceptée / Touches bascules / Raccourci des touches bascules / Touches souris / Raccourci des touches souris / Vitesse maximale du pointeur / Temps pour atteindre la vitesse maximale / Ctrl accélère, Maj ralentit / Le pavé numérique déplace le pointeur quand / Souligner les touches d'accès / Masquer les notifications après |
| `ak.desc.<id>` (18) | one sentence each within spec 5.1-5.2; the four shortcut rows say "Press Shift five times", "Hold right Shift for 8 seconds", "Hold Num Lock for 5 seconds", "Left Alt + left Shift + Num Lock" | same meaning; "Maj" for Shift, "Verr Num" for Num Lock (spec 5.14): "Appuyez cinq fois sur Maj", "Maintenez Maj droite 8 secondes", "Maintenez Verr Num 5 secondes", "Alt gauche + Maj gauche + Verr Num" |
| `ak.value.on` / `.off` / `.numlock_on` / `.numlock_off` | On / Off / Num Lock on / Num Lock off | Activé / Désactivé / Verr Num activé / Verr Num désactivé |
| `ak.value.seconds` / `.seconds_one` / `.minutes_one` / `.minutes` / `.seconds_short` / `ak.decimal_point` | {0} seconds / {0} second / {0} minute / {0} minutes / {0} s / . | {0} secondes / {0} seconde / {0} minute / {0} minutes / {0} s / , |
| `ak.rule.wrong_shape` / `.out_of_range` / `.not_a_choice` | This value has the wrong type / Must be between {0} and {1} / Not one of the listed durations | Cette valeur n'a pas le bon type / Doit être entre {0} et {1} / Ne fait pas partie des durées proposées |
| `ak.problem.invalid` / `.unknown` / `.unreadable` / `.no_original` | {0}: {1} / {0} is a setting this version of WinTune does not know. / {0}: Windows could not read these settings (error {1}). / {0}: no original value is saved. | {0} : {1} / {0} est un paramètre que cette version de WinTune ne connaît pas. / {0} : Windows n'a pas pu lire ces paramètres (erreur {1}). / {0} : aucune valeur d'origine n'est enregistrée. |
| `ak.problem.wrong_account` / `.account_unknown` / `.not_saved` | WinTune runs as {0}, but {1} is signed in. Accessibility keys would be saved for the wrong account. / WinTune cannot tell which account is signed in ({0}), so it does not change accessibility keys. / Nothing applied: the originals or the .reg backup could not be saved ({0}). | WinTune s'exécute en tant que {0}, mais c'est {1} qui a ouvert la session. Les touches d'accessibilité seraient enregistrées pour le mauvais compte. / WinTune ne peut pas savoir quel compte a ouvert la session ({0}) : il ne modifie donc pas les touches d'accessibilité. / Rien n'a été appliqué : les valeurs d'origine ou la sauvegarde .reg n'ont pas pu être enregistrées ({0}). |
| `ak.failure.set` / `.unreadable` / `.unverified` / `.mismatch` | {0}: Windows refused the change (error {1}). / {0}: not written, because WinTune could not read it again (error {1}). / {0}: WinTune could not read the settings back (error {1}). / {0}: Windows kept {1} instead of {2}. | {0} : Windows a refusé le changement (erreur {1}). / {0} : non écrit, car WinTune n'a pas pu le relire (erreur {1}). / {0} : WinTune n'a pas pu relire les paramètres (erreur {1}). / {0} : Windows a gardé {1} au lieu de {2}. |
| `ak.failure.other_bits_changed` / `.other_row` / `.held_by_ui_effects` / `.store` | {0}: Windows changed other options. / {0} is now {1} (was {2}) / {0}: Windows may keep this off while UI effects is off on the Visual effects page. / The change was made, but the saved originals could not be updated: {0} | {0} : Windows a modifié d'autres options. / {0} vaut maintenant {1} (avant : {2}) / {0} : Windows peut le garder désactivé tant que les effets d'interface sont désactivés sur la page Effets visuels. / Le changement est fait, mais les valeurs d'origine n'ont pas pu être mises à jour : {0} |
| `ak.confirm.filter_on.title` / `.button` / `.intro` | Turn on Filter Keys? / Turn on Filter Keys / The keyboard may ignore brief or repeated keystrokes. | Activer les touches filtres ? / Activer les touches filtres / Le clavier peut ignorer les frappes brèves ou répétées. |
| `ak.confirm.filter_on.wait` / `.delay` / `.repeat` / `.bounce` | Keys must be held {0} before they count. / Repeat starts after {0}. / Then a key repeats every {0}. / A key pressed again within {0} is ignored. | Une touche doit être maintenue {0} pour compter. / La répétition commence après {0}. / Puis la touche se répète toutes les {0}. / Une touche pressée de nouveau dans les {0} est ignorée. |
| `ak.confirm.filter_on.shortcut` / `.shortcut_off` | Turn it off on this page, or hold right Shift for 8 seconds. / The right Shift shortcut is off, so turn Filter Keys off here or in Settings. | Désactivez-les sur cette page, ou maintenez Maj droite 8 secondes. / Le raccourci Maj droite est désactivé : désactivez les touches filtres ici ou dans Paramètres. |
| `ak.restore_title` / `ak.restore_message` / `ak.restore_message_one` / `ak.restore_many` | Restore original settings? / {0} will get back the value they had before WinTune changed them. / {0}: the value from before WinTune changed it will be restored. / {0} settings | Restaurer les paramètres d'origine ? / {0} retrouveront la valeur qu'ils avaient avant que WinTune les modifie. / {0} : la valeur d'avant la modification par WinTune sera restaurée (copy the French of `rf.restore_message_one`, with "paramètre"). / {0} paramètres |

The slash rows are one key per name, EN and FR in the same order.

**Temporary `expect(dead_code)` (P5):** the page (Task 6) and the originals (Task 7) are the first callers of most of this task's state API, and `ConfirmAction::ApplyAccessibilityKeysFilterOn` / `RestoreAccessibilityKeys` are not constructed until then. On every item clippy reports (expected: `start_ak_apply`, `request_apply_ak_filter_on`, `apply_ak_shortcuts_off`, `set_ak_wanted`, `ak_filter_note`, `discard_ak_changes`, `ak_pending_count`, `request_restore_accessibility_keys`, `ak_slot_name`, `ak_original`, the two `ConfirmAction` variants) put `#[cfg_attr(not(test), expect(dead_code, reason = "first used by the page (Task 6)"))]` (reason "Task 7" where Task 7 is the first caller). Task 6 and Task 7 remove each one they make live; an unfulfilled `expect` fails clippy, so none is left behind.

- [ ] **Step 1: Write the failing tests:**
  - `accessibility_keys_state.rs`:
    - `the_scan_runs_in_background_and_waits_for_jobs` (shaped like the RF twin in `region_formats_state.rs`, P16): `hold_job`, `request_ak_scan`, frames → `ak_scan_job.is_none()` and `fake.calls()` empty; release the job → six `Get`s, `account_ok()`.
    - `a_scan_drops_choices_the_live_value_matches_or_cannot_read` (ruling R6): pending `sticky_shortcut off`, `filter_beep off`, `mouse_speed 120`; `put(Sticky { flags: 0x1FA })`, `fail_get(FilterKeys)`, rescan → `ak_pending == {MouseSpeed: Number(120)}`.
    - `the_preset_turns_off_only_shortcuts_shown_on` (ruling R5): `put(Toggle { flags: 0x3A })` (shortcut live off), `put(Filter { flags: 0x7A, wait: 1000, delay: 1000, repeat: 500, bounce: 0 })` (shortcut live off), `fail_get(MouseKeys)`, rescan; `set_ak_wanted(FilterShortcut, Flag(true))` (pending on over a live off); `apply_ak_shortcuts_off()` → `ak_pending == {StickyShortcut: Flag(false)}` (filter's pending "on" cleared, toggle already off, mouse locked); `fake.sets()` empty.
    - `a_live_value_outside_the_range_never_blocks_apply` (Review Focus 2): `put(Mouse { max_speed: 400, time_to_max: 3333, .. })`, `put(Duration(0))`, rescan → `ak_row_rule` of the three `None`, `!ak_any_invalid()`, `ak_changes()` empty; `set_ak_wanted(MouseSpeed, Number(361))` → `Some(OutOfRange { 10, 360 })`.
    - `the_filter_warning_follows_the_timings` (ruling R3): seed → contains `…wait` with "1.0 s", `…delay` with "1.0 s", `…repeat` with "0.5 s", the `…shortcut` line; `put(Filter { flags: 0x7E, wait: 0, delay: 1000, repeat: 0, bounce: 0 })` → no `…wait`, no `…repeat`; all three 0 → intro and shortcut line only; `bounce: 300` → `…bounce` with "0.3 s" and none of the three; `FilterShortcut` pending off → `…shortcut_off`; French → "1,0 s".
    - `the_filter_warning_without_timings_is_the_generic_line` (Review Focus 4): `fail_get(FilterKeys)`, rescan → intro + `…shortcut_off`, no "0"; and with `ak_scan = None` the same.
    - `the_filter_note_and_confirm_conditions`: `set_ak_wanted(FilterKeys, Flag(true))` → `ak_needs_filter_confirm()`, `!ak_filter_note()`; plus `set_ak_wanted(FilterShortcut, Flag(false))` → `ak_filter_note()`.
    - `changes_are_empty_before_the_first_scan_and_for_the_wrong_account`; `a_slot_is_named_by_its_title_or_its_raw_key` (`"mouse_speed"` → "Pointer top speed"; `"sticky"` → `"sticky"`).
  - `jobs.rs`:
    - `an_accessibility_apply_writes_logs_and_clears_pending`: pending `sticky_shortcut off` → `start_ak_apply`; `pending_confirm` stays `None`; `run_until_idle` → fake sticky flags 0x1FA, History `("Accessibility keys", "Apply")` without errors, `ak_pending` empty, one file ending `-accessibility-keys.reg`.
    - `turning_filter_keys_on_asks_first_and_cancel_writes_nothing`: pending `filter_keys on` → `pending_confirm.action == ApplyAccessibilityKeysFilterOn`, message equals `ak_filter_warning()`; `resolve_confirm(ctx, false)` → `sets()` empty, still pending; again and `resolve_confirm(ctx, true)` → written. Pending `mouse_keys on` alone → no confirmation.
    - `an_invalid_choice_blocks_apply_with_the_red_reason`; `a_partial_apply_keeps_the_choice_and_translates_the_toast` (French, `fail_set(StickyKeys)`); `a_restore_keeps_other_rows_pending_and_unwritten` (Review Focus 3: snapshot `sticky_sound Flag(true)`, `put(Sticky { flags: 0x1BE })` (sound off), rescan, pending `sticky_lock Flag(false)` and `sticky_sound Flag(true)`; restore `["sticky_sound"]` → the only SET is `Sticky { flags: 0x1FE }` (0x80 still set), `ak_pending == {StickyLock: Flag(false)}`); `an_unreadable_store_blocks_apply_and_restore`; `a_restore_from_history_as_the_wrong_account_is_refused`; `a_panicking_accessibility_job_is_logged_and_reloads_the_store`, each shaped like its Region formats twin.
  - `confirm.rs`: `a_restore_of_filter_keys_on_adds_the_warning`: snapshot `filter_keys Flag(true)`, live off → the message contains `ak_filter_warning()`; snapshot `sticky_keys` only → it does not. `an_accessibility_keys_restore_reads_singular_or_counts` (twin of the RF test, P9): one id → the `ak.restore_message_one` text, two ids → the `ak.restore_message` text with the count.
  - `src/i18n/tests.rs`: `every_accessibility_keys_message_translates_in_every_shipped_language`: 18 unique `ak_title`, 5 `ak_section`, every `AkRule` / `AkProblem` / `AkFailure` variant contains its arguments; English `ak_value`: `(MouseNumlock, Flag(true))` → "Num Lock on", `(StickyKeys, Flag(false))` → "Off", `(MouseSpeed, Number(80))` → "80", `(MouseAcceleration, Number(3000))` → "3.0 s" (French "3,0 s"), `(NotificationTime, Number(5))` → "5 seconds", `60` → "1 minute", `300` → "5 minutes", `10` → "10 seconds", `1` → "1 second" (P21); `history_module(tr, "Accessibility keys") == tr.t("history.module.accessibility_keys")`.
- [ ] **Step 2: Run** `cargo test --locked ui::` and `cargo test --locked i18n` — Expected: the new tests FAIL. Paste the output.
- [ ] **Step 3: Implement.** Add every key above to both `.resx` files.
- [ ] **Step 4: Run** `cargo test --locked`, then local CI — Expected: PASS, clean.
- [ ] **Step 5: Commit** — `feat(accessibility-keys): scan job, pending values, preset, Filter Keys question, apply and restore jobs`.

### Task 6: The Accessibility keys page, nav and icon (model: sonnet)

**Files:**
- Create: `src/ui/accessibility_keys_tab.rs`
- Modify: `src/ui/mod.rs` (`ActiveTab::AccessibilityKeys` after `RegionFormats`, `ALL: [ActiveTab; 14]`, `history_module` → `Some("Accessibility keys")`, `owns_action_bar`, dispatch), `src/ui/shell.rs` (nav item after Region formats with `Icon::Accessibility`; `open_page` reloads the ak store when not busy and requests a scan on a page change; the search list `(ActiveTab::AccessibilityKeys, "ak.search")`; the French test), `src/ui/polish.rs` (`search_box_id` → `"search_accessibility_keys"`; and, P10, the four shared helpers `title_matches`, `segmented_with_reason`, `secondary_line`, `note_line` as `pub(crate)` functions, moved from `region_formats_tab.rs`), `src/ui/region_formats_tab.rs` (the four private helpers, about lines 74-112, are deleted and its call sites use `polish::`), `src/ui/home.rs` (`tile_title` arm only), `src/ui/screenshots.rs` (`slug` arm `"accessibility-keys"` only, so the match stays exhaustive), `src/ui/kit/{icons,tests}.rs`, both `.resx`.

**Interfaces — Consumes:** Task 5 (all of `accessibility_keys_state.rs`, `start_ak_apply`, `ak_blocked_reason`, `request_restore_accessibility_keys`, `messages::ak_*`); Task 2 (`AkControl`, `DURATIONS`); kit (`page_header`, `section`, `SettingRow::show_with_note`, `toggle_enabled`, `segmented`, `slider`, `dropdown`, `DropdownEntry`, `pill`, `overflow_menu`, `banner`, `secondary_button`), `page_action_bar`.

**Interfaces — Produces:**
- `Icon::Accessibility` = `'\u{E776}'` (EaseOfAccess); `'\u{E765}'` (KeyboardClassic) if `every_glyph_exists_in_both_icon_fonts` says it is missing (plan call 2). `Icon::ALL: [Icon; 29]`, `icon_ordinal` `Accessibility => 28`.
- **`polish.rs` shared helpers (P10, ruling of the controller):** the private `title_matches`, `segmented_with_reason`, `secondary_line` and `note_line` of `src/ui/region_formats_tab.rs` (about lines 74-112) move into `src/ui/polish.rs` as `pub(crate)` functions, with their bodies unchanged. `region_formats_tab.rs` and the new `accessibility_keys_tab.rs` both use them (the page therefore carries no text size, color or font of its own). The Visual effects and Mouse & keyboard tabs keep their own copies and are not touched.
- **`WinTuneApp` gains `ak_search: String`** (moved here from Task 5, P5). Task 6 removes every `#[cfg_attr(not(test), expect(dead_code, …))]` that Task 5 put on an item the page now calls (and constructs the two `ConfirmAction` variants' callers through Apply and the `…` menu); clippy proves none is left.
- `pub(super) fn show_accessibility_keys_tab(&mut self, ctx)`.
- `pub(super) fn ak_duration_entries(&self) -> Vec<(u32, String)>`: a live value not in `DURATIONS` first as `ak.current` with `ak.value.seconds_short`, then the six `DURATIONS` labelled by `ak_duration`.
- `pub(super) fn ak_control_disabled_reason(&self, id) -> Option<String>`: the scan's read error (`ak_problem(Unreadable)`), else `busy_or_blocked(&self.ak_store_error)`.

Content (spec 5.12):
- **Header:** `page_header` with `ak.subtitle`; right side `ak.preset.shortcuts_off` (hover `ak.preset.shortcuts_off_hover`) → `apply_ak_shortcuts_off`, disabled with the busy or account reason. Then `ak.header_note`, the search box (Ctrl+F, title filter, empty sections hidden, `ak.no_match`).
- **States:** `ak.scanning` until the first scan; when `!account_ok()`, an error `banner` with `ak_problem(account_problem(..))` replaces the sections (`ak.banner.wrong_account` of spec 5.14 is `ak.problem.wrong_account`, plan call 3).
- **Rows** in catalog order per section (`SettingRow::show_with_note`, title `ak_title`, description `ak_description`, note `ak_rule` text when `ak_row_rule` is `Some`, else `ak.note.filter_shortcut_off` on `FilterShortcut` when `ak_filter_note()`; trailing: control, `…` menu, `ak.pill.not_applied` when pending), every control disabled with `ak_control_disabled_reason`:
  - `Toggle` → `toggle_enabled`; `NumLock` → `segmented_with_reason` (from `polish.rs`, P10) over `[(true, ak.value.numlock_on), (false, ak.value.numlock_off)]`, disabled as Region formats' `measurement` row; `Slider` → `kit::slider` with the catalog spec, label `MouseSpeed` raw number, `MouseAcceleration` `ak_seconds` (a live value off a step or out of range is shown as it is until moved, spec 5.2); `Duration` → `dropdown` over `ak_duration_entries`.
  - **`…` menu** only when a snapshot exists, one item `tweaks.restore_original` → `request_restore_accessibility_keys(vec![key])`, disabled while busy (spec 5.8; no "Windows default").
- **Action bar:** `messages::pending(tr, ak_pending_count())` when something is pending (the shared plural-aware text, as in Region formats; no `ak.pending` key, P2), else `ak.up_to_date`; Discard; Apply → `start_ak_apply`, disabled with the first of `ak_blocked_reason`, the account text, busy, `ak.apply_blocked_invalid`, `ak.nothing_to_apply`.

| Key | English | French |
|---|---|---|
| `nav.accessibility_keys` | Accessibility keys | Touches d'accessibilité |
| `ak.subtitle` | Sticky Keys, Filter Keys, Toggle Keys and Mouse Keys, with their shortcuts, each with an undo. | Touches rémanentes, filtres, bascules et souris, avec leurs raccourcis, chacune avec une annulation. |
| `ak.header_note` | Changes apply when you press Apply and are kept when you sign out. | Les changements s'appliquent quand vous cliquez sur Appliquer et sont conservés à la déconnexion. |
| `ak.preset.shortcuts_off` / `ak.preset.shortcuts_off_hover` | Turn off all shortcuts / Only the shortcuts: the features themselves stay as they are. | Désactiver tous les raccourcis / Seulement les raccourcis : les fonctions restent telles quelles. |
| `ak.current` / `ak.pill.not_applied` / `ak.note.filter_shortcut_off` | Current: {0} / Not applied / Filter Keys is on: without this shortcut, turn it off from this page or Settings. | Actuel : {0} / Non appliqué / Les touches filtres sont activées : sans ce raccourci, désactivez-les depuis cette page ou Paramètres. |
| `ak.search` / `ak.scanning` / `ak.no_match` | Search settings / Reading your accessibility settings… / No setting matches your search. | Rechercher un réglage / Lecture de vos paramètres d'accessibilité… / Aucun paramètre ne correspond à votre recherche. |
| `ak.up_to_date` / `ak.nothing_to_apply` | All changes applied / Nothing to apply | Tous les changements sont appliqués / Rien à appliquer |

- [ ] **Step 1: Write the failing tests** (`accessibility_keys_tab.rs`, seeded through `TempIcons`):
  - `the_page_draws_five_sections_in_catalog_order`: five section titles with increasing `y`.
  - `a_locked_block_disables_its_rows`: `fail_get(MouseKeys)`, rescan → the Mouse Keys toggle's hover text contains "5"; clicking it changes nothing.
  - `the_wrong_account_shows_a_banner`: both names in the banner, no section title.
  - `the_preset_button_only_fills_pending_values`: click "Turn off all shortcuts" → `ak_pending_count() == 4` with the seed, `fake.sets()` empty.
  - `a_live_notification_time_off_the_list_is_the_current_entry` (spec 7.1): `put(Duration(10))`, rescan → `ak_duration_entries()[0].1 == "Current: 10 s"`, then the six entries; nothing pending.
  - `an_off_step_live_value_is_shown_as_it_is` (Review Focus 2): `put(Mouse { max_speed: 85, time_to_max: 3333, .. })`, rescan → "85" and "3.3 s" drawn; nothing pending.
  - `the_more_menu_shows_only_with_a_snapshot`: no `…` on `sticky_sound` without a snapshot; with one, the menu holds only `tweaks.restore_original`.
  - `the_filter_shortcut_note_shows_when_filter_keys_is_on`: `put(Filter { flags: 0x7F, .. })`, rescan, pending `filter_shortcut off` → `ak.note.filter_shortcut_off` drawn.
  - `apply_with_filter_keys_on_opens_the_question`: pending `filter_keys on`, click Apply → `pending_confirm` is `ApplyAccessibilityKeysFilterOn`.
  - `ctrl_f_focuses_the_accessibility_keys_search`, `search_filters_rows_by_title` ("shortcut" → no "Pointer top speed"), `the_page_shows_the_loading_line_until_the_first_scan`, `opening_the_page_requests_a_scan`.
  - `kit/tests.rs`: `icon_ordinal` gains `Accessibility => 28`; `Icon::ALL.len() == 29`; `glyphs_are_private_use_and_unique_except_explorer_folder` and `every_glyph_exists_in_both_icon_fonts` cover the new glyph.
  - `shell.rs`: extend `shell_pages_draw_no_english_only_text_in_french` with the page: preset pending, `fail_get(MouseKeys)`, a `…` menu open, the filter note; then no match, `ak_scan = None`, account `Different` and `Unknown`. Add the new keys and the 18 titles to its `positive` list, with `crate::i18n::messages::pending(tr, 2)` in place of `ak.pending` (P2). Also add `"nav.accessibility_keys"` to the label list of `at_the_minimum_size_no_nav_item_overlaps_settings_and_all_are_reachable` (P22); `french_search_hints_fit_their_box` covers `ak.search`.
  - **Region formats stays green (P10):** the existing Region formats tests (`region_formats_tab.rs`, and the Region formats parts of `shell.rs`) must pass unchanged after the four helpers move; run `cargo test --locked region_formats` before the full run.
- [ ] **Step 2: Run** `cargo test --locked accessibility_keys_tab` and `cargo test --locked kit::` — Expected: FAIL. Paste the output.
- [ ] **Step 3: Implement.** Move the four helpers into `polish.rs` first (P10) and keep the Region formats tests green; fix every non-exhaustive `match` on `ActiveTab` and `Icon`; remove the Task 5 `expect(dead_code)` attributes the page now makes live.
- [ ] **Step 4: Run** `cargo test --locked`, then local CI — Expected: PASS, including `every_tab_renders_without_panicking` over 14 tabs; clean.
- [ ] **Step 5: Commit** — `feat(accessibility-keys): Accessibility keys page with the shortcuts preset and the Filter Keys question`.

### Task 7: History, Home, the Mouse & keyboard action and the screenshots (model: sonnet)

**Files:**
- Modify: `src/ui/originals.rs`, `src/ui/history_panel.rs`, `src/ui/home.rs`, `src/ui/shell.rs` (`open_page(History)` also reloads the ak store; the French test), `src/ui/mouse_keyboard_tab.rs`, `src/ui/screenshots.rs`, `src/ui/jobs.rs` (one test only), both `.resx`

**Interfaces — Consumes:** Task 5 (`ak_store`, `ak_store_error`, `ak_slot_name`, `request_restore_accessibility_keys`, `messages::ak_value`, `start_ak_apply`, `set_ak_wanted`, `run_until_ak_scanned`); Task 6 (`ActiveTab::AccessibilityKeys`, `Icon::Accessibility`).

**Interfaces — Produces:**
- **Saved originals:** `OriginalsModule::AccessibilityKeys` after `RegionFormats` (title `history.module.accessibility_keys`); one row per `ak_store.own_backups(user)`: title `ak_slot_name(key)`, description `ak.original_desc` with `ak_value(tr, AkId::from_key(key), &value)` and the timestamp. `RestoreRequest::AccessibilityKeys(Vec<String>)` → `request_restore_accessibility_keys`; "Restore all" passes every listed key; unknown keys listed raw with Restore enabled; an unreadable store shows `originals.unreadable`.
- **History filter:** `HistoryFilter::AccessibilityKeys` matches `"Accessibility keys"`; chip `history.module.accessibility_keys` after Region formats (`labels[10]`).
- **Home tile:** `ModuleSummary { page: ActiveTab::AccessibilityKeys, icon: Icon::Accessibility, status: home.accessibility_keys_status(_one) with own_backups(user).len(), drift: 0 }` after the Region formats tile.
- **Mouse & keyboard (spec 5.12):** the Filter Keys `kit::banner` passes `Some(&tr.t("mk.open_accessibility_keys"))` as its action; a click calls `open_page(ActiveTab::AccessibilityKeys)` after the section closure. `mk.filter_keys` loses its "Settings > Accessibility > Keyboard" sentence.
- **Screenshots (spec 7.3, ruling R8):** `Extra::FilterKeysConfirm` and the shot `(AccessibilityKeys, "en-light-filter-keys-confirm", light, "en", WINDOW_SIZE)` after the custom-row shot: `set_ak_wanted(FilterKeys, Flag(true))`, `start_ak_apply(ctx)`, note when no confirmation opened; `Driver::setup` also does `app.ak_pending.remove(&AkId::FilterKeys)` (the confirmation is already cleared there); `busy()` adds `app.ak_scan_needed || app.ak_scan_job.is_some()`; `seed()` applies `sticky_shortcut Flag(false)` after the Region formats apply (a snapshot and a History row); `add_pending_changes` adds `set_ak_wanted(AkId::ToggleShortcut, AkValue::Flag(false))`.

| Key | English | French |
|---|---|---|
| `ak.original_desc` | Original: {0}, saved on {1} | Valeur d'origine : {0}, enregistrée le {1} |
| `home.accessibility_keys_status` / `_one` | {0} accessibility settings changed by WinTune / {0} accessibility setting changed by WinTune | {0} paramètres d'accessibilité modifiés par WinTune / {0} paramètre d'accessibilité modifié par WinTune |
| `mk.open_accessibility_keys` | Open Accessibility keys | Ouvrir Touches d'accessibilité |
| `mk.filter_keys` (changed) | Filter Keys is on, so Windows may use its own repeat settings. | Les touches filtres sont activées : Windows peut utiliser ses propres réglages de répétition. |

- [ ] **Step 1: Write the failing tests:**
  - `originals.rs`: `an_accessibility_original_is_listed_with_its_value_and_restored`: apply `mouse_acceleration 1000` → a row "Time to reach top speed" whose description contains "Original: 3.0 s"; Restore, confirm, `run_until_idle` → fake `time_to_max 3000`, the group is gone. `the_numlock_original_reads_num_lock_off`, `an_unknown_accessibility_setting_is_listed_by_its_raw_key` (`sticky`), `an_unreadable_accessibility_store_shows_a_banner`.
  - `history_panel.rs`: `the_accessibility_keys_filter_shows_only_its_operations`.
  - `home.rs`: `the_accessibility_keys_tile_counts_snapshots`: two snapshots → "2 accessibility settings changed by WinTune"; forget one → the `_one` text; clicking the tile opens `ActiveTab::AccessibilityKeys`; the tile follows Region formats'.
  - `mouse_keyboard_tab.rs`: `the_filter_keys_note_opens_accessibility_keys`: `fake_input().set_filter_keys(true)`, rescan, click the banner's action → `active_tab == AccessibilityKeys` and `ak_scan_needed`. The existing `the_filter_keys_note_shows_only_when_on` stays green.
  - `jobs.rs`: `an_accessibility_keys_job_rescans_mouse_keyboard` (Review Focus 5): MK scanned with Filter Keys off; AK apply `filter_keys on` confirmed while `fake_input().set_filter_keys(true)`; `run_until_idle` → `mk_scan_needed || mk_scan_job.is_some()`; `run_until_mk_scanned` → the Mouse & keyboard page draws `mk.filter_keys`. Its doc comment says it is a regression pin: `poll_job` already calls `request_mk_scan()` after every job (`jobs.rs`), so AK code cannot make it fail; it guards the finish block against a later change (R8), so a reviewer does not flag it as vacuous (P20).
  - `shell.rs`: the French test shows an Accessibility keys original, its operation and the Home tile.
  - `screenshots.rs` (a plain `#[test]` at file level next to `capture_every_page`, not ignored): `the_scenarios_include_the_filter_keys_confirm` (P19: `scenarios()` has four shots with `page == AccessibilityKeys && extra == Extra::Plain`, and, asserted separately, exactly one shot whose file name ends `-accessibility-keys-en-light-filter-keys-confirm.png`; a plain `accessibility-keys-*` prefix count would give five).
- [ ] **Step 2: Run** `cargo test --locked ui::` — Expected: the new tests FAIL. Paste the output.
- [ ] **Step 3: Implement.** Remove every Task 5 `expect(dead_code)` still left on an item Task 7 now calls (`ak_original`, `ak_slot_name`, `request_restore_accessibility_keys`, …; clippy lists any that remain).
- [ ] **Step 4: Run** `cargo test --locked`, then local CI — Expected: PASS, clean. Do not run `capture_every_page` (controller only).
- [ ] **Step 5: Commit** — `feat(accessibility-keys): Saved originals, History filter, Home tile, the Mouse & keyboard action and screenshots`.

### Task 8: Registry reference, drift test, README and ARCHITECTURE (model: sonnet)

**Files:**
- Modify: `src/accessibility_keys/mod.rs` (drift tests), `docs/registry-reference.md`, `README.md`, `ARCHITECTURE.md`

**Interfaces — Consumes:** Task 2 (`AkId::ALL`, `bit()`, `Block::set_action()`), Task 3 (`ACCESSIBILITY_KEYS`).

- [ ] **Step 1: Write the failing drift tests** in `src/accessibility_keys/mod.rs`, shaped like Region formats' (`src/region_formats/mod.rs`): `ak_section(doc)` slices `## Accessibility keys` up to the next `## ` (CRLF aware); `the_registry_reference_names_every_accessibility_setting` asserts the section contains `` `{key}` `` for every `AkId::ALL`, `0x{:04X}` of every `Block::set_action()`, `0x{:08X}` of every `bit()`, `` `HKCU\{key}` `` for every key of `ACCESSIBILITY_KEYS` (P18, replacing a single literal `HKCU\Control Panel\Accessibility`), `` `accessibility-keys-backups.json` ``, `` `SystemParametersInfoW` ``, `` `SPIF_UPDATEINIFILE` `` and `Pre-merge checklist (Accessibility keys)`; `the_drift_check_reads_only_the_accessibility_keys_section` (an id removed from the section is found missing even when a `## Region formats` section before it names it); `the_section_slice_is_crlf_aware`. Run `cargo test --locked the_registry_reference_names_every_accessibility_setting` — Expected: FAIL. Paste the output.
- [ ] **Step 2: `docs/registry-reference.md`:** a `## Accessibility keys` section after `## Region formats`, before `## Sources`, per spec 7.2: what WinTune reads (the four structure GETs with `uiParam` = size, the two value GETs, `SPI_GETUIEFFECTS` on the failure path, the `.reg` read of the six keys), what it writes (only `SystemParametersInfoW` with `SPIF_UPDATEINIFILE | SPIF_SENDCHANGE`, never the registry), the spec 5.1 table with every bit's hex and every action, the ignore masks and preserved bits of 5.4, that Learn documents no defaults, the store file, the `.reg` net and its import warning, an Evidence table (claim, DOCUMENTED / OBSERVED / FOLKLORE, Learn page) with the four Conflicts, the non-goals, and `#### Pre-merge checklist (Accessibility keys)` with spec 7.4 items 1-13 as checkboxes, each with "Result: ______" (item 7 as extended by ruling R1). In `## Mouse & keyboard`, "Read only: WinTune never writes Filter Keys" becomes "Accessibility keys owns Filter Keys". In `## Visual effects`, the menu-underlines part of the "left out" sentence becomes "menu underlines (`SPI_[GS]ETMENUUNDERLINES`, owned by Accessibility keys as `keyboard_cues`; this page links there)" (ruling R7).
- [ ] **Step 3: Run** `cargo test --locked drift` and `cargo test --locked registry_reference` — Expected: PASS for the new tests and for the Mouse & keyboard, Visual effects and Region formats drift tests.
- [ ] **Step 4: README and ARCHITECTURE.**
  - **README:** "It has ten modules"; the feature bullet; a `## Accessibility keys` section (five sections, the shortcuts preset, the Filter Keys question, Restore original, the account banner, why the `.reg` is not for importing); Saved originals "Accessibility keys" in Safety and undo; `accessibility-keys-backups.json` in Data files; `accessibility_keys` in Code layout.
  - **ARCHITECTURE:** the store table row (`accessibility-keys-backups.json`, per user then id, `{ timestamp, value: { kind, data } }`, through `sysparams::SnapshotStore<AkValue>`); `sysparams` in Layers names `spi_get_sized` / `spi_set_sized` and `SpiStruct`; a `## Accessibility keys engine` section (catalog and blocks, the read-modify-write and its masks, `AccessKeysApi` and the fake, scan, the apply order with the fresh GET, forget and the refused-SET rule, `HeldByUiEffects`, restore per id).
- [ ] **Step 5: Run** the four local-CI commands — Expected: all clean, every drift test passing.
- [ ] **Step 6: Commit** — `docs(accessibility-keys): registry reference, drift test, README and architecture`.

## Plan calls

Each gives the decision, then what it costs if it is wrong.

1. **Nav position after Region formats.** The Customize group lists modules in shipped order (spec 9, OBSERVED `shell.rs`); the Home tile, History chip and Saved originals group follow the same order. If wrong: one line moved.
2. **Nav glyph `E776` (EaseOfAccess), fallback `E765` (KeyboardClassic).** The glyph tests decide. If wrong: cosmetic.
3. **`ak.restore_original` is the shared `tweaks.restore_original`, and `ak.banner.wrong_account` is `ak.problem.wrong_account`** (spec 5.14 lets keys be renamed), as Region formats did. If wrong: two keys more.
4. **The page task (6) owns `ActiveTab`, the nav and the icon**, not the wiring task (7): the page cannot be drawn or tested without them. History, Home, the Mouse & keyboard action and the screenshots stay in Task 7. If wrong: none.
5. **`AkFailure` is per block for `SetFailed`, `Unreadable`, `Unverified`** (one SET and one readback per structure) and per row for `Mismatch`. If wrong: a message names a section instead of a row.
6. **`OtherBitsChanged` carries `OtherChanges { bits, fields, rows }`**, so the report can name untouched rows with before and after (spec 5.4). If wrong: none.
7. **The decimal separator is the resx key `ak.decimal_point`** (ruling R9), so the language decides it without code per language. If wrong: one key.
8. **Unknown Filter Keys shortcut state uses the "shortcut off" line**: it never promises a shortcut that may be off. If wrong: one line of text.
9. **Task 1's helpers carry temporary `#[expect(dead_code)]`** until Task 3 uses them (the re-export is added by Task 3, P4); Task 5's state API carries `#[cfg_attr(not(test), expect(dead_code))]` until Tasks 6-7 use it (P5); clippy forces every removal. If wrong: none.
10. **The fake's `alter_on_set` / `alter_after_get` closures** stand for spec 5.11's switches (mismatch, flip a preserved bit or field, set an ignored state bit, a hot key between read and write). If wrong: none.

## Not in this PR

- Spec 2 non-goals: Filter Keys timings, High contrast, SoundSentry, AccessTimeout, ShowSounds, Narrator, Magnifier, caret width and focus border, ClickLock and Sonar, the `*_CONFIRMHOTKEY`, `*_INDICATOR` and `*_HOTKEYSOUND` bits, `iCtrlSpeed`.
- A `WM_SETTINGCHANGE` listener, a Home drift count, "Windows default" menu items (spec calls), the Visual effects-style guard on the `keyboard_cues` snapshot (ruling R1, only if checklist item 7 shows it is needed).

# Region formats Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A "Region formats" page (French "Formats régionaux") that shows and changes the 22 user overrides of spec 5.1 in four sections (Date, Time, Numbers, Currency), writes each through `SetLocaleInfoW` with a readback, broadcasts `WM_SETTINGCHANGE` "intl" once, and undoes everything from a row or from History, with one snapshot per value that records the locale it was taken under.

**Architecture:** First the shared snapshot store becomes generic (`SnapshotStore<V>`), with Mouse & keyboard and Visual effects untouched behind the `SpiBackupStore` alias. Then two kit pieces (`kit::dropdown` with per-entry states, `kit::text_field` with a hard UTF-16 cap) and the nav icon. Then a new `src/region_formats/`:
- `catalog.rs`: pure. The 22 ids, sections, controls, limits, choice lists, fixed picture lists, the `LCTYPE` table, the change and problem / failure enums.
- `validate.rs`: pure. Every rule of spec 5.3, the quote scan, the two symbol pairs.
- `samples.rs`: pure. The number, currency, grouping, digit and leading-zero samples from Learn's tables, and the quoted symbol text with code points.
- `backend.rs`: the injectable `RegionApi`, the real `NlsRegion`, the test `FakeRegion`, `broadcast_intl`, `open_region_settings`.
- `store.rs`: `region-formats-backups.json` (`SnapshotStore<RegionOriginal>`) and the `.reg` of `Control Panel\International`.
- `engine.rs`: scan, Apply (account → validate → read, partner and locale included → snapshot → store + `.reg` → write in catalog order + read back → forget → broadcast) and Restore.

The UI copies Visual effects (background scan, pending values until Apply, one `RunningJob` variant, a Saved originals group, a Home tile), plus a per-row "custom open" flag (ruling R1), a remembered locale (ruling R2) and a preview cache. `RegionId::key` is the join key between row, pending value, store and History.

**Tech Stack:** Rust 1.88, egui/eframe 0.29.1, winreg 0.52 (read-only `.reg`), windows-sys 0.59 (+ `Win32_Globalization`), serde. No new crate.

**Spec:** `docs/superpowers/specs/2026-11-29-region-formats-design.md` (binding, every **(spec call)** and every ruling R1-R14 of its 9.1 included). Evidence: its section 3. The owner's real-machine checklist: its 7.3 (12 items).

## Global Constraints

- Run cargo from PowerShell, never from the Bash tool (the Bash sandbox makes registry value-name case sticky). After a big refactor, run `cargo clean -p wintune` if a test result looks stale.
- Write files with the Write/Edit tools; Bash heredocs mangle backslashes.
- Tests touch only HKCU\Software\WinTuneTest. No test ever calls a real SetLocaleInfoW, broadcast or ShellExecute. One read-only real GET test is allowed.
- Never launch WinTune.exe (it needs UAC and the terminal is not elevated).
- No new crate. Add only the windows-sys feature "Win32_Globalization".
- No attribution lines in commits.
- Local CI = `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `cargo build --release --locked`.
- Every user-visible string is a literal `tr.t("key")` key in both i18n/strings.resx and i18n/strings.fr.resx.
- From the spec (section 6): Rust 1.88, egui/eframe 0.29.1, windows-sys 0.59 with `Win32_Globalization` added, winreg 0.52 for the read-only `.reg`. No new crate.
- From the spec: never write `HKCU\Control Panel\International` or any other key; every `SetLocaleInfoW` on the job worker thread. The preview calls of 5.2 are the only Windows calls on the UI thread, and they are read-only.
- From the spec: tests use `FakeRegion`; nothing calls a real SET. The `.reg` export reads a sandbox under `HKCU\Software\WinTuneTest\<unique>` and writes to a temp folder.
- From the spec: follow CONTRIBUTING.md "Adding a tweak or a module" (the `regsnap` step is replaced by the API layer, as in the two SPI modules).
- From the spec: README module count (eight to nine) and an ARCHITECTURE.md chapter (catalog, backend, validation, samples, store, scan, apply, restore, the generic store, a store table row).
- **History:** module label `Region formats`; actions `Apply` / `Restore`; store `region-formats-backups.json` in `models::app_data_dir()`; `.reg` `reg-backups\<stamp>-region-formats.reg`. Engine reasons are enums translated in `src/i18n/messages.rs`; `OperationReport` lines written to History stay English.
- **Page:** kit only, no colors, sizes or fonts on the page. Nav "Region formats" in the Customize group, after Visual effects. Pictures, symbols and samples are data and never translated.
- **Commits:** on `feat/region-formats-1`, one per task, in this order (spec 7): the store alone, then the kit, then the module.

## Review Focus

1. **A live value WinTune's own rules refuse** (en-US `short_time` `h:mm tt;H:mm`, a hand-made picture with an unquoted `T`, a 4-character separator from `intl.cpl`). Shown as "Current: …" with its preview, never marked red, never blocking Apply, never written unless the user changes it; Restore writes it back exactly. (Task 6: `a_live_value_the_rules_refuse_never_blocks_apply`; Task 7: `a_live_list_is_the_current_entry_and_is_not_marked`.)
2. **Samples while a pending symbol is half typed** (decimal field emptied, a digit typed, grouping set empty). Every sample built from that symbol uses the live symbol until the pending one passes 5.3, and the four digit-grouping entries stay distinguishable because each label ends with its raw value. (Task 6: `samples_use_the_live_symbol_while_the_pending_one_is_invalid`; Task 7: `grouping_entries_name_their_value_even_with_an_empty_symbol`.)
3. **The regional format changed in Settings after the last scan, then Apply before the next one.** The snapshots record the locale the engine reads at Apply time, not the scan's. (Task 5: `snapshots_take_the_locale_read_at_apply_time`.)
4. **Preview calls on the UI thread while typing.** Each (kind, picture) calls Windows once until the next scan, a failed call included, so a frame never calls Windows for a picture it already formatted. (Task 6: `the_preview_calls_windows_once_per_picture_until_the_next_scan`.)
5. **Discard, or a clean Apply, with a custom field open on an empty or invalid picture.** Every pending choice is dropped, every custom field closes and Apply's "marked in red" reason is gone. (Task 6: `discard_drops_choices_and_closes_custom_fields`, `a_clean_apply_closes_custom_fields`.)

---

## File Structure

- **Modify (Task 1):** `src/sysparams/store.rs`, `src/sysparams/mod.rs`, `src/visual_effects/store.rs` (one new test only).
- **Create (Task 2):** `src/ui/kit/inputs.rs`. **Modify:** `src/ui/kit/mod.rs`, `src/ui/kit/icons.rs`, `src/ui/kit/tests.rs`.
- **Create (Tasks 3-5):** `src/region_formats/{mod,catalog,validate,samples,backend,store,engine}.rs`. **Modify:** `src/lib.rs`, `Cargo.toml`, `src/sysparams/mod.rs`, `src/environment/engine.rs` (the timeout constant only).
- **Create (Tasks 6-7):** `src/ui/region_formats_state.rs`, `src/ui/region_formats_tab.rs`.
- **Modify (Tasks 6-8):** in `src/ui/`: `mod.rs`, `jobs.rs`, `confirm.rs`, `originals.rs`, `history_panel.rs`, `home.rs`, `shell.rs`, `polish.rs`, `test_support.rs`; `src/i18n/messages.rs`, `src/i18n/tests.rs`; both `.resx`; `README.md`, `ARCHITECTURE.md`, `docs/registry-reference.md`.

---

### Task 1: `SnapshotStore<V>` (Mouse & keyboard and Visual effects unchanged)

**Files:**
- Modify: `src/sysparams/store.rs`, `src/sysparams/mod.rs`
- Test: `src/visual_effects/store.rs` (new byte pin), `src/sysparams/store.rs`

**Interfaces — Produces (`crate::sysparams`):**
- `#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)] pub struct Snapshot<V> { pub timestamp: String, pub value: V, #[serde(default, skip_serializing_if = "Option::is_none")] pub companion_of: Option<String> }` (today's `SpiBackup`, field order unchanged).
- `#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)] pub struct SnapshotStore<V> { pub users: BTreeMap<String, BTreeMap<String, Snapshot<V>>> }` with a hand-written `impl<V> Default` (a derive would demand `V: Default`, which `SettingValue` is not).
- `impl<V> SnapshotStore<V>`: today's `backups_of`, `has_backup`, `original(..) -> Option<&V>`, `record_first(.., value: V)`, `record_companion(.., value: V, master: &str)`, `companion_of`, `clear_companion`, `companions_of`, `own_backups(..) -> Vec<(&String, &Snapshot<V>)>`, `forget`. No bound beyond what each method needs (spec 5.9 lets the builder drop bounds).
- `pub type SpiBackup = Snapshot<SettingValue>; pub type SpiBackupStore = SnapshotStore<SettingValue>;` and `pub use store::{export_values, Snapshot, SnapshotStore, SpiBackup, SpiBackupStore};`.

- [ ] **Step 1: Pin the Visual effects file first.** In `visual_effects/store.rs` add `the_store_file_bytes_do_not_change`, shaped like Mouse & keyboard's: `record_first("U", "caret_width", "x", Number(2))`, `record_companion("U", "cursor_shadow", "x", Flag(false), "ui_effects")`, `save_ve_store` to `store_path(&f)`, then `fs::read_to_string` equals the literal pretty JSON line by line (two-space indent, `cursor_shadow` first with `"companion_of": "ui_effects"` as its last field, `caret_width` without `companion_of`).
- [ ] **Step 2: Run** `cargo test --locked store_file_bytes` — Expected: PASS for both modules (it pins today's files).
- [ ] **Step 3: Write the failing test** in `sysparams/store.rs`: `a_snapshot_store_holds_any_value_type`: `SnapshotStore::<String>::default()`, `record_first("U", "a", "x", "v".to_string())` serializes to `{"users":{"U":{"a":{"timestamp":"x","value":"v"}}}}` and parses back equal; `original("U", "a") == Some(&"v".to_string())`; `forget("U", "a")` leaves `users` empty.
- [ ] **Step 4: Run** `cargo test --locked sysparams` — Expected: FAIL (`SnapshotStore` missing).
- [ ] **Step 5: Implement** the rename and the aliases. Nothing outside `src/sysparams/` changes; no existing test changes.
- [ ] **Step 6: Run** `cargo test --locked` — Expected: PASS, both `the_store_file_bytes_do_not_change` tests included. `git diff --stat` lists only `src/sysparams/store.rs`, `src/sysparams/mod.rs` and the new test in `src/visual_effects/store.rs`.
- [ ] **Step 7: Commit** — `refactor(sysparams): make the snapshot store generic over its value`.

### Task 2: `kit::dropdown`, `kit::text_field` and the region icon

**Files:**
- Create: `src/ui/kit/inputs.rs`
- Modify: `src/ui/kit/mod.rs` (re-exports), `src/ui/kit/icons.rs`, `src/ui/kit/tests.rs`

**Interfaces — Produces (`crate::ui::kit`):**
- `pub struct DropdownEntry<'a> { pub label: &'a str, pub enabled: bool, pub disabled_hint: Option<&'a str> }` (ruling R4).
- `pub fn dropdown(ui: &mut Ui, id_salt: &str, selected: &mut usize, entries: &[DropdownEntry<'_>], disabled_reason: Option<&str>) -> Response`: wraps `egui::ComboBox::from_id_salt(id_salt)` showing `entries[*selected].label`; a disabled entry is drawn with `text_disabled`, shows its hint on hover and cannot be picked; `changed()` only when the user picked another enabled entry. With `disabled_reason`, the whole control is greyed out, ignores input and shows the reason on hover. `pub const DROPDOWN_WIDTH: f32 = 280.0;`
- `pub fn text_field(ui: &mut Ui, text: &mut String, max_units: usize, error: bool, disabled_reason: Option<&str>) -> Response`: a single-line `TextEdit` of `FIELD_WIDTH` (`pub const FIELD_WIDTH: f32 = 200.0;`); after the edit, `cap_utf16(text, max_units)` (ruling R11: typing and paste); `error` draws a 1 px `danger` outline over the control rect.
- `pub(crate) fn cap_utf16(text: &mut String, max_units: usize)`: truncates at the last char boundary whose UTF-16 length fits (never inside a surrogate pair).
- `Icon::Region` = `'\u{E774}'` (Globe); `'\u{E787}'` (Calendar) if `every_glyph_exists_in_both_icon_fonts` says it is missing. `Icon::ALL: [Icon; 25]`.

- [ ] **Step 1: Write the failing tests** in `kit/tests.rs`:
  - `cap_utf16_cuts_at_a_character_boundary`: `"abcd"` at 3 → `"abc"`; `"abc"` at 3 unchanged; `"ab😀"` at 3 → `"ab"`; `"ab😀"` at 4 unchanged; `"\u{202F}"` at 1 unchanged; `""` at 0 unchanged.
  - `a_text_field_caps_pasted_text`: headless frames (`test_input::frame_input`), click the field to focus it, then `Event::Paste("abcdef")` with max 3 → `text == "abc"`; `Event::Text("x")` after → still `"abc"`.
  - `a_text_field_in_error_paints_the_danger_outline`: one frame with `error: true` → the output shapes hold a stroke of `palette(Theme::Light).danger`; with `false` → none.
  - `a_dropdown_picks_enabled_entries_only`: entries `["A", "B" (disabled, hint "no"), "C"]`, `selected = 0`; open by click, click "C" → `selected == 2`, `changed()`; reopen, click "B" → `selected == 2`, not changed.
  - `a_disabled_dropdown_ignores_clicks_and_shows_its_reason`: `disabled_reason: Some("busy")` → a click opens nothing, `selected` unchanged, the response's disabled hover text is "busy".
  - Icon tests: `icon_ordinal` gains `Region => 24`; `Icon::ALL.len() == 25`.
- [ ] **Step 2: Run** `cargo test --locked kit::` — Expected: FAIL.
- [ ] **Step 3: Implement** `inputs.rs`, the re-exports and the icon. Kit tokens only. Fix every non-exhaustive `match` on `Icon`.
- [ ] **Step 4: Run** `cargo test --locked` — Expected: PASS, icon font tests included.
- [ ] **Step 5: Commit** — `feat(kit): dropdown with per-entry states, capped text field and the region icon`.

### Task 3: The region formats catalog, validation and samples (pure)

**Files:**
- Create: `src/region_formats/{mod,catalog,validate,samples}.rs`
- Modify: `src/lib.rs` (`pub mod region_formats;`), `Cargo.toml` (`"Win32_Globalization"` in the windows-sys features)

**Interfaces — Consumes:** `crate::sysparams::AccountCheck`.

**Interfaces — Produces (`catalog.rs`):**
- `#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)] pub enum RegionId { ShortDate, LongDate, FirstDayOfWeek, FirstWeekOfYear, LongTime, ShortTime, AmSymbol, PmSymbol, DecimalSymbol, GroupingSymbol, DigitGrouping, DecimalDigits, LeadingZero, NegativeNumberFormat, ListSeparator, Measurement, CurrencySymbol, CurrencyPositiveFormat, CurrencyNegativeFormat, CurrencyDecimalDigits, CurrencyDecimalSymbol, CurrencyGroupingSymbol }`, spec 5.1 order (`Ord` is catalog = write order), with `ALL: [RegionId; 22]`, `key()` (the spec ids), `from_key(&str) -> Option<RegionId>`, `section() -> RfSection`, `control() -> RfControl`, `max_units() -> usize` (pictures 79, AM/PM 14, currency symbol 12, the five separators 3, enumerations 5), `choices() -> &'static [&'static str]` (canonical texts; empty for non-enumerations), `fixed_pictures() -> &'static [&'static str]` (spec 5.2 table, in order; empty for non-pictures), `lctype() -> u32`.
- `pub enum RfSection { Date, Time, Numbers, Currency }`, `ALL: [RfSection; 4]`.
- `#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] pub enum PictureKind { Date, Time }`.
- `pub enum RfControl { Picture(PictureKind), Symbol, Choice, Toggle, Segmented }`: the two dates `Picture(Date)`, the two times `Picture(Time)`, the eight symbols `Symbol`, `leading_zero` `Toggle`, `measurement` `Segmented`, the rest `Choice`.
- `pub(crate) struct RfDescriptor { pub(crate) id: RegionId, pub(crate) lctype: u32 }`, `pub(crate) const RF_DESCRIPTORS: [RfDescriptor; 22]` (the windows-sys constants by name).
- `pub const SYMBOL_PAIRS: [(RegionId, RegionId); 2] = [(DecimalSymbol, GroupingSymbol), (CurrencyDecimalSymbol, CurrencyGroupingSymbol)];`
- `#[derive(Debug, Clone, PartialEq, Eq)] pub struct RfChange { pub id: RegionId, pub value: String }`.
- `RfProblem { Invalid { id: RegionId, rule: RfRule }, UnknownSetting(String), Unreadable { id: RegionId, code: u32 }, LocaleUnknown(u32), WrongAccount { process: String, session: String }, AccountUnknown(String), NotSaved(String), NoOriginal(String) }`; `RfFailure { SetFailed { id: RegionId, code: u32 }, Unverified { id: RegionId, code: u32 }, Mismatch { id: RegionId, wanted: String, read: String }, StoreNotSaved(String) }`; `RfIssue { Problem(RfProblem), Failure(RfFailure) }` (all `Debug, Clone, PartialEq, Eq`).
- `pub fn account_problem(check: &AccountCheck) -> Option<RfProblem>`.

**Interfaces — Produces (`validate.rs`):**
- `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum RfRule { TooLong { max: usize }, Nul, Control, Empty, Digit, NotInRange, SameSymbols, UnbalancedQuote, Letter(char), NoDatePart, NoHour, Semicolon }`.
- `pub fn utf16_len(s: &str) -> usize`.
- `pub fn check_value(id: RegionId, value: &str) -> Option<RfRule>`: in this order: `Nul`, `Control`, `TooLong`, then per control: enumerations `NotInRange` unless `value` is one of `choices()`; symbols `Empty` (decimal, currency decimal, list, currency symbol) and `Digit` (the five separators); pictures `Empty`, the quote scan (`UnbalancedQuote`), unquoted ASCII letters outside `dMyg` / `hHmst` → `Letter(c)` (first one), then `NoDatePart` / `NoHour`, then `Semicolon` for `short_time`.
- `pub fn check_pair(first: &str, second: &str) -> Option<RfRule>`: `SameSymbols` when equal.
- `pub fn check_restore(value: &str) -> Option<RfRule>`: `Nul` only (ruling R7).
- `pub(crate) fn unquoted_letters(picture: &str) -> Result<String, RfRule>`: the quote scan of spec 5.3 ("The quote rule"), returning the unquoted ASCII letters in order.

**Interfaces — Produces (`samples.rs`):** the sample number is 1.1 (spec 5.2), the sign ASCII `-`, the space U+0020.
- `pub fn negative_number_sample(mode: &str, decimal: &str) -> Option<String>`; `pub fn currency_positive_sample(mode: &str, decimal: &str, symbol: &str) -> Option<String>`; `pub fn currency_negative_sample(mode: &str, decimal: &str, symbol: &str) -> Option<String>` (`None` outside the table).
- `pub fn grouping_sample(grouping: &str, symbol: &str) -> Option<String>` (123456789; `None` outside the four values).
- `pub fn digits_sample(digits: &str, decimal: &str) -> Option<String>`; `pub fn leading_zero_sample(on: bool, decimal: &str) -> String`.
- `pub fn symbol_text(value: &str) -> Option<String>`: `None` when empty; else `"<value>"` in quotes, followed by ` (U+XXXX U+YYYY …)` for every code point when any char is `is_whitespace` or in `FORMAT_CHARS` (ruling R12).
- `const FORMAT_CHARS: &[(u32, u32)]`: the Unicode Cf ranges (U+00AD, U+0600-0605, U+061C, U+06DD, U+070F, U+0890-0891, U+08E2, U+180E, U+200B-200F, U+202A-202E, U+2060-2064, U+2066-206F, U+FEFF, U+FFF9-FFFB, U+110BD, U+110CD, U+13430-1343F, U+1BCA0-1BCA3, U+1D173-1D17A, U+E0001, U+E0020-E007F).

- [ ] **Step 1: Write the failing tests.** `catalog.rs`:
  - `ids_are_the_spec_table_in_order`: `ALL.map(key)` is the 22 spec ids in order; `from_key` round-trips; `from_key("sdate") == None`; sections `[Date ×4, Time ×4, Numbers ×8, Currency ×6]`.
  - `each_lctype_is_its_windows_sys_constant`: `RF_DESCRIPTORS.map(|d| d.id) == RegionId::ALL`; each `lctype()` equals its `windows_sys::Win32::Globalization::LOCALE_*` constant, and the hex column of spec 5.1 (`0x001F, 0x0020, 0x100C, 0x100D, 0x1003, 0x0079, 0x0028, 0x0029, 0x000E, 0x000F, 0x0010, 0x0011, 0x0012, 0x1010, 0x000C, 0x000D, 0x0014, 0x001B, 0x001C, 0x0019, 0x0016, 0x0017`).
  - `limits_controls_and_choices_follow_spec_5_1`: the `max_units` above; `FirstDayOfWeek.choices() == ["0".."6"]`, `FirstWeekOfYear` `["0","1","2"]`, `DigitGrouping` `["3;0","3;2;0","3","3;2"]`, both digit counts `"0".."9"`, `NegativeNumberFormat` `"0".."4"`, `CurrencyPositiveFormat` `"0".."3"`, `CurrencyNegativeFormat` `"0".."15"`, `LeadingZero` and `Measurement` `["0","1"]`; controls as listed.
  - `fixed_pictures_follow_spec_5_2`: the four lists verbatim, `ShortDate` first entry `"yyyy-MM-dd"`.
  - `account_problem_maps_both_cases`: `Different` → `WrongAccount`, `Unknown("x")` → `AccountUnknown("x")`, `Same` → `None`.
  
  `validate.rs`:
  - `lengths_are_counted_in_utf16_units`: decimal `",,,"` → `None`, `",,,,"` → `TooLong { max: 3 }`; a 79-unit `short_date` (`"d '"` + 75 `x` + `"'"`) → `None`, 80 → `TooLong { max: 79 }`; currency symbol `"€"×10 + "😀"` (12 units) → `None`, `"€"×11 + "😀"` → `TooLong { max: 12 }`.
  - `u202f_is_a_separator_and_controls_and_nul_are_not`: `GroupingSymbol "\u{202F}"` → `None`; `"\t"` → `Control`; `"a\0"` → `Nul`.
  - `separators_refuse_digits_and_some_refuse_empty`: `DecimalSymbol "1"` → `Digit`; `""` → `Empty` for decimal, currency decimal, list separator, currency symbol; `None` for grouping, currency grouping, AM, PM.
  - `enumerations_take_canonical_text_only`: `FirstDayOfWeek` `"07"`, `" 1"`, `"+1"`, `"7"` → `NotInRange`; `CurrencyNegativeFormat "16"` → `NotInRange`, `"15"` → `None`; `DigitGrouping "3;1"` → `NotInRange`.
  - `the_quote_scan_accepts_learns_examples`: `unquoted_letters("'abc''bar'") == Ok("")`, `("MMMM ''''yy") == Ok("MMMMyy")`, `("dddd, dd' de 'MMMM' de 'yyyy") == Ok("ddddddMMMMyyyy")`, `("dd 'x") == Err(UnbalancedQuote)`.
  - `pictures_follow_spec_5_3`: `ShortDate "yyyy-MM-ddT"` → `Letter('T')`, `"yyyy-MM-dd'T'"` → `None`, `"g"` → `NoDatePart`, `""` → `Empty`; `LongTime "mm:ss"` → `NoHour`, `"HH:mm d"` → `Letter('d')`; `ShortTime "HH:mm;H:mm"` → `Semicolon`; every `fixed_pictures()` entry of the four ids → `None`.
  - `pairs_and_restore`: `check_pair(",", ",") == Some(SameSymbols)`, `check_pair(",", ".") == None`; `check_restore("h:mm tt;H:mm") == None`, `check_restore("a\0") == Some(Nul)`.
  
  `samples.rs`:
  - `with_learns_symbols_every_sample_is_learns_example`: with `"."` and `"$"`, `negative_number_sample` 0..4 == `["(1.1)", "-1.1", "- 1.1", "1.1-", "1.1 -"]`, `currency_positive_sample` 0..3 == `["$1.1", "1.1$", "$ 1.1", "1.1 $"]`, `currency_negative_sample` 0..15 == the "Learn's example" column of spec 5.2; `"16"` → `None`.
  - `fr_fr_samples_follow_spec_5_2`: with `","` and `"€"`, the three "Sample, fr-FR" columns.
  - `grouping_samples`: with `","`: `3;0` `"123,456,789"`, `3;2;0` `"12,34,56,789"`, `3` `"123456,789"`, `3;2` `"1234,56,789"`; with `""` all four `"123456789"`.
  - `digit_and_leading_zero_samples`: `digits_sample("0", ",") == Some("1")`, `("2", ",") == Some("1,00")`, `("9", ".") == Some("1.000000000")`; `leading_zero_sample(true, ",") == "0,7"`, `(false, ",") == ",7"`.
  - `symbol_text_lists_code_points_for_invisible_characters`: `","` → `"\",\""`; `" "` → `"\" \" (U+0020)"`; `"\u{202F}"` → `"\"\u{202F}\" (U+202F)"`; `"\u{00A0}"` likewise `(U+00A0)`; `"\u{200B}"` → `(U+200B)`; `".\u{202F}"` → `"\".\u{202F}\" (U+002E U+202F)"`; `""` → `None`.
- [ ] **Step 2: Run** `cargo test --locked region_formats::` — Expected: FAIL.
- [ ] **Step 3: Implement** the three files, `mod.rs` (`//!` docs with the rule "WinTune never writes `HKCU\Control Panel\International`; only `SetLocaleInfoW` changes these values"; `pub use` of each), the `lib.rs` line and the Cargo feature.
- [ ] **Step 4: Run** `cargo test --locked region_formats::` — Expected: PASS.
- [ ] **Step 5: Commit** — `feat(region-formats): catalog, validation and samples`.

### Task 4: The NLS backend, the fake, the store and the `.reg` net

**Files:**
- Create: `src/region_formats/backend.rs`, `src/region_formats/store.rs`
- Modify: `src/region_formats/mod.rs`, `src/sysparams/mod.rs`, `src/environment/engine.rs` (literal `5000` → the constant)

**Interfaces — Consumes:** Task 1 (`SnapshotStore`, `export_values`, `ApiError`, `last_error`, `sysparams::test_support::Fixture`), Task 3 (`RegionId`, `RF_DESCRIPTORS`, `PictureKind`).

**Interfaces — Produces (`crate::sysparams`):** `pub(crate) const SETTINGCHANGE_TIMEOUT_MS: u32 = 5000;` (ruling R14), used by `broadcast_environment` and `broadcast_intl`.

**Interfaces — Produces (`backend.rs`):**
- `pub trait RegionApi: Send + Sync` exactly as spec 5.4 (`get`, `get_default`, `set`, `locale_name`, `display_name`, `format_date`, `format_time`).
- `pub(crate) const SAMPLE_INSTANT: SYSTEMTIME` = 2026-03-09 (day of week 1) 14:05:09.000; `pub(crate) const LOCALE_NAME_MAX_LENGTH: usize = 85;`; `pub(crate) const ERROR_INVALID_DATA: u32 = 13;`.
- `pub(crate) fn decode(units: &[u16]) -> Result<String, ApiError>`: up to the first NUL; a lone surrogate → `ApiError { code: ERROR_INVALID_DATA }`.
- `pub struct NlsRegion;` per spec 5.4 (size call then fill; `get_default` ORs `LOCALE_NOUSEROVERRIDE`; `set` passes `LOCALE_USER_DEFAULT`; formats with flags 0 and `SAMPLE_INSTANT`). Each `unsafe` has a `// SAFETY:` comment.
- `pub fn broadcast_intl()`: `SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, "intl", SMTO_ABORTIFHUNG, SETTINGCHANGE_TIMEOUT_MS, …)`, result ignored. Never called by tests.
- `pub fn open_region_settings() -> bool`: `ShellExecuteW(NULL, "open", "ms-settings:regionformatting", NULL, NULL, SW_SHOWNORMAL) > 32`. Never called by tests.
- `#[cfg(test)] pub(crate) struct FakeRegion` (state behind a `Mutex`), `new()` seeded with the OBSERVED fr-FR values of spec 3.6 (`short_date "dd/MM/yyyy"`, `long_date "dddd d MMMM yyyy"`, `first_day_of_week "0"`, `first_week_of_year "2"`, `long_time "HH:mm:ss"`, `short_time "HH:mm"`, AM and PM `""`, decimal `","`, grouping `"\u{202F}"`, `digit_grouping "3;0"`, `decimal_digits "2"`, `leading_zero "1"`, `negative_number_format "1"`, list `";"`, `measurement "0"`, currency `"€"`, `"3"`, `"8"`, `"2"`, `","`, `"\u{202F}"`), defaults equal to the values, locale `"fr-FR"`, display `"French (France)"`. Methods: `value(id) -> String`, `put(id, &str)`, `put_default(id, &str)`, `set_locale(&str)`, `fail_get(id)`, `fail_default(id)`, `fail_set(id)`, `fail_readback(id)` (GETs after a SET of `id` fail), `fail_locale(on: bool)`, `fail_display()`, `fail_format(picture: &str)`, `keep(id, &str)` (a SET stores this instead), `calls() -> Vec<RfCall>`, `sets() -> Vec<(RegionId, String)>`, `format_calls() -> usize`. Every failure is `ApiError { code: 5 }`. `format_date` / `format_time` return `"date:<picture>"` / `"time:<picture>"`.
- `#[cfg(test)] #[derive(Debug, Clone, PartialEq, Eq)] pub(crate) enum RfCall { Get(RegionId), GetDefault(RegionId), Set(RegionId, String), LocaleName, DisplayName, FormatDate(String), FormatTime(String) }`.

**Interfaces — Produces (`store.rs`):**
- `#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)] pub struct RegionOriginal { pub value: String, pub locale: String }`; `pub type RfBackupStore = SnapshotStore<RegionOriginal>;`.
- `default_rf_store_path()` (`app_data_dir().join("region-formats-backups.json")`), `load_rf_store(&Path) -> Result<RfBackupStore, LoadError>`, `save_rf_store(&RfBackupStore, &Path) -> Result<(), String>`.
- `pub const INTERNATIONAL_KEY: &str = r"Control Panel\International";`, `export_international(source: &RegTarget, reg_dir: &Path) -> Result<PathBuf, String>` = `export_values(source, &[INTERNATIONAL_KEY], reg_dir, "region-formats")`.
- `#[cfg(test)] pub(crate) mod test_support`: `USER = "TEST\\user"`, `fixture()` (sandbox `Control Panel\International` with `Locale` `"0000040C"`, `LocaleName` `"fr-FR"`, `sShortDate` `"dd/MM/yyyy"`; subkey `International\Geo` with `Nation` `"84"`), `store_path(&Fixture)`, `international(&Fixture) -> RegistryKeySnapshot`.

- [ ] **Step 1: Write the failing tests.** `backend.rs`:
  - `the_sample_instant_is_monday_9_march_2026_at_14_05_09`: every `SYSTEMTIME` field.
  - `utf16_is_decoded_or_is_invalid_data`: `decode(&[0x41, 0]) == Ok("A")`, `decode(&[0x202F, 0]) == Ok("\u{202F}")`, `decode(&[0]) == Ok("")`, `decode(&[0xD800, 0]) == Err(ApiError { code: 13 })`.
  - `the_fake_starts_as_fr_fr_and_logs_every_call`: `value(GroupingSymbol) == "\u{202F}"`, `locale_name() == Ok("fr-FR")`; `format_date("yyyy") == Ok("date:yyyy")`; `keep(ShortDate, "x")` then `set(ShortDate, "y")` → `get == Ok("x")`; `fail_readback(LongDate)` → `set` is `Ok`, then `get` is `Err`; `calls()` lists them in order.
  - `every_real_read_returns_text`: `NlsRegion` `get` and `get_default` of every id are `Ok`; `locale_name()` contains `'-'`; `display_name()` is not empty; `format_date("yyyy-MM-dd") == Ok("2026-03-09")`, `format_time("HH:mm") == Ok("14:05")`. **Never calls `set`**; `#[ignore]` with a comment only if CI's session makes it flaky.
  
  `store.rs`:
  - `the_region_store_has_the_spec_shape`: `record_first("U", "short_date", "x", RegionOriginal { value: "dd/MM/yyyy".into(), locale: "fr-FR".into() })` serializes to `{"users":{"U":{"short_date":{"timestamp":"x","value":{"value":"dd/MM/yyyy","locale":"fr-FR"}}}}}`; save and load round-trip; `default_rf_store_path()` ends with `region-formats-backups.json`.
  - `the_reg_net_exports_the_international_values_only`: the file name ends with `-region-formats.reg`; the text holds `"sShortDate"="dd/MM/yyyy"` and `"LocaleName"="fr-FR"`, neither `Geo` nor `Nation` nor `[-`; `international(&f)` is unchanged.
- [ ] **Step 2: Run** `cargo test --locked region_formats::` — Expected: FAIL.
- [ ] **Step 3: Implement.** Replace the `5000` of `broadcast_environment` by `crate::sysparams::SETTINGCHANGE_TIMEOUT_MS` (no other change in `environment`).
- [ ] **Step 4: Run** `cargo test --locked` — Expected: PASS. `grep -n SETTINGCHANGE_TIMEOUT_MS src` shows the constant and both broadcasts.
- [ ] **Step 5: Commit** — `feat(region-formats): NLS backend, fake, store and .reg net`.

### Task 5: Scan, Apply and Restore

**Files:**
- Create: `src/region_formats/engine.rs`
- Modify: `src/region_formats/mod.rs`

**Interfaces — Consumes:** Tasks 1, 3, 4; `clock::now_local`; `associations::OperationReport`; `backups::RegTarget`.

**Interfaces — Produces (`engine.rs`):**
- `#[derive(Debug, Clone, PartialEq)] pub struct RfScan { pub values: BTreeMap<RegionId, Result<String, ApiError>>, pub defaults: BTreeMap<RegionId, Result<String, ApiError>>, pub account: AccountCheck, pub locale: Result<String, ApiError>, pub display_name: Result<String, ApiError> }` with `live(id) -> Option<&str>`, `default(id) -> Option<&str>`, `read_error(id) -> Option<ApiError>`, `default_error(id) -> Option<ApiError>`, `locale_name() -> Option<&str>`, `account_ok() -> bool`.
- `pub fn scan_region_formats(api: &dyn RegionApi, account: &dyn Fn() -> AccountCheck) -> RfScan`: per id in catalog order `get` then `get_default`; then `locale_name`, `display_name`, the account. Never a SET.
- `pub struct RfOptions<'a> { pub user: String, pub store_path: PathBuf, pub reg_backup_dir: PathBuf, pub reg_source: &'a RegTarget, pub account: &'a dyn Fn() -> AccountCheck, pub notify: &'a dyn Fn(), pub progress: &'a dyn Fn(usize, usize, &str) }`.
- `#[derive(Debug, Default)] pub struct RfReport { pub report: OperationReport, pub issues: Vec<RfIssue> }`, invariant `report.errors[i] == english_issue(&issues[i])`; `succeeded` holds `RegionId::key` strings.
- `pub fn english_issue(issue: &RfIssue) -> String`: `Mismatch` → `{key}: Windows kept "{read}" instead of "{wanted}"`; `Invalid` → `{key}: {rule:?}`; the rest as Visual effects words them.
- `pub fn apply_region_formats(api: &dyn RegionApi, store: &mut RfBackupStore, changes: &[RfChange], opts: &RfOptions) -> RfReport`, spec 5.5 steps 1-8: a later change of an id replaces an earlier one; step 6 calls `opts.progress(i, n, &title)` per id with its English title; step 7 uses, for a refused SET, the step-3 value as the after value (ruling R6); step 8 calls `opts.notify` once when any SET returned `Ok`.
- `pub fn restore_region_formats(api: &dyn RegionApi, store: &mut RfBackupStore, ids: &[String], opts: &RfOptions) -> RfReport`, spec 5.6: account first; then per key in `ids` order: unknown → `UnknownSetting`, no snapshot → `NoOriginal`, `check_restore` fails → `Invalid { id, rule: Nul }`, each skipped while the others are restored (rulings R5, R7); writes in catalog order; no `.reg`; `notify` once if any SET succeeded.

Test setup: `FakeRegion::new()`, `fixture()`, `account = || AccountCheck::Same`, `notify` counting into a `Cell<usize>`.

- [ ] **Step 1: Write the failing tests** in `engine.rs`:
  - `the_scan_reads_values_defaults_locale_and_name`: `fail_get(LongDate)`, `fail_default(ShortTime)`, `fail_locale(true)` → `read_error(LongDate) == Some(ApiError { code: 5 })`, `default_error(ShortTime)` is `Some`, `locale_name() == None`, `display_name == Ok("French (France)")`; `calls()` is `Get`, `GetDefault` per id in catalog order, then `LocaleName`, `DisplayName`; no `Set`.
  - `apply_sets_reads_back_snapshots_value_and_locale_and_broadcasts_once`: `short_date` `"yyyy-MM-dd"` → fake value; `store.original(USER, "short_date") == Some(&RegionOriginal { value: "dd/MM/yyyy", locale: "fr-FR" })`; one `.reg`; notify count 1; `calls() == [Get(ShortDate), LocaleName, Set(ShortDate, "yyyy-MM-dd"), Get(ShortDate)]`.
  - `a_second_apply_keeps_the_first_snapshot`: `"yyyy-MM-dd"` then `"dd.MM.yyyy"` → original still `"dd/MM/yyyy"`.
  - `every_refusal_writes_nothing_and_does_not_broadcast`: one case per line, each from a fresh fake and fixture, each giving exactly the one problem, `sets()` empty, notify 0, and the store file and `.reg` folder as before: `Different { "PC\\Admin", "PC\\Ana" }` → `WrongAccount` with `calls()` empty; `short_date "yyyy-MM-ddT"` → `Invalid { ShortDate, Letter('T') }`; `decimal_symbol "\u{202F}"` alone (live grouping U+202F) → `Invalid { DecimalSymbol, SameSymbols }`; `fail_get(LongDate)` with a `long_date` change → `Unreadable { LongDate, 5 }`; `fail_get(GroupingSymbol)` with a `decimal_symbol "."` change → `Unreadable { GroupingSymbol, 5 }`; `fail_locale(true)` → `LocaleUnknown(5)`; `store_path` a directory → `NotSaved(_)`; `reg_backup_dir` a file → `NotSaved(_)`, the store in memory and on disk equal to before.
  - `failures_are_reported_and_the_next_id_is_still_written`: `fail_set(ShortDate)`, `fail_readback(LongDate)`, `keep(LongTime, "HH:mm:ss")`; changes `short_date "yyyy-MM-dd"`, `long_date "d MMMM yyyy"`, `long_time "H:mm:ss"`, `list_separator ","` → issues `[SetFailed { ShortDate, 5 }, Unverified { LongDate, 5 }, Mismatch { LongTime, wanted: "H:mm:ss", read: "HH:mm:ss" }]`, `succeeded == ["list_separator"]`, notify 1; `report.errors[2]` contains `Windows kept "HH:mm:ss" instead of "H:mm:ss"`.
  - `writes_follow_catalog_order`: changes given as `currency_symbol, list_separator, short_date` → `sets()` ids `[ShortDate, ListSeparator, CurrencySymbol]`.
  - `a_refused_set_forgets_the_snapshot_it_took` (ruling R6): `fail_set(ListSeparator)`, change `","` → `!store.has_backup(USER, "list_separator")`, the store file has no `list_separator`.
  - `a_value_back_at_its_original_is_forgotten`: apply `","`, then `";"` → store empty.
  - `no_broadcast_when_no_set_succeeded`: `fail_set` on the only change → notify 0.
  - `snapshots_take_the_locale_read_at_apply_time` (Review Focus 3): `scan_region_formats`, then `set_locale("en-US")`, apply `short_date` → original `locale == "en-US"`.
  - `swapping_the_decimal_and_grouping_symbols_writes_decimal_first`: `put(DecimalSymbol, ",")`, `put(GroupingSymbol, ".")`; change to `"."` / `","` → no problem, `sets()` ids `[DecimalSymbol, GroupingSymbol]`.
  - `restore_writes_the_stored_value_exactly_including_a_list`: `record_first(USER, "short_time", "x", RegionOriginal { value: "h:mm tt;H:mm", locale: "en-US" })`; restore `["short_time"]` → `Set(ShortTime, "h:mm tt;H:mm")`, store empty, no `.reg`, notify 1.
  - `restore_reports_bad_ids_and_restores_the_rest` (rulings R5, R7): snapshots `short_date` (`"yyyy-MM-dd"`) and `am_symbol` (`"a\0"`); restore `["sdate", "long_date", "short_date", "am_symbol"]` → issues `[UnknownSetting("sdate"), NoOriginal("long_date"), Invalid { AmSymbol, Nul }]`, `sets() == [(ShortDate, "yyyy-MM-dd")]`, `am_symbol` still stored.
  - `restore_runs_after_the_locale_changed`: snapshot under fr-FR, `set_locale("en-US")`, restore → written, forgotten.
  - `a_restore_mismatch_keeps_the_snapshot`, `restore_as_the_wrong_account_calls_nothing`, `nothing_under_international_is_written` (the sandbox `International` before and after an Apply of five ids and a restore of all is identical).
- [ ] **Step 2: Run** `cargo test --locked region_formats::` — Expected: FAIL.
- [ ] **Step 3: Implement** `engine.rs`.
- [ ] **Step 4: Run** `cargo test --locked region_formats` — Expected: PASS.
- [ ] **Step 5: Commit** — `feat(region-formats): scan, apply and restore with snapshots per locale`.

### Task 6: App wiring: scan job, pending values, custom fields, locale change, presets, jobs, confirmation and messages

**Files:**
- Create: `src/ui/region_formats_state.rs`
- Modify: `src/ui/mod.rs`, `jobs.rs`, `confirm.rs`, `test_support.rs`, `src/i18n/messages.rs`, `src/i18n/tests.rs`, both `.resx`

**Interfaces — Consumes:** Tasks 3-5; the Visual effects state as the model (`reload_ve_store`, `pump_ve_scan`, `spawn_ve_job`, `finish_ve_job`).

**Interfaces — Produces:**
- **`AppEnv` gains** `region: Arc<dyn RegionApi>` (`Arc::new(NlsRegion)`), `rf_store_path: PathBuf` (`default_rf_store_path()`), `notify_intl: Arc<dyn Fn() + Send + Sync>` (`broadcast_intl`), `open_region_settings: Arc<dyn Fn() -> bool + Send + Sync>` (`open_region_settings`). Account and `.reg` source reuse `input_account` and `mk_reg_source`. `ReportKind` gains `AppliedRegionFormats` / `RestoredRegionFormats`.
- **`TempIcons`** gains `region: Arc<FakeRegion>`, `intl_broadcasts: Arc<AtomicUsize>`, `settings_opens: Arc<AtomicUsize>`, `settings_open_result: Arc<AtomicBool>` (true by default), `fake_region()`, `intl_broadcasts() -> usize`, `settings_opens() -> usize`, `set_settings_open_result(bool)`, `dir/region-formats-backups.json`, and `run_until_rf_scanned(app, ctx)`.
- **`WinTuneApp` fields:** `rf_store: RfBackupStore`, `rf_store_error: Option<LoadError>`, `rf_scan: Option<RfScan>`, `rf_scan_job: Option<BackgroundJob<RfScan>>`, `rf_scan_needed: bool`, `rf_pending: BTreeMap<RegionId, String>`, `rf_custom_open: BTreeSet<RegionId>`, `rf_last_locale: Option<String>`, `rf_previews: HashMap<(PictureKind, String), Result<String, ApiError>>`, `rf_search: String`. `new()` calls `reload_rf_store()` and `request_rf_scan()`; `ui()` calls `pump_rf_scan(ctx)` after `pump_ve_scan`.
- **`region_formats_state.rs`:**
  - `reload_rf_store`, `request_rf_scan`, `pump_rf_scan(ctx)` like Visual effects' (never while busy; panic → `rf.scan_failed`). A finished scan: clears `rf_previews`; if its `locale_name()` is `Some(new)` and `rf_last_locale` is `Some(old)` with `old != new`, clears `rf_pending` and `rf_custom_open` and notifies `ToastKind::Info` `rf.locale_changed` (ruling R2); a `Some` locale replaces `rf_last_locale`, a failed one leaves it; then drops pending values that are unreadable or equal to the live one.
  - `rf_display(id) -> Option<String>` (pending, else live); `rf_original(id) -> Option<&RegionOriginal>`.
  - `set_rf_wanted(&mut self, id, v: String)`: removes the entry when `v` equals live, else inserts; for a picture whose new pending value is in no fixed entry, live or default, inserts `id` into `rf_custom_open`. Never removes from `rf_custom_open` (ruling R1).
  - `choose_rf_entry(&mut self, id, v: String)`: `set_rf_wanted` then removes `id` from `rf_custom_open`; `open_rf_custom(&mut self, id)`: inserts it; `rf_custom_is_open(id) -> bool`.
  - `rf_row_rule(&self, id) -> Option<RfRule>`: only for a pending id: `check_value`, else, for a pair member, `check_pair` on the resulting values of both sides when both are readable (pending, else live); `None` when the partner is locked (rulings R3, R9). `rf_any_invalid() -> bool`.
  - `rf_sample_symbol(&self, id) -> String`: the pending value when it passes `check_value`, else the live one, else `""` (Review Focus 2).
  - `rf_preview(&mut self, kind: PictureKind, picture: &str) -> Result<String, ApiError>`: through `rf_previews`; a `;` list previews its first pattern (spec 5.2).
  - `rf_default_block(&self, id) -> Option<String>`: the hover reason when the "Windows default" choice is unusable: the default GET's error text, `rf.default_unusable` when it fails `check_value`, `rf.default_shown` when it equals `rf_display`.
  - `pub(super) enum RfPreset { Iso, Defaults }`, `apply_rf_preset(&mut self, p)`: through `set_rf_wanted`, locked rows never filled. `Iso`: the five values of spec 5.7. `Defaults`: every readable row to its default when `check_value` passes; when `skipped > 0` notifies `rf.preset.skipped` with the count of readable rows whose default is unreadable or fails `check_value` (ruling R10).
  - `rf_changes() -> Vec<RfChange>` (empty before the first scan or when `!account_ok()`; pending, readable, differing, catalog order), `rf_pending_count()`, `discard_rf_changes()` (clears `rf_pending` and `rf_custom_open`), `rf_slot_name(key) -> String` (`rf_title`, else the raw key).
- **`jobs.rs`:** `RfOutcome { report: RfReport, store: RfBackupStore, restored: bool }`; `RunningJob::RegionFormats { job, restore }` in every arm (`job.apply_region_formats` / `job.restore_region_formats`, `job.name.*`, history `("Region formats", "Apply" | "Restore")`); `rf_blocked_reason()`; `start_rf_apply(ctx)` (busy → blocked → invalid (`rf.apply_blocked_invalid`) → no changes → spawn; no confirmation); `start_rf_restore(ctx, ids: Vec<String>)`; `spawn_rf_job` passes `notify: &*env.notify_intl`; `finish_rf_job` (a clean apply clears `rf_pending` and `rf_custom_open`; a restore drops the pending value of each succeeded key; toast with `rf_issue` translations; History gets the English report); `poll_job` ends with `request_rf_scan()`, its panic branch calls `reload_rf_store()`.
- **`confirm.rs`:** `ConfirmAction::RestoreRegionFormats(Vec<String>)`; `request_restore_region_formats(ids)`: empty → nothing; title `rf.restore_title`; message `rf.restore_message` with `named_list(.., rf_slot_name, "rf.restore_many")`, then, when the scan's locale is known, one `"\n\n"` + `rf.confirm.other_locale` line per distinct snapshot locale that differs from it, in sorted order (spec 5.8); `resolve_confirm` → `start_rf_restore`.
- **`messages.rs`:** `rf_title(tr, RegionId)`, `rf_description(tr, RegionId)`, `rf_section(tr, RfSection)`, `rf_value(tr, id: Option<RegionId>, v: &str) -> String` (the History form: pictures as text; symbols via `symbol_text`, empty `rf.value.empty`; days, weeks, measurement and leading zero by label; the three format enumerations by their sample with `"."` and `"$"`; `digit_grouping` and both digit counts raw (ruling R8); an enumeration value outside `choices()` `rf.value.unknown`), `rf_rule(tr, RfRule)`, `rf_problem`, `rf_failure`, `rf_issue`; `history_module` maps `"Region formats"`.

**Keys added in this task (EN / FR):**

| Key | English | French |
|---|---|---|
| `job.apply_region_formats` / `job.restore_region_formats` | Applying region formats… / Restoring region formats… | Application des formats régionaux… / Restauration des formats régionaux… |
| `job.name.apply_region_formats` / `job.name.restore_region_formats` | Applying region formats / Restoring region formats | L'application des formats régionaux / La restauration des formats régionaux |
| `report.applied_region_formats` / `report.restored_region_formats` | {0} format(s) applied / {0} format(s) restored | {0} format(s) appliqué(s) / {0} format(s) restauré(s) |
| `history.module.region_formats` | Region formats | Formats régionaux |
| `rf.scan_failed` | Could not read the region formats: {0} | Impossible de lire les formats régionaux : {0} |
| `rf.locale_changed` | Your regional format changed, so the changes not applied were cleared. | Votre format régional a changé : les changements non appliqués ont été effacés. |
| `rf.restore_title` / `rf.restore_message` / `rf.restore_many` | Restore original formats? / {0} will get back the value they had before WinTune changed them. / {0} formats | Restaurer les formats d'origine ? / {0} retrouveront la valeur qu'ils avaient avant que WinTune les modifie. / {0} formats |
| `rf.confirm.other_locale` | Saved under {0}; your format is now {1}. | Enregistré sous {0} ; votre format est maintenant {1}. |
| `rf.preset.skipped` | {0} formats kept: Windows' default could not be used | {0} formats conservés : la valeur par défaut de Windows n'a pas pu être utilisée |
| `rf.default_unusable` | Windows' default for this format uses a form WinTune does not write | La valeur par défaut de Windows pour ce format utilise une forme que WinTune n'écrit pas |
| `rf.default_shown` | This is already the Windows default. | C'est déjà la valeur par défaut de Windows. |
| `rf.apply_blocked_invalid` | Fix the values marked in red first | Corrigez d'abord les valeurs en rouge |
| `rf.section.date` / `.time` / `.numbers` / `.currency` | Date / Time / Numbers / Currency | Date / Heure / Nombres / Monnaie |
| `rf.title.<id>` (22, catalog order) | Short date / Long date / First day of week / First week of year / Long time / Short time / AM symbol / PM symbol / Decimal symbol / Digit grouping symbol / Digit grouping / Digits after decimal / Leading zeros / Negative number format / List separator / Measurement system / Currency symbol / Positive currency format / Negative currency format / Currency digits after decimal / Currency decimal symbol / Currency grouping symbol | Date courte / Date longue / Premier jour de la semaine / Première semaine de l'année / Heure longue / Heure courte / Symbole AM / Symbole PM / Symbole décimal / Symbole de groupement des chiffres / Groupement des chiffres / Chiffres après la virgule / Zéros non significatifs / Format des nombres négatifs / Séparateur de liste / Système de mesure / Symbole monétaire / Format monétaire positif / Format monétaire négatif / Chiffres après la virgule (monnaie) / Symbole décimal (monnaie) / Symbole de groupement (monnaie) |
| `rf.desc.<id>` (22) | one sentence each, the builder's wording within spec 5.1-5.2 | same, in the French file's punctuation |
| `rf.value.day.0` .. `.6` | Monday .. Sunday | lundi .. dimanche |
| `rf.value.week.0` / `.1` / `.2` | Week of 1 January / First full week / First week with four days (ISO 8601) | Semaine du 1er janvier / Première semaine complète / Première semaine de quatre jours (ISO 8601) |
| `rf.value.metric` / `.us` / `.on` / `.off` / `.empty` / `.unknown` | Metric / U.S. / On / Off / (empty) / Unknown ({0}) | Métrique / États-Unis / Activé / Désactivé / (vide) / Inconnu ({0}) |
| `rf.rule.too_long` / `.nul` / `.control` / `.empty` / `.digit` / `.not_in_range` | At most {0} characters / Contains a NUL character / Remove the control character / Cannot be empty / Cannot contain a digit / Not a value Windows documents | {0} caractères au maximum / Contient un caractère NUL / Supprimez le caractère de contrôle / Ne peut pas être vide / Ne peut pas contenir de chiffre / Valeur non documentée par Windows |
| `rf.rule.same_symbols` / `.unbalanced_quote` / `.letter` / `.no_date_part` / `.no_hour` / `.semicolon` | The decimal and grouping symbols must differ / A quoted text is not closed / Put {0} in single quotes to show it as text / Needs a day, month or year / Needs an hour (h or H) / Only one pattern: remove the ; | Les symboles décimal et de groupement doivent être différents / Un texte entre apostrophes n'est pas fermé / Mettez {0} entre apostrophes pour l'afficher tel quel / Il faut un jour, un mois ou une année / Il faut une heure (h ou H) / Un seul modèle : supprimez le ; |
| `rf.problem.invalid` / `.unknown` / `.unreadable` / `.locale_unknown` | {0}: {1} / {0} is a format this version of WinTune does not know. / {0}: Windows could not read this format (error {1}). / WinTune could not read your regional format (error {0}), so it changes nothing. | {0} : {1} / {0} est un format que cette version de WinTune ne connaît pas. / {0} : Windows n'a pas pu lire ce format (erreur {1}). / WinTune n'a pas pu lire votre format régional (erreur {0}) : il ne modifie donc rien. |
| `rf.problem.wrong_account` / `.account_unknown` | WinTune runs as {0}, but {1} is signed in. Region formats would be saved for the wrong account. / WinTune cannot tell which account is signed in ({0}), so it does not change region formats. | WinTune s'exécute en tant que {0}, mais c'est {1} qui a ouvert la session. Les formats régionaux seraient enregistrés pour le mauvais compte. / WinTune ne peut pas savoir quel compte a ouvert la session ({0}) : il ne modifie donc pas les formats régionaux. |
| `rf.problem.not_saved` / `.no_original` | Nothing applied: the originals or the .reg backup could not be saved ({0}). / {0}: no original value is saved. | Rien n'a été appliqué : les valeurs d'origine ou la sauvegarde .reg n'ont pas pu être enregistrées ({0}). / {0} : aucune valeur d'origine n'est enregistrée. |
| `rf.failure.set` / `.mismatch` / `.unverified` / `.store` | {0}: Windows refused the change (error {1}). / {0}: Windows kept {1} instead of {2}. / {0}: WinTune could not read the format back (error {1}). / The change was made, but the saved originals could not be updated: {0} | {0} : Windows a refusé le changement (erreur {1}). / {0} : Windows a gardé {1} au lieu de {2}. / {0} : WinTune n'a pas pu relire le format (erreur {1}). / Le changement est fait, mais les valeurs d'origine n'ont pas pu être mises à jour : {0} |

The slash rows are one key per name, EN and FR in the same order.

- [ ] **Step 1: Write the failing tests:**
  - `region_formats_state.rs`:
    - `the_region_scan_runs_in_background_and_waits_for_jobs`: 22 values, `account_ok()`, `rf_last_locale == Some("fr-FR")`.
    - `a_scan_drops_choices_the_live_value_matches_or_cannot_read`: pending short date, list `","`, currency `"$"`; `put(ShortDate, <pending>)`, `fail_get(ListSeparator)`; rescan → `rf_pending == {CurrencySymbol: "$"}`.
    - `a_new_locale_drops_every_choice_and_closes_custom_fields` (ruling R2): pending `short_date`, `open_rf_custom(LongDate)`; `set_locale("en-US")`, rescan → `rf_pending` and `rf_custom_open` empty, `last_notice() == tr.t("rf.locale_changed")`.
    - `the_first_scan_and_a_failed_locale_read_drop_nothing` (ruling R2): no toast after the first scan; pending `list_separator ","`, `fail_locale(true)`, `set_locale("en-US")`, rescan → still pending, `rf_last_locale == Some("fr-FR")`; `fail_locale(false)`, rescan → dropped and the toast shown.
    - `the_custom_field_stays_open_while_typing` (ruling R1): `open_rf_custom(ShortDate)`; `set_rf_wanted(ShortDate, "dd/MM/yy")` (a fixed entry) → open; `set_rf_wanted(ShortDate, "dd/MM/yyyy")` (live) → pending dropped, still open; `choose_rf_entry(ShortDate, "yyyy-MM-dd")` → closed.
    - `a_pending_picture_in_no_entry_opens_the_custom_field`: `set_rf_wanted(LongTime, "HH'h'mm")` → `rf_custom_is_open(LongTime)`.
    - `row_rules_mark_invalid_values_and_both_sides_of_a_pair` (rulings R3, R9): pending grouping `","` (live decimal `","`) → `rf_row_rule(GroupingSymbol) == Some(SameSymbols)`, `rf_row_rule(DecimalSymbol) == None`; pending decimal `"."` and grouping `"."` → both `Some(SameSymbols)`; with `fail_get(DecimalSymbol)` and a rescan, pending grouping `","` → `None` and `!rf_any_invalid()`.
    - `a_live_value_the_rules_refuse_never_blocks_apply` (Review Focus 1): `put(ShortTime, "h:mm tt;H:mm")`, `put(ListSeparator, ";;;;")`, rescan → `rf_row_rule` of both `None`, `!rf_any_invalid()`, `rf_changes()` empty.
    - `samples_use_the_live_symbol_while_the_pending_one_is_invalid` (Review Focus 2): pending decimal `""` → `rf_sample_symbol(DecimalSymbol) == ","`; `"5"` → `","`; `"."` → `"."`.
    - `the_preview_calls_windows_once_per_picture_until_the_next_scan` (Review Focus 4): `rf_preview(Date, "yyyy")` twice → `format_calls() == 1`, `Ok("date:yyyy")`; `fail_format("bad")`, two calls → `format_calls() == 2`, both `Err`; `rf_preview(Time, "HH:mm;H:mm")` → `Ok("time:HH:mm")`; after a rescan, `"yyyy"` calls again.
    - `presets_fill_pending_only_and_skip_unusable_defaults` (ruling R10): `apply_rf_preset(Iso)` with the seed → `rf_pending == {ShortDate: "yyyy-MM-dd"}`; discard; `put_default(ShortTime, "HH:mm;H:mm")`, `fail_default(LongDate)`, `fail_get(AmSymbol)` with `put_default(AmSymbol, "AM")`, `put_default(ListSeparator, ",")`, rescan, `Defaults` → `rf_pending == {ListSeparator: ","}`, `last_notice()` is `rf.preset.skipped` with 2; `fake.sets()` empty.
    - `the_default_block_names_each_reason`: equal to the shown value → `rf.default_shown`; `fail_default` → contains "5"; `put_default(ShortTime, "HH:mm;H:mm")` → `rf.default_unusable`.
    - `discard_drops_choices_and_closes_custom_fields` (Review Focus 5): `open_rf_custom(ShortDate)`, `set_rf_wanted(ShortDate, "")` → `rf_any_invalid()`; `discard_rf_changes()` → pending and custom empty, `!rf_any_invalid()`.
    - `changes_are_empty_before_the_first_scan_and_for_the_wrong_account`; `a_slot_is_named_by_its_title_or_its_raw_key` (`"list_separator"` → "List separator"; `"sdate"` → `"sdate"`).
  - `jobs.rs`:
    - `a_region_apply_sets_broadcasts_logs_and_clears_pending`: pending short date → `start_rf_apply`; `pending_confirm` stays `None`; `run_until_idle` → fake value set, `intl_broadcasts() == 1`, History `("Region formats", "Apply")` without errors, `rf_pending` empty, one file ending `-region-formats.reg`.
    - `a_clean_apply_closes_custom_fields` (Review Focus 5): custom open on `long_time` with a valid pending value → after the job, `rf_custom_open` empty.
    - `an_invalid_choice_blocks_apply_with_the_red_reason`: pending decimal `"5"` → `start_rf_apply` spawns nothing and the notice is `rf.apply_blocked_invalid`.
    - `a_partial_region_apply_keeps_the_choice_and_translates_the_toast`: `set_language("fr")`, `fail_set(ListSeparator)` → still pending; `last_notice()` contains `messages::rf_failure(tr, &SetFailed { .. })` in French.
    - `a_region_restore_drops_the_pending_choice_of_what_it_restored`, `an_unreadable_region_store_blocks_apply_and_restore`, `a_region_restore_from_history_as_the_wrong_account_is_refused`, `a_panicking_region_job_is_logged_and_reloads_the_store`, each shaped like its Visual effects twin.
  - `confirm.rs`: `a_restore_under_another_locale_names_both`: snapshots `short_date` (fr-FR) and `list_separator` (de-DE); `set_locale("en-US")`, rescan; `request_restore_region_formats(both)` → the message contains `rf.confirm.other_locale` with `("de-DE", "en-US")` before `("fr-FR", "en-US")`; with the locale back at fr-FR, restoring only `short_date` adds no such line.
  - `src/i18n/tests.rs`: `every_region_formats_message_translates_in_every_shipped_language`: 22 unique `rf_title`, 4 `rf_section`, every `RfRule` / `RfProblem` / `RfFailure` variant contains its argument; English `rf_value`: `(FirstDayOfWeek, "0")` → "Monday", `(FirstWeekOfYear, "2")` contains "ISO 8601", `(Measurement, "1")` → "U.S.", `(GroupingSymbol, "\u{202F}")` → `"\"\u{202F}\" (U+202F)"`, `(AmSymbol, "")` → "(empty)", `(NegativeNumberFormat, "1")` → "-1.1", `(CurrencyNegativeFormat, "0")` → "($1.1)", `(DigitGrouping, "3;0")` → "3;0", `(CurrencyDecimalDigits, "2")` → "2", `(FirstDayOfWeek, "9")` → "Unknown (9)"; `history_module(tr, "Region formats") == tr.t("history.module.region_formats")`.
- [ ] **Step 2: Run** `cargo test --locked ui::` and `cargo test --locked i18n` — Expected: the new tests FAIL.
- [ ] **Step 3: Implement.** Add every key above to both `.resx` files.
- [ ] **Step 4: Run** `cargo test --locked` — Expected: PASS.
- [ ] **Step 5: Commit** — `feat(region-formats): scan job, pending values, custom fields, presets, apply and restore jobs`.

### Task 7: The Region formats page

**Files:**
- Create: `src/ui/region_formats_tab.rs`
- Modify: `src/ui/mod.rs` (`ActiveTab::RegionFormats` after `VisualEffects`, `ALL: [ActiveTab; 13]`, `history_module` → `Some("Region formats")`, `owns_action_bar`, dispatch), `src/ui/shell.rs` (nav item after Visual effects with `Icon::Region`; `open_page` reloads the rf store when not busy and requests a scan on a page change; the French test), `src/ui/polish.rs` (`search_box_id` → `"search_region_formats"`), `src/ui/home.rs` (`tile_title` arm only), both `.resx`.

**Interfaces — Consumes:** Task 6 (all of `region_formats_state.rs`, `start_rf_apply`, `rf_blocked_reason`, `request_restore_region_formats`, `messages::rf_*`); Task 3 (`RfControl`, `choices`, `fixed_pictures`, samples); Task 2 (`dropdown`, `DropdownEntry`, `text_field`, `Icon::Region`); kit (`page_header`, `card`, `section`, `SettingRow::show_with_note`, `toggle_enabled`, `segmented`, `pill`, `overflow_menu`, `banner`, `secondary_button`, `primary_button`), `page_action_bar`; `widget_right_of` from `test_support`.

**Interfaces — Produces:**
- `pub(super) fn show_region_formats_tab(&mut self, ctx)`.
- `pub(super) struct RfEntry { pub(super) value: Option<String>, pub(super) label: String, pub(super) enabled: bool, pub(super) hint: Option<String> }` (`value: None` is "Custom…").
- `pub(super) fn rf_entries(&mut self, id: RegionId) -> Vec<RfEntry>`: pictures per spec 5.2 (live as `rf.current`, default as `rf.default_entry` when it differs, disabled with `rf_default_block` when unusable (ruling R4), the fixed list without duplicates, then `rf.custom`), each label `"<preview> (<picture>)"` (`rf.preview_error` in place of a failed preview); choices: a live value outside `choices()` first as `rf.current`, then each choice labelled by its sample (`rf_sample_symbol` for every symbol; `digit_grouping` labels end with `" (<value>)"`, Review Focus 2) or its `rf_value` label.
- `pub(super) fn rf_control_disabled_reason(&self, id) -> Option<String>`: the scan's read error (`rf_problem(Unreadable)`), else `busy_or_blocked(&self.rf_store_error)`.

Content (spec 5.11):
- **Header:** `page_header` with `rf.subtitle`; right side `rf.preset.iso` (hover `rf.preset.iso_hover`) and `rf.preset.defaults` (secondary buttons → `apply_rf_preset`, disabled with the busy or account reason). Then `rf.header_note`, the search box (Ctrl+F, title filter, empty sections hidden, `rf.no_match`).
- **Regional format card:** `rf.locale_card` with the display name and locale (`rf.locale_unknown` when the locale failed; the locale alone when the display name failed) and the button `rf.open_settings` → `(env.open_region_settings)()`; `false` → error toast `rf.open_settings_failed`. Shown even with the account banner.
- **States:** `rf.scanning` until the first scan; when `!account_ok()`, an error `banner` with the `rf_problem` text of `account_problem(&scan.account)` replaces the sections.
- **Rows** (`SettingRow::show_with_note`, title `rf_title`, description `rf_description`, note = the preview or sample of the shown value, or `rf_rule` text when `rf_row_rule` is `Some`; trailing: control, `…` menu, `rf.pill.not_applied` when pending), every control disabled with `rf_control_disabled_reason`:
  - `Picture` → `dropdown` over `rf_entries` → `choose_rf_entry` (or `open_rf_custom` for Custom…); when `rf_custom_is_open`, a `text_field` (79, `error` = `rf_row_rule.is_some()`) → `set_rf_wanted`.
  - `Symbol` → `text_field` (`max_units`, error as above) → `set_rf_wanted`.
  - `Choice` → `dropdown` over `rf_entries` → `choose_rf_entry`.
  - `Toggle` → `toggle_enabled` (`"1"` on) with `leading_zero_sample` in the note; `Segmented` → `segmented` `[("0", rf.value.metric), ("1", rf.value.us)]`.
  - **`…` menu:** `rf.windows_default` with the default's display (disabled with `rf_default_block`), and `tweaks.restore_original` (plus `" "` + `rf.saved_under` when the snapshot's locale differs from the scan's) when a snapshot exists. Both disabled while busy.
- **Action bar:** `rf.pending` / `rf.up_to_date`; Discard; Apply → `start_rf_apply`, disabled with the first of `rf_blocked_reason`, the account text, busy, `rf.apply_blocked_invalid`, `rf.nothing_to_apply`.

| Key | English | French |
|---|---|---|
| `nav.region_formats` | Region formats | Formats régionaux |
| `rf.subtitle` | Dates, times, numbers and currency, each with an undo. | Dates, heures, nombres et monnaie, chaque format avec une annulation. |
| `rf.header_note` | Changes apply when you press Apply. Programs that are already open may show them only after a restart. | Les changements s'appliquent quand vous cliquez sur Appliquer. Les programmes déjà ouverts ne les affichent parfois qu'après un redémarrage. |
| `rf.preset.iso` / `rf.preset.iso_hover` / `rf.preset.defaults` | ISO 8601 / ISO weeks need the Gregorian calendar / Format defaults | ISO 8601 / Les semaines ISO supposent le calendrier grégorien / Valeurs par défaut du format |
| `rf.locale_card` / `rf.locale_unknown` | Regional format: {0} ({1}) / Regional format: unknown | Format régional : {0} ({1}) / Format régional : inconnu |
| `rf.open_settings` / `rf.open_settings_failed` | Open Windows region settings / Windows could not open Settings | Ouvrir les paramètres de région de Windows / Windows n'a pas pu ouvrir les Paramètres |
| `rf.custom` / `rf.current` / `rf.default_entry` / `rf.windows_default` | Custom… / Current: {0} / Windows default: {0} / Windows default ({0}) | Personnalisé… / Actuel : {0} / Par défaut de Windows : {0} / Valeur par défaut de Windows ({0}) |
| `rf.preview_error` / `rf.saved_under` / `rf.pill.not_applied` | Windows can't show this format / (saved under {0}) / Not applied | Windows ne peut pas afficher ce format / (enregistré sous {0}) / Non appliqué |
| `rf.search` / `rf.scanning` / `rf.no_match` | Search formats / Reading your formats… / No format matches your search. | Rechercher un format / Lecture de vos formats… / Aucun format ne correspond à votre recherche. |
| `rf.pending` / `rf.up_to_date` / `rf.nothing_to_apply` | {0} changes not applied / All changes applied / Nothing to apply | {0} changement(s) non appliqué(s) / Tous les changements sont appliqués / Rien à appliquer |

- [ ] **Step 1: Write the failing tests** (`region_formats_tab.rs`, seeded through `TempIcons`):
  - `the_page_draws_four_sections_in_catalog_order_with_the_locale_card`: four section titles with increasing `y`; "Regional format: French (France) (fr-FR)" drawn.
  - `picture_entries_follow_spec_5_2`: `rf_entries(ShortDate)` labels == `["Current: date:dd/MM/yyyy (dd/MM/yyyy)", "date:yyyy-MM-dd (yyyy-MM-dd)", …the 7 other fixed entries…, "Custom…"]` (10, no default entry: it equals the live value); with `put_default(ShortDate, "yyyy-MM-dd")` and a rescan the second entry is `"Windows default: date:yyyy-MM-dd (yyyy-MM-dd)"` and `yyyy-MM-dd` appears once.
  - `an_unusable_default_entry_is_disabled_with_the_reason` (ruling R4): `put_default(ShortTime, "HH:mm;H:mm")`, rescan → that entry `enabled == false`, hint `rf.default_unusable`; the `…` item is disabled too.
  - `a_live_list_is_the_current_entry_and_is_not_marked` (Review Focus 1): `put(ShortTime, "h:mm tt;H:mm")`, rescan → first entry `"Current: time:h:mm tt (h:mm tt;H:mm)"`; no `rf_rule` text drawn; Apply's disabled reason is `rf.nothing_to_apply`.
  - `grouping_entries_name_their_value_even_with_an_empty_symbol` (Review Focus 2): pending grouping `""` → the four labels are distinct and end with `(3;0)`, `(3;2;0)`, `(3)`, `(3;2)`.
  - `choosing_custom_shows_the_field_and_an_invalid_value_its_note`: pick Custom… on Short date → a text field right of the row; type `"yyyy-MM-ddT"` → the `rf.rule.letter` text with `T` drawn, "Not applied" drawn, Apply disabled with `rf.apply_blocked_invalid`.
  - `a_failed_preview_shows_the_error_text`: `fail_format("dd/MM/yyyy")`, rescan → `rf.preview_error` drawn.
  - `a_setting_windows_cannot_read_is_locked_with_the_error`, `the_wrong_account_shows_a_banner_and_keeps_the_card` (both names in the banner, no section title, the card and its button drawn), `the_settings_button_opens_settings_or_says_it_could_not` (one click → `settings_opens() == 1`; with `set_settings_open_result(false)` → the `rf.open_settings_failed` toast), `the_preset_buttons_only_fill_pending_values` (click "ISO 8601" → `rf_pending_count() == 1`, `fake.sets()` empty), `ctrl_f_focuses_the_region_formats_search`, `search_filters_rows_by_title` ("symbol" → no "Short date"), `the_page_shows_the_loading_line_until_the_first_scan`, `opening_the_page_requests_a_scan`.
  - `shell.rs`: extend `shell_pages_draw_no_english_only_text_in_french` with the page: ISO preset pending, a custom field open with an invalid value, `fail_get(LongDate)`, an unusable default, a `…` menu open; then no match, `rf_scan = None`, account `Different` and `Unknown`, the locale unknown. Add the new keys and the 22 titles to its `positive` list.
- [ ] **Step 2: Run** `cargo test --locked region_formats_tab` — Expected: FAIL.
- [ ] **Step 3: Implement.** Fix every non-exhaustive `match` on `ActiveTab`.
- [ ] **Step 4: Run** `cargo test --locked` — Expected: PASS, including `every_tab_renders_without_panicking` over 13 tabs.
- [ ] **Step 5: Commit** — `feat(region-formats): Region formats page with pictures, symbols, presets and the locale card`.

### Task 8: History, Home, docs and the drift test

**Files:**
- Modify: `src/ui/originals.rs`, `src/ui/history_panel.rs`, `src/ui/home.rs`, `src/ui/shell.rs` (`open_page(History)` also reloads the rf store; the French test), both `.resx`, `src/region_formats/mod.rs` (drift tests), `docs/registry-reference.md`, `README.md`, `ARCHITECTURE.md`.

**Interfaces — Consumes:** Task 6 (`rf_store`, `rf_store_error`, `rf_slot_name`, `rf_scan`, `request_restore_region_formats`, `messages::rf_value`); Task 7 (`ActiveTab::RegionFormats`); Task 4 (`INTERNATIONAL_KEY`); Task 3 (`RF_DESCRIPTORS`).

**Interfaces — Produces:**
- **Saved originals:** `OriginalsModule::RegionFormats` after `VisualEffects` (title `history.module.region_formats`); one row per `rf_store.own_backups(user)`: title `rf_slot_name(key)`, description `rf.original_desc` with `rf_value(tr, RegionId::from_key(key), &original.value)` and the timestamp, plus `" "` + `rf.saved_under` when the snapshot's locale differs from the scan's. `RestoreRequest::RegionFormats(Vec<String>)` → `request_restore_region_formats`; "Restore all" passes every listed key; unknown keys listed raw with Restore enabled; an unreadable store shows `originals.unreadable`.
- **History filter:** `HistoryFilter::RegionFormats` matches `"Region formats"`; chip `history.module.region_formats` after Visual effects (`labels[9]`).
- **Home tile:** `ModuleSummary { page: ActiveTab::RegionFormats, icon: Icon::Region, status: home.region_formats_status(_one) with own_backups(user).len(), drift: 0 }` after the Visual effects tile.

| Key | English | French |
|---|---|---|
| `rf.original_desc` | Original: {0}, saved on {1} | Valeur d'origine : {0}, enregistrée le {1} |
| `home.region_formats_status` | {0} formats changed by WinTune | {0} formats modifiés par WinTune |
| `home.region_formats_status_one` | {0} format changed by WinTune | {0} format modifié par WinTune |

- [ ] **Step 1: Write the failing UI tests:**
  - `originals.rs`: `a_region_original_is_listed_with_its_value_and_restored`: apply grouping `","` → a row "Digit grouping symbol" whose description contains `Original: "\u{202F}" (U+202F)`; Restore, confirm, `run_until_idle` → fake U+202F, the group is gone, `intl_broadcasts() == 2`.
  - `originals.rs`: `a_snapshot_from_another_locale_says_so`: snapshot under fr-FR, `set_locale("en-US")`, rescan → the description contains "(saved under fr-FR)". `digit_grouping_is_listed_raw` (ruling R8): an original `"3;2;0"` reads "Original: 3;2;0". `an_unknown_region_format_is_listed_by_its_raw_key` (`sdate`), `an_unreadable_region_store_shows_a_banner`.
  - `history_panel.rs`: `the_region_formats_filter_shows_only_its_operations`.
  - `home.rs`: `the_region_formats_tile_counts_snapshots`: two snapshots → "2 formats changed by WinTune"; forget one → the `_one` text with 1; clicking the tile opens `ActiveTab::RegionFormats`.
  - `shell.rs`: the French test shows a Region formats original, its operation and the Home tile.
- [ ] **Step 2: Run** `cargo test --locked ui::` — Expected: the new tests FAIL. **Implement** them, then `cargo test --locked` — Expected: PASS.
- [ ] **Step 3: Write the failing drift tests** in `src/region_formats/mod.rs`, shaped like Visual effects': `rf_section(doc)` slices `## Region formats` up to the next `## ` (CRLF aware); `the_registry_reference_names_every_region_format` asserts it contains `` `{key}` `` for every `RegionId::ALL`, `0x{:04X}` of every `RF_DESCRIPTORS` `lctype`, `` `HKCU\Control Panel\International` ``, `` `region-formats-backups.json` ``, `` `SetLocaleInfoW` ``, `` `GetLocaleInfoEx` ``, `` `LOCALE_NOUSEROVERRIDE` `` and `Pre-merge checklist (Region formats)`; `the_drift_check_reads_only_the_region_formats_section` (an id removed from the section is found missing even when a `## Visual effects` section before it names it). Run `cargo test --locked the_registry_reference_names_every_region_format` — Expected: FAIL.
- [ ] **Step 4: `docs/registry-reference.md`:** a `## Region formats` section after `## Visual effects`, per spec 7.2: what WinTune reads (`GetLocaleInfoEx` with and without `LOCALE_NOUSEROVERRIDE`, `GetUserDefaultLocaleName`, the `.reg` read of `HKCU\Control Panel\International`), what it writes (only `SetLocaleInfoW`, each read back, then one "intl" broadcast with a 5000 ms timeout), the spec 5.1 table with the `LCTYPE` hex, the derived values of spec 3.3, that "Windows default" leaves an override equal to the default, the `.reg` net and its import warning (spec 5.8), an Evidence table (claim, DOCUMENTED / OBSERVED / FOLKLORE, Learn page) with the Conflict of spec 5.1 tagged FOLKLORE, the non-goals, and `#### Pre-merge checklist (Region formats)` with spec 7.3 items 1-12 as checkboxes, each with "Result: ______".
- [ ] **Step 5: README and ARCHITECTURE.**
  - **README:** "It has nine modules"; the feature bullet; a `## Region formats` section (four sections, pictures with previews and Custom…, symbols, the two presets, Windows default and Restore original, snapshots per locale and what a locale change does, the account banner, the Settings button, why the `.reg` is not for importing); Saved originals "Region formats" in Safety and undo; `region-formats-backups.json` in Data files; `region_formats` in Code layout.
  - **ARCHITECTURE:** the store table row (`region-formats-backups.json`, per user then id, `{ timestamp, value: { value, locale } }`, through `sysparams::SnapshotStore<RegionOriginal>`); `sysparams` in Layers names the generic store and `SETTINGCHANGE_TIMEOUT_MS`; a `## Region formats engine` section (catalog and descriptors, validation and the quote scan, samples, `RegionApi` and the fake, scan, the apply order with the pair check after the reads, forget and the refused-SET rule, restore per id, the broadcast); the UI paragraph (custom-open flags, the remembered locale, the preview cache).
- [ ] **Step 6: Run** `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `rtk bypass cargo test --locked`, `cargo build --release --locked` — Expected: all clean, every drift test passing.
- [ ] **Step 7: Commit** — `feat(region-formats): Saved originals, History filter, Home tile and the registry reference`.

## Rulings the spec left open

Each ruling gives the decision, then what it costs if it is wrong.

1. **The snapshot store keeps its derive set and gets a hand-written `Default`** (a derived one would require `V: Default`). If wrong: none.
2. **`RfRule::Letter` carries the first offending letter**, so the message can name it. If wrong: one argument in one message.
3. **Validation order is NUL, control, length, then the control's own rules**, so a pasted NUL is named as such rather than as "too long". If wrong: a different first message for a value with two faults.
4. **`kit::dropdown` takes an index into its entries**; pages map indices to values. If wrong: a small adapter.
5. **The preview cache key is (kind, picture)** and lives on the app, cleared by every scan (spec 5.2). If wrong: none.
6. **A `Defaults` preset row whose default equals the live value is neither pending nor skipped**; ruling R10 counts only unusable defaults. If wrong: cosmetic.
7. **The locale-change toast is `ToastKind::Info`**. If wrong: cosmetic.
8. **Restore's other-locale lines are sorted by saved locale.** If wrong: cosmetic.
9. **`rf.restore_original` is the shared `tweaks.restore_original`** (spec 5.13 lets keys be renamed), as Visual effects did; `rf.banner.wrong_account` is `rf.problem.wrong_account`, drawn through `rf_problem`. If wrong: two keys more.
10. **`FakeRegion::fail_readback`** is the switch behind `Unverified`, which spec 5.4's list of switches implies but does not name. If wrong: none.
11. **Nav icon `E774` (Globe).** If wrong: cosmetic.

## Not in this PR

- Spec 2 non-goals: changing the locale, calendar type, reading layout, native digits, digit substitution, paper size, signs, `SYEARMONTH`, `SMONGROUPING`, `SDATE`, `STIME`, `IDATE`, `ILDATE`, `ITIME`, system locale, time zone, languages.
- A `WM_SETTINGCHANGE` listener, a Home drift count, number and currency samples through `GetNumberFormatEx` (spec calls).

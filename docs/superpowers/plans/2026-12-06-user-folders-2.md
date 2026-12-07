# User folders PR 2 (page and wiring) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Execution method (chosen): **subagent-driven**.

**Goal:** The "User folders" page (French "Dossiers personnels") on top of the merged engine (`src/user_folders/`, PR #40): six rows with Change…, Windows default, Restore original, Open folder and Open old folder, the Apply and Restore confirmations, locks and banners, the Home tile, the History filter and Saved originals group, EN/FR texts, screenshots, README and ARCHITECTURE.

**Architecture:** Two engine follow-ups first (split `engine.rs`, resolve every folder's junction), then a pure `src/user_folders/pending.rs` that validates pending choices against a `UfScan` exactly as the engine will. The UI copies Accessibility keys (background scan, pending values until Apply, one `RunningJob` variant, Saved originals, Home tile), with the module's job code in `ui/user_folders_jobs.rs` and its confirmations in `ui/user_folders_confirm.rs` so `ui/jobs.rs` and `ui/confirm.rs` only gain variants and dispatch lines. `UfId::key` joins row, pending choice, store and History.

**Tech Stack:** Rust 1.88, egui/eframe 0.29.1, windows-sys 0.59, rfd (already a dependency, folder picker). No new crate, no `Cargo.toml` change.

**Spec:** `docs/superpowers/specs/2026-12-06-user-folders-design.md` (binding: every **(spec call)**, ruling R1-R12 of 9.1). This plan covers spec 7 item 2 (`feat/user-folders-2`): sections 5.6, 5.7, 5.9, 5.10, 5.12-5.14, 7.1 "UI" and "Icons", 7.2-7.4. PR 1 plan: `docs/superpowers/plans/2026-12-06-user-folders-1.md`.

## Global Constraints

- Never launch `WinTune.exe` from a test or a script (it requests elevation). The screenshot check is `cargo test --locked capture_every_page -- --ignored --test-threads=1`, run by the controller in Task 7 only.
- Tests never touch the real HKCU / HKLM nor real settings: `FakeFolders` (through `TempIcons`) or the `HKCU\Software\WinTuneTest\<unique>` sandbox only. No real `SHSetKnownFolderPath`, no `KF_FLAG_CREATE` GET, no Explorer opened (`TempIcons::opened_folders` records), no real folder dialog (`AppEnv::pick_folder` is injected).
- Run cargo and `.\scripts\check.ps1` through the PowerShell tool, never Bash (the Bash sandbox virtualizes the registry). Write files with Write/Edit, never Bash heredocs (they mangle backslashes).
- All UI text through i18n: a literal `tr.t("key")` (or `t_args` / `plural` / `is_one` with literal keys) present in both `i18n/strings.resx` and `i18n/strings.fr.resx`. Engine reasons are enums translated in `src/i18n/messages.rs`; History keeps the English report. Paths are data, never translated. Codes print through `user_folders::code_text` (ruling R9: HRESULTs in hex).
- Safety model invariant (unchanged by this PR): validate → snapshot on first touch → persist store + `.reg` before writing → report every failure; a snapshot is dropped only after a matching readback. The page validates for display only; the engine validates again before any write and is the authority.
- One background job at a time (`ui/jobs.rs`): the scan never runs while a job runs; Apply and Restore go through `refuse_if_busy`. Every known-folder call runs on a job thread; on the UI thread only the picker, `FoldersApi::probe` of a picked path (spec 5.10) and `open_folder`.
- Files under ~400 non-test lines. `src/user_folders/engine.rs` is at 492: Task 1 splits it before adding to it. New UI code goes in new files (`ui/user_folders_{state,jobs,confirm,tab}.rs`); `ui/jobs.rs`, `ui/confirm.rs`, `ui/shell.rs` only gain variants, match arms and dispatch lines.
- Dead code: a `pub(super)` UI item whose first non-test caller lands in a later task carries `#[cfg_attr(not(test), expect(dead_code, reason = "first used by … (Task N)"))]`; that task removes it (an unfulfilled `expect` fails clippy). A `pub(crate) use` is never added before its first use (`unused_imports`).
- Conventional Commits, one commit per task, in task order, on `feat/user-folders-2`. No attribution lines. lefthook runs; never `--no-verify`.
- TDD: show RED (failing run pasted in the task report) before GREEN for every test-first step. Definition of done per task: `.\scripts\check.ps1` prints `check: OK`; Task 7 runs `.\scripts\check.ps1 -Release`.
- Store byte pins (`the_store_file_bytes_do_not_change` in `src/mouse_keyboard/store.rs`, `src/visual_effects/store.rs`) and every other module's tests stay green and unchanged.

## Review Focus

1. **The picture changes while the Apply confirmation is open** (a change made in Explorer: Music now sits at Downloads' target). Confirming must not write. Two cases (pre-flight F1): without a rescan, the engine re-reads and refuses (toast contains "Téléchargements : Même dossier que Musique"); with a rescan, `run_uf_apply`'s own check refuses first (toast `uf.apply_blocked_invalid`, row rule `SameAsOther { other: Music }`). Both: no `Set`, no `.reg`, Downloads still pending. (Task 4: `a_change_while_the_confirmation_is_open_writes_nothing` and `a_rescan_while_the_confirmation_is_open_refuses_on_the_page`.)
2. **The picker returns the folder's own location** (same folder, other case, trailing `\`) or is cancelled: no pending entry, no "Not applied", no probe on cancel. (Task 4: `picking_the_current_folder_or_cancelling_is_not_a_change`.)
3. **An untouched folder behind a junction** (Music live `D:\Link` → `D:\Data\Music`; Downloads picked `D:\Data\Music`): refused on the page and by the engine, in Apply and Restore. (Task 1: `an_untouched_folder_behind_a_junction_is_seen`; Task 2: `pending_rules_see_every_folders_junction`.)
4. **Swapping two folders back from History** ("Restore all" after Music and Videos traded places through a third folder): the confirmation says why, the engine refuses both with the other folder named, nothing is written; the two-step route then works. (Task 4: `a_swap_back_takes_two_restores`.)
5. **A folder already at its Windows default whose folder was deleted**: "Windows default" stays offered and Apply writes it and creates it once (carry-over: spec 5.7 vs 5.10, engine behaviour). (Task 2: `the_default_stays_a_change_when_its_folder_is_missing`; Task 5: `windows_default_is_offered_for_a_missing_default_folder`.)

---

## File Structure

- **Create (Task 1):** `src/user_folders/steps.rs`. **Modify:** `src/user_folders/{engine,restore,mod}.rs`.
- **Create (Task 2):** `src/user_folders/pending.rs`. **Modify:** `src/user_folders/mod.rs`.
- **Modify (Task 3):** `src/i18n/{messages,tests}.rs`, `src/user_folders/issues.rs` (`TooLong` English), both `.resx`.
- **Create (Task 4):** `src/ui/user_folders_{state,jobs,confirm}.rs`. **Modify:** `src/ui/{mod,jobs,confirm,test_support}.rs`, `src/user_folders/mod.rs` (fake re-export), both `.resx`.
- **Create (Task 5):** `src/ui/user_folders_tab.rs`. **Modify:** `src/ui/{mod,shell,polish,home,screenshots}.rs`, `src/ui/kit/{icons,tests}.rs`, both `.resx`.
- **Modify (Task 6):** `src/ui/{originals,history_panel,home,shell,screenshots}.rs`, both `.resx`.
- **Modify (Task 7):** `src/user_folders/mod.rs` (drift test), `docs/registry-reference.md`, `README.md`, `ARCHITECTURE.md`.

---

### Task 1: Engine follow-ups: split `engine.rs`, resolve every folder's junction (model: opus)

**Files:** Create `src/user_folders/steps.rs`; Modify `src/user_folders/engine.rs`, `restore.rs`, `mod.rs`.

**Interfaces — Consumes:** the merged engine. **Produces:** no public name changes (everything stays reachable through `pub use`), plus `pub(super) fn probe_live(api: &dyn FoldersApi, live: &BTreeMap<UfId, String>) -> BTreeMap<UfId, PathFacts>` in `steps.rs` (`probe_if_local` of every live path; a refused form such as UNC gives no entry).

- [ ] **Step 1: Write the failing tests.**
  - `engine.rs` `an_untouched_folder_behind_a_junction_is_seen` (Review Focus 3): `put(Music, r"D:\Link")`, `put_facts(r"D:\Link", Dir, final \\?\D:\Data\Music)`, `add_dir(r"D:\Data\Music")`; Apply Downloads → `Folder(r"D:\Data\Music")` → issues `[Invalid { Downloads, SameAsOther { other: Music } }]`, `sets()` empty, no `.reg`.
  - `restore.rs` `an_untouched_folder_behind_a_junction_blocks_a_restore`: same Music junction; Downloads live `D:\X` with snapshot `D:\Data\Music` (dir) → `Invalid { Downloads, SameAsOther { other: Music } }`, no `Set`.
  - No new progress test (pre-flight F3): the final `(n, n, _)` call is already pinned (`engine.rs` ~750-756 and ~962-970, `restore.rs` ~307-313); the task report cites those pins and confirms they still pass after the split.
- [ ] **Step 2: Run** `cargo test --locked user_folders::` — Expected: the two junction tests FAIL (the untouched Music is never probed). Paste the output.
- [ ] **Step 3: Split.** Move into `steps.rs`, bodies unchanged: `UfOptions`, `UfReport` and its `pub(super)` `push` / `problem` / `failure`, `probe_if_local`, `lock_problem`, `gate`, `read_live`, the written / `after` type, `write_and_read_back`, `forget_and_save`. `engine.rs` keeps `UfFolderScan`, `UfScan`, `scan_user_folders`, `resolve`, `save_store_and_reg`, `apply_user_folders`; `restore.rs` imports from `super::steps`. `mod steps; pub use steps::*;` in `mod.rs`.
- [ ] **Step 4: Probe all six live paths.** Apply step 3 and Restore pass 1 call `probe_live` once on the six live paths (ruling R2 widened, plan call 1); locks still apply only to touched ids; `final_forms` gets every live probe plus the targets (Apply) or the survivors' originals (Restore). Existing tests that pin an exact `calls()` sequence get the extra `Probe` entries; no other test changes.
- [ ] **Step 5: Run** `.\scripts\check.ps1` — Expected: `check: OK`; `engine.rs` and `steps.rs` each under ~400 non-test lines.
- [ ] **Step 6: Commit** — `refactor(user-folders): split engine steps and resolve every folder's junction`.

### Task 2: Pending choices checked like the engine (pure) (model: sonnet)

**Files:** Create `src/user_folders/pending.rs`; Modify `src/user_folders/mod.rs` (`mod pending; pub use pending::*;`).

**Interfaces — Consumes:** `UfScan` (`live`, `default`, `default_error`, `read_error`, `lock`, `folders[id].{live_facts, default_facts, original_facts}`, `places`), `normalize_path`, `same_path`, `check_target`, `check_forms`, `check_overlap`, `final_forms`, `UfContext`, `UfChoice`, `UfRule`, `PathFacts`, `PathKind`.

**Interfaces — Produces:**
- `#[derive(Debug, Clone, PartialEq)] pub struct UfPending { pub choice: UfChoice, pub target: Result<String, UfRule>, pub facts: Option<PathFacts> }` (`target`: the accepted form, ruling R1; `facts`: `None` only when `target` is `Err`).
- `pub fn resolve_pending(scan: &UfScan, id: UfId, choice: UfChoice, probe: &dyn Fn(&str) -> PathFacts) -> Option<UfPending>` (`None` = not a change):
  - `Folder(raw)`: `target = normalize_path(raw)`; `Ok(t)` same as the live path → `None`; else `facts = Some(probe(&t))`.
  - `WindowsDefault`: `scan.default(id)` missing → `target: Err(UfRule::Unreadable(code of default_error))`, no facts; else `target = normalize_path(default)`, `facts = default_facts.clone()` (never calls `probe`); same as live → `None`, **unless** the live probe is `Missing` (carry-over, spec 5.7 vs 5.10: the engine rewrites and creates it).
- `pub fn is_default_choice(scan: &UfScan, id: UfId, p: &UfPending) -> bool`: `WindowsDefault`, or an `Ok` target same as `scan.default(id)` (spec 5.7).
- `pub fn pending_rules(scan: &UfScan, pending: &BTreeMap<UfId, UfPending>) -> BTreeMap<UfId, UfRule>`: per entry, `Err(rule)` → `rule`; `scan.places` `Err(e)` → `Unreadable(e.code)` (ruling R7); else `check_target(id, t, facts, is_default_choice(..), ctx)` with `ctx.live` = every readable live path, `ctx.pending` = the other entries' `Ok` targets, `ctx.finals` = `final_forms` of **all six** `live_facts` plus every entry's facts (carry-over junction item), `ctx.places` = the scan's.
- `pub fn restore_blocker(scan: &UfScan, id: UfId, original: &str) -> Option<UfRule>`: the overlap rule (spec 5.8 step 3, ruling R11) the engine's Restore would report for `id` alone: `normalize_path(original)` (`Err` → `None`, the engine reports it), forms = `check_forms(accepted, original_facts)`, `check_overlap` against every other folder's live path and the live finals; `None` when places are unreadable.

- [ ] **Step 1: Write the failing tests** (scan built by hand: a `UfScan` with the six at `C:\Users\U\<Leaf>`, defaults equal, `dir` facts, places as in `validate.rs` tests):
  - `a_pick_equal_to_the_live_folder_is_no_change`: `Folder(r"c:/users/u/downloads/")` → `None`; `Folder(r"D:\X")` → `Some` with target `D:\X` and the probe's facts; the probe closure is called once.
  - `a_refused_form_stays_pending_with_its_rule`: `Folder(r"\\srv\s")` → `target: Err(NetworkPath)`, `facts: None`, probe not called; `pending_rules` gives `NetworkPath`.
  - `the_default_stays_a_change_when_its_folder_is_missing` (Review Focus 5): live = default with live facts `Missing` → `WindowsDefault` is `Some`, `pending_rules` empty (missing waived, ruling R3); live facts `Dir` → `None`.
  - `a_default_that_cannot_be_read_is_unreadable`: `default: Err(ApiError { code: 0x80070005 })` → `target: Err(Unreadable(0x80070005))`.
  - `pending_rules_see_every_folders_junction` (Review Focus 3): Music live `D:\Link` with final `\\?\D:\Data\Music`, nothing pending for Music; Downloads `D:\Data\Music` → `SameAsOther { other: Music }`.
  - `pending_targets_meet_each_other`: Music and Videos both pending `D:\M` → each `SameAsOther`; a swap of live paths → each refused.
  - `unreadable_places_mark_every_choice` (ruling R7): `places: Err(code 5)` → every entry `Unreadable(5)`.
  - `restore_blocker_names_the_folder_in_the_way`: Videos live `C:\Users\U\Music2`, Music original `C:\Users\U\Music2` → `Some(SameAsOther { other: Videos })`; an original no other folder uses → `None`.
- [ ] **Step 2: Run** `cargo test --locked user_folders::pending` — Expected: FAIL (module missing). Paste the output.
- [ ] **Step 3: Implement** `pending.rs` (pure, no I/O, under ~400 lines).
- [ ] **Step 4: Run** `.\scripts\check.ps1` — Expected: `check: OK`.
- [ ] **Step 5: Commit** — `feat(user-folders): check pending choices like the engine`.

### Task 3: Translated engine messages (model: sonnet)

**Files:** Modify `src/i18n/messages.rs`, `src/i18n/tests.rs`, `src/user_folders/issues.rs`, both `.resx`.

**Interfaces — Produces (`messages.rs`):** `uf_title(tr, UfId)`, `uf_description(tr, UfId)`, `uf_rule(tr, UfRule)`, `uf_problem(tr, &UfProblem)`, `uf_failure(tr, &UfFailure)`, `uf_issue(tr, &UfIssue)`, all `-> String`, shaped like the `ak_*` ones; `history_module` maps `"User folders"` → `history.module.user_folders`. Every code through `crate::user_folders::code_text`; `TooLong` formats `MAX_PATH_UNITS` into `uf.rule.too_long` (carry-over), and `english_rule(TooLong)` formats it too (`"The path is too long ({MAX_PATH_UNITS} characters at most)"`, same text as today). Unknown keys (`UnknownSetting`, `NoOriginal`) name the folder by `uf_title` when `UfId::from_key` knows it, else the raw key.

| Key | English | French |
|---|---|---|
| `uf.title.<id>` (catalog order) | Desktop / Documents / Downloads / Music / Pictures / Videos | Bureau / Documents / Téléchargements / Musique / Images / Vidéos |
| `uf.desc.<id>` | Where Windows keeps the files on your desktop / Where Windows saves your documents / Where Windows saves your downloads / Where Windows keeps your music / Where Windows keeps your pictures and screenshots / Where Windows keeps your videos | Où Windows range les fichiers de votre bureau / Où Windows enregistre vos documents / Où Windows enregistre vos téléchargements / Où Windows range votre musique / Où Windows range vos images et captures d'écran / Où Windows range vos vidéos |
| `uf.rule.empty` / `.not_absolute` / `.network_path` / `.relative_component` / `.trailing_space_or_dot` / `.too_long` | the English of `english_rule` (`.too_long`: The path is too long ({0} characters at most)) | Choisissez un dossier / Utilisez un chemin complet qui commence par une lettre de lecteur / Les chemins réseau ne sont pas pris en charge / Le chemin ne doit pas contenir de parties . ou .. / Un nom de dossier ne doit pas finir par un espace ou un point / Le chemin est trop long ({0} caractères au plus) |
| `uf.rule.missing` / `.not_a_directory` / `.not_fixed_drive` / `.drive_root` / `.profile_root` / `.system_location` / `.inside_onedrive` / `.unreadable` | as `english_rule` (`.unreadable`: …(error {0})) | Le dossier n'existe pas / Ce chemin n'est pas un dossier / Le dossier doit être sur un disque local fixe / Un lecteur entier ne peut pas être utilisé / Le dossier du profil lui-même ne peut pas être utilisé / Les dossiers de Windows et des programmes ne peuvent pas être utilisés / OneDrive gère les dossiers qu'il contient / Windows n'a pas pu vérifier le dossier (erreur {0}) |
| `uf.rule.same_as_other` / `.inside_other` / `.contains_other` | Same folder as {0} / Inside the {0} folder / Contains the {0} folder | Même dossier que {0} / Dans le dossier {0} / Contient le dossier {0} |
| `uf.problem.invalid` / `.unknown` / `.no_original` | {0}: {1} / {0} is a folder this version of WinTune does not know. / {0}: no original location is saved. | {0} : {1} / {0} est un dossier que cette version de WinTune ne connaît pas. / {0} : aucun emplacement d'origine n'est enregistré. |
| `uf.problem.unreadable` + `uf.read.folder` / `.default` / `.places` | Windows could not read {0} (error {1}). + the {0} folder / the default of the {0} folder / the system folders | Windows n'a pas pu lire {0} (erreur {1}). + le dossier {0} / l'emplacement par défaut du dossier {0} / les dossiers système |
| `uf.problem.wrong_account` / `.account_unknown` | WinTune runs as {0}, but {1} is signed in. User folders would be changed for the wrong account. / WinTune cannot tell which account is signed in ({0}), so it does not change user folders. | WinTune s'exécute en tant que {0}, mais c'est {1} qui a ouvert la session. Les dossiers personnels seraient modifiés pour le mauvais compte. / WinTune ne peut pas savoir quel compte a ouvert la session ({0}) : il ne modifie donc pas les dossiers personnels. |
| `uf.problem.policy_blocked` / `.policy_unknown` | Your organization doesn't allow changing these folders. / WinTune couldn't read your organization's folder policy (error {0}), so changes are blocked. | Votre organisation ne permet pas de modifier ces dossiers. / WinTune n'a pas pu lire la stratégie de votre organisation sur les dossiers (erreur {0}) : les changements sont bloqués. |
| `uf.problem.managed_policy` / `.managed_onedrive` / `.managed_network` | {0}: your organization keeps this folder in OneDrive. / {0}: OneDrive backs up this folder. / {0}: this folder is on a network location. | {0} : votre organisation garde ce dossier dans OneDrive. / {0} : OneDrive sauvegarde ce dossier. / {0} : ce dossier est sur un emplacement réseau. |
| `uf.problem.not_saved` / `.original_missing` | Nothing applied: the originals or the .reg backup could not be saved ({0}). / {0}: The original folder no longer exists: {1}. Choose Windows default instead. | Rien n'a été appliqué : les emplacements d'origine ou la sauvegarde .reg n'ont pas pu être enregistrés ({0}). / {0} : le dossier d'origine n'existe plus : {1}. Choisissez plutôt l'emplacement par défaut de Windows. |
| `uf.failure.set` / `.not_created` / `.unverified` / `.mismatch` / `.store` | {0}: Windows refused the change (error {1}). / {0}: Windows could not create the default folder (error {1}). / {0}: WinTune could not read the location back (error {1}). / {0}: Windows kept {1} instead of {2}. / The change was made, but the saved originals could not be updated: {0} | {0} : Windows a refusé le changement (erreur {1}). / {0} : Windows n'a pas pu créer le dossier par défaut (erreur {1}). / {0} : WinTune n'a pas pu relire l'emplacement (erreur {1}). / {0} : Windows a gardé {1} au lieu de {2}. / Le changement est fait, mais les emplacements d'origine n'ont pas pu être mis à jour : {0} |
| `history.module.user_folders` | User folders | Dossiers personnels |

Slash rows are one key per name, EN and FR in the same order.

- [ ] **Step 1: Write the failing test** `every_user_folders_message_translates_in_every_shipped_language` in `src/i18n/tests.rs` (shaped like the Accessibility keys one): six unique `uf_title`, French titles exactly those of spec 5.1; every `UfRule`, `UfProblem`, `UfFailure` variant non-empty in each language and containing its arguments (folder title, path, other folder's title, `code_text` of `0x80070005` → `"0x80070005"`, `13` → `"13"`); `uf_rule(TooLong)` contains `MAX_PATH_UNITS.to_string()`; `UnknownSetting("nope")` contains `nope`, `NoOriginal("music")` contains the Music title; `history_module(tr, "User folders") == tr.t("history.module.user_folders")`.
- [ ] **Step 2: Run** `cargo test --locked i18n` — Expected: FAIL. Paste the output.
- [ ] **Step 3: Implement** the functions and every key above in both files.
- [ ] **Step 4: Run** `.\scripts\check.ps1` — Expected: `check: OK` (`shipped_translations_are_complete`, `…same_placeholders…` included).
- [ ] **Step 5: Commit** — `feat(user-folders): translated folder titles and engine messages`.

### Task 4: App state, scan, jobs and confirmations (model: opus)

**Files:** Create `src/ui/user_folders_state.rs`, `src/ui/user_folders_jobs.rs` (an `impl WinTuneApp` block), `src/ui/user_folders_confirm.rs`; Modify `src/ui/mod.rs`, `jobs.rs`, `confirm.rs`, `test_support.rs`, `src/user_folders/mod.rs`, both `.resx`.

**Interfaces — Consumes:** Tasks 1-3; Accessibility keys as the model (`accessibility_keys_state.rs`, `start_ak_apply` / `run_ak_apply` / `spawn_ak_job` / `finish_ak_job` in `jobs.rs`, `request_restore_accessibility_keys` in `confirm.rs`); `scan_user_folders`, `apply_user_folders`, `restore_user_folders`, `UfOptions`, `UfReport { report, issues, done }`, `load_uf_store`, `default_uf_store_path`, `ShellFolders`.

**Interfaces — Produces:**
- **`src/user_folders/mod.rs`:** `#[cfg(test)] pub(crate) use fake::*;` (carry-over; `store::test_support` stays private: no UI test uses its `Fixture`, plan call 3).
- **`AppEnv`** gains `folders: Arc<dyn FoldersApi>` (`Arc::new(ShellFolders)`), `uf_store_path: PathBuf` (`default_uf_store_path()`), `pick_folder: Arc<dyn Fn(Option<&Path>) -> Option<PathBuf> + Send + Sync>` (real: `rfd::FileDialog::new()`, `.set_directory(start)` when given, `.pick_folder()`). Account and `.reg` source reuse `input_account` and `mk_reg_source` (spec 5.11).
- **`TempIcons`** gains `folders: Arc<FakeFolders>` + `fake_folders()`, `dir/user-folders-backups.json`, a picker answer `set_picked(Option<PathBuf>)` and `pick_starts() -> Vec<Option<PathBuf>>` (what the page passed). Free `pub(super) fn run_until_uf_scanned(app, ctx)` next to `run_until_ak_scanned`.
- **`WinTuneApp` fields:** `uf_store: UfBackupStore`, `uf_store_error: Option<LoadError>`, `uf_scan: Option<UfScan>`, `uf_scan_job: Option<BackgroundJob<UfScan>>`, `uf_scan_needed: bool`, `uf_pending: BTreeMap<UfId, UfPending>`. `boot` calls `reload_uf_store()` and `request_uf_scan()`; `ui()` calls `pump_uf_scan(ctx)` after `pump_ak_scan`. `ReportKind::{AppliedUserFolders, RestoredUserFolders}` with their `show_report` arms (count = `report.succeeded.len()`, `_one` by `tr.plural`).
- **`user_folders_state.rs`:**
  - `reload_uf_store`, `request_uf_scan`, `pump_uf_scan(ctx)` like Accessibility keys' (never while busy; the job clones `uf_store` and calls `scan_user_folders(&*env.folders, &store, &user, &*env.input_account)`; panic → toast `uf.scan_failed`). Adopting a scan: `WindowsDefault` entries are re-resolved from the new scan; entries on a locked row (`uf_row_locked`) or no longer a change are dropped (spec 5.10, the Accessibility keys R6 pattern). Picked-folder facts are kept from the pick.
  - `uf_policy_text(&self) -> Option<String>`: policy `Ok` with `personal_dir_change_disabled` → `uf_problem(PolicyBlocked)`; `Err(e)` → `uf_problem(PolicyUnknown(e.code))`.
  - `uf_row_locked(&self, id) -> bool`: no scan, `read_error(id)`, `scan.lock(id)`, or `uf_policy_text()` is `Some`. A locked row offers no choice (carry-over: the engine's resolve-stage refusal would hide the lock).
  - `uf_shown(&self, id) -> Option<String>` (pending accepted target, the raw folder for a refused pick, else live); `uf_shown_is_dir(id) -> bool`.
  - `set_uf_wanted(&mut self, id, choice: UfChoice)`: nothing when locked; else `resolve_pending(scan, id, choice, &|p| self.env.folders.probe(p))`, `None` removes, `Some` inserts.
  - `pick_uf_folder(&mut self, id)`: `(self.env.pick_folder)(start)` with `start` = the shown path when `uf_shown_is_dir`; `Some(p)` → `set_uf_wanted(id, Folder(p.to_string_lossy().into()))`; `None` → nothing.
  - `uf_row_rule(&self, id) -> Option<UfRule>` and `uf_any_invalid()` (from `pending_rules`); `uf_restore_blocker(&self, id) -> Option<UfRule>` (from `restore_blocker` with this user's stored original).
  - `uf_changes(&self) -> Vec<UfChange>`: empty before a scan, when `!account_ok()` or `uf_policy_text()` is `Some`; else each unlocked entry with an `Ok` target, catalog order, choice `Folder(target)` or `WindowsDefault`. `uf_pending_count()`, `discard_uf_changes()`, `uf_slot_name(key) -> String` (`uf_title`, else the raw key).
- **`user_folders_jobs.rs`:** `pub(super) struct UfOutcome { report: UfReport, store: UfBackupStore, restored: bool }`; `uf_blocked_reason()` (store error, `tweaks.blocked`); `start_uf_apply(ctx)`: busy → blocked → invalid (`uf.apply_blocked_invalid`) → no changes → **always** `request_apply_user_folders()` (spec 5.6); `run_uf_apply(ctx)`: the same checks again, recomputes `uf_changes()`, spawns (Review Focus 1); `start_uf_restore(ctx, ids: Vec<String>)`; private `spawn_uf_job` (as `spawn_ak_job`); `pub(super) fn finish_uf_job(outcome)`: store; a clean Apply clears `uf_pending`, otherwise (partial Apply or Restore) removes each `done` id; toast with `uf_issue`; History `("User folders", "Apply" | "Restore")` with the English report.
- **`jobs.rs`:** `RunningJob::UserFolders { job: BackgroundJob<UfOutcome>, restore: bool }` in every arm (`job.apply_user_folders` / `job.restore_user_folders`, `job.name.*`, history label, progress, poll), `Finished::UserFolders(UfOutcome)` → `finish_uf_job`; panic branch `reload_uf_store()`; finish block `request_uf_scan()`.
- **`user_folders_confirm.rs`** + **`confirm.rs`** (`ConfirmAction::ApplyUserFolders` → `run_uf_apply`; `ConfirmAction::RestoreUserFolders(Vec<String>)` → `start_uf_restore`):
  - `pub(super) fn request_apply_user_folders(&mut self)`: title `uf.confirm.title_one` / `uf.confirm.title` by `tr.is_one(n)`; message, lines joined `"\n"`: per change in catalog order `uf.confirm.line` (title, live, target), plus `" "` + `uf.confirm.default` for a default choice (`is_default_choice`) and `" "` + `uf.confirm.will_create` when its facts are `Missing`; blank line; `uf.confirm.files_stay`; `uf.confirm.open_programs`; `uf.confirm.desktop` when Desktop changes. Button `uf.confirm.button`. Cancel writes nothing and keeps pending.
  - `pub(super) fn request_restore_user_folders(&mut self, ids: Vec<String>)`: empty → nothing; title `uf.confirm.restore_title_one` / `uf.confirm.restore_title` by distinct count; per id in catalog order (unknown keys first, raw) `uf.confirm.line` (name, live or `uf.unknown_location`, original or `uf.unknown_location`); for each id with `uf_restore_blocker` `Some(rule)`, `uf.confirm.restore_blocked` (title, other folder's title) (carry-over: the swap-back explanation); then `files_stay`, `open_programs`. Button `uf.confirm.restore_button`.

| Key | English | French |
|---|---|---|
| `job.apply_user_folders` / `job.restore_user_folders` | Changing user folders… / Restoring user folders… | Modification des dossiers personnels… / Restauration des dossiers personnels… |
| `job.name.apply_user_folders` / `job.name.restore_user_folders` | Changing user folders / Restoring user folders | La modification des dossiers personnels / La restauration des dossiers personnels |
| `report.applied_user_folders` / `_one` | {0} folders changed / {0} folder changed | {0} dossiers modifiés / {0} dossier modifié |
| `report.restored_user_folders` / `_one` | {0} folders restored / {0} folder restored | {0} dossiers restaurés / {0} dossier restauré |
| `uf.scan_failed` / `uf.apply_blocked_invalid` / `uf.unknown_location` | Could not read the folder locations: {0} / Fix the folders marked in red first / unknown location | Impossible de lire l'emplacement des dossiers : {0} / Corrigez d'abord les dossiers en rouge / emplacement inconnu |
| `uf.confirm.title` / `.title_one` / `.restore_title` / `.restore_title_one` | Change {0} folders? / Change {0} folder? / Restore {0} folders? / Restore {0} folder? | Modifier {0} dossiers ? / Modifier {0} dossier ? / Restaurer {0} dossiers ? / Restaurer {0} dossier ? |
| `uf.confirm.line` / `.default` / `.will_create` | {0}: {1} → {2} / (Windows default) / (Windows will create it) | {0} : {1} → {2} / (emplacement par défaut de Windows) / (Windows le créera) |
| `uf.confirm.files_stay` / `.open_programs` | Files already in the old folders stay there. WinTune does not move, copy or delete any file. / Programs that are open may keep using the old folders until you restart them. | Les fichiers déjà présents dans les anciens dossiers y restent. WinTune ne déplace, ne copie et ne supprime aucun fichier. / Les programmes ouverts peuvent continuer à utiliser les anciens dossiers jusqu'à leur redémarrage. |
| `uf.confirm.desktop` | Your desktop will show the new folder. Shortcuts and files on your desktop now stay in the old folder. | Votre bureau affichera le nouveau dossier. Les raccourcis et fichiers actuellement sur le bureau restent dans l'ancien dossier. |
| `uf.confirm.button` / `.restore_button` / `.restore_blocked` | Change folders / Restore folders / {0} cannot go back yet: {1} is in the way. Move {1} somewhere else first, then restore {0}. | Modifier les dossiers / Restaurer les dossiers / {0} ne peut pas encore revenir : {1} occupe cet emplacement. Déplacez d'abord {1} ailleurs, puis restaurez {0}. |

- [ ] **Step 1: Write the failing tests** (through `TempIcons`, `fake_folders()`):
  - `user_folders_state.rs`: `the_scan_runs_in_background_and_waits_for_jobs` (`hold_job`, `request_uf_scan`, frames → no `Get` call; release → six `Get`s); `picking_the_current_folder_or_cancelling_is_not_a_change` (Review Focus 2: `set_picked(Some(r"c:\users\demo\DOWNLOADS\"))` → `uf_pending` empty; `set_picked(None)` → empty and no `Probe` added after the pick (compare `calls().len()` before and after; the scan already probed, pre-flight F7); `add_dir(r"D:\Dl")` + pick → pending, `pick_starts()` == `[Some(r"C:\Users\Demo\Downloads"), …]`); `an_invalid_pick_shows_its_rule` (`put_facts(r"F:\X", NotProbed drive 2)` → `uf_row_rule(Downloads) == Some(NotFixedDrive)`, `uf_any_invalid()`); `a_locked_row_takes_no_choice` (Pictures live in a OneDrive place → `set_uf_wanted` and `pick_uf_folder` leave it unpending; `set_policy(Ok(disabled))`, rescan → every pending choice dropped, `uf_changes()` empty); `a_scan_drops_choices_it_locks_or_already_matches` (pending Music `D:\M`, then `put(Music, r"D:\M")`, rescan → dropped; pending Videos, then Videos made network `\\srv\v`, rescan → dropped); `changes_are_empty_before_the_first_scan_and_for_the_wrong_account`.
  - `user_folders_jobs.rs`: `a_user_folders_apply_asks_writes_logs_and_clears_pending` (pending Downloads → `D:\Dl`; `start_uf_apply` → `pending_confirm.action == ApplyUserFolders`, `sets()` empty; `resolve_confirm(ctx, true)`, `run_until_idle` → `sets() == [(Downloads, r"D:\Dl")]`, snapshot, History `("User folders", "Apply")` without errors, a `-user-folders.reg`, `uf_pending` empty); `cancel_writes_nothing_and_keeps_pending`; `a_change_while_the_confirmation_is_open_writes_nothing` (Review Focus 1, French UI: confirm open; `put(Music, r"D:\Dl")`, NO rescan; confirm → engine refuses: no `Set`, no `.reg`, pending Downloads kept, toast contains "Téléchargements : Même dossier que Musique"); `a_rescan_while_the_confirmation_is_open_refuses_on_the_page` (same, then `request_uf_scan`, `run_until_uf_scanned` before confirming → toast `uf.apply_blocked_invalid`, `uf_row_rule(Downloads) == Some(SameAsOther { other: Music })`, no `Set`, no `.reg`, pending kept); `a_partial_apply_keeps_only_the_failed_choice` (`fail_set(Desktop)`, Desktop and Music pending → Music dropped, Desktop kept); `a_swap_back_takes_two_restores` (Review Focus 4: snapshots Music `C:\Users\Demo\Music`, Videos `C:\Users\Demo\Videos`; live Music `C:\Users\Demo\Videos`, Videos `C:\Users\Demo\Music`; restore both → confirmation contains `uf.confirm.restore_blocked` for both; confirm → `sets()` empty, two `Invalid … SameAsOther` issues; then Videos → `D:\Tmp` applied, restore Music, restore Videos → both originals back, store empty); `an_unreadable_store_blocks_apply_and_restore`; `a_restore_as_the_wrong_account_is_refused`; `a_panicking_user_folders_job_is_logged_and_reloads_the_store` (each shaped like its Accessibility keys twin).
  - `user_folders_confirm.rs`: `the_apply_confirmation_lists_old_and_new` (Documents → `D:\Docs` and Desktop → `WindowsDefault` with a missing default: lines in catalog order, `(Windows default) (Windows will create it)` on Desktop, the files sentence, the open-programs sentence, the Desktop sentence; Documents alone → no Desktop sentence; title `_one` for one change); `the_restore_confirmation_names_unknown_keys_raw`.
- [ ] **Step 2: Run** `cargo test --locked user_folders_` — Expected: FAIL. Paste the output.
- [ ] **Step 3: Implement**, with every key above in both `.resx`. Temporary `expect(dead_code)` exactly where clippy reports dead code, each reason naming Task 5 or Task 6 (pre-flight F4; likely: `pick_uf_folder`, `discard_uf_changes`, `uf_pending_count`, `uf_shown`, `uf_shown_is_dir`, `uf_row_rule`, `request_restore_user_folders`, `AppEnv::pick_folder`; never an `expect` the compiler does not need). `jobs.rs`'s private `repaint` becomes `pub(super)` so `spawn_uf_job` can use it (pre-flight F5, the one allowed non-variant change there).
- [ ] **Step 4: Run** `.\scripts\check.ps1` — Expected: `check: OK`; `jobs.rs` grew by variants and arms only.
- [ ] **Step 5: Commit** — `feat(user-folders): scan job, pending choices, apply and restore jobs with confirmations`.

### Task 5: The User folders page, nav and icon (model: sonnet)

**Files:** Create `src/ui/user_folders_tab.rs`; Modify `src/ui/mod.rs` (`ActiveTab::UserFolders` after `AccessibilityKeys`, `ALL: [ActiveTab; 15]`, `history_module` → `Some("User folders")`, `owns_action_bar`, dispatch), `src/ui/shell.rs` (nav item after Accessibility keys with `Icon::UserFolders`; `open_page` reloads the uf store when not busy and requests a scan on a page change; search list `(ActiveTab::UserFolders, "uf.search")`; the French test; the minimum-size nav label list), `src/ui/polish.rs` (`search_box_id` → `"search_user_folders"`), `src/ui/home.rs` (`tile_title` arm only), `src/ui/screenshots.rs` (`slug` arm `"user-folders"` only), `src/ui/kit/{icons,tests}.rs`, both `.resx`.

**Interfaces — Consumes:** Task 4 state and jobs; `polish::{title_matches, note_line, secondary_line}`; kit `page_header`, `section`, `SettingRow::show_with_note`, `path_label`, `pill`, `overflow_slot` / `overflow_menu_in` / `MenuItem`, `banner`, `secondary_button`; `page_action_bar`; `messages::{pending, uf_*}`.

**Interfaces — Produces:**
- `Icon::UserFolders = '\u{E8F1}'` (Library), `'\u{E838}'` (FolderOpen) if `every_glyph_exists_in_both_icon_fonts` rejects it (plan call 11); `Icon::ALL: [Icon; 30]`, `icon_ordinal` `UserFolders => 29`.
- `pub(super) fn show_user_folders_tab(&mut self, ctx)`.
- `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub(super) enum UfMenuAction { RestoreOriginal, WindowsDefault, OpenFolder, OpenOldFolder }` and `pub(super) fn uf_menu(&self, id: UfId) -> Vec<(UfMenuAction, String, Option<String>)>` (label, disabled reason), in this order: `RestoreOriginal` (snapshot only; label `tweaks.restore_original`; disabled: `uf_control_disabled_reason`, original probe not `Dir` → `uf.original_missing`, `uf_restore_blocker` `Some` → `uf.restore_blocked` with the other folder's title); `WindowsDefault` (label `uf.windows_default` with the default path or `uf.unknown_location`; disabled: control reason, default read error → `uf_problem(Unreadable { Default(id) })`, the shown path (`uf_shown`, spec 5.7, pre-flight F9) same as the default → `uf.default_same`, except when nothing is pending and the live probe is `Missing` (plan call 5)); `OpenFolder` (disabled when the live read failed or its probe is `Missing` → `uf.pill.missing`); `OpenOldFolder` (snapshot only; disabled when its probe is not `Dir` → `uf.original_missing`). Clicks: `request_restore_user_folders(vec![key])`, `set_uf_wanted(id, WindowsDefault)`, `(env.open_folder)(live)`, `(env.open_folder)(original)`.
- `pub(super) fn uf_control_disabled_reason(&self, id) -> Option<String>`: `busy_or_blocked(&self.uf_store_error)`, `uf_policy_text()`, the read error (`uf_problem(Unreadable { Folder(id) })`), the lock (`uf_problem(ManagedByOneDrive / ManagedNetwork)`).
- `pub(super) fn uf_row_note(&self, id) -> Option<String>` (plan call 12, first that applies): OneDrive lock not by policy → `uf.note.onedrive`; network lock → `uf.note.network`; pending → `uf.now` (live), plus `" · "` + `uf_rule` text when `uf_row_rule` is `Some`; live probe `Missing` → `uf.note.missing` (title); snapshot whose key differs from live → `uf.files_stay`.
- Page (spec 5.12): `page_header` with `uf.subtitle`, then `uf.header_note`, the search box (Ctrl+F, title filter, `uf.no_match`). `uf.scanning` until the first scan. Wrong account: error `banner` with `uf_problem(account_problem(..))` replaces the section. Policy: warning `banner` with `uf_policy_text()` above read-only rows. Section `uf.section.folders`, six rows (`uf_title`, `uf_description`, note `uf_row_note`): trailing `…` menu, Change… (`uf.change`, disabled with `uf_control_disabled_reason`), `path_label(uf_shown)`, pills `uf.pill.not_applied` (pending), `uf.pill.missing` (live `Missing`), `uf.pill.managed` / `uf.pill.onedrive` / `uf.pill.network` (lock). Action bar: `messages::pending(tr, n)` or `uf.up_to_date`; Discard; Apply → `start_uf_apply`, disabled with the first of: busy, `uf_blocked_reason`, account text, `uf_policy_text`, the first `read_error(id)` in catalog order → `uf_problem(Unreadable { Folder(id), .. })` (pre-flight F8: the engine refuses every Apply then, spec 5.5 step 3), places `Err(e)` → `uf_rule(Unreadable(e.code))` (ruling R7), `uf.apply_blocked_invalid`, `uf.nothing_to_apply`.

| Key | English | French |
|---|---|---|
| `nav.user_folders` / `uf.section.folders` | User folders / Folders | Dossiers personnels / Dossiers |
| `uf.subtitle` | Desktop, Documents, Downloads, Music, Pictures and Videos: where Windows keeps them, each with an undo. | Bureau, Documents, Téléchargements, Musique, Images et Vidéos : où Windows les range, chacun avec une annulation. |
| `uf.header_note` | WinTune changes where Windows keeps these folders. It never moves your files: files already in a folder stay where they are. Programs that are open may keep using the old folder until you restart them. | WinTune change l'endroit où Windows range ces dossiers. Il ne déplace jamais vos fichiers : les fichiers déjà présents dans un dossier y restent. Les programmes ouverts peuvent continuer à utiliser l'ancien dossier jusqu'à leur redémarrage. |
| `uf.search` / `uf.scanning` / `uf.no_match` | Search folders / Reading your folder locations… / No folder matches your search. | Rechercher un dossier / Lecture de l'emplacement de vos dossiers… / Aucun dossier ne correspond à votre recherche. |
| `uf.change` / `uf.now` / `uf.files_stay` | Change… / Now: {0} / Files already in the old folder stay there. | Modifier… / Actuellement : {0} / Les fichiers déjà présents dans l'ancien dossier y restent. |
| `uf.original_missing` / `uf.restore_blocked` | The original folder no longer exists / {0} is in the way. Move {0} somewhere else first, then restore. | Le dossier d'origine n'existe plus / {0} occupe cet emplacement. Déplacez d'abord {0} ailleurs, puis restaurez. |
| `uf.windows_default` / `uf.default_same` | Windows default ({0}) / Already at the Windows default | Emplacement par défaut de Windows ({0}) / Déjà à l'emplacement par défaut de Windows |
| `uf.open_folder` / `uf.open_old_folder` | Open folder / Open old folder | Ouvrir le dossier / Ouvrir l'ancien dossier |
| `uf.pill.not_applied` / `.missing` / `.managed` / `.onedrive` / `.network` | Not applied / Folder missing / Managed by your organization / Backed up by OneDrive / On a network location | Non appliqué / Dossier introuvable / Géré par votre organisation / Sauvegardé par OneDrive / Sur un emplacement réseau |
| `uf.note.missing` / `.onedrive` / `.network` | Windows keeps {0} in a folder that no longer exists. Programs that save here may fail. / To move it, stop its backup in OneDrive: Settings > Sync and backup > Manage backup. / Change it with the tools your organization provides. | Windows range {0} dans un dossier qui n'existe plus. Les programmes qui y enregistrent peuvent échouer. / Pour le déplacer, arrêtez sa sauvegarde dans OneDrive : Paramètres > Synchroniser et sauvegarder > Gérer la sauvegarde. / Modifiez-le avec les outils fournis par votre organisation. |
| `uf.up_to_date` / `uf.nothing_to_apply` | All changes applied / Nothing to apply | Tous les changements sont appliqués / Rien à appliquer |

- [ ] **Step 1: Write the failing tests** (`user_folders_tab.rs`, `TempIcons`, `run_until_uf_scanned`):
  - `the_page_draws_six_rows_in_catalog_order` (titles with increasing `y`, in EN and FR).
  - `a_pick_becomes_pending_with_now_and_not_applied`: `set_picked(D:\Dl)` + click Change… on Downloads → `uf.now` with the live path, "Not applied" drawn, `pick_starts()` last `Some(live)`.
  - `an_invalid_pick_disables_apply_with_its_rule`: the rule text drawn under the row; Apply's hover `uf.apply_blocked_invalid`.
  - `apply_opens_the_confirmation` (click Apply → `pending_confirm` `ApplyUserFolders`).
  - `the_missing_pill_and_note`: `put(Videos, r"E:\Videos")` (unknown → `Missing`) → `uf.pill.missing`, `uf.note.missing`; Change… enabled; Open folder disabled.
  - `the_three_locks_disable_their_controls`: Pictures in OneDrive → `uf.pill.onedrive` + `uf.note.onedrive`; with `kfm_block_opt_out` → `uf.pill.managed`; Music `\\srv\m` → `uf.pill.network`; each row: Change… and `WindowsDefault`, `RestoreOriginal` disabled, `OpenFolder` kept.
  - `the_policy_and_account_banners`: policy set → banner and every Change… disabled; policy `Err` → `uf.problem.policy_unknown` text; account `Different` → banner with both names, no row title.
  - `windows_default_disabled_cases`: same as live → `uf.default_same`; `fail_default` → error hover; and `windows_default_is_offered_for_a_missing_default_folder` (Review Focus 5: live = default, live `Missing` → enabled; choosing it then Apply → one `Create`).
  - `restore_and_open_old_folder_follow_the_snapshot`: no snapshot → no `RestoreOriginal`, no `OpenOldFolder`; snapshot missing → both disabled with `uf.original_missing`; existing → enabled, `OpenOldFolder` → `opened_folders()` ends with the original; `OpenFolder` → the live path.
  - `the_files_stay_note_shows_after_a_change`; `ctrl_f_focuses_the_user_folders_search`; `search_filters_rows_by_title` ("dow" → only Downloads); `the_page_shows_the_loading_line_until_the_first_scan`; `opening_the_page_requests_a_scan`.
  - `kit/tests.rs`: `icon_ordinal` `UserFolders => 29`; `Icon::ALL.len() == 30`; the two glyph tests cover it (distinct from `Icon::Folder`).
  - `shell.rs`: `shell_pages_draw_no_english_only_text_in_french` draws the page with a pending choice, an invalid pick, a missing row, the three locks, an open `…` menu, then the policy banner, `uf_scan = None`, account `Different` and `Unknown`; add the new keys and six titles to its positive list; `"nav.user_folders"` in the minimum-size nav test; `french_search_hints_fit_their_box` covers `uf.search`.
- [ ] **Step 2: Run** `cargo test --locked user_folders_tab` and `cargo test --locked kit::` — Expected: FAIL. Paste the output.
- [ ] **Step 3: Implement**; add `uf_search: String` to `WinTuneApp` and `with_config` like `ak_search` (pre-flight F6); fix every non-exhaustive `match` on `ActiveTab` and `Icon`; remove the Task 4 `expect(dead_code)` attributes the page now uses. If the tab file passes ~400 non-test lines, move `uf_menu` / `uf_row_note` into `user_folders_state.rs`.
- [ ] **Step 4: Run** `.\scripts\check.ps1` — Expected: `check: OK`, `every_tab_renders_without_panicking` over 15 tabs.
- [ ] **Step 5: Commit** — `feat(user-folders): User folders page with locks, Windows default and folder picker`.

### Task 6: Saved originals, History filter, Home tile and screenshots (model: sonnet)

**Files:** Modify `src/ui/originals.rs`, `history_panel.rs`, `home.rs`, `shell.rs` (`open_page(History)` reloads the uf store; the French test), `screenshots.rs`, both `.resx`.

**Interfaces — Consumes:** Tasks 4-5 (`uf_store`, `uf_slot_name`, `request_restore_user_folders`, `set_uf_wanted`, `start_uf_apply`, `run_until_uf_scanned`, `ActiveTab::UserFolders`, `Icon::UserFolders`).

**Interfaces — Produces:**
- **Saved originals:** `OriginalsModule::UserFolders` after `AccessibilityKeys` (title `history.module.user_folders`); one row per `uf_store.own_backups(user)`: title `uf_slot_name(key)`, description `uf.original_desc` (path, timestamp). `RestoreRequest::UserFolders(Vec<String>)` → `request_restore_user_folders`; "Restore all" passes every key; unknown keys listed raw, Restore enabled; unreadable store → `originals.unreadable`.
- **History filter:** `HistoryFilter::UserFolders` matches `"User folders"`; chip after Accessibility keys (`labels[11]`).
- **Home tile:** `ModuleSummary { page: UserFolders, icon: Icon::UserFolders, status: home.user_folders_status(_one) with own_backups(user).len(), drift: 0 }` after the Accessibility keys tile.
- **Screenshots (spec 7.3, plan call 9):** `seed()`, after the Accessibility keys apply: `request_uf_scan` + `run_until_uf_scanned` first (pre-flight F2: without a scan every row is locked and nothing applies), `add_dir(r"D:\Downloads")`, `set_uf_wanted(Downloads, Folder(D:\Downloads))`, `start_uf_apply`, `resolve_confirm(ctx, true)`, `run_until_idle`, then assert the Downloads snapshot `C:\Users\Demo\Downloads` exists (a silent no-op seed must fail loudly); then `add_dir(r"C:\Users\Demo\OneDrive\Pictures")` and `put(Pictures, r"C:\Users\Demo\OneDrive\Pictures")` (so the row is OneDrive-locked, not also "Folder missing"), `set_places` with `C:\Users\Demo\OneDrive` as the OneDrive folder, `put(Videos, r"E:\Videos")` (missing), `add_dir(r"D:\Documents")`, `add_dir(r"D:\Desktop")`. `add_pending_changes`: `set_uf_wanted(Documents, Folder(D:\Documents))`. `Extra::UserFoldersConfirm` and the shot `(UserFolders, "en-light-user-folders-confirm", light, "en", WINDOW_SIZE)`, placed before the shot a test requires to stay last: `set_uf_wanted(Desktop, Folder(D:\Desktop))`, `start_uf_apply`, note when no confirmation opened; `Driver::setup` also does `app.uf_pending.remove(&UfId::Desktop)`; `busy()` adds `uf_scan_needed || uf_scan_job.is_some()`.

| Key | English | French |
|---|---|---|
| `uf.original_desc` | Original: {0}, saved on {1} | Emplacement d'origine : {0}, enregistré le {1} |
| `home.user_folders_status` / `_one` | {0} folders changed by WinTune / {0} folder changed by WinTune | {0} dossiers modifiés par WinTune / {0} dossier modifié par WinTune |

- [ ] **Step 1: Write the failing tests:**
  - `originals.rs`: `a_user_folder_original_is_listed_and_restored` (apply Downloads → `D:\Dl`; row "Downloads", description contains `C:\Users\Demo\Downloads`; Restore, confirm, `run_until_idle` → live back, group gone); `an_unknown_user_folder_is_listed_by_its_raw_key` (`saved_games`); `an_unreadable_user_folders_store_shows_a_banner`.
  - `history_panel.rs`: `the_user_folders_filter_shows_only_its_operations`.
  - `home.rs`: `the_user_folders_tile_counts_snapshots` (two → "2 folders changed by WinTune", one → `_one`; click opens `UserFolders`; tile follows Accessibility keys').
  - `shell.rs`: the French test shows a User folders original, its operation and the Home tile.
  - `screenshots.rs` (plain `#[test]`): `the_scenarios_include_the_user_folders_confirm` (four `UserFolders` shots with `Extra::Plain`; exactly one file ending `-user-folders-en-light-user-folders-confirm.png`).
- [ ] **Step 2: Run** `cargo test --locked ui::` — Expected: the new tests FAIL. Paste the output.
- [ ] **Step 3: Implement**; remove every Task 4 `expect(dead_code)` left (clippy lists them).
- [ ] **Step 4: Run** `.\scripts\check.ps1` — Expected: `check: OK`. Do not run `capture_every_page` (controller, Task 7).
- [ ] **Step 5: Commit** — `feat(user-folders): Saved originals, History filter, Home tile and screenshots`.

### Task 7: Docs, drift test and the screenshot check (model: sonnet)

**Files:** Modify `src/user_folders/mod.rs` (drift test), `docs/registry-reference.md`, `README.md`, `ARCHITECTURE.md`.

**Interfaces — Consumes:** `UfId::ALL`, `guid_string`, windows-sys `FOLDERID_{Profile, Windows, ProgramFiles, ProgramFilesX86, ProgramData, RoamingAppData, LocalAppData, SkyDrive}`.

- [ ] **Step 1: Extend the drift test** (carry-over: it pins neither place GUIDs, flags nor checklist items): `first_missing` also wants `guid_string` of the eight place GUIDs, `` `KF_FLAG_DONT_VERIFY` ``, `` `KF_FLAG_NOT_PARENT_RELATIVE` ``, `` `KF_FLAG_CREATE` ``, `` `KF_FLAG_DONT_UNEXPAND` ``, and `- [ ] {n}.` for n in 1..=16. Run `cargo test --locked the_registry_reference_names_every_user_folder` — Expected: PASS or FAIL naming the first missing text; a FAIL is fixed in the doc in Step 2, never by weakening the test.
- [ ] **Step 2: `## User folders` in `docs/registry-reference.md`:**
  - Intro: the page, History and Home entries and translations are built; drop "nothing in the app calls the engine".
  - Restore, "Its form": replace "refused only when it is malformed …" by a list of every refusal of a stored original: malformed form, a drive neither fixed nor removable, `OriginalMissing`, `Unreadable`, an overlap (rule 5, both forms, every folder's current location and junction), a lock.
  - Folder missing: a deleted folder on an SD card or USB disk (removable) now shows "Folder missing" (the probe looks past the drive type on removable drives, PR 1 plan call 3).
  - Apply / Restore reads: every one of the six live paths is probed so a junction of an untouched folder is seen (Task 1); the swap-back case names the page's explanation ("Restore original" disabled with the reason, the confirmation line).
  - Checklist intro: items 4 and 16 need only the engine and can be run now; items 1-3 and 5-15 need this page and are run before this PR is merged.
  - "The drift test" sentence lists what it now pins (Step 1).
- [ ] **Step 3: README and ARCHITECTURE** (as Accessibility keys did): README "It has eleven modules", the feature bullet, a `## User folders` section (six rows, Change…, Windows default, Restore original, Open old folder, files never moved, locks and banners, the confirmation, why the `.reg` is not for importing), "User folders" in the Saved originals list, `user-folders-backups.json` in Data files, `user_folders` in Code layout. ARCHITECTURE: the store table row (`user-folders-backups.json`, per user then id, `{ timestamp, value }` with the original path, `SnapshotStore<String>`), the Layers / code row, the Phase list mention, and a `## User folders engine` chapter (catalog, paths, validation, backend and COM scope, scan, `pending.rs`, apply with `steps.rs`, restore, locks).
- [ ] **Step 4: Run** `cargo test --locked drift` and `cargo test --locked registry_reference` — Expected: PASS, every module's drift test included. Then `.\scripts\check.ps1 -Release` — Expected: `check: OK`.
- [ ] **Step 5: Commit** — `docs(user-folders): registry reference, drift test, README and architecture`.
- [ ] **Step 6 (controller): screenshot check.** `$env:WINTUNE_SHOTS_DIR = "<scratch>"; cargo test --locked capture_every_page -- --ignored --test-threads=1` — Expected: PASS and five `user-folders` PNGs (four variants plus `en-light-user-folders-confirm`). Look at each: six rows; Downloads with "Files already in the old folder stay there"; Pictures "Backed up by OneDrive"; Videos "Folder missing"; Documents "Not applied" with "Now: …"; the confirmation with two old → new lines, the files and Desktop sentences; French has no English; nothing clipped at 920x580. Fix in the owning file and re-run `check.ps1` before pushing.

## Plan calls

Each gives the decision, why, then the cost if wrong.

1. **Apply and Restore probe all six live paths**, not only the touched ones (carry-over junction item; widens ruling R2). The page alone would miss a junction created between the scan and Apply, and the engine is the authority. If wrong: up to six extra local probes per job.
2. **`engine.rs` split into `steps.rs`** before Task 1 adds to it (Global Constraints, 492 lines). If wrong: none.
3. **Only the fake is re-exported for UI tests**; `store::test_support` stays private: it is built on a `Fixture` sandbox `TempIcons` does not use, so the re-export would be an unused import. If wrong: one `use` line later.
4. **Page validation is a pure `src/user_folders/pending.rs`** calling the engine's own `check_target` / `check_overlap`, so page and engine cannot disagree on a rule. If wrong: none.
5. **"Windows default" stays offered when the row is at its default but the folder is missing** (spec 5.7 says disabled when equal; the merged engine rewrites and creates it, and spec 5.10 keeps every item available on a missing row). If wrong: one condition.
6. **Swap-back:** the engine is unchanged (ruling R11); the page disables "Restore original" with `uf.restore_blocked` and the restore confirmation adds `uf.confirm.restore_blocked`, so History's "Restore all" explains it too. If wrong: two strings.
7. **`progress(total, total, "… finished")` needs no UI work:** the shell shows only `job.progress` counts, never the label; Task 1 pins the final call. If wrong: none.
8. **A locked row takes no choice** (`set_uf_wanted` refuses, the scan drops its pending entry, Change… and Windows default disabled), so the engine's resolve-stage refusal can never hide the lock (carry-over). If wrong: none.
9. **The confirm screenshot adds Desktop → `D:\Desktop`** on top of the pending Documents, to show two lines and the Desktop sentence; `Driver::setup` removes the Desktop entry. If wrong: one shot.
10. **Shared keys:** "Restore original" is `tweaks.restore_original`; the banners use `uf.problem.wrong_account` / `account_unknown` / `policy_blocked` / `policy_unknown` (spec 5.14 lets keys be renamed; Accessibility keys did the same). The confirmation is in its own file, `user_folders_confirm.rs` (spec 5.12 allows it), so `confirm.rs` (1661 lines) only gets two variants and two dispatch arms. If wrong: a few keys.
11. **Nav glyph `E8F1` (Library), fallback `E838` (FolderOpen)**, distinct from `Icon::Folder` `E8B7`. The glyph tests decide. If wrong: cosmetic.
12. **One note line per row, first that applies:** lock note, then pending "Now: …" (plus the rule), then "Folder missing", then "Files already in the old folder stay there". `SettingRow` has one note line. If wrong: a hidden secondary note.
13. **`TooLong` reads `MAX_PATH_UNITS`** in English and in the translations (carry-over). If wrong: none.
14. **The drift test is extended** to the place GUIDs, the `KF_FLAG_*` names and checklist items 1-16, instead of softening the doc's claim (carry-over). If wrong: a doc edit fails the test until the doc names them.
15. **Places unreadable at scan time** (ruling R7): every pending choice shows `Unreadable`, and Apply's disabled reason is that rule's text. If wrong: one string.

## Not in this PR

- Hardening the `%ProgramData%\Wintune` ACL (standard users can plant or edit every module's store): a separate task (carry-over), for all modules at once.
- The PR 1 per-task test-strength minors (T1, T2, T4, T5): at the implementer's discretion, only in files a task already touches.
- Spec non-goals (moving files, other known folders, public folders, OneDrive KFM management, libraries), a change listener, a Home drift or missing-folder count, network targets.

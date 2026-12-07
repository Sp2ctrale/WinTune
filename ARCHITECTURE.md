# Architecture

WinTune is a library crate (`src/lib.rs`) plus a thin binary (`src/main.rs`,
window setup only). Everything that touches the registry or the disk lives in
the library, so it can be tested without the GUI and without elevation.

```
                 ┌──────────────────────── ui (egui) ────────────────────────┐
                 │ pages: home · assoc. · tweaks (×2) · menu · icons · history│
                 │ navigation · toasts · progress bar · history · dialog      │
                 │ jobs ── tasks::BackgroundJob (one at a time, with progress)│
                 └───────────────┬───────────────────────────┬────────────────┘
                                 │ AppEnv (injectable)        │
          ┌──────────────────────┴───────┐        ┌──────────┴───────────┐
          │ associations (HKLM + HKU)    │        │ tweaks · context_menu│
          │ AssocTarget                  │        │ (HKCU) TweakTarget / │
          │                              │        │ MenuTarget           │
          └──────────────┬───────────────┘        └──────────┬───────────┘
                         └──────────── regsnap ──────────────┘
                     snapshot / restore / delete-tree / .reg export
                                         │
                          persist · history · clock (files)
```

## Layers

- **`regsnap`**: generic, lossless registry primitives. `snapshot_key` and
  `restore_key` work on whole trees; `snapshot_value` and `restore_value`
  work on single values. They keep every value type, including `REG_NONE`
  and typed default values. An unreadable key is an error, never "missing".
  `export_reg_full` writes `.reg` files that delete then recreate a key, so
  importing one restores the exact state.
- **Engines**: `associations`, `tweaks`, `context_menu`, `startup` and `environment`. Each one works on
  an injectable target (`AssocTarget`, `TweakTarget`, `MenuTarget`, `StartupTarget`, `EnvTarget`). Production uses the real hives;
  tests point the target at `HKCU\Software\WinTuneTest\<unique>`. `mouse_keyboard`, `visual_effects`, `region_formats` and `accessibility_keys` are the exception: each
  works on an injectable API trait (`InputApi`, `EffectsApi`, `RegionApi`, `AccessKeysApi`: the Windows settings API, not the registry), and tests use a fake. `user_folders` is a third kind: it works on an injectable
  `FoldersApi` (the known-folder functions, inside a COM scope) and tests use
  `FakeFolders`; it writes no registry value either.
- **`sysparams`**: what those four modules share, and nothing more: `SettingValue`
  and `Shape`, `ApiError` and the raw `SystemParametersInfoW` GET and SET
  executor (the value in `uiParam`, in `pvParam`, an array in `pvParam`, or an
  `ANIMATIONINFO`), the sized helpers `spi_get_sized` and `spi_set_sized` (for
  a structure that starts with `cbSize`: they set `cbSize` and pass its size in
  `uiParam`; the crate-private `unsafe` trait `SpiStruct`, implemented for
  `STICKYKEYS`, `FILTERKEYS`, `TOGGLEKEYS` and `MOUSEKEYS` only, guards them;
  both SETs share one `SET_FLAGS`, `SPIF_UPDATEINIFILE | SPIF_SENDCHANGE`),
  the account check, the generic snapshot store
  `SnapshotStore<V>` (per user, then id, `{ timestamp, value: V }` plus the
  optional `companion_of`; `SpiBackupStore` is `SnapshotStore<SettingValue>`),
  `SETTINGCHANGE_TIMEOUT_MS` (5000, the `WM_SETTINGCHANGE` timeout of both the
  Environment variables and the Region formats broadcasts) and the read-only
  `.reg` value export (`export_values`). Each module keeps its own id enum,
  descriptor table, trait, fake, catalog and engine; `mouse_keyboard`
  re-exports the moved names, so its code and tests and its store file are
  unchanged.
- **Stores**: small JSON files under `%ProgramData%\Wintune`.

| File | Owner | Rule |
| --- | --- | --- |
| `config.json` | `ui` | Saved atomically. If it is unreadable, defaults are used in memory and **saving is refused** (the file is never overwritten) |
| `backups.json` | `associations` | Missing means empty. Unreadable means an error, and all association changes are blocked |
| `tweaks-backups.json` | `tweaks` | Same rule as `backups.json`. Entries are keyed by user (HKCU is per user), then by tweak id |
| `context-menu-backups.json` | `context_menu` | Same rule as `backups.json`. Snapshots are keyed by user, then by slot id: a key path (a `WinTune.<id>` verb key, or a verb's HKCU copy, snapshotted whole) or a `Blocked` CLSID value. Stores written by the first Context menu release (bare key snapshots) still load |
| `startup-backups.json` | `startup` | Same rule as `backups.json`. Snapshots are keyed by user, then by slot id: one `StartupApproved` value of HKCU (a value path and name) |
| `environment-backups.json` | `environment` | Same rule as `backups.json`. Snapshots are keyed by user, then by slot id: one value of HKCU `Environment` (the value path `Environment` and the variable name). Next to `users` it holds `renames`, per user: groups of slot ids (a rename's two slots) restored together. A store without `renames` loads |
| `mouse-keyboard-backups.json` | `mouse_keyboard` | Same rule as `backups.json`: unreadable blocks Apply and Restore. Snapshots are keyed by user, then by setting id, as `{ timestamp, value }`, where `value` is what the setting's GET returned (`Number`, `Flag` or the precision array). No registry bytes: its type is parallel to `backups::UserBackups`, not that type |
| `visual-effects-backups.json` | `visual_effects` | Same rule and the same shared type (`sysparams::SpiBackupStore`) as `mouse-keyboard-backups.json`. Snapshots are keyed by user, then by effect id, as `{ timestamp, value }` plus an optional `companion_of` (the master's id), left out of the JSON when empty so the Mouse & keyboard file stays byte-identical |
| `region-formats-backups.json` | `region_formats` | Same rule as `mouse-keyboard-backups.json`: unreadable blocks Apply and Restore. Read and written through `sysparams::SnapshotStore<RegionOriginal>` (`RfBackupStore`). Snapshots are keyed by user, then by format id, as `{ timestamp, value: { value, locale } }`: the text `GetLocaleInfoEx` returned and the regional format's name (`fr-FR`) at snapshot time. No `companion_of` |
| `accessibility-keys-backups.json` | `accessibility_keys` | Same rule as `mouse-keyboard-backups.json`: unreadable blocks Apply and Restore. Read and written through `sysparams::SnapshotStore<AkValue>` (`AkBackupStore`). Snapshots are keyed by user, then by setting id, as `{ timestamp, value: { kind, data } }`: `Flag` with a boolean or `Number` with an integer. No `companion_of` |
| `user-folders-backups.json` | `user_folders` | Same rule as `mouse-keyboard-backups.json`: unreadable blocks Apply and Restore. Read and written through `sysparams::SnapshotStore<String>` (`UfBackupStore`). Snapshots are keyed by user, then by folder id, as `{ timestamp, value }` where `value` is the original path as a string |
| `history.jsonl` | `history` | Append-only. A damaged line is skipped, never fatal |
| `reg-backups\*.reg` | engines | A `.reg` safety net written before each apply |

`persist::load_json` and `save_json` implement the first three rules. Every
save writes a temp file, then renames it over the old one.

`load_json` fails with a `LoadError`, a code and not a sentence:
`Corrupt { path, detail }` (the file is not valid JSON for the store) or
`Unreadable { path, detail }` (the OS refused to read it). `detail` is the
raw serde or OS text. `Display` is an English sentence kept for logs and
reports. The UI shows that English only inside report details (for example
the "Configuration not saved" warning); everywhere else
`i18n::messages::load_error` turns the code into a translated sentence
(`load.corrupt`, `load.unreadable`) around the raw detail.

## Context menu engine

`context_menu` (`src/context_menu/`) lets a user add entries to Explorer's
right-click menu. The list lives in `config.json` under `context_menu.users`,
keyed by account, so an account only ever sees and edits its own entries.

- **Model** (`mod.rs`): a `MenuEntry` has an id, a label, a `ProgramChoice`
  (VS Code, Terminal, PowerShell, Cmd or a custom `.exe`), a set of `Place`s
  (folders, folder background, drives, files) and an optional icon.
  `entry_problems` validates the whole list and returns codes
  (`EntryProblem`), which `i18n/messages.rs` turns into text.
- **Programs** (`programs.rs`): `Programs` holds the detected executables and
  `command_line` builds the `command` value. Every placeholder is quoted. A
  drive root ends in a backslash, so Drive passes `"%1."` (`-d "%V."` for
  Terminal) and the folder background, which Explorer also shows on a drive
  root, passes `"%V\."` (`-d "%V\."`), so the closing quote survives. The
  PowerShell and Command Prompt presets go through `cmd.exe` (`pushd`) so
  apostrophes in folder names and network folders work. Presets are checked
  against the disk every time they are resolved, not only at startup.
- **Registry** (`engine.rs`): one verb key per entry and place,
  `HKCU\Software\Classes\<Directory|Directory\Background|Drive|*>\shell\WinTune.<id>`,
  with `MUIVerb`, `Icon` and a `command` subkey. `apply_entries` makes the
  registry match the list: it snapshots every key it is about to create,
  change or delete (in `context-menu-backups.json`, plus a `.reg` export),
  then writes, and deletes the keys of removed entries and unticked places.
  Only keys named `WinTune.*` are ever touched. `entry_status` is read-only
  and says Applied, Not applied or Changed (with the places that differ);
  `orphan_keys` finds keys of entries no longer in the list; `restore_keys`
  puts snapshots back.
- **Page** (`ui/context_menu_tab.rs`): a list of entries with a state pill, an
  editor for the selected one, a Windows 11 banner linking to the Classic
  context menu tweak, and an action bar showing what is not applied. Apply and
  restore run as a job (`ui/jobs.rs`) and are logged under "Context menu".
  History's Saved originals has a Context menu group that restores through
  `restore_keys`, and the operations filter has a matching chip.
- **Windows 11.** Entries written this way appear under "Show more options".
- **Shared snapshots** (`src/backups.rs`): used by tweaks and the Context
  menu. A `RegTarget` is the hive (or test sandbox) to work on, a `Slot` is one
  whole key or one value of a key, a `Snapshot` is its original state, a `Backup` adds a timestamp, and
  `UserBackups` holds them per user and slot id. `take_snapshot` and
  `restore_snapshot` read and put back one slot; `save_then_export` stores the
  snapshots, then writes the `.reg`, before any write; `restore_ids` restores
  a set of slots.
- **Catalog** (`catalog.rs`): 11 curated Windows entries, each a Clsid (hidden
  through `Blocked`) or a Verbs entry (hidden through a
  `ProgrammaticAccessOnly` copy), with the text of what else it affects.
- **Scan** (`existing.rs`, `origin.rs`, `fileinfo.rs`): a read-only pass over
  `shell` and `shellex\ContextMenuHandlers` under `*`, `AllFilesystemObjects`,
  `Folder`, `Directory`, `Directory\Background` and `Drive`, in HKCU and HKLM
  `Classes`. It skips `WinTune.*` verbs, the canonical verbs (open, opennew,
  explore, find, print, printto, runas, runasuser, openas, properties),
  catalog entries and anything run from the Windows folder, except a file in
  `System32\DriverStore` whose product name is not Windows' own (checked in
  any language: it contains both "Microsoft" and "Windows"; no name counts as
  Windows'). A verb the
  installer already hides (`ProgrammaticAccessOnly` in the machine copy, or
  `LegacyDisable`) is skipped unless WinTune holds a snapshot of it. An entry whose
  program file cannot be found is skipped too (fail closed) unless WinTune
  holds a snapshot of it. Verbs are grouped by verb name and origin file,
  handlers by CLSID. The origin is the product name from the file's version
  info, else the file name without extension (`fileinfo.rs`).
- **Scan job** (`ui/menu_existing_state.rs`): the scan runs as a background job
  at startup, when the page opens and after every other job, and never while
  a job runs, so a page never reads half-written keys. Rows are drawn only
  when no scan is running. Pending hides and renames are cleared by an Apply
  without errors; after a refused or partial one they stay, and each finished
  scan drops the pending choices its rows already match.
- **Hide and rename writes** (`engine.rs`, `apply_menu`, one pass together
  with the added entries): hide a verb writes `ProgrammaticAccessOnly` on an
  HKCU copy of the verb key; show removes it and deletes the copy if WinTune
  created it and it is empty. Rename writes `MUIVerb` on the HKCU copy. Hide a
  shell extension or modern entry writes its CLSID under HKCU
  `...\Shell Extensions\Blocked`. A CLSID blocked in HKLM `Blocked` is shown
  locked. Nothing is written under HKLM. When an Apply brings a slot back to
  its snapshot (the copy WinTune created is gone, or `ProgrammaticAccessOnly`
  and `MUIVerb` equal the snapshot's, or the `Blocked` value is present or
  absent as before), the snapshot is forgotten and the store saved again.
- **Restore of existing entries** (`engine.rs`, `restore_keys`): a verb's
  HKCU copy is not replayed as a whole key. Only `ProgrammaticAccessOnly` and
  `MUIVerb` return to the snapshot (removed when it had none); the copy is
  deleted (`delete_subkey`, never a tree delete) only if WinTune created it and
  it is now empty, and is never recreated once gone. Everything else in it is
  the program's and stays. `WinTune.*` keys and `Blocked` values are restored
  exactly. `restore_ids` (`backups.rs`) stays generic: it takes the per-slot
  restore as a closure.
- **Catalog presence**: a Clsid row shows when `CLSID\<clsid>` exists, Open in
  Terminal when its packaged COM class (`PackagedCom\ClassIndex\<clsid>`)
  exists, a Verbs row when one of its verb keys exists (HKCU or HKLM).
- **Page** (`ui/context_menu_existing.rs`, `ui/menu_existing_state.rs`): the
  Windows and Other programs sections. Toggles and renames stay pending
  (`menu_pending`) until Apply; the confirmation lists side effects.

## Startup apps engine

`startup` (`src/startup/`) lists what starts at sign-in and turns each item off
or on for the current account. It is the smallest writer: one value per item,
HKCU only. `HKLM`, `Run` values and Startup folder files are never touched.

- **Sources** (`mod.rs`, `Source`): HKCU `Run`, HKLM `Run`, HKLM
  `WOW6432Node\...\Run`, the per-user Startup folder and the all-users one.
  `StartupTarget` carries the user and machine `RegTarget`s and the two folder
  paths (from `%APPDATA%` and `%ProgramData%`; a missing variable skips that
  folder). Tests point it at `HKCU\Software\WinTuneTest\<unique>` and a temp
  folder.
- **One row per approved value** (`scan.rs`): `Source::approved()` maps a
  source to its `StartupApproved` sub-key (`Run`, `Run32` or `StartupFolder`).
  Values of the same sub-key with the same name, ignoring case, are one
  `StartupItem` with several `Origin`s (a per-user and an all-users item can
  share a switch). The row id is `<run|run32|folder>:<lowercased name>`; its
  slot is the switch value. Rows are sorted by display name. Name and program
  come from the first origin. The program is the product name of the command's
  executable, else its file stem; a command with a folder part whose program is
  missing sets `program_missing`. Run values that are not strings, the default
  value and unreadable keys give no rows. A Startup folder lists regular files
  except `desktop.ini` and hidden or system files.
- **Switch format** (`mod.rs`): a `REG_BINARY` of at least 4 bytes whose first
  DWORD is the flag. No value is `Absent` (on); `2` and `6` are `On`; `3` and
  `7` are `Off`; anything else, a wrong type or fewer than 4 bytes is
  `Unknown`. `off_value(filetime)` is `03 00 00 00` plus the FILETIME;
  `on_value()` is `02 00 00 00` plus 8 zero bytes. Each is 12 bytes.
- **State and lock** (`scan.rs`): the item is off when its HKCU or HKLM switch
  is off. `StartupState` is `On`, `Off` (off and the store holds a snapshot of
  the switch) or `OffElsewhere` (off, no snapshot). The lock is the first that
  applies, in this order: `Unreadable` (a switch cannot be read), `UnknownShape`
  (HKCU or HKLM switch of unknown format), `OffForEveryone` (HKLM switch off),
  `AllUsersOnly` (a source of the row has its flag at `false`). The HKLM switch
  rules apply whatever the row's sources.
- **Flag table** (`mod.rs`): `PER_USER_SWITCH_WORKS`, one `(Source, bool)` per
  source: does a per-user switch turn that source's items off? Initial values:
  `UserRun` true, `MachineRun` true, `MachineRun32` false, `UserFolder` true,
  `CommonFolder` true. The all-users values rest on an inference (see the
  Evidence table in the registry reference), so the pre-merge checklist
  decides them; a failed check sets the entry to `false`. The scan, the engine
  and `AppEnv` take the table as a `fn(Source) -> bool`, so tests do not change
  when a flag does.
- **Apply** (`engine.rs`, `apply_startup`): like `apply_menu`. Keep the first
  change per slot (ids compare ignoring case); validate every change against
  the registry as it is now (`problem`: a source whose flag is false, an
  unreadable or unknown HKCU switch, an unknown or off HKLM switch), and if any
  fails, refuse the whole Apply with nothing written. Then snapshot each
  switch on first touch (`take_snapshot`, `record_first`), `save_then_export`
  (the store, then a `.reg`), then write HKCU only. Off writes `off_value(now)`.
  On puts back the original when it was absent or an on value, else writes
  `on_value()`; with no recorded original it fails that item. A switch found
  back at its original after the writes has its snapshot forgotten and the
  store saved again. The report lists errors and successes; detail lines stay
  English sentences, as in the other engines.
- **Restore** (`restore_startup`): `restore_ids` with `restore_snapshot` per
  slot: the exact original value, or the value deleted if there was none, and
  the snapshot is dropped only after it succeeded.
- **Page** (`ui/startup_tab.rs`, `ui/startup_state.rs`): the scan runs as a
  background job at startup, when the page opens and after every other job.
  Rows stay visible during a rescan; the loading line shows only before the
  first scan. Toggles stay pending (`startup_pending`, by row id) until Apply;
  a search box filters by name and program. Apply asks no confirmation, because
  it is non-destructive and History can undo it; Restore asks. A locked row's
  toggle is disabled with its reason. The page carries an Unofficial pill
  because the switch is undocumented.

## Environment variables engine

`environment` (`src/environment/`) edits the current user's variables and
`Path`. It writes only values of `HKCU\Environment`: never `HKLM`, never
`HKCU\Volatile Environment`, and it never runs `setx`.

- **Target** (`mod.rs`): `EnvTarget` carries a `user` and a `machine`
  `RegTarget`. Only `user` is ever written; `machine` (HKLM) is read, and
  `Volatile Environment` is named by a constant only for tests: the guards
  that it stays untouched, and the drift test that the registry reference
  names it. Each
  variable is one `Slot::Value { path: "Environment", name }`; its id is the
  join key between row, pending change, store and History.
- **Pure parts** (`path.rs`, `rules.rs`): no registry, no disk. `path.rs`
  holds `Resolver` (a small `%name%` expander: user variables, then system,
  then a process lookup passed in as a function, at most 8 levels), `has_reference`,
  `split_entries` and `join_entries` (split on `;`, drop empty entries, keep the
  rest verbatim), `analyze_entries` (missing folder and duplicate flags, the
  later copy being the duplicate), `removed_entries` (a multiset difference by
  exact text) and `PathEdit`, the list being edited with its moved and added
  marks. `rules.rs` holds `EnvChange` (add, edit, delete, rename), the type rule
  `kind_to_write`, the checks `validate_changes` (returns `EnvProblem` codes),
  the warnings `change_warnings`, and `var_change` and `path_change`, which turn
  pending edits into changes.
- **Type rule** (`kind_to_write`): an existing value keeps its type, except a
  `REG_SZ` whose new text holds a `%name%` reference, which becomes
  `REG_EXPAND_SZ`. A new value is `REG_EXPAND_SZ` if it holds a reference, else
  `REG_SZ`; a new `Path` is always `REG_EXPAND_SZ`. Values are read raw, so a
  reference is never expanded on its way back to the registry.
- **Scan** (`scan.rs`, `scan_environment`): read-only. `read_vars` reads the
  user and machine keys raw with their types (a missing key is empty; a value
  that is not text has no text; the empty-named default value is skipped),
  marks which user variables hold a snapshot, and checks which `Path` entries
  exist on disk, but only for absolute local paths whose references all
  resolve. `resolver_vars` is the one mapping from variables to the resolver,
  used by the scan and the page.
- **Validation** (`validate_changes`): any problem refuses the whole Apply with
  nothing written: a bad name or value, a name taken (ignoring case, after the
  change), a change to a variable that vanished (`Gone`) or is not text
  (`NotText`), and a variable changed twice (`Twice`; a name freed by a delete
  cannot be reused in the same Apply). A batch that writes `Path` also carries
  a `PathBasis`, the raw `Path` (type and text, or absent) the batch and its
  confirmation were computed from; if the registry's `Path` differs, the
  whole Apply is refused (`ChangedSinceScan`). Warnings are not refusals: the
  page asks for a confirmation.
- **Apply** (`engine.rs`, `apply_environment`): like `apply_startup`. Validate
  against the registry as it is now; snapshot each slot on first touch
  (`take_snapshot`, `record_first`), under the spelling stored in the registry;
  `save_then_export` (the store, then a `.reg`); then write in change order.
  A rename links its two slots (`EnvBackupStore::link`). A slot found back at
  its original (same presence, type, bytes and spelling) has its snapshot
  forgotten, and the store is saved again. The report lists every error and
  success.
- **Rename and case-only rename** (`write_change`, `write_exact`): a rename
  writes the new name, then deletes the old one, so a crash between the two
  leaves both. The registry keeps the first spelling of a value name, so
  `write_exact` deletes a value stored under another spelling and then writes
  it: that is how a rename that changes only case works, and how a restore
  brings an old spelling back. A crash between that delete and the write loses
  that one variable until Restore or the `.reg` puts it back.
- **Rename pairs** (`EnvBackupStore`): the store is `UserBackups` (flattened)
  plus `renames`, per user, groups of slot ids. `backups::save_then_export`
  takes `&impl Serialize` for that. `with_partners` adds the other members of
  a group to a restore, and `prune` drops groups whose snapshots are gone.
- **Restore** (`restore_environment`): the ids plus their rename partners go
  through `restore_ids` with `restore_exact`: the old name comes back before
  the new one goes, then the snapshot is dropped. `restore_ids` saves only the
  snapshots, so the engine saves the full store again right after; if
  WinTune died between the two saves, the other pairs would restore one half
  at a time.
- **Broadcast** (`EnvOptions::broadcast`): a function injected through
  `AppEnv`, called once after an Apply that wrote something, and once after a
  restore that succeeded. `broadcast_environment` sends `WM_SETTINGCHANGE` with
  "Environment" through `SendMessageTimeoutW` (`HWND_BROADCAST`,
  `SMTO_ABORTIFHUNG`, 5 s). Tests pass a counter and never send it.
- **Page** (`ui/environment_tab.rs`, `ui/environment_state.rs`): the scan runs
  as a background job at startup, when the page opens and after every other
  job. Pending edits live in the state (`PathEdit` for `Path`, one `VarEdit`
  per other variable) until Apply; a `Path` list edit counts as one change.
  Apply asks first only when it deletes a variable, removes a `Path` entry or
  carries a warning (deleting or renaming `Path`, `TEMP`, `TMP`, `OneDrive*`;
  a merged `Path` over 8,191 UTF-16 units; `Path` changed by another program
  since the edit started). The confirmation lives in `ui/confirm.rs`; it
  carries the `PathBasis` of the scan it was computed from into
  `run_env_apply`, so a `Path` that changed before the answer is refused, and
  the rescan after the job makes the next Apply ask with the folders that
  would go. Restore asks always, adds the rename partners, and for `Path`
  names the entries it removes and adds back (`removed_entries` on the entries
  as written); once done, it drops the pending edits of the variables it
  restored, so Apply cannot undo it. A
  refused or partial Apply keeps the pending changes. An unreadable
  `HKCU\Environment` shows a banner in place of the sections. Engine reasons
  are enums (`EnvProblem`, `EnvWarning`) translated in `i18n/messages.rs`.

## Mouse & keyboard engine

`mouse_keyboard` (`src/mouse_keyboard/`) reads and changes 18 settings of the
signed-in user through `SystemParametersInfoW`. It never writes under
`HKCU\Control Panel` (the registry is read for the `.reg` net only), never
calls `SPI_SETTHREADLOCALINPUTSETTINGS`, and every SET runs on the job worker
thread.

- **Catalog** (`catalog.rs`): pure. `SettingId` (18 ids, `key()` is the join
  key between row, pending choice, store and History), `Section` (five),
  `SettingValue` (`Number`, `Flag` or `Mouse([i32; 3])`), the page ranges and
  controls, the Windows defaults, and `resolve`/`check_change`, which turn a
  wanted choice into a value. Precision and scroll-inactive stay a
  `Wanted::Toggle` until Apply and are resolved from the GET made then.
- **Backend** (`backend.rs`): the `InputApi` trait (`get`, `set`,
  `filter_keys_on`). `SpiInput` is the real one: one static `Descriptor` per
  setting (the GET call, the SET action and its family: value in `uiParam`,
  value in `pvParam`, or an array in `pvParam`), always with
  `SPIF_UPDATEINIFILE | SPIF_SENDCHANGE`. `FakeInput` is a map with a call
  log and switches to fail a GET or SET or to keep another value than the one
  set. `AppEnv` carries an `Arc<dyn InputApi>`: `SpiInput` only in
  `AppEnv::system`. One test runs every real GET and never calls `set`.
  `registry-reference.md` is checked against the descriptors by a drift test
  (ids, Control Panel keys, SET actions in hex).
- **Store** (`store.rs`): `MkBackupStore`, with the same shape as
  `UserBackups` (`record_first`, `forget`, `backups_of`), saved through
  `persist`. `export_control_panel` writes the `.reg` net: the values directly
  in `Control Panel\Mouse`, `\Desktop` and `\Keyboard` (`CONTROL_PANEL_KEYS`),
  read only, through `export_reg_full` with no keys. It is never imported by
  WinTune: importing it by hand would also put back `UserPreferencesMask`.
- **Scan** (`scan_mouse_keyboard`): one GET per setting, Filter Keys (an error
  counts as off) and the account check. A setting whose GET fails is locked.
- **Apply** (`apply_mouse_keyboard`): the account check first, in the engine
  (`GetUserNameExW` against the session's user from
  `WTSQuerySessionInformationW`; a difference or a failed check refuses the
  whole Apply). Then validate every change (any problem refuses, nothing
  written), read each touched setting now, snapshot on first touch and save the
  store, write the `.reg` (if either fails, nothing is applied), then write in
  table order with `swap_buttons` last. Each SET is followed by its GET; a
  different value fails that setting and the next is still tried. Finally,
  each snapshot whose live value is back at its original is forgotten and the
  store saved again. `MkReport.issues` are enums (`MkProblem`, `MkFailure`) and
  match `report.errors` one to one; `report.succeeded` holds setting keys.
- **Restore** (`restore_mouse_keyboard`): SET the stored value exactly, GET it
  back, forget the snapshot only if they match. No `.reg`. The page then drops
  the pending choices of the restored settings.
- **Page** (`ui/mouse_keyboard_tab.rs`, `ui/mouse_keyboard_state.rs`): the scan
  runs as a background job at startup, when the page opens and after every
  other job. Pending choices live in the state until Apply. Apply asks only
  when it swaps the buttons; Restore always asks. A failed account check shows
  a banner in place of the sections. Engine reasons are translated in
  `i18n/messages.rs`.
- **Moved to `sysparams`.** `SettingValue` and `Shape`, `ApiError`, the raw
  GET and SET executor, the account check (`AccountCheck`), the store type
  (`MkBackupStore` is now an alias of `SpiBackupStore`) and the `.reg` export
  (`export_control_panel` calls `export_values` with `CONTROL_PANEL_KEYS`).
  `mouse_keyboard` re-exports them, and keeps its ids, descriptors, `InputApi`,
  `FakeInput`, catalog and engine.

## Visual effects engine

`visual_effects` (`src/visual_effects/`) reads and changes 18 effects of the
signed-in user through `SystemParametersInfoW`, built like Mouse & keyboard on
`sysparams`. It never writes under `HKCU\Control Panel`, `Explorer\Advanced` or
`DWM`, never writes `UserPreferencesMask`, and every SET runs on the job
worker thread.

- **Catalog and gates** (`catalog.rs`): pure. `EffectId` (18 ids, `key()` is
  the join key between row, pending choice, store and History), `VeSection`
  (six), `VeControl`, the page ranges, the Windows defaults, `Gate` (`Master`,
  `On(id)` or `ClearType`) and `MASTER_COMPANIONS`. A gated row is disabled
  while its gate is off; a gate that is itself disabled disables its rows
  (transitive), and the page drops their pending choices. Gating is a page
  rule: the engine writes what it is given. `write_order` puts `ui_effects`
  first when it goes on and last when it goes off.
- **Backend** (`backend.rs`): the `EffectsApi` trait (`get`, `set`). `SpiEffects`
  is the real one: one static `VeDescriptor` per id (GET action, SET action and
  family: `uiParam`, `pvParam` or `ANIMATIONINFO`), always with
  `SPIF_UPDATEINIFILE | SPIF_SENDCHANGE`. `FakeEffects` is a map with a call
  log, switches to fail a GET or SET or keep another value, and three
  `MasterMode`s for what the master does to its companions: `Gates` (every
  value independent), `Clears` (turning it off stores off for them) and
  `ReadsOff` (their GETs read off while it is off). `AppEnv` carries an
  `Arc<dyn EffectsApi>` (`SpiEffects` only in `AppEnv::system`). A drift test
  checks `registry-reference.md` against the descriptors (ids, both GET and SET
  actions in hex, the two Control Panel keys).
- **Store** (`store.rs`): `VeBackupStore` is `SpiBackupStore`, saved through
  `persist`. `export_desktop` writes the `.reg` net (the values directly in
  `Control Panel\Desktop` and `\Desktop\WindowMetrics`, `DESKTOP_KEYS`), read
  only, never imported by WinTune.
- **Scan** (`scan_visual_effects`): one GET per effect plus the account check;
  an effect whose GET fails is locked.
- **Apply** (`apply_visual_effects`): the account check, then validate every
  change (any problem refuses, nothing written), then read each touched effect,
  the master when a master-gated row is touched, and every companion when the
  master is touched. A master that is live off and not turned on in the batch
  holds its rows: a touched gated row gets no snapshot and no SET
  (`HeldByMaster`), and no companion is read or snapshotted, since its GET may
  read a masked off. Then take the snapshots (companions marked
  `companion_of`), save the store and write the `.reg` (if either fails,
  nothing is applied). Then write in
  `write_order`, each SET followed by its GET. When the master goes from live
  off to on, the companions and gated rows snapshotted in the job are read
  again right after its SET, replacing their snapshots, and the store is saved
  before any gated row is written (the one exception to "all snapshot GETs
  before the first SET"). Last, each snapshot whose live value is back at its
  original is forgotten, except those the companion rules keep (a row held by
  the master, an unverified one, and a companion touched in a batch that turns
  the master off), and the store is saved again. `VeReport.issues` are enums
  (`VeProblem`, `VeFailure`) and match `report.errors` one to one.
- **`HeldByMaster`**: after a differing readback of a gated row, one GET of
  `ui_effects` decides: if it is live off the issue is `HeldByMaster` (not a
  plain `Mismatch`) and the snapshot is kept; if that GET fails the issue is
  `Unverified`. No master-gated row is written while the master is live off
  and the job leaves it off: an Apply holds it (above), and a Restore of a
  master that is live off and stays off writes none of its companions.
- **Restore** (`restore_visual_effects`): SET the stored value exactly, GET it
  back, forget the snapshot only if they match. Restoring the master restores
  its companions with it (the master first when it goes on, last when it goes
  off). When the master is already live off and is restored to off, no
  companion is read, snapshotted or written: each one with a snapshot is
  reported `HeldByMaster` and keeps it (ruling FW-1). When a master that is on
  is restored to off, each companion written before it is read again after
  its SET and only one still at its original is forgotten; any other stays as
  a held row. Under `ReadsOff` that leaves the companions that are on listed,
  which pre-merge checklist item 4 decides. No `.reg`.
- **Forget** a companion when it is restored, or when the master is back at
  its original and the companion's live value is too; a companion that still
  differs (or cannot be read) then becomes its own row. When a master restore
  is forgotten, the companions it did not settle become their own rows. The
  page then drops the pending choices of restored effects.
- **Page** (`ui/visual_effects_tab.rs`, `ui/visual_effects_state.rs`): see the
  UI section.

## Region formats engine

`region_formats` (`src/region_formats/`) reads and changes 22 date, time,
number and currency formats of the signed-in user through `SetLocaleInfoW` and
`GetLocaleInfoEx`. It never writes `HKCU\Control Panel\International` (or any
other key): the registry is read only, for the `.reg` net. Every SET runs on the
job worker thread; the previews and the **Open Windows region settings**
button (`ShellExecuteW`) are the only Windows calls on the UI thread, and
neither writes a setting.

- **Catalog** (`catalog.rs`): pure. `RegionId` (22 ids in section and write
  order; `key()` is the join key between row, pending choice, store and
  History; `from_key` the way back), `RfSection` (four), `RfControl` (a picture
  of a `PictureKind`, a symbol field, a choice list, a toggle, a segmented
  control), `choices`, `fixed_pictures`, `max_units` (UTF-16 units, without the
  NUL) and `SYMBOL_PAIRS` (decimal and grouping, for numbers and currency). One
  static `RF_DESCRIPTORS` table (id, `LCTYPE`) feeds the real backend, the
  catalog and the drift test; a test pins each `LCTYPE` against its windows-sys
  constant. The issues are enums: `RfRule` (why a value may not be written),
  `RfProblem` (refused before any SET), `RfFailure` (after writing started).
- **Validation** (`validate.rs`): pure. `check_value` checks NUL, then control
  characters, then the length, then the control's own rules (enumeration text,
  empty, digits, picture letters). The quote scan (`unquoted_letters`) walks a
  picture left to right: `''` is a literal quote, a single `'` opens or closes
  quoted text, quoted text is not checked, and the picture must end outside a
  quote. `check_pair` is the decimal != grouping rule, `check_restore` the "no
  NUL" rule of a restore, and `first_pattern` cuts a `short_time` list at its
  first unquoted `;` for the preview.
- **Samples** (`samples.rs`): pure. The number and currency samples from
  Learn's tables (1.1 with the given decimal and currency symbols), the grouping
  samples (123456789), the digit and leading-zero samples, and `symbol_text`:
  a symbol in quotes, with its code points when it holds a blank or invisible
  character (`" " (U+202F)`).
- **Backend** (`backend.rs`): the `RegionApi` trait (`get`, `get_default`,
  `set`, `locale_name`, `display_name`, `format_date`, `format_time`).
  `NlsRegion` is the real one, only in `AppEnv::system`: `GetLocaleInfoEx` with
  a `NULL` locale name (a size call, then the read; `get_default` adds
  `LOCALE_NOUSEROVERRIDE`), `SetLocaleInfoW(LOCALE_USER_DEFAULT, …)`,
  `GetUserDefaultLocaleName` into 85 units, `GetDateFormatEx` /
  `GetTimeFormatEx` on the fixed sample instant. A value that is not valid
  UTF-16 is an `ApiError` with code 13. `FakeRegion` is a map seeded with the
  fr-FR values seen on the development PC, a defaults map, a locale name, a
  call log, and switches to fail a GET, a default GET, a SET, a readback, the
  locale or display name, or a preview, to keep another value after a SET, and
  to change a value or the locale from outside. `broadcast_intl` and
  `open_region_settings` are plain functions injected through `AppEnv`
  (`notify_intl`, `open_region_settings`), so no test broadcasts or opens
  Settings.
- **Store** (`store.rs`): `RegionOriginal { value, locale }`, `RfBackupStore`
  (`SnapshotStore<RegionOriginal>`), saved through `persist`.
  `export_international` writes the `.reg` net: the values directly in
  `INTERNATIONAL_KEY` (`Control Panel\International`), read only, never
  imported by WinTune.
- **Scan** (`scan_region_formats`): `get` and `get_default` per id, the locale
  name, the display name and the account check. Never a SET. A format whose
  GET fails is locked; a failed default only disables "Windows default".
- **Apply** (`apply_region_formats`): the account check; then every change is
  validated (any problem refuses, nothing written); then each touched id is
  read, with the locale name and, when one side of a symbol pair is touched and
  the other is not, the other side, and both pair rules are checked on the
  resulting values (the pair check comes after the reads because it needs the
  live partner). A failed read refuses (`Unreadable`, `LocaleUnknown`), and so
  does a locale name other than the one the pending values were chosen under
  (`LocaleChanged`; `start_rf_apply` passes `rf_last_locale`, and an unknown
  side is not compared). Then
  the snapshots on first touch (value and locale), the store saved and the
  `.reg` written (a failed `.reg` puts the store back, in memory and on disk;
  nothing is applied). Then the writes in catalog order, each SET followed by
  its GET (`SetFailed`, `Unverified`, `Mismatch`; the next id is still
  written).
- **Forget** each snapshot whose readback equals its original value (the
  locale is not compared), then save the store if it changed
  (`StoreNotSaved`). A refused SET has no readback: its after value is the live
  value read before the writes, so a first-touch snapshot it took is forgotten
  (ruling R6, as Visual effects).
- **Restore** (`restore_region_formats`): the account check, then per id: an
  unknown id (`UnknownSetting`), a missing snapshot (`NoOriginal`) and a stored
  NUL (`Invalid { rule: Nul }`) are reported and skipped while the others are
  restored. Each stored value is written exactly, read back and forgotten on a
  match. No `.reg` and no locale read: a snapshot saved under another regional
  format is restored all the same.
- **Broadcast:** after an Apply or a Restore in which at least one SET returned
  `Ok`, the injected `notify_intl` is called once: `broadcast_intl` sends
  `WM_SETTINGCHANGE` with `"intl"` through `SendMessageTimeoutW` with
  `SMTO_ABORTIFHUNG` and `sysparams::SETTINGCHANGE_TIMEOUT_MS`, the result
  ignored. `RfReport.issues` match `report.errors` one to one; the History
  lines are English (`english_issue`), and the UI translates the enums.
- **Drift test** (`mod.rs`): `registry-reference.md`'s `## Region formats`
  section names every id, every `LCTYPE` in hex, the backing key, the store
  file, `SetLocaleInfoW`, `GetLocaleInfoEx`, the flag `LOCALE_NOUSEROVERRIDE`
  and the pre-merge checklist heading.
- **Page** (`ui/region_formats_tab.rs`, `ui/region_formats_state.rs`): see the
  UI section.

## Accessibility keys engine

`accessibility_keys` (`src/accessibility_keys/`) reads and changes 18 settings
of the signed-in user (Sticky Keys, Filter Keys, Toggle Keys, Mouse Keys, key
underlines, notification time) through `SystemParametersInfoW`. It never writes
`HKCU\Control Panel\Accessibility` (or any other key): the registry is read
only, for the `.reg` net. Every SET runs on the job worker thread, always with
`SPIF_UPDATEINIFILE | SPIF_SENDCHANGE` and no separate broadcast.

- **Catalog** (`catalog.rs`): pure. `AkId` (18 ids in catalog order; `key()` is
  the join key between row, pending choice, store and History; `from_key` the
  way back; `bit()` the `dwFlags` bit of the 14 flag rows; `field()` the
  `MOUSEKEYS` member of the two sliders), `AkSection` (five), `Block` (the six
  GET / SET pairs: four structures and two plain values, with `get_action`,
  `set_action` and `ignore_mask`), `AkControl`, `AkValue` (`Flag(bool)` or
  `Number(u32)`, serialised as `{ kind, data }`). The issues are enums:
  `AkProblem` (refused before any SET), `AkFailure` (after writing started:
  `SetFailed`, `Unreadable`, `Unverified`, `Mismatch` per row,
  `OtherBitsChanged`, `HeldByUiEffects`, `StoreNotSaved`). Tests pin each bit,
  action and mask against its windows-sys constant.
- **Blocks and the read-modify-write** (`blocks.rs`): pure. `BlockValue` holds a
  structure's members without `cbSize`, or a plain value. `row_value` reads one
  row, `with_row` changes only that row's bit or field, and `other_changes`
  compares what was written with what was read back. Only the touched rows'
  bits and fields differ between the read and the SET, so every other bit and
  field, the state bits and the Filter Keys timings included, goes back as read.
  The readback ignores the block's `ignore_mask` (`STICKYKEYS` 0xFFFF0002,
  `FILTERKEYS` and `TOGGLEKEYS` 0x2, `MOUSEKEYS` 0xB3000002: the latched, locked
  and button state bits Windows changes by itself, and `*_AVAILABLE`) and the
  touched rows; any other difference is `OtherBitsChanged` (`OtherChanges`:
  the bits, the field names, and the untouched rows with before and after).
- **Validation** (`validate.rs`): pure. `check_value` (kind, then the range:
  10 to 360, 1000 to 5000, the six notification times) and `check_shape` (the
  kind only, used by a restore).
- **Backend** (`backend.rs`): the `AccessKeysApi` trait (`get`, `set`,
  `ui_effects`). `SpiAccessKeys` is the real one, only in `AppEnv::system`: the
  sized helpers for the four structures, `spi_get` and `SetCall::PvValue` for the
  two plain values. `FakeAccessKeys` holds a value per block, seeded with the
  values seen on the development PC, a call log, and switches to fail a GET or
  a SET per block, to keep another value (mismatch), to change a value after a
  SET or between the GET and the SET (a flipped preserved bit, an ignored state
  bit, a hot key), and to report UI effects off.
- **Store** (`store.rs`): `AkBackupStore` (`SnapshotStore<AkValue>`), saved
  through `persist`. `export_accessibility` writes the `.reg` net: the values
  directly in the six keys of `ACCESSIBILITY_KEYS`, read only, never imported by
  WinTune.
- **Scan** (`scan_accessibility_keys`): one GET per block and the account check.
  Never a SET. A block whose GET fails locks its rows. The scan keeps the whole
  structures, which the Filter Keys confirmation reads for the timings.
- **Apply** (`apply_accessibility_keys`): the account check; every change
  validated (any problem refuses); each touched block read (a failed read
  refuses); the snapshots on first touch from that read (`keyboard_cues`
  included, whatever UI effects reads); the store saved and the `.reg` written
  (a failed `.reg` puts the store back, in memory and on disk; nothing is
  applied). Then one write per touched block in catalog order. Each write is a
  fresh GET right before the SET (the first read is older than the store save
  and the `.reg`, and a hot key may have changed the structure), the SET of the
  whole structure, and the readback GET. A failed fresh GET writes nothing to
  that block; a failed SET or a failed readback is reported; the next block is
  still written.
- **Forget** each snapshot whose readback equals its original, then save the
  store if it changed (`StoreNotSaved`). A refused SET or a failed fresh GET has
  no readback: its after value is the value read before the writes, so a
  first-touch snapshot it took is forgotten. An `Unverified` or `HeldByUiEffects`
  row keeps its snapshot.
- **`HeldByUiEffects`**: when the `keyboard_cues` readback differs, the engine
  reads `SPI_GETUIEFFECTS`. Off means Windows may be holding the value off: the
  failure is `HeldByUiEffects`. A failed read of it cannot tell the two apart:
  `Unverified`.
- **Restore** (`restore_accessibility_keys`): the account check, then per id: an
  unknown id (`UnknownSetting`), a missing snapshot (`NoOriginal`) and a stored
  value of the wrong kind (`Invalid { rule: WrongShape }`) are reported and
  skipped while the others are restored. The remaining ids are grouped by block
  and each block is written by the same read-modify-write with the stored
  originals, so a restore of one row leaves the other rows as they are now. Each
  write is read back and the snapshot forgotten on a match. No `.reg`.
  `AkReport.issues` match `report.errors` one to one; the History lines are
  English (`english_issue`), and the UI translates the enums.
- **Drift test** (`mod.rs`): `registry-reference.md`'s `## Accessibility keys`
  section names every id, every SET action and every row bit in hex, the six
  keys of `ACCESSIBILITY_KEYS` as `HKCU\...`, the store file,
  `SystemParametersInfoW`, `SPIF_UPDATEINIFILE` and the pre-merge checklist
  heading. It reads only that section, up to the next `## ` heading, with LF
  or CRLF endings.
- **Page** (`ui/accessibility_keys_tab.rs`, `ui/accessibility_keys_state.rs`):
  see the UI section.

## User folders engine

`user_folders` (`src/user_folders/`) reads and changes where Windows keeps six
folders of the signed-in user (Desktop, Documents, Downloads, Music, Pictures,
Videos) through `SHGetKnownFolderPath` and `SHSetKnownFolderPath`. It never writes
`User Shell Folders` or `Shell Folders`: the registry is read only, for the `.reg`
net and the two policy values. It never moves, copies or deletes a file.

- **Catalog** (`catalog.rs`): pure. `UfId` (six ids in catalog order, which is
  also the write order; `key()` joins row, pending choice, store and History;
  `guid()`, `value_name()` and `default_leaf()`), and the `KF_FLAG_*` values. Tests
  pin each GUID and flag against its windows-sys constant. The same file holds
  the eight place GUIDs the rules compare with.
- **Paths** (`paths.rs`): pure. `normalize_path` gives the accepted form (the one
  that is written, shown and compared), `path_key` the case-insensitive key,
  `same_path` and `is_inside` the comparisons, and `MAX_PATH_UNITS` (259) the
  length limit that the English and translated texts both read.
- **Validation** (`validate.rs`): pure, on facts. `check_target` runs the rules in
  order (empty, not absolute, network, relative parts, trailing space or dot,
  too long, unreadable, not a fixed drive, missing, not a folder, drive root,
  overlap, profile, system location, OneDrive), `check_overlap` the overlap rule
  on both forms, and `lock_of` the locks. `PathFacts` (`facts.rs`) is what a probe
  saw: kind, drive type, volume root and final form.
- **Backend and COM scope** (`backend.rs`): the `FoldersApi` trait (`get`,
  `get_default`, `set`, `create_current`, `places`, `policy`, `probe`).
  `ShellFolders` is the real one, only in `AppEnv::system`. Every known-folder call
  runs inside a `ComScope`: `CoInitializeEx` multithreaded, balanced by
  `CoUninitialize` only when it succeeded, and `RPC_E_CHANGED_MODE` accepted as
  already initialized. The returned path is always freed with `CoTaskMemFree`.
  `probe_path` reads the drive type first and goes further only on a fixed or a
  removable drive, so a mapped network drive cannot stall WinTune and a folder
  deleted from an SD card still reads as missing. `FakeFolders` (tests only) holds
  a path and a default per folder, a directory table, a call log and switches to
  fail a call or keep another path.
- **Scan** (`scan_user_folders`): per folder the live path, the default and the
  probes of the live path, the default and the stored original; then the places,
  the policy and the account. Never a SET and never a create. `UfScan::lock`
  turns a probed live path and the policy into `UfLock`.
- **`pending.rs`**: pure. The page's own validation, for display only. It calls
  the engine's `check_target` and `check_overlap` on the scan's facts, so page and
  engine cannot disagree on a rule. `resolve_pending` resolves one choice into a
  `UfPending` (the UI state's `uf_changes()` builds the changes), `pending_rules` gives the rule a choice breaks (an unreadable place
  makes every choice `Unreadable`), `is_default_choice` tells a choice equal to the
  Windows default, and `restore_blocker` the folder that stands in the way of an
  original. The engine stays the authority.
- **Apply** (`apply_user_folders`, with `steps.rs`): `steps.rs` holds what Apply
  and Restore share: `UfOptions`, `UfReport`, the account and policy gate, the
  fresh reads, `probe_live`, one SET with its readback, and the forget-and-save.
  Apply runs in the order of the registry reference: account and policy, a fresh
  read of all six folders and the places, the Windows defaults, the probes, the
  locks and rules (any problem refuses the whole Apply), the snapshots on first
  touch, the store and the `.reg` (a failure puts the store back and applies
  nothing), then one SET per folder, with the create GET only for a Windows
  default target, and a readback. `probe_live` probes every live path in a local
  form (a network path gets no probe), not only the touched ones, so a junction on an untouched folder is seen by the overlap
  rule. A failed SET, create or readback is reported and the next folder is still
  written. A snapshot whose readback equals its original is forgotten.
- **Restore** (`restore.rs`, `restore_user_folders`): the same gate and fresh
  reads and the same `probe_live`, then per stored id: an unknown id, a missing
  original, a lock, an original that no longer qualifies (a bad form, a drive
  that is neither fixed nor removable, `OriginalMissing`, `Unreadable`) or an
  overlap is reported and the others are still restored. The stored path is set
  as saved, read back, and the snapshot dropped only on a match. No `.reg`. The
  swap-back case (an original that is another folder's current location) is
  refused by the overlap rule; the engine is unchanged and the page explains it.
- **Locks**: `DisablePersonalDirChange` (policy, HKCU) blocks every Apply and
  Restore; a live path inside OneDrive (`ManagedByOneDrive`, by policy when
  `KFMBlockOptOut` is set for a KFM folder) or on a network location
  (`ManagedNetwork`) locks that row. The page takes no pending choice for a locked
  row.
- **Store** (`store.rs`): `UfBackupStore` (`SnapshotStore<String>`) saved through
  `persist`; `export_user_folders` writes the `.reg` net, the values directly in
  the two keys, read only, never imported by WinTune.
- **Drift test** (`mod.rs`): `registry-reference.md`'s `## User folders` section
  names every id, GUID and `User Shell Folders` value name, the eight place
  GUIDs, the two registry keys, the four `KF_FLAG_*` names, the store file, the
  API and policy names, the pre-merge checklist heading and its items 1 to 16. It
  reads only that section, with LF or CRLF endings.
- **Page** (`ui/user_folders_tab.rs`, `user_folders_rows.rs`,
  `user_folders_state.rs`, `user_folders_jobs.rs`, `user_folders_confirm.rs`): see
  the UI section.

## Safety model (every module that writes to the registry)

1. **Validate.** Values that would hit the wrong place are refused: path
   characters, reserved names, duplicates.
2. **Snapshot on first touch.** The original state of each key or value is
   recorded once, the first time WinTune touches it, and kept until restored.
3. **Persist, then write.** The snapshot store and a `.reg` export are written
   **before** any registry change. If either fails, nothing is applied.
4. **Report every failure.** Nothing is swallowed. A snapshot is dropped only
   after a restore fully succeeded.

## UI

- `ui/mod.rs` holds `WinTuneApp`, `ActiveTab` (the navigation list) and
  `AppEnv`. `AppEnv` carries the targets, store paths, notifications and
  user label, and tests replace it with a sandboxed one.
- **The frame** (`ui/shell.rs`). A grouped navigation on the left, one page
  in the middle, and two kinds of notice: toasts for results and a progress
  bar while a job runs. The pages are Home, File associations, Explorer &
  Taskbar, Start & Privacy, Context menu, Startup apps, Environment variables, Mouse & keyboard, Visual effects, Region formats, Accessibility keys, User folders, Icons, History and Settings. Home (`home.rs`) shows one tile per
  module (the Startup apps tile reads "{n} apps, {m} turned off", counting
  every item that is not On; the Environment variables tile reads "{n} variables, {m} folders in Path",
  counting `Path` among the variables; the Mouse & keyboard tile reads "{n} settings changed by WinTune",
  this user's snapshot count; the Visual effects tile reads "{n} effects changed by WinTune", the same count with the master's companions left out; the Region formats tile reads "{n} formats changed by WinTune", this user's snapshot count; the Accessibility keys tile reads "{n} accessibility settings changed by WinTune", the same count; the User folders tile reads "{n} folders changed by WinTune", this user's snapshot count), a drift banner and the recent operations. Settings (`settings.rs`)
  and History (`history_panel.rs`) are pages too. `config.json` is saved by `autosave.rs`
  one second after the last edit, and always before the window closes.
- **`open_page` is the single entry** for switching page. It reloads the
  stores and refreshes statuses (never under a running job), so every
  navigation click, Home tile and "Review" link goes through it. Do not set
  `active_tab` directly. It also closes any open popup.
- **History labels.** `history.jsonl` stores English labels. They are
  translated only when drawn, by `history_module` and `history_action` in
  `i18n/messages.rs`; unknown labels are shown as stored.
- **Startup apps modules.** `startup_tab.rs` draws the page,
  `startup_state.rs` holds the scan job and the pending choices, the apply
  and restore jobs live in `jobs.rs` (`start_startup_apply`,
  `start_startup_restore`, `finish_startup_job`), and `history_panel.rs` and
  `originals.rs` add the History filter and the Saved originals group.
- **Environment variables modules.** `environment_tab.rs` draws the page,
  `environment_state.rs` holds the scan job and the pending edits, the apply
  and restore jobs live in `jobs.rs`, and `history_panel.rs` and `originals.rs`
  add the History filter and the Saved originals group (a rename's two rows
  restore together).
- **Mouse & keyboard modules.** `mouse_keyboard_tab.rs` draws the page,
  `mouse_keyboard_state.rs` holds the scan job and the pending choices, the
  apply and restore jobs live in `jobs.rs`, and `history_panel.rs` and
  `originals.rs` add the History filter chip (the filter row scrolls
  horizontally, as eight chips no longer fit) and the Saved originals group.
- **Visual effects modules.** `visual_effects_tab.rs` draws the page (six
  kit sections, a `SettingRow` per effect, the **For appearance** and **For
  performance** presets that only fill pending choices, a disabled row with a
  hover reason, the account banner and a link to Mouse & keyboard for drag full
  windows), `visual_effects_state.rs` holds the scan job and the pending
  choices (a scan and a gate turned off drop the choices of rows now disabled),
  the apply and restore jobs live in `jobs.rs`, and `history_panel.rs` and
  `originals.rs` add the History filter chip and the Saved originals group
  (companions are not listed; the master's row says "also restores {0}
  effects"). Nav icon `E771`.
- **Region formats modules.** `region_formats_tab.rs` draws the page (the
  Regional format card with its Settings button, four kit sections, a
  `SettingRow` per format with a `kit::dropdown` or `kit::text_field`, the
  preview or sample under it, the `…` menu with "Windows default" and "Restore
  original", the **ISO 8601** and **Format defaults** presets that only fill
  pending choices, and the account banner). `region_formats_state.rs` holds the
  scan job and the pending values (`rf_pending`), plus three pieces of UI
  state: the per-row "Custom…" flags (`rf_custom_open`: set by picking
  "Custom…" or by a pending picture that is in no entry, cleared only when
  another entry is picked), the remembered locale (`rf_last_locale`: a scan
  that reads another locale name drops every pending value and closes every
  "Custom…" field, with a toast when that dropped something; a failed locale
  read neither drops nor replaces it; Apply passes it to the engine, which
  refuses the apply when Windows now reports another name) and the preview cache (`rf_previews`,
  keyed by picture kind and picture, cleared by every scan). The apply and
  restore jobs live in `jobs.rs` (`start_rf_apply`, `RunningJob::RegionFormats`),
  and `history_panel.rs` and `originals.rs` add the History filter chip and the
  Saved originals group (the value shown as outside its control, plus "(saved
  under fr-FR)" when the snapshot's locale is not the scan's). Nav icon `E774`.
- **Accessibility keys modules.** `accessibility_keys_tab.rs` draws the page
  (five kit sections, a `SettingRow` per setting with a toggle, a
  `kit::slider`, a `kit::segmented` or a `kit::dropdown`, the **Turn off all
  shortcuts** header button that only fills pending choices, the `...` menu with
  "Restore original" shown only once a snapshot exists, a note on
  `filter_shortcut` while Filter Keys is on, the Filter Keys confirmation
  dialog, and the account banner). `accessibility_keys_state.rs` holds the scan
  job and the pending choices (a scan drops the choices of rows it locks), the
  apply and restore jobs live in `jobs.rs`, and `history_panel.rs` and
  `originals.rs` add the History filter chip and the Saved originals group. The
  Mouse & keyboard Filter Keys note has an "Open Accessibility keys" action that
  goes through `open_page`. After an Accessibility keys job the Mouse &
  keyboard scan is requested again. Nav icon `E776`.
- **User folders modules.** `user_folders_tab.rs` draws the page (a `SettingRow`
  for each of the six folders with its current path, a `Change...` button that
  opens the folder picker, the `...` menu with Restore original, Windows default,
  Open folder and Open old folder, a state pill, one note line per row, the
  account banner that replaces the folder list, and the policy warning above
  the rows, which stay visible but read-only); `user_folders_rows.rs` builds the row
  models. The note line shows, in order, the first that applies: the lock note,
  the pending "Now: ..." with its rule, "Folder missing", then "Files already in
  the old folder stay there". An invalid choice has a red "Not applied" pill.
  `user_folders_state.rs` holds the scan job and the pending choices (a locked row
  takes no choice, and a scan drops its pending entry), `user_folders_jobs.rs` the
  Apply and Restore jobs, and `user_folders_confirm.rs` the confirmation dialogs
  (old to new lines, the files and Desktop sentences, and the swap-back line).
  `jobs.rs` and `confirm.rs` only gain variants and dispatch arms.
  **Restore original** is disabled with the reason when another folder is in the
  way. `history_panel.rs` and `originals.rs` add the History filter chip and the
  Saved originals group. Nav icon `E8F1`.
- **One file per page.** The two tweak tabs share `tweaks_tab.rs`, and each
  shows its own `TweakGroup`s. They are kit pages: a section per group, a
  `SettingRow` per tweak with its state pill, and a `…` menu on rows that
  have a saved original (it holds "Restore original").
- **Jobs.** Long operations (apply, rollback, tweaks, icon pack) run on a
  background thread through `ui/jobs.rs`. Only one runs at a time, and none
  starts while a confirmation dialog is open. If you close the window during
  a job, it closes once the job finishes.
- **Rule status.** `rule_status.rs` refreshes the live state of the rules on
  a background job at startup, after each job, and on demand.
- **UI tests.** They run headless: `ctx.run` in an `egui::Context` with the
  fixture from `ui/test_support.rs` (temp folder plus registry sandbox).

## Translations (`src/i18n/`)

- **Catalogs** are `.resx` files in `i18n/`: `strings.resx` is English and
  `strings.<code>.resx` is any other language. `build.rs` scans that folder
  and generates the language table (English first, then by code), so a new
  file is picked up with no code change. They are embedded in the binary and
  parsed once (`resx.rs`).
- **`Tr`** is a small copyable handle on one language. `tr.t(key)` looks the
  key up in the language, then in English, then returns the key itself, so
  a missing translation never panics or shows a blank. `tr.t_args(key, &[..])`
  fills `{0}`, `{1}` placeholders (`{{` and `}}` are literal braces in `t_args` only, not in `t`).
  `Tr::languages()` lists the shipped codes with each language's own name
  (the `language.name` key).
- **Engines return codes, not text.** `RuleProblem`, `DriftReason`,
  `CustomReason` and `LoadError` are enums. `i18n/messages.rs` turns them
  into text in the chosen language (a raw OS or serde detail stays as it is,
  inside a translated sentence), and also holds the tweak titles, descriptions and group
  titles (looked up by `TweakGroup` id).
- **Tests** (`src/i18n/tests.rs`) keep the catalogs honest: every shipped
  language is complete (a missing key would silently fall back to English), no language has keys English lacks, placeholders match English,
  every engine message and tweak text exists in every shipped language, and
  every key used in the code exists in English.

## UI kit (`src/ui/kit/`)

The kit is the only place that decides how things look. **New screens never set
colors, sizes or fonts**: they call kit controls and read tokens.

- **Tokens** (`tokens.rs`): the `Palette` for light and dark (opaque colors,
  in the spirit of Windows 11 Settings), plus `space`, `radius` and
  `text_size`.
- **Styles** (`style.rs`): the theme lives here. `install_styles` builds one
  egui style per theme, once. `set_theme_mode` maps `ThemeMode` (System,
  Light, Dark; the type is in `src/models.rs`, because `config.json` stores
  it) to egui's
  theme preference, so System follows Windows and switching rebuilds nothing.
  `current_palette` and `resolved` give screens the theme in use.
- **Fonts** (`fonts.rs`): Segoe UI Variable (or `segoeui`) and `seguisb`
  (semibold) are loaded from the Windows fonts folder at runtime, never
  bundled. Each file is checked to be a valid font before egui sees it, and
  anything missing keeps egui's built-in font. `FontReport` says what loaded.
- **Icons** (`icons.rs`): the `Icon` enum, drawn from Segoe Fluent Icons, or
  Segoe MDL2 Assets on older Windows. Without an icon font the caller gets
  `None` and draws text.
- **Components**: `controls.rs` (toggle, pill, status dot, segmented,
  disclosure, the `…` overflow menu with its `OVERFLOW_BUTTON` size, and the
  shared `primary_button` / `secondary_button` at `BUTTON_HEIGHT`),
  `surfaces.rs` (card, section, `SettingRow` and `show_with_note`, banner,
  empty state), `nav.rs`
  (navigation sidebar, page header), `feedback.rs` (action bar, toasts,
  dialog).

`kit::slider` moves a copy of its value, clamped into the span and rounded to
the steps, and changes `*value` only when the user moves the knob. A live value
outside the span or off the steps is shown as it is and kept until then. This
applies to every slider: Mouse & keyboard, Visual effects and Accessibility
keys.

The File associations screen is built on the kit. It has a rule list on
the left (search, add, state dots) and the selected rule's detail on the
right, with the less common settings under Advanced options. Choosing an
icon opens the icon picker (`icon_picker.rs`), a dialog over a shared icon
grid. The user no longer goes to the Icons page to assign an icon.

A page body goes in `WinTuneApp::page_panel` (the central panel with the
kit's margins) and starts with `kit::page_header`.

One action bar is drawn per frame. A page with `ActiveTab::owns_action_bar`
set draws its own bar (`page_action_bar` in `shell.rs`), and the shell draws
only the job's progress bar for the others. Three pages do: File associations, Explorer & Taskbar and
Start & Privacy. A tweak page's bar counts only its own pending changes, and
Discard and Apply touch only its own groups. Toasts sit above that bar.

The Icons page (`gallery_tab.rs`) is a browse-only kit page: a search box,
category chips and a grid of tiles. Tiles do not react. The icon folder is
shown read-only, with a link to Settings, where it is edited.

The History page has two sections, in this order. **Saved originals**
(`originals.rs`) lists the snapshots in `backups.json` and
`tweaks-backups.json`, grouped by module (a snapshot of a tweak that no
longer exists goes under "Other", with its raw id; it is listed but cannot be
restored, because the engine rejects an unknown id). Each item, and each
group, has a restore button that asks first and then runs one existing job
(`start_rollback` or `start_restore_tweaks`). Each group has its own
"Restore all", but there is no global restore-everything button. Opening
History reloads both stores, unless a job runs. An unreadable store disables
only its own groups. **Operations** (`history_panel.rs`) is the module filter
and one expandable row per entry of `history.jsonl`: the 20 most recent
matching entries, and a "Show all" button for the rest. There is no Rollback
tab: History replaced it. The file-association rollback itself is still an
engine operation (`associations::rollback`), run from History.

Every screen is on the kit. The old `theme.rs` helpers are gone.

## Adding a customization module

See [CONTRIBUTING.md](CONTRIBUTING.md#adding-a-tweak-or-a-module).

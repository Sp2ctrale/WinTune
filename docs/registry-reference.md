# Registry reference

This page lists every registry key and value WinTune can write, and how it
undoes each change. A unit test (`tweaks::tests::the_registry_reference_lists_every_tweak`)
fails if a tweak is added to the catalog without being listed here.

All paths of the tweak modules are relative to `HKEY_CURRENT_USER` (HKCU),
the account WinTune runs as. "Off" is the value Windows uses by default; a
missing value is also read as "off". **Restore original** does not write
"off": it puts back exactly what was there before WinTune first changed the
setting, including "not set".

Abbreviations: `CV` = `Software\Microsoft\Windows\CurrentVersion`.

## File associations (HKLM and HKU)

Applying a rule (for example `.rs` → `CustomRustFile`) writes:

| Key | Change | Undone by |
| --- | --- | --- |
| `HKLM\SOFTWARE\Classes\<ProgID>` | Description, `DefaultIcon`, `shell\open\command` (REG_EXPAND_SZ), optional `shell\edit`, `shell\runas` and custom verbs | Rollback restores the key's original tree (or deletes it if WinTune created it) |
| `HKLM\SOFTWARE\Classes\<ext>` | Default value = ProgID, `PerceivedType`, `Content Type`; the previous ProgID is added to `OpenWithProgids` (REG_NONE) | Rollback restores the original tree |
| `HKU\<SID>\Software\Classes\<ext>` | Deleted when "Clean per-user overrides" is checked | Rollback restores it (for each signed-in user) |
| `HKU\<SID>\CV\Explorer\FileExts\<ext>` | Deleted when "Reset Explorer UserChoice override" is checked | Rollback restores it (see the UserChoice limit in the README) |

Refused names: structural `Classes` keys (`CLSID`, `Interface`,
`Wow6432Node`, `Directory`, `Folder`…), executable launch types (`exefile`,
`lnkfile`, `batfile`…) and the extensions `.com`, `.cpl`, `.dll`, `.exe`,
`.lnk`, `.msi`, `.msp`, `.pif`, `.scr`, `.sys`, `.url`.

## Explorer & Taskbar

| Id | Setting | Path (HKCU) | Value | On | Off | Visible | Windows |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `show_extensions` | Show file extensions | `CV\Explorer\Advanced` | `HideFileExt` | 0 | 1 | new windows | 10, 11 |
| `show_hidden` | Show hidden files | `CV\Explorer\Advanced` | `Hidden` | 1 | 2 | new windows | 10, 11 |
| `show_protected_os_files` | Show protected system files | `CV\Explorer\Advanced` | `ShowSuperHidden` | 1 | 0 | new windows | 10, 11 |
| `open_this_pc` | Open Explorer to This PC | `CV\Explorer\Advanced` | `LaunchTo` | 1 | 2 | new windows | 10, 11 |
| `full_path_title` | Full path in the title bar | `CV\Explorer\CabinetState` | `FullPath` | 1 | 0 | Explorer restart | 10, 11 |
| `compact_mode` | Compact view | `CV\Explorer\Advanced` | `UseCompactMode` | 1 | 0 | new windows | 11 |
| `item_checkboxes` | Item check boxes | `CV\Explorer\Advanced` | `AutoCheckSelect` | 1 | 0 | new windows | 10, 11 |
| `hide_recent_files` | Hide recent files in Quick access | `CV\Explorer` | `ShowRecent` | 0 | 1 | new windows | 10, 11 |
| `hide_frequent_folders` | Hide frequent folders in Quick access | `CV\Explorer` | `ShowFrequent` | 0 | 1 | new windows | 10, 11 |
| `classic_context_menu` | Classic right-click menu (**unofficial**) | `Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32` | key, empty default value | present | `{86ca1aa0-…}` tree deleted | Explorer restart | 11 |
| `taskbar_left` | Align taskbar to the left | `CV\Explorer\Advanced` | `TaskbarAl` | 0 | 1 | instantly | 11 |
| `hide_task_view` | Hide the Task View button | `CV\Explorer\Advanced` | `ShowTaskViewButton` | 0 | 1 | instantly | 10, 11 |
| `hide_search` | Hide the taskbar search | `CV\Search` | `SearchboxTaskbarMode` | 0 | 1 (search icon) | instantly | 10, 11 |

## Start & Privacy

| Id | Setting | Path (HKCU) | Value | On | Off | Windows |
| --- | --- | --- | --- | --- | --- | --- |
| `start_recommendations` | Hide recommendations in Start | `CV\Explorer\Advanced` | `Start_IrisRecommendations` | 0 | 1 | 11 |
| `start_more_pins` | More pins in Start | `CV\Explorer\Advanced` | `Start_Layout` | 1 | 0 | 11 |
| `start_hide_recent_apps` | Hide recently added apps | `CV\Start` | `ShowRecentList` | 0 | 1 | 11 |
| `start_show_all_pins` | Show all pins by default | `CV\Start` | `ShowAllPinsList` | 1 | 0 | 11 |
| `no_app_launch_tracking` | Don't track app launches | `CV\Explorer\Advanced` | `Start_TrackProgs` | 0 | 1 | 10, 11 |
| `no_recent_documents` | Don't show recent files | `CV\Explorer\Advanced` | `Start_TrackDocs` | 0 | 1 | 10, 11 |

All values are REG_DWORD, and every Start & Privacy change is picked up the
next time Start opens.

## Context menu

Keys the Context menu module works with (all under `HKEY_CURRENT_USER`, so no
elevation is needed; HKCU entries are merged over HKLM by `HKCR`):

| Key | Used for |
| --- | --- |
| `Software\Classes\*\shell\<verb>` | Entries for every file |
| `Software\Classes\Directory\shell\<verb>` | Entries for folders |
| `Software\Classes\Drive\shell\<verb>` | Entries for drives |
| `Software\Classes\Directory\Background\shell\<verb>` | Entries for the folder background (not probed) |
| `<verb>\command` (default value) | Command line. Placeholder for the clicked item: `%1` for Files (`*`), Folders (`Directory`) and Drives (`Drive`); `%V` for the folder background (`Directory\Background`, which Explorer also shows on a drive root's empty area). WinTune quotes it and adds a dot or `\.` where a drive root can arrive (see "What WinTune writes") |
| `Software\Microsoft\Windows\CurrentVersion\Shell Extensions\Blocked` | Value name = handler CLSID, data `""` (undocumented) |

Values on a verb key: `MUIVerb` (label), `Icon` (path, optionally `,index`),
`Extended` (only with Shift), `ProgrammaticAccessOnly` (hides the verb from
the menu). `MUIVerb`, `Icon` and `ProgrammaticAccessOnly` are described in
Microsoft Learn, *Creating Shortcut Menu Handlers* / *Customizing a Shortcut
Menu*. `Blocked` is undocumented.

### What WinTune writes

For each entry and each place it is ticked for, WinTune creates one verb key
`HKCU\Software\Classes\<class>\shell\WinTune.<id>` (`<id>` is `e1`, `e2`, ...)
with these values. Nothing is written under `HKLM`, and only keys named
`WinTune.*` are ever created or deleted.

| Place | `<class>` | Placeholder written for a program that takes the path as an argument (VS Code, any `.exe`) |
| --- | --- | --- |
| Folders | `Directory` | `%1` |
| Folder background | `Directory\Background` | `%V\.` |
| Drives | `Drive` | `%1.` |
| Files | `*` | `%1` |

| Value | Type | Content |
| --- | --- | --- |
| `MUIVerb` (on the verb key) | REG_SZ | The entry's label, trimmed, with each `&` written as `&&` (a single `&` would turn the next letter into an accelerator). A label starting with `@` is refused: `MUIVerb` reads it as an indirect string (`@file,-id`) |
| `Icon` (on the verb key) | REG_SZ | The icon file chosen for the entry, else the program's `.exe`, in quotes |
| `command\(Default)` | REG_SZ | See below |

Command line by program (`<exe>` is the program's full path). A drive root
ends in a backslash (`C:\`), and `\"` would be read as an escaped quote and
leave `C:"`. So Drives passes `%1.` (`C:\.`), and the folder background, which
Explorer also shows on a drive root's empty area, passes `%V\.` (`C:\\.` there,
`C:\folder\.` in a folder; all name the same folder). Folders and Files pass
the plain placeholder.

| Program | Folders | Folder background | Drives | Files |
| --- | --- | --- | --- | --- |
| VS Code, any `.exe` | `"<exe>" "%1"` | `"<exe>" "%V\."` | `"<exe>" "%1."` | `"<exe>" "%1"` |
| Windows Terminal | `"<exe>" -d "%V"` | `"<exe>" -d "%V\."` | `"<exe>" -d "%V."` | refused |
| PowerShell | `"<cmd.exe>" /s /c "pushd "%V" && "<exe>" -NoExit"` | same | same | refused |
| Command Prompt | `"<exe>" /s /k pushd "%V"` | same | same | refused |

Terminal, PowerShell and Command Prompt start in a folder, so they are refused
on Files. The PowerShell and Command Prompt presets go through `cmd.exe`
(PowerShell with `pushd`, so a network folder gets a temporary drive letter)
because cmd's quoting copes with apostrophes in folder names. Known limits:
`cmd` expands `%VAR%` text inside a folder name, in both presets; and a
semicolon in a folder name can break Windows Terminal's `-d`, which splits its
command line at semicolons. Apply makes the keys match the list: the verb key of a removed
entry, or of a place that was unticked, is deleted. Before the first change to
a key, its original state is saved in
`%ProgramData%\Wintune\context-menu-backups.json` (per user, by key path) and
a `.reg` export is written; History, Saved originals, Context menu puts it
back. On Windows 11 these entries appear under "Show more options".

### Hiding and renaming existing entries

Written by the Context menu page (Windows and Other programs). Nothing is
written under `HKLM`. Before each first change, the slot is snapshotted in
`context-menu-backups.json` (per user, by slot) and a `.reg` is exported.

| Action | Key | Value | Content |
| --- | --- | --- | --- |
| Hide a verb | `HKCU\Software\Classes\<class>\shell\<verb>` (a copy of the HKLM verb key, with no `command` of its own) | `ProgrammaticAccessOnly` | REG_SZ `""` |
| Show a verb | same | `ProgrammaticAccessOnly` removed | The HKCU copy is deleted if WinTune created it and it is now empty |
| Rename a verb | same | `MUIVerb` | REG_SZ, 1 to 80 characters, each `&` written as `&&`, no leading `@` |
| Reset a name | same | `MUIVerb` | The value of the first snapshot, or removed if the verb had none. Plain hide and show never touch `MUIVerb` |
| Hide a shell extension or modern entry | `HKCU\Software\Microsoft\Windows\CurrentVersion\Shell Extensions\Blocked` | `{CLSID}` | REG_SZ `""` (undocumented: rows carry an Unofficial pill) |
| Show it | same | `{CLSID}` | Value deleted |

**Restore original** (History, or a row's `…` menu) puts back only what
WinTune changes. On a verb's HKCU copy that is `ProgrammaticAccessOnly` and
`MUIVerb`: each returns to its value in the snapshot, or is removed if the
snapshot had none; the copy is then deleted only if WinTune created it and it
is empty (never a tree delete). Anything a program wrote in that key since
(command, icon, other values) stays. A copy that no longer exists is not
recreated. A `Blocked` value and a `WinTune.*` key come back exactly as
snapshotted.

When an Apply brings a slot back to its original (a copy WinTune created is
deleted again, both values equal the snapshot's, or a `Blocked` value is
present or absent as before), its snapshot is dropped and the store saved
again: no Restore original is offered for a state that is already the
original, so a key a program writes later is never touched.

A CLSID found in `HKLM\...\Shell Extensions\Blocked` is hidden for every
account. WinTune cannot change that: the row is shown locked, with its toggle
disabled. The scan lists verbs and handlers under `shell` and
`shellex\ContextMenuHandlers` of `*`, `AllFilesystemObjects`, `Folder`,
`Directory`, `Directory\Background` and `Drive`, in HKCU and HKLM `Classes`.

### Real-machine probe

Script: `scripts/context-menu-probe.ps1` (Windows PowerShell 5.1, unelevated).
It reads menus with `Shell.Application ... ParseName(...).Verbs()` (classic
verbs and shellex handlers; modern entries are not listed), compares labels
with `&` removed, never calls `DoIt()`, and restores every key it touched.
Run on Windows `10.0.26300.0` (Windows 11), French UI.

| Check | Result | Evidence |
| --- | --- | --- |
| 1. Own verb with `MUIVerb` `WinTune probe é'`, `Icon`, `command`, under `Directory`, `Drive` and `*` | PASS | The verb shows in `Verbs()` of a folder named `probe 'é x`, of drive `C:\` and of a temp file. Quotes and accents in the label and path are fine. |
| 2a. HKCU copy of an HKLM `Directory\shell` verb with only `ProgrammaticAccessOnly` = `""` | PASS | `AnyCode` ("Open with Visual Studio") disappears from `Verbs()`. |
| 2b. Same HKCU copy with only `MUIVerb` = `Probe renamed` | PASS | The label changes to `Probe renamed`; the old label is gone; `HKCR\Directory\shell\AnyCode\command` still returns the HKLM command line (HKCU copy has no `command` of its own). |
| 3. `{596AB062-B4D2-4215-9F74-E9109B0A8153}` (Restore previous versions) as a value in HKCU `Blocked` | PASS (new-process read) | Precondition: the verb "Restaurer les versions précédentes" is present in `Verbs()` of `C:\Windows` (read from a new PowerShell process, before the write). After the write, a new PowerShell process no longer lists it and nothing else vanished (19 verbs before, 18 after). A first attempt that read before and after in the same process saw no change (24 and 24): an in-process handler cache hides the effect, so always re-read in a new process. Proves only `Verbs()` from a fresh non-Explorer process; Explorer itself and an Explorer restart are untested. |

Consequences: hiding a system (HKLM) classic verb with a
`ProgrammaticAccessOnly` HKCU copy and renaming it with a `MUIVerb`-only copy
both work without touching HKLM. `Blocked` hides a shellex handler's verb in
a fresh process; whether the open Explorer honours it immediately is still to
be confirmed by the owner (PR 2 / spec section 8).

### Windows entries WinTune can hide

Read on this machine (Windows 11 build 26300), read-only. CLSIDs and their
friendly names come from `HKCR\CLSID`; places come from the `shellex` keys
that reference them. A Clsid entry is hidden by adding its CLSID to HKCU
`Blocked`. A Verbs entry is hidden with a `ProgrammaticAccessOnly` HKCU copy of
the verb.

| id | Mechanism | Places | OS | Presence | Also affects | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| `open_in_terminal` | Clsid `{9F156763-7844-4DC4-B2B1-901F640F5155}` | Folder, Background | Any | Packaged COM class registered: `Software\Classes\PackagedCom\ClassIndex\{9F156763-…}` in HKCU or HKLM | none | Not a classic verb. Terminal's AppxManifest declares `desktop5:Verb Id="OpenTerminalHere"` on `Directory` and `Directory\Background`. Read here: `HKLM\Software\Classes\PackagedCom\ClassIndex\{9F156763-7844-4DC4-B2B1-901F640F5155}` exists, default value `Microsoft.WindowsTerminal_1.25.3131.0_x64__8wekyb3d8bbwe`. The `wt.exe` alias is not the evidence: it can exist without the package (or be turned off while Terminal is installed). |
| `share` | Clsid `{E2BF9676-5F8F-435C-97EB-11607A5BEDF7}` | Files, Folder | Any | CLSID registered | none | Friendly name "Ribbon Modern Share Verb". |
| `give_access` | Clsid `{F81E9010-6EA4-11CE-A7FF-00AA003CA9F6}` | Files, Folder, Background, Drive | Any | CLSID registered | Sharing tab of folder and drive Properties | Friendly name "Shell extensions for sharing". Also listed under `Directory` and `Drive` `PropertySheetHandlers`. |
| `previous_versions` | Clsid `{596AB062-B4D2-4215-9F74-E9109B0A8153}` | Files, Folder, Drive | Any | CLSID registered | Previous Versions tab of Properties | Friendly name "Previous Versions Property Page". Also listed under `AllFilesystemObjects`, `Directory` and `Drive` `PropertySheetHandlers`. |
| `include_in_library` | Clsid `{3DAD6C5D-2167-4CAE-9914-F99E41C12CFA}` | Folder | Any | CLSID registered | none | Friendly name "Include In Library Sub Context Menu". |
| `pin_to_start` | Clsid `{470C0EBD-5D73-4D58-9CED-E91E22E23282}` | Folder | Any | CLSID registered | Pin to Start on programs and shortcuts | Friendly name "Pin To Start Screen verb handler". Also listed under `exefile`, `mscfile` and the `Launcher.*` classes. |
| `send_to` | Clsid `{7BA4C740-9E81-11CF-99D3-00AA004AE837}` | Files, Folder | Any | CLSID registered | none | Friendly name "Microsoft SendTo Service". |
| `cast_to_device` | Clsid `{7AD84985-87B4-4A16-BE58-8B72A5B390F7}` | Files | Any | CLSID registered | none | Friendly name "Play To menu". |
| `scan_with_defender` | Clsid `{09A47860-11B0-4DA5-AFA5-26D86198A780}` | Files, Folder, Drive | Any | CLSID registered | none | Friendly name "EPP" (Defender); the friendly name is empty on the key itself. |
| `pin_to_quick_access` | Verbs `Folder\pintohome`, `Drive\pintohome` | Folder, Drive | Any | Verb exists | none | Verbs under HKLM `Folder\shell` and `Drive\shell`. |
| `add_to_favorites` | Verbs `*\pintohomefile` | Files | Windows 11 | Verb exists | none | Verb under HKLM `*\shell`. |

### Needs the owner's eyes

These cannot be seen through `Verbs()` and need a look at the real menu (the
steps for hiding and renaming are in the PR 2 checklist below):

- Windows entries (catalog above): each Clsid row hides in the open Explorer,
  or only after an Explorer restart.
- Modern entries ("Open in Terminal", "Share"): whether `Blocked` hides them
  in the new compact menu.
- Where the entries land on Windows 11: only under "Show more options" (the
  classic menu) or also in the new compact menu.
- Side effects of `Blocked` on Properties tabs: blocking "Give access to"
  removes the Sharing tab, and blocking "Restore previous versions" removes
  the Previous Versions tab (a blocked handler can also remove its overlay).
- Every row on Windows 10, where only the classic menu exists.

#### Pre-merge checklist for the Context menu entries

Not run by the developer: the command lines above were checked against the
quoting rules and the tests, but no program was launched. The owner runs this
before merging. Make one WinTune entry per program (VS Code, Windows Terminal,
PowerShell, Command Prompt, and one custom `.exe`, for example any editor that
accepts a folder argument), ticking every place the program allows (Terminal,
PowerShell and Command Prompt cannot be ticked on Files). Click Apply, then use
**Show more options** on Windows 11.

Test locations: a folder named `probe 'é x` (apostrophe, accent, spaces), a
drive root (`C:\`), and a network share (`\\server\share`, or a mapped drive)
if one is available. Expected result of every row: the program opens in that
folder (VS Code and the custom `.exe` open it as the folder; terminals start
with that folder as their current directory, and the prompt shows it).

| Program | Folder (right-click the folder) | Background (empty space inside it) | Background of a drive root (empty space in `C:\`) | Drive (right-click `C:` in This PC) | Files (right-click a file) |
| --- | --- | --- | --- | --- | --- |
| VS Code | opens `probe 'é x` | opens `probe 'é x` | opens `C:\` | opens `C:\` | opens the file |
| Windows Terminal | starts in `probe 'é x` | starts in `probe 'é x` | starts in `C:\` | starts in `C:\` | not offered |
| PowerShell | starts in `probe 'é x` | starts in `probe 'é x` | starts in `C:\` | starts in `C:\` | not offered |
| Command Prompt | starts in `probe 'é x` | starts in `probe 'é x` | starts in `C:\` | starts in `C:\` | not offered |
| Custom `.exe` | receives `probe 'é x` as one argument | receives `probe 'é x` | receives `C:\` | receives `C:\` | receives the file's path |

Repeat the Folder and Background columns for the network share (PowerShell
and Command Prompt use `pushd`, so they should start in a temporary drive
letter that points to the share; the others open the UNC path). Also check
that an entry labelled `Tom & Jerry` shows exactly that text, with no
underlined letter.

Record anything that does not match, with the program, the place and the
folder, before merging.

#### Pre-merge checklist for hiding and renaming existing entries (PR 2)

Not run by the developer: the registry writes are covered by tests and by the
probe above, but no real menu was looked at after a WinTune apply. The owner
runs this before merging, on Windows 11, and on Windows 10 if available. For
each step, check the open Explorer first, then again after an Explorer restart.

1. For each row of the Windows section present on the PC: hide it, Apply
   (confirm the side effects), right-click a folder, a file, the folder
   background and a drive as the row's places say. The entry is gone. Show it
   again: it is back.
2. Hide "Give access to": the Sharing tab of a folder's Properties is gone.
   Hide "Restore previous versions" (or the row for it): the Previous Versions
   tab is gone. Both tabs return on Show.
3. Hide and show one third-party verb (for example from an editor or an
   archiver) and one third-party shell extension. The verb disappears and
   returns in the open Explorer. For the extension, note whether it needs an
   Explorer restart.
4. Open Explorer's new compact menu (Windows 11) and check that "Open in
   Terminal" and "Share" go away when hidden and come back when shown.
5. Rename a third-party verb, Apply: the new label shows in the menu, with
   `&` and accented characters intact. Reset name: the old label returns.
6. In History, Saved originals, Context menu: **Restore original** for each
   entry changed above (an entry already shown again under its own name has
   nothing left to restore and is not listed). Each is back as it was: a
   `Blocked` value WinTune added is gone; a verb's `HKCU` copy is gone if
   WinTune created it, while a program's own per-user key keeps everything
   except `ProgrammaticAccessOnly` and `MUIVerb`, which return to what they
   were before.
7. Check that a CLSID blocked in `HKLM` shows locked with its toggle
   disabled. Creating that `Blocked` value needs an elevated prompt; skip this
   step if the PC has none.

Record anything that differs, with the entry, the place and the Windows
version, before merging.

## Startup apps

The Startup apps module lists the programs that start when a user signs in and
turns each one off or on for the current account. It reads the keys and
folders below and writes only a per-user switch.

### What WinTune reads

| Source | Key or folder | `StartupApproved` sub-key | All users |
| --- | --- | --- | --- |
| Run key (you) | HKCU `Software\Microsoft\Windows\CurrentVersion\Run` | `Run` | No |
| Run key (every account) | HKLM `Software\Microsoft\Windows\CurrentVersion\Run` | `Run` | Yes |
| Run key, 32-bit (every account) | HKLM `SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run` | `Run32` | Yes |
| Startup folder (you) | `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup` | `StartupFolder` | No |
| Startup folder (every account) | `%ProgramData%\Microsoft\Windows\Start Menu\Programs\StartUp` | `StartupFolder` | Yes |

The key strings WinTune uses (in `src/startup/mod.rs`, without the hive):

- `Software\Microsoft\Windows\CurrentVersion\Run` (`RUN_KEY`, read in HKCU and
  in HKLM)
- `SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run` (`RUN32_KEY`,
  read in HKLM)
- `Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run`
- `Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32`
- `Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder`

The three `StartupApproved` keys are read in HKCU and in HKLM, and written
only in HKCU. A Run value or a file becomes one row; a per-user item and an
all-users item that share a `StartupApproved` key and a name (ignoring case)
are one row. The folders are read from `%APPDATA%` and `%ProgramData%`, not
from the shell's known-folder API. Every regular file in a Startup folder is
listed, except `desktop.ini` and hidden or system files. Run values that are
not `REG_SZ` or `REG_EXPAND_SZ`, and the default value, are skipped.

Not listed: `RunOnce` keys (they run once, then are removed), packaged
(Store/MSIX) startup tasks, scheduled tasks and services. Task Manager shows
the packaged tasks; WinTune does not.

### What WinTune writes

Only HKCU `StartupApproved\{Run,Run32,StartupFolder}\<name>`, one value per
row, `REG_BINARY`, 12 bytes: a little-endian DWORD flag, then a FILETIME.
`<name>` is the Run value name, or the file name with its extension for a
Startup folder (`Discord.lnk`).

| Action | Value written |
| --- | --- |
| Turn off | `03 00 00 00` followed by the current time as a FILETIME |
| Turn on | The original put back, when it was absent or an on value (`02` or `06`); otherwise `02 00 00 00` followed by 8 zero bytes |
| Restore original | The exact original value, or the value deleted if there was none |

WinTune never edits or deletes a `Run` value, never touches a file in a
Startup folder, and never writes under HKLM. Before the first change to a
switch, its original state is saved in `startup-backups.json` (in
`%ProgramData%\Wintune`, per user, by value path) and a `.reg` export is written, as for the other
modules. When an Apply brings a switch back to its original, its snapshot is
dropped and the store saved again, so no Restore original is offered for a
state that is already the original.

How a row's state is read: no value means on; a `REG_BINARY` of at least 4
bytes whose flag is `2` or `6` means on and `3` or `7` means off; anything
else (another type, fewer than 4 bytes, another flag) is an unknown shape. A
row counts as off when either its HKCU or its HKLM switch is off. Its state is
"Turned off by WinTune" when WinTune holds a snapshot of the switch, else
"Turned off by another program" (Task Manager, Settings, an installer).

A row is shown locked, with its toggle disabled, when:

- the switch cannot be read (`Unreadable`);
- the HKCU or HKLM switch has an unknown shape (`UnknownShape`);
- the HKLM switch is off (`OffForEveryone`): WinTune changes only the current
  account;
- one of its sources has its per-user switch flag set to `false` (see below;
  `AllUsersOnly`).

"Program not found" is shown on a Run command whose program has a folder part
and does not exist; a bare name such as `ms-teams.exe` is never flagged. The
program name shown is the product name from the file's version info, else the
file name without extension.

### Evidence

The sources are documented. The switch is not.

| Claim | Status | Source |
| --- | --- | --- |
| The Run keys (HKCU, HKLM, Wow6432Node), the `RunOnce` keys and the two Startup folders start programs; Task Manager lists and can disable them; a command line is limited to 260 characters; Run values are `REG_SZ` or `REG_EXPAND_SZ` | DOCUMENTED | Microsoft Learn, *Startup apps* (https://learn.microsoft.com/windows/compatibility/startup-apps) |
| HKLM `RunOnce` runs only for administrators; the 260-character limit | DOCUMENTED | Microsoft Learn, *Run and RunOnce registry keys* (https://learn.microsoft.com/windows/win32/setupapi/run-and-runonce-registry-keys) |
| Task Manager and Settings turn an item off by writing a `REG_BINARY` of 12 bytes (flag DWORD plus FILETIME) under HKCU `StartupApproved\{Run,Run32,StartupFolder}`, named like the item; no value means on | OBSERVED | Read-only probe, Windows 11 build 26300 (spec 3.2). Microsoft Learn does not document `StartupApproved`. `Run32` for the 32-bit key is inferred from its name |
| Flag `2` and `6` are on, `3` is off (with the time it was turned off) | OBSERVED | Same probe: `03` seen as the off value, flags 2 and 6 seen as on values |
| Flag `7` is off | FOLKLORE | Repeated in public write-ups, not seen on the probe PC. WinTune accepts it as off, and puts back whatever it found |
| A change takes effect at the next sign-in, with no Explorer restart | FOLKLORE | No Microsoft source found |
| A per-user switch in HKCU turns off an all-users item for that user only | FOLKLORE | An inference: nothing documents it. This is what the flags below and checklist items 2 and 3 are for |

Shapes seen on the development PC (spec 3.4): 14 per-user Run values, 3
all-users Run values, an empty 32-bit Run key, 4 values turned off in HKCU
`StartupApproved` (one of them `03` with a zero time, written by another tool),
one approved value without a Run value, several Run values without an approved
value, and a `desktop.ini` in both Startup folders.

Because the format is undocumented, the Startup apps page carries the
**Unofficial** pill.

### Per-user switch flags

`PER_USER_SWITCH_WORKS` in `src/startup/mod.rs` has one flag per source: does a
per-user switch in HKCU turn items of that source off? A source whose flag is
`false` shows its rows locked ("This app starts for every account...") and
Apply refuses them. The table in `src/startup/mod.rs` is the source of truth
for the values; this page does not repeat them, so it stays true when a flag
changes. Per-user sources are always `true`. The all-users sources start as:
`MachineRun` and `CommonFolder` `true` (until checklist items 2 and 3 are run),
`MachineRun32` `false` (the development PC has no 32-bit item to check it
with).

If checklist item 2 or 3 fails, set the matching entry to `false` in
`src/startup/mod.rs`. That is a one-line change, and the rows of that source
become read-only.

#### Pre-merge checklist (Startup apps)

Not run by the developer: the switch format was read from the registry and the
engine is covered by tests in a sandbox, but no startup item was turned off in
WinTune and then watched across a sign-in. The owner runs this before merging.
For each step, sign out and back in to see whether the program starts. Write
the result next to each item.

- [ ] 1. Per-user Run item. Turn one off in WinTune and Apply. Task Manager's
  Startup tab shows it as Disabled; after signing out and in, it does not
  start. Turn it back on: it starts again. Result: ______
- [ ] 2. All-users Run item (an HKLM `Run` value). Same test. If Task Manager
  does not show Disabled, or the program still starts, set `MachineRun` to
  `false` in `PER_USER_SWITCH_WORKS`. Result: ______
- [ ] 3. Startup folder. First a shortcut in the per-user folder, then one in
  the all-users folder (if there is none, copy any shortcut there, and remove
  it afterwards). Same test. If the all-users one fails, set `CommonFolder` to
  `false`. Result: ______
- [ ] 4. In Task Manager, turn an item off. WinTune shows it as "Turned off by
  another program". Result: ______
- [ ] 5. In History, Saved originals, Startup apps: **Restore original** for an
  item changed above. It is back as it was, and Task Manager agrees. Result:
  ______

Record anything that differs, with the item, its source and the Windows
version, before merging.

## Environment variables

The Environment variables module lists the current user's variables, edits the
user's `Path` as a list, and shows the machine's variables read-only. It reads
the keys below and writes only values of the user's `Environment` key.

### What WinTune reads

| Source | Key | Use |
| --- | --- | --- |
| User variables | `HKCU\Environment` | Every value, raw (references such as `%USERPROFILE%` stay unexpanded), with its registry type. Values that are not `REG_SZ` or `REG_EXPAND_SZ` are listed read-only and never changed; the empty-named default value is skipped |
| System variables | `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment` | Read only, for the "For every account" section and to flag a user `Path` entry that repeats a system one |
| Per-sign-in variables | `HKCU\Volatile Environment` | Never read, never written, never backed up. Windows rebuilds it at each sign-in (`USERPROFILE`, `APPDATA`, ...) |
| The process environment | WinTune's own | Display only: the last place a `%name%` is looked up when a `Path` entry is shown expanded |

A `%name%` in an entry is looked up in the user variables (with the pending
edits), then the system variables, then the process environment, at most 8
levels deep, by a small expander in WinTune (`Resolver`), not by
`ExpandEnvironmentStringsW`. The expansion is used only to show an entry and
to check that its folder exists, never for what is written. Only absolute
local paths (`X:\...`) are checked for existence; UNC and relative entries, and
entries with a `%name%` that cannot be resolved, are never flagged "Folder not
found".

### What WinTune writes

Only values of `HKCU\Environment`, one slot per value name.

| Action | Written |
| --- | --- |
| Add a variable | The value, `REG_EXPAND_SZ` if its text holds a `%name%` reference, else `REG_SZ`. A new `Path` is always `REG_EXPAND_SZ` |
| Edit a variable or the `Path` list | The value, in the type it already had, except that a `REG_SZ` value whose new text holds a `%name%` reference becomes `REG_EXPAND_SZ`. This applies to `Path` like any value |
| Delete a variable | The value deleted. Removing every `Path` entry counts as deleting `Path` |
| Rename a variable | The new name is written, then the old one is deleted |
| Rename that changes only letter case | The old spelling is deleted, then the new one written. The registry keeps the first spelling of a value name, so this is the only way to change it |
| Restore original | The exact original bytes and type, or the value deleted if it did not exist. A value stored under another spelling since is deleted first, so the original spelling comes back |

A `%name%` reference is a `%`, one or more characters other than `%` and `=`,
then a `%`. After the writes, WinTune sends one `WM_SETTINGCHANGE` with the
string "Environment" to every top-level window, through `SendMessageTimeoutW`
with `SMTO_ABORTIFHUNG` and a 5 second timeout, if anything was written (and
after a restore). New programs started from Explorer see the change; windows
that are already open, such as terminals, keep their old values until they are
restarted.

WinTune never writes under `HKLM`, never writes `HKCU\Volatile Environment`,
and never runs `setx`: `setx` stops a value at 1,024 characters and writes a
reference already expanded, so it would lose entries and references.
`SetEnvironmentVariable` changes only WinTune's own process, so it is not used
either.

Validation (any problem refuses the whole Apply, with nothing written):

- A name is trimmed and cannot be empty, contain `=` or a NUL character, or
  exceed 255 characters. Names are unique ignoring case after the change. The
  variable dialog also refuses the name `Path`, which is edited in its own
  section.
- A value cannot be empty (Delete removes a variable), contain a NUL character
  or exceed 32,767 UTF-16 units.
- A `Path` entry cannot contain `;`. Empty entries are dropped when the list is
  joined with `;`, with no trailing `;`.
- A variable changed more than once in one Apply, a text change to a variable
  that is not text, and a change to a variable that vanished since the last
  scan (`Gone`) are refused.
- An Apply that writes `Path` is refused when `HKCU\Environment`'s `Path` is
  no longer the one the page read, type and text compared, absent included
  (`ChangedSinceScan`). The pending list and its confirmation were computed
  from that read, so writing would drop, without naming it, a folder another
  program added since. The page reads `Path` again after the refused Apply,
  and the next Apply asks first, with the warning below and the folders that
  would be removed.

Warnings (asked in a confirmation before Apply, never a refusal): deleting or
renaming `Path`, `TEMP`, `TMP` or a variable whose name starts with `OneDrive`;
a `Path` whose expanded system part, a `;` and the expanded new user part make
more than 8,191 UTF-16 units (measured only when Apply writes `Path`); and a
`Path` that another program changed since the edit started (the Apply writes
the list the user built). A plain add or edit applies without asking: History
undoes it.

Before the first change to a value, its original state is saved in
`environment-backups.json` (in `%ProgramData%\Wintune`, per user, by slot id:
the value path `Environment` and the value name) and a `.reg` export is
written, as for the other modules. A rename's two slots are stored as a group in
the same file (`renames`, next to `users`): **Restore original** on either one,
or on either History row, restores both together, the old name coming back
before the new one goes. When an Apply brings a value back to its original
(same presence, type, bytes and spelling), its snapshot is dropped and the
store saved again, so no Restore original is offered for a state that is
already the original.

Restoring `Path` is exact, but its confirmation compares the original list
with the current one, entry by entry as written, and names the entries the
restore will **remove** (added since, by WinTune or by another program) and
those it will **add back**.

### Evidence

| Claim | Status | Source |
| --- | --- | --- |
| User variables live in `HKEY_USERS\<user>\Environment`, that is `HKCU\Environment` | DOCUMENTED | Microsoft Learn, *Win32_Environment class* (https://learn.microsoft.com/windows/win32/cimwin32prov/win32-environment) |
| System variables live in `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment`; after writing them, broadcast `WM_SETTINGCHANGE` with `lParam` "Environment"; a user-defined variable holds at most 32,767 characters | DOCUMENTED | Microsoft Learn, *Environment Variables* (https://learn.microsoft.com/windows/win32/procthread/environment-variables) |
| The broadcast is a `SendMessageTimeout` to `HWND_BROADCAST` with `wParam` NULL and `lParam` pointing to the string "Environment" | DOCUMENTED | Microsoft Learn, *WM_SETTINGCHANGE message* (https://learn.microsoft.com/windows/win32/winmsg/wm-settingchange) |
| A name cannot contain `=`; a process cannot change the environment of a process it did not start (children get a copy) | DOCUMENTED | Microsoft Learn, *Changing Environment Variables* (https://learn.microsoft.com/windows/win32/procthread/changing-environment-variables) |
| `REG_EXPAND_SZ` holds unexpanded references such as `%PATH%` that are expanded with `ExpandEnvironmentStrings`; `REG_SZ` is a plain string | DOCUMENTED | Microsoft Learn, *Registry value types* (https://learn.microsoft.com/windows/win32/sysinfo/registry-value-types) |
| `setx` stops at 1,024 characters when it assigns a value, and expands the references of an existing variable; the values it sets are for future command windows only | DOCUMENTED | Microsoft Learn, *setx* (https://learn.microsoft.com/windows-server/administration/windows-commands/setx) |
| A command line passed to `cmd.exe` is limited to 8,191 characters, so a longer `Path` can break programs that rely on it | DOCUMENTED | Microsoft Learn, *Command-line string limitation* (https://learn.microsoft.com/troubleshoot/windows-client/shell-experience/command-line-string-limitation) |
| `SMTO_ABORTIFHUNG` and a timeout of about 5,000 ms in the broadcast; Explorer rereads the environment on it, so programs started from Explorer afterwards see the change | FOLKLORE | The usual recipe; the pages above do not give the flag or the timeout |
| A new process gets the system variables, then the user ones; the user `Path` is appended to the system `Path`; a user variable with the name of a system one wins | FOLKLORE | Matches observed behaviour, but the pages above do not state the merge order. WinTune shows the user `Path` and the system `Path` as two lists and does not rely on the order |
| Variable names are case-insensitive | FOLKLORE | Registry value names are case-insensitive, so WinTune compares names ignoring case and keeps the stored spelling |
| Some installers write `Path` as `REG_SZ`, which leaves its `%name%` entries unexpanded; Windows' own dialog writes `REG_EXPAND_SZ` when the text holds a reference | FOLKLORE | Reported by users; this is why WinTune upgrades a `REG_SZ` value to `REG_EXPAND_SZ` when its new text holds a reference |
| The 2,047 figure of old dialogs is not an operating-system limit | FOLKLORE | The 32,767 figure is the documented cap |
| Windows' Environment Variables dialog edits `Path` as a list (one entry per row, split on `;`) | FOLKLORE | Not on the Learn pages read; WinTune mirrors the split and join, not the dialog |

Shapes seen on the development PC (Windows 11, build 26300, read-only probe)
(OBSERVED): 7 user variables (`Path`, `TEMP`, `TMP`, `OneDrive`,
`OneDriveCommercial`, and two tool variables, both `REG_SZ`); `TEMP`, `TMP`,
`OneDrive` and `OneDriveCommercial` are `REG_EXPAND_SZ`. The user `Path` is `REG_EXPAND_SZ`, 1,080 characters, 21
entries, 5 of them with a `%VAR%`, 1 entry whose folder is missing, 1 duplicate
(the same folder written once with `%LOCALAPPDATA%` and once literally) and 1
with a trailing backslash. The system `Path` is `REG_EXPAND_SZ`, 578
characters, 17 entries, with no entry repeated in the user `Path`. No value has
an empty name or a `=` in its name. `HKCU\Volatile Environment` holds
`USERNAME`, `USERPROFILE`, `APPDATA`, `LOCALAPPDATA` and the logon variables.

#### Pre-merge checklist (Environment variables)

Not run by the developer: the engine is covered by tests in a sandbox and the
broadcast is never sent from a test, but no variable was changed in WinTune and
then looked at in a new terminal or in Windows' dialog. The owner runs this
before merging, and records each result next to its item. Use a throw-away
variable name such as `WINTUNE_TEST`.

- [ ] 1. Add a variable in WinTune and Apply. Open a new terminal from Start:
  `echo %WINTUNE_TEST%` shows it. Windows' Environment Variables dialog
  (`sysdm.cpl`, Advanced) shows it too. Result: ______
- [ ] 2. Add a folder to `Path` and Apply. A new terminal finds a program in
  that folder (`where <program>`). The entries that hold a `%VAR%` are still
  unexpanded in Windows' dialog, and `Path` is still `REG_EXPAND_SZ`
  (`reg query HKCU\Environment /v Path`). Result: ______
- [ ] 3. Move an entry up and remove another, then Apply. Windows' dialog shows
  the new order. Result: ______
- [ ] 4. In History, Saved originals, Environment variables: **Restore
  original** for `Path`. The confirmation names the entries that will be
  removed and added back, and Windows' dialog then shows the original list.
  Result: ______
- [ ] 5. Delete the test variable in WinTune and Apply. It is gone in a new
  terminal. Result: ______
- [ ] 6. Edit `Path` in WinTune (move an entry) without applying. Then add a
  folder through Windows' Environment Variables dialog, and press Apply in
  WinTune without leaving the page. WinTune refuses and writes nothing (the
  folder is still in Windows' dialog). After the rescan, Apply again: the
  confirmation says another program changed `Path` and names the new folder
  among those that would be removed. Result: ______

Record anything that differs, with the step and the Windows version, before
merging.

## Mouse & keyboard

The Mouse & keyboard module shows and changes 18 settings of the signed-in
user: pointer, buttons and clicks, wheel, keyboard repeat, and window and menu
timing. It writes nothing to the registry. Every change goes through
`SystemParametersInfoW`, which also tells running programs; the values Windows
keeps under `HKCU\Control Panel` are read only, for a `.reg` safety net.

### What WinTune reads

| Source | Use |
| --- | --- |
| `SystemParametersInfoW` GET actions (the Get column of the table below) | The live value of every setting, at each scan, before each Apply (to snapshot it) and right after each SET (the readback) |
| `GetSystemMetrics(SM_SWAPBUTTON)` | The swapped buttons: there is no `SystemParametersInfoW` GET for them |
| `GetDoubleClickTime` | The double-click time: there is no `SystemParametersInfoW` GET for it |
| `SPI_GETFILTERKEYS` | Whether Filter Keys is on, for the note on the Keyboard section. A failed read counts as off. Read only here: Accessibility keys owns Filter Keys |
| `GetUserNameExW` and `WTSQuerySessionInformationW` | The account check: the account WinTune runs as, read from the process token (not from `%USERNAME%`), against the user signed in to the current session. If they differ, or the check fails, the page is replaced by a banner and nothing is applied |
| `HKCU\Control Panel\Mouse`, `HKCU\Control Panel\Desktop` and `HKCU\Control Panel\Keyboard` | The values directly in each key (not subkeys), read only, for the `.reg` net below |

### What WinTune writes

Nothing directly. WinTune never writes under `HKCU\Control Panel`, never writes
`UserPreferencesMask`, and never calls `SPI_SETTHREADLOCALINPUTSETTINGS`.

Each change is one `SystemParametersInfoW` SET from the table below, always
with `SPIF_UPDATEINIFILE | SPIF_SENDCHANGE`: the first writes the setting to
the user profile, the second broadcasts `WM_SETTINGCHANGE`. Every SET runs on
the job worker thread (the call waits for the broadcast) and is followed at
once by its GET. If Windows kept another value, that setting is reported as
failed and the next one is still tried. `swap_buttons` is always written last.

### The settings

"ui" means the value goes in `uiParam`; "pv" means it goes in `pvParam`, cast
to a pointer, with `uiParam` 0; "pv array" means `pvParam` points to three
integers. Sending a value in the wrong place silently sets 0 or garbage, which
is why each SET is read back. The default column is what the "Windows default"
menu entry applies; DOCUMENTED, OBSERVED and FOLKLORE are explained under
Evidence.

| Id | Section | Get | Set (action, family) | Page control | Windows default |
| --- | --- | --- | --- | --- | --- |
| `pointer_speed` | Pointer | `SPI_GETMOUSESPEED` 0x0070 | 0x0071 pv | slider 1..20 | 10 (DOCUMENTED) |
| `pointer_precision` | Pointer | `SPI_GETMOUSE` 0x0003 (array) | 0x0004 pv array | toggle | on, `{6, 10, 1}` (FOLKLORE) |
| `pointer_trails` | Pointer | `SPI_GETMOUSETRAILS` 0x005E | 0x005D ui | toggle and length 2..7 | off (FOLKLORE) |
| `pointer_sonar` | Pointer | `SPI_GETMOUSESONAR` 0x101C | 0x101D pv | toggle (show location with Ctrl) | off (FOLKLORE) |
| `pointer_vanish` | Pointer | `SPI_GETMOUSEVANISH` 0x1020 | 0x1021 pv | toggle (hide while typing) | on (FOLKLORE) |
| `snap_to_default` | Pointer | `SPI_GETSNAPTODEFBUTTON` 0x005F | 0x0060 ui | toggle | off (FOLKLORE) |
| `swap_buttons` | Buttons and clicks | `GetSystemMetrics(SM_SWAPBUTTON)` | 0x0021 ui | toggle | off (FOLKLORE) |
| `double_click_time` | Buttons and clicks | `GetDoubleClickTime` | 0x0020 ui | slider 200..900 ms, step 10 | 500 ms (DOCUMENTED) |
| `click_lock` | Buttons and clicks | `SPI_GETMOUSECLICKLOCK` 0x101E | 0x101F pv | toggle | off (FOLKLORE) |
| `click_lock_time` | Buttons and clicks | `SPI_GETMOUSECLICKLOCKTIME` 0x2008 | 0x2009 pv | slider 200..2,200 ms, step 100 | 1,200 ms (DOCUMENTED) |
| `wheel_lines` | Wheel | `SPI_GETWHEELSCROLLLINES` 0x0068 | 0x0069 ui | 1..100 lines, or one screen (`WHEEL_PAGESCROLL`, `u32::MAX`) | 3 (DOCUMENTED) |
| `wheel_chars` | Wheel | `SPI_GETWHEELSCROLLCHARS` 0x006C | 0x006D ui | slider 1..100 | 3 (DOCUMENTED) |
| `scroll_inactive` | Wheel | `SPI_GETMOUSEWHEELROUTING` 0x201C | 0x201D pv | toggle (0 off, 2 on) | on, 2 (DOCUMENTED) |
| `key_repeat_delay` | Keyboard | `SPI_GETKEYBOARDDELAY` 0x0016 | 0x0017 ui | slider 0..3, Short to Long | 1 (FOLKLORE) |
| `key_repeat_rate` | Keyboard | `SPI_GETKEYBOARDSPEED` 0x000A | 0x000B ui | slider 0..31, Slow to Fast | 31 (FOLKLORE) |
| `hover_time` | Windows and menus | `SPI_GETMOUSEHOVERTIME` 0x0066 | 0x0067 ui | slider 100..3,000 ms, step 50 | 400 ms (FOLKLORE) |
| `menu_show_delay` | Windows and menus | `SPI_GETMENUSHOWDELAY` 0x006A | 0x006B ui | slider 0..2,000 ms, step 50 | 400 ms (FOLKLORE) |
| `drag_full_windows` | Windows and menus | `SPI_GETDRAGFULLWINDOWS` 0x0026 | 0x0025 ui | toggle | on (FOLKLORE) |

- Apply refuses a value outside the page range, with nothing written. Restore
  original and Windows default are not checked against it. A live value
  outside a range is shown as it is until the control is moved.
- Precision off writes `{T1, T2, 0}` with the thresholds of that moment (the
  whole array is always read and written). On writes the snapshot's original
  array if its acceleration is not 0, else `{T1, T2, 1}` when both thresholds
  are not 0, else `{6, 10, 1}`.
- Scroll inactive windows off writes 0; on writes the snapshot's original when
  not 0, else 2. A live 1 shows as on, and WinTune writes 1 only to restore an
  original 1.
- Pointer trails off writes 0; a live 1 is off too. ClickLock time is disabled
  while ClickLock is off, because it has no effect then.

### The `.reg` net

Each Apply first writes `reg-backups\<stamp>-mouse-keyboard.reg`: the values
directly in `HKCU\Control Panel\Mouse`, `HKCU\Control Panel\Desktop` and
`HKCU\Control Panel\Keyboard`, as single values, never a key delete-and-recreate
(`Desktop` also holds the wallpaper and `WindowMetrics`). It is a last-resort
net, and **WinTune never imports it**. Importing it by hand also puts back
`UserPreferencesMask`, the bitfield that holds ClickLock, Sonar, Vanish and
many unrelated visual effects, so it reverts visual effects changed since; and
the values take effect only at the next sign-in, not in the running session.
Use **Restore original** in History instead.

Before the first change to a setting, its value, read through its GET, is
saved in `mouse-keyboard-backups.json` (in `%ProgramData%\Wintune`, per user
then setting id, as `{ timestamp, value }`; no registry bytes). If saving it
or the `.reg` fails, nothing is applied. **Restore original** sets that value
through the same call, reads it back, and drops the snapshot only if they
match. When an Apply brings a setting back to its original, its snapshot is
dropped, so no Restore original is offered for a state that is already the
original.

### Evidence

| Claim | Status | Source |
| --- | --- | --- |
| `SystemParametersInfoW` has a GET and a SET action for each setting above, except the swapped buttons and the double-click time, which have no GET action | DOCUMENTED | Microsoft Learn, *SystemParametersInfoW function* (https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-systemparametersinfow) |
| `SPIF_UPDATEINIFILE` writes the new setting to the user profile; `SPIF_SENDCHANGE` broadcasts `WM_SETTINGCHANGE` after updating it | DOCUMENTED | Same page, the `fWinIni` parameter |
| Pointer speed is 1 to 20, default 10 | DOCUMENTED | Same page; *mouse_event function* (https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-mouse_event) |
| Pointer precision is the array `{threshold1, threshold2, acceleration}`: acceleration 0 is off, 1 doubles the speed above threshold 1, 2 doubles it again above threshold 2 | DOCUMENTED | *mouse_event function*, remarks; the array shape on the `SystemParametersInfoW` page |
| The swapped buttons are read with `GetSystemMetrics(SM_SWAPBUTTON)`; `SwapMouseButton` affects all apps and is meant for Control Panel-type apps | DOCUMENTED | Microsoft Learn, *SwapMouseButton function* (https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-swapmousebutton) |
| The double-click time is read with `GetDoubleClickTime`; a value above 5,000 ms is clamped to 5,000; `SetDoubleClickTime(0)` restores 500 | DOCUMENTED | Microsoft Learn, *SetDoubleClickTime function* (https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setdoubleclicktime) and *GetDoubleClickTime function* (https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-getdoubleclicktime) |
| Wheel lines default to 3; `WHEEL_PAGESCROLL` (`UINT_MAX`) means one screen at a time; programs must read the setting again on `WM_SETTINGCHANGE` | DOCUMENTED | Microsoft Learn, *About Mouse Input*, "Determining the Number of Scroll Lines" (https://learn.microsoft.com/windows/win32/inputdev/about-mouse-input) |
| Keyboard delay is 0 (about 250 ms) to 3 (about 1 s) and rate is 0 (about 2.5 per second) to 31 (about 30 per second), both depending on the hardware; a rate above 31 is clamped | DOCUMENTED | `SystemParametersInfoW` page |
| ClickLock time defaults to 1,200 ms and has an effect only while ClickLock is on (the "only effective if ClickLock is on" part is not stated on the Learn page); hover time is clamped to the timer limits | OBSERVED | recon notes; default 1,200 ms read from the live value |
| `SPI_[GS]ETMOUSEWHEELROUTING` exists: 0 focus, 1 hybrid, 2 mouse position, the default "starting with Windows 10" | DOCUMENTED | The `SystemParametersInfoA` page (https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-systemparametersinfoa). The `SystemParametersInfoW` page lists only 0 and 1, so the two pages disagree |
| Filter Keys is on when `FKF_FILTERKEYSON` is set in the `FILTERKEYS` flags | DOCUMENTED | Microsoft Learn, *FILTERKEYS structure* (https://learn.microsoft.com/windows/win32/api/winuser/ns-winuser-filterkeys) |
| The Settings toggle for "Scroll inactive windows" is 2 (on) and 0 (off) | FOLKLORE | The recon read 2 on its machine; no Learn page maps the toggle to a value. WinTune writes 0 or 2 and keeps a live 1 as on |
| Windows' "Enhance pointer precision" toggle writes `{6, 10, 1}` and `{0, 0, 0}` | FOLKLORE | Commonly reported, not on Learn. WinTune keeps the current thresholds when turning it off, so a toggle that reads the thresholds could still show "on" (checklist item 1) |
| `SmoothMouseXCurve` and `SmoothMouseYCurve` exist next to the precision values | OBSERVED | Present on the development PC; Learn does not describe them and WinTune never touches them |
| A SET takes its value in `pvParam` cast to a pointer for the "pv" actions above, and in `uiParam` for the "ui" ones | FOLKLORE | Learn's wording is vague for several of them (the `SPI_SETMOUSEWHEELROUTING` text repeats the GET wording); this is Win32 practice, and the readback after each SET catches a wrong choice |
| `HKCU\Control Panel\Mouse`, `\Desktop` and `\Keyboard` hold the values (`MouseSensitivity`, `DoubleClickSpeed`, `WheelScrollLines`, `KeyboardDelay`, `KeyboardSpeed` and so on), mostly `REG_SZ` numbers; `ActiveWindowTracking`, `ClickLockTime`, `MouseWheelRouting` and `CaretWidth` are `REG_DWORD` | OBSERVED | Seen on the development PC (Windows 11, build 26300), where they agreed with the live GETs wherever a named value exists. Learn never says the "user profile" is `HKCU` and names no value, so WinTune only reads them |
| ClickLock, Sonar and Vanish have no value of their own: they live in `Desktop\UserPreferencesMask`, a shared `REG_BINARY` | FOLKLORE | No named value was found for them on the development PC (`UserPreferencesMask` is present); the bit positions are not on Learn. This is why the mask is never edited or restored by bytes |
| Defaults marked FOLKLORE above are those of a new Windows 11 profile | FOLKLORE | Commonly reported. On the development PC "Hide pointer while typing" was on (the recon had guessed off). Optional checklist item 9 checks them on a fresh account |
| A SET can wait on slow windows because of the broadcast | FOLKLORE | Not timed on Learn; this is why every SET runs on the job worker thread |
| A policy could reset a value at the next sign-in, and Filter Keys, when on, can override the key repeat settings | FOLKLORE | Not on the `SystemParametersInfoW` page; this is why each SET is read back and why the Keyboard section shows a note when Filter Keys is on |

Shapes seen on the development PC (Windows 11, build 26300, read-only probe)
(OBSERVED): pointer speed 10, precision `{6, 10, 1}`, swap off, double-click
500 ms, wheel 3 lines and 3 characters, scroll routing 2, repeat delay 1 and
rate 31, snap off, trails 0, Sonar off, Vanish on, ClickLock off with a time
of 1,200 ms, hover and menu delay 400 ms, drag full windows on, Filter Keys off.

#### Pre-merge checklist (Mouse & keyboard)

Not run by the developer: the engine is covered by tests with a fake
`InputApi` and the `.reg` by tests in a registry sandbox, and no test calls a
real SET. Nothing was changed through WinTune and then looked at in Settings
or Notepad. The owner runs this before merging, on a real PC, with Windows
Settings, Notepad and WinTune, and records each result next to its item. Note
the starting values first (or use History's **Restore all** at the end).

- [ ] 1. Change the pointer speed and turn **Enhance pointer precision** off,
  then Apply. Settings, Bluetooth & devices, Mouse shows the same speed and
  precision off. Turn precision back on in WinTune and Apply: Settings shows
  it on. Result: ______
- [ ] 2. Swap the primary button and Apply. The confirmation warns first.
  After Apply the right button is the primary one. Put it back by clicking the
  toggle with the other button. Result: ______
- [ ] 3. Change the double-click speed and Apply. The "Double-click here to
  test" target lights at the speed you set, and a folder in Explorer opens only
  when you double-click within that time. Result: ______
- [ ] 4. Set the repeat delay to Short and the rate to Slow, then Apply.
  Holding a key repeats the same way in WinTune's test field and in Notepad.
  Result: ______
- [ ] 5. Turn **Scroll inactive windows** off and Apply: with Notepad behind
  another window, the wheel no longer scrolls Notepad when the pointer is over
  it. Turn it on again and Apply: it does. Result: ______
- [ ] 6. Turn **Hide pointer while typing** off and **Show location with Ctrl**
  on, then Apply. In Notepad the pointer stays while you type, and pressing Ctrl
  shows the circles. Result: ______
- [ ] 7. Open History, Saved originals, Mouse & keyboard, and use **Restore
  all**. Settings and the WinTune page show the original values, and the group
  is empty. Also look at the History filter row: with the new Mouse & keyboard
  chip the eight chips no longer fit, so the row scrolls horizontally. Scroll
  it with the mouse wheel or by dragging, and check that every chip, including
  the last one, can be reached and clicked, and that none is cut off.
  Result: ______
- [ ] 8. Change two settings, Apply, then sign out and in. WinTune and Settings
  still show them. Restore them afterwards. Result: ______
- [ ] 9. (Optional) On a fresh local account, compare the page's values with the
  Windows default column above and note any that differ (the FOLKLORE
  defaults). Result: ______

Record anything that differs, with the step and the Windows version, before
merging.

## Visual effects

The Visual effects module shows and changes 18 settings of the signed-in user
in six sections: the UI effects master switch, animations, menus and tooltips,
shadows, text (font smoothing and ClearType) and caret and focus. These are the
checkboxes of Windows' Performance Options dialog that Windows exposes through
`SystemParametersInfoW`, plus a few from the ClearType and Accessibility
settings. The module writes nothing to the registry. Every change goes through
`SystemParametersInfoW`, which also tells running programs; the values Windows
keeps under `HKCU\Control Panel` are read only, for a `.reg` safety net.

### What WinTune reads

| Source | Use |
| --- | --- |
| `SystemParametersInfoW` GET actions (the Get column of the table below) | The live value of every setting, at each scan, before each Apply (to snapshot it) and right after each SET (the readback). Window animation is read through an `ANIMATIONINFO` (`cbSize` 8, `uiParam` 8); any non-zero `iMinAnimate` reads as on |
| `GetUserNameExW` and `WTSQuerySessionInformationW` | The account check, as in Mouse & keyboard: the account WinTune runs as, read from the process token, against the user signed in to the current session. If they differ, or the check fails, the page is replaced by a banner and nothing is applied |
| `HKCU\Control Panel\Desktop` and `HKCU\Control Panel\Desktop\WindowMetrics` | The values directly in each key (not other subkeys), read only, for the `.reg` net below |

### What WinTune writes

Nothing directly. WinTune never writes under `HKCU\Control Panel`, never writes
`UserPreferencesMask` (most of these effects are bits in it, with a layout
Microsoft does not document), and never touches `Explorer\Advanced` or `DWM`.

Each change is one `SystemParametersInfoW` SET from the table below, always
with `SPIF_UPDATEINIFILE | SPIF_SENDCHANGE`: the first writes the setting to the
user profile, the second broadcasts `WM_SETTINGCHANGE`. Every SET runs on the
job worker thread and is followed at once by its GET. If Windows kept another
value, that setting is reported as failed and the next one is still tried.

The write order is the table order, except for `ui_effects`: it is written
first when it goes on and last when it goes off, so that each effect is written
while the master is on, in case a SET under a disabled master misbehaves.

### The settings

"ui" means the value goes in `uiParam`; "pv" means it goes in `pvParam`, cast
to a pointer, with `uiParam` 0; "ai" means `pvParam` points to an
`ANIMATIONINFO` and `uiParam` is its size, 8 (for the GET too). Sending a value
in the wrong place silently sets 0 or garbage, which is why each SET is read
back. The gate column is what makes a row disabled on the page while it is off
(the gate's pending value, else its live value). The default column is what the
"Windows default" menu entry applies; DOCUMENTED, OBSERVED and FOLKLORE are
explained under Evidence.

| Id | Section | Get | Set (action, family) | Page control | Gate | Windows default |
| --- | --- | --- | --- | --- | --- | --- |
| `ui_effects` | UI effects | `SPI_GETUIEFFECTS` 0x103E | 0x103F pv | toggle | | on (FOLKLORE) |
| `window_animation` | Animations | `SPI_GETANIMATION` 0x0048 (ai) | 0x0049 ai | toggle | | on (FOLKLORE) |
| `client_area_animation` | Animations | `SPI_GETCLIENTAREAANIMATION` 0x1042 | 0x1043 pv | toggle | | on (FOLKLORE) |
| `combobox_animation` | Animations | `SPI_GETCOMBOBOXANIMATION` 0x1004 | 0x1005 pv | toggle | `ui_effects` | on (FOLKLORE) |
| `listbox_smooth_scroll` | Animations | `SPI_GETLISTBOXSMOOTHSCROLLING` 0x1006 | 0x1007 pv | toggle | `ui_effects` | on (FOLKLORE) |
| `menu_animation` | Menus and tooltips | `SPI_GETMENUANIMATION` 0x1002 | 0x1003 pv | toggle | `ui_effects` | on (FOLKLORE) |
| `menu_fade` | Menus and tooltips | `SPI_GETMENUFADE` 0x1012 | 0x1013 pv | Fade / Slide | `menu_animation` | Fade (FOLKLORE) |
| `selection_fade` | Menus and tooltips | `SPI_GETSELECTIONFADE` 0x1014 | 0x1015 pv | toggle | `ui_effects` | on (FOLKLORE) |
| `tooltip_animation` | Menus and tooltips | `SPI_GETTOOLTIPANIMATION` 0x1016 | 0x1017 pv | toggle | `ui_effects` | on (FOLKLORE) |
| `tooltip_fade` | Menus and tooltips | `SPI_GETTOOLTIPFADE` 0x1018 | 0x1019 pv | Fade / Slide | `tooltip_animation` | Fade (FOLKLORE) |
| `cursor_shadow` | Shadows | `SPI_GETCURSORSHADOW` 0x101A | 0x101B pv | toggle | `ui_effects` | on (FOLKLORE) |
| `drop_shadow` | Shadows | `SPI_GETDROPSHADOW` 0x1024 | 0x1025 pv | toggle | | on (FOLKLORE) |
| `font_smoothing` | Text | `SPI_GETFONTSMOOTHING` 0x004A | 0x004B ui | toggle | | on (FOLKLORE) |
| `font_smoothing_type` | Text | `SPI_GETFONTSMOOTHINGTYPE` 0x200A | 0x200B pv | Standard / ClearType | `font_smoothing` | ClearType, 2 (FOLKLORE) |
| `cleartype_contrast` | Text | `SPI_GETFONTSMOOTHINGCONTRAST` 0x200C | 0x200D pv | slider 1,000..2,200, step 100 | smoothing on and type ClearType | 1,400 (DOCUMENTED) |
| `caret_width` | Caret and focus | `SPI_GETCARETWIDTH` 0x2006 | 0x2007 pv | slider 1..20 px | | 1 (DOCUMENTED) |
| `focus_border_width` | Caret and focus | `SPI_GETFOCUSBORDERWIDTH` 0x200E | 0x200F pv | slider 1..10 px | | 1 (FOLKLORE) |
| `focus_border_height` | Caret and focus | `SPI_GETFOCUSBORDERHEIGHT` 0x2010 | 0x2011 pv | slider 1..10 px | | 1 (FOLKLORE) |

Every GET is `SystemParametersInfoW(action, 0, &mut u32, 0)` except
`window_animation`. The two fade rows are flags (TRUE is Fade, FALSE is Slide).
`font_smoothing_type` is a number: 1 Standard, 2 ClearType.

- **Gates.** Master-gated is the kept members of Learn's list of UI effects
  and nothing more. Drop shadow, window animation and client area animation are
  not gated, though FOLKLORE says some are bits under the master too. A row
  whose gate row is itself disabled is disabled too, with the outer reason
  (Menu fade while UI effects is off), and a gate turned off drops the pending
  choices of the rows it disables. A disabled row says why on hover. Gating is
  a page rule: the engine writes what it is given, and a restore from History
  sets a gated id even when its gate is off.
- **Ranges.** Apply refuses a value outside the page range, with nothing
  written (flags always pass; the type is 1 or 2). The slider step is not
  checked. Restore original and Windows default are not checked against the
  range. A live value outside a range or off a step (a smoothing type of 3, or
  a contrast of 1,250) is shown as it is until the control is moved.
- **Window animation.** Off writes `iMinAnimate` 0 and on writes 1; any
  non-zero live value reads as on and is snapshotted as on.
- **Defaults.** "Windows default" is on for every row, the fades as Fade, and
  ClearType for the type (what Windows ships, not the API's own default of
  Standard). The two presets only fill pending choices: **For appearance**
  turns everything on in sections 1 to 4 with the fades as Fade, and **For
  performance** turns every effect in sections 1 to 4 off and also sets the
  master pending on, so the gated rows are enabled and get their pending off.
  Neither touches Text or Caret and focus.

### The master's companions

Windows does not document whether turning `ui_effects` off overwrites each
gated effect or only gates it, nor whether the gated effects' GETs still report
their own value while the master is off (FOLKLORE: it is a separate bit that
gates the others, which keep theirs). The module is safe in every case, so it
does not depend on checklist item 4, which only records which case happens.

The master's **companions** are the 8 rows gated by `ui_effects`, directly or
through another row: `combobox_animation`, `listbox_smooth_scroll`,
`menu_animation`, `menu_fade`, `selection_fade`, `tooltip_animation`,
`tooltip_fade` and `cursor_shadow`. Beside the six rows the master gates
directly, WinTune counts `tooltip_fade` and `menu_fade`, because
`tooltip_fade` is a member of Learn's UI effects list and `menu_fade` is gated
by `menu_animation`, which the master gates, so either can be cleared or
masked along with the master too.
Cost of the two extra rows: one more snapshot and SET each, which change
nothing when the master only gates.

- **Snapshots.** Any Apply or Restore that touches `ui_effects` first reads
  every companion through its GET and records it, before any write, as a
  companion of the master (`companion_of` in the store). A failed GET refuses
  the job. A row that already has its own snapshot keeps it. Except when the
  master is live off and the job leaves it off: then no companion is read or
  snapshotted, since its GET may read a masked off (see "Master staying off").
- **History.** Companions are not History rows of their own and are not counted
  on Home; the master's row says "also restores {0} effects". A companion the
  user changes directly keeps its first-touch original but becomes its own
  History row.
- **Restore order.** Restoring the master restores its companions with it: when
  the restored master is on, the master first, then the companions; when it is
  off, the companions first, the master last.
- **Master from off to on.** A companion's GET may read off while the master is
  off, whatever its stored value, so a snapshot taken then can be wrong. When
  an Apply turns the master from live off to on, or a Restore sets the master
  on before its companions, every companion snapshotted in that job is read
  again once the master's SET and readback succeed, that value replaces the
  snapshot, and the store is saved again before any gated row is written. This
  is the one exception to "every snapshot GET comes before the first write".
  If the re-read or the save fails, no gated row is written and the report says
  so.
- **Master going off.** In a batch that turns the master off, the snapshot of a
  touched companion is kept even when its readback matches its original, as the
  master's SET (written last) may clear it.
- **Master staying off.** No companion is read, snapshotted or written while
  the master is live off and the job leaves it off. In an Apply that does not
  turn the master on, a touched companion gets no snapshot (its GET may read
  masked) and no SET, and is reported held by the master; the page cannot ask
  for this (the row is disabled), the engine refuses it anyway. An Apply that
  sets such a master off again (a page that saw it on) takes no companion
  snapshot either. A Restore that sets such a master off takes no new
  companion snapshot and writes no companion, even one that has a snapshot:
  each is reported held by the master and keeps its snapshot, to be restored
  once the master is on.
- **Master-off restore.** When the master is live on and a Restore sets it
  off, its companions are written first. After the master's SET off, each
  companion written before it is read again: a value still at its original is
  forgotten, any other keeps its snapshot and is reported held by the master
  (never forgotten on a readback taken before the master went off).
- **HeldByMaster.** When a companion's SET is read back while `ui_effects` is
  live off and the value differs, the issue is "Windows keeps this effect off
  while UI effects is off", not a plain mismatch, and the snapshot is kept. If
  that GET of the master fails, WinTune cannot tell the two apart: the issue is
  "unverified" and the snapshot is kept.
- **When the GETs read off.** A master-off restore leaves the companions
  that are on as held rows: WinTune cannot verify them, so it keeps their
  snapshots and shows them. That is safe and visible, and checklist item 4
  decides whether it is the real behaviour.
- **Forget.** A companion is forgotten on its own when it is restored, or when
  the master is back at its original, after a GET of each; one whose live
  value still differs is kept, as its own History row.

### The `.reg` net

Each Apply first writes `reg-backups\<stamp>-visual-effects.reg`: the values
directly in `HKCU\Control Panel\Desktop` and `HKCU\Control Panel\Desktop\WindowMetrics`,
as single values, never a key delete. It is a last-resort net, and **WinTune
never imports it**. Importing it by hand also puts back `UserPreferencesMask`,
the bitfield that holds these effects, so it reverts Mouse & keyboard's
ClickLock, Sonar and Vanish too; it also reverts the wallpaper and the window
metrics (title and menu fonts); and the values take effect only at the next
sign-in, not in the running session. Use **Restore original** in History
instead. A restore writes no `.reg`.

Before the first change to a setting, its value, read through its GET, is saved
in `visual-effects-backups.json` (in `%ProgramData%\Wintune`, per user then
setting id, as `{ timestamp, value }` plus the optional `companion_of`, which
is left out when empty; no registry bytes). If saving it or the `.reg` fails,
nothing is applied. **Restore original** sets that value through the same
call, reads it back, and drops the snapshot only if they match. When an Apply
brings a setting back to its original, its snapshot is dropped, except the
rows the companion rules above keep.

### Evidence

| Claim | Status | Source |
| --- | --- | --- |
| `SystemParametersInfoW` has a GET and a SET action for each setting above | DOCUMENTED | Microsoft Learn, *SystemParametersInfoW function* (https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-systemparametersinfow), the Desktop, Menu, UI effects, Window and Accessibility parameter tables |
| `SPIF_UPDATEINIFILE` writes the setting to the user profile; `SPIF_SENDCHANGE` broadcasts `WM_SETTINGCHANGE` | DOCUMENTED | Same page, the `fWinIni` parameter |
| Minimize and maximize animation uses an `ANIMATIONINFO` with `uiParam` equal to its size; non-zero `iMinAnimate` is on | DOCUMENTED | Same page (Window table); *ANIMATIONINFO structure* (https://learn.microsoft.com/windows/win32/api/winuser/ns-winuser-animationinfo) |
| `SPI_SETUIEFFECTS` FALSE disables all UI effects and TRUE enables them; the UI effects list is combo box, cursor shadow, gradient captions, hot tracking, list box smooth scrolling, menu animation, menu underlines, selection fade, tooltip animation and tooltip fade | DOCUMENTED | Same page, the UI effects table. Menu fade and drop shadow are in the Menu and Desktop tables |
| Menu fade is ignored unless menu animation is on; tooltip fade is meaningful only if tooltip animation is on | DOCUMENTED | Same page |
| Font smoothing on or off takes its value in `uiParam`; smoothing type needs smoothing on; contrast needs type ClearType, valid 1,000..2,200, default 1,400 | DOCUMENTED | Same page; *ClearType antialiasing* (https://learn.microsoft.com/windows/win32/gdi/cleartype-antialiasing), whose sample passes TRUE in `uiParam` |
| Caret width defaults to 1, also its minimum | DOCUMENTED | `SystemParametersInfoW` page, the Window table |
| Client area animation exists as its own setting | DOCUMENTED | `SystemParametersInfoW` page, the Accessibility table; *Client-area animation* (https://learn.microsoft.com/windows/win32/winauto/client-area-animation) |
| Gradient captions are not supported on Windows 10 and later | DOCUMENTED | Microsoft Learn, *GetSysColor function* (https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-getsyscolor) |
| Fades and shadows need more than 256 colours (always true today) | DOCUMENTED | `SystemParametersInfoW` page, the UI effects table |
| The values land in `HKCU\Control Panel\Desktop` (`CaretWidth`, `FocusBorderWidth`, `FocusBorderHeight`, `FontSmoothing`, `FontSmoothingType`, `UserPreferencesMask`) and `Desktop\WindowMetrics\MinAnimate`, mostly as `REG_SZ` numbers and `REG_DWORD` for the caret, focus border and smoothing type | OBSERVED | Seen on the development PC (Windows 11, build 26300), where they agreed with the live GETs wherever a named value exists. Learn never says the "user profile" is `HKCU` and names no value, so WinTune only reads them |
| `UserPreferencesMask` was `9E1E078012000000`: the byte with 0x80 matches UI effects on, and a clear bit matches cursor shadow off, as the GETs say | OBSERVED | Same machine. The bit layout is FOLKLORE (not on Learn), which is why the mask is never edited or restored by bytes |
| The live ClearType contrast was 1,200 while `FontSmoothingGamma` read 0, so the registry does not hold the live number | OBSERVED | Same machine. That 0 means "use the tuner's value" is FOLKLORE |
| Seen on the development PC: UI effects, window, client area, combo box, list box, menu, menu fade, selection fade, tooltip, tooltip fade and drop shadow on; cursor shadow off; smoothing on, type 2 (ClearType); caret 1, focus border 1 by 1; `VisualFXSetting` absent | OBSERVED | Read-only probe with `fWinIni` 0, no SET called |
| Whether the master overwrites each gated effect or only gates it, and whether a gated GET still reports its own value while the master is off | FOLKLORE | Not on Learn; commonly reported that the master is a separate bit (bit 31 of `UserPreferencesMask`) that gates the others. This is why the companion rules exist and why checklist item 4 records the real behaviour |
| Which Performance Options checkbox maps to which action, notably "Animate controls and elements inside windows" is client area animation and "Show shadows under windows" is drop shadow | FOLKLORE | No Learn page maps them. Learn ties drop shadow to `CS_DROPSHADOW` windows, menus and tooltips |
| Settings, Accessibility, Visual effects, "Animation effects" may flip several rows at once; the dialog may show "Custom" after a change | FOLKLORE | Commonly reported |
| Windows ships ClearType as the smoothing type, while the API default is Standard | FOLKLORE | Learn gives Standard as the API default; the shipped value is commonly reported |
| Every default marked FOLKLORE above is that of a new Windows 11 profile; the fades default to Fade and the focus border to 1 | FOLKLORE | Commonly reported, not on Learn |
| A SET takes its value in `pvParam` cast to a pointer for the "pv" actions and in `uiParam` for the "ui" ones | FOLKLORE | Learn's wording is vague for several; this is Win32 practice and the readback after each SET catches a wrong choice |
| Caret width 1..20 matches Settings, Accessibility, Text cursor | FOLKLORE | Not on Learn; the focus border range 1..10 is chosen, not documented |
| Some programs read these settings only when they start | FOLKLORE | Not on Learn; this is why the page says some programs show a change only after a restart |

### Not handled here

None of these has a `SystemParametersInfo` action (Explorer or DWM read them,
often only at a restart), and each would need its own registry evidence:

| Item | Where it lives | Status |
| --- | --- | --- |
| Show thumbnails instead of icons | `Explorer\Advanced\IconsOnly` | FOLKLORE |
| Show translucent selection rectangle | `Explorer\Advanced\ListviewAlphaSelect` | FOLKLORE |
| Drop shadows for icon labels on the desktop | `Explorer\Advanced\ListviewShadow` | FOLKLORE |
| Animations in the taskbar | `Explorer\Advanced\TaskbarAnimations` | FOLKLORE |
| Enable Peek | `Software\Microsoft\Windows\DWM\EnableAeroPeek` | FOLKLORE |
| Save taskbar thumbnail previews | `DWM\AlwaysHibernateThumbnails` | FOLKLORE |
| The dialog's radio choice | `Explorer\VisualEffects\VisualFXSetting` | FOLKLORE |
| Transparency effects | `Themes\Personalize\EnableTransparency` | FOLKLORE |

Settings that have an action pair but are left out: gradient captions
(`SPI_[GS]ETGRADIENTCAPTIONS`, ignored by Windows 10 and later, DOCUMENTED),
hot tracking (`SPI_[GS]ETHOTTRACKING`, not in the dialog and its effect under
visual styles is unclear, FOLKLORE), `SPI_[GS]ETCLEARTYPE` (a second ClearType
switch; Learn documents smoothing plus smoothing type, DOCUMENTED), font
smoothing orientation (`SPI_[GS]ETFONTSMOOTHINGORIENTATION`, RGB or BGR
per panel, the ClearType Text Tuner's job; the pair is DOCUMENTED, RGB was
OBSERVED on the development PC), menu underlines
(`SPI_[GS]ETMENUUNDERLINES`, owned by Accessibility keys as
`keyboard_cues`), "disable
overlapped content" (`SPI_[GS]ETDISABLEOVERLAPPEDCONTENT`, a low-vision
accessibility setting that is not in the dialog; DOCUMENTED, off on the
development PC, OBSERVED) and "Show window contents while dragging" (`SPI_[GS]ETDRAGFULLWINDOWS`, owned
by Mouse & keyboard as `drag_full_windows`; this page links there).

#### Pre-merge checklist (Visual effects)

Not run by the developer: the engine is covered by tests with a fake
`EffectsApi` and the `.reg` by tests in a registry sandbox, and no test calls a
real SET. Nothing was changed through WinTune and then looked at in Performance
Options, Registry Editor or Notepad. The owner runs this before merging, on a
real PC, and records each result next to its item. Note the starting values
first (or use History's **Restore all** at the end).

- [ ] 1. Turn "Animate windows when minimizing and maximizing" off, Apply:
  minimizing Notepad no longer animates, and Performance Options shows the box
  cleared. Turn it on again. Result: ______
- [ ] 2. In a classic menu bar (Registry Editor), menu animation on with Slide,
  Apply: menus slide. Fade: they fade. Menu animation off: they just appear.
  Result: ______
- [ ] 3. Turn "Show shadows under mouse pointer" on, Apply: the pointer has a
  shadow and Performance Options shows it checked. Result: ______
- [ ] 4. Note the gated rows, turn UI effects off, Apply: Registry Editor menus
  no longer animate. After the rescan, record which case happens: the gated rows
  keep their values (the master only gates), or they read off (either cleared:
  the master stored off for them; or reads off: their GETs report off while
  the master is off). Then restore UI effects from History: menus
  animate again and the gated rows show their noted values. What each outcome
  means:
  - The gated rows keep their values (the master only gates): nothing special;
    the extra companion snapshots were harmless, and the restore only brings the
    master back.
  - The rows are cleared: the master's restore brings the effects back
    from its companions; the menus animating again and the gated rows showing
    their noted values is the proof.
  - The rows read off (their GETs report off): a write is reported as "Windows keeps this
    effect off while UI effects is off", and nothing is lost, but a master-off
    restore leaves the companions that are on as held rows (WinTune cannot
    verify them). If rows remain listed under History after the restore, a
    follow-up is needed to model that case; record which rows remained.

  Result: ______
- [ ] 5. Set smoothing type Standard, Apply: Magnifier shows grey text edges, no
  colour fringes. Back to ClearType, contrast 2,200: text is darker. Restore
  both from the rows. Result: ______
- [ ] 6. Caret width 5 and focus border 3 x 3, Apply: Notepad's caret is thick,
  Settings > Accessibility > Text cursor shows 5, and Tab in the Run dialog
  (Win+R) shows a thick focus rectangle. Result: ______
- [ ] 7. For performance, Apply; then History, Saved originals, Visual effects,
  Restore all: the page and Performance Options show the originals; the group is
  empty. Result: ______
- [ ] 8. Change two settings, Apply, sign out and in: WinTune and Performance
  Options still show them. Restore them. Result: ______

Record anything that differs, with the step and the Windows version, before
merging.

## Region formats

The Region formats module shows and changes 22 date, time, number and currency
formats of the signed-in user, in four sections: Date, Time, Numbers and
Currency. They are the overrides of the current regional format that Windows
documents as settable, the same values as Settings > Time & language >
Language & region > Regional format and the old `intl.cpl` "Customize format"
dialog. The module writes nothing to the registry. Every change goes through
`SetLocaleInfoW`; the values Windows keeps under
`HKCU\Control Panel\International` are read only, for a `.reg` safety net.

Pages on Microsoft Learn are named below by their path under
`https://learn.microsoft.com/windows/win32/`. DOCUMENTED means a Learn page
says it, OBSERVED means it was seen on the development PC (Windows 11, build
26300, regional format fr-FR) or in the windows-sys 0.59 sources, and FOLKLORE
means it is commonly reported but not on Learn.

### What WinTune reads

| Source | Use |
| --- | --- |
| `GetLocaleInfoEx(NULL, LCTYPE, …)` | The live value of every format (the user's override, else the locale's value), at each scan, before each Apply (to snapshot it) and right after each `SetLocaleInfoW` (the readback). A size call first, then the read. A `NULL` locale name is the user default locale: `LOCALE_NAME_USER_DEFAULT` is `NULL` in the C header and is not defined in windows-sys 0.59 (OBSERVED) |
| `GetLocaleInfoEx(NULL, LCTYPE \| LOCALE_NOUSEROVERRIDE, …)` | The locale's own value, without the user's override, for the "Windows default" menu item and the "Format defaults" preset only. `LOCALE_NOUSEROVERRIDE` is 0x80000000. Learn "strongly discourages" it because the data varies by machine and Windows version (DOCUMENTED, `intl/locale-nouseroverride`), which is why WinTune never stores it: it is read again at each scan |
| `GetLocaleInfoEx(NULL, LOCALE_SLOCALIZEDDISPLAYNAME, …)` (0x0002) | The display name on the Regional format card ("French (France)"), in Windows' UI language |
| `GetUserDefaultLocaleName` | The regional format's name (`fr-FR`), into 85 units including the NUL (`LOCALE_NAME_MAX_LENGTH`, defined locally because windows-sys has it only in a feature WinTune does not enable). Stored with each snapshot |
| `GetDateFormatEx` and `GetTimeFormatEx` | The preview under each picture row: the picture formatted on Monday 9 March 2026, 14:05:09, flags 0. Read-only calls, cached per picture until the next scan. With the **Open Windows region settings** button (`ShellExecuteW`), they are the only Windows calls on the UI thread, and neither writes a setting |
| `GetUserNameExW` and `WTSQuerySessionInformationW` | The account check, as in Mouse & keyboard: the account WinTune runs as, read from the process token, against the user signed in to the current session. If they differ, or the check fails, the sections are replaced by a banner and nothing is applied |
| `HKCU\Control Panel\International` | The values directly in the key (not its subkeys `Geo`, `User Profile` and `User Profile System Backup`), read only, for the `.reg` net below |

### What WinTune writes

Nothing directly. WinTune never writes `HKCU\Control Panel\International`, or
any other registry key, for this module. It never deletes a value either.

Each change is one `SetLocaleInfoW(LOCALE_USER_DEFAULT, LCTYPE, text)` call
from the table below, made only on Apply or Restore, on the job worker thread.
Numbers are passed as their decimal text (`"1"`). Every call is followed at
once by a `GetLocaleInfoEx` readback. A refused call, a failed readback, or a
readback that differs from the value written is reported for that format, and
the next one is still written. The write order is the table order.

After the writes, if at least one `SetLocaleInfoW` succeeded, WinTune
broadcasts `WM_SETTINGCHANGE` once, with `wParam` 0 and `lParam` pointing to
`"intl"`, through `SendMessageTimeoutW(HWND_BROADCAST, …, SMTO_ABORTIFHUNG,
5000 ms)`. The timeout is the same as the Environment variables broadcast
(one shared constant), and a timeout is not an error. Learn says the caller of
`SetLocaleInfoW` must send this broadcast (DOCUMENTED).

An Apply runs in this order, as in Visual effects, and any refusal before step 6
writes nothing:

1. The account check (above).
2. Every value is checked against the rules under "The settings".
3. Every format the Apply touches is read. When one side of a decimal / grouping
   pair is touched and the other is not, the other side is read too, and both
   pair rules are checked on the resulting values. The regional format's name
   is read for the snapshots. A failed read refuses the Apply.
4. Each touched format gets a snapshot on first touch (value and regional
   format name). An existing snapshot is kept as it is.
5. `region-formats-backups.json` is saved, then the `.reg` is written.
6. The writes, each with its readback.
7. A snapshot whose readback equals its original is dropped, and the store is
   saved again.
8. The one broadcast.

### The settings

Limits count UTF-16 units without the terminating NUL (Learn's figure minus
one). The registry column is the value name OBSERVED under
`HKCU\Control Panel\International`, for this reference and the `.reg` only;
WinTune never writes it. That the value names map one to one to the `LCTYPE`s
is FOLKLORE. The Learn column gives each page under `intl/`.

| Id | Section | LCTYPE | Hex | Page control | Range or limit | Registry | Learn page |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `short_date` | Date | `LOCALE_SSHORTDATE` | 0x001F | picture dropdown | 79 | `sShortDate` | `locale-sshortdate` |
| `long_date` | Date | `LOCALE_SLONGDATE` | 0x0020 | picture dropdown | 79 | `sLongDate` | `locale-slongdate` |
| `first_day_of_week` | Date | `LOCALE_IFIRSTDAYOFWEEK` | 0x100C | dropdown | 0..6, 0 = Monday (DOCUMENTED) | `iFirstDayOfWeek` | `locale-ifirstdayofweek` |
| `first_week_of_year` | Date | `LOCALE_IFIRSTWEEKOFYEAR` | 0x100D | dropdown | 0..2 | `iFirstWeekOfYear` | `locale-ifirstweekofyear` |
| `long_time` | Time | `LOCALE_STIMEFORMAT` | 0x1003 | picture dropdown | 79 | `sTimeFormat` | `locale-stime-constants` |
| `short_time` | Time | `LOCALE_SSHORTTIME` | 0x0079 | picture dropdown | 79 (FOLKLORE, see the Conflict below) | `sShortTime` | `locale-sshorttime` (no limit stated) |
| `am_symbol` | Time | `LOCALE_S1159` | 0x0028 | text field | 14, may be empty | `s1159` | `locale-s1159` |
| `pm_symbol` | Time | `LOCALE_S2359` | 0x0029 | text field | 14, may be empty | `s2359` | `locale-s2359` |
| `decimal_symbol` | Numbers | `LOCALE_SDECIMAL` | 0x000E | text field | 3, not empty | `sDecimal` | `locale-sdecimal` |
| `grouping_symbol` | Numbers | `LOCALE_STHOUSAND` | 0x000F | text field | 3, may be empty | `sThousand` | `locale-sthousand` |
| `digit_grouping` | Numbers | `LOCALE_SGROUPING` | 0x0010 | dropdown | `3;0`, `3;2;0`, `3`, `3;2` | `sGrouping` | `locale-sgrouping` |
| `decimal_digits` | Numbers | `LOCALE_IDIGITS` | 0x0011 | dropdown | 0..9 | `iDigits` | `locale-idigits` |
| `leading_zero` | Numbers | `LOCALE_ILZERO` | 0x0012 | toggle | 0 / 1 | `iLZero` | `locale-ilzero` |
| `negative_number_format` | Numbers | `LOCALE_INEGNUMBER` | 0x1010 | dropdown | 0..4 | `iNegNumber` | `locale-ineg-constants` |
| `list_separator` | Numbers | `LOCALE_SLIST` | 0x000C | text field | 3, not empty | `sList` | `locale-slist` |
| `measurement` | Numbers | `LOCALE_IMEASURE` | 0x000D | Metric / U.S. | 0 / 1 | `iMeasure` | `locale-imeasure` |
| `currency_symbol` | Currency | `LOCALE_SCURRENCY` | 0x0014 | text field | 12, not empty | `sCurrency` | `locale-scurrency` |
| `currency_positive_format` | Currency | `LOCALE_ICURRENCY` | 0x001B | dropdown | 0..3 | `iCurrency` | `locale-icurrency` |
| `currency_negative_format` | Currency | `LOCALE_INEGCURR` | 0x001C | dropdown | 0..15 | `iNegCurr` | `locale-ineg-constants` |
| `currency_decimal_digits` | Currency | `LOCALE_ICURRDIGITS` | 0x0019 | dropdown | 0..9 | `iCurrDigits` | `locale-icurrdigits` |
| `currency_decimal_symbol` | Currency | `LOCALE_SMONDECIMALSEP` | 0x0016 | text field | 3, not empty | `sMonDecimalSep` | `locale-smon-constants` |
| `currency_grouping_symbol` | Currency | `LOCALE_SMONTHOUSANDSEP` | 0x0017 | text field | 3, may be empty | `sMonThousandSep` | `locale-smon-constants` |

The hex values are the windows-sys 0.59 constants (OBSERVED; a catalog test pins
each against its constant). Every `LCTYPE` above is in Learn's list "Constants
Used by Both SetLocaleInfo and GetLocaleInfo" (DOCUMENTED,
`intl/locale-information-constants`). Values are Windows' own text, compared
exactly: fr-FR uses U+202F (narrow no-break space) as its grouping symbol
(OBSERVED), so
any character that is not a control character is allowed in a symbol.

**Conflict:** WinTune limits all four pictures to 79 units. Learn documents 80
including the NUL for `LOCALE_SSHORTDATE`, `LOCALE_SLONGDATE` and
`LOCALE_STIMEFORMAT`, but its `LOCALE_SSHORTTIME` page states no limit. The 79
for `short_time` is FOLKLORE, on the reasoning that the short time is derived
from the long time. It stays until checklist item 12 has been run.

Rules WinTune checks before any write (a failure refuses the whole Apply and is
shown under the row):

- **Every value:** at most its limit, no control character, no NUL.
- **Numbers from a list:** the plain decimal text of a value in the range (no
  sign, space or leading zero: `"07"` and `" 1"` are refused), as Windows stores
  it (OBSERVED). `digit_grouping` must be one of its four values.
- **Separators:** `decimal_symbol`, `grouping_symbol`, `currency_decimal_symbol`,
  `currency_grouping_symbol` and `list_separator` hold no digit. The decimal and
  grouping symbols may not be equal, for numbers and for currency, checked on
  the values after the Apply (pending, else live).
- **Date pictures:** not empty, quotes balanced, unquoted letters only `d`, `M`,
  `y` and `g`, and at least one `d`, `M` or `y`.
- **Time pictures:** not empty, quotes balanced, unquoted letters only `h`, `H`,
  `m`, `s` and `t`, and at least one `h` or `H`. A new `short_time` may not hold
  `;`: a live list of patterns is shown by its first pattern and kept unless
  changed.
- **Quotes:** `''` is a literal quote inside or outside quoted text; a single
  `'` opens or closes quoted text, and quoted text is not checked against the
  letter sets. This accepts Learn's examples `'abc''bar'` and
  `dddd, dd' de 'MMMM' de 'yyyy`.

**Restore original** writes the stored value exactly, with no check beyond "no
NUL" (a `short_time` list is written back as it was).

### What follows a write

Writing one value makes Windows set others from it (DOCUMENTED,
`intl/locale-information-constants`):

| Written | Windows also sets |
| --- | --- |
| `LOCALE_SSHORTDATE` | `LOCALE_SDATE`, `LOCALE_IDATE`, `LOCALE_ICENTURY`, `LOCALE_IDAYLZERO`, `LOCALE_IMONLZERO` |
| `LOCALE_SLONGDATE` | `LOCALE_ILDATE` |
| `LOCALE_STIMEFORMAT` | `LOCALE_STIME`, `LOCALE_ITIME`, `LOCALE_ITLZERO`, `LOCALE_ITIMEMARKPOSN` |
| `LOCALE_ICURRENCY` | `LOCALE_IPOSSEPBYSPACE`, `LOCALE_IPOSSYMPRECEDES` |
| `LOCALE_INEGCURR` | `LOCALE_SPOSITIVESIGN`, `LOCALE_INEGSEPBYSPACE`, `LOCALE_INEGSYMPRECEDES`, `LOCALE_INEGSIGNPOSN`, `LOCALE_IPOSSIGNPOSN` |

So restoring the written value restores what it set, and WinTune never writes a
derived value itself. `LOCALE_STIMEFORMAT` does not set `LOCALE_SSHORTTIME`,
and `LOCALE_SSHORTTIME` is what Settings writes as "Short time" (FOLKLORE).

### Windows default and the presets

"Windows default" is the locale's own value, read at each scan with
`LOCALE_NOUSEROVERRIDE`. Choosing it only sets a pending value, written like any
other. No documented API removes an override (none found on Learn): writing the
default leaves an override that is equal to the default, not "no override".
The `intl.cpl` "Reset" button is said to delete the registry values
(FOLKLORE); WinTune never does that. The item is disabled when the shown value
already equals the default, when the default could not be read, or when the
default breaks the rules above (for example a `short_time` default that is a
`;` list).

The two header presets only fill pending choices; nothing is written until
Apply:

- **ISO 8601:** `short_date` `yyyy-MM-dd`, `long_time` `HH:mm:ss`, `short_time`
  `HH:mm`, `first_day_of_week` 0 (Monday) and `first_week_of_year` 2. Learn's
  ISO week rule also needs the Gregorian calendar (DOCUMENTED,
  `intl/locale-ifirstweekofyear`), which WinTune does not change or check.
- **Format defaults:** every row to its Windows default, skipping a row whose
  default could not be read or breaks the rules, with a toast saying how many
  were kept.

### Regional format changes

Each snapshot records the regional format's name (`fr-FR`) at snapshot time,
because locale data can change between Windows versions and machines and should
not be stored for exchange (DOCUMENTED, `intl/using-persistent-locale-data`).
What Settings does to the overrides when the user picks another regional format
is not on Learn; it is said to reset them to the new format's values
(FOLKLORE).

- A scan that reads another regional format name than the last one drops every
  pending choice and closes every "Custom…" field, with a toast when that
  dropped something. Snapshots are never touched.
- A snapshot saved under another regional format is still restored. Its History
  row and its "Restore original" item add "(saved under fr-FR)", and the
  restore's confirm dialog names both formats.

### The `.reg` net

Each Apply first writes `reg-backups\<stamp>-region-formats.reg`: the values
directly in `HKCU\Control Panel\International` (including `Locale` and
`LocaleName`), as single values, with no subkey and never a key or value
delete. It is a last-resort net, and **WinTune never imports it**. Importing it
by hand writes the registry without `SetLocaleInfoW`, so running programs are
not told and the derived values above are not updated together. It also writes
`Locale` and `LocaleName` back: importing a `.reg` taken under another regional
format reverts the regional format itself, not only the overrides. Use
**Restore original** in History instead. A restore writes no `.reg`.

Before the first change to a format, its value, read through `GetLocaleInfoEx`,
is saved in `region-formats-backups.json` (in `%ProgramData%\Wintune`, per user
then format id, as `{ timestamp, value: { value, locale } }`, where `locale` is
the regional format's name). If saving it or the `.reg` fails, nothing is
applied. **Restore original** writes that value through `SetLocaleInfoW`, reads
it back, and drops the snapshot only if they match. When an Apply brings a
format back to its original, its snapshot is dropped. A format id this version
does not know is listed in History by its raw id, and its restore is reported
as an unknown setting.

### Evidence

| Claim | Status | Source |
| --- | --- | --- |
| `SetLocaleInfoW` "sets an item of information in the user override portion of the current locale", does not set the system defaults, and ignores `Locale` in the Unicode version | DOCUMENTED | Microsoft Learn, *SetLocaleInfoW function* (https://learn.microsoft.com/windows/win32/api/winnls/nf-winnls-setlocaleinfow) |
| It should be called only by a regional settings utility and only when the user asked for the change; the caller must broadcast `WM_SETTINGCHANGE` | DOCUMENTED | Same page |
| One `LCTYPE` per call; numbers are passed as text | DOCUMENTED | *Retrieving and Setting Locale Information* (https://learn.microsoft.com/windows/win32/intl/retrieving-and-setting-locale-information) |
| `SetLocaleInfoW` does not broadcast by itself | FOLKLORE | Not stated on Learn. WinTune broadcasts once per job either way |
| The user written is the calling token's user | FOLKLORE | Learn says only "associated with a particular user". The account check guards against a WinTune running as another administrator |
| `SetLocaleInfoW` does not check what a picture means: a bad picture may be stored and shown wrongly | FOLKLORE | Not on Learn. This is why WinTune checks every value first |
| `GetLocaleInfoEx` with `cchData` 0 returns the size including the NUL, and 0 means failure; an empty value has size 1 | DOCUMENTED | *GetLocaleInfoEx function* (https://learn.microsoft.com/windows/win32/api/winnls/nf-winnls-getlocaleinfoex). `s1159`, `s2359` and the positive sign were empty on the development PC (OBSERVED) |
| `LOCALE_NOUSEROVERRIDE` returns the locale database value; its use is strongly discouraged | DOCUMENTED | *LOCALE_NOUSEROVERRIDE* (https://learn.microsoft.com/windows/win32/intl/locale-nouseroverride) |
| `GetUserDefaultLocaleName` needs 85 units including the NUL | DOCUMENTED | *GetUserDefaultLocaleName function* (https://learn.microsoft.com/windows/win32/api/winnls/nf-winnls-getuserdefaultlocalename) and *Locale Name Constants* (https://learn.microsoft.com/windows/win32/intl/locale-name-constants) |
| `LOCALE_SLOCALIZEDDISPLAYNAME` is the full localized name in the UI language | DOCUMENTED | *LOCALE_SLOCALIZED\* Constants* (https://learn.microsoft.com/windows/win32/intl/locale-slocalized-constants) |
| Every `LCTYPE` of the table can be set, and the derived values follow | DOCUMENTED | *Locale Information Constants* (https://learn.microsoft.com/windows/win32/intl/locale-information-constants) |
| No API removes an override | DOCUMENTED | By absence: no reset or delete call on the pages above |
| `intl.cpl`'s "Reset" deletes the registry values | FOLKLORE | Commonly reported |
| Date pictures `d` to `dddd`, `M` to `MMMM`, `y` to `yyyyy`, `g`, `gg`; quoting with `'`, `''` for a quote | DOCUMENTED | *Day, Month, Year, and Era Format Pictures* (https://learn.microsoft.com/windows/win32/intl/day--month--year--and-era-format-pictures) |
| Time pictures `h`, `hh`, `H`, `HH`, `m`, `mm`, `s`, `ss`, `t`, `tt` | DOCUMENTED | *Hour, Minute, and Second Format Pictures* (https://learn.microsoft.com/windows/win32/intl/hour--minute--and-second-format-pictures) |
| `LOCALE_SSHORTDATE`, `LOCALE_SLONGDATE` and `LOCALE_STIMEFORMAT` hold at most 80 characters including the NUL | DOCUMENTED | https://learn.microsoft.com/windows/win32/intl/locale-sshortdate, https://learn.microsoft.com/windows/win32/intl/locale-slongdate, https://learn.microsoft.com/windows/win32/intl/locale-stime-constants |
| `LOCALE_SSHORTTIME` can hold a `;` list, the preferred pattern first, and states no limit | DOCUMENTED | https://learn.microsoft.com/windows/win32/intl/locale-sshorttime |
| `short_time` is limited to 79 units | FOLKLORE | The Conflict above; checklist item 12 |
| Learn is inconsistent on `y`: the pictures page says the last digit, the `GetDateFormatEx` remarks read it as `yy` | DOCUMENTED | Both pages; the preview shows which applies |
| `GetDateFormatEx` and `GetTimeFormatEx` take a custom picture, and a bad picture is not an error | DOCUMENTED | *GetDateFormatEx function* (https://learn.microsoft.com/windows/win32/api/datetimeapi/nf-datetimeapi-getdateformatex) and *GetTimeFormatEx function* (https://learn.microsoft.com/windows/win32/api/datetimeapi/nf-datetimeapi-gettimeformatex) |
| Unquoted `/` and `:` are what Windows itself stores (`dd/MM/yyyy`, `HH:mm:ss`) | OBSERVED | Development PC |
| Unquoted `,` in a picture is copied as it is (the en-US long date form) | FOLKLORE | Checklist item 10 |
| Unquoted letters outside the picture sets are copied by `GetDateFormat` but may be misread elsewhere | FOLKLORE | Why WinTune refuses them |
| The `INEGNUMBER`, `ICURRENCY` and `INEGCURR` tables used for the samples | DOCUMENTED | *LOCALE_INEG\* Constants* (https://learn.microsoft.com/windows/win32/intl/locale-ineg-constants) and *LOCALE_ICURRENCY* (https://learn.microsoft.com/windows/win32/intl/locale-icurrency) |
| `WM_SETTINGCHANGE` with `"intl"` is what the system sends after a locale change, to all top-level windows | DOCUMENTED | *WM_SETTINGCHANGE message* (https://learn.microsoft.com/windows/win32/winmsg/wm-settingchange) |
| Explorer and the taskbar clock show a change at once; many programs, and .NET's cached `CultureInfo`, only after a restart | FOLKLORE | Why the page says some programs show a change only after a restart; checklist item 2 |
| The preview's `tt` uses the live AM/PM symbols, so a pending symbol shows only after Apply | FOLKLORE | Checklist item 11 |
| Swapping the decimal and grouping symbols in one Apply works (the symbols are equal for a moment) | FOLKLORE | Checklist item 4. If a write fails, it is reported and the snapshot restores it |
| Settings resets the overrides when the user picks another regional format | FOLKLORE | Checklist item 5 |
| Locale data should not be persisted for exchange | DOCUMENTED | *Using Persistent Locale Data* (https://learn.microsoft.com/windows/win32/intl/using-persistent-locale-data) |
| `HKCU\Control Panel\International` holds the values as `REG_SZ` (`Locale`, `LocaleName` `fr-FR`, `sShortDate` `dd/MM/yyyy`, `sLongDate` `dddd d MMMM yyyy`, `sTimeFormat` `HH:mm:ss`, `sShortTime` `HH:mm`, `sDecimal` `,`, `sThousand` and `sMonThousandSep` a blank, likely U+202F, `sGrouping` `3;0`, `sList` `;`, `sCurrency` `€`, `iCurrency` 3, `iNegCurr` 8, `iNegNumber` 1, `iDigits` 2, `iCurrDigits` 2, `iLZero` 1, `iMeasure` 0, `iFirstDayOfWeek` 0, `iFirstWeekOfYear` 2), plus derived values and three subkeys | OBSERVED | Read only on the development PC. Learn never names this key, which is why WinTune only reads it |
| `ms-settings:regionformatting` opens the Region page of Settings | DOCUMENTED | *Launch Windows Settings*, the ms-settings URI scheme reference, "Time and language" (https://learn.microsoft.com/windows/apps/develop/launch/launch-settings) |
| Opening it through `ShellExecuteW` with the "open" verb works | FOLKLORE | Learn shows `LaunchUriAsync`; checklist item 9 |

### Not handled here

- The regional format (locale) itself: Learn documents no per-user Win32 call to
  change it (only PowerShell `Set-Culture` and the unattend `UserLocale`). The
  card shows it read only, with a button that opens Settings.
- Calendar type, reading layout, native digits, digit substitution, paper size,
  the positive and negative signs, `LOCALE_SYEARMONTH` and
  `LOCALE_SMONGROUPING`.
- `LOCALE_SDATE` and `LOCALE_STIME`: obsolete since Vista, "Do not use"
  (DOCUMENTED). `LOCALE_IDATE`, `LOCALE_ILDATE` and `LOCALE_ITIME`: derived from
  the pictures, or get only (DOCUMENTED); WinTune writes the pictures instead.
- The system locale, the time zone, and the display and input languages.
- A listener for changes made in Settings while WinTune is open: they show at
  the next scan.

#### Pre-merge checklist (Region formats)

Not run by the developer: the engine is covered by tests with a fake
`RegionApi` and the `.reg` by tests in a registry sandbox, and no test calls a
real `SetLocaleInfoW` or broadcast. Nothing was changed through WinTune and then
looked at in Settings, File Explorer or Registry Editor. The owner runs this
before merging, on a real PC, and records each result next to its item. Note
the starting values first (or use History's **Restore all** at the end).

- [ ] 1. Change `short_date`, Apply: the readback (same process, right after
  `SetLocaleInfoW`) shows the new value, with no mismatch reported. Result: ______
- [ ] 2. Set `short_time` `HH:mm` and `short_date` `yyyy-MM-dd`, Apply: the
  taskbar clock and File Explorer's Date modified column update after the
  "intl" broadcast, without signing out. Result: ______
- [ ] 3. Set `short_time` `H:mm`, Apply: Settings > Time & language > Language
  & region > Regional format shows the same short time, and `long_time` is
  unchanged. Result: ______
- [ ] 4. With `,` and `.` as decimal and grouping symbols (or the reverse), swap
  `decimal_symbol` and `grouping_symbol` in one Apply: record whether both writes
  succeed or one fails. Result: ______
- [ ] 5. Change two values, Apply; change the regional format in Settings; then
  restore from History: the confirm dialog names both formats. Record what
  Windows shows after the restore. Result: ______
- [ ] 6. Change two values, Apply, sign out and in: WinTune and Settings still
  show them. Restore them. Result: ______
- [ ] 7. Open the `.reg` of an Apply in Notepad: it holds only the values
  directly in `HKCU\Control Panel\International` (including `Locale` and
  `LocaleName`), no subkey and no delete line. Result: ______
- [ ] 8. Set `grouping_symbol` and `am_symbol` empty, Apply: both read back as
  empty, with no failure. Restore them. Result: ______
- [ ] 9. "Open Windows region settings" opens the Region page of Settings.
  Result: ______
- [ ] 10. Under fr-FR and under en-US, "Format defaults": no row is skipped and
  no "Windows default" item is disabled; every fixed-list entry's preview reads
  as intended (an unquoted `,` included). Result: ______
- [ ] 11. With `long_time` `h:mm:ss tt`, change `pm_symbol`: record whether the
  preview shows the new marker before Apply or only after it. Result: ______
- [ ] 12. The 79-unit `short_time` limit (FOLKLORE, the Conflict above): set a
  custom `short_time` of exactly 79 units (for example `HH:mm` followed by a
  quoted literal of 74 units, quotes included), Apply. Pass: it reads back
  exactly, with no failed write; record what Settings and the taskbar clock
  show, then restore it. If Windows refuses it or cuts it, record the longest
  value it keeps, so the limit can be fixed. Result: ______
- [ ] 13. A narrow window: size WinTune to its minimum width (920 pixels) and,
  on a date or time row (for example `short_date`), open "Custom…" and make a
  pending change, so the row shows the dropdown, the text field, the `…` button
  and the "Not applied" pill at once. Pass: all four sit on one row, none
  overlaps another or the row's title, none is cut off, and the page has no
  horizontal scroll bar. Do the same in French. Result: ______

Record anything that differs, with the step and the Windows version, before
merging.

## Accessibility keys

The Accessibility keys module shows and changes 18 settings of the signed-in
user, in five sections: Sticky Keys, Filter Keys, Toggle Keys, Mouse Keys, and
Keyboard and notifications. They are the four keyboard accessibility features
with their shortcuts and a few documented options, plus keyboard access-key
underlines and how long notifications stay. The module writes nothing to the
registry. Every change goes through `SystemParametersInfoW`; the values Windows
keeps under `HKCU\Control Panel\Accessibility` are read only, for a `.reg`
safety net.

Pages on Microsoft Learn are named below by their path under
`https://learn.microsoft.com/en-us/windows/win32/`. DOCUMENTED means a Learn
page says it, OBSERVED means it was seen on the development PC (Windows 11,
build 26300) or in the windows-sys 0.59 sources, and FOLKLORE means it is
commonly reported but not on Learn. "Qualified" means Learn prefixes the
meaning of a bit with "Windows 95/98, Windows 2000:" (or a near variant) and
says nothing about later versions.

### What WinTune reads

| Source | Use |
| --- | --- |
| `SPI_GETSTICKYKEYS` 0x003A, `SPI_GETFILTERKEYS` 0x0032, `SPI_GETTOGGLEKEYS` 0x0034, `SPI_GETMOUSEKEYS` 0x0036 | The four structures, each with `cbSize` set and `uiParam` = the structure's size (8, 24, 8 and 28 bytes). A `uiParam` of 0, as the other SPI modules pass, is not accepted. Read at each scan, before each Apply (to snapshot), right before each SET (the fresh read of the read-modify-write) and right after it (the readback) |
| `SPI_GETKEYBOARDCUES` 0x100A, `SPI_GETMESSAGEDURATION` 0x2016 | The two plain values: a `BOOL` and a `ULONG` in `pvParam`. The same reads at the same moments |
| `SPI_GETUIEFFECTS` 0x103E | Only on the failure path of `keyboard_cues`: when its readback differs, to tell "held off by UI effects" from a mismatch |
| `GetUserNameExW` and `WTSQuerySessionInformationW` | The account check, as in Mouse & keyboard: the account WinTune runs as, read from the process token, against the user signed in to the current session. If they differ, or the check fails, the sections are replaced by a banner and nothing is applied |
| The six keys of the `.reg` net below | The values directly in each key, read only |

### What WinTune writes

Nothing directly. WinTune never writes `HKCU\Control Panel\Accessibility`,
`HKCU\Control Panel\Desktop` or any other registry key for this module, and it
never deletes a value.

Each change is one `SystemParametersInfoW` SET with `SPIF_UPDATEINIFILE |
SPIF_SENDCHANGE`, made only on Apply or Restore, on the job worker thread.
`SPIF_UPDATEINIFILE` writes the new value to the user profile and
`SPIF_SENDCHANGE` broadcasts `WM_SETTINGCHANGE` after it (DOCUMENTED), so
WinTune makes no separate broadcast. A SET of a structure must carry all its
members (DOCUMENTED), so WinTune writes a structure by read-modify-write:

1. A fresh GET of the whole structure.
2. Only the bits and fields of the rows being changed take their wanted value.
   Every other bit and field keeps the value just read, including the state
   bits Windows ignores on a SET.
3. One SET of the whole structure.
4. A GET again, then the readback check below.

`keyboard_cues` and `notification_time` are single values: the SET takes the
value as `pvParam` (0 or 1, or the seconds) and a GET into a `u32` reads it
back.

An Apply runs in this order, and any refusal before step 6 writes nothing:

1. The account check.
2. Every pending value is checked against the ranges below.
3. Every structure or value the Apply touches is read. A failed read refuses
   the Apply.
4. Each touched row gets a snapshot on first touch, from that read. An existing
   snapshot is kept. `keyboard_cues` is snapshotted like every row, even while
   UI effects is off (ruling R1; checklist item 7).
5. `accessibility-keys-backups.json` is saved, then the `.reg` is written. If
   either fails, nothing is applied.
6. The writes, one read-modify-write per structure, in the order Sticky Keys,
   Filter Keys, Toggle Keys, Mouse Keys, keyboard cues, notification time. A
   failure on one structure is reported and the next is still written.
7. A snapshot whose readback equals its original is dropped, and the store is
   saved again. A refused SET or a failed fresh GET has no readback, so a
   snapshot this Apply took for it is dropped. An unverified or held row keeps
   its snapshot.

### The settings

The hex of a bit is its value in `dwFlags`. "Field" is a numeric member of the
structure. The SET column is the action WinTune calls; the GET column is its
pair. The bit and action values are the windows-sys 0.59 constants (OBSERVED);
a catalog test pins each of them.

| Id | Section | Structure or value | Bit or field | Hex | GET | SET | Control | Range | Learn page |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `sticky_keys` | Sticky Keys | `STICKYKEYS` | `SKF_STICKYKEYSON` | 0x00000001 | 0x003A | 0x003B | toggle | on / off | `api/winuser/ns-winuser-stickykeys` |
| `sticky_shortcut` | Sticky Keys | `STICKYKEYS` | `SKF_HOTKEYACTIVE` | 0x00000004 | 0x003A | 0x003B | toggle, "Press Shift five times" | on / off | same |
| `sticky_lock` | Sticky Keys | `STICKYKEYS` | `SKF_TRISTATE` | 0x00000080 | 0x003A | 0x003B | toggle, lock a modifier pressed twice | on / off | same |
| `sticky_two_keys_off` | Sticky Keys | `STICKYKEYS` | `SKF_TWOKEYSOFF` | 0x00000100 | 0x003A | 0x003B | toggle | on / off | same |
| `sticky_sound` | Sticky Keys | `STICKYKEYS` | `SKF_AUDIBLEFEEDBACK` | 0x00000040 | 0x003A | 0x003B | toggle | on / off | same |
| `filter_keys` | Filter Keys | `FILTERKEYS` | `FKF_FILTERKEYSON` | 0x00000001 | 0x0032 | 0x0033 | toggle; turning on asks first | on / off | `api/winuser/ns-winuser-filterkeys` |
| `filter_shortcut` | Filter Keys | `FILTERKEYS` | `FKF_HOTKEYACTIVE` | 0x00000004 | 0x0032 | 0x0033 | toggle, "Hold right Shift for 8 seconds" | on / off | same |
| `filter_beep` | Filter Keys | `FILTERKEYS` | `FKF_CLICKON` | 0x00000040 | 0x0032 | 0x0033 | toggle | on / off | same |
| `toggle_keys` | Toggle Keys | `TOGGLEKEYS` | `TKF_TOGGLEKEYSON` | 0x00000001 | 0x0034 | 0x0035 | toggle | on / off | `api/winuser/ns-winuser-togglekeys` |
| `toggle_shortcut` | Toggle Keys | `TOGGLEKEYS` | `TKF_HOTKEYACTIVE` | 0x00000004 | 0x0034 | 0x0035 | toggle, "Hold Num Lock for 5 seconds" (see Conflict 1) | on / off | same, and `winauto/built-in-accessibility-features` |
| `mouse_keys` | Mouse Keys | `MOUSEKEYS` | `MKF_MOUSEKEYSON` | 0x00000001 | 0x0036 | 0x0037 | toggle | on / off | `api/winuser/ns-winuser-mousekeys` |
| `mouse_shortcut` | Mouse Keys | `MOUSEKEYS` | `MKF_HOTKEYACTIVE` | 0x00000004 | 0x0036 | 0x0037 | toggle, "Left Alt + left Shift + Num Lock" | on / off | same |
| `mouse_speed` | Mouse Keys | `MOUSEKEYS` | `iMaxSpeed` | field | 0x0036 | 0x0037 | slider, raw number | 10 to 360, step 10 | same (range qualified "Windows NT/2000", see Conflict 2) |
| `mouse_acceleration` | Mouse Keys | `MOUSEKEYS` | `iTimeToMaxSpeed` | field | 0x0036 | 0x0037 | slider, shown in seconds with one decimal | 1000 to 5000 ms, step 100 | same |
| `mouse_modifiers` | Mouse Keys | `MOUSEKEYS` | `MKF_MODIFIERS` | 0x00000040 | 0x0036 | 0x0037 | toggle, Ctrl to speed up, Shift to slow down | on / off | same (qualified, see Conflict 2) |
| `mouse_numlock` | Mouse Keys | `MOUSEKEYS` | `MKF_REPLACENUMBERS` | 0x00000080 | 0x0036 | 0x0037 | two choices: Num Lock on (bit set) or off (bit clear) | on / off | same (qualified, see Conflict 2) |
| `keyboard_cues` | Keyboard and notifications | `BOOL` | value | none | 0x100A | 0x100B | toggle, underline access keys | on / off | `api/winuser/nf-winuser-systemparametersinfow` |
| `notification_time` | Keyboard and notifications | `ULONG`, seconds | value | none | 0x2016 | 0x2017 | dropdown | 5, 7, 15, 30, 60, 300 s (see Conflict 3) | same |

The same two codes as `keyboard_cues` are listed as `SPI_[GS]ETMENUUNDERLINES`
in the UI effects table of the same page. Visual effects leaves them out and
says that Accessibility keys owns them.

Structure sizes, from the windows-sys 0.59 field lists (all members are
32 bits): `STICKYKEYS` 8 bytes, `FILTERKEYS` 24, `TOGGLEKEYS` 8, `MOUSEKEYS` 28.
A test pins each.

**No default.** Learn documents no default for any of the 18 settings: not on
the four structure pages, the `SystemParametersInfoW` page, the built-in
features page or the games page. So no row has a "Windows default" item, and
the `...` menu of a row holds only **Restore original**, shown once a snapshot
exists. The values seen on the development PC (OBSERVED, see the Evidence table)
look like those of a fresh account (FOLKLORE) and are observations only.

### Ranges

Checked on the page and again in the engine before any write:

- `mouse_speed`: 10 to 360. `mouse_acceleration`: 1000 to 5000.
- `notification_time`: at least 1, and one of 5, 7, 15, 30, 60 or 300.
- A value of the wrong kind (a number for a toggle, a flag for a number) is
  refused.

A live value outside a range, or off the slider's steps, is shown as it is and
kept until the user moves the slider. It is never validated unless changed. A
restore writes the stored original with the kind check only, not the range.

### Readback: ignored and preserved bits

After each SET, the structure is read again.

- Each touched row must read back as written, else that row is a mismatch.
- Every other bit and field is compared with what was written. A difference is
  "Windows changed other options" for that structure, and nothing more is
  written to it. The report names any untouched row that changed, with its
  before and after values. Such a row has no snapshot.
- `cbSize` is not compared.

State bits that Windows changes by itself are ignored on readback:

| Structure | Ignored | Mask |
| --- | --- | --- |
| `STICKYKEYS` | the twelve Shift, Ctrl and Alt latched and locked bits (0x3F000000 and 0x003F0000; DOCUMENTED as ignored on SET), the four Windows key latched and locked bits (0xC0000000 and 0x00C00000; see Conflict 4) and `SKF_AVAILABLE` 0x00000002 | 0xFFFF0002 |
| `FILTERKEYS` | `FKF_AVAILABLE` 0x00000002 | 0x00000002 |
| `TOGGLEKEYS` | `TKF_AVAILABLE` 0x00000002 | 0x00000002 |
| `MOUSEKEYS` | `MKF_LEFTBUTTONDOWN`, `MKF_RIGHTBUTTONDOWN`, `MKF_LEFTBUTTONSEL`, `MKF_RIGHTBUTTONSEL` and `MKF_MOUSEMODE` (DOCUMENTED as ignored on SET), and `MKF_AVAILABLE` 0x00000002 | 0xB3000002 |

Bits and fields preserved (written back as read, and compared):

- `STICKYKEYS`: `SKF_CONFIRMHOTKEY` 0x8, `SKF_HOTKEYSOUND` 0x10, `SKF_INDICATOR`
  0x20 and the undefined bits 0x0000FE00.
- `FILTERKEYS`: `FKF_CONFIRMHOTKEY` 0x8, `FKF_HOTKEYSOUND` 0x10, `FKF_INDICATOR`
  0x20, the undefined bits 0xFFFFFF80, and the timings `iWaitMSec`,
  `iDelayMSec`, `iRepeatMSec` and `iBounceMSec`.
- `TOGGLEKEYS`: `TKF_CONFIRMHOTKEY` 0x8, `TKF_HOTKEYSOUND` 0x10, `TKF_INDICATOR`
  0x20, the undefined bits 0xFFFFFFC0 and the row bits the job did not touch.
- `MOUSEKEYS`: `MKF_CONFIRMHOTKEY` 0x8, `MKF_HOTKEYSOUND` 0x10, `MKF_INDICATOR`
  0x20, the undefined bits 0x4CFFFF00, and `iCtrlSpeed`, `dwReserved1` and
  `dwReserved2`.
- In each structure, the bits and fields of rows the job did not touch.

The Filter Keys timings are kept exactly as they are. Learn says BounceKeys on
(`iBounceMSec` non-zero) needs the other three at zero, and BounceKeys off needs
all three non-zero (DOCUMENTED), and does not say what a SET does with another
combination. Writing the timings back as read never creates one.

For `keyboard_cues`, when the readback differs WinTune reads `SPI_GETUIEFFECTS`.
If that reads off, the failure is "held by UI effects" (Windows may keep this off
while UI effects is off on the Visual effects page) and the snapshot is kept. If
that read itself fails, WinTune cannot tell the two apart: the failure is
"unverified" and the snapshot is kept.

### Filter Keys

Turning `filter_keys` on asks first, at Apply, because the keyboard may then
ignore brief or repeated keystrokes. The dialog names the timings read by the
last scan: with `iBounceMSec` 0, how long a key must be held and the repeat
delay and rate, leaving out any timing that is 0; with `iBounceMSec` non-zero,
the bounce time. With all of them 0, only the generic line is shown. It says how
to turn Filter Keys off: on the page, or by holding right Shift for 8 seconds if
that shortcut is on; when `filter_shortcut` is off (pending, else live), it says
to turn Filter Keys off here or in Settings. Cancel writes nothing. A restore
that turns Filter Keys back on adds the same warning. When `filter_keys` is on
and `filter_shortcut` is pending off, that row shows a note.

### Presets

**Turn off all shortcuts** only fills pending choices; nothing is written until
Apply. It sets `sticky_shortcut`, `filter_shortcut`, `toggle_shortcut` and
`mouse_shortcut` to off. The features themselves stay as they are. A row shown
off gets no pending value (a pending "on" over a live off is cleared), and a
row locked by a failed scan is skipped. It does not touch the
`*_CONFIRMHOTKEY` bits: with the hot key off, the prompt cannot appear. Learn's
games sample clears `*_HOTKEYACTIVE` together with `*_CONFIRMHOTKEY`
(DOCUMENTED); that advice is for games that change settings behind the user's
back, and WinTune changes them on the user's request.

### Restore

**Restore original** (a row, or History) asks first, then runs the account
check and, for each stored id, an unknown id, a missing snapshot or a stored
value of the wrong kind is reported while the others are restored. The ids are
grouped by structure and each structure is written by the same read-modify-write
with the stored originals, so restoring one row leaves the other rows of its
structure as they are now, not as they were when the snapshot was taken. Each
write is read back and the snapshot is dropped only on a match. A restore writes
no `.reg`.

### The store

Before the first change to a setting, its value is saved in
`accessibility-keys-backups.json` (in `%ProgramData%\Wintune`, per user then
setting id, as `{ timestamp, value: { kind, data } }`, where `kind` is `Flag`
with a boolean or `Number` with an integer). For example
`{"users":{"U":{"sticky_shortcut":{"timestamp":"…","value":{"kind":"Flag","data":true}}}}}`.
If the file cannot be read, Apply and Restore are blocked. If saving it or the
`.reg` fails, nothing is applied. A setting id this version does not know is
listed in History by its raw id, and its restore is reported as an unknown
setting.

### The `.reg` net

Each Apply first writes `reg-backups\<stamp>-accessibility-keys.reg`: the values
directly in these six keys, as single values, with no other subkey and never a
key or value delete line.

- `HKCU\Control Panel\Accessibility`
- `HKCU\Control Panel\Accessibility\StickyKeys`
- `HKCU\Control Panel\Accessibility\Keyboard Response`
- `HKCU\Control Panel\Accessibility\ToggleKeys`
- `HKCU\Control Panel\Accessibility\MouseKeys`
- `HKCU\Control Panel\Desktop`

It is a last-resort net, and **WinTune never imports it**. Importing it by hand
writes the registry without `SystemParametersInfoW`, so running programs are not
told. It also reverts everything else in those keys: `UserPreferencesMask` in
`HKCU\Control Panel\Desktop` holds bits that Visual effects and Mouse & keyboard
own, and the Filter Keys timings sit in `Keyboard Response`. Use **Restore
original** in History instead. A restore writes no `.reg`.

### Evidence

| Claim | Status | Source |
| --- | --- | --- |
| The four structures are read and written with `SystemParametersInfoW`, a pointer to the structure in `pvParam` and `uiParam` = its size; for a GET the caller sets `cbSize`; a SET needs all members | DOCUMENTED | *SystemParametersInfoW function* (`api/winuser/nf-winuser-systemparametersinfow`) and the four structure pages |
| The sizes are 8, 24, 8 and 28 bytes (all members `u32`) | OBSERVED | windows-sys 0.59 field lists; a test pins them |
| The SPI codes and every flag value of the table match windows-sys 0.59 | OBSERVED | `UI/Accessibility` (`SKF_*` and the four structures, feature `Win32_UI_Accessibility`) and `UI/WindowsAndMessaging` (`FKF_*`, `MKF_*`, `TKF_*`, `SPI_*`, `SPIF_*`) |
| The twelve Shift, Ctrl and Alt latched and locked bits are ignored by `SPI_SETSTICKYKEYS` | DOCUMENTED | `api/winuser/ns-winuser-stickykeys` |
| The five `MKF_*` state bits are ignored by `SPI_SETMOUSEKEYS` | DOCUMENTED | `api/winuser/ns-winuser-mousekeys` |
| `SKF_CONFIRMHOTKEY`, `SKF_INDICATOR`, the `FKF_*`, `TKF_*` and `MKF_*` equivalents, `MKF_MODIFIERS`, `MKF_REPLACENUMBERS` and the `MKF_*` state bits are qualified "Windows 95/98, Windows 2000" (`TKF_INDICATOR`: "not implemented") | DOCUMENTED | The four structure pages. What they do on current Windows is FOLKLORE |
| Filter Keys timings: at most 20,000 ms; BounceKeys on needs the other three at 0; off needs all three non-zero | DOCUMENTED | `api/winuser/ns-winuser-filterkeys` |
| `iMaxSpeed` valid values 10 to 360, no unit | DOCUMENTED | `api/winuser/ns-winuser-mousekeys`, qualified "Windows NT/2000" |
| `iTimeToMaxSpeed` is in milliseconds, valid values 1000 to 5000 | DOCUMENTED | Same page, no qualifier |
| `iCtrlSpeed` is a multiplier, ignored if `MKF_MODIFIERS` is not set, no range; `dwReserved1` and `dwReserved2` must be zero | DOCUMENTED | Same page |
| `SPI_GETKEYBOARDCUES` and `SPI_SETKEYBOARDCUES`: a `BOOL`, TRUE when access keys are always underlined | DOCUMENTED | `SystemParametersInfoW` page, input parameters table |
| `SPI_SETUIEFFECTS` FALSE disables all UI effects, and its list includes menu underlines | DOCUMENTED | Same page, UI effects table |
| Whether UI effects off keeps keyboard cues off | FOLKLORE | Why a differing readback reads `SPI_GETUIEFFECTS`; checklist item 7 |
| `SPI_GETMESSAGEDURATION` and `SPI_SETMESSAGEDURATION`: notification pop-ups, in seconds, a `ULONG` | DOCUMENTED | `SystemParametersInfoW` page, accessibility parameters table. Learn documents no range and no default |
| The six dropdown entries are the Settings app's choices | FOLKLORE | Checklist item 8 |
| Hot keys: Filter Keys right Shift 8 seconds, Mouse Keys left Alt + left Shift + Num Lock, Sticky Keys Shift five times, Toggle Keys Num Lock | DOCUMENTED | `winauto/built-in-accessibility-features` and the structure pages (Conflict 1 for the time) |
| `SPIF_UPDATEINIFILE` writes the value to the user profile; `SPIF_SENDCHANGE` broadcasts `WM_SETTINGCHANGE` | DOCUMENTED | `SystemParametersInfoW` page |
| When the Sticky Keys shortcut triggers, Windows presents a warning dialog by default; a shortcut turned off with `SystemParametersInfo` stays off after the program exits | DOCUMENTED | `dxtecharts/disabling-shortcut-keys-in-games` |
| Which registry values hold the data: `HKCU\Control Panel\Accessibility` (`MessageDuration`, subkeys `StickyKeys`, `Keyboard Response`, `ToggleKeys`, `MouseKeys`); keyboard cues in `HKCU\Control Panel\Desktop\UserPreferencesMask` | FOLKLORE | Not on Learn. Read only on the development PC (OBSERVED): `MessageDuration` 5, `StickyKeys` `Flags` 510, `Keyboard Response` `Flags` 126 with 1000, 1000, 500 and `BounceTime` 0, `ToggleKeys` `Flags` 62, `MouseKeys` `Flags` 62 with `MaximumSpeed` 80 and `TimeToMaximumSpeed` 3000 |
| A GET on the development PC (OBSERVED): `STICKYKEYS` 0x000001FE; `FILTERKEYS` 0x0000007E, wait 1000, delay 1000, repeat 500, bounce 0; `TOGGLEKEYS` 0x0000003E; `MOUSEKEYS` 0x1000003E, max speed 80, time to max 3000, Ctrl speed 0; keyboard cues 0; message duration 5; UI effects 1 | OBSERVED | Read only, `uiParam` = size. A GET returns state bits (here `MKF_LEFTBUTTONSEL`), so the readback ignores them; `iCtrlSpeed` can be 0 while `MKF_MODIFIERS` is off |
| The calls are per user; a WinTune running as another account would change that account | FOLKLORE | As in the other SPI modules. The account check guards it |
| Windows keeps the values of an Apply after sign-out | FOLKLORE | Checklist item 6 |

**Conflict 1 (`toggle_shortcut`).** The `TOGGLEKEYS` page says "holding down the
NUM LOCK key for eight seconds"; Learn's built-in features page says five
seconds (both DOCUMENTED). The page's text follows the second. Checklist item 9
times it on a real PC.

**Conflict 2 (`mouse_modifiers`, `mouse_numlock`, `mouse_speed`).** WinTune
treats the "Windows 95/98, Windows 2000" qualifier on the `*_CONFIRMHOTKEY` and
`*_INDICATOR` bits as making them FOLKLORE on current Windows, and does not show
them. Learn puts the same qualifier on `MKF_MODIFIERS` and `MKF_REPLACENUMBERS`,
and "Windows NT/2000" on the `iMaxSpeed` range. Both rows ship, and the range is
used, because it is the only one Learn gives. Checklist items 10 and 11 check
them on current Windows.

**Conflict 3 (`notification_time`).** Learn documents the unit (seconds) and no
range. The lower bound 1 is kept; the upper bound and the six entries come from
the Settings app's choices, which are FOLKLORE. Checklist item 8 compares them
with Settings.

**Conflict 4 (Windows key bits).** The Windows key latched and locked bits of
`STICKYKEYS` are documented as state bits but are not in Learn's list of flags
ignored on a SET. WinTune ignores them on readback anyway, since they change with
key presses and a comparison would report noise. Checklist item 12 records them
before and after.

### Not handled here

- Filter Keys timings: kept as they are, never shown.
- High contrast, SoundSentry, AccessTimeout, ShowSounds, Narrator and Magnifier.
- Caret width and the focus border (Visual effects); ClickLock and pointer Sonar
  (Mouse & keyboard).
- The `*_CONFIRMHOTKEY` and `*_INDICATOR` bits, and the `*_HOTKEYSOUND` bits
  (the siren when a shortcut toggles a feature): preserved, not shown.
- `iCtrlSpeed`: no documented range. Preserved, not shown.
- A listener for changes made by a hot key or in Settings while WinTune is open:
  they show at the next scan.

#### Pre-merge checklist (Accessibility keys)

Not run by the developer: the engine is covered by tests with a fake backend and
the `.reg` by tests in a registry sandbox, and no test calls a real SET.
Nothing was changed through WinTune and then looked at in Settings or Registry
Editor. The owner runs this before merging, on a real PC, and records each
result next to its item. Note the starting values first (or use History's
**Restore all** at the end).

- [ ] 1. "Turn off all shortcuts", Apply; press Shift five times: no Sticky Keys
  prompt. Hold right Shift 8 seconds: no Filter Keys prompt. Result: ______
- [ ] 2. Settings > Accessibility > Keyboard shows the same states as the page
  for each feature and shortcut, after an Apply. Result: ______
- [ ] 3. Turn Filter Keys on: the confirmation names this machine's timings;
  Apply; brief key presses are ignored as described; turn it off on the page,
  Apply. Then once with the shortcut on, turn it off with right Shift for 8
  seconds. Result: ______
- [ ] 4. Mouse Keys on, speed 10 then 360, acceleration 1.0 s then 5.0 s: the
  keypad pointer is clearly slower and faster. Result: ______
- [ ] 5. Change three rows in two sections, Apply; History, Saved originals,
  Accessibility keys, Restore all: the page and Settings show the originals; the
  group is empty. Result: ______
- [ ] 6. Change two rows, Apply, sign out and in: WinTune and Settings still show
  them. Restore them. Result: ______
- [ ] 7. Turn UI effects off on the Visual effects page. Before any write here,
  record what this page shows for "Underline access keys" and what Settings
  shows for it; turn UI effects back on and compare (ruling R1: a masked off
  read while UI effects is off would make the snapshot wrong). Then, with UI
  effects off again, turn keyboard cues on here: record whether the readback
  holds (no failure) or reports "held by UI effects". Restore both.
  Result: ______
- [ ] 8. `notification_time` 30 s, Apply: Settings > Accessibility > Visual
  effects > "Dismiss notifications after this amount of time" shows 30 seconds,
  and its list matches the six entries. Result: ______
- [ ] 9. Toggle Keys shortcut on: holding Num Lock turns Toggle Keys on after 5
  or after 8 seconds (Conflict 1); record which. Result: ______
- [ ] 10. `mouse_modifiers` on: Ctrl speeds the keypad pointer, Shift slows it;
  `mouse_numlock` Num Lock on or off swaps the Num Lock state that moves the
  pointer (Conflict 2, qualified bits). Result: ______
- [ ] 11. Turn `mouse_modifiers` on and hold Ctrl while the keypad moves the
  pointer. If Ctrl does not speed it up, note it: that is expected when
  `iCtrlSpeed` is 0 (OBSERVED on the development PC). Result: ______
- [ ] 12. Read-only check, from PowerShell. Before any Apply, run
  `reg query "HKCU\Control Panel\Accessibility\StickyKeys" /v Flags`, then the
  same for `ToggleKeys`, then `reg query "HKCU\Control Panel\Accessibility\Keyboard Response" /v Flags`
  and the same with `/v DelayBeforeAcceptance`, `/v AutoRepeatDelay`,
  `/v AutoRepeatRate` and `/v BounceTime`, then
  `reg query "HKCU\Control Panel\Accessibility\MouseKeys" /v Flags` and the
  same with `/v MaximumSpeed` and `/v TimeToMaximumSpeed`. Note the values.
  Apply one change per section, then query again. Only the bits of the changed
  rows may differ in each `Flags` value, and the timing and speed values must
  not differ unless the row owns them. Then open History and check that no line
  says "Windows changed other options". This registry layout is FOLKLORE (Learn
  does not document it; it was OBSERVED on the development PC), so a value that
  cannot be found is not a failure of WinTune: say so in the result.
  Result: ______
- [ ] 13. Open the `.reg` of an Apply, in `%ProgramData%\Wintune\reg-backups`,
  the newest `*-accessibility-keys.reg`, in Notepad (do not double-click it: that
  imports it). It holds the direct values of the six keys above, no other subkey
  and no delete line. Result: ______

Record anything that differs, with the step and the Windows version, before
merging.

## User folders

The User folders module shows where Windows keeps six folders of the signed-in
user: Desktop, Documents, Downloads, Music, Pictures and Videos. It changes
where one of them points, puts it back at the original, or resets it to the
Windows default. The module writes nothing to the registry. Every change goes
through `SHSetKnownFolderPath`; the two `User Shell Folders` and `Shell Folders`
keys are read only, for a `.reg` safety net, and two policy values are read so
that WinTune stays out of the way of an organization.

**WinTune never moves, copies or deletes a file.** It changes only the path
Windows uses. Files already in the old folder stay where they are, and WinTune
says so wherever a change is shown. The one folder Windows may create is the
folder's own Windows default inside the profile.

The engine (`src/user_folders/`) is complete and tested. The page, its History,
Saved originals and Home entries and its translations are built, and the app
calls the engine through them.

Pages on Microsoft Learn are named in the Evidence table by their full URL.
DOCUMENTED means a Learn page says it, OBSERVED means it was seen in the
windows-sys 0.59 sources or on a development PC, and FOLKLORE means it is
commonly reported but not on Learn. Every value below carries its tag in the
Evidence table, which is the only place that decides.

### What WinTune reads

| Source | Use |
| --- | --- |
| `SHGetKnownFolderPath` with `KF_FLAG_DONT_VERIFY` (0x00004000) and a NULL token | The current path of each of the six folders, at each scan, before each Apply and Restore (all six, because the overlap rules need the untouched ones), and right after each SET (the readback). A missing folder comes back as a path instead of as an error |
| `SHGetKnownFolderPath` with `KF_FLAG_DEFAULT_PATH` (0x00000400), `KF_FLAG_NOT_PARENT_RELATIVE` (0x00000200) and `KF_FLAG_DONT_VERIFY` | The Windows default of each folder. It is never built from the user name: it is whatever Windows expands for the loaded profile |
| `SHGetKnownFolderPath` with `KF_FLAG_DONT_VERIFY`, for eight other folders | The places the rules compare with: the profile, Windows, Program Files, Program Files (x86), ProgramData, Roaming AppData, Local AppData and OneDrive (the table below). A failed read of the profile or of a protected folder fails the whole read; a failed read of OneDrive drops only that folder, and the environment variables below are still used |
| The environment variables `OneDrive`, `OneDriveConsumer` and `OneDriveCommercial` | More OneDrive folders, when they are not empty (O3) |
| `HKCU\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer`, value `DisablePersonalDirChange` | The "Prohibit User from manually redirecting Profile Folders" policy, `KEY_READ` only |
| `HKLM\SOFTWARE\Policies\Microsoft\OneDrive`, value `KFMBlockOptOut` | The OneDrive "Prevent users from redirecting their Windows known folders to their PC" policy, `KEY_READ` only |
| `GetDriveTypeW`, `GetVolumePathNameW` and the file system (`metadata`, `canonicalize`) | The facts of a path: its drive type, its volume root, whether it is a folder, and its final form (junctions, links and 8.3 names resolved). Never creates, writes or lists anything |
| `GetUserNameExW` and `WTSQuerySessionInformationW` | The account check, as in the other API modules: the account WinTune runs as against the user signed in to the current session. If they differ, or the check fails, nothing is applied |
| The two keys of the `.reg` net below | The values directly in each key, read only |

A policy value that is missing, or a DWORD of 0, is "not set". Any other DWORD,
and a value of any other type, is "set": Learn does not say what data an enabled
policy holds, so WinTune never fights one (FOLKLORE for the data). A key that
exists but cannot be read is an error, never "not set". `DisablePersonalDirChange`
is read under HKCU only, its documented scope, and `KFMBlockOptOut` under HKLM only.

Every known-folder call runs inside a COM scope: `CoInitializeEx` with
`COINIT_MULTITHREADED | COINIT_DISABLE_OLE1DDE`, balanced by `CoUninitialize` when it
returned S_OK or S_FALSE. When the thread already has COM in the other model
(`RPC_E_CHANGED_MODE`) that is enough, and nothing is uninitialized. The path
returned by the API is always freed with `CoTaskMemFree`, success or not.

### What WinTune writes

Nothing in the registry. WinTune never writes `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders`,
`HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders` or any
other key, and never deletes a value.

Each change is one `SHSetKnownFolderPath` call with flags 0 and a NULL token,
made only on Apply or Restore, on the job worker thread. A NULL token means the
current user of WinTune's own process token, which is why the account check
comes first: when a standard user types another administrator's credentials at
the UAC prompt, the process runs as that administrator and a NULL token would
redirect that administrator's folders. Passing the session user's token instead
is not possible (`WTSQueryUserToken` needs the SYSTEM account). `KF_FLAG_DONT_UNEXPAND`
is never passed: the SET page and the flag page disagree on what it does (see
Conflict 4), so the registry form of the stored path is Windows' choice. A path
that contains a NUL character is refused with `ERROR_INVALID_NAME` (123) before
the call, since Windows would read it only up to the NUL.

The path that is written is the accepted form (ruling R1): a drive letter in
upper case, a backslash, then the components, `/` read as `\`, repeated
backslashes collapsed and a trailing backslash dropped (except after the drive).
The pending choice, the confirmation and the readback comparison use the same
string. The snapshot is different: it holds the live path exactly as `get`
returned it (raw), not its accepted form. The final form (after `canonicalize`)
is used only to check the rules, never written, shown or stored, so a folder
picked through a junction or an 8.3 name is written as the user picked it. An
accepted path is at most 259 UTF-16 units (`MAX_PATH` is 260 with the NUL); a
character outside the BMP counts as 2.

An Apply runs in this order, and any refusal before step 7 writes nothing:

1. The account check, then the policy. `DisablePersonalDirChange` set is
   `PolicyBlocked`; a policy that cannot be read is `PolicyUnknown` and also
   refuses.
2. A fresh `SHGetKnownFolderPath` of all six folders and of the places. A failed
   read of any of them refuses the whole Apply (`Unreadable`), because an overlap
   with a folder that cannot be read cannot be ruled out.
3. For each touched folder, the Windows default (ruling R4): a failure refuses
   only a "Windows default" choice; for a picked folder it only means the choice
   is not treated as the default. A choice equal to the folder's live path is not
   a change, with one exception: a "Windows default" choice equal to the live
   path whose folder is missing (its probe says `Missing`) is kept, so the
   default can be written again and created (spec 5.10). A picked folder equal
   to the fresh default is treated as the Windows default.
4. The probes (ruling R2): every live path in a local form, touched or not (a
   path that starts with `\\` is not probed; that folder is locked anyway), and
   each target.
5. The locks (below), then the rules (below), for every change. Any problem
   refuses the whole Apply; a locked folder reports only its lock.
6. A snapshot on first touch, from the live path read in step 2. An existing
   snapshot is kept. The value is the expanded path as the API returned it: no
   documented API returns the unexpanded form (Conflict 2).
   Then `user-folders-backups.json` is saved, then the `.reg` is written. If
   either fails, nothing is applied and the store is put back as it was.
7. The writes, in the order Desktop, Documents, Downloads, Music, Pictures,
   Videos: the SET, then for a Windows default target only the create GET (below),
   then a GET as readback, compared by key (case-insensitive). A failed SET
   (`SetFailed`), a failed create (`NotCreated`: the redirect stays), a failed
   readback (`Unverified`) or another path (`Mismatch`) is reported and the next
   folder is still written.
8. A snapshot whose readback key equals its original's key is dropped, and the
   store is saved again. A refused SET has no readback, so a snapshot this Apply
   took for it is dropped. An unverified row keeps its snapshot.

The report lists every change as `Downloads: C:\Users\me\Downloads → D:\Downloads`
and every failure. Error codes with the high bit set (a failed HRESULT, for example
`0x80070005`) print in hex; any other code (a Win32 code) prints in decimal
(ruling R9).

No change notification is sent (see Evidence, E13 and O2).

### The folders

The ids are the stable keys of the store, History and the drift test. The rows
are in catalog order, which is also the write order. The "User Shell Folders
value" column is the value name Microsoft's support article gives for each
folder, with the same default. WinTune never writes it; it is the name the `.reg`
net holds.

| Id | `KNOWNFOLDERID` | GUID | Type | Default path | User Shell Folders value |
| --- | --- | --- | --- | --- | --- |
| `desktop` | `FOLDERID_Desktop` | {B4BFCC3A-DB2C-424C-B029-7FE99A87C641} | PERUSER | `%USERPROFILE%\Desktop` | `Desktop` |
| `documents` | `FOLDERID_Documents` | {FDD39AD0-238F-46AF-ADB4-6C85480369C7} | PERUSER | `%USERPROFILE%\Documents` | `Personal` |
| `downloads` | `FOLDERID_Downloads` | {374DE290-123F-4565-9164-39C4925E467B} | PERUSER | `%USERPROFILE%\Downloads` | `{374DE290-123F-4565-9164-39C4925E467B}` |
| `music` | `FOLDERID_Music` | {4BD8D571-6D19-48D3-BE97-422220080E43} | PERUSER | `%USERPROFILE%\Music` | `My Music` |
| `pictures` | `FOLDERID_Pictures` | {33E28130-4E1E-4676-835A-98395C3BC3BB} | PERUSER | `%USERPROFILE%\Pictures` | `My Pictures` |
| `videos` | `FOLDERID_Videos` | {18989B1D-99B5-455B-841C-AB7C74E4DDFC} | PERUSER | `%USERPROFILE%\Videos` | `My Video` |

`desktop`, `documents` and `pictures` are the three folders OneDrive Known Folder
Move (KFM) can take over, and the ones `KFMBlockOptOut` names. The on-disk
folder names are the English ones whatever the Windows language; Explorer shows a
localized name from the folder's `desktop.ini` (OBSERVED). A catalog test pins
each GUID against its windows-sys constant. A drift test reads only this section
and pins the six ids, their GUIDs and `User Shell Folders` value names, the eight
place GUIDs, the two `.reg` keys, the four `KF_FLAG_*` names, the store file, the
API and policy names, and checklist items 1 to 16.

Also read, never written (DOCUMENTED, E4):

| Place | `KNOWNFOLDERID` | GUID | Used by |
| --- | --- | --- | --- |
| Profile | `FOLDERID_Profile` | {5E6C858F-0E22-4760-9AFE-EA3317B67173} | The profile rule |
| Windows | `FOLDERID_Windows` | {F38BF404-1D43-42F2-9305-67DE0B28FC23} | The system location rule |
| Program Files | `FOLDERID_ProgramFiles` | {905E63B6-C1BF-494E-B29C-65B732D3D21A} | The system location rule |
| Program Files (x86) | `FOLDERID_ProgramFilesX86` | {7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E} | The system location rule |
| ProgramData | `FOLDERID_ProgramData` | {62AB5D82-FDC1-4DC3-A9DD-070D1D495D97} | The system location rule |
| Roaming AppData | `FOLDERID_RoamingAppData` | {3EB685DB-65F9-4CF6-A03A-E3EF65729F3D} | The system location rule |
| Local AppData | `FOLDERID_LocalAppData` | {F1B32785-6FBA-4FCF-9D55-7B8E7F157091} | The system location rule |
| OneDrive | `FOLDERID_SkyDrive` | {A52BBA46-E9E1-435F-B3D9-28DAA648C0F6} | The OneDrive rule and lock |

The flag values are the windows-sys 0.59 constants (OBSERVED; `KNOWN_FOLDER_FLAG`
is `i32` there while both functions take a `u32`, so the backend casts once), and
a catalog test pins each:

| Flag | Value | Used for |
| --- | --- | --- |
| `KF_FLAG_DEFAULT_PATH` | 0x00000400 | The Windows default |
| `KF_FLAG_NOT_PARENT_RELATIVE` | 0x00000200 | The Windows default |
| `KF_FLAG_DONT_UNEXPAND` | 0x00002000 | Never passed |
| `KF_FLAG_DONT_VERIFY` | 0x00004000 | Every read |
| `KF_FLAG_CREATE` | 0x00008000 | The create GET after a reset to the Windows default |

### The rules for a new location

A target is checked after the form rules of the accepted path, on facts read from
the file system, in the order of this table (the first break is the one reported;
every break refuses). The two refusals that come from the final form
(`NotAbsolute` and `NetworkPath` after `canonicalize`) are checked after the
existence rules. Rules marked "both forms" are checked on the accepted form and
on the final form, and a hit in either refuses. The drive type of `X:\` is read
first, and the probe goes further only on a fixed (`DRIVE_FIXED`, 3) or removable
(`DRIVE_REMOVABLE`, 2) drive, which are local (ruling R5, amended). On any other
drive the probe stops there, so a mapped network drive cannot stall WinTune. A
removable drive is probed so that an original saved there can be restored; as a
new target it is still refused (`NotFixedDrive`).

| Rule | Refused when | English text |
| --- | --- | --- |
| `Empty` | The path is empty | Choose a folder |
| `NotAbsolute` | It does not start with a drive letter, a colon and a backslash (`C:foo`, `x`), or starts with `\\?\` or `\\.\`, or its final form is neither `\\?\X:\…` nor `\\?\UNC\…` (for example `\\?\Volume{GUID}\…`, ruling R6) | Use a full path that starts with a drive letter |
| `NetworkPath` | It starts with `\\` (a UNC path), or its final form is `\\?\UNC\…` | Network paths are not supported |
| `RelativeComponent` | A component is `.` or `..` (never resolved: Learn calls such a path relative) | The path must not contain . or .. parts |
| `TrailingSpaceOrDot` | A component ends with a space or a period | A folder name must not end with a space or a dot |
| `TooLong` | More than 259 UTF-16 units | The path is too long (259 characters at most) |
| `Unreadable` | The probe failed with a code | Windows could not check the folder (error N) |
| `NotFixedDrive` | The drive type is not `DRIVE_FIXED` (removable, network, CD-ROM, RAM disk, unknown, no root) | The folder must be on a fixed local drive |
| `Missing` | The folder does not exist. Waived only for the Windows default (ruling R3) | The folder does not exist |
| `NotADirectory` | The path exists and is a file. Never waived, the default included (ruling R3) | The path is not a folder |
| `DriveRoot` | The target, in both forms, equals the root of its volume (`D:\`, or the root of a volume mounted in a folder) | A whole drive cannot be used |
| `SameAsOther`, `InsideOther`, `ContainsOther` | Both forms: equal to, inside, or containing the live path or the pending path of any other of the six folders, or the final form of either when it was probed (so two junctions to one directory meet) | Same folder as X, Inside the X folder, Contains the X folder |
| `ProfileRoot` | Both forms: equal to the profile folder or containing it. A subfolder of the profile is allowed: that is where the defaults live | The profile folder itself cannot be used |
| `SystemLocation` | Both forms: equal to, inside or containing the Windows folder, Program Files, Program Files (x86), ProgramData, Roaming AppData or Local AppData | Windows and program folders cannot be used |
| `InsideOneDrive` | Both forms: equal to or inside a OneDrive folder, because Learn says to use KFM for that (E6) | OneDrive manages folders inside it |

Notes on the rules:

- **Fixed drive before existence.** A path on a non-fixed drive reads
  `NotFixedDrive`, never `Missing` (ruling R5).
- **Overlap uses the live path as well as the pending one.** So two folders
  cannot swap places in one Apply: for a moment both would point at the same
  path, the state Learn's support article says Windows does not undo (E12). A
  swap takes two Applies through a third location. A target inside or equal to
  the folder's own live path is allowed.
- **Case.** Paths compare by a key: the normal form with every character
  lower-cased per character. NTFS compares with its own upcase table, and the two
  agree except for rare characters (O6).
- **OneDrive.** A OneDrive folder is whatever `FOLDERID_SkyDrive` and the three
  environment variables name (O3); no folder name is assumed.
- **Environment strings.** WinTune never expands or writes `%…%` forms.

### The Windows default

"Windows default" is the path `SHGetKnownFolderPath` returns with
`KF_FLAG_DEFAULT_PATH | KF_FLAG_NOT_PARENT_RELATIVE | KF_FLAG_DONT_VERIFY`, read at
scan time and again at Apply. It follows the profile that is loaded: on a machine
whose profiles live on `D:\Users`, or whose profile folder is `C:\Users\me.CONTOSO`,
the default is under that folder. For these six folders the parent is the profile,
which cannot be redirected, so `KF_FLAG_NOT_PARENT_RELATIVE` changes nothing today.

The rules above apply to it, except that it may be missing (only `Missing` is
waived; a file at the default path is `NotADirectory`, ruling R3). The overlap rule
still applies: a default that another folder occupies is refused.

**Creating it.** After the SET of a Windows default target, and only then, the
engine calls `SHGetKnownFolderPath` with `KF_FLAG_CREATE` alone (the create GET).
It creates the folder at its now-default path with "the security provisions
predefined for that folder" when it is missing, and does nothing when it exists.
It is never called for a folder the user picked (which must exist) and never on
Restore. Learn allows `KF_FLAG_CREATE` only with the GET functions, not with the
SET (Conflict 1). A failed create is `NotCreated`; the redirect stays and the
readback still runs.

### Locks

A locked row cannot be changed or restored by WinTune. An Apply that touches it
refuses as a whole (step 5 above); a Restore reports the lock for that folder and
still restores the others.

- **`DisablePersonalDirChange` set.** Every Apply and Restore refuses with
  `PolicyBlocked`, History restores included. A policy that cannot be read refuses
  too (`PolicyUnknown`).
- **A folder inside OneDrive.** Its live path is equal to or inside a OneDrive
  folder: `ManagedByOneDrive`. The reason is "by policy" when `KFMBlockOptOut` is
  set and the folder is one of the three KFM folders, else plain OneDrive. The lock
  follows the folder's location, not the policy alone: a Desktop that is not in
  OneDrive stays editable under `KFMBlockOptOut`, which forces only folders kept in
  OneDrive (E10). The advice is to stop the backup in OneDrive: settings, the
  Backup tab, Manage backup (E11).
  **The OneDrive-gone case (ruling R10).** Reads pass `KF_FLAG_DONT_VERIFY`, so
  `FOLDERID_SkyDrive` still returns `%USERPROFILE%\OneDrive` after OneDrive is
  unlinked or uninstalled. A folder left inside it stays locked, and the advice
  cannot be followed. v1 keeps the rule as specified; checklist item 11 records
  what happens for the owner.
- **A folder on a network path.** Its live path starts with `\\`, or its volume is
  `DRIVE_REMOTE` (4): `ManagedNetwork`. This is usually Folder Redirection set by
  Group Policy, which has no single documented value a program can read, so
  WinTune treats a network location as managed and v1 cannot write one back.

### Restore

**Restore original** (a row, or History) asks first, and then runs:

1. The account check and the policy, as Apply (whole refusal).
2. A fresh read of all six folders and of the places (whole refusal on a failure).
   Every live path in a local form is probed, not only the stored ones, so a
   junction on a folder WinTune never touched is seen by the overlap rule. A
   network path (UNC) is not probed; that folder is locked anyway.
3. For each stored id, in catalog order, one by one. A problem on one id is reported
   while the others are still restored: `UnknownSetting` (an id this version does
   not know), `NoOriginal`, a lock (`ManagedByOneDrive`, `ManagedNetwork`), an
   original that no longer qualifies (below), or an overlap.
4. The stored path is set exactly as saved (no `create_current`), read back, the
   snapshot is dropped only on a match, and the store is saved if it changed. A
   restore writes no `.reg`.

What a restored original is checked against is smaller than for a new choice,
because the stored path is where the folder was before WinTune touched it, so
putting it back is not a new choice. It is checked for:

- **Its form.** The stored string goes through the same normalization first. A UNC
  path is refused as `NetworkPath` and a relative path as `NotAbsolute`, and
  neither is ever probed. The backup store is trusted like every other WinTune
  store under `%ProgramData%\Wintune`, so a stored original is refused only for
  one of these reasons, and one that passes them all is restored as written:
  - a malformed form (UNC, relative, a device path);
  - a drive that is neither fixed nor removable (below);
  - `OriginalMissing` (below);
  - `Unreadable`, when the probe fails with a code (below);
  - an overlap (rule 5, both forms, against the current location of every one of
    the six folders, junctions included; below);
  - a lock (Locks, above).
- **Its drive.** An original on a fixed or a removable drive (a USB disk, an SD
  card) is probed and checked like any other. An original on any other drive
  (network, CD-ROM, RAM disk, unknown, no root) is refused as `NotFixedDrive`,
  because the probe stops at the drive type (ruling R5) and so its existence
  cannot be checked; writing a path whose existence is unknown is the riskier
  side. To put such a folder back, use Explorer: the folder's Properties, the
  Location tab.
- **Its existence.** A stored path that no longer exists, or is now a file, is
  `OriginalMissing`: "The original folder no longer exists: PATH. Choose Windows
  default instead." WinTune never recreates it. A probe that fails for another
  reason is refused as `Unreadable`.
- **Overlap.** The same overlap rule as Apply, on both forms, against **every one of
  the six folders' current locations** and **the other restored targets**, and
  against the final forms of those that were probed. So
  swapping two folders back, when each one's original is the other's current path,
  is refused, for the reason of the Apply swap above: it takes two restores through
  an intermediate location. An original refused by this rule still counts for the
  others.

The network, drive-root, profile, system-location and OneDrive-target rules are
not applied to a restore. An original that broke one of them is restored as it was.

Two behaviours go beyond the design (5.8 step 4 of
`docs/superpowers/specs/2026-12-06-user-folders-design.md`). First, the stored path
goes through the form normalization as a guard, so a UNC or relative string is
refused and never probed. Second, an original on a drive that is neither fixed nor
removable is refused (`NotFixedDrive`) instead of being written unchecked.

**A nested original (ruling R11).** An original that was nested in another folder
(Music at `D:\Docs\Music` with Documents at `D:\Docs`) is still refused by the
overlap rule, as `InsideOther`, whose text names the other folder: the risk Learn
describes (E12) outweighs "not a new choice". To get such a folder back, put the
other folder somewhere that does not contain it first.

**The swap-back case on the page.** When a folder's original is another folder's
current location, the engine refuses it by the overlap rule. The page says so
before the click: **Restore original** is disabled in the row's menu with the
reason (`uf.restore_blocked`), and the restore confirmation, which History's
**Restore all** also shows, has a line that explains it
(`uf.confirm.restore_blocked`). The engine is unchanged and stays the authority.

**A folder missing on removable media.** A folder that was deleted from an SD card
or a USB disk (a removable drive) shows **Folder missing**. The probe looks past
the drive type on a removable drive, so the missing folder is seen; it does not
stop at the drive type as it does on a network drive.

### The store

Before the first change to a folder, its path is saved in
`user-folders-backups.json` (in `%ProgramData%\Wintune`, per user then folder id, as
`{ timestamp, value }` where `value` is the original path as a string). For example
`{"users":{"U":{"downloads":{"timestamp":"…","value":"C:\\Users\\U\\Downloads"}}}}`.
If the file cannot be read, Apply and Restore are blocked. If saving it or the `.reg`
fails, nothing is applied. A folder id this version does not know is listed by its raw
id, and its restore is reported as an unknown setting. A snapshot is dropped only
after a successful restore or when the folder is back at its original by key.

### The `.reg` net

Each Apply first writes `reg-backups\<stamp>-user-folders.reg`: the values directly
in these two keys, as single values, with no subkey and never a key or value delete
line. A key that does not exist is skipped.

- `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders`
- `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders`

It holds the values for every known folder of the user, not only the six. It is a
last-resort net, and **WinTune never imports it**. Importing it by hand writes the
registry behind the API: running programs and Explorer are not told, so it needs
an Explorer restart or a sign-out (E12). It also puts back every value of both
keys, `AppData` and the other known folders included. Use **Restore original** in
History instead. A restore writes no `.reg`.

### Evidence

Learn pages are given by their full URL. A claim marked DOCUMENTED is what the page
says. A value is only DOCUMENTED when a Learn page gives it.

| # | Claim | Status | Source |
| --- | --- | --- | --- |
| E1 | `SHGetKnownFolderPath`: a NULL token is the current user; the caller frees the path with `CoTaskMemFree` whether it succeeds or not; no trailing backslash; `E_FAIL` and `E_INVALIDARG` | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shgetknownfolderpath |
| E2 | `SHSetKnownFolderPath` redirects a known folder; flags are 0 or `KF_FLAG_DONT_UNEXPAND`; a path of at most `MAX_PATH`, not empty; a NULL token is the calling application's user; per-user folders need User privileges (the page also says the caller needs Administrator privileges: self-contradictory); not for FIXED and VIRTUAL folders. It does not say that it moves or copies contents | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shsetknownfolderpath |
| E3 | The `KF_FLAG_*` values and meanings; `KF_FLAG_DONT_VERIFY` returns the path even if the folder is absent; `KF_FLAG_DEFAULT_PATH` and `KF_FLAG_NOT_PARENT_RELATIVE`; `KF_FLAG_CREATE` only with the GET functions; `KF_FLAG_DONT_UNEXPAND` only with the SET | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/ne-shlobj_core-known_folder_flag |
| E4 | The GUIDs, types and default paths of the tables above | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid |
| E5 | Call `CoInitializeEx` before `SHGetKnownFolderPath`; free the path with `CoTaskMemFree` | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/shell/known-folders |
| E6 | PERUSER and COMMON folders are redirectable, also to the network; use the SET or `IKnownFolder::SetPath`; use OneDrive KFM to put Documents, Pictures or Desktop in OneDrive | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/shell/working-with-known-folders |
| E7 | `CoTaskMemFree` | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/api/combaseapi/nf-combaseapi-cotaskmemfree |
| E8 | `CoInitializeEx` return values and balancing (S_FALSE included); MTA for threads without a window; `COINIT_DISABLE_OLE1DDE` | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/api/combaseapi/nf-combaseapi-coinitializeex and https://learn.microsoft.com/en-us/windows/win32/learnwin32/initializing-the-com-library |
| E9 | `DisablePersonalDirChange`: User scope, key `Software\Microsoft\Windows\CurrentVersion\Policies\Explorer` (so HKCU). The data of an enabled policy is not stated: WinTune reads any non-zero DWORD as set | DOCUMENTED | https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-desktop |
| E10 | `KFMBlockOptOut` under `HKLM\SOFTWARE\Policies\Microsoft\OneDrive` forces Documents, Pictures and Desktop to stay in OneDrive; KFM needs `DisablePersonalDirChange` disabled or not configured | DOCUMENTED | https://learn.microsoft.com/en-us/sharepoint/use-group-policy |
| E11 | KFM policies; users stop KFM in OneDrive: settings, Backup, Manage backup | DOCUMENTED | https://learn.microsoft.com/en-us/sharepoint/redirect-known-folders |
| E12 | The `User Shell Folders` value names and defaults; mapping one personal folder to another leaves the two joined; restart Explorer, sign out or restart after a registry edit | DOCUMENTED | https://learn.microsoft.com/en-us/troubleshoot/windows-client/shell-experience/change-personal-folder-location-fails |
| E13 | `SHChangeNotify` events; `SHCNE_ASSOCCHANGED` is about file associations. No event for a known-folder redirect is documented, so WinTune sends none | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shchangenotify |
| E14 | A name must not end with a space or a period; fully qualified and relative paths; UNC; `\\?\` turns off parsing | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file |
| E15 | `MAX_PATH` is 260 including the NUL | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/fileio/maximum-file-path-limitation |
| E16 | `GetDriveTypeW` needs a trailing backslash; `DRIVE_UNKNOWN` 0, `DRIVE_NO_ROOT_DIR` 1, `DRIVE_REMOVABLE` 2, `DRIVE_FIXED` 3, `DRIVE_REMOTE` 4, `DRIVE_CDROM` 5, `DRIVE_RAMDISK` 6 | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getdrivetypew |
| E17 | `GetVolumePathNameW` returns the volume root, mounted folders and junctions included, and succeeds for a missing trailing element when the volume exists | DOCUMENTED | https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getvolumepathnamew |
| O1 | `SHSetKnownFolderPath` does not check that the target exists. WinTune never relies on it | OBSERVED (to test) | Checklist item 4 |
| O2 | Explorer and open programs pick up the new path at once, or after a restart or a sign-out | FOLKLORE | Checklist items 7 and 14 |
| O3 | The environment variables `OneDrive`, `OneDriveConsumer` and `OneDriveCommercial` locate OneDrive folders; a work OneDrive may be found only through `OneDriveCommercial` | OBSERVED | Checklist item 12 |
| O4 | `HKCU\...\Explorer\Shell Folders` mirrors the expanded paths for old programs | FOLKLORE | Read only, for the `.reg` net |
| O5 | A drive-root target makes Explorer show the whole drive as that folder (`desktop.ini` at the root) | FOLKLORE | The `DriveRoot` rule |
| O6 | Lower-casing per character matches the file system's case-insensitive comparison, except for rare characters | FOLKLORE (close, not exact) | The path comparison key |
| (none) | The `FOLDERID_*` GUIDs, the five `KF_FLAG_*` values and the COM and file API names and features match the windows-sys 0.59 sources | OBSERVED | `Win32/UI/Shell`, `Win32/System/Com` (feature `Win32_System_Com`, the only feature added), `Win32/Storage/FileSystem`; a catalog test pins each value |
| (none) | The on-disk folder names are the English ones whatever the Windows language; Explorer shows a localized name from `desktop.ini` | OBSERVED | Development PC |
| (none) | A USB hard disk usually reports `DRIVE_FIXED` and a thumb drive `DRIVE_REMOVABLE` | FOLKLORE | Checklist item 13 |
| (none) | winit calls `OleInitialize` on the window thread and rfd initialises COM for its dialogs, so the known-folder calls (job threads only) can meet `RPC_E_CHANGED_MODE` | OBSERVED | winit 0.30.13 `window.rs`, rfd 0.15.4 `win_cid/utils.rs` |

**Conflict 1 (`KF_FLAG_CREATE` on the SET).** The design says to pass
`KF_FLAG_CREATE` for the Windows default. Learn allows it only with the GET
functions (E3). WinTune keeps the intent: a GET with `KF_FLAG_CREATE`, made right
after the SET and only for a Windows default target.

**Conflict 2 (the unexpanded form).** The design prefers the unexpanded form of a
path for the snapshot "if available". No documented API returns it, only the
registry, which WinTune does not use as a source. The snapshot is the expanded path,
so a snapshot inside the profile does not follow a later rename of the profile
folder.

**Conflict 3 (the change notification).** The design left it to the documents:
`SHCNE_ASSOCCHANGED` is documented for file associations only, and no event is
documented for a redirect (E13). WinTune sends nothing, so Explorer may show the
old location until it restarts (checklist item 7).

**Conflict 4 (`KF_FLAG_DONT_UNEXPAND`).** The SET page says that with the flag,
portions of the path "may be represented by environment strings"; the flag enum
page says it stores the full path without environment strings (E2 and E3). The
two pages say opposite things. WinTune passes flags 0, which both allow, and the
registry form of the stored path is Windows' choice (checklist item 9).

### Not handled here

- Moving, copying or deleting files, and recreating a missing original. The
  SET does not move files; the only documented API that does,
  `IKnownFolderManager::Redirect` with `KF_REDIRECT_COPY_CONTENTS`, is COM and out
  of scope.
- Other known folders (Saved Games, Favorites, Contacts, Links, Searches,
  3D Objects), the public folders, and library membership.
- Managing OneDrive Known Folder Move. WinTune reads it to stay out of its way and
  never starts, stops or imitates it.
- Network locations, mapped drives and removable media as a target (v1).
- Writing any registry key, and a change listener: a change made in Explorer while
  WinTune is open shows at the next scan.
- A test that calls a real `SHSetKnownFolderPath` or a `KF_FLAG_CREATE` GET.

#### Pre-merge checklist (User folders)

Not run by the developer: the engine is covered by tests with a fake backend, and
the `.reg` and the policy reads by tests in a registry sandbox. One real
read-only test calls every `get`, `get_default`, `places()` and `policy()` and
probes temp folders. No test calls a real SET or the create GET, and nothing was
changed through WinTune and then looked at in Explorer. The owner runs this on a
real PC and records each result next to its item. Items 1 to 15 are the design's
list; item 16 was added with the engine, because the CI runner has no OneDrive.
Items 4 and 16 need only the engine and can be run now. Items 1 to 3 and 5 to 15
need the User folders page and are run before this PR is merged.

- [ ] 1. Change Downloads to `D:\Test`, Apply: the readback matches (no Mismatch);
  Explorer's Downloads (navigation pane and Quick access) opens `D:\Test`.
  Result: ______
- [ ] 2. With Downloads at `D:\Test`, download a file in a browser: it lands in
  `D:\Test` (record whether the browser needed a restart). Result: ______
- [ ] 3. The files that were in the old Downloads are still there, untouched, and
  "Open old folder" opens it. Result: ______
- [ ] 4. On a test account, from PowerShell (`Add-Type` with a P/Invoke of
  `SHSetKnownFolderPath`), redirect Music to a path that does not exist: record
  whether the call returns an error. Put Music back the same way. WinTune never
  relies on it (O1). Result: ______
- [ ] 5. Restore original from the row: Downloads is back at the profile path, the
  snapshot is gone, History shows the restore. Result: ______
- [ ] 6. Windows default after renaming the default Downloads folder away: the
  confirmation says Windows will create it; after Apply it exists, with its
  Explorer name ("Downloads" or "Téléchargements") and icon. Rename the old folder
  back afterwards. Result: ______
- [ ] 7. After a change, record when Explorer shows the new location: open windows,
  new windows, after an Explorer restart, after sign-out (O2). Result: ______
- [ ] 8. Set Videos to a test folder, Apply, delete that test folder: the scan shows
  "Folder missing"; Restore original works. Result: ______
- [ ] 9. After a change, `reg query "HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders"`
  shows the new value; after Restore original of a folder inside the profile,
  record whether it is stored as `%USERPROFILE%\…` again (Conflict 4). Result: ______
- [ ] 10. Set `DisablePersonalDirChange`=1 under the HKCU policy key (test machine),
  rescan: the banner shows, every change is blocked, History restore is refused.
  Remove the value. Result: ______
- [ ] 11. On a machine with OneDrive backing up Desktop, Documents or Pictures:
  those rows show "Backed up by OneDrive" and cannot be changed; record what
  OneDrive shows. With `KFMBlockOptOut`=1 (test machine) the pill reads "Managed
  by your organization". Then unlink OneDrive (test account) and rescan: record
  whether the rows stay "Backed up by OneDrive" (expected in v1, ruling R10: a
  folder left in `%USERPROFILE%\OneDrive` stays locked). Result: ______
- [ ] 12. With a work or school OneDrive: the folder is found (its path matches
  `OneDriveCommercial`) and rows inside it are locked (O3). Result: ______
- [ ] 13. Pick a folder on a USB thumb drive, then on a USB hard disk: record
  `GetDriveTypeW` for each (the first refused, the second probably accepted).
  Result: ______
- [ ] 14. Sign out and in after a change: WinTune, Explorer and the Location tab of
  the folder's Properties show the new path. Restore it. Result: ______
- [ ] 15. Open the `.reg` of an Apply, in `%ProgramData%\Wintune\reg-backups`, the
  newest `*-user-folders.reg`, in Notepad (do not double-click it: that imports it).
  It holds the direct values of `User Shell Folders` and `Shell Folders`, no subkey
  and no delete line. Result: ______
- [ ] 16. Run the real read-only test (`cargo test --locked every_real_read_succeeds`)
  on a PC where Documents and Pictures are moved
  into OneDrive: every `get`, `get_default`, `places()` and `policy()` returns, the
  paths are absolute, and OneDrive appears in `places()`. The CI runner has none,
  so no run has seen a OneDrive folder. Result: ______

Record anything that differs, with the step and the Windows version, before
merging.

## Sources

- Microsoft Learn, *SystemParametersInfoW function* and *SystemParametersInfoA
  function*, *mouse_event function*, *SwapMouseButton function*,
  *SetDoubleClickTime function*, *GetDoubleClickTime function*, *About Mouse
  Input* and *FILTERKEYS structure*: the actions, the flags, the ranges and
  the defaults. Where the profile lives, the `HKCU\Control Panel` value names,
  the bit positions of ClickLock, Sonar and Vanish, the precision toggle's
  values and the default of several settings are not documented there.
- Microsoft Learn, *SystemParametersInfoW function*, *ANIMATIONINFO structure*,
  *ClearType antialiasing*, *Client-area animation* and *GetSysColor function*:
  the Visual effects actions, the three SET families, the master switch and its
  list of effects, the pairs, the ranges and the defaults of caret width and
  contrast. Which checkbox of Performance Options is which action, what the
  master does to the gated effects, the shipped defaults and the registry
  layout are not documented there.
- Microsoft Learn, *SetLocaleInfoW function*, *GetLocaleInfoEx function*,
  *GetUserDefaultLocaleName function*, *GetDateFormatEx function*,
  *GetTimeFormatEx function*, *Locale Information Constants*, the format
  pictures pages, *LOCALE_NOUSEROVERRIDE*, *Using Persistent Locale Data*,
  *WM_SETTINGCHANGE message* and *Launch Windows Settings*: the Region formats
  write and read calls, the `LCTYPE`s and what each one sets, the picture
  letters and limits, the broadcast and the Settings URI. Where the overrides
  are stored, the `short_time` limit, how to remove an override and what a
  regional format change does to them are not documented there.
- Microsoft Learn, *SystemParametersInfoW function*, *STICKYKEYS*,
  *FILTERKEYS*, *TOGGLEKEYS* and *MOUSEKEYS structures*, *Built-in
  accessibility features* and *Disabling Shortcut Keys in Games*: the actions,
  the flag bits and which are ignored on a SET, the ranges, the hot keys and
  the sizes. Where the values live, any default, the notification range and what
  the qualified bits do on current Windows are not documented there.
- Microsoft Learn, *SHGetKnownFolderPath*, *SHSetKnownFolderPath*, *KNOWN_FOLDER_FLAG*,
  *KNOWNFOLDERID*, *Known Folders*, *Working with Known Folders*, *GetDriveTypeW*,
  *GetVolumePathNameW*, *Naming Files, Paths, and Namespaces*, the Desktop policy CSP,
  the OneDrive Group Policy and Known Folder Move pages, and Microsoft's support
  article on changing a personal folder location: the calls and their flags, the
  GUIDs, the policies and the User Shell Folders value names. Whether the SET
  checks that its target exists, when Explorer and open programs see a change, the
  data of an enabled policy and the OneDrive environment variables are not
  documented there.
- Microsoft Learn, *Environment Variables*, *Changing Environment Variables*,
  *Win32_Environment class*, *WM_SETTINGCHANGE message*, *Registry value types*,
  *setx* and *Command-line string limitation*: where the variables live, the
  types, the broadcast, the limits and why `setx` is not used. The merge
  order, case-insensitive names and the broadcast flags are not documented
  there.
- Microsoft Learn, *Startup apps* and *Run and RunOnce registry keys*: the
  Run keys, the Startup folders and Task Manager's role. The `StartupApproved`
  switch is undocumented (flagged "Unofficial" in the app).
- Microsoft Learn, *Creating Shortcut Menu Handlers* and *Merged View of
  HKEY_CLASSES_ROOT*: verb keys, `MUIVerb`, `Icon`, `ProgrammaticAccessOnly`,
  and why HKCU entries override HKLM ones in `HKCR`. The `Blocked` key is
  undocumented.
- Microsoft Learn, *Reference for Windows 11 settings* and *Reference for
  Windows 11 and Windows 10 settings*: `TaskbarAl`, `ShowTaskViewButton`,
  `Start_IrisRecommendations`, `Start_Layout`, `ShowRecentList`,
  `ShowAllPinsList`, `Start_TrackDocs`, the File Explorer settings (compact
  view, check boxes, recent and frequent items, full path, hidden files,
  extensions).
- Microsoft Learn, *Manage connections from Windows operating system
  components to Microsoft services*: `Start_TrackProgs`.
- Long-standing Explorer values that Microsoft does not document one by one:
  `HideFileExt`, `Hidden`, `ShowSuperHidden`, `LaunchTo`, `FullPath`,
  `UseCompactMode`, `AutoCheckSelect`, `ShowRecent`, `ShowFrequent`,
  `SearchboxTaskbarMode`.
- Undocumented: the classic context menu CLSID (flagged "Unofficial" in the
  app).

## Needs verification on a real machine

These could not be checked without running WinTune on real Windows 10 and
Windows 11 installs:

- Every tweak's visible effect and its "Visible" column (new window, Explorer
  restart, instantly).
- `SearchboxTaskbarMode` = 1 shows the search icon on both Windows 10 and 11.
- `LaunchTo` = 2 opens Home (Windows 11) / Quick access (Windows 10).
- `classic_context_menu` on the latest Windows 11 builds.
- That `TaskbarAl` and `ShowTaskViewButton` are not blocked on 24H2 (the
  Widgets value `TaskbarDa` is, and was left out for that reason).

Considered and **not** added, because they could not be confirmed in
Microsoft documentation: seconds in the taskbar clock
(`ShowSecondsInSystemClock`), "End task" in the taskbar menu
(`TaskbarDeveloperSettings\TaskbarEndTask`), the per-user advertising ID and
tailored-experiences values, and the `ContentDeliveryManager` tips. Anything
under `Software\Policies` or HKLM is also out of scope for the tweak modules.

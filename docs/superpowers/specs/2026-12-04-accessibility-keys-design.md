# Accessibility keys module: design

Date: 2026-12-04. Status: design approved by delegation. The owner delegated
every choice to the controller, whose decisions (`ak-decisions.md`) are
binding and are restated here without change. Every call this spec makes
that the decisions do not cover is marked **(spec call)**, with what it
costs if it is wrong. The ten builder-check rulings are controller calls,
listed in 9.1 and marked **(ruling Rn)** where they apply. A decision that
disagrees with a DOCUMENTED fact is kept and carries a **Conflict:** note. Evidence:
`recon-accessibility-keys.md`, each claim tagged DOCUMENTED / OBSERVED /
FOLKLORE, summarised in section 3, plus the Learn pages fetched for this
spec and two read-only observations made for it on this machine (3.8).
Learn pages are named by their path under
`https://learn.microsoft.com/en-us/windows/win32/`. French name: "Touches
d'accessibilité".

## 1. Intent

Windows has four keyboard accessibility features: Sticky Keys, Filter Keys,
Toggle Keys and Mouse Keys. Each has a keyboard shortcut that turns it on
or off, and the shortcuts are on for most users. The Sticky Keys prompt
after pressing Shift five times, and the Filter Keys prompt after holding
right Shift eight seconds, are the most-asked keyboard annoyance on
Windows: they interrupt games and typing. Settings > Accessibility >
Keyboard changes them, but records nothing and undoes nothing.

The module shows the feature switches, their shortcuts, a few documented
options per feature, Mouse Keys speed, and two related settings (keyboard
access-key underlines and how long notifications stay), applied live and
undoable from the row and from History.

Why this module next: Windows documents a per-user `SystemParametersInfoW`
GET and SET for all four features (DOCUMENTED, SPI page and the four
structure pages), so the module fits the pattern of Mouse & keyboard and
Visual effects: documented API, readback after every write, semantic
snapshots in the module's own store, a read-only `.reg` as the last-resort
net, and nothing written from a process that runs as another account. It
also completes Mouse & keyboard, which today only reads Filter Keys to show
a note.

## 2. Goals, non-goals, anti-goals

Goals:
- Show and change the 18 settings of 5.1 in five sections (Sticky Keys,
  Filter Keys, Toggle Keys, Mouse Keys, Keyboard and notifications),
  applied live with `SPIF_UPDATEINIFILE | SPIF_SENDCHANGE`, each write
  checked by a readback.
- Turn each feature and its shortcut on or off; a few documented options
  per feature; Mouse Keys speed and acceleration.
- One preset, "Turn off all shortcuts", that only fills pending choices
  (5.8).
- Snapshot every value on first touch; undo from its row ("Restore
  original") and from History; a Home tile.
- The same safety order as Visual effects (5.6), with one confirmation for
  turning Filter Keys on (5.7).

Non-goals:
- Filter Keys timings (`iWaitMSec`, `iDelayMSec`, `iRepeatMSec`,
  `iBounceMSec`): kept exactly as they are. The read-modify-write of 5.3
  writes them back as read.
- High contrast, SoundSentry, AccessTimeout, ShowSounds, Narrator and
  Magnifier.
- Caret width and focus border (Visual effects owns them); ClickLock and
  pointer Sonar (Mouse & keyboard owns them).
- The `*_CONFIRMHOTKEY` and `*_INDICATOR` bits: Learn qualifies them
  "Windows 95/98, Windows 2000" (or "not implemented" for `TKF_INDICATOR`),
  so what they do on current Windows is FOLKLORE. Preserved, not shown.
- The `*_HOTKEYSOUND` bits (siren when the shortcut toggles a feature):
  DOCUMENTED, but not among the decided 18 rows. Preserved, not shown.
- `iCtrlSpeed` (the Ctrl multiplier of Mouse Keys): no documented range.
  Preserved, not shown.

Anti-goals:
- Writing `HKCU\Control Panel\Accessibility` (or any key) directly. The
  registry is read only, for the `.reg` net.
- Changing any bit or field the page does not show: state bits, latch and
  lock bits, `*_AVAILABLE`, timings, `iCtrlSpeed` and the reserved fields
  must round-trip untouched (5.3).
- Leaving the user with a keyboard that ignores keystrokes without warning
  (5.7).
- A test that calls a real SET.

## 3. What Windows does

### 3.1 The four structures

All four are read and written through `SystemParametersInfoW` with a
pointer to the structure in `pvParam` and `uiParam = sizeof(structure)`;
for a GET the caller sets `cbSize` and Windows fills the rest; for a SET
"you must specify all structure members" (DOCUMENTED, SPI page and each
structure page). All members are 32-bit (`UINT` / `DWORD`).

| Structure | GET | SET | Members | Size |
| --- | --- | --- | --- | --- |
| `STICKYKEYS` | `SPI_GETSTICKYKEYS` 0x003A | `SPI_SETSTICKYKEYS` 0x003B | `cbSize`, `dwFlags` | 8 |
| `FILTERKEYS` | `SPI_GETFILTERKEYS` 0x0032 | `SPI_SETFILTERKEYS` 0x0033 | `cbSize`, `dwFlags`, `iWaitMSec`, `iDelayMSec`, `iRepeatMSec`, `iBounceMSec` | 24 |
| `TOGGLEKEYS` | `SPI_GETTOGGLEKEYS` 0x0034 | `SPI_SETTOGGLEKEYS` 0x0035 | `cbSize`, `dwFlags` | 8 |
| `MOUSEKEYS` | `SPI_GETMOUSEKEYS` 0x0036 | `SPI_SETMOUSEKEYS` 0x0037 | `cbSize`, `dwFlags`, `iMaxSpeed`, `iTimeToMaxSpeed`, `iCtrlSpeed`, `dwReserved1`, `dwReserved2` | 28 |

Sizes: OBSERVED from the windows-sys 0.59 field lists (all `u32`,
`#[repr(C)]`); a test pins them (7.1).

The existing `sysparams::spi_get` passes `uiParam` 0, which these GETs do
not accept; hence the sized helpers of 5.11.

### 3.2 Flag bits

From the four structure pages (DOCUMENTED). "Qualified" means Learn
prefixes the meaning with "Windows 95/98, Windows 2000:" (or a near
variant), and says nothing about later versions.

`STICKYKEYS.dwFlags` (api/winuser/ns-winuser-stickykeys):

| Bit | Hex | Meaning | Learn qualifier |
| --- | --- | --- | --- |
| `SKF_STICKYKEYSON` | 0x00000001 | Sticky Keys is on | none |
| `SKF_AVAILABLE` | 0x00000002 | the feature is available | none |
| `SKF_HOTKEYACTIVE` | 0x00000004 | pressing Shift five times turns it on and off | none |
| `SKF_CONFIRMHOTKEY` | 0x00000008 | confirmation dialog when the hot key turns it on | 95/98, 2000 |
| `SKF_HOTKEYSOUND` | 0x00000010 | siren when the hot key toggles it | none |
| `SKF_INDICATOR` | 0x00000020 | visual indicator while on | 95/98, 2000 |
| `SKF_AUDIBLEFEEDBACK` | 0x00000040 | sound when a modifier is latched, locked or released | none |
| `SKF_TRISTATE` | 0x00000080 | pressing a modifier twice locks it until a third press | none |
| `SKF_TWOKEYSOFF` | 0x00000100 | releasing a modifier pressed with another key turns Sticky Keys off | none |
| `SKF_LSHIFTLOCKED` .. `SKF_RALTLOCKED` | 0x00010000 .. 0x00200000 | the six Shift, Ctrl, Alt keys locked | 98, 2000 |
| `SKF_LWINLOCKED`, `SKF_RWINLOCKED` | 0x00400000, 0x00800000 | Windows keys locked | 98, 2000 |
| `SKF_LSHIFTLATCHED` .. `SKF_RALTLATCHED` | 0x01000000 .. 0x20000000 | the six Shift, Ctrl, Alt keys latched | 98, 2000 |
| `SKF_LWINLATCHED`, `SKF_RWINLATCHED` | 0x40000000, 0x80000000 | Windows keys latched | 98, 2000 |

"If you call SystemParametersInfo with the SPI_SETSTICKYKEYS value, the
following flags are ignored": the twelve Shift, Ctrl and Alt latched and
locked bits (DOCUMENTED). The four Windows-key bits are not in that list.

`FILTERKEYS.dwFlags` (api/winuser/ns-winuser-filterkeys):
`FKF_FILTERKEYSON` 0x1, `FKF_AVAILABLE` 0x2, `FKF_HOTKEYACTIVE` 0x4 ("holding
down the RIGHT SHIFT key for eight seconds"), `FKF_CONFIRMHOTKEY` 0x8
(qualified), `FKF_HOTKEYSOUND` 0x10, `FKF_INDICATOR` 0x20 (qualified
"Windows 95, Windows 2000"), `FKF_CLICKON` 0x40 ("a click sound when a key
is pressed or accepted"). No bit is listed as ignored on SET.

`TOGGLEKEYS.dwFlags` (api/winuser/ns-winuser-togglekeys):
`TKF_TOGGLEKEYSON` 0x1, `TKF_AVAILABLE` 0x2, `TKF_HOTKEYACTIVE` 0x4
("holding down the NUM LOCK key for eight seconds"), `TKF_CONFIRMHOTKEY`
0x8 (qualified), `TKF_HOTKEYSOUND` 0x10, `TKF_INDICATOR` 0x20 ("This flag
is not implemented"). No bit is listed as ignored on SET.

`MOUSEKEYS.dwFlags` (api/winuser/ns-winuser-mousekeys):
`MKF_MOUSEKEYSON` 0x1, `MKF_AVAILABLE` 0x2, `MKF_HOTKEYACTIVE` 0x4 ("LEFT
ALT+LEFT SHIFT+NUM LOCK"), `MKF_CONFIRMHOTKEY` 0x8 (qualified),
`MKF_HOTKEYSOUND` 0x10, `MKF_INDICATOR` 0x20 (qualified), `MKF_MODIFIERS`
0x40 (qualified: Ctrl speeds up by `iCtrlSpeed`, Shift allows fine
positioning; without it Ctrl and Shift are ignored), `MKF_REPLACENUMBERS`
0x80 (qualified: the keypad moves the pointer when Num Lock is on; without
it, when Num Lock is off), and the state bits `MKF_LEFTBUTTONDOWN`
0x01000000, `MKF_RIGHTBUTTONDOWN` 0x02000000, `MKF_LEFTBUTTONSEL`
0x10000000, `MKF_RIGHTBUTTONSEL` 0x20000000, `MKF_MOUSEMODE` 0x80000000
(all qualified). These five "are ignored" on `SPI_SETMOUSEKEYS`
(DOCUMENTED).

### 3.3 The fields

- `FILTERKEYS` timings: milliseconds; maximum 20,000 each. BounceKeys on
  (`iBounceMSec` non-zero) requires the other three to be zero; BounceKeys
  off requires all three non-zero (DOCUMENTED). What a SET does with an
  illegal combination is not documented. WinTune writes the timings back
  as read, so it never creates one.
- `MOUSEKEYS.iMaxSpeed`: "the maximum speed the mouse cursor attains when
  an arrow key is held down"; "Windows NT/2000: Valid values are from 10 to
  360"; no unit stated (DOCUMENTED).
- `MOUSEKEYS.iTimeToMaxSpeed`: milliseconds to reach maximum speed, "Valid
  values are from 1000 to 5000" (DOCUMENTED, no qualifier).
- `MOUSEKEYS.iCtrlSpeed`: a multiplier, "ignored if MKF_MODIFIERS is not
  set"; no range (DOCUMENTED). `dwReserved1`, `dwReserved2`: "must be set
  to zero" (DOCUMENTED).

### 3.4 The two plain values

- `SPI_GETKEYBOARDCUES` 0x100A: `pvParam` points to a `BOOL`, TRUE when
  menu access keys are always underlined, FALSE when only when the menu is
  opened from the keyboard. `SPI_SETKEYBOARDCUES` 0x100B: the BOOL is
  `pvParam` itself (DOCUMENTED, SPI page, Input parameters table). The same
  codes are listed as `SPI_GET/SETMENUUNDERLINES` in the UI effects table,
  whose `SPI_SETUIEFFECTS` "disable[s] all UI effects" (DOCUMENTED). Visual
  effects owns `ui_effects`; whether the master off holds keyboard cues
  off is FOLKLORE (5.5 step 6).
- `SPI_GETMESSAGEDURATION` 0x2016: "Retrieves the time that notification
  pop-ups should be displayed, in seconds"; `pvParam` points to a `ULONG`.
  `SPI_SETMESSAGEDURATION` 0x2017: "The pvParam parameter specifies the
  message duration" (DOCUMENTED, SPI page, Accessibility parameters
  table). **The unit is seconds. Learn documents no range and no
  default.**

### 3.5 Shortcuts, per Learn

- winauto/built-in-accessibility-features lists the hot keys: Filter Keys
  "Hold down the RIGHT SHIFT key for eight seconds"; holding it 12 seconds
  turns Filter Keys on with "the most conservative values" for
  `iBounceMSec`, 16 seconds for `iWaitMSec`; Mouse Keys "LEFT ALT + LEFT
  SHIFT + NUM LOCK"; Sticky Keys "Press the SHIFT key 5 times"; Toggle Keys
  "Hold down the NUM LOCK key for 5 seconds" (DOCUMENTED).
- **Learn is inconsistent on Toggle Keys:** the `TOGGLEKEYS` page says
  eight seconds, the built-in features page five. See the Conflict of 5.1.
- dxtecharts/disabling-shortcut-keys-in-games: when the Sticky Keys
  shortcut is triggered, "Windows (by default) presents a warning in a
  dialog box"; a shortcut turned off by `SystemParametersInfo` "remains
  turned off even after the application has exited"; it advises games to
  turn a shortcut off "only when that feature is not enabled". Its sample
  clears `*_HOTKEYACTIVE` together with `*_CONFIRMHOTKEY` and passes
  `fWinIni` 0 (DOCUMENTED). **Note (not a conflict):** that advice is for
  games changing settings behind the user's back; WinTune changes them on
  the user's request, and the preset follows the decision (5.8). The
  `filter_shortcut` note of 5.7 covers the case the advice protects.

### 3.6 Persistence, broadcast, account

- `SPIF_UPDATEINIFILE` "Writes the new system-wide parameter setting to the
  user profile"; `SPIF_SENDCHANGE` broadcasts `WM_SETTINGCHANGE` after it
  (DOCUMENTED, SPI page). WinTune passes both on every SET (decision), as
  the two SPI modules do.
- Which registry values hold the data is not on Learn (FOLKLORE). OBSERVED
  here, read only: `HKCU\Control Panel\Accessibility` has the value
  `MessageDuration` 5 and the subkeys `StickyKeys` (`Flags` 510),
  `Keyboard Response` (`Flags` 126, `DelayBeforeAcceptance` 1000,
  `AutoRepeatDelay` 1000, `AutoRepeatRate` 500, `BounceTime` 0, plus
  `Last …` values), `ToggleKeys` (`Flags` 62), `MouseKeys` (`Flags` 62,
  `MaximumSpeed` 80, `TimeToMaximumSpeed` 3000), and others (`TimeOut`,
  `HighContrast`, `SoundSentry`, `ShowSounds`, `Keyboard Preference`, …).
  Keyboard cues live in `HKCU\Control Panel\Desktop\UserPreferencesMask`
  (FOLKLORE mapping).
- The calls are per user; an elevated WinTune running as another account
  would write that account (FOLKLORE, as in the other SPI modules). The
  shared account check guards it (5.5 step 1).

### 3.7 Defaults

Learn states no default for any of the 18 rows: not on the four structure
pages, the SPI page, the built-in features page or the games page. The
games page says Windows shows a warning "by default" when the shortcut is
triggered, which is about the prompt, not a value. So no row has a
"Windows default" menu item (5.8). The OBSERVED values of 3.8 look like
those of a fresh account (FOLKLORE) and stay in the reference doc as
observations only.

### 3.8 Checked for this spec

- Every SPI code and flag value of 5.1 and 5.2 was read on the Learn pages
  named in 3.1 to 3.5 and matches windows-sys 0.59 (OBSERVED,
  `UI/Accessibility/mod.rs` lines 687 to 711 for `SKF_*` and 1494 to 1604
  for the four structs; `UI/WindowsAndMessaging/mod.rs` lines 871 to 877
  `FKF_*`, 1399 to 1411 `MKF_*`, 2247 to 2252 `TKF_*`, 1940 to 2145
  `SPI_*`, 1912 and 1914 `SPIF_*`). `SKF_*` and the four structs need the
  windows-sys feature `Win32_UI_Accessibility` (its `Cargo.toml` line 264,
  depends on `Win32_UI`); `FKF_*`, `MKF_*`, `TKF_*` and every `SPI_*` are in
  `Win32_UI_WindowsAndMessaging`, already enabled.
- A read-only GET of each structure and value on this machine (OBSERVED,
  `uiParam` = size, `fWinIni` 0): `STICKYKEYS` flags 0x000001FE;
  `FILTERKEYS` flags 0x0000007E, wait 1000, delay 1000, repeat 500, bounce
  0; `TOGGLEKEYS` flags 0x0000003E; `MOUSEKEYS` flags 0x1000003E, max speed
  80, time to max 3000, Ctrl speed 0, reserved 0 and 0; keyboard cues 0;
  message duration 5; UI effects 1. Two consequences: a GET returns state
  bits (here `MKF_LEFTBUTTONSEL`), so the readback must ignore them (5.4);
  and `iCtrlSpeed` can be 0 while `MKF_MODIFIERS` is off (checklist item
  11).

## 4. Approaches considered

- **A. Semantic per-row snapshots, read-modify-write per structure
  (chosen, decision).** Each row is one bit or one field; its snapshot and
  pending value are an `AkValue` (`Flag(bool)` or `Number(u32)`), like Mouse
  & keyboard's semantic values. Apply groups the touched rows by structure:
  GET the whole structure, change only the touched bits and fields, SET the
  whole structure, GET it again and check both the touched rows and every
  other bit and field (5.4). Restoring a row is the same read-modify-write
  with the stored original. Cost if wrong: if Windows changes another bit
  as a side effect, the user sees `OtherBitsChanged` and that bit has no
  snapshot; the readback makes it visible, nothing is hidden.
- **B. Snapshot whole structures.** Store the raw `dwFlags` and fields per
  structure and restore them as a block. Rejected (decision): a restore of
  one row would also undo the changes made since to every other row of the
  same structure, by WinTune, by Settings or by a hot key (for example a
  Sticky Keys shortcut turned back on in Settings would be turned off again
  by restoring `sticky_sound`). It would also write back state bits from
  the past.
- **C. Write `HKCU\Control Panel\Accessibility` directly.** Rejected
  (anti-goal): the layout is undocumented (3.6), the running system would
  not see the change until sign-in, and the decimal `Flags` strings would
  have to be rewritten whole.
- **D. Local `#[repr(C)]` structures instead of the windows-sys feature
  (spec call, recorded for completeness).** The recon recommended it, as
  Mouse & keyboard did for its read-only `FilterKeys`. Rejected by the
  decision: the windows-sys feature gives the official layouts and `SKF_*`
  constants at no crate cost. Cost: a larger windows-sys compile.

## 5. Design

### 5.1 Settings

Ids are stable keys (store, History, drift test). Rows are in catalog
order. "Hex" is the bit in `dwFlags`, or "field" for a numeric member.
Every flag row is a toggle unless stated. "Windows default": Learn
documents none (3.7), so no row has the menu item.

| Id | Section | Struct or value | Bit or field | Hex | GET / SET | Control | Range | Windows default | Evidence (Learn) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `sticky_keys` | Sticky Keys | `STICKYKEYS` | `SKF_STICKYKEYSON` | 0x00000001 | 0x003A / 0x003B | toggle | on / off | none on Learn: no menu item | DOC api/winuser/ns-winuser-stickykeys |
| `sticky_shortcut` | Sticky Keys | `STICKYKEYS` | `SKF_HOTKEYACTIVE` | 0x00000004 | 0x003A / 0x003B | toggle, "Press Shift five times" | on / off | none on Learn: no menu item | DOC ns-winuser-stickykeys |
| `sticky_lock` | Sticky Keys | `STICKYKEYS` | `SKF_TRISTATE` | 0x00000080 | 0x003A / 0x003B | toggle, "Lock a modifier key when pressed twice" | on / off | none on Learn: no menu item | DOC ns-winuser-stickykeys |
| `sticky_two_keys_off` | Sticky Keys | `STICKYKEYS` | `SKF_TWOKEYSOFF` | 0x00000100 | 0x003A / 0x003B | toggle | on / off | none on Learn: no menu item | DOC ns-winuser-stickykeys |
| `sticky_sound` | Sticky Keys | `STICKYKEYS` | `SKF_AUDIBLEFEEDBACK` | 0x00000040 | 0x003A / 0x003B | toggle | on / off | none on Learn: no menu item | DOC ns-winuser-stickykeys |
| `filter_keys` | Filter Keys | `FILTERKEYS` | `FKF_FILTERKEYSON` | 0x00000001 | 0x0032 / 0x0033 | toggle; turning on asks (5.7) | on / off | none on Learn: no menu item | DOC ns-winuser-filterkeys |
| `filter_shortcut` | Filter Keys | `FILTERKEYS` | `FKF_HOTKEYACTIVE` | 0x00000004 | 0x0032 / 0x0033 | toggle, "Hold right Shift for 8 seconds" | on / off | none on Learn: no menu item | DOC ns-winuser-filterkeys |
| `filter_beep` | Filter Keys | `FILTERKEYS` | `FKF_CLICKON` | 0x00000040 | 0x0032 / 0x0033 | toggle | on / off | none on Learn: no menu item | DOC ns-winuser-filterkeys |
| `toggle_keys` | Toggle Keys | `TOGGLEKEYS` | `TKF_TOGGLEKEYSON` | 0x00000001 | 0x0034 / 0x0035 | toggle | on / off | none on Learn: no menu item | DOC ns-winuser-togglekeys |
| `toggle_shortcut` | Toggle Keys | `TOGGLEKEYS` | `TKF_HOTKEYACTIVE` | 0x00000004 | 0x0034 / 0x0035 | toggle, "Hold Num Lock for 5 seconds" (see Conflict) | on / off | none on Learn: no menu item | DOC ns-winuser-togglekeys; winauto/built-in-accessibility-features |
| `mouse_keys` | Mouse Keys | `MOUSEKEYS` | `MKF_MOUSEKEYSON` | 0x00000001 | 0x0036 / 0x0037 | toggle | on / off | none on Learn: no menu item | DOC ns-winuser-mousekeys |
| `mouse_shortcut` | Mouse Keys | `MOUSEKEYS` | `MKF_HOTKEYACTIVE` | 0x00000004 | 0x0036 / 0x0037 | toggle, "Left Alt + left Shift + Num Lock" | on / off | none on Learn: no menu item | DOC ns-winuser-mousekeys |
| `mouse_speed` | Mouse Keys | `MOUSEKEYS` | `iMaxSpeed` | field | 0x0036 / 0x0037 | slider | 10..=360, step 10 | none on Learn: no menu item | DOC ns-winuser-mousekeys (range qualified "Windows NT/2000") |
| `mouse_acceleration` | Mouse Keys | `MOUSEKEYS` | `iTimeToMaxSpeed` | field | 0x0036 / 0x0037 | slider, seconds | 1000..=5000 ms, step 100 | none on Learn: no menu item | DOC ns-winuser-mousekeys |
| `mouse_modifiers` | Mouse Keys | `MOUSEKEYS` | `MKF_MODIFIERS` | 0x00000040 | 0x0036 / 0x0037 | toggle, "Ctrl to speed up, Shift to slow down" | on / off | none on Learn: no menu item | DOC ns-winuser-mousekeys (qualified, see Conflict) |
| `mouse_numlock` | Mouse Keys | `MOUSEKEYS` | `MKF_REPLACENUMBERS` | 0x00000080 | 0x0036 / 0x0037 | segmented: Num Lock on (bit set) / Num Lock off (bit clear) | on / off | none on Learn: no menu item | DOC ns-winuser-mousekeys (qualified, see Conflict) |
| `keyboard_cues` | Keyboard and notifications | `BOOL` | value | — | 0x100A / 0x100B | toggle, "Underline access keys" | on / off | none on Learn: no menu item | DOC api/winuser/nf-winuser-systemparametersinfow (Input parameters) |
| `notification_time` | Keyboard and notifications | `ULONG` seconds | value | — | 0x2016 / 0x2017 | dropdown | 5, 7, 15, 30, 60, 300 s (see Conflict) | none on Learn: no menu item | DOC nf-winuser-systemparametersinfow (Accessibility parameters) |

The hex values are the windows-sys 0.59 constants (3.8). A catalog test
pins each bit and each action against its windows-sys constant (7.1).

**Shortcut labels.** The quoted texts are the decided descriptions; the
builder writes the final English and French wording within them. The
Sticky Keys, Filter Keys and Mouse Keys texts match Learn.

**Conflict (`toggle_shortcut`):** the decision describes the shortcut as
"hold Num Lock 5 seconds". The `TOGGLEKEYS` page says "holding down the
NUM LOCK key for eight seconds" (DOCUMENTED). Learn's built-in features
page says "for 5 seconds" (DOCUMENTED). The decision stands, since one
Learn page supports it; the reference doc names both pages, and checklist
item 9 times it on a real PC.

**Conflict (`mouse_modifiers`, `mouse_numlock`):** the decisions ship
only DOCUMENTED values and treat the "Windows 95/98, Windows 2000"
qualifier on the `CONFIRMHOTKEY` and `INDICATOR` bits as making them
FOLKLORE on current Windows. Learn puts the same qualifier on
`MKF_MODIFIERS` and `MKF_REPLACENUMBERS`. The decision stands: both rows
ship, tagged "DOCUMENTED, qualified 95/98/2000" in the reference doc, and
checklist item 10 checks that each changes Mouse Keys behaviour on current
Windows. (`iMaxSpeed`'s range is qualified "Windows NT/2000" in the same
way; it is the only range Learn gives, so it is used.)

**Conflict (`notification_time`):** the decision says to validate
"notification time 1..=..., per Learn". Learn documents the unit (seconds)
and no range (3.4). The decision's lower bound 1 is kept; the upper bound
and the list come from the decided dropdown entries, "the Settings app
choices", which are FOLKLORE (5.2, 5.4). Checklist item 8 compares them
with Settings.

**`AkValue` per row.** Flag rows: `Flag(true)` when the bit is set (for
`mouse_numlock`, set = "Num Lock on"); `keyboard_cues`: `Flag`.
`mouse_speed`, `mouse_acceleration`, `notification_time`: `Number`.

### 5.2 Controls

- **Toggles** for every flag row; `mouse_numlock` is a `kit::segmented`
  with "Num Lock on" / "Num Lock off" and the description "The keypad
  moves the pointer when Num Lock is …".
- **`mouse_speed`:** `kit::slider` 10..=360, step 10 **(spec call: the
  OBSERVED 80 is on a step; cost: values between steps can be kept or
  restored but not chosen)**; the label shows the raw number, no unit
  (Learn gives none).
- **`mouse_acceleration`:** `kit::slider` 1000..=5000, step 100, labelled
  in seconds with one decimal ("3.0 s") **(spec call; cost: cosmetic)**,
  the decimal separator per UI language: "3.0 s" in English, "3,0 s" in
  French **(ruling R9)**.
- A live slider value off a step or outside the range is shown as it is in
  the label until the slider is moved (the slider clamps its display only),
  as Visual effects **(spec call)**.
- **`notification_time`:** `kit::dropdown` with 5 seconds, 7 seconds, 15
  seconds, 30 seconds, 1 minute, 5 minutes (decision). A live value that is
  not one of them is the first entry, "Current: N s", and is kept unless the
  user picks another (decision).
- **No gating (decision, confirmed):** an option row under a feature that is
  off stays enabled. Learn describes every flag independently of the
  feature's on bit, and Learn's own games sample clears `*_HOTKEYACTIVE`
  only while the feature is off (3.5), so options are settable while the
  feature is off. The only documented dependency is `iCtrlSpeed` on
  `MKF_MODIFIERS`, and `iCtrlSpeed` is not a row.
- **No gating on `*_AVAILABLE` (ruling R10):** a feature whose
  `*_AVAILABLE` bit reads clear keeps its rows enabled; turning it on
  then comes back as a `Mismatch` in the report, which is the signal.

### 5.3 Writing a structure (read-modify-write)

For each structure with at least one touched row (decision):
1. GET the whole structure with `cbSize` and `uiParam` = its size.
2. Change only the touched rows' bits or fields to the wanted values.
   Every other bit and field keeps the value just read, including the
   ignored state bits **(spec call: written back as read, not masked to
   0, because the anti-goal asks for an untouched round trip; cost if
   wrong: if Windows honoured a Windows-key latch bit on SET and the key
   was released between the GET and the SET, that key stays latched until
   the next key press)**.
3. SET the whole structure (`SPIF_UPDATEINIFILE | SPIF_SENDCHANGE`).
4. GET it again and check it (5.4).

`keyboard_cues` and `notification_time` are single values: SET through the
existing `SetCall::PvValue { action, pv }` (`pv` = 0 or 1, or the seconds),
GET through the existing `spi_get` into a `u32`, compare.

Pure functions on a module-local value of each structure (no `cbSize`),
used by the engine, the restore and the tests **(spec call: names and
shape left to the builder)**:
- `row_value(block, id) -> AkValue`;
- `with_row(block, id, AkValue) -> block` (one bit or field changed);
- `other_changes(written, read, touched) -> Option<Diff>` (5.4).

### 5.4 Readback: what is compared, preserved and ignored

After the SET's GET (decision):
- Each touched row: its value in the readback must equal the wanted value,
  else `Mismatch { wanted, read }` for that row.
- Every other bit and field: compared with the structure as written in
  5.3 step 2. A difference is the failure `OtherBitsChanged` ("Windows
  changed other options"), naming the structure; it is reported and
  nothing more is written to that structure (decision).

**Bits and fields ignored on readback** (the decision's list, with the
hex):

| Structure | Ignored | Mask |
| --- | --- | --- |
| `STICKYKEYS` | the twelve Shift, Ctrl, Alt latched and locked bits (0x3F000000, 0x003F0000; DOCUMENTED as ignored on SET), the four Windows-key latched and locked bits (0xC0000000, 0x00C00000; see Conflict), `SKF_AVAILABLE` 0x00000002 | 0xFFFF0002 |
| `FILTERKEYS` | `FKF_AVAILABLE` 0x00000002 | 0x00000002 |
| `TOGGLEKEYS` | `TKF_AVAILABLE` 0x00000002 | 0x00000002 |
| `MOUSEKEYS` | `MKF_LEFTBUTTONDOWN`, `MKF_RIGHTBUTTONDOWN`, `MKF_LEFTBUTTONSEL`, `MKF_RIGHTBUTTONSEL`, `MKF_MOUSEMODE` (DOCUMENTED as ignored on SET), `MKF_AVAILABLE` 0x00000002 | 0xB3000002 |

`cbSize` is not compared **(spec call: WinTune sets it; cost: none)**.

**Bits and fields preserved and compared** (written back as read, and a
change is `OtherBitsChanged`): every bit not owned by a touched row and
not in the mask above, and every numeric field not owned by a touched row.
In full, beyond the rows' own bits and fields:
- `STICKYKEYS`: `SKF_CONFIRMHOTKEY` 0x8, `SKF_HOTKEYSOUND` 0x10,
  `SKF_INDICATOR` 0x20, and the undefined bits 0x0000FE00 **(spec call:
  undefined bits are compared too, so a bit a future Windows adds is
  checked like the others; cost: a future side effect is reported as
  `OtherBitsChanged` rather than passed over)**.
- `FILTERKEYS`: `FKF_CONFIRMHOTKEY` 0x8, `FKF_HOTKEYSOUND` 0x10,
  `FKF_INDICATOR` 0x20, the undefined bits 0xFFFFFF80, and `iWaitMSec`,
  `iDelayMSec`, `iRepeatMSec`, `iBounceMSec`.
- `TOGGLEKEYS`: `TKF_CONFIRMHOTKEY` 0x8, `TKF_HOTKEYSOUND` 0x10,
  `TKF_INDICATOR` 0x20, the undefined bits 0xFFFFFFC0 and the untouched
  row bits 0x1 / 0x4.
- `MOUSEKEYS`: `MKF_CONFIRMHOTKEY` 0x8, `MKF_HOTKEYSOUND` 0x10,
  `MKF_INDICATOR` 0x20, the undefined bits 0x4CFFFF00, and `iCtrlSpeed`,
  `dwReserved1`, `dwReserved2`.
- In each structure, the bits and fields of rows that exist but are not
  touched by this job.

**Conflict (Windows-key bits):** the decision lists "the Win-key
latch/lock bits" among "the documented state bits Windows ignores on SET".
Learn documents them as state bits but leaves them out of the
`SPI_SETSTICKYKEYS` ignore list (3.2). The decision stands: they are
ignored on readback, since they change with key presses and a comparison
would report noise. Checklist item 12 records them before and after.

**Untouched rows that changed (spec call).** When `OtherBitsChanged`
includes the bit or field of a row that was not touched, the report names
that row with its before and after values. It has no snapshot (snapshots
are taken only before writing, 5.5 step 4) and none is taken afterwards.
Cost: such a row cannot be restored from History; the user sets it back
from its row.

**Touched rows in a structure with `OtherBitsChanged` (spec call):** each
touched row is still judged on its own value (written, `Mismatch`), and its
snapshot follows 5.5 step 7. Cost: none.

**Keyboard cues held by UI effects (spec call).** When the
`keyboard_cues` readback differs, WinTune reads `SPI_GETUIEFFECTS`
(0x103E); when that reads FALSE the failure is `HeldByUiEffects` ("Windows
may keep this off while UI effects is off on the Visual effects page")
instead of `Mismatch`, and the snapshot is kept. When that
`SPI_GETUIEFFECTS` GET itself fails, WinTune cannot tell held from
mismatch: the failure is `Unverified` and the snapshot is kept, as Visual
effects' `held_or_mismatch` does **(ruling R2)**. Cost: one extra GET on a
failure path; checklist item 7.

**Keyboard cues snapshot while UI effects is off (ruling R1).** The
`keyboard_cues` snapshot is taken from the step-3 read like every other
row, with no special case, even when UI effects is live off and the GET
might read a masked off (the case Visual effects' ruling T3-C1 guards).
Cost if wrong: a cosmetic preference restored to off instead of on;
checklist item 7 detects it, and a follow-up would add the Visual
effects-style guard.

### 5.5 Apply (engine order)

On the job worker thread (decisions; mirrors Visual effects, without master
or companions):
1. **Account check:** `sysparams::session_account_check`, mapped to the
   module's account problem (wrong account, account unknown). Refuses with
   nothing written.
2. **Validate** every pending value (5.6). Any problem refuses.
3. **Read** each touched structure or value with its GET; any failure is
   `Unreadable { block, code }` and refuses.
4. **Snapshot on first touch:** `record_first(user, id, now, live
   AkValue)` from the step-3 read; an existing snapshot is kept as it is.
   `keyboard_cues` included, whatever UI effects reads **(ruling R1)**.
5. **Save** `accessibility-keys-backups.json` (failure: `NotSaved`,
   in-memory store restored, nothing written), then the `.reg`:
   `sysparams::export_values(reg_source, &[r"Control Panel\Accessibility",
   r"Control Panel\Accessibility\StickyKeys", r"Control
   Panel\Accessibility\Keyboard Response", r"Control
   Panel\Accessibility\ToggleKeys", r"Control Panel\Accessibility\MouseKeys",
   r"Control Panel\Desktop"], reg_dir, "accessibility-keys")` **(spec call:
   one call with all six keys; `export_values` skips a missing key and
   exports only each key's own values; cost: none)**. A failed `.reg` rolls
   the store back and saves it again, as in Visual effects; nothing is
   written.
6. **Write** per structure or value, in catalog order (`STICKYKEYS`,
   `FILTERKEYS`, `TOGGLEKEYS`, `MOUSEKEYS`, keyboard cues, notification
   time) **(spec call: no dependency is documented; cost: none)**, by the
   read-modify-write of 5.3: a fresh GET right before the SET **(spec call:
   the step-3 read is older than the store save and `.reg`, and a hot key
   may have changed the structure since; a failed fresh GET is the failure
   `Unreadable` for that structure's rows, nothing written to it, the next
   structure still tried; cost: none)**, the SET, the readback of 5.4.
   Failures: `SetFailed` (SET returned FALSE, with `GetLastError`),
   `Unverified` (readback GET failed), `Mismatch`, `OtherBitsChanged`,
   `HeldByUiEffects`. Keep going with the next structure (decision).
   Progress callback per structure, titled by its section.
7. **Forget** each snapshot whose readback value equals its original, and
   save the store if it changed (failure: `StoreNotSaved`). A refused SET
   or a failed fresh GET has no readback: its after value is the step-3
   live value, so a first-touch snapshot taken by this Apply is forgotten,
   as Visual effects and Region formats do **(spec call, as ruling R6 of
   Region formats)**. An `Unverified` or `HeldByUiEffects` row keeps its
   snapshot.

`SPIF_UPDATEINIFILE | SPIF_SENDCHANGE` on every SET (decision); no separate
broadcast.

The report (`AkReport { report: OperationReport, issues: Vec<AkIssue> }`)
lists every success and failure; `report.errors[i]` is the English text of
`issues[i]` for History. Pending choices: cleared after a clean Apply,
kept after a refused or partial one; each scan drops those the live value
already matches.

Problems (refused before any SET): `Invalid { id, rule }`,
`UnknownSetting`, `Unreadable { block, code }`, `WrongAccount { process,
session }`, `AccountUnknown`, `NotSaved`, `NoOriginal`. Failures (after
writing started): `SetFailed`, `Unreadable` (step 6), `Unverified`,
`Mismatch`, `OtherBitsChanged { block, bits, fields }`, `HeldByUiEffects`,
`StoreNotSaved` **(spec call: the enum names; the builder may rename)**.

After an Accessibility keys job, `mk_scan_needed` is set, so the Mouse &
keyboard note on Filter Keys follows **(spec call; cost: one extra scan)**.

### 5.6 Validation

Pure functions, run on the page (Apply disabled with a reason while a
pending value fails) and again in the engine (step 2):
- The `AkValue` variant matches the row (`Flag` for flag rows and
  `keyboard_cues`, `Number` for the three number rows), else `Invalid {
  id, rule: WrongShape }` **(spec call)**.
- `mouse_speed` 10..=360, `mouse_acceleration` 1000..=5000 (decision,
  DOCUMENTED).
- `notification_time`: at least 1 (decision) and one of 5, 7, 15, 30, 60,
  300 **(spec call: the control can only produce these; together the
  effective range is 5..=300; cost: none)**. See the Conflict of 5.1.
- Flags always pass.

A live value outside a range is shown and kept; it is never validated
unless the user changes it. Restore writes the stored original with the
shape check only, not the range, as Visual effects **(spec call: Windows
had that value; cost: if Windows refuses it, the restore reports
`SetFailed` and keeps the snapshot)**.

### 5.7 The Filter Keys confirmation

- **When (decision):** at Apply, when `filter_keys` is pending on and live
  off. Turning any other feature on needs no confirmation (decision).
- **Text (decision, wording by the builder):** the keyboard may ignore
  brief or repeated keystrokes with the current timings; Filter Keys can be
  turned off on this page, or by holding right Shift for 8 seconds if that
  shortcut is on.
- **The timings in the text (spec call):** the dialog names the timings
  read by the last scan: with `iBounceMSec` 0, "Keys must be held {wait}
  s before they count; repeat starts after {delay} s, then every {repeat}
  s"; otherwise "A key pressed again within {bounce} s is ignored". Cost:
  two strings; the timings may be stale if a hot key changed them since the
  scan (the confirm is a warning, not a guarantee).
- **Zero timings (ruling R3):** with `iBounceMSec` 0, each of the three
  clauses (held `{wait}`, repeat starts after `{delay}`, then every
  `{repeat}`) whose value is 0 is left out, so the text never reads "held
  0 s"; when all three are 0, only the generic line "The keyboard may
  ignore brief or repeated keystrokes" is shown. The clauses are separate
  strings joined by the page. With `iBounceMSec` non-zero, the bounce
  clause is shown as above.
- **The shortcut line (spec call):** with `filter_shortcut` pending, else
  live, off, the line reads "The right Shift shortcut is off, so turn
  Filter Keys off here or in Settings" instead. Cost: one string.
- **Buttons:** "Turn on Filter Keys" and Cancel. Cancel writes nothing and
  keeps the pending choices **(spec call)**.
- **Restore (spec call):** a restore whose stored `filter_keys` original
  is on while the live value is off adds the same warning to the restore
  confirmation. Cost: one line.
- **`filter_shortcut` while Filter Keys is on (spec call):** when
  `filter_keys` is on (pending, else live) and `filter_shortcut` is pending
  off, that row shows the note "Filter Keys is on: without this shortcut,
  turn it off from this page or Settings" (`show_with_note`), no dialog.
  This covers Learn's advice of 3.5. Cost: one string.

### 5.8 Windows default and the preset

- **"Windows default":** Learn documents no default for any row (3.7), so
  no row has the item (decision: only documented defaults). The row's `…`
  menu then holds only "Restore original", and the `…` button is shown
  only when a snapshot exists **(spec call: no empty menu; cost:
  cosmetic)**.
- **"Turn off all shortcuts" (decision):** a header button that sets
  `sticky_shortcut`, `filter_shortcut`, `toggle_shortcut`,
  `mouse_shortcut` pending off; nothing is written until Apply. Its hover
  text says the features themselves stay as they are (decision). Rows
  already off get no pending value; locked rows (failed scan GET) are
  skipped **(spec call, as Region formats; cost: none)**. "Already off"
  means the shown value (pending, else live): for each shortcut row shown
  on and not locked, the wanted value becomes off, and when off equals
  the live value the pending entry is removed, so a pending "on" over a
  live off is cleared **(ruling R5)**. The preset does
  not touch `*_CONFIRMHOTKEY` (preserved), unlike Learn's games sample
  (3.5): with the hot key off the prompt cannot appear.

### 5.9 Restore

From a row or History, after a confirmation (as every module): account
check; `NoOriginal` / `UnknownSetting` / `Invalid { rule: WrongShape }` per
id, each reported while the other ids are still restored **(spec call, as
Region formats rulings R5, R7)**; the ids grouped by structure and each
structure written by the read-modify-write of 5.3 with the stored
originals (decision: "restore of one row = the same read-modify-write with
the stored original"), checked by the readback of 5.4; forget each snapshot
on a match; save the store if it changed. Catalog order. No `.reg` for a
restore. Restored ids lose their pending choices. The Filter Keys warning
of 5.7 is added to the confirmation when it applies.

### 5.10 Scan

A background job like the other scans: at startup, on page open and after
each job, never while a job runs. It returns `AkScan { blocks, account }`:
one GET of each of the four structures and the two values, and the account
check. A failed GET locks every row of that structure or value (control
disabled, error on hover), and the scan drops the pending choices of the
rows it locks, as Region formats does **(ruling R6)**. The scan keeps the whole structures, which the
Filter Keys confirmation reads (5.7). No `WM_SETTINGCHANGE` listener
**(spec call, as Visual effects; cost: a change made by a hot key or in
Settings while WinTune is open shows at the next scan)**.

### 5.11 Store and shared code

- **Store (decision):** `SnapshotStore<AkValue>` in
  `accessibility-keys-backups.json` under `app_data_dir()`, with `AkValue {
  Flag(bool), Number(u32) }`. The Mouse & keyboard and Visual effects stores
  are untouched; their byte-pin tests stay green. Serialised with the same
  serde form as `SettingValue` (`tag = "kind", content = "data"`) **(spec
  call: one JSON style across the SPI stores; cost: none)**. A pinned
  example: `{"users":{"U":{"sticky_shortcut":{"timestamp":"…","value":{"kind":"Flag","data":true}}}}}`.
  An unreadable store blocks Apply and Restore (toast `tweaks.blocked`). A
  key this version does not know is listed with its raw id and its restore
  fails `UnknownSetting`.
- **Sized SPI helpers (decision: additive).** In `sysparams::spi`:
  - `spi_get_sized<T: SpiStruct>(action, &mut T)`: sets `cbSize`, calls
    `SystemParametersInfoW(action, size_of::<T>(), ptr, 0)`.
  - `spi_set_sized<T: SpiStruct>(action, &mut T)`: sets `cbSize`, calls it
    with `uiParam` = size and the same flags as `spi_set`, through a private
    `SET_FLAGS` constant both use (`spi_set`'s behaviour does not change).
  - `SpiStruct` **(spec call)**: an `unsafe` crate-private trait ("the type
    is `#[repr(C)]` and starts with a `u32` `cbSize`") with `fn
    set_cb_size(&mut self)`, implemented for `STICKYKEYS`, `FILTERKEYS`,
    `TOGGLEKEYS` and `MOUSEKEYS` only, so the helpers cannot be called with
    an arbitrary `T`. Cost: none; the builder may use another guard with the
    same effect.
  - `SettingValue`, `Shape` and `SetCall` are unchanged (decision). The two
    plain values reuse `spi_get` and `SetCall::PvValue`.
- **Cargo.toml (decision):** windows-sys feature `"Win32_UI_Accessibility"`
  for the four structures and `SKF_*`. No new crate. Mouse & keyboard's
  local `FilterKeys` struct stays as it is **(spec call: keeps the PR out
  of a shipped module's backend; cost: two definitions of one layout)**.
- **Backend trait (spec call: shape; names to the builder):**

```text
trait AccessKeysApi: Send + Sync {
    fn get(&self, block: Block) -> Result<BlockValue, ApiError>;
    fn set(&self, value: &BlockValue) -> Result<(), ApiError>;
    fn ui_effects(&self) -> Result<bool, ApiError>;
}
```

  `Block` is `StickyKeys`, `FilterKeys`, `ToggleKeys`, `MouseKeys`,
  `KeyboardCues`, `MessageDuration`; `BlockValue` holds the structure's
  members without `cbSize`, or the plain value. The real backend
  (`SpiAccessKeys`) is only in `AppEnv::system`. The fake
  (`FakeAccessKeys`) holds a `BlockValue` per block behind a mutex, seeded
  with the OBSERVED values of 3.8, a call log, and switches to fail a GET
  or a SET per block, to keep another value for a touched row (mismatch),
  to flip a preserved bit or field on SET (`OtherBitsChanged`), to set an
  ignored state bit on SET (must not fail), and to report UI effects off.
- **Reused as is:** `ApiError` / `last_error`, `export_values`,
  `session_account_check`, the test `Fixture`, `persist::{load_json,
  save_json}`, `clock::now_local`, `RegTarget`, `SnapshotStore<V>`.
- **`AppEnv`:** `access_keys: Arc<dyn AccessKeysApi>` and `ak_store_path`;
  the account and `.reg` source reuse `input_account` and `mk_reg_source`.

### 5.12 Page

- **Nav (decision):** "Accessibility keys" (fr "Touches d'accessibilité")
  in the Customize group, after Mouse & keyboard or after Region formats,
  by the nav order rule (builder decides). Its own Segoe Fluent glyph, a
  new `kit::Icon` variant, checked by the glyph test and distinct from the
  others (decision).
- **Header:** `kit::page_header` with the note "Changes apply when you
  press Apply and are kept when you sign out." **(spec call: wording)** and
  the preset button (5.8).
- **Sections** in catalog order: Sticky Keys, Filter Keys, Toggle Keys,
  Mouse Keys, Keyboard and notifications. Each row: a `kit::SettingRow`
  with the control of 5.2; a "Not applied" pill when pending; the `…` menu
  of 5.8; a note when 5.7 applies.
- **Search** (Ctrl+F) filters rows by title, as the other SPI pages.
- **Action bar** (`owns_action_bar`): "N changes not applied", Discard,
  Apply (disabled reasons: no changes, invalid values, store unreadable,
  job running). Apply opens the 5.7 confirmation when it applies.
- **Account banner:** when the accounts differ or the check fails, a
  `kit::banner` replaces the sections: "WinTune runs as {0}, but {1} is
  signed in. Accessibility keys would be saved for the wrong account."
- **Mouse & keyboard (decision):** its read-only Filter Keys note
  (`kit::banner` with `mk.filter_keys`, `mouse_keyboard_tab.rs` line 242)
  gains the action "Open Accessibility keys" (the banner's `action`
  argument), which opens `ActiveTab::AccessibilityKeys` through
  `open_page`. The note's text loses "turn it off in Settings >
  Accessibility > Keyboard" in favour of the action **(spec call: wording;
  cost: none)**.
- Wiring as Region formats: `ActiveTab::AccessibilityKeys` (the test-only
  `ALL` array grows to 14), `history_module` "Accessibility keys",
  `ui/accessibility_keys_state.rs` and `ui/accessibility_keys_tab.rs`,
  `RunningJob::AccessibilityKeys { job, restore }`,
  `ReportKind::AppliedAccessibilityKeys` / `RestoredAccessibilityKeys`,
  `open_page` reload and scan, `ConfirmAction::RestoreAccessibilityKeys(
  Vec<String>)` and `ConfirmAction::ApplyAccessibilityKeysFilterOn`
  **(spec call: the second name)**, the search-box id, the shell tests
  that draw every page.
- **Also wired, as Region formats (ruling R8):** `reload_ak_store` and
  `request_ak_scan` at boot and in the jobs finish block next to the other
  modules' reloads and scans (the block already calls `request_mk_scan`,
  so the Mouse & keyboard rescan of 5.5 needs no code of its own).

### 5.13 History and Home

- **History (decision):** module "Accessibility keys" (`record_history`
  with the English report, translated by `history_module`), a filter chip,
  a Saved originals group (`OriginalsModule::AccessibilityKeys`), one row
  per snapshot named by the setting's title and described "Original: {0},
  saved on {1}", the value as on the page: "On" / "Off", "Num Lock on" /
  "Num Lock off", the speed number, "3.0 s" ("3,0 s" in French, ruling
  R9), "5 seconds" **(spec call: formats; cost: cosmetic)**. Item and group restore run the restore job
  (5.9).
- **Home tile (decision):** "{0} accessibility settings changed by
  WinTune" / "1 accessibility setting changed by WinTune", this user's
  snapshot count, opening the page. No drift count **(spec call, as Visual
  effects; cost: no Home warning when a hot key changes a value after
  WinTune)**.

### 5.14 i18n

English and French for every text (decision), as literal `tr.t("…")` keys
in `i18n/strings.resx` and `i18n/strings.fr.resx`; engine reasons are enums
translated in `i18n/messages.rs`; report detail lines stay English.
- Keys **(spec call: the `ak.` prefix and these names; the builder may
  rename)**: `nav.accessibility_keys`, `history.module.accessibility_keys`,
  `job.apply_accessibility_keys`, `job.restore_accessibility_keys`,
  `home.accessibility_keys_status`, `home.accessibility_keys_status_one`,
  `ak.header_note`, `ak.preset.shortcuts_off`,
  `ak.preset.shortcuts_off_hover`,
  `ak.section.{sticky,filter,toggle,mouse,keyboard}`, `ak.title.<id>` and
  `ak.desc.<id>` for the 18 ids, `ak.value.on`, `ak.value.off`,
  `ak.value.numlock_on`, `ak.value.numlock_off`, `ak.value.seconds`,
  `ak.value.minutes`, `ak.current`, `ak.restore_original`,
  `ak.pill.not_applied`, `ak.confirm.filter_on.*` (title, timings, bounce,
  shortcut, shortcut off, button), `ak.note.filter_shortcut_off`,
  `ak.rule.*`, `ak.problem.*`, `ak.failure.*` (including
  `other_bits_changed` and `held_by_ui_effects`), `ak.banner.wrong_account`,
  `mk.open_accessibility_keys`, and the toast keys
  `report.applied_accessibility_keys`,
  `report.applied_accessibility_keys_one`,
  `report.restored_accessibility_keys` and
  `report.restored_accessibility_keys_one` **(ruling R8)**.
- `messages.rs`: `ak_title`, `ak_description`, `ak_section`, `ak_value`,
  `ak_rule`, `ak_problem`, `ak_failure`, `ak_issue`; `history_module` and
  `history_action` learn "Accessibility keys".
- Key names in shortcut descriptions (Shift, Num Lock, Alt) follow each
  language's keyboard labels; the French text uses "Maj" for Shift and
  "Verr Num" for Num Lock **(spec call: what French keyboards print; cost:
  cosmetic)**.

## 6. Constraints

- Rust 1.88, egui/eframe 0.29.1, windows-sys 0.59 with
  `Win32_UI_Accessibility` added, winreg 0.52 for the read-only `.reg`. No
  new crate.
- Never write `HKCU\Control Panel\Accessibility`, `HKCU\Control
  Panel\Desktop` or any other key; every SET on the job worker thread.
- Tests use `FakeAccessKeys`; nothing calls a real SET. The `.reg` export
  reads a sandbox under `HKCU\Software\WinTuneTest\<unique>` and writes to
  a temp folder.
- Follow CONTRIBUTING.md "Adding a tweak or a module" (the `regsnap` step is
  replaced by the SPI layer, as in the two SPI modules):
  `src/accessibility_keys/` registered in `src/lib.rs`, the state and tab
  files, jobs, `history_panel.rs`, `originals.rs`, `confirm.rs`, `home.rs`,
  `shell.rs`, `test_support.rs`, the page in
  `shell_pages_draw_no_english_only_text_in_french`.
- README module count (nine to ten) and an ARCHITECTURE.md chapter
  (catalog, backend, the read-modify-write and its masks, store, scan,
  apply, restore, the sized SPI helpers, a store table row) (decision).

## 7. Delivery

One PR (`feat/accessibility-keys-1`). Commit order **(spec call: each step
reviewable alone; cost: none)**: first the windows-sys feature and the
sized SPI helpers with their size tests, every existing test green and the
two SPI store files byte-identical; then the module (catalog, backend,
engine, store); then the page and its wiring; then the Mouse & keyboard
note action and the docs.

### 7.1 Tests

Fake backend only; never a real SET (decision).
- **Catalog:** 18 ids in section and catalog order; keys unique and pinned;
  `from_key` round trip; each bit equals its windows-sys constant
  (`SKF_*`, `FKF_*`, `TKF_*`, `MKF_*`) and each GET and SET action its
  `SPI_*` constant; the four ignore masks equal the OR of their windows-sys
  constants (0xFFFF0002, 0x2, 0x2, 0xB3000002).
- **Sizes:** `STICKYKEYS` 8, `FILTERKEYS` 24, `TOGGLEKEYS` 8, `MOUSEKEYS`
  28 bytes, like `animation_info_is_eight_bytes`.
- **Read-modify-write (pure):** for each row and each of the 32 bits of
  `dwFlags`, `with_row` leaves every bit it does not own as it was, for an
  input with that bit set and one with it clear; `FILTERKEYS` timings,
  `iCtrlSpeed` and the reserved fields come out unchanged; a touched
  number row changes only its field.
- **Readback (pure):** an ignored bit that differs is not a failure (each
  mask bit, including `MKF_LEFTBUTTONSEL`); a preserved bit or field that
  differs is `OtherBitsChanged` with the right bits and field names; an
  untouched row that changed is named in it.
- **Validation (pure):** each range at its edges (9 / 10 / 360 / 361,
  999 / 1000 / 5000 / 5001, 0 / 1 / 4 / 5 / 300 / 301 for
  `notification_time`, 6 not in the list), the wrong shape.
- **Store:** the JSON shape pinned (5.11); the Mouse & keyboard and Visual
  effects byte pins unchanged.
- **Engine (`FakeAccessKeys`):** each refusal (account, invalid value,
  unreadable block, store not saved, `.reg` failure with rollback) writes
  nothing; first touch snapshots the row value and a second Apply keeps it;
  two rows of one structure in one Apply give one SET; rows of two
  structures give two SETs in catalog order; a SET failure on one
  structure still writes the next; a failed fresh GET in step 6 writes
  nothing to that structure; mismatch, `Unverified`, `OtherBitsChanged`
  and `HeldByUiEffects` reported; a state bit set by Windows after the SET
  is not a failure; the SET carries the preserved bits and fields exactly
  as read (call log); forget on match; a refused SET forgets the snapshot
  it took. Restore: per-id `NoOriginal`, `UnknownSetting`, `WrongShape`
  while the others are restored; one read-modify-write per structure; a
  restore of one row leaves the other rows of the structure as they are
  live (not as at snapshot time); no `.reg`; forget on match.
- **UI (headless, `TempIcons`):** the page draws in both languages
  (`shell_pages_draw_no_english_only_text_in_french`); a locked block
  disables its rows; the account banner; the preset fills only the four
  shortcut rows that are on, skipping locked ones; Apply with
  `filter_keys` pending on opens the confirmation with the timings, and
  the shortcut-off line when it applies; Cancel writes nothing; Apply with
  any other feature on opens none; the `filter_shortcut` note; a live
  `notification_time` of 10 shows "Current: 10 s" and is kept; the `…`
  menu hidden without a snapshot; History rows and the Home tile; the
  Mouse & keyboard note's action opens the page.
- **Icons:** the new glyph in the icon list and distinct from the others.
- **One real read-only test** (as the other modules): every real GET once
  (the four structures and the two values); checks `cbSize` came back as
  sent, `mouse_speed` and `mouse_acceleration` in their documented ranges
  when Mouse Keys data is present, and `notification_time` at least 1;
  never `set`. **(ruling R4)** `BlockValue` has no `cbSize`, so the
  `cbSize` check calls `spi_get_sized` directly on the four windows-sys
  structures (`cbSize == size_of` each), and the range checks go through
  the trait-level GETs of `SpiAccessKeys`. Not `#[ignore]`d, as Mouse &
  keyboard's real GET test; `#[ignore]` only if CI shows it flaky.

### 7.2 Docs and drift test

- `docs/registry-reference.md` gets a `## Accessibility keys` section
  (decision): what WinTune reads (the four structure GETs with `uiParam` =
  size, the two value GETs, the `.reg` read of the six keys of 5.5), what
  it writes (only through `SystemParametersInfoW` with `SPIF_UPDATEINIFILE
  | SPIF_SENDCHANGE`; never the registry), the 5.1 table with every bit's
  hex and every action, the ignore masks and the preserved bits of 5.4,
  that Learn documents no defaults, the store file, the `.reg` net and its
  warning (importing it by hand also reverts `UserPreferencesMask`, which
  holds Visual effects' and Mouse & keyboard's bits, and the Filter Keys
  timings), an Evidence table from the recon and 3.8 with the four
  Conflicts, the non-goals, and "#### Pre-merge checklist (Accessibility
  keys)".
- The Mouse & keyboard section's line "Read only: WinTune never writes
  Filter Keys" becomes "Accessibility keys owns Filter Keys" (decision);
  its drift test does not check that sentence (OBSERVED,
  `src/mouse_keyboard/mod.rs` lines 28 to 50).
- The Visual effects section's "left out" sentence on menu underlines
  (`SPI_[GS]ETMENUUNDERLINES`, "not an effect") says instead that the
  setting is owned by Accessibility keys as `keyboard_cues`, with no link
  (none is built in this PR) **(ruling R7)**.
- A drift test in `src/accessibility_keys/mod.rs` like Region formats': it
  slices the `## Accessibility keys` section up to the next `## ` (CRLF
  aware) and asserts it names every id in backticks, every SET action as
  `0x{:04X}`, every row bit as `0x{:08X}`, `` `HKCU\Control
  Panel\Accessibility` ``, `` `accessibility-keys-backups.json` ``, ``
  `SystemParametersInfoW` ``, `` `SPIF_UPDATEINIFILE` `` and "Pre-merge
  checklist (Accessibility keys)". A second test proves it reads only that
  section; a third that the slice is CRLF aware.

### 7.3 Screenshot test

- `src/ui/screenshots.rs`: `slug()` gains `ActiveTab::AccessibilityKeys =>
  "accessibility-keys"`; the page appears in the four variants through
  `ActiveTab::ALL` (decision). The fake is seeded with the OBSERVED values
  of 3.8 plus one snapshot, so the page shows a `…` menu and Home and
  History show a row **(spec call; cost: none)**.
- One extra scenario, `en-light-filter-keys-confirm`, an `Extra` variant
  that sets `filter_keys` pending on and presses Apply, to capture the 5.7
  dialog **(spec call; cost: one shot)**.
- **(ruling R8)** `busy()` also waits for `ak_scan_needed ||
  ak_scan_job.is_some()`; `Driver::setup` removes the `filter_keys`
  pending value and the confirmation that extra leaves behind, as it does
  for `rf_pending`; `add_pending_changes` adds one pending Accessibility
  keys choice, so the plain shots show a "Not applied" pill.
- File numbers shift (they are assigned in order); the count check of the
  capture (`expected = shots.len()`) follows by itself. The page also joins
  the French drawing test (decision).

### 7.4 Pre-merge checklist

FOLKLORE and qualified items to verify on a real PC (items 1 to 6, 12 and
13 are the decided candidates; items 7 to 11 are spec calls). The owner
records each result.

1. "Turn off all shortcuts", Apply; press Shift five times: no Sticky Keys
   prompt. Hold right Shift 8 seconds: no Filter Keys prompt. Result: ______
2. Settings > Accessibility > Keyboard shows the same states as the page
   for each feature and shortcut, after an Apply. Result: ______
3. Turn Filter Keys on: the confirmation names this machine's timings;
   Apply; brief key presses are ignored as described; turn it off on the
   page, Apply. Then once with the shortcut on, turn it off with right
   Shift 8 seconds. Result: ______
4. Mouse Keys on, speed 10 then 360, acceleration 1.0 s then 5.0 s: the
   keypad pointer is clearly slower and faster. Result: ______
5. Change three rows in two sections, Apply; History, Saved originals,
   Accessibility keys, Restore all: the page and Settings show the
   originals; the group is empty. Result: ______
6. Change two rows, Apply, sign out and in: WinTune and Settings still show
   them. Restore them. Result: ______
7. Turn UI effects off on the Visual effects page. Before any write here,
   record what this page shows for "Underline access keys" and what
   Settings shows for it; turn UI effects back on and compare (ruling R1:
   a masked off read while UI effects is off would make the snapshot
   wrong). Then, with UI effects off again, turn keyboard cues on here:
   record whether the readback holds (no failure) or reports
   `HeldByUiEffects`. Restore both. Result: ______
8. `notification_time` 30 s, Apply: Settings > Accessibility > Visual
   effects > "Dismiss notifications after this amount of time" shows 30
   seconds, and its list matches the six entries. Result: ______
9. Toggle Keys shortcut on: holding Num Lock turns Toggle Keys on after 5
   or after 8 seconds (Conflict of 5.1); record which. Result: ______
10. `mouse_modifiers` on: Ctrl speeds the keypad pointer, Shift slows it;
    `mouse_numlock` Num Lock on / off swaps the Num Lock state that moves
    the pointer (Conflict of 5.1, qualified bits). Result: ______
11. With `iCtrlSpeed` 0 (as OBSERVED here), turn `mouse_modifiers` on:
    record what Ctrl does. Result: ______
12. Read-only check, from PowerShell. Before any Apply, run
    `reg query "HKCU\Control Panel\Accessibility\StickyKeys" /v Flags`, then
    the same for `ToggleKeys`, then `reg query "HKCU\Control
    Panel\Accessibility\Keyboard Response" /v Flags` and the same with `/v
    DelayBeforeAcceptance`, `/v AutoRepeatDelay`, `/v AutoRepeatRate` and `/v
    BounceTime`, then `reg query "HKCU\Control Panel\Accessibility\MouseKeys"
    /v Flags` and the same with `/v MaximumSpeed` and `/v TimeToMaximumSpeed`.
    Note the values. Apply one change per section, then query again. Only the
    bits of the changed rows may differ in each `Flags` value, and the timing
    and speed values must not differ unless the row owns them. Then open
    History and check that no line says "Windows changed other options"
    (`OtherBitsChanged`). This registry layout is FOLKLORE (3.6; OBSERVED
    here), so a value that cannot be found is not a failure of WinTune: say so
    in the result. Result: ______
13. Open the `.reg` of an Apply: it holds the direct values of the six
    keys of 5.5, no other subkey and no delete line. Result: ______

## 8. Open questions for the owner

None. The four Conflicts stand as decided and are checked by checklist
items 8 to 12.

## 9. Left to the builder

- Module layout (catalog, backend, engine, store, validate) and the names
  of types, enums, keys and functions, including `Block`, `BlockValue`,
  `AkIssue` and the pure read-modify-write functions of 5.3.
- The nav position, after Mouse & keyboard or after Region formats, by the
  nav order rule (decision). OBSERVED: the Customize group today lists the
  modules in the order they shipped (`src/ui/shell.rs` lines 185 to 206).
- The nav glyph, checked against the Fluent icon list and distinct from the
  others (decision).
- The guard on the sized helpers, if not the `SpiStruct` trait (5.11).
- English and French wording, within the meanings given here.
- The order of rows within a section.

### 9.1 Builder-check rulings

The builder check (`ak-builder-check.md`) found no BLOCKING item and ten
MINOR ones. The controller ruled on each (the owner delegated every
choice); each ruling is a **controller call**, written into the section it
touches and marked **(ruling Rn)** there.

- **R1 (controller call): `keyboard_cues` snapshot while UI effects is
  live off.** The spec is followed literally: the snapshot comes from the
  step-3 read, with no special case like Visual effects' ruling T3-C1.
  Checklist item 7 is extended to record, before any write and with UI
  effects off, what the page and Settings show for "Underline access
  keys", then compare them once UI effects is back on. Cost if wrong: a
  cosmetic preference restored to off instead of on; checklist item 7
  detects it and a follow-up adds the Visual effects-style guard. (5.4,
  5.5 step 4, 7.4 item 7.)
- **R2 (controller call): `SPI_GETUIEFFECTS` fails on the
  `HeldByUiEffects` path.** The failure is `Unverified` and the snapshot
  is kept, as Visual effects' `held_or_mismatch` does when the master GET
  fails. (5.4.)
- **R3 (controller call): Filter Keys confirmation with zero timings.**
  With `iBounceMSec` 0, each of the wait, delay and repeat clauses whose
  value is 0 is left out; when all three are 0, only the generic line "the
  keyboard may ignore brief or repeated keystrokes" is shown. With
  `iBounceMSec` non-zero, the bounce clause is shown, as before. (5.7.)
- **R4 (controller call): the real read-only test.** One test calls the
  sized GET helper (`spi_get_sized`) directly on the four windows-sys
  structures and checks `cbSize` came back equal to `size_of` each; the
  range checks go through the trait-level GETs. Not `#[ignore]`d (Mouse &
  keyboard's real GET test runs in CI); marked `#[ignore]` only if CI
  shows it flaky. (7.1.)
- **R5 (controller call): "rows already off" in the preset.** The preset
  uses the shown value (pending, else live). For each shortcut row shown
  on and not locked, the wanted value becomes off; when that equals the
  live value, the pending entry is removed (so a pending "on" over a live
  off is cleared). (5.8.)
- **R6 (controller call): pending choices of a row a later scan locks.**
  A scan drops the pending choices of rows that became locked
  (unreadable), as Region formats does. (5.10.)
- **R7 (controller call): registry reference, Visual effects section.**
  Its "left out" sentence on menu underlines (`SPI_[GS]ETMENUUNDERLINES`)
  is amended to say the setting is owned by Accessibility keys as
  `keyboard_cues`, with no link (none is built in this PR). (7.2.)
- **R8 (controller call): wiring the spec did not list,** all following
  Region formats: `reload_ak_store` and `request_ak_scan` in the jobs
  finish block and at boot; `screenshots.rs` `busy()` includes
  `ak_scan_needed || ak_scan_job.is_some()`; `Driver::setup` clears the
  `filter_keys` pending value and the confirmation left by the
  `en-light-filter-keys-confirm` extra; the toast keys
  `report.applied_accessibility_keys[_one]` and
  `report.restored_accessibility_keys[_one]` in both `.resx` files;
  `add_pending_changes` adds one pending Accessibility keys choice so the
  plain shots show a "Not applied" pill. (5.12, 5.14, 7.3.)
- **R9 (controller call): decimal seconds.** "3,0 s" in French, "3.0 s"
  in English: the number is formatted per UI language. (5.2, 5.13.)
- **R10 (controller call): `*_AVAILABLE` clear.** No gating on the
  `*_AVAILABLE` bits; a `Mismatch` report is the signal. (5.2.)

# Region formats module: design

Date: 2026-11-29. Status: design approved by delegation. The owner delegated
every choice to the controller, whose decisions (`rf-decisions.md`) are
binding and are restated here without change. Every call this spec makes
that the decisions do not cover is marked **(spec call)**, with what it
costs if it is wrong. A decision that disagrees with a DOCUMENTED fact is
kept and carries a **Conflict:** note. Evidence: `recon-region-formats.md`,
each claim tagged DOCUMENTED / OBSERVED / FOLKLORE, summarised in section 3,
plus the Learn pages fetched for this spec (3.7). Learn pages are named by
their path under `https://learn.microsoft.com/en-us/windows/win32/`. French
name: "Formats régionaux". Amended after the builder check: the
controller's rulings are written into the text where they apply, marked
**(ruling Rn)**, and listed in 9.1.

## 1. Intent

Windows keeps the user's date, time, number and currency formats in
Settings > Time & language > Language & region > Regional format, with most
of the detail left to the old `intl.cpl` "Customize format" dialog. Neither
records what was set before a change, and neither undoes it. The module
shows the overrides of the current regional format that Windows documents as
settable, one row per value, applied live and undoable from the row and from
History.

Why this module next: after the visual tweaks, the most asked power-user
changes are ISO dates, a 24-hour clock, and the decimal and list separators
that decide how CSV files open in Excel. They are per user, and Windows
documents a write API (`SetLocaleInfoW`) and a read API (`GetLocaleInfoEx`),
so the module fits the pattern of Mouse & keyboard and Visual effects:
documented API, readback after every write, semantic snapshots in the
module's own store, a read-only `.reg` as the last-resort net, and nothing
written from a process that runs as another account.

## 2. Goals, non-goals, anti-goals

Goals:
- Show and change the 22 user overrides of 5.1, in four sections (Date,
  Time, Numbers, Currency), applied live: after the writes WinTune
  broadcasts `WM_SETTINGCHANGE` with `"intl"`.
- Snapshot every value on first touch; undo from its row ("Restore
  original") and from History; a Home tile.
- The same safety order as Visual effects (5.5).
- Two presets that only fill pending choices: "ISO 8601" and "Format
  defaults" (5.7).

Non-goals:
- Changing the regional format (locale) itself. Learn documents no
  per-user Win32 API for it (only PowerShell `Set-Culture` and the unattend
  `UserLocale`). The page shows it read-only, with a button that opens
  `ms-settings:regionformatting` (DOCUMENTED, 3.7).
- Calendar type, reading layout, native digits, digit substitution, paper
  size, positive and negative sign, `SYEARMONTH`, `SMONGROUPING`.
- `SDATE` and `STIME`: obsolete since Vista ("Do not use", DOCUMENTED).
  `IDATE`, `ILDATE`, `ITIME`: derived from the pictures, or get-only
  (DOCUMENTED); WinTune writes the pictures instead.
- System locale, time zone, display and input languages.

Anti-goals:
- Writing `HKCU\Control Panel\International` directly. The registry is read
  only, for the `.reg` net.
- Writing a value Windows cannot render: WinTune's own validation (5.3)
  refuses it first.
- Losing an original.
- A test that calls a real `SetLocaleInfoW`.

## 3. What Windows does

### 3.1 The write API

- `SetLocaleInfoW(Locale, LCType, lpLCData)` "sets an item of information
  in the user override portion of the current locale" and "does not set the
  system defaults"; it writes to the registry, per user (DOCUMENTED,
  api/winnls/nf-winnls-setlocaleinfow). For the Unicode version `Locale` is
  ignored; WinTune passes `LOCALE_USER_DEFAULT` (1024). There is no
  name-based setter (no `SetLocaleInfoEx`).
- One `LCTYPE` per call; numeric values are passed as text, for example
  `"1"` (DOCUMENTED, intl/retrieving-and-setting-locale-information).
- Errors: `ERROR_ACCESS_DISABLED_BY_POLICY`, `ERROR_INVALID_ACCESS`,
  `ERROR_INVALID_FLAGS`, `ERROR_INVALID_PARAMETER` (DOCUMENTED).
- The page asks that it be called only by "the regional and language
  options functionality of Control Panel, or a similar utility", and only
  "when the user has explicitly requested the changes" (DOCUMENTED). WinTune
  is such a utility and writes only on Apply or Restore.
- The caller "must broadcast the WM_SETTINGCHANGE message" (DOCUMENTED).
  Whether `SetLocaleInfoW` also broadcasts is not documented; FOLKLORE says
  it does not.
- Which user is written: "associated with a particular user" (DOCUMENTED);
  that it is the calling token's user is FOLKLORE. An elevated WinTune
  running as another administrator would write that account. The shared
  account check (5.5 step 1) guards this, as in the two SPI modules.
- `SetLocaleInfoW` does not validate picture semantics (FOLKLORE): a bad
  picture may be stored and then render wrongly. Hence 5.3.

### 3.2 The read API

- `GetLocaleInfoEx(lpLocaleName, LCType, lpLCData, cchData)`; `cchData` 0
  returns the size including the NUL; 0 means failure (DOCUMENTED,
  api/winnls/nf-winnls-getlocaleinfoex). `LOCALE_NAME_USER_DEFAULT` is
  `NULL` in the C header and is not defined in windows-sys 0.59 (OBSERVED):
  WinTune passes a null pointer.
- An empty value comes back as a size of 1, the NUL alone (DOCUMENTED by
  the size rule; OBSERVED values `s1159`, `s2359`, `sPositiveSign` are
  empty here).
- `LOCALE_NOUSEROVERRIDE` (0x80000000) OR-ed into `LCType` returns the
  locale database value, bypassing user overrides; its use is "strongly
  discouraged" because the data varies by machine and OS (DOCUMENTED,
  intl/locale-nouseroverride). WinTune uses it only to show and offer
  "Windows default".
- `GetUserDefaultLocaleName(buf, LOCALE_NAME_MAX_LENGTH)`, 85 including the
  NUL (DOCUMENTED, api/winnls/nf-winnls-getuserdefaultlocalename,
  intl/locale-name-constants). WinTune defines the 85 locally.

### 3.3 What can be set, and what follows

- Learn's list "Constants Used by Both SetLocaleInfo and GetLocaleInfo"
  holds every `LCTYPE` of 5.1 (DOCUMENTED,
  intl/locale-information-constants).
- Writing one value derives others: `SSHORTDATE` sets `SDATE`, `IDATE`,
  `ICENTURY`, `IDAYLZERO`, `IMONLZERO`; `SLONGDATE` sets `ILDATE`;
  `STIMEFORMAT` sets `STIME`, `ITIME`, `ITLZERO`, `ITIMEMARKPOSN`;
  `ICURRENCY` sets `IPOSSEPBYSPACE`, `IPOSSYMPRECEDES`; `INEGCURR` sets
  `SPOSITIVESIGN`, `INEGSEPBYSPACE`, `INEGSYMPRECEDES`, `INEGSIGNPOSN`,
  `IPOSSIGNPOSN` (DOCUMENTED, same page). So restoring the written value
  restores what it derived, and WinTune never writes a derived value.
- `STIMEFORMAT` does not derive `SSHORTTIME`, and `SSHORTTIME` is what
  Settings writes as "Short time" (FOLKLORE).
- No documented API removes an override. Writing the locale's own value
  leaves an override equal to the default (DOCUMENTED by absence: none found
  on Learn). FOLKLORE: the `intl.cpl` "Reset" deletes the registry values,
  which WinTune must not do.

### 3.4 Pictures

- Date (DOCUMENTED, intl/day--month--year--and-era-format-pictures): `d`,
  `dd`, `ddd`, `dddd`; `M`, `MM`, `MMM`, `MMMM`; `y`, `yy`, `yyyy`, `yyyyy`;
  `g`, `gg`. Case matters: `d`, `g`, `y` lowercase, `M` uppercase. Single
  quotes mark literal text; two quotes in a row are a literal quote
  (`'abc''bar'` shows `abc'bar`). Spaces are copied as they are.
- `SSHORTDATE`: "a combination of day, month, year, and era format
  pictures", 80 characters including the NUL (DOCUMENTED,
  intl/locale-sshortdate). `SLONGDATE`: the same "and any string of
  characters enclosed in single quotes", 80 (DOCUMENTED,
  intl/locale-slongdate).
- Time (DOCUMENTED, GetTimeFormatEx remarks and
  intl/hour--minute--and-second-format-pictures): `h`, `hh` (12-hour), `H`,
  `HH` (24-hour), `m`, `mm`, `s`, `ss`, `t`, `tt` (time marker). Same
  quoting. `STIMEFORMAT`: 80 including the NUL (DOCUMENTED,
  intl/locale-stime-constants).
- `SSHORTTIME` (Windows 7 and later): "typically derived by removing the
  ss", and "can specify multiple formats in a semicolon-delimited list", the
  preferred one first (DOCUMENTED, intl/locale-sshorttime). The page states
  no length limit.
- Unquoted letters outside the picture sets are copied by `GetDateFormat`
  but may misparse elsewhere (FOLKLORE). Unquoted punctuation such as `/`
  and `:` is what Windows itself stores (OBSERVED: `dd/MM/yyyy`,
  `HH:mm:ss`).

### 3.5 The broadcast

`WM_SETTINGCHANGE` with `wParam` 0 and `lParam` pointing to `"intl"` is what
the system sends after a locale change; an application that changes system
parameters sends it to all top-level windows with `SendMessageTimeout` and
`HWND_BROADCAST` (DOCUMENTED, winmsg/wm-settingchange). Which programs
update live is not documented: Explorer and the taskbar clock re-read
(FOLKLORE); many programs, and .NET's cached `CultureInfo`, only after a
restart (FOLKLORE).

### 3.6 Locale changes and the backing store

- What happens to the overrides when the user picks another regional
  format is not documented. FOLKLORE: Settings resets them to the new
  locale's defaults.
- Locale data can change between releases and machines; it should not be
  persisted for exchange (DOCUMENTED, intl/using-persistent-locale-data).
  A snapshot is therefore a per-user, per-locale record (5.8).
- That `HKCU\Control Panel\International` is the backing store is not on
  Learn. OBSERVED here (read only): REG_SZ values `Locale`, `LocaleName`
  (`fr-FR`), `sShortDate` `dd/MM/yyyy`, `sLongDate` `dddd d MMMM yyyy`,
  `sTimeFormat` `HH:mm:ss`, `sShortTime` `HH:mm`, `s1159` and `s2359`
  empty, `sDecimal` `,`, `sThousand` and `sMonThousandSep` a blank (likely
  U+202F), `sGrouping` `3;0`, `sList` `;`, `sCurrency` `€`, `iCurrency` 3,
  `iNegCurr` 8, `iNegNumber` 1, `iDigits` 2, `iCurrDigits` 2, `iLZero` 1,
  `iMeasure` 0, `iFirstDayOfWeek` 0, `iFirstWeekOfYear` 2, plus derived
  values and the subkeys `Geo`, `User Profile`, `User Profile System
  Backup`. The value names map one to one to the `LCTYPE`s (FOLKLORE for
  the mapping, OBSERVED names).

### 3.7 Checked on Learn for this spec

- **`ms-settings:regionformatting` is documented.** Learn's "Launch Windows
  Settings" page (`windows/apps/develop/launch/launch-settings`, ms-settings
  URI scheme reference, "Time and language") lists it for the "Region"
  page. So the button of 5.11 ships. Learn shows the launch through
  `LaunchUriAsync`; opening an `ms-settings:` URI through `ShellExecuteW`
  with the "open" verb, as the decisions say, is common practice but not
  stated on that page (FOLKLORE); checklist item 9 checks it.
- **`GetDateFormatEx` and `GetTimeFormatEx` accept a custom picture.**
  `lpFormat` is "a format picture string that is used to form the date";
  the locale supplies only what the picture does not, such as day and month
  names or time markers (DOCUMENTED, api/datetimeapi/nf-datetimeapi-
  getdateformatex and -gettimeformatex). The date flags apply only when
  `lpFormat` is `NULL`, so WinTune passes 0. `GetDateFormatEx` ignores the
  time members of the `SYSTEMTIME`, `GetTimeFormatEx` the date members.
  Both "return no errors for a bad format string, but just form the best
  possible" string (DOCUMENTED). Both are in windows-sys
  `Win32_Globalization` (OBSERVED, `Globalization/mod.rs` lines 53 and 91),
  with `SYSTEMTIME` in `Win32_Foundation`.
- **Note (not a conflict):** because a bad picture is not an error, the
  decided preview message "Windows can't show this format" appears only
  when a call fails (invalid parameter, buffer). The validation of 5.3 is
  the only guard against a bad picture; the preview shows what Windows
  would render.
- **Learn is inconsistent on `y`.** The pictures page defines `y` as "the
  last digit"; the `GetDateFormatEx` remarks say the only valid year
  pictures are `yy` and `yyyy` and that `y` is read as `yy`. The decisions
  allow `y` (it is in the letter set); the preview shows which applies.
- **`LOCALE_SLOCALIZEDDISPLAYNAME`** (0x0002, Windows 7 and later): "Full
  localized name of the locale for the user interface language", no length
  limit (DOCUMENTED, intl/locale-slocalized-constants). Used for the
  display name of 5.11.
- The `INEGNUMBER`, `INEGCURR` and `ICURRENCY` tables of 5.2 are copied
  from intl/locale-ineg-constants and intl/locale-icurrency.

## 4. Approaches considered

- **A. Own module with its own string store type, writing through
  `SetLocaleInfoW` (chosen).** New `src/region_formats/` (catalog, backend,
  validation, samples, engine, store). Values are `String`s, Windows' own
  text form. The snapshot store is the shared store made generic,
  `SnapshotStore<V>` (5.9), instantiated with `RegionOriginal { value,
  locale }`; Mouse & keyboard and Visual effects keep `SettingValue` through
  an alias and their files stay byte-identical. If the generalisation proves
  invasive, the builder writes a separate store with the same JSON shape and
  records the ruling (decision). Cost if wrong: a second copy of ~100 lines
  of store code.
- **B. Add `SettingValue::Text(String)`.** One value type for all three
  modules. Rejected: `SettingValue` is `Copy` and used as `Copy` across
  Mouse & keyboard and Visual effects (`live[&id]`, `*value`, `copied()`);
  a `String` variant removes `Copy` and touches both shipped engines, their
  UI state and their tests, for one module that never needs numbers or
  flags.
- **C. Write `HKCU\Control Panel\International` directly.** No API needed
  for the values. Rejected: anti-goal. The backing store is not documented
  (3.6), the derived values of 3.3 would not follow, and processes that
  cache the data would not see the change.
- **D. Render the number and currency samples through `GetNumberFormatEx`
  and `GetCurrencyFormatEx` (spec call, recorded for completeness).** They
  take a `NUMBERFMTW` / `CURRENCYFMTW`, so pending values could be shown.
  Rejected: the decisions want samples in pure Rust from the documented
  tables, testable without Windows; the sample of each enumeration entry is
  exactly Learn's example with the symbols substituted. Cost if wrong: a
  sample may differ from what a program shows in a detail Learn's table does
  not state (for example a no-break space).

## 5. Design

### 5.1 Settings

Ids are stable keys (store, History, drift test). Rows are in catalog
order, which is also the write order. Limits count UTF-16 units without the
terminating NUL (Learn's figure minus one). "Registry" is the OBSERVED value
name, for the reference doc and the `.reg` only; WinTune never writes it.

| Id | Section | LCTYPE | Hex | Control | Range or limit | Registry | Evidence (Learn page under intl/) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `short_date` | Date | `LOCALE_SSHORTDATE` | 0x001F | picture dropdown | 79 | `sShortDate` | DOC locale-sshortdate |
| `long_date` | Date | `LOCALE_SLONGDATE` | 0x0020 | picture dropdown | 79 | `sLongDate` | DOC locale-slongdate |
| `first_day_of_week` | Date | `LOCALE_IFIRSTDAYOFWEEK` | 0x100C | dropdown | 0..6, 0 = Monday | `iFirstDayOfWeek` | DOC locale-ifirstdayofweek |
| `first_week_of_year` | Date | `LOCALE_IFIRSTWEEKOFYEAR` | 0x100D | dropdown | 0..2 | `iFirstWeekOfYear` | DOC locale-ifirstweekofyear |
| `long_time` | Time | `LOCALE_STIMEFORMAT` | 0x1003 | picture dropdown | 79 | `sTimeFormat` | DOC locale-stime-constants |
| `short_time` | Time | `LOCALE_SSHORTTIME` | 0x0079 | picture dropdown | 79 (see Conflict) | `sShortTime` | DOC locale-sshorttime (no limit stated; 79 FOLK) |
| `am_symbol` | Time | `LOCALE_S1159` | 0x0028 | text field | 14, may be empty | `s1159` | DOC locale-s1159 |
| `pm_symbol` | Time | `LOCALE_S2359` | 0x0029 | text field | 14, may be empty | `s2359` | DOC locale-s2359 |
| `decimal_symbol` | Numbers | `LOCALE_SDECIMAL` | 0x000E | text field | 3, not empty | `sDecimal` | DOC locale-sdecimal |
| `grouping_symbol` | Numbers | `LOCALE_STHOUSAND` | 0x000F | text field | 3, may be empty | `sThousand` | DOC locale-sthousand |
| `digit_grouping` | Numbers | `LOCALE_SGROUPING` | 0x0010 | dropdown | `3;0`, `3;2;0`, `3`, `3;2` | `sGrouping` | DOC locale-sgrouping |
| `decimal_digits` | Numbers | `LOCALE_IDIGITS` | 0x0011 | dropdown | 0..9 | `iDigits` | DOC locale-idigits |
| `leading_zero` | Numbers | `LOCALE_ILZERO` | 0x0012 | toggle | 0 / 1 | `iLZero` | DOC locale-ilzero |
| `negative_number_format` | Numbers | `LOCALE_INEGNUMBER` | 0x1010 | dropdown | 0..4 | `iNegNumber` | DOC locale-ineg-constants |
| `list_separator` | Numbers | `LOCALE_SLIST` | 0x000C | text field | 3, not empty | `sList` | DOC locale-slist |
| `measurement` | Numbers | `LOCALE_IMEASURE` | 0x000D | Metric / U.S. | 0 / 1 | `iMeasure` | DOC locale-imeasure |
| `currency_symbol` | Currency | `LOCALE_SCURRENCY` | 0x0014 | text field | 12, not empty | `sCurrency` | DOC locale-scurrency |
| `currency_positive_format` | Currency | `LOCALE_ICURRENCY` | 0x001B | dropdown | 0..3 | `iCurrency` | DOC locale-icurrency |
| `currency_negative_format` | Currency | `LOCALE_INEGCURR` | 0x001C | dropdown | 0..15 | `iNegCurr` | DOC locale-ineg-constants |
| `currency_decimal_digits` | Currency | `LOCALE_ICURRDIGITS` | 0x0019 | dropdown | 0..9 | `iCurrDigits` | DOC locale-icurrdigits |
| `currency_decimal_symbol` | Currency | `LOCALE_SMONDECIMALSEP` | 0x0016 | text field | 3, not empty | `sMonDecimalSep` | DOC locale-smon-constants |
| `currency_grouping_symbol` | Currency | `LOCALE_SMONTHOUSANDSEP` | 0x0017 | text field | 3, may be empty | `sMonThousandSep` | DOC locale-smon-constants |

The hex values are the windows-sys 0.59 constants (OBSERVED,
`Globalization/mod.rs`; for example `LOCALE_STIMEFORMAT` = 4099 = 0x1003).
A catalog test pins each against its windows-sys constant.

**Conflict:** the decisions say the length limits are "from Learn" and set
79 for all four pictures. Learn's `LOCALE_SSHORTTIME` page states no limit
(3.4); 80 including the NUL is documented only for `SSHORTDATE`,
`SLONGDATE` and `STIMEFORMAT`. The decision stands: `short_time` is limited
to 79, tagged FOLKLORE in the reference doc (the recon's FOLKLORE 80), on
the reasoning that the short time is derived from the long time. The
controller kept it (ruling R13) and it is checked on a real PC as
checklist item 12 (7.3).

All values are Windows' own text form, compared exactly as UTF-16 (a
`String` decoded from UTF-16; fr-FR uses U+202F as its grouping symbol, so
any non-control Unicode character is allowed). Numeric values are their
decimal text (`"0"` .. `"15"`).

### 5.2 Controls and choice lists

General rules (decisions): every dropdown is the new `kit::dropdown`; a
live value that is not one of the dropdown's entries is shown as its own
first entry, "Current: <value>", and kept unless the user picks another.
Pages never set sizes or colours.

**Format pictures** (`short_date`, `long_date`, `long_time`,
`short_time`). Entries, in this order **(spec call: order and labels; cost:
cosmetic)**: the live value (tagged "Current"), the locale default (tagged
"Windows default") when it differs from the live value, the fixed list
below without duplicates, then "Custom…". Each entry reads "<preview>
(<picture>)", for example "09/03/2026 (dd/MM/yyyy)", so the user picks by
result. "Custom…" shows a `kit::text_field` holding the picture, 79 units
max. **(ruling R1)** Whether the field shows is a per-row "custom open" UI
flag, not derived from the pending value: picking "Custom…" sets it and
seeds the field with the shown value (pending, else live); it stays set
while the user types, even when the text passes through a fixed entry or
equals the live value (which drops the pending value), and is cleared only
when another entry is picked (or by ruling R2). The flag is also set when
a pending value is in no entry. Under the control, the live preview of the
shown picture (pending, else live). The "Windows default" entry is shown
disabled, with the hover reason of 5.3 "Values Windows itself supplies",
when that default fails 5.3 **(ruling R4)**.

The fixed lists **(spec call: cost if wrong, a wanted pattern is one
"Custom…" away)**. Every entry passes 5.3. Unquoted `/`, `.`, `-`, `:` and
`,` are copied by Windows (OBSERVED for `/` and `:`; FOLKLORE for `,`, the
en-US long date form; checklist item 10):

| Kind | Entries |
| --- | --- |
| `short_date` | `yyyy-MM-dd` (ISO 8601), `dd/MM/yyyy`, `d/M/yyyy`, `MM/dd/yyyy`, `M/d/yyyy`, `dd.MM.yyyy`, `dd-MM-yyyy`, `yyyy/MM/dd`, `dd/MM/yy` |
| `long_date` | `dddd d MMMM yyyy`, `d MMMM yyyy`, `dddd, d MMMM yyyy`, `dddd, MMMM d, yyyy`, `MMMM d, yyyy`, `dddd yyyy-MM-dd` |
| `long_time` | `HH:mm:ss` (ISO 8601), `H:mm:ss`, `hh:mm:ss tt`, `h:mm:ss tt` |
| `short_time` | `HH:mm` (ISO 8601), `H:mm`, `hh:mm tt`, `h:mm tt` |

**Preview.** `GetDateFormatEx(NULL, 0, &instant, picture, …, NULL)` for the
date kinds and `GetTimeFormatEx(NULL, 0, &instant, picture, …)` for the
time kinds, user default locale (decision; DOCUMENTED, 3.7). It is a
read-only formatting call, allowed on the UI thread, cached per (kind,
picture). The fake returns a deterministic string. A failed call shows
"Windows can't show this format".
- **The sample instant (spec call):** Monday 9 March 2026, 14:05:09
  (`SYSTEMTIME` year 2026, month 3, day of week 1, day 9, 14:05:09.000).
  Day and month are single-digit and differ, so `d`/`dd` and `M`/`MM` show
  their difference and the day cannot be taken for the month; 14 h shows
  12- against 24-hour and the time marker; 05 and 09 show leading zeros.
  Cost: none.
- **Cache (spec call):** cleared after every scan, since the locale (day
  and month names) may have changed. Cost: a few calls per scan.
- **A `;` list (spec call):** a live `short_time` list is previewed by its
  first pattern, the preferred one (DOCUMENTED). Cost: the others are not
  shown; they are kept unless changed.
- **AM/PM in a preview (spec call):** `tt` renders the live AM/PM symbols,
  not pending ones, since the locale supplies the marker; whether the user
  override is used is not stated (FOLKLORE, checklist item 11). Cost: a
  preview shows the new marker only after Apply.

**Separators and symbols** (`decimal_symbol`, `grouping_symbol`,
`list_separator`, `currency_symbol`, `currency_decimal_symbol`,
`currency_grouping_symbol`, `am_symbol`, `pm_symbol`): `kit::text_field`
with the 5.1 maximum. The value is not trimmed **(spec call: a space can be
a real separator; cost: none)**. Wherever a symbol is shown outside its
field (menus, History, the "Current" entry), it is shown in quotes, and a
value holding a whitespace or invisible character is followed by its code
points, for example `" " (U+202F)`; an empty value shows "(empty)" **(spec
call: fr-FR's separators print blank; cost: cosmetic)**. **(ruling R12)**
The suffix is triggered by any character that is `char::is_whitespace` or a
Unicode format character (general category Cf, from a small local table:
no new crate), and then every code point of the value is listed, not only
the invisible ones.

**Enumerations.** Labels are WinTune strings in English and French
**(spec call: not the locale's own day names, so the page reads in the
app's language; cost: cosmetic)**:
- `first_day_of_week`: Monday (0) .. Sunday (6) (DOCUMENTED mapping).
- `first_week_of_year`: 0 "Week of 1 January", 1 "First full week",
  2 "First week with four days (ISO 8601)" (DOCUMENTED meanings; ISO only
  with Monday first and the Gregorian calendar, DOCUMENTED).
- `decimal_digits`, `currency_decimal_digits`: 0..9, each labelled with a
  sample `1` followed by the decimal symbol and that many zeros (`1`,
  `1,0`, `1,00`, …) **(spec call; cost: cosmetic)**. The symbol is the
  pending-or-live `decimal_symbol` for `decimal_digits` and the
  pending-or-live `currency_decimal_symbol` for `currency_decimal_digits`
  **(ruling R8)**.
- `digit_grouping`: exactly Learn's four specifications (decision), each
  with a sample of 123456789 grouped with the pending-or-live grouping
  symbol **(spec call: one number for all four, so they compare; Learn's
  own examples use a different number per row)**:

| Value | Learn's example | Sample with `,` |
| --- | --- | --- |
| `3;0` | 3,000,000,000,000 | 123,456,789 |
| `3;2;0` | 30,00,00,00,00,000 | 12,34,56,789 |
| `3` | 3000000000,000 | 123456,789 |
| `3;2` | 30000000,00,000 | 1234,56,789 |

- `negative_number_format`, `currency_positive_format`,
  `currency_negative_format`: each entry is labelled with its sample,
  rendered in pure Rust (`samples.rs`) from the tables below (decision).
  **Sample rules (spec call):** the number is 1.1, exactly as in Learn's
  tables (one fractional digit, no grouping), with `.` replaced by the
  pending-or-live `decimal_symbol` (numbers) or `currency_decimal_symbol`
  (currency), `$` by the pending-or-live `currency_symbol`, the space by
  U+0020 and the sign by ASCII `-` (the negative sign is a non-goal and is
  not read). Cost: a sample does not show the digit count or grouping (those
  rows have their own samples), and a locale whose negative sign is not `-`
  sees `-` in samples only. With Learn's own symbols (`.`, `$`) every
  sample equals Learn's example string; a test pins that.
- **Note on the decisions' example:** they give "1,1 € -" as an example
  sample. No `INEGCURR` mode produces it (mode 10 gives `1,1 €-`, mode 13
  `1,1- €`); the tables below are what ships.

`LOCALE_INEGNUMBER` (copied from intl/locale-ineg-constants):

| Value | Format | Learn's example | Sample, fr-FR (`,`) |
| --- | --- | --- | --- |
| 0 | Left parenthesis, number, right parenthesis | (1.1) | (1,1) |
| 1 | Negative sign, number | -1.1 | -1,1 |
| 2 | Negative sign, space, number | - 1.1 | - 1,1 |
| 3 | Number, negative sign | 1.1- | 1,1- |
| 4 | Number, space, negative sign | 1.1 - | 1,1 - |

`LOCALE_ICURRENCY` (copied from intl/locale-icurrency). Learn says
"1-character separation" for 2 and 3, and its examples use a space:

| Value | Meaning | Learn's example | Sample, fr-FR (`,`, `€`) |
| --- | --- | --- | --- |
| 0 | Prefix, no separation | $1.1 | €1,1 |
| 1 | Suffix, no separation | 1.1$ | 1,1€ |
| 2 | Prefix, 1-character separation | $ 1.1 | € 1,1 |
| 3 | Suffix, 1-character separation | 1.1 $ | 1,1 € |

`LOCALE_INEGCURR` (copied from intl/locale-ineg-constants):

| Mode | Format | Learn's example | Sample, fr-FR |
| --- | --- | --- | --- |
| 0 | Left parenthesis, monetary symbol, number, right parenthesis | ($1.1) | (€1,1) |
| 1 | Negative sign, monetary symbol, number | -$1.1 | -€1,1 |
| 2 | Monetary symbol, negative sign, number | $-1.1 | €-1,1 |
| 3 | Monetary symbol, number, negative sign | $1.1- | €1,1- |
| 4 | Left parenthesis, number, monetary symbol, right parenthesis | (1.1$) | (1,1€) |
| 5 | Negative sign, number, monetary symbol | -1.1$ | -1,1€ |
| 6 | Number, negative sign, monetary symbol | 1.1-$ | 1,1-€ |
| 7 | Number, monetary symbol, negative sign | 1.1$- | 1,1€- |
| 8 | Negative sign, number, space, monetary symbol (like 5, with a space before the symbol) | -1.1 $ | -1,1 € |
| 9 | Negative sign, monetary symbol, space, number (like 1, with a space after the symbol) | -$ 1.1 | -€ 1,1 |
| 10 | Number, space, monetary symbol, negative sign (like 7, with a space before the symbol) | 1.1 $- | 1,1 €- |
| 11 | Monetary symbol, space, number, negative sign (like 3, with a space after the symbol) | $ 1.1- | € 1,1- |
| 12 | Monetary symbol, space, negative sign, number (like 2, with a space after the symbol) | $ -1.1 | € -1,1 |
| 13 | Number, negative sign, space, monetary symbol (like 6, with a space before the symbol) | 1.1- $ | 1,1- € |
| 14 | Left parenthesis, monetary symbol, space, number, right parenthesis (like 0, with a space after the symbol) | ($ 1.1) | (€ 1,1) |
| 15 | Left parenthesis, number, space, monetary symbol, right parenthesis (like 4, with a space before the symbol) | (1.1 $) | (1,1 €) |

**`leading_zero`:** a toggle, with the sample `0,7` / `,7` beside it
**(spec call; cost: cosmetic)**. **`measurement`:** `kit::segmented`,
Metric (0) / U.S. (1).

**New kit pieces (decision):** `kit::dropdown` wraps `egui::ComboBox`
(disabled reason on hover); `kit::text_field` is a `TextEdit` with a
maximum length in UTF-16 units and an error state. Both use kit tokens only.
**(ruling R4)** Besides the whole-control disabled reason, each
`kit::dropdown` entry has its own enabled flag and hover reason; a
disabled entry cannot be picked. **(ruling R11)** The `kit::text_field`
maximum is a hard cap on typing and paste (text past it is cut at a
character boundary, never inside a surrogate pair), so the page never shows
a length error; the length rule stays in `validate.rs` for the engine.

### 5.3 Validation

Pure functions in `validate.rs`. A failure refuses the whole Apply with
nothing written, and is shown inline under the row while editing
(`SettingRow::show_with_note`). The Apply button is disabled while any
pending value fails, with the reason "Fix the values marked in red first"
**(spec call: the engine refuses anyway; cost: none)**. Each failure is an
enum (`RfRule`) translated in `i18n/messages.rs`. **(ruling R3)** "Marked
in red" is the `kit::text_field` error state (every invalid pending value
comes from a text field); the rule's text goes in the row's note
(`show_with_note`, secondary text as today). A pair-rule failure (decimal =
grouping) is shown on every row of the pair that has a pending value.

Every value (decisions):
- Length in UTF-16 units at most the 5.1 limit.
- No control character (`char::is_control`), no NUL.
- Enumerations: the canonical decimal text of a value in the documented
  range (`"0"` .. `"6"` etc.); no sign, space or leading zero **(spec call:
  Windows stores this form, OBSERVED; cost: none)**. `digit_grouping`: one
  of its four values.

Separators and symbols (decisions):
- `decimal_symbol`, `grouping_symbol`, `currency_decimal_symbol`,
  `currency_grouping_symbol`, `list_separator`: no ASCII digit.
- Not empty: `decimal_symbol`, `currency_decimal_symbol`, `list_separator`,
  `currency_symbol`. May be empty: `grouping_symbol`,
  `currency_grouping_symbol`, `am_symbol`, `pm_symbol`.
- `decimal_symbol` != `grouping_symbol` and `currency_decimal_symbol` !=
  `currency_grouping_symbol`, on the resulting values (pending, else live).
  The page checks this against the scan; the engine checks it against its
  own GETs (5.5 step 3). **(ruling R9)** When the partner row is locked
  (its scan GET failed), the page cannot check the pair: Apply stays
  enabled and the engine refuses with `Unreadable` (5.5 step 3).

Date pictures (`short_date`, `long_date`), decisions:
- Not empty; quotes balanced; unquoted ASCII letters only from `d`, `M`,
  `y`, `g`; at least one `d`, `M` or `y` picture.
- `short_date` follows the same rules as `long_date`: quoted literal text
  is accepted there too, though Learn's `SSHORTDATE` page names only
  pictures **(spec call: reading the decision "short_date: no `'` literal
  text is fine" as "quoted text is allowed but not required"; the pictures
  page defines quoting for all date pictures; cost if wrong: a short date
  with quoted text that some program misreads)**.

Time pictures (`long_time`, `short_time`), decisions:
- Not empty; quotes balanced; unquoted ASCII letters only from `h`, `H`,
  `m`, `s`, `t`; at least one `h` or `H`.
- `short_time` is written as one pattern: a new value may not contain `;`
  (a live list is shown and kept unless changed).

**The quote rule (spec call, precise form of "quotes balanced, `''` =
literal quote"):** scan left to right. Outside a quoted run, `''` is a
literal quote and a single `'` opens a run. Inside a run, `''` is a literal
quote and a single `'` closes it. Characters inside a run are literal and
not checked against the letter sets. The picture is balanced when the scan
ends outside a run. This accepts Learn's examples `'abc''bar'`, `MMMM
''''yy` and `dddd, dd' de 'MMMM' de 'yyyy`. Cost: none known.

**Values Windows itself supplies (spec call).** Restore writes the stored
original with no check beyond no NUL (decision). A locale default goes
through 5.3 like any pending value: when it fails (for example a
`short_time` default that is a `;` list), the row's "Windows default" item
is disabled with the hover reason "Windows' default for this format uses a
form WinTune does not write", so is the picture dropdown's "Windows
default" entry **(ruling R4)**, and the "Format defaults" preset skips that
row. Cost if wrong: such a default cannot be chosen from WinTune; Restore
original still works. Checklist item 10 looks for such defaults.

### 5.4 Backend: an injectable trait

```text
trait RegionApi: Send + Sync {
    fn get(&self, id: RegionId) -> Result<String, ApiError>;
    fn get_default(&self, id: RegionId) -> Result<String, ApiError>;
    fn set(&self, id: RegionId, value: &str) -> Result<(), ApiError>;
    fn locale_name(&self) -> Result<String, ApiError>;
    fn display_name(&self) -> Result<String, ApiError>;
    fn format_date(&self, picture: &str) -> Result<String, ApiError>;
    fn format_time(&self, picture: &str) -> Result<String, ApiError>;
}
```

- `get`: `GetLocaleInfoEx(NULL, lctype, …)`, size call then fill (cchData
  0 first, DOCUMENTED). `get_default`: the same with `lctype |
  LOCALE_NOUSEROVERRIDE` (decision). `set`: `SetLocaleInfoW(
  LOCALE_USER_DEFAULT, lctype, value)`, a `FALSE` return is an `ApiError`
  with `GetLastError`. `locale_name`: `GetUserDefaultLocaleName` into 85
  units. `display_name`: `GetLocaleInfoEx(NULL,
  LOCALE_SLOCALIZEDDISPLAYNAME)` **(spec call: the name in Windows' UI
  language, as Settings shows it; cost: a French WinTune on an English
  Windows shows "French (France)")**. `format_*`: 3.7, flags 0, the 5.2
  instant.
- A GET whose UTF-16 does not decode is an `ApiError` with code 13
  (`ERROR_INVALID_DATA`) **(spec call: a lone surrogate cannot be compared
  or stored as `String`; cost: such a row is locked)**.
- One static descriptor table (`RF_DESCRIPTORS`: id, `LCTYPE`) feeds the
  real backend, the catalog and the drift test.
- The real backend (`NlsRegion`) is only in `AppEnv::system`. The fake
  (`FakeRegion`) is a map behind a mutex seeded with the OBSERVED fr-FR
  values of 3.6, a defaults map, a locale name, a call log, and switches to
  fail a GET, a default GET, a SET, the locale name or a format call, to
  keep another value after a SET (readback mismatch), to change a value or
  the locale from outside (`put`, `set_locale`). Its `format_*` return
  `"date:<picture>"` / `"time:<picture>"`.
- `notify_intl` is not on the trait: it is an injected `Fn()` (5.5 step 8),
  like `notify_environment`.

### 5.5 Apply

On the job worker thread (decisions; mirrors Visual effects, without master
or companions):
1. **Account check:** `sysparams::session_account_check`, mapped to the
   module's account problem (wrong account, account unknown). Refuses with
   nothing written.
2. **Validate** every change (5.3) except the two symbol pairs, which need
   live values (step 3). Unknown id: `UnknownSetting`. Any problem refuses.
3. **Read** each touched id with `get`; any failure is `Unreadable` and
   refuses. Also read the locale name (for the snapshots) and, when one side
   of a symbol pair is touched and the other is not, the other side, then
   check both pair rules on the resulting values **(spec call: the pair
   rule needs the live partner, so it runs after the reads and before any
   write; a failed partner or locale-name read refuses as `Unreadable` /
   `LocaleUnknown`; cost: an untouched row that cannot be read blocks a
   change to its partner)**.
4. **Snapshot on first touch:** `record_first(user, id, now, RegionOriginal
   { value: live, locale })`; an existing snapshot is kept as it is.
5. **Save** `region-formats-backups.json` (failure: `NotSaved`, in-memory
   store restored, nothing written), then export the `.reg` of
   `Control Panel\International` with `sysparams::export_values(reg_source,
   &[r"Control Panel\International"], reg_dir, "region-formats")`. A
   failed `.reg` rolls the store back and saves it again, as in Visual
   effects; nothing is written.
6. **Write** in catalog order (no dependencies documented): `set`, then
   `get` as readback. A failed SET is `SetFailed`, a failed readback
   `Unverified`, a different value `Mismatch { wanted, read }`. Keep going
   with the next id. Progress callback per id with its title.
7. **Forget** each snapshot whose readback equals its original value; save
   the store if it changed (failure: `StoreNotSaved`). The comparison is on
   the value only, not the locale **(spec call: Windows shows the original
   again either way; cost: none)**. **(ruling R6)** A refused SET has no
   readback: its after value is the live value read in step 3 (unchanged),
   so a first-touch snapshot taken by this Apply is forgotten, as Visual
   effects does (`Written::Refused`).
8. **Broadcast:** if at least one SET succeeded, call the injected
   `notify_intl` once. Real: `SendMessageTimeoutW(HWND_BROADCAST,
   WM_SETTINGCHANGE, 0, "intl", SMTO_ABORTIFHUNG, 5000, …)`, the result
   ignored like `broadcast_environment` **(spec call: a timeout is not an
   error; cost: none)**. **(ruling R14)** The timeout is 5000 ms, the same
   as `broadcast_environment` (OBSERVED, `src/environment/engine.rs` line
   144), not the 2000 ms of the decisions: one shared constant
   `SETTINGCHANGE_TIMEOUT_MS` = 5000 in `src/sysparams/mod.rs`, used by
   both broadcasts (the literal in `broadcast_environment` is replaced by
   it; its behaviour does not change).

The report (`RfReport { report: OperationReport, issues: Vec<RfIssue> }`)
lists every success and failure; `report.errors[i]` is the English text of
`issues[i]` for History. Pending choices: cleared after a clean Apply, kept
after a refused or partial one; each scan drops those the live value
already matches. **(ruling R2)** When a scan returns a locale name
different from the previous successful scan's locale name (both known),
every pending choice is dropped, every row's "custom open" flag is reset
and a toast says the regional format changed and the pending changes were
cleared (`rf.locale_changed`). The first scan after launch has no previous
locale, so nothing is dropped; a scan whose locale name failed neither
drops nor replaces the remembered name. No confirmation dialog **(spec
call, as Visual effects: nothing here locks the user out and History
undoes it)**.

Problems (refused before any SET): `Invalid { id, rule }`,
`UnknownSetting`, `Unreadable { id, code }`, `LocaleUnknown(code)`,
`WrongAccount { process, session }`, `AccountUnknown`, `NotSaved`,
`NoOriginal`. In a restore, `UnknownSetting`, `NoOriginal` and a stored
original holding a NUL are per id: reported, that id skipped, the others
restored (rulings R5, R7, 5.6). Failures (per id, after writing started):
`SetFailed`, `Unverified`, `Mismatch`, `StoreNotSaved`.

**Swapping the decimal and grouping symbols in one Apply** (for example
`,`/`.` to `.`/`,`): catalog order writes `decimal_symbol` first, so for a
moment both are equal. Whether Windows refuses that state is FOLKLORE
(checklist item 4); if it does, the SET fails and is reported, and the
snapshot lets the user restore. No special order **(spec call: no
documented dependency; cost: a swap may need two Applies)**.

### 5.6 Restore

From a row or History, after a confirmation (decisions): account check;
`NoOriginal` / `UnknownSetting` per id, each reported while the other ids
are still restored, as `restore_visual_effects` does **(ruling R5)**;
write the stored original value exactly, with no validation beyond no NUL
(a `short_time` `;` list is written as it was); a stored original holding
a NUL is the problem `Invalid { id, rule: Nul }` for that id, which is
skipped while the others are still restored **(ruling R7)**; read back; forget the snapshot on a match; save the
store if it changed; `notify_intl` once if at least one SET succeeded
**(spec call: the same rule as Apply)**. No `.reg` for a restore. Restored
ids lose their pending choices. Restore order: catalog order.

### 5.7 Windows default and presets

- **"Windows default"** = the locale default read at scan time by
  `get_default` (decision). Choosing it sets a pending value; it is written
  like any other. There is no documented way to remove an override: writing
  the default leaves an override equal to it, and the reference doc says so
  (decision). The menu item reads "Windows default (<value>)", disabled when
  the shown value already equals it, when its GET failed (hover: the error)
  or when it fails 5.3 (5.3, spec call).
- **Presets** fill pending choices only; nothing is written until Apply
  (decision). Header buttons:
  - **ISO 8601:** `short_date` `yyyy-MM-dd`, `long_time` `HH:mm:ss`,
    `short_time` `HH:mm`, `first_day_of_week` 0 (Monday),
    `first_week_of_year` 2. Learn's ISO week rule also needs the Gregorian
    calendar, a non-goal: the preset does not check it, and its hover text
    says "ISO weeks need the Gregorian calendar" **(spec call; cost: one
    string)**.
  - **Format defaults:** every row to its locale default, skipping rows
    whose default could not be read or fails 5.3, with a toast "{0}
    formats kept: Windows' default could not be used" when any is skipped
    **(spec call; cost: one string)**. **(ruling R10)** The count `{0}`
    covers only rows with a readable live value whose default could not be
    read or fails 5.3; locked rows are left out of it.
  - Locked rows (failed GET) are never filled by a preset.

### 5.8 Locale handling

Decisions, with the spec's details:
- The scan reads `GetUserDefaultLocaleName` (85 units, defined locally) and
  the display name (5.4).
- Each snapshot stores the locale name at snapshot time. Apply keeps
  first-touch snapshots as they are, even after the locale changed.
- **(ruling R2)** Pending choices do not survive a locale change: a scan
  whose locale name differs from the previous successful scan's drops them
  all, resets every "custom open" flag and shows the toast
  `rf.locale_changed` (5.5). Snapshots are not touched.
- A restore whose snapshot locale differs from the current one still runs;
  its confirm dialog adds one line naming both: "Saved under fr-FR; your
  format is now en-US." For several ids with several locales, one line per
  distinct saved locale **(spec call; cost: none)**. The engine re-reads
  the locale name at restore time; when that read fails the restore still
  runs (the confirm already showed the scan's name) **(spec call: the
  snapshot is the user's value; cost: the warning may be stale)**.
- History rows and the row's "Restore original" item add "(saved under
  fr-FR)" when the snapshot locale differs from the current one **(spec
  call; cost: one string)**.
- The `.reg` of a different locale: importing an old `.reg` by hand also
  writes `Locale` and `LocaleName` back, which reverts the regional format
  itself; the reference doc warns of this **(spec call)**.

### 5.9 Store and shared code

- **`SnapshotStore<V>` (decision).** `sysparams::store`'s `SpiBackupStore`
  becomes generic: `users` → user → id → `{ timestamp, value: V,
  companion_of? }`, same JSON shape, `companion_of` still optional and left
  out when empty. `SpiBackupStore = SnapshotStore<SettingValue>` (and the
  entry alias) keep every Mouse & keyboard and Visual effects call site; the
  byte-pin tests of `mouse-keyboard-backups.json` and
  `visual-effects-backups.json` stay green unchanged. Bounds: `V: Clone +
  PartialEq + Serialize + DeserializeOwned` **(spec call; the builder may
  drop one it does not need)**. If the generalisation proves invasive, the
  builder writes a separate store with the same shape and records the
  ruling either way (decision).
- **Region store:** `SnapshotStore<RegionOriginal>` with `RegionOriginal {
  value: String, locale: String }`, in `region-formats-backups.json` under
  `app_data_dir()`. A pinned example **(spec call: field names)**:
  `{"users":{"U":{"short_date":{"timestamp":"…","value":{"value":"dd/MM/yyyy","locale":"fr-FR"}}}}}`.
  An unreadable store blocks Apply and Restore (toast `tweaks.blocked`). A
  key this version does not know is listed with its raw id and its restore
  fails `UnknownSetting`.
- **Reused as is:** `ApiError` / `last_error`, `export_values`,
  `session_account_check`, the test `Fixture`, `persist::{load_json,
  save_json}`, `clock::now_local`, `RegTarget`.
- **`notify_intl`:** a new `broadcast_intl()` in the module's backend, not
  a change to `environment` **(spec call: keeps the PR out of a shipped
  module; folding both into one helper later is mechanical)**. The one
  exception is the timeout constant of ruling R14: `broadcast_environment`
  uses `sysparams::SETTINGCHANGE_TIMEOUT_MS` instead of its literal 5000.
- **`AppEnv`:** `region: Arc<dyn RegionApi>`, `rf_store_path`,
  `notify_intl: Arc<dyn Fn() + Send + Sync>`, and `open_region_settings:
  Arc<dyn Fn() -> bool + Send + Sync>` (real: `ShellExecuteW(NULL, "open",
  "ms-settings:regionformatting", NULL, NULL, SW_SHOWNORMAL)`, true when it
  returns more than 32) **(spec call: injectable so tests never open
  Settings; cost: none)**. The account and `.reg` source reuse
  `input_account` and `mk_reg_source`.
- **Cargo.toml:** windows-sys feature `"Win32_Globalization"` (decision).
  `ShellExecuteW` is in `Win32_UI_Shell`, `SendMessageTimeoutW` in
  `Win32_UI_WindowsAndMessaging`, both already on. No new crate.
- **Kit:** `kit::dropdown`, `kit::text_field` (5.2), and a nav icon (5.11).

### 5.10 Scan

A background job like the other scans: at startup, on page open and after
each job, never while a job runs (as Visual effects). It returns `RfScan {
values, defaults, account, locale, display_name }`: `get` and
`get_default` per id, the account check, the locale name and the display
name. A failed `get` locks the row (control disabled, error on hover); a
failed `get_default` disables only the "Windows default" item. A failed
locale name shows "Regional format: unknown" on the card; a failed display
name shows the locale name alone **(spec call; cost: cosmetic)**. A scan
whose locale name differs from the previous successful one drops the
pending choices (ruling R2, 5.5). No
`WM_SETTINGCHANGE` listener **(spec call, as Visual effects; cost: a change
made in Settings while WinTune is open shows at the next scan)**.

### 5.11 Page

- **Nav:** "Region formats" (fr: "Formats régionaux") in the Customize
  group, after Visual effects (decision). Icon: a Segoe Fluent globe or
  calendar glyph, picked by the builder from the Fluent icon list
  (decision); a new `kit::Icon` variant.
- **Header:** `kit::page_header` with the note "Changes apply when you
  press Apply. Programs that are already open may show them only after a
  restart." **(spec call: wording)** and the two preset buttons (5.7).
- **Regional format card** (decision): read-only "Regional format:
  <display name> (<locale>)" and the button "Open Windows region settings",
  which runs `open_region_settings`; a false return shows the toast "Windows
  could not open Settings" **(spec call)**. The URI is documented (3.7), so
  the button ships.
- **Sections** Date, Time, Numbers, Currency in catalog order. Each row: a
  `kit::SettingRow` with the control of 5.2; under it the preview or
  sample, or the inline validation error (`show_with_note`); the `…` menu
  (`kit::overflow_menu`) with "Windows default (<value>)" and, when a
  snapshot exists, "Restore original"; a "Not applied" pill when pending.
- **Search** (Ctrl+F) filters rows by title, as in Visual effects.
- **Action bar** (`owns_action_bar`): "N changes not applied", Discard,
  Apply (disabled reasons: no changes, invalid values, store unreadable,
  job running).
- **Account banner:** when the accounts differ or the check fails, a
  `kit::banner` replaces the sections: "WinTune runs as {0}, but {1} is
  signed in. Region formats would be saved for the wrong account." The
  card stays **(spec call: opening Settings is harmless and opens it for
  the signed-in user; cost: none)**.
- Wiring as Visual effects: `ActiveTab::RegionFormats` (the test-only
  `ALL` array grows to 13), `history_module` "Region formats",
  `ui/region_formats_state.rs` and `ui/region_formats_tab.rs`,
  `RunningJob::RegionFormats { job, restore }`, `ReportKind::
  AppliedRegionFormats` / `RestoredRegionFormats`, `open_page` reload and
  scan, `ConfirmAction::RestoreRegionFormats(Vec<String>)`.

### 5.12 History and Home

- **History:** module "Region formats" (`record_history` with the English
  report, translated by `history_module`), a filter chip "Region formats",
  a Saved originals group (`OriginalsModule::RegionFormats`), one row per
  snapshot named by the setting's title and described "Original: {0},
  saved on {1}", the value shown as in 5.2 outside its control: pictures
  as the picture text, symbols quoted with code points, enumerations by
  label, and the three format enumerations by Learn's own example string
  (`-1.1`, `($1.1)`) **(spec call: stable, independent of today's symbols;
  cost: the History text uses `.` and `$`)**. `digit_grouping`,
  `decimal_digits` and `currency_decimal_digits`, whose page labels are
  samples built from today's symbols, are shown by their raw value (`3;0`,
  `2`) **(ruling R8)**. Item and group restore run
  the restore job (5.6), with the locale line of 5.8 in the confirm.
- **Home tile:** "{0} formats changed by WinTune" / "1 format changed by
  WinTune", this user's snapshot count, opening the page. No drift count
  **(spec call, as Visual effects; cost: no Home warning when Settings
  changes a value after WinTune)**.

### 5.13 i18n

English and French for every text (decision), as literal `tr.t("…")` keys
in `i18n/strings.resx` and `i18n/strings.fr.resx`; engine reasons are enums
translated in `i18n/messages.rs`; report detail lines stay English.
- Keys **(spec call: the `rf.` prefix and these names; the builder may
  rename)**: `nav.region_formats`, `history.module.region_formats`,
  `job.apply_region_formats`, `job.restore_region_formats`,
  `home.region_formats_status`, `home.region_formats_status_one`,
  `rf.header_note`, `rf.preset.iso`, `rf.preset.iso_hover`,
  `rf.preset.defaults`, `rf.preset.skipped`, `rf.locale_card`,
  `rf.locale_unknown`, `rf.open_settings`, `rf.open_settings_failed`,
  `rf.section.{date,time,numbers,currency}`, `rf.title.<id>` and
  `rf.desc.<id>` for the 22 ids, `rf.custom`, `rf.current`,
  `rf.windows_default`, `rf.default_unusable`, `rf.restore_original`,
  `rf.pill.not_applied`, `rf.preview_error` ("Windows can't show this
  format"), `rf.saved_under`, `rf.confirm.other_locale`,
  `rf.locale_changed` (ruling R2),
  `rf.value.empty`, `rf.value.day.<0..6>`, `rf.value.week.<0..2>`,
  `rf.value.metric`, `rf.value.us`, `rf.rule.*` (5.3), `rf.problem.*`,
  `rf.failure.*`, `rf.banner.wrong_account`, `rf.apply_blocked_invalid`.
- `messages.rs`: `rf_title`, `rf_description`, `rf_section`, `rf_value`,
  `rf_rule`, `rf_problem`, `rf_failure`, `rf_issue`; `history_module` and
  `history_action` learn "Region formats".
- Pictures, symbols and samples are data and are never translated.

## 6. Constraints

- Rust 1.88, egui/eframe 0.29.1, windows-sys 0.59 with
  `Win32_Globalization` added, winreg 0.52 for the read-only `.reg`. No new
  crate.
- Never write `HKCU\Control Panel\International` or any other key; every
  `SetLocaleInfoW` on the job worker thread. The only Windows calls on the
  UI thread are the read-only preview calls of 5.2 and the "Open Windows
  region settings" button's `ShellExecuteW` (final-review F3).
- Tests use `FakeRegion`; nothing calls a real SET. The `.reg` export reads
  a sandbox under `HKCU\Software\WinTuneTest\<unique>` and writes to a temp
  folder.
- Follow CONTRIBUTING.md "Adding a tweak or a module" (the `regsnap` step is
  replaced by the API layer, as in the two SPI modules): `src/region_formats/`
  registered in `src/lib.rs`, the state and tab files, jobs, `history_panel.rs`,
  `originals.rs`, `confirm.rs`, `home.rs`, `shell.rs`, the page in
  `shell_pages_draw_no_english_only_text_in_french`.
- README module count (eight to nine) and an ARCHITECTURE.md chapter
  (catalog, backend, validation, samples, store, scan, apply, restore, the
  generic store, a store table row) (decision).

## 7. Delivery

One PR (`feat/region-formats-1`). Commit order **(spec call: each step
reviewable alone; cost: none)**: first the `SnapshotStore<V>`
generalisation alone, every Mouse & keyboard and Visual effects test green
and both store files byte-identical; then `kit::dropdown` and
`kit::text_field` with their tests; then the module.

### 7.1 Tests

Fake backend only; never a real SET (decision).
- **Catalog:** 22 ids in section and catalog order; keys unique and pinned;
  `from_key` round trip; each `LCTYPE` equals its windows-sys constant.
- **Validation (pure):** every rule of 5.3 accepted and refused at its
  edge: 3 / 4 units, 79 / 80 units, a character outside the BMP counting 2,
  U+202F accepted, a control character and a NUL refused, a digit in a
  separator, each empty rule, both pair rules with pending-pending and
  pending-live values, enumeration text (`"07"`, `" 1"`, `"16"` refused),
  `digit_grouping` outside its four.
- **Picture parser (pure):** Learn's `'abc''bar'`, `MMMM ''''yy` and
  `dddd, dd' de 'MMMM' de 'yyyy` accepted; unbalanced quote; unquoted `T`
  refused, quoted `'T'` accepted; `g` alone refused (no d/M/y); a time
  picture without `h`/`H`; `;` in a new `short_time`; every fixed-list
  entry of 5.2 passes.
- **Samples (pure):** with `.` and `$`, every `INEGNUMBER` 0..4,
  `ICURRENCY` 0..3 and `INEGCURR` 0..15 sample equals Learn's example
  string of 5.2; with `,` and `€` the fr-FR column; the four grouping
  samples; the digit and leading-zero samples.
- **Store:** the generic store round trip; the two existing byte pins
  unchanged; the region JSON shape pinned.
- **Engine (`FakeRegion`):** each refusal (account, invalid value, pair
  rule against a live partner, unreadable id or partner, locale unknown,
  store not saved, `.reg` failure with rollback) writes nothing and calls
  no `notify_intl`; first touch snapshots value and locale and a second
  Apply keeps it; SET failure, readback failure and mismatch are reported
  and the next id is still written; write order is catalog order; forget
  on match; a refused SET forgets the first-touch snapshot it took (ruling
  R6); `notify_intl` exactly once when a SET succeeded, never when none
  did. Restore: `NoOriginal`, `UnknownSetting` and a stored NUL
  (`Invalid { id, rule: Nul }`) each reported while the other ids are
  still restored (rulings R5, R7), writes the stored value exactly (a `;`
  list included), no `.reg`, forget on match, runs when the locale
  changed.
- **UI (headless, `TempIcons`):** the page draws in both languages
  (`shell_pages_draw_no_english_only_text_in_french`); a live value outside
  a list shows "Current: …"; "Custom…" shows the field, and the field stays
  open while the typed text passes through a fixed entry or equals the
  live value (ruling R1); an invalid value shows its inline error and
  disables Apply, and a pair failure marks every pending row of the pair
  (ruling R3); a locked partner leaves Apply enabled (ruling R9); a failed
  preview shows `rf.preview_error`; a locked row; the account banner;
  presets fill pending only and skip unusable defaults, the skipped count
  leaving out locked rows (ruling R10); "Windows default" disabled cases,
  the dropdown entry included (ruling R4); a scan with another locale
  drops every pending choice, closes every custom field and shows
  `rf.locale_changed`, while the first scan after launch drops nothing
  (ruling R2); the restore confirm shows the locale line; History rows
  (raw values for the three ruling R8 rows) and the Home tile.
- **Kit:** `kit::dropdown` with a disabled entry that cannot be picked
  (ruling R4); `kit::text_field` caps typed and pasted text at its maximum
  in UTF-16 units, a character outside the BMP counting 2 (ruling R11).
- **Symbol display (pure):** the code-point suffix for U+202F, U+00A0,
  U+200B (Cf) and a plain space, none for `,` (ruling R12).
- **One real read-only test** (as the other modules): every `get` and
  `get_default`, `locale_name`, `display_name`, and `format_date` /
  `format_time` of `yyyy-MM-dd` / `HH:mm` on the sample instant (expects
  `2026-03-09` / `14:05`); never `set`; `#[ignore]` if CI's session makes it
  flaky.

### 7.2 Docs and drift test

- `docs/registry-reference.md` gets a `## Region formats` section
  (decision): what WinTune reads (`GetLocaleInfoEx`, with and without
  `LOCALE_NOUSEROVERRIDE`, `GetUserDefaultLocaleName`, the `.reg` read of
  `HKCU\Control Panel\International`), what it writes (only through
  `SetLocaleInfoW`; never the registry), the 5.1 table with the `LCTYPE`
  hex, the derived values of 3.3, that "Windows default" leaves an override
  equal to the default, the `.reg` net and its import warning (5.8), an
  Evidence table from the recon with the Conflict of 5.1, the non-goals,
  and "#### Pre-merge checklist (Region formats)".
- A drift test in `src/region_formats/mod.rs` like Visual effects': it
  slices the `## Region formats` section up to the next `## ` (CRLF
  aware) and asserts it names every id in backticks, every `LCTYPE` as
  `0x{:04X}`, `` `HKCU\Control Panel\International` ``,
  `` `region-formats-backups.json` ``, `` `SetLocaleInfoW` ``,
  `` `GetLocaleInfoEx` ``, `` `LOCALE_NOUSEROVERRIDE` `` and "Pre-merge
  checklist (Region formats)". A second test proves it reads only that
  section (an id removed from it is found missing even when another
  section names it).

### 7.3 Pre-merge checklist candidates

FOLKLORE to verify on a real PC (decisions: items 1 to 7; items 8 to 11
are spec calls; item 12 is ruling R13). The owner records each result.

1. Change `short_date`, Apply: the readback (same process, right after
   `SetLocaleInfoW`) shows the new value, with no Mismatch. Result: ______
2. Set `short_time` `HH:mm` and `short_date` `yyyy-MM-dd`, Apply: the
   taskbar clock and File Explorer's Date modified column update after the
   "intl" broadcast, without sign-out. Result: ______
3. Set `short_time` `H:mm`, Apply: Settings > Time & language > Language &
   region > Regional format shows the same short time, and `long_time` is
   unchanged. Result: ______
4. With `,` / `.` (or the reverse), swap `decimal_symbol` and
   `grouping_symbol` in one Apply: record whether both succeed or one SET
   fails. Result: ______
5. Change two values, Apply; change the regional format in Settings;
   restore from History: the confirm names both formats; record what
   Windows shows after the restore. Result: ______
6. Change two values, Apply, sign out and in: WinTune and Settings still
   show them. Restore them. Result: ______
7. Open the `.reg` of an Apply: it holds only the direct values of
   `HKCU\Control Panel\International` (including `Locale` and
   `LocaleName`), no subkey and no delete line. Result: ______
8. Set `grouping_symbol` and `am_symbol` empty, Apply: both read back as
   empty, no failure. Restore them. Result: ______
9. "Open Windows region settings" opens the Region page of Settings.
   Result: ______
10. Under fr-FR and under en-US, "Format defaults": no row is skipped and
    no "Windows default" item is disabled; every fixed-list entry's
    preview reads as intended (unquoted `,` included). Result: ______
11. With `long_time` `h:mm:ss tt`, change `pm_symbol`: record whether the
    preview shows the new marker before or only after Apply. Result: ______
12. The 79-unit `short_time` limit (FOLKLORE, Conflict of 5.1): set a
    custom `short_time` of exactly 79 units (for example `HH:mm` followed
    by a quoted literal of 74 units, quotes included), Apply: it reads back exactly, with
    no `SetFailed`; record what Settings and the taskbar clock show, then
    restore it. Result: ______

## 8. Open questions for the owner

None. The FOLKLORE items stay tagged in the reference doc until the
checklist is run.

## 9. Left to the builder

- Module layout (catalog, backend, validate, samples, engine, store) and
  the names of types, enums, keys and functions; whether the account
  problem mapping is shared with the SPI modules.
- The `SnapshotStore<V>` mechanics, or a separate store if generalising is
  invasive (ruling recorded, decision).
- The nav glyph (decision), checked against the Fluent icon list.
- The signatures of `kit::dropdown` and `kit::text_field`, drawn with kit
  tokens only; how the "Current" and "Windows default" tags look in an
  entry.
- English and French wording, within the meanings given here.
- The GET buffer strategy (size call, or a fixed buffer with a retry on
  `ERROR_INSUFFICIENT_BUFFER`).

### 9.1 Builder-check rulings

The builder check (`rf-builder-check.md`, 0 blocking, 12 minor) was ruled
on by the controller. Binding; each is also written where it applies.

- **R1 (item 1, default):** a per-row "custom open" flag decides whether
  the "Custom…" field shows; it stays set until another entry is picked,
  and the field is seeded from the shown value (5.2).
- **R2 (item 2, overridden):** when a scan returns a locale name
  different from the previous successful scan's (both known), every
  pending choice is dropped, every "custom open" flag is reset and the
  toast `rf.locale_changed` says the regional format changed and the
  pending changes were cleared. The first scan after launch has no
  previous locale, so nothing is dropped (5.5, 5.8, 5.10).
- **R3 (item 3, default):** "marked in red" is the `kit::text_field` error
  state, the rule's text goes in the row's note; a pair-rule failure shows
  on every row of the pair that has a pending value (5.3).
- **R4 (item 4, default):** a picture dropdown's "Windows default" entry
  that fails 5.3 is disabled with the same hover reason; `kit::dropdown`
  has a per-entry enabled flag and reason (5.2, 5.3).
- **R5 (item 5, default):** a restore reports `NoOriginal` /
  `UnknownSetting` per id and still restores the others, as Visual
  effects (5.5, 5.6).
- **R6 (item 6, default):** after a refused SET the live value read in
  step 3 is the after value, so a first-touch snapshot is forgotten, as
  Visual effects; tested (5.5 step 7).
- **R7 (item 7, default):** a stored original holding a NUL is
  `Invalid { id, rule: Nul }` for that id; the others are still restored
  (5.6).
- **R8 (item 8, default):** History shows `digit_grouping`,
  `decimal_digits` and `currency_decimal_digits` by their raw value; the
  `currency_decimal_digits` samples use `currency_decimal_symbol` (5.2,
  5.12).
- **R9 (item 9, default):** with the pair partner locked, Apply stays
  enabled and the engine refuses with `Unreadable` (5.3).
- **R10 (item 10, default):** the "Format defaults" skipped count covers
  only rows with a readable live value whose default could not be read or
  fails 5.3; locked rows are left out (5.7).
- **R11 (item 11, default):** the `kit::text_field` maximum is a hard cap
  on typing and paste; the length rule stays in `validate.rs` for the
  engine (5.2).
- **R12 (item 12, default):** the code-point suffix is triggered by
  `char::is_whitespace` or a Unicode format character (Cf), and then lists
  every code point of the value (5.2).
- **R13 (spec Conflict of 5.1):** the 79-unit `short_time` limit stays,
  tagged FOLKLORE, and is checklist item 12 (5.1, 7.3).
- **R14 (broadcast timeout):** 5000 ms, as `broadcast_environment`, not
  2000 ms; one shared constant `sysparams::SETTINGCHANGE_TIMEOUT_MS` used
  by both broadcasts (5.5 step 8, 5.9).
- **R2 at Apply (final review F1):** R2 runs only when a scan runs, so
  Apply also compares the locale read after the step-3 reads with the last
  locale a scan read (`rf_last_locale`). When both are known and differ,
  the Apply is refused with `RfProblem::LocaleChanged` before the pair
  rules, any snapshot, the store save, the `.reg` or any SET. The scan
  after the job then drops the pending choices (5.5 step 3).

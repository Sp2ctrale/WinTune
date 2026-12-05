# Contributing

## Build and check

One command runs the same checks as CI:

```powershell
.\scripts\check.ps1            # format, clippy, tests
.\scripts\check.ps1 -Release   # plus the release build
```

CI runs the same steps on `windows-latest` (see
`.github/workflows/ci.yml`). A PR must pass all of them.

## Git hooks

Checks run locally first, CI is only a safety net. Install the hooks once
with [lefthook](https://lefthook.dev):

```powershell
winget install evilmartians.lefthook
winget install Gitleaks.Gitleaks   # optional, secret scan
lefthook install
```

- **pre-commit**: `cargo fmt --check` and a scan of staged files for secrets.
- **pre-push**: refuses a push to `main` (go through a branch and a PR),
  then runs `scripts/check.ps1`.

Do not bypass them with `--no-verify`.

`cargo test` works from a **non-elevated** terminal. The administrator
manifest is embedded into the `WinTune` binary only, not into the library's
test harness.

## The sandbox rule

Tests must never touch the real `HKLM` or the real `HKCU` settings.

- **Registry.** Registry tests use `regsnap::test_support::Sandbox`, a
  throw-away key under `HKCU\Software\WinTuneTest\<unique>` that is deleted
  when the test ends. Engines take an injectable target (`AssocTarget`,
  `TweakTarget`), and tests point it into the sandbox.
- **UI.** UI tests use `ui::test_support::TempIcons`. It builds the app with
  an `AppEnv` that points at the sandbox and a temp folder, so real apply,
  rollback and restore flows can run.
- **Never launch the app from a test.** `WinTune.exe` asks for elevation.

## Writing tests

- **Write the test first.** Watch it fail for the right reason, then make it
  pass.
- **Test the behaviour, not the code.** Read back the registry, or the store
  on disk, rather than checking which internal function was called.
- **Make sure the test can fail.** When a test passes on the first run, break
  the code on purpose to check that the test catches it, then put the code
  back.

## Screenshots

To look at every page without starting the elevated binary, run the
screenshot mode (an ignored test, so plain `cargo test` skips it):

```powershell
$env:WINTUNE_SHOTS_DIR = "C:\some\folder"   # optional, default target\screenshots
cargo test --locked capture_every_page -- --ignored --test-threads=1
```

It opens the real window for about a minute on the same fake environment
as the UI tests, seeded with sample data, and saves one PNG per page in
English light, English dark, French light and English light at the minimum
920x580 size, plus a few dialogs and states. Images are in physical pixels,
so their size follows the display scaling (1180x760 points at 125% is
1475x950). Leave the window alone while it runs.

## Adding a tweak or a module

A tweak is one REG_DWORD value or one key under HKCU.

1. **Check the value in Microsoft documentation.** Microsoft Learn's
   *Reference for Windows 11 settings* is a good start. If you cannot
   confirm it, do not add it. If it relies on undocumented behaviour, set
   `unofficial: true`.
2. **Add a `Tweak` to `CATALOG`** in `src/tweaks.rs`: id, title, description,
   group, OS requirement, when the change becomes visible, and the action.
   "Off" must be the Windows default.
3. **Add a row to `docs/registry-reference.md`.** The test
   `the_registry_reference_lists_every_tweak` fails until you do.
4. **Run the tests.** `every_tweak_round_trips_on_off_restore_in_the_sandbox`
   checks on, off and restore for every tweak automatically.

For a new module:

1. **Build the engine on `regsnap`**, with an injectable target, and follow
   the safety model in [ARCHITECTURE.md](ARCHITECTURE.md): validate, snapshot
   on first touch, persist and export `.reg` **before** writing, and report
   every failure.
2. **Give it its own JSON store** through `persist`, and block changes when
   the store cannot be read.
3. **Add an `ActiveTab` variant** and a `src/ui/<module>_tab.rs` file. Add
   its entry to the navigation in `ui/shell.rs`, its summary to
   `module_summaries` in `ui/home.rs` (the tile on Home), and the `nav.*` and
   `home.*` keys in every `.resx`. Switch to it only through `open_page`.
   Run long operations through `ui/jobs.rs`, ask for confirmation before
   destructive actions, and record finished jobs with `record_history`.
4. **Build the page on the kit** (`src/ui/kit/`). Put the body in
   `WinTuneApp::page_panel`, start it with `kit::page_header`, and use kit
   components (`section`, `SettingRow`, `banner`, buttons, and so on). Never
   set colors, sizes or fonts on a page: use the kit's tokens.
5. **Pick the action bar.** If the page applies changes, add it to
   `ActiveTab::owns_action_bar` and draw the bar with `page_action_bar`.
   Other pages get only the job's progress bar from the shell.
6. **Write every text as a key**, used as a literal string
   (`tr.t("mymod.title")`), in both `i18n/strings.resx` and
   `i18n/strings.fr.resx`. A literal lets the tests find the key. Engine
   messages the page shows are enums (like `DriftReason`), translated in
   `i18n/messages.rs`, not English sentences.
7. **Add headless UI tests** with `TempIcons`, and draw the page in
   `shell_pages_draw_no_english_only_text_in_french` (`ui/shell.rs`). That
   test fails if the page draws a text that French lacks.

## Adding a language

1. **Copy `i18n/strings.resx` to `i18n/strings.<code>.resx`**, for example
   `strings.de.resx`. Dropping the file in is enough: the build picks it up
   and the language picker lists it, with no code change.
2. **Translate the values**, not the keys. Set `language.name` to the
   language's own name (`Deutsch`): that is what the picker shows.
3. **Keep placeholders.** `{0}`, `{1}` must appear in the translation as in
   English, and a literal brace is written `{{` or `}}` (this escape applies to
   `t_args` only, not to `t`).
4. **Run `cargo test --lib i18n`.** These tests tell you what is missing:
   - `shipped_translations_are_complete`: every English key exists in every
     shipped language's own file. A new language must be complete before it
     ships.
   - `shipped_translations_have_no_orphan_keys`: no key that English lacks
     (a typo in a key name shows up here).
   - `shipped_translations_use_the_same_placeholders_as_english`: same
     `{n}` placeholders as English, for every language.
   - `every_engine_message_translates_in_every_shipped_language` and
     `every_tweak_and_group_has_texts_in_every_shipped_language` also run
     on every language, so a new file must cover those texts. The engine
     messages include the load errors (`load.corrupt`, `load.unreadable`).

A key a language lacks would silently fall back to English at run time, which
is why the tests above insist that every shipped language is complete. A new
key in English needs its translations in the same PR, because the tests fail
until every shipped language has it.

## Commits and PRs

- Keep one coherent change per PR, and explain what changed and why.
- Squash-merge once CI is green.
- Releases come from `v*` tags (see the README).
- Branch names, the protection of `main`, the repository settings and the
  Actions rules are in [docs/github-rules.md](docs/github-rules.md).
- Report security problems privately: see [SECURITY.md](SECURITY.md).

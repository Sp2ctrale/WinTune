//! Screenshot mode (dev only): opens the real window on a fake environment
//! seeded with sample data, walks every page in several themes, languages
//! and sizes, and saves each frame as a PNG, so the pages can be checked for
//! visual bugs without starting the elevated binary.
//!
//! Run on purpose only:
//! `cargo test --locked capture_every_page -- --ignored --test-threads=1`.
//! The files go to `%WINTUNE_SHOTS_DIR%`, else `target\screenshots`.
//!
//! Nothing outside the test fixture is touched: the registry writes go to
//! the `HKCU\Software\WinTuneTest` sandbox, the stores to a temp folder, and
//! the system calls (SET, SetLocaleInfoW, broadcasts, ShellExecute, Explorer
//! refresh) to the fixture's fakes.

use super::environment_state::VarKey;
use super::test_support::*;
use super::{kit, ActiveTab, ReportKind, WinTuneApp, MIN_WINDOW_SIZE, WINDOW_SIZE};
use crate::associations::OperationReport;
use crate::environment::VarEdit;
use crate::models::{AppConfig, ThemeMode};
use eframe::egui::{self, ViewportCommand};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Minimal PNG writer: 8-bit RGB, no filter, stored (uncompressed) deflate
/// blocks. Big files, but no dependency.
mod png {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];
    /// Largest payload of one stored deflate block.
    const STORED_MAX: usize = 65_535;

    pub(super) fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in bytes {
            crc ^= u32::from(b);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }

    pub(super) fn adler32(bytes: &[u8]) -> u32 {
        const MOD: u32 = 65_521;
        let (mut a, mut b) = (1u32, 0u32);
        // 5552 bytes keep `b` under 2^32 before the modulo.
        for chunk in bytes.chunks(5552) {
            for &x in chunk {
                a += u32::from(x);
                b += a;
            }
            a %= MOD;
            b %= MOD;
        }
        (b << 16) | a
    }

    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let crc = crc32(&out[start..]);
        out.extend_from_slice(&crc.to_be_bytes());
    }

    /// A zlib stream of stored blocks holding `raw`.
    fn zlib_stored(raw: &[u8]) -> Vec<u8> {
        let blocks = raw.len().div_ceil(STORED_MAX).max(1);
        let mut out = Vec::with_capacity(raw.len() + blocks * 5 + 6);
        // CMF: deflate, 32 KiB window; FLG: no dictionary, fastest, FCHECK.
        out.extend_from_slice(&[0x78, 0x01]);
        let mut pieces = raw.chunks(STORED_MAX).peekable();
        if raw.is_empty() {
            out.extend_from_slice(&[1, 0, 0, 0xFF, 0xFF]);
        }
        while let Some(piece) = pieces.next() {
            let last = pieces.peek().is_none();
            out.push(u8::from(last));
            let len = piece.len() as u16;
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&(!len).to_le_bytes());
            out.extend_from_slice(piece);
        }
        out.extend_from_slice(&adler32(raw).to_be_bytes());
        out
    }

    /// PNG bytes of a `width` x `height` image, `rgb` row by row.
    pub(super) fn encode_rgb(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
        let row = width as usize * 3;
        assert_eq!(rgb.len(), row * height as usize, "pixel buffer size");
        let mut raw = Vec::with_capacity((row + 1) * height as usize);
        for line in rgb.chunks(row.max(1)).take(height as usize) {
            raw.push(0); // filter: none
            raw.extend_from_slice(line);
        }
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        // 8 bits, truecolor, deflate, no filter method, no interlace.
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);

        let mut out = Vec::with_capacity(raw.len() + 1024);
        out.extend_from_slice(&SIGNATURE);
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &zlib_stored(&raw));
        chunk(&mut out, b"IEND", &[]);
        out
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// The chunks of a PNG, each CRC checked.
        fn chunks(png: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
            assert_eq!(png[..8], SIGNATURE);
            let mut at = 8;
            let mut found = Vec::new();
            while at < png.len() {
                let len = u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
                let kind: [u8; 4] = png[at + 4..at + 8].try_into().unwrap();
                let data = png[at + 8..at + 8 + len].to_vec();
                let crc = u32::from_be_bytes(png[at + 8 + len..at + 12 + len].try_into().unwrap());
                assert_eq!(crc, crc32(&png[at + 4..at + 8 + len]), "CRC of {kind:?}");
                found.push((kind, data));
                at += 12 + len;
            }
            found
        }

        /// The bytes inside a zlib stream of stored blocks.
        fn unstore(zlib: &[u8]) -> Vec<u8> {
            assert_eq!(zlib[..2], [0x78, 0x01]);
            assert_eq!(u16::from_be_bytes([zlib[0], zlib[1]]) % 31, 0, "FCHECK");
            let mut at = 2;
            let mut raw = Vec::new();
            loop {
                let last = zlib[at] & 1 == 1;
                assert_eq!(zlib[at] >> 1, 0, "a stored block");
                let len = u16::from_le_bytes([zlib[at + 1], zlib[at + 2]]);
                let nlen = u16::from_le_bytes([zlib[at + 3], zlib[at + 4]]);
                assert_eq!(len, !nlen);
                raw.extend_from_slice(&zlib[at + 5..at + 5 + len as usize]);
                at += 5 + len as usize;
                if last {
                    break;
                }
            }
            let adler = u32::from_be_bytes(zlib[at..at + 4].try_into().unwrap());
            assert_eq!(adler, adler32(&raw));
            assert_eq!(at + 4, zlib.len());
            raw
        }

        #[test]
        fn checksums_match_the_reference_values() {
            assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
            assert_eq!(crc32(b"IEND"), 0xAE42_6082);
            assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
            assert_eq!(adler32(&[]), 1);
        }

        #[test]
        fn a_png_round_trips_its_header_crcs_and_pixels() {
            // Wide enough for several stored blocks.
            let (w, h) = (300u32, 100u32);
            let rgb: Vec<u8> = (0..w * h * 3).map(|i| (i % 251) as u8).collect();
            let png = encode_rgb(w, h, &rgb);
            let chunks = chunks(&png);
            let kinds: Vec<&[u8; 4]> = chunks.iter().map(|(k, _)| k).collect();
            assert_eq!(kinds, [b"IHDR", b"IDAT", b"IEND"]);
            let ihdr = &chunks[0].1;
            assert_eq!(u32::from_be_bytes(ihdr[0..4].try_into().unwrap()), w);
            assert_eq!(u32::from_be_bytes(ihdr[4..8].try_into().unwrap()), h);
            assert_eq!(ihdr[8..], [8, 2, 0, 0, 0]);
            let raw = unstore(&chunks[1].1);
            assert_eq!(raw.len(), (w as usize * 3 + 1) * h as usize);
            let pixels: Vec<u8> = raw
                .chunks(w as usize * 3 + 1)
                .flat_map(|line| {
                    assert_eq!(line[0], 0, "filter byte");
                    line[1..].to_vec()
                })
                .collect();
            assert_eq!(pixels, rgb);
        }
    }
}

/// What a scenario adds on top of its page.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Extra {
    Plain,
    /// Region formats: a "Custom…" field open with a value typed in.
    CustomRow,
    /// Accessibility keys: the Filter Keys confirmation open.
    FilterKeysConfirm,
    /// The page scrolled to its end with the mouse wheel (Accessibility
    /// keys: the Mouse Keys and "Keyboard and notifications" sections).
    ScrolledToEnd,
    /// A toast showing.
    Toast,
    /// A confirmation dialog open (History's "Restore all" of associations).
    Confirm,
    /// User folders: the Apply confirmation open (Desktop changed).
    UserFoldersConfirm,
}

#[derive(Clone, Debug)]
struct Shot {
    file: String,
    page: ActiveTab,
    theme: ThemeMode,
    lang: &'static str,
    size: [f32; 2],
    extra: Extra,
}

fn slug(page: ActiveTab) -> &'static str {
    match page {
        ActiveTab::Home => "home",
        ActiveTab::Associations => "associations",
        ActiveTab::Tweaks => "explorer-taskbar",
        ActiveTab::StartPrivacy => "start-privacy",
        ActiveTab::ContextMenu => "context-menu",
        ActiveTab::Startup => "startup-apps",
        ActiveTab::Environment => "environment",
        ActiveTab::MouseKeyboard => "mouse-keyboard",
        ActiveTab::VisualEffects => "visual-effects",
        ActiveTab::RegionFormats => "region-formats",
        ActiveTab::AccessibilityKeys => "accessibility-keys",
        ActiveTab::UserFolders => "user-folders",
        ActiveTab::Gallery => "icons",
        ActiveTab::History => "history",
        ActiveTab::Settings => "settings",
    }
}

/// Every scenario, in capture order, numbered from 01.
fn scenarios() -> Vec<Shot> {
    let variants = [
        ("en-light", ThemeMode::Light, "en", WINDOW_SIZE),
        ("en-dark", ThemeMode::Dark, "en", WINDOW_SIZE),
        ("fr-light", ThemeMode::Light, "fr", WINDOW_SIZE),
        ("en-light-920", ThemeMode::Light, "en", MIN_WINDOW_SIZE),
    ];
    let shot = |page, variant: &str, theme, lang, size, extra| Shot {
        // Numbered below, once the order is known.
        file: format!("{}-{variant}.png", slug(page)),
        page,
        theme,
        lang,
        size,
        extra,
    };
    let mut shots = Vec::new();
    for (variant, theme, lang, size) in variants {
        for page in ActiveTab::ALL {
            shots.push(shot(page, variant, theme, lang, size, Extra::Plain));
        }
    }
    let light = ThemeMode::Light;
    shots.extend([
        shot(
            ActiveTab::RegionFormats,
            "en-light-920-custom-row",
            light,
            "en",
            MIN_WINDOW_SIZE,
            Extra::CustomRow,
        ),
        shot(
            ActiveTab::AccessibilityKeys,
            "en-light-filter-keys-confirm",
            light,
            "en",
            WINDOW_SIZE,
            Extra::FilterKeysConfirm,
        ),
        shot(
            ActiveTab::Home,
            "en-light-toast",
            light,
            "en",
            WINDOW_SIZE,
            Extra::Toast,
        ),
        shot(
            ActiveTab::History,
            "en-light-confirm-restore",
            light,
            "en",
            WINDOW_SIZE,
            Extra::Confirm,
        ),
        shot(
            ActiveTab::UserFolders,
            "en-light-user-folders-confirm",
            light,
            "en",
            WINDOW_SIZE,
            Extra::UserFoldersConfirm,
        ),
        // Must stay last: egui shares the scroll state of the central panel's
        // ScrollAreas, so any shot after this one would open scrolled down.
        shot(
            ActiveTab::AccessibilityKeys,
            "en-light-end-of-page",
            light,
            "en",
            WINDOW_SIZE,
            Extra::ScrolledToEnd,
        ),
    ]);
    for (i, shot) in shots.iter_mut().enumerate() {
        shot.file = format!("{:02}-{}", i + 1, shot.file);
    }
    shots
}

/// Whether a job or any scan is pending or running.
fn busy(app: &WinTuneApp) -> bool {
    app.job.is_some()
        || app.status_refresh_needed
        || app.status_job.is_some()
        || app.menu_scan_needed
        || app.menu_scan_job.is_some()
        || app.startup_scan_needed
        || app.startup_scan_job.is_some()
        || app.env_scan_needed
        || app.env_scan_job.is_some()
        || app.mk_scan_needed
        || app.mk_scan_job.is_some()
        || app.ve_scan_needed
        || app.ve_scan_job.is_some()
        || app.rf_scan_needed
        || app.rf_scan_job.is_some()
        || app.ak_scan_needed
        || app.ak_scan_job.is_some()
        || app.uf_scan_needed
        || app.uf_scan_job.is_some()
}

/// Icon names of the fixture (one per rule, plus a few for the Icons page).
const ICONS: [&str; 9] = [
    "markdown", "log", "json", "yaml", "toml", "python", "rust", "folder", "image",
];

/// An empty fake program under the fixture, quoted, with `args`.
fn program(fx: &TempIcons, name: &str, args: &str) -> String {
    let path = fx.dir.join("programs").join(name);
    std::fs::write(&path, b"x").expect("write a fake program");
    format!("\"{}\" {args}", path.display())
        .trim_end()
        .to_string()
}

/// Seeds the fixture as a real user's machine would look after some use of
/// WinTune: the registry sandbox, the fakes and the stores (saved originals,
/// history) get their data through the app's own apply jobs, run by a
/// headless app. Returns the config those jobs left (rules, menu entries).
fn seed(fx: &TempIcons) -> AppConfig {
    use crate::accessibility_keys::{AkId, AkValue};
    use crate::context_menu::{MenuEntry, Place, ProgramChoice};
    use crate::mouse_keyboard::{SettingId, SettingValue as MkValue, Wanted};
    use crate::region_formats::RegionId;
    use crate::user_folders::{FoldersApi, UfChoice, UfId};
    use crate::visual_effects::{EffectId, SettingValue as VeValue};

    let ctx = egui::Context::default();
    let mut config = fx.config();
    config.code_executable = fx
        .dir
        .join("programs")
        .join("code.exe")
        .display()
        .to_string();
    config.extensions = [
        (".md", "Markdown document", "markdown"),
        (".log", "Log file", "log"),
        (".json", "JSON file", "json"),
        (".yaml", "YAML document", "yaml"),
        (".toml", "TOML file", "toml"),
        (".py", "Python script", "python"),
    ]
    .into_iter()
    .map(|(ext, description, icon)| crate::models::ExtensionConfig {
        description: description.into(),
        icon_name: icon.into(),
        ..rule(ext)
    })
    .collect();
    let mut app = fx.app_with(&ctx, config);

    // File associations: four of the six rules applied.
    let applied = app.config.extensions[..4].to_vec();
    app.start_apply(&ctx, applied);
    run_until_idle(&mut app, &ctx);
    assert!(
        !app.backup_store.backups.is_empty(),
        "associations not applied: {}",
        app.last_notice()
    );

    // Explorer & taskbar, Start & privacy.
    for (tab, ids) in [
        (
            ActiveTab::Tweaks,
            &["show_extensions", "show_hidden", "full_path_title"][..],
        ),
        (ActiveTab::StartPrivacy, &["no_recent_documents"][..]),
    ] {
        app.active_tab = tab;
        app.refresh_tweak_statuses();
        for id in ids {
            let tweak = crate::tweaks::find_tweak(id).expect("a catalog tweak");
            app.tweak_desired.insert(tweak.id, true);
        }
        app.start_apply_tweaks(&ctx);
        run_until_idle(&mut app, &ctx);
    }
    app.active_tab = ActiveTab::Home;

    // Context menu: three entries applied, a fourth added later; programs
    // of other vendors in the machine's menu.
    let entry = |id: &str, label: &str, program, places: &[Place]| MenuEntry {
        id: id.into(),
        label: label.into(),
        program,
        places: places.iter().copied().collect(),
        icon: None,
    };
    *app.menu_entries_mut() = vec![
        entry(
            "e1",
            "Open with Code",
            ProgramChoice::VsCode,
            &[Place::Folder, Place::Background],
        ),
        entry(
            "e2",
            "Open Terminal here",
            ProgramChoice::Terminal,
            &[Place::Folder, Place::Background],
        ),
        entry(
            "e3",
            "PowerShell here",
            ProgramChoice::PowerShell,
            &[Place::Background],
        ),
    ];
    app.refresh_menu_statuses();
    app.start_menu_apply(&ctx);
    if app.pending_confirm.is_some() {
        app.resolve_confirm(&ctx, true);
    }
    run_until_idle(&mut app, &ctx);
    app.menu_entries_mut().push(entry(
        "e4",
        "Command Prompt here",
        ProgramChoice::Cmd,
        &[Place::Folder],
    ));
    fx.seed_machine_clsid("{F81E9010-6EA4-11CE-A7FF-00AA003CA9F6}");
    fx.seed_machine_verb("Directory", "git_gui", "Open Git GUI here");
    fx.seed_machine_verb("Directory", "git_shell", "Open Git Bash here");
    fx.seed_machine_verb(
        "Directory",
        "VLC.enqueue",
        "Add to VLC media player's Playlist",
    );
    {
        const SEVEN_ZIP: &str = "{23170F69-40C1-278A-1000-000100020000}";
        let machine = fx.machine_key();
        let (k, _) = machine
            .create_subkey(r"Software\Classes\*\shellex\ContextMenuHandlers\7-Zip")
            .unwrap();
        k.set_value("", &SEVEN_ZIP).unwrap();
        let server = format!(r"Software\Classes\CLSID\{SEVEN_ZIP}\InprocServer32");
        let (k, _) = machine.create_subkey(server).unwrap();
        k.set_value("", &r"C:\Program Files\7-Zip\7-zip.dll")
            .unwrap();
    }

    // Startup apps: this account's, every account's, a 32-bit one and a
    // program that is gone; two turned off through an apply.
    fx.seed_run(
        false,
        "OneDrive",
        &program(fx, "OneDrive.exe", "/background"),
    );
    fx.seed_run(
        false,
        "Spotify",
        &program(fx, "Spotify.exe", "--autostart --minimized"),
    );
    fx.seed_run(
        false,
        "Discord",
        &program(fx, "Update.exe", "--processStart Discord.exe"),
    );
    fx.seed_run(false, "Microsoft Teams", &program(fx, "ms-teams.exe", ""));
    // A program that is gone: under the fixture, never created (a real
    // Steam may well be installed on the machine that takes the shots).
    let steam = fx.dir.join("uninstalled").join("Steam").join("steam.exe");
    fx.seed_run(false, "Steam", &format!("\"{}\" -silent", steam.display()));
    fx.seed_run(
        true,
        "RtkAudUService",
        &program(fx, "RtkAudUService64.exe", "-background"),
    );
    fx.seed_run_in(
        true,
        crate::startup::RUN32_KEY,
        "Logitech Download Assistant",
        &program(fx, "LogiLDA.exe", ""),
    );
    app.request_startup_scan();
    run_until_startup_scanned(&mut app, &ctx);
    for name in ["Spotify", "Discord"] {
        let id = startup_id(&app, name);
        app.startup_pending.insert(id, false);
    }
    app.start_startup_apply(&ctx);
    run_until_idle(&mut app, &ctx);

    // Environment variables: a Path with a missing folder and a %VAR%
    // entry, a few variables, the machine's; one variable added by an apply.
    let d = fx.dir.display().to_string();
    for folder in [
        r"Python312",
        r"Python312\Scripts",
        r".cargo\bin",
        r"jdk-21\bin",
    ] {
        std::fs::create_dir_all(fx.dir.join(folder)).unwrap();
    }
    fx.seed_env(false, "JAVA_HOME", 1, &format!(r"{d}\jdk-21"));
    fx.seed_env(
        false,
        "Path",
        2,
        &format!(
            r"{d}\Python312\Scripts\;{d}\Python312\;{d}\.cargo\bin;%JAVA_HOME%\bin;C:\Users\Ana\AppData\Local\Programs\Ollama"
        ),
    );
    fx.seed_env(false, "OneDrive", 1, r"C:\Users\Ana\OneDrive");
    fx.seed_env(false, "GOPATH", 1, r"C:\Users\Ana\go");
    fx.seed_env(false, "RUST_BACKTRACE", 1, "1");
    fx.seed_env(
        true,
        "Path",
        2,
        r"%SystemRoot%\system32;%SystemRoot%;%SystemRoot%\System32\Wbem;C:\Program Files\Git\cmd",
    );
    fx.seed_env(true, "SystemRoot", 1, r"C:\Windows");
    fx.seed_env(true, "ComSpec", 2, r"%SystemRoot%\system32\cmd.exe");
    fx.seed_env(true, "OS", 1, "Windows_NT");
    fx.seed_env(true, "NUMBER_OF_PROCESSORS", 1, "16");
    app.request_env_scan();
    run_until_env_scanned(&mut app, &ctx);
    app.env_pending.vars.insert(
        VarKey::New("editor".into()),
        VarEdit {
            original: None,
            wanted: Some(("EDITOR".into(), "code --wait".into())),
        },
    );
    app.start_env_apply(&ctx);
    if app.pending_confirm.is_some() {
        app.resolve_confirm(&ctx, true);
    }
    run_until_idle(&mut app, &ctx);
    assert!(fx.user_env("EDITOR").is_some(), "{}", app.last_notice());

    // Mouse & keyboard, visual effects, region formats: a change applied
    // on each, so History has their originals.
    app.request_mk_scan();
    run_until_mk_scanned(&mut app, &ctx);
    app.set_mk_wanted(SettingId::PointerSpeed, Wanted::Value(MkValue::Number(14)));
    app.set_mk_wanted(SettingId::WheelLines, Wanted::Value(MkValue::Number(5)));
    app.start_mk_apply(&ctx);
    run_until_idle(&mut app, &ctx);

    app.request_ve_scan();
    run_until_ve_scanned(&mut app, &ctx);
    app.set_ve_wanted(EffectId::MenuAnimation, VeValue::Flag(false));
    app.set_ve_wanted(EffectId::CursorShadow, VeValue::Flag(true));
    app.start_ve_apply(&ctx);
    run_until_idle(&mut app, &ctx);

    app.request_rf_scan();
    run_until_rf_scanned(&mut app, &ctx);
    app.set_rf_wanted(RegionId::ShortDate, "yyyy-MM-dd".into());
    app.start_rf_apply(&ctx);
    run_until_idle(&mut app, &ctx);

    // Accessibility keys: one shortcut turned off, so there is a snapshot
    // and a History row.
    app.request_ak_scan();
    run_until_ak_scanned(&mut app, &ctx);
    app.set_ak_wanted(AkId::StickyShortcut, AkValue::Flag(false));
    app.start_ak_apply(&ctx);
    run_until_idle(&mut app, &ctx);

    // User folders (spec 7.3): Downloads moved through an apply, so History
    // has its original. Scanned first: before a scan every row is locked
    // and nothing applies.
    let folders = fx.fake_folders();
    app.request_uf_scan();
    run_until_uf_scanned(&mut app, &ctx);
    folders.add_dir(r"D:\Downloads");
    app.set_uf_wanted(UfId::Downloads, UfChoice::Folder(r"D:\Downloads".into()));
    app.start_uf_apply(&ctx);
    app.resolve_confirm(&ctx, true);
    run_until_idle(&mut app, &ctx);
    // A seed that silently did nothing must fail loudly.
    assert_eq!(
        app.uf_store
            .original(&app.env.user_label, UfId::Downloads.key())
            .map(String::as_str),
        Some(r"C:\Users\Demo\Downloads"),
        "user folders not applied: {}",
        app.last_notice()
    );
    // Then, for the page: Pictures kept in OneDrive (locked, its folder
    // there), Videos in a folder that no longer exists, and two folders a
    // choice can point to.
    let in_onedrive = r"C:\Users\Demo\OneDrive\Pictures";
    folders.add_dir(in_onedrive);
    folders.put(UfId::Pictures, in_onedrive);
    let mut places = folders.places().expect("the fake's places");
    places.onedrive = vec![r"C:\Users\Demo\OneDrive".into()];
    folders.set_places(Ok(places));
    folders.put(UfId::Videos, r"E:\Videos");
    folders.add_dir(r"D:\Documents");
    folders.add_dir(r"D:\Desktop");

    assert!(
        app.history.len() >= 9,
        "History has {} entries: {}",
        app.history.len(),
        app.last_notice()
    );
    app.config.clone()
}

/// Id of the scanned startup app named `name`.
fn startup_id(app: &WinTuneApp, name: &str) -> String {
    let scan = app.startup_scan.as_ref().expect("startup scanned");
    scan.items
        .iter()
        .find(|i| i.name == name)
        .unwrap_or_else(|| panic!("{name} not scanned"))
        .id
        .clone()
}

/// Changes not applied yet, on the booted app: what a user would have
/// pending while browsing. Needs the startup scans done.
fn add_pending_changes(app: &mut WinTuneApp) {
    use crate::accessibility_keys::{AkId, AkValue};
    use crate::mouse_keyboard::{SettingId, SettingValue as MkValue, Wanted};
    use crate::region_formats::RegionId;
    use crate::user_folders::{UfChoice, UfId};
    use crate::visual_effects::{EffectId, SettingValue as VeValue};

    for id in ["hide_recent_files", "compact_mode", "start_more_pins"] {
        let tweak = crate::tweaks::find_tweak(id).expect("a catalog tweak");
        app.tweak_desired.insert(tweak.id, true);
    }
    let onedrive = startup_id(app, "OneDrive");
    app.startup_pending.insert(onedrive, false);
    let discord = startup_id(app, "Discord");
    app.startup_pending.insert(discord, true);
    app.env_pending.vars.insert(
        VarKey::Existing("gopath".into()),
        VarEdit {
            original: Some("GOPATH".into()),
            wanted: Some(("GOPATH".into(), r"D:\dev\go".into())),
        },
    );
    if let Some(path) = app.env_path_edit_mut() {
        path.add(r"C:\Program Files\nodejs\".into());
    }
    app.set_mk_wanted(SettingId::KeyRepeatDelay, Wanted::Value(MkValue::Number(0)));
    app.set_ve_wanted(EffectId::TooltipFade, VeValue::Flag(false));
    app.set_rf_wanted(RegionId::ShortTime, "H:mm".into());
    app.set_ak_wanted(AkId::ToggleShortcut, AkValue::Flag(false));
    app.set_uf_wanted(UfId::Documents, UfChoice::Folder(r"D:\Documents".into()));
}

#[derive(Default)]
struct Outcome {
    /// Saved files with their pixel size and how many distinct colours a
    /// sample of their pixels has.
    saved: Vec<(PathBuf, [usize; 2], usize)>,
    errors: Vec<String>,
    pixels_per_point: f32,
    notes: Vec<String>,
}

enum Phase {
    /// Waiting for the scans the boot asked for.
    Boot {
        since: Instant,
        frames: u32,
    },
    /// Set up the next scenario.
    Setup,
    /// Waiting for the layout and the scans to settle.
    Settle {
        started: Instant,
        since: Instant,
        frames: u32,
    },
    /// Screenshot asked for, waiting for its event.
    Capture {
        since: Instant,
    },
    Done,
}

/// The mouse-wheel scroll of `Extra::ScrolledToEnd`, fed to the window as
/// input events.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Scroll {
    /// No scroll for this shot, or it is over.
    Idle,
    /// Waiting for the page to settle (scan done, size reached) first: a
    /// page still loading has nothing to scroll.
    Waiting,
    /// The wheel turns, the pointer over the page, since then.
    Turning(Instant),
}

/// The eframe app: the real `WinTuneApp`, driven through the scenarios.
struct Driver {
    app: WinTuneApp,
    shots: Vec<Shot>,
    next: usize,
    phase: Phase,
    scroll: Scroll,
    out_dir: PathBuf,
    outcome: Arc<Mutex<Outcome>>,
}

/// Whether the window has the `size` of a shot.
fn size_ok(ctx: &egui::Context, size: [f32; 2]) -> bool {
    (ctx.screen_rect().size() - egui::Vec2::from(size)).length() < 1.0
}

/// Frames and time a page gets to settle before its screenshot.
const SETTLE_FRAMES: u32 = 10;
const SETTLE_TIME: Duration = Duration::from_millis(600);
/// How long the wheel turns for `Extra::ScrolledToEnd`, and by how much a
/// frame: far more than any page is tall, so it ends at the bottom.
const SCROLL_TIME: Duration = Duration::from_millis(800);
const SCROLL_STEP: f32 = 400.0;
/// A page that never settles (window size refused, scan stuck) is shot
/// anyway after this, with a note.
const SETTLE_LIMIT: Duration = Duration::from_secs(15);

impl Driver {
    fn step(&mut self, ctx: &egui::Context) {
        match self.phase {
            Phase::Boot {
                since,
                ref mut frames,
            } => {
                *frames += 1;
                let ready = !busy(&self.app) && *frames > 3;
                if ready || since.elapsed() > SETTLE_LIMIT {
                    if !ready {
                        self.note("the boot scans never finished".into());
                    }
                    add_pending_changes(&mut self.app);
                    self.outcome.lock().unwrap().pixels_per_point = ctx.pixels_per_point();
                    self.phase = Phase::Setup;
                }
            }
            Phase::Setup => {
                let Some(shot) = self.shots.get(self.next).cloned() else {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    self.phase = Phase::Done;
                    return;
                };
                self.setup(ctx, &shot);
                let now = Instant::now();
                self.phase = Phase::Settle {
                    started: now,
                    since: now,
                    frames: 0,
                };
            }
            Phase::Settle {
                started,
                ref mut since,
                ref mut frames,
            } => {
                let size_ok = size_ok(ctx, self.shots[self.next].size);
                if size_ok && !busy(&self.app) && self.scroll == Scroll::Idle {
                    *frames += 1;
                } else {
                    *frames = 0;
                    *since = Instant::now();
                }
                let settled = *frames >= SETTLE_FRAMES && since.elapsed() >= SETTLE_TIME;
                let late = started.elapsed() > SETTLE_LIMIT;
                if settled || late {
                    if !settled {
                        let file = self.shots[self.next].file.clone();
                        let size = ctx.screen_rect().size();
                        self.note(format!(
                            "{file}: shot before settling (window {}x{} pt, busy {})",
                            size.x,
                            size.y,
                            busy(&self.app)
                        ));
                    }
                    if !settled && self.scroll != Scroll::Idle {
                        // Let the next frame send PointerGone and go idle.
                        let expired = Instant::now()
                            .checked_sub(SCROLL_TIME)
                            .unwrap_or_else(Instant::now);
                        self.scroll = Scroll::Turning(expired);
                    }
                    ctx.send_viewport_cmd(ViewportCommand::Screenshot);
                    self.phase = Phase::Capture {
                        since: Instant::now(),
                    };
                }
            }
            Phase::Capture { since } => {
                let image = ctx.input(|i| {
                    i.raw.events.iter().find_map(|e| match e {
                        egui::Event::Screenshot { image, .. } => Some(image.clone()),
                        _ => None,
                    })
                });
                if let Some(image) = image {
                    self.save(&image);
                    self.next += 1;
                    self.phase = Phase::Setup;
                } else if since.elapsed() > Duration::from_secs(5) {
                    let file = self.shots[self.next].file.clone();
                    self.outcome
                        .lock()
                        .unwrap()
                        .errors
                        .push(format!("{file}: no screenshot event"));
                    self.next += 1;
                    self.phase = Phase::Setup;
                }
            }
            Phase::Done => {}
        }
    }

    fn note(&self, text: String) {
        self.outcome.lock().unwrap().notes.push(text);
    }

    /// Turns the mouse wheel over the page for `Extra::ScrolledToEnd`, once
    /// the page has settled, then takes the pointer away so no row shows
    /// hovered or a tooltip. Settling counts only after that.
    fn feed_scroll(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if self.scroll == Scroll::Waiting
            && matches!(self.phase, Phase::Settle { .. })
            && size_ok(ctx, self.shots[self.next].size)
            && !busy(&self.app)
        {
            self.scroll = Scroll::Turning(Instant::now());
        }
        let Scroll::Turning(since) = self.scroll else {
            return;
        };
        if since.elapsed() < SCROLL_TIME {
            // Right of the nav, between the page header and the action bar.
            let screen = ctx.screen_rect();
            let over_page = screen.min + screen.size() * egui::vec2(0.6, 0.6);
            raw_input.events.push(egui::Event::PointerMoved(over_page));
            raw_input.events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -SCROLL_STEP),
                modifiers: egui::Modifiers::NONE,
            });
        } else {
            raw_input.events.push(egui::Event::PointerGone);
            self.scroll = Scroll::Idle;
        }
    }

    /// Language, theme, size and page of `shot`, through the app's own
    /// paths; the extras of the previous shot are taken away first.
    fn setup(&mut self, ctx: &egui::Context, shot: &Shot) {
        use crate::accessibility_keys::{AkId, AkValue};
        use crate::region_formats::RegionId;
        use crate::user_folders::{UfChoice, UfId};
        self.scroll = if shot.extra == Extra::ScrolledToEnd {
            Scroll::Waiting
        } else {
            Scroll::Idle
        };
        let app = &mut self.app;
        app.pending_confirm = None;
        app.ak_pending.remove(&AkId::FilterKeys);
        app.uf_pending.remove(&UfId::Desktop);
        app.toasts = kit::Toasts::default();
        app.rf_custom_open.remove(&RegionId::LongDate);
        app.rf_pending.remove(&RegionId::LongDate);
        app.rf_search.clear();

        app.set_language(shot.lang);
        app.set_theme(ctx, shot.theme);
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::Vec2::from(shot.size)));
        app.open_page(shot.page);
        match shot.extra {
            // The wheel turns in `feed_scroll`, once the page has settled.
            Extra::Plain | Extra::ScrolledToEnd => {}
            Extra::CustomRow => {
                app.open_rf_custom(RegionId::LongDate);
                app.set_rf_wanted(RegionId::LongDate, "ddd d MMM yyyy".into());
                // Searched for, so the row is in view above the action bar.
                app.rf_search = "Long date".into();
            }
            Extra::FilterKeysConfirm => {
                app.set_ak_wanted(AkId::FilterKeys, AkValue::Flag(true));
                app.start_ak_apply(ctx);
                if app.pending_confirm.is_none() {
                    self.note(format!("{}: no confirmation opened", shot.file));
                }
            }
            Extra::Toast => {
                let report = OperationReport {
                    succeeded: vec!["show_extensions".into(), "show_hidden".into()],
                    ..Default::default()
                };
                app.show_report(ReportKind::AppliedTweaks, &report);
            }
            Extra::Confirm => {
                app.request_restore_all_rules();
                if app.pending_confirm.is_none() {
                    self.note(format!("{}: no confirmation opened", shot.file));
                }
            }
            Extra::UserFoldersConfirm => {
                app.set_uf_wanted(UfId::Desktop, UfChoice::Folder(r"D:\Desktop".into()));
                app.start_uf_apply(ctx);
                if app.pending_confirm.is_none() {
                    self.note(format!("{}: no confirmation opened", shot.file));
                }
            }
        }
    }

    fn save(&mut self, image: &egui::ColorImage) {
        let shot = &self.shots[self.next];
        let [w, h] = image.size;
        let rgb: Vec<u8> = image
            .pixels
            .iter()
            .flat_map(|c| [c.r(), c.g(), c.b()])
            .collect();
        let colours: std::collections::HashSet<[u8; 3]> = rgb
            .chunks(3)
            .step_by(7)
            .map(|p| [p[0], p[1], p[2]])
            .collect();
        let path = self.out_dir.join(&shot.file);
        let bytes = png::encode_rgb(w as u32, h as u32, &rgb);
        let mut outcome = self.outcome.lock().unwrap();
        match std::fs::write(&path, bytes) {
            Ok(()) => outcome.saved.push((path, [w, h], colours.len())),
            Err(e) => outcome
                .errors
                .push(format!("{}: cannot write: {e}", path.display())),
        }
    }
}

impl eframe::App for Driver {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.feed_scroll(ctx, raw_input);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.app.ui(ctx);
        self.step(ctx);
        ctx.request_repaint();
    }
}

/// `%WINTUNE_SHOTS_DIR%`, else `target\screenshots`; created, and emptied
/// of the files of an earlier run (`nn-*.png`).
fn shots_dir() -> PathBuf {
    let dir = std::env::var_os("WINTUNE_SHOTS_DIR")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("target/screenshots"));
    std::fs::create_dir_all(&dir).expect("create the screenshots folder");
    for entry in std::fs::read_dir(&dir)
        .expect("read the screenshots folder")
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        let numbered = name.len() > 3
            && name.as_bytes()[..2].iter().all(u8::is_ascii_digit)
            && name.as_bytes()[2] == b'-';
        if numbered && name.ends_with(".png") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    dir
}

/// P19: the four plain variants of the page, and apart from them the one
/// Filter Keys confirmation shot (a plain `accessibility-keys-*` prefix
/// count would also take the end-of-page shot).
#[test]
fn the_scenarios_include_the_filter_keys_confirm() {
    let shots = scenarios();
    let plain = shots
        .iter()
        .filter(|s| s.page == ActiveTab::AccessibilityKeys && s.extra == Extra::Plain)
        .count();
    assert_eq!(plain, 4);
    let confirm: Vec<&Shot> = shots
        .iter()
        .filter(|s| {
            s.file
                .ends_with("-accessibility-keys-en-light-filter-keys-confirm.png")
        })
        .collect();
    assert_eq!(confirm.len(), 1, "{confirm:?}");
    assert_eq!(confirm[0].extra, Extra::FilterKeysConfirm);
    assert_eq!(confirm[0].page, ActiveTab::AccessibilityKeys);
}

/// Spec 7.3: the four plain variants of the User folders page, and apart
/// from them the one Apply confirmation shot.
#[test]
fn the_scenarios_include_the_user_folders_confirm() {
    let shots = scenarios();
    let plain = shots
        .iter()
        .filter(|s| s.page == ActiveTab::UserFolders && s.extra == Extra::Plain)
        .count();
    assert_eq!(plain, 4);
    let confirm: Vec<&Shot> = shots
        .iter()
        .filter(|s| {
            s.file
                .ends_with("-user-folders-en-light-user-folders-confirm.png")
        })
        .collect();
    assert_eq!(confirm.len(), 1, "{confirm:?}");
    assert_eq!(confirm[0].extra, Extra::UserFoldersConfirm);
    assert_eq!(confirm[0].page, ActiveTab::UserFolders);
    assert_eq!(confirm[0].theme, ThemeMode::Light);
    assert_eq!(confirm[0].lang, "en");
    assert_eq!(confirm[0].size, WINDOW_SIZE);
}

/// One en-light shot of the end of the Accessibility keys page (the Mouse
/// Keys sliders, the Num Lock row and the notification-time dropdown sit
/// below the fold). It is the last shot of that page, so its scroll never
/// shows in another one.
#[test]
fn the_scenarios_include_the_end_of_the_accessibility_keys_page() {
    let shots = scenarios();
    let ak: Vec<&Shot> = shots
        .iter()
        .filter(|s| s.page == ActiveTab::AccessibilityKeys)
        .collect();
    let end: Vec<&&Shot> = ak
        .iter()
        .filter(|s| s.extra == Extra::ScrolledToEnd)
        .collect();
    assert_eq!(end.len(), 1, "{end:?}");
    let end = end[0];
    assert!(
        end.file
            .ends_with("-accessibility-keys-en-light-end-of-page.png"),
        "{}",
        end.file
    );
    assert_eq!(end.theme, ThemeMode::Light);
    assert_eq!(end.lang, "en");
    assert_eq!(end.size, WINDOW_SIZE);
    assert_eq!(ak.last().map(|s| s.extra), Some(Extra::ScrolledToEnd));
    // Nothing is captured after it, so its scroll cannot leak.
    assert_eq!(shots.last().map(|s| s.extra), Some(Extra::ScrolledToEnd));
}

/// Captures every page (see the module doc). Opens a real window for about
/// a minute.
#[test]
#[ignore = "opens a window; run on purpose: cargo test --locked capture_every_page -- --ignored --test-threads=1"]
fn capture_every_page() {
    let started = Instant::now();
    let out_dir = shots_dir();
    let fx = TempIcons::new(&ICONS);
    let config = seed(&fx);
    let env = fx.env();
    let shots = scenarios();
    let expected = shots.len();
    let outcome = Arc::new(Mutex::new(Outcome::default()));

    let mut options = super::native_options();
    options.event_loop_builder = Some(Box::new(|builder| {
        use winit::platform::windows::EventLoopBuilderExtWindows;
        builder.with_any_thread(true);
    }));
    let driver_outcome = outcome.clone();
    let driver_dir = out_dir.clone();
    eframe::run_native(
        "WinTune",
        options,
        Box::new(move |cc| {
            let app = WinTuneApp::boot(cc, config, None, false, env);
            Ok(Box::new(Driver {
                app,
                shots,
                next: 0,
                phase: Phase::Boot {
                    since: Instant::now(),
                    frames: 0,
                },
                scroll: Scroll::Idle,
                out_dir: driver_dir,
                outcome: driver_outcome,
            }))
        }),
    )
    .expect("the window could not run");

    let outcome = outcome.lock().unwrap();
    let ppp = outcome.pixels_per_point;
    // Written past the test harness's capture, so it shows without
    // --nocapture.
    let mut out = std::io::stdout().lock();
    let _ = writeln!(
        out,
        "\nscreenshots: {} files in {} ({:.1} s, {} px per point)",
        outcome.saved.len(),
        out_dir.display(),
        started.elapsed().as_secs_f64(),
        ppp
    );
    for note in &outcome.notes {
        let _ = writeln!(out, "  note: {note}");
    }
    drop(out);

    assert!(outcome.errors.is_empty(), "{:#?}", outcome.errors);
    assert_eq!(outcome.saved.len(), expected, "{:#?}", outcome.saved);
    for (path, size, colours) in &outcome.saved {
        assert!(
            *colours > 16,
            "{} looks blank ({colours} colours)",
            path.display()
        );
        assert!(
            size[0] > 0 && size[1] > 0,
            "{}: empty image",
            path.display()
        );
    }
}

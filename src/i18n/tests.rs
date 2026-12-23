use super::*;
use std::collections::BTreeSet;

#[test]
fn resx_values_are_decoded_and_comments_ignored() {
    let xml = r#"<root><data name="a" xml:space="preserve"><value>Tom &amp; Jerry &lt;3</value><comment>ignored</comment></data>
<data name="b"><value>line 1
line 2</value></data></root>"#;
    let map = parse_resx(xml).unwrap();
    assert_eq!(map["a"], "Tom & Jerry <3");
    assert_eq!(map["b"], "line 1\nline 2");
    assert_eq!(map.len(), 2);
}

#[test]
fn crlf_in_resx_values_is_normalised_to_lf() {
    let xml = "<root><data name=\"a\"><value>line 1\r\nline 2\rline 3</value></data></root>";
    assert_eq!(parse_resx(xml).unwrap()["a"], "line 1\nline 2\nline 3");
}

#[test]
fn malformed_resx_is_an_error_not_a_panic() {
    assert!(parse_resx("<root><data name=\"a\"><value>x</data>").is_err());
}

#[test]
fn a_key_missing_in_french_falls_back_to_english_and_unknown_keys_show_themselves() {
    let tr = Tr::with_catalogs(
        "fr",
        &[
            (
                "en",
                "<root><data name=\"only.en\"><value>Hello</value></data></root>",
            ),
            ("fr", "<root/>"),
        ],
    );
    assert_eq!(tr.t("only.en"), "Hello");
    assert_eq!(tr.t("no.such.key"), "no.such.key");
}

#[test]
fn placeholders_are_filled_and_never_panic() {
    let tr = Tr::with_catalogs(
        "en",
        &[(
            "en",
            r#"<root>
<data name="two"><value>{0} of {1}</value></data>
<data name="braces"><value>{{literal}} {0}</value></data>
<data name="extra"><value>{0} and {2}</value></data>
<data name="stray"><value>oops { here</value></data></root>"#,
        )],
    );
    assert_eq!(tr.t_args("two", &[&3, &13]), "3 of 13");
    assert_eq!(tr.t_args("braces", &[&"x"]), "{literal} x");
    assert_eq!(tr.t_args("extra", &[&"a"]), "a and "); // missing argument: empty
    assert_eq!(tr.t_args("stray", &[]), "oops { here"); // unmatched brace kept verbatim
}

#[test]
fn unknown_language_codes_give_english() {
    assert_eq!(Tr::new("de").code(), "en");
    assert_eq!(Tr::new("fr").code(), "fr");
}

#[test]
fn shipped_languages_are_listed_with_their_own_names() {
    let langs = Tr::languages();
    assert_eq!(langs[0], ("en", "English".to_string()));
    assert!(langs.contains(&("fr", "Français".to_string())));
    assert!(langs.iter().any(|(code, _)| *code == "en"), "no English");
}

fn placeholder_set(s: &str) -> BTreeSet<usize> {
    let re = regex::Regex::new(r"\{(\d+)\}").unwrap();
    let cleaned = s.replace("{{", "").replace("}}", "");
    re.captures_iter(&cleaned)
        .map(|c| c[1].parse().unwrap())
        .collect()
}

#[test]
fn shipped_translations_have_no_orphan_keys() {
    let en = keys_of("en").expect("English catalog");
    for (code, _) in Tr::languages() {
        for key in keys_of(code).unwrap().keys() {
            assert!(
                en.contains_key(key),
                "{code}: key {key:?} is not in English"
            );
        }
    }
}

#[test]
fn shipped_translations_are_complete() {
    let en = keys_of("en").expect("English catalog");
    for (code, _) in Tr::languages() {
        if code == "en" {
            continue;
        }
        let own = keys_of(code).unwrap_or_else(|| panic!("{code} catalog"));
        let missing: Vec<_> = en.keys().filter(|k| !own.contains_key(*k)).collect();
        assert!(missing.is_empty(), "keys missing in {code}: {missing:?}");
    }
}

#[test]
fn shipped_translations_use_the_same_placeholders_as_english() {
    let en = keys_of("en").expect("English catalog");
    for (code, _) in Tr::languages() {
        for (key, value) in keys_of(code).unwrap() {
            if let Some(reference) = en.get(key) {
                assert_eq!(
                    placeholder_set(value),
                    placeholder_set(reference),
                    "{code}: placeholders of {key:?} differ from English"
                );
            }
        }
    }
}

#[test]
fn every_engine_message_translates_in_every_shipped_language() {
    use super::messages::{custom_reason, drift_reason, rule_problem};
    use crate::associations::{DriftField, DriftReason, RuleProblem};
    use crate::tweaks::CustomReason;

    let s = |x: &str| x.to_string();
    // (message builder, sample arguments it must contain)
    type Case = (Box<dyn Fn(Tr) -> String>, Vec<&'static str>, String);
    let mut cases: Vec<Case> = Vec::new();
    let mut problem = |p: RuleProblem, args: Vec<&'static str>| {
        let shown = p.to_string();
        cases.push((Box::new(move |tr| rule_problem(tr, &p)), args, shown));
    };
    problem(
        RuleProblem::InvalidExtension { ext: s("EXT1") },
        vec!["EXT1"],
    );
    problem(
        RuleProblem::ReservedExtension { ext: s("EXT2") },
        vec!["EXT2"],
    );
    problem(
        RuleProblem::InvalidProgId { prog_id: s("PID1") },
        vec!["PID1"],
    );
    problem(
        RuleProblem::ReservedProgId {
            prog_id: s("PID2"),
            suggestion: s("SUG2"),
        },
        vec!["PID2", "SUG2"],
    );
    problem(
        RuleProblem::DuplicateExtension { ext: s("EXT3") },
        vec!["EXT3"],
    );
    problem(
        RuleProblem::SharedProgId { prog_id: s("PID3") },
        vec!["PID3"],
    );
    let mut drift = |r: DriftReason, args: Vec<&'static str>| {
        let shown = r.to_string();
        cases.push((Box::new(move |tr| drift_reason(tr, &r)), args, shown));
    };
    drift(
        DriftReason::DefaultChanged {
            ext: s("EXT4"),
            found: s("FOUND4"),
            expected: s("EXP4"),
        },
        vec!["EXT4", "FOUND4", "EXP4"],
    );
    drift(
        DriftReason::DefaultMissing {
            ext: s("EXT5"),
            expected: s("EXP5"),
        },
        vec!["EXT5", "EXP5"],
    );
    drift(
        DriftReason::ProgIdMissing { prog_id: s("PID5") },
        vec!["PID5"],
    );
    for field in [
        DriftField::Description,
        DriftField::Icon,
        DriftField::OpenCommand,
    ] {
        drift(
            DriftReason::ValueDiffers {
                field,
                expected: s("EXP6"),
                found: s("FOUND6"),
            },
            vec!["EXP6", "FOUND6"],
        );
    }
    drift(
        DriftReason::UserChoice {
            choice: s("CHOICE7"),
            user: s("USER7"),
            ext: s("EXT7"),
            prog_id: s("PID7"),
        },
        vec!["CHOICE7", "USER7", "EXT7", "PID7"],
    );
    drift(
        DriftReason::UserOverride {
            user: s("USER8"),
            ext: s("EXT8"),
            prog_id: s("PID8"),
        },
        vec!["USER8", "EXT8", "PID8"],
    );
    let mut custom = |c: CustomReason, args: Vec<&'static str>| {
        // The one exception: the engine's "unreadable: <os error>" is shown
        // as a translated summary followed by the raw detail (UI redesign PR
        // 4 ruling; the engine stays untouched).
        let shown = match &c {
            CustomReason::Unreadable(e) => format!("Can't read this setting: {e}"),
            _ => c.to_string(),
        };
        cases.push((Box::new(move |tr| custom_reason(tr, &c)), args, shown));
    };
    custom(
        CustomReason::UnexpectedValue {
            name: s("NAME9"),
            value: 4242,
        },
        vec!["NAME9", "4242"],
    );
    custom(
        CustomReason::UnexpectedType { name: s("NAME10") },
        vec!["NAME10"],
    );
    custom(CustomReason::Unreadable(s("WHY11")), vec!["WHY11"]);
    // Load errors: `Display` keeps the historical English sentences (logs,
    // reports), the UI has its own wording (UI redesign PR 6 ruling). Both
    // carry the path and the raw detail.
    let mut load = |e: crate::persist::LoadError, args: Vec<&'static str>, shown: &str| {
        for a in &args {
            assert!(e.to_string().contains(a), "Display lacks {a:?}");
        }
        let shown = shown.to_string();
        cases.push((
            Box::new(move |tr| super::messages::load_error(tr, &e)),
            args,
            shown,
        ));
    };
    load(
        crate::persist::LoadError::Corrupt {
            path: "PATH12".into(),
            detail: s("WHY12"),
        },
        vec!["PATH12", "WHY12"],
        "PATH12 can't be read (WHY12). It was left untouched: fix or move it before applying changes.",
    );
    load(
        crate::persist::LoadError::Unreadable {
            path: "PATH13".into(),
            detail: s("WHY13"),
        },
        vec!["PATH13", "WHY13"],
        "Can't read PATH13: WHY13",
    );

    for (code, _) in Tr::languages() {
        let tr = Tr::new(code);
        for (build, args, shown) in &cases {
            let text = build(tr);
            assert!(!text.is_empty(), "{code}: empty message");
            if code == "en" {
                assert_eq!(
                    &text, shown,
                    "English .resx must equal the expected English"
                );
            }
            assert!(
                !text.contains('{'),
                "{code}: unfilled placeholder in {text:?}"
            );
            assert!(
                !text.contains('.') || text.contains(' '),
                "{code}: looks like a bare key: {text:?}"
            );
            for a in args {
                assert!(text.contains(a), "{code}: {text:?} lacks {a:?}");
            }
        }
    }
}

fn collect_rs(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "i18n") {
                continue;
            }
            collect_rs(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn every_context_menu_message_translates_in_every_shipped_language() {
    use super::messages::{
        entry_problem, entry_status, existing_state, history_module, locked, place_name,
        rename_problem,
    };
    use crate::context_menu::{
        EntryProblem, EntryStatus, ExistingState, Locked, Place, RenameProblem,
    };

    let problems = [
        EntryProblem::EmptyLabel,
        EntryProblem::LabelTooLong,
        EntryProblem::NoPlace,
        EntryProblem::ProgramNotFound,
        EntryProblem::IconNotFound,
        EntryProblem::DuplicateLabel(Place::Background),
        EntryProblem::ShellOnFiles,
    ];
    let statuses = [
        EntryStatus::Applied,
        EntryStatus::NotApplied,
        EntryStatus::Changed(vec![Place::Drive]),
    ];
    for (code, _) in Tr::languages() {
        let tr = Tr::new(code);
        let mut texts: Vec<String> = problems.iter().map(|p| entry_problem(tr, p)).collect();
        texts.extend(statuses.iter().map(|s| entry_status(tr, s)));
        texts.extend(Place::ALL.iter().map(|p| place_name(tr, *p)));
        texts.push(history_module(tr, "Context menu"));
        texts.extend(
            [
                ExistingState::Shown,
                ExistingState::HiddenByWinTune,
                ExistingState::HiddenElsewhere,
            ]
            .map(|s| existing_state(tr, s)),
        );
        texts.push(locked(tr, &Locked::MachineWide));
        let unreadable = locked(tr, &Locked::Unreadable("WHY14".into()));
        assert!(unreadable.contains("WHY14"), "{code}: {unreadable:?}");
        texts.push(unreadable);
        // A rename problem reads like the same problem of an added entry.
        for (rename, entry) in [
            (RenameProblem::Empty, EntryProblem::EmptyLabel),
            (RenameProblem::TooLong, EntryProblem::LabelTooLong),
            (RenameProblem::LeadingAt, EntryProblem::LeadingAt),
        ] {
            assert_eq!(rename_problem(tr, &rename), entry_problem(tr, &entry));
        }
        let unique: BTreeSet<&String> = texts.iter().collect();
        for text in &texts {
            assert!(!text.is_empty() && !text.contains('{'), "{code}: {text:?}");
            assert!(
                !text.contains('.') || text.contains(' '),
                "{code}: looks like a bare key: {text:?}"
            );
        }
        assert!(unique.len() >= texts.len() - 1, "{code}: {texts:?}");
        let duplicate = entry_problem(tr, &EntryProblem::DuplicateLabel(Place::Background));
        assert!(duplicate.contains(&place_name(tr, Place::Background)));
    }
}

#[test]
fn every_startup_message_translates_in_every_shipped_language() {
    use super::messages::{history_module, startup_lock, startup_source, startup_state};
    use crate::startup::{Source, StartupLock, StartupState};

    let en = Tr::english();
    for (code, _) in Tr::languages() {
        let tr = Tr::new(code);
        let mut texts: Vec<String> = [
            StartupState::On,
            StartupState::Off,
            StartupState::OffElsewhere,
        ]
        .map(|s| startup_state(tr, s))
        .into();
        for lock in [
            StartupLock::UnknownShape,
            StartupLock::OffForEveryone,
            StartupLock::AllUsersOnly,
        ] {
            texts.push(startup_lock(tr, &lock));
        }
        let unreadable = startup_lock(tr, &StartupLock::Unreadable("X".into()));
        assert!(unreadable.contains('X'), "{code}: {unreadable:?}");
        texts.push(unreadable);
        texts.extend(Source::ALL.map(|s| startup_source(tr, s)));
        // An unmapped label passes through unchanged, so compare with the key.
        let module = history_module(tr, "Startup apps");
        assert_eq!(module, tr.t("history.module.startup"), "{code}");
        assert_ne!(module, "history.module.startup", "{code}");
        texts.push(module);

        let unique: BTreeSet<&String> = texts.iter().collect();
        assert_eq!(unique.len(), texts.len(), "{code}: duplicates in {texts:?}");
        for text in &texts {
            assert!(!text.is_empty() && !text.contains('{'), "{code}: {text:?}");
            assert!(
                !text.starts_with("startup.") && !text.starts_with("history."),
                "{code}: looks like a bare key: {text:?}"
            );
        }
    }
    assert_eq!(
        startup_state(en, StartupState::Off),
        "Turned off by WinTune"
    );
    assert_eq!(
        history_module(Tr::new("fr"), "Startup apps"),
        "Applications au d\u{e9}marrage"
    );
}

#[test]
fn every_environment_message_translates_in_every_shipped_language() {
    use super::messages::{env_problem, env_warning, history_module};
    use crate::environment::{EnvProblem, EnvWarning};

    let named = |make: fn(String) -> EnvProblem| make("X".to_string());
    for (code, _) in Tr::languages() {
        let tr = Tr::new(code);
        let mut texts: Vec<String> = [
            EnvProblem::EmptyName,
            EnvProblem::NameHasEquals,
            EnvProblem::NameHasNul,
            EnvProblem::NameTooLong,
            EnvProblem::PathName,
            EnvProblem::EmptyValue,
            EnvProblem::ValueTooLong,
            EnvProblem::ValueHasNul,
            EnvProblem::EmptyEntry,
            EnvProblem::EntryHasSemicolon,
        ]
        .iter()
        .map(|p| env_problem(tr, p))
        .collect();
        for problem in [
            named(EnvProblem::NameTaken),
            named(EnvProblem::Gone),
            named(EnvProblem::NotText),
            named(EnvProblem::Twice),
            named(EnvProblem::ChangedSinceScan),
        ] {
            let text = env_problem(tr, &problem);
            assert!(text.contains('X'), "{code}: {text:?}");
            texts.push(text);
        }
        let removes = env_warning(tr, &EnvWarning::Removes("X".into()));
        assert!(removes.contains('X'), "{code}: {removes:?}");
        let long = env_warning(tr, &EnvWarning::PathTooLong(9000));
        assert!(long.contains("9000"), "{code}: {long:?}");
        texts.extend([
            removes,
            long,
            env_warning(tr, &EnvWarning::PathChangedElsewhere),
        ]);
        // An unmapped label passes through unchanged, so compare with the key.
        let module = history_module(tr, "Environment variables");
        assert_eq!(module, tr.t("history.module.environment"), "{code}");
        assert_ne!(module, "history.module.environment", "{code}");
        texts.push(module);

        let unique: BTreeSet<&String> = texts.iter().collect();
        assert_eq!(unique.len(), texts.len(), "{code}: duplicates in {texts:?}");
        for text in &texts {
            assert!(!text.is_empty() && !text.contains('{'), "{code}: {text:?}");
            assert!(
                !text.starts_with("env.") && !text.starts_with("history."),
                "{code}: looks like a bare key: {text:?}"
            );
        }
    }
    assert_eq!(
        history_module(Tr::new("fr"), "Environment variables"),
        "Variables d'environnement"
    );
}

#[test]
fn every_mouse_keyboard_message_translates_in_every_shipped_language() {
    use super::messages::{
        history_module, mk_description, mk_failure, mk_issue, mk_problem, mk_section, mk_title,
        mk_value,
    };
    use crate::mouse_keyboard::SettingId::*;
    use crate::mouse_keyboard::SettingValue::*;
    use crate::mouse_keyboard::{
        MkFailure, MkIssue, MkProblem, Section, SettingId, WHEEL_PAGESCROLL,
    };

    for (code, _) in Tr::languages() {
        let tr = Tr::new(code);
        let titles: Vec<String> = SettingId::ALL.map(|id| mk_title(tr, id)).into();
        let unique: BTreeSet<&String> = titles.iter().collect();
        assert_eq!(unique.len(), 18, "{code}: {titles:?}");
        let speed = mk_title(tr, PointerSpeed);
        let mut texts = titles.clone();
        texts.extend(Section::ALL.map(|s| mk_section(tr, s)));
        let descriptions: Vec<String> = SettingId::ALL
            .iter()
            .filter_map(|&id| mk_description(tr, id))
            .collect();
        assert_eq!(descriptions.len(), 7, "{code}: {descriptions:?}");
        texts.extend(descriptions);

        // Each issue text, with the arguments it must show.
        let problems: [(MkProblem, Vec<&str>); 8] = [
            (MkProblem::OutOfRange(PointerSpeed), vec![&speed]),
            (MkProblem::UnknownSetting("X".into()), vec!["X"]),
            (
                MkProblem::Unreadable {
                    id: PointerSpeed,
                    code: 5,
                },
                vec![&speed, "5"],
            ),
            (
                MkProblem::WrongAccount {
                    process: "X".into(),
                    session: "Y".into(),
                },
                vec!["X", "Y"],
            ),
            (MkProblem::AccountUnknown("X".into()), vec!["X"]),
            (MkProblem::NotSaved("X".into()), vec!["X"]),
            (MkProblem::NoOriginal("X".into()), vec!["X"]),
            (MkProblem::NoOriginal("pointer_speed".into()), vec![&speed]),
        ];
        for (problem, args) in problems {
            let text = mk_problem(tr, &problem);
            for arg in args {
                assert!(text.contains(arg), "{code}: {arg:?} not in {text:?}");
            }
            assert_eq!(mk_issue(tr, &MkIssue::Problem(problem)), text);
            texts.push(text);
        }
        let failures: [(MkFailure, Vec<&str>); 4] = [
            (
                MkFailure::SetFailed {
                    id: PointerSpeed,
                    code: 5,
                },
                vec![&speed, "5"],
            ),
            (
                MkFailure::Mismatch {
                    id: PointerSpeed,
                    wanted: Number(14),
                    read: Number(10),
                },
                vec![&speed, "14", "10"],
            ),
            (
                MkFailure::Unverified {
                    id: PointerSpeed,
                    code: 5,
                },
                vec![&speed, "5"],
            ),
            (MkFailure::StoreNotSaved("X".into()), vec!["X"]),
        ];
        for (failure, args) in failures {
            let text = mk_failure(tr, &failure);
            for arg in args {
                assert!(text.contains(arg), "{code}: {arg:?} not in {text:?}");
            }
            assert_eq!(mk_issue(tr, &MkIssue::Failure(failure)), text);
            texts.push(text);
        }

        // Values, as on the page.
        assert_eq!(
            mk_value(tr, Some(WheelLines), &Number(WHEEL_PAGESCROLL)),
            tr.t("mk.value.one_screen")
        );
        assert_eq!(
            mk_value(tr, Some(WheelLines), &Number(0)),
            tr.t("mk.value.no_scroll")
        );
        let ms = mk_value(tr, Some(DoubleClickTime), &Number(500));
        assert!(ms.contains("500"), "{code}: {ms:?}");
        assert_ne!(ms, "500", "{code}");
        assert_eq!(
            mk_value(tr, Some(PointerPrecision), &Mouse([6, 10, 1])),
            "{6, 10, 1}"
        );
        let (on, off) = (tr.t("mk.value.on"), tr.t("mk.value.off"));
        assert_eq!(mk_value(tr, None, &Flag(true)), on);
        assert_eq!(mk_value(tr, Some(SwapButtons), &Flag(false)), off);
        assert_eq!(mk_value(tr, Some(PointerTrails), &Number(1)), off);
        assert_eq!(mk_value(tr, Some(PointerTrails), &Number(5)), "5");
        assert_eq!(mk_value(tr, Some(ScrollInactive), &Number(0)), off);
        assert_eq!(mk_value(tr, Some(ScrollInactive), &Number(2)), on);
        assert_eq!(mk_value(tr, Some(PointerSpeed), &Number(10)), "10");
        assert_eq!(mk_value(tr, None, &Number(500)), "500");
        texts.extend([
            on,
            off,
            ms,
            mk_value(tr, Some(WheelLines), &Number(WHEEL_PAGESCROLL)),
            mk_value(tr, Some(WheelLines), &Number(0)),
        ]);

        // An unmapped label passes through unchanged, so compare with the key.
        let module = history_module(tr, "Mouse & keyboard");
        assert_eq!(module, tr.t("history.module.mouse_keyboard"), "{code}");
        assert_ne!(module, "history.module.mouse_keyboard", "{code}");
        texts.push(module);

        for text in &texts {
            assert!(!text.is_empty() && !text.contains('{'), "{code}: {text:?}");
            assert!(
                !text.starts_with("mk.") && !text.starts_with("history."),
                "{code}: looks like a bare key: {text:?}"
            );
        }
    }
    let en = Tr::english();
    assert_eq!(
        mk_failure(
            en,
            &MkFailure::Mismatch {
                id: DoubleClickTime,
                wanted: Number(700),
                read: Number(500),
            }
        ),
        "Double-click speed: Windows kept 500 ms instead of 700 ms."
    );
    assert_eq!(
        history_module(Tr::new("fr"), "Mouse & keyboard"),
        "Souris et clavier"
    );
}

#[test]
fn every_visual_effects_message_translates_in_every_shipped_language() {
    use super::messages::{
        history_module, ve_companions, ve_description, ve_failure, ve_issue, ve_not_written,
        ve_problem, ve_section, ve_title, ve_value,
    };
    use crate::visual_effects::EffectId::*;
    use crate::visual_effects::SettingValue::*;
    use crate::visual_effects::{EffectId, VeFailure, VeIssue, VeProblem, VeSection};

    for (code, _) in Tr::languages() {
        let tr = Tr::new(code);
        let titles: Vec<String> = EffectId::ALL.map(|id| ve_title(tr, id)).into();
        let unique: BTreeSet<&String> = titles.iter().collect();
        assert_eq!(unique.len(), 18, "{code}: {titles:?}");
        let sections: Vec<String> = VeSection::ALL.map(|s| ve_section(tr, s)).into();
        let unique: BTreeSet<&String> = sections.iter().collect();
        assert_eq!(unique.len(), 6, "{code}: {sections:?}");
        let descriptions: Vec<String> = EffectId::ALL
            .iter()
            .filter_map(|&id| ve_description(tr, id))
            .collect();
        assert_eq!(descriptions.len(), 1, "{code}: {descriptions:?}");
        let caret = ve_title(tr, CaretWidth);
        let mut texts = titles.clone();
        texts.extend(sections);
        texts.extend(descriptions);

        // Each issue text, with the arguments it must show.
        let problems: [(VeProblem, Vec<&str>); 8] = [
            (VeProblem::OutOfRange(CaretWidth), vec![&caret]),
            (VeProblem::UnknownSetting("X".into()), vec!["X"]),
            (
                VeProblem::Unreadable {
                    id: CaretWidth,
                    code: 5,
                },
                vec![&caret, "5"],
            ),
            (
                VeProblem::WrongAccount {
                    process: "X".into(),
                    session: "Y".into(),
                },
                vec!["X", "Y"],
            ),
            (VeProblem::AccountUnknown("X".into()), vec!["X"]),
            (VeProblem::NotSaved("X".into()), vec!["X"]),
            (VeProblem::NoOriginal("X".into()), vec!["X"]),
            (VeProblem::NoOriginal("caret_width".into()), vec![&caret]),
        ];
        for (problem, args) in problems {
            let text = ve_problem(tr, &problem);
            for arg in args {
                assert!(text.contains(arg), "{code}: {arg:?} not in {text:?}");
            }
            assert_eq!(ve_issue(tr, &VeIssue::Problem(problem)), text);
            texts.push(text);
        }
        let shadow = ve_title(tr, CursorShadow);
        let px = |n: u32| ve_value(tr, Some(CaretWidth), &Number(n));
        let (two_px, one_px) = (px(2), px(1));
        let failures: [(VeFailure, Vec<&str>); 7] = [
            (
                VeFailure::SetFailed {
                    id: CaretWidth,
                    code: 5,
                },
                vec![&caret, "5"],
            ),
            (
                VeFailure::Mismatch {
                    id: CaretWidth,
                    wanted: Number(2),
                    read: Number(1),
                },
                vec![&caret, &two_px, &one_px],
            ),
            (
                VeFailure::Unverified {
                    id: CaretWidth,
                    code: 5,
                },
                vec![&caret, "5"],
            ),
            (
                VeFailure::HeldByMaster {
                    id: CursorShadow,
                    wanted: Flag(true),
                    read: Flag(false),
                },
                vec![&shadow],
            ),
            (VeFailure::StoreNotSaved("X".into()), vec!["X"]),
            (
                VeFailure::RereadFailed {
                    id: CursorShadow,
                    code: 5,
                },
                vec![&shadow, "5"],
            ),
            (VeFailure::GatedNotSaved("X".into()), vec!["X"]),
        ];
        for (failure, args) in failures {
            let text = ve_failure(tr, &failure);
            for arg in args {
                assert!(text.contains(arg), "{code}: {arg:?} not in {text:?}");
            }
            assert_eq!(ve_issue(tr, &VeIssue::Failure(failure.clone())), text);
            // The two "not written" failures read as `ve_not_written` says.
            if let Some(not_written) = ve_not_written(tr, &failure, &shadow) {
                assert_eq!(text, not_written, "{code}");
            }
            texts.push(text);
        }

        let companions = ve_companions(tr, 2, &["A".into(), "B".into()]);
        assert!(companions.contains("A, B") && companions.contains('2'));
        let one = ve_companions(tr, 1, &["A".into()]);
        assert!(one.contains('A') && one.contains('1'));
        assert_ne!(one, ve_companions(tr, 2, &["A".into()]), "{code}: singular");
        texts.extend([companions, one]);

        // An unmapped label passes through unchanged, so compare with the key.
        let module = history_module(tr, "Visual effects");
        assert_eq!(module, tr.t("history.module.visual_effects"), "{code}");
        assert_ne!(module, "history.module.visual_effects", "{code}");
        texts.push(module);

        for text in &texts {
            assert!(!text.is_empty() && !text.contains('{'), "{code}: {text:?}");
            assert!(
                !text.starts_with("ve.") && !text.starts_with("history."),
                "{code}: looks like a bare key: {text:?}"
            );
        }
    }

    let en = Tr::english();
    let value = |id: EffectId, v| ve_value(en, Some(id), &v);
    assert_eq!(value(MenuFade, Flag(false)), "Slide");
    assert_eq!(value(TooltipFade, Flag(true)), "Fade");
    assert_eq!(value(CursorShadow, Flag(true)), "On");
    assert_eq!(value(CursorShadow, Flag(false)), "Off");
    assert_eq!(value(FontSmoothingType, Number(1)), "Standard");
    assert_eq!(value(FontSmoothingType, Number(2)), "ClearType");
    assert_eq!(value(FontSmoothingType, Number(3)), "Unknown (3)");
    assert_eq!(value(CleartypeContrast, Number(1200)), "1,200");
    assert_eq!(value(CleartypeContrast, Number(999)), "999");
    assert_eq!(value(CleartypeContrast, Number(1_234_567)), "1,234,567");
    assert_eq!(value(CaretWidth, Number(2)), "2 px");
    assert_eq!(value(FocusBorderHeight, Number(4)), "4 px");
    assert_eq!(ve_value(en, None, &Number(1200)), "1200");
    assert_eq!(ve_value(en, None, &Flag(true)), "On");
    let fr = Tr::new("fr");
    assert_eq!(
        ve_value(fr, Some(CleartypeContrast), &Number(1200)),
        "1\u{202F}200"
    );
    assert_eq!(ve_value(fr, Some(MenuFade), &Flag(true)), "Fondu");
    assert_eq!(history_module(fr, "Visual effects"), "Effets visuels");
    assert_eq!(
        ve_failure(
            en,
            &VeFailure::Mismatch {
                id: CleartypeContrast,
                wanted: Number(1600),
                read: Number(1200),
            }
        ),
        "ClearType contrast: Windows kept 1,200 instead of 1,600."
    );
}

#[test]
fn every_region_formats_message_translates_in_every_shipped_language() {
    use super::messages::{
        history_module, rf_description, rf_failure, rf_issue, rf_problem, rf_rule, rf_section,
        rf_title, rf_value,
    };
    use crate::region_formats::RegionId::*;
    use crate::region_formats::{RegionId, RfFailure, RfIssue, RfProblem, RfRule, RfSection};

    for (code, _) in Tr::languages() {
        let tr = Tr::new(code);
        let titles: Vec<String> = RegionId::ALL.map(|id| rf_title(tr, id)).into();
        let unique: BTreeSet<&String> = titles.iter().collect();
        assert_eq!(unique.len(), 22, "{code}: {titles:?}");
        let descriptions: Vec<String> = RegionId::ALL.map(|id| rf_description(tr, id)).into();
        let unique: BTreeSet<&String> = descriptions.iter().collect();
        assert_eq!(unique.len(), 22, "{code}: {descriptions:?}");
        let sections: Vec<String> = RfSection::ALL.map(|s| rf_section(tr, s)).into();
        let unique: BTreeSet<&String> = sections.iter().collect();
        assert_eq!(unique.len(), 4, "{code}: {sections:?}");
        let mut texts = titles.clone();
        texts.extend(descriptions);
        texts.extend(sections);

        // Each rule, with the argument it must show.
        let rules: [(RfRule, Option<&str>); 12] = [
            (RfRule::TooLong { max: 79 }, Some("79")),
            (RfRule::Nul, None),
            (RfRule::Control, None),
            (RfRule::Empty, None),
            (RfRule::Digit, None),
            (RfRule::NotInRange, None),
            (RfRule::SameSymbols, None),
            (RfRule::UnbalancedQuote, None),
            (RfRule::Letter('T'), Some("T")),
            (RfRule::NoDatePart, None),
            (RfRule::NoHour, None),
            (RfRule::Semicolon, None),
        ];
        let rule_texts: Vec<String> = rules.iter().map(|&(r, _)| rf_rule(tr, r)).collect();
        let unique: BTreeSet<&String> = rule_texts.iter().collect();
        assert_eq!(unique.len(), 12, "{code}: {rule_texts:?}");
        for ((_, arg), text) in rules.iter().zip(&rule_texts) {
            if let Some(arg) = arg {
                assert!(text.contains(arg), "{code}: {arg:?} not in {text:?}");
            }
        }
        texts.extend(rule_texts);

        let short = rf_title(tr, ShortDate);
        let rule = rf_rule(tr, RfRule::Empty);
        let problems: [(RfProblem, Vec<&str>); 11] = [
            (
                RfProblem::Invalid {
                    id: ShortDate,
                    rule: RfRule::Empty,
                },
                vec![&short, &rule],
            ),
            (RfProblem::UnknownSetting("X".into()), vec!["X"]),
            (
                RfProblem::Unreadable {
                    id: ShortDate,
                    code: 5,
                },
                vec![&short, "5"],
            ),
            (RfProblem::LocaleUnknown(5), vec!["5"]),
            (
                RfProblem::LocaleChanged {
                    scanned: "fr-FR".into(),
                    now: "en-US".into(),
                },
                vec!["fr-FR", "en-US"],
            ),
            (
                RfProblem::WrongAccount {
                    process: "X".into(),
                    session: "Y".into(),
                },
                vec!["X", "Y"],
            ),
            (RfProblem::AccountUnknown("X".into()), vec!["X"]),
            (RfProblem::NotSaved("X".into()), vec!["X"]),
            (RfProblem::NoOriginal("X".into()), vec!["X"]),
            (RfProblem::NoOriginal("short_date".into()), vec![&short]),
            (RfProblem::UnknownSetting("short_date".into()), vec![&short]),
        ];
        for (problem, args) in problems {
            let text = rf_problem(tr, &problem);
            for arg in args {
                assert!(text.contains(arg), "{code}: {arg:?} not in {text:?}");
            }
            assert_eq!(rf_issue(tr, &RfIssue::Problem(problem)), text);
            texts.push(text);
        }
        let failures: [(RfFailure, Vec<&str>); 4] = [
            (
                RfFailure::SetFailed {
                    id: ShortDate,
                    code: 5,
                },
                vec![&short, "5"],
            ),
            (
                RfFailure::Mismatch {
                    id: ShortDate,
                    wanted: "yyyy-MM-dd".into(),
                    read: "dd/MM/yyyy".into(),
                },
                vec![&short, "yyyy-MM-dd", "dd/MM/yyyy"],
            ),
            (
                RfFailure::Unverified {
                    id: ShortDate,
                    code: 5,
                },
                vec![&short, "5"],
            ),
            (RfFailure::StoreNotSaved("X".into()), vec!["X"]),
        ];
        for (failure, args) in failures {
            let text = rf_failure(tr, &failure);
            for arg in args {
                assert!(text.contains(arg), "{code}: {arg:?} not in {text:?}");
            }
            assert_eq!(rf_issue(tr, &RfIssue::Failure(failure)), text);
            texts.push(text);
        }

        // Every label a value can have.
        for id in RegionId::ALL {
            for v in id.choices() {
                texts.push(rf_value(tr, Some(id), v));
            }
        }
        texts.push(rf_value(tr, Some(AmSymbol), ""));
        texts.push(rf_value(tr, Some(FirstDayOfWeek), "9"));

        let module = history_module(tr, "Region formats");
        assert_eq!(module, tr.t("history.module.region_formats"), "{code}");
        assert_ne!(module, "history.module.region_formats", "{code}");
        texts.push(module);

        for text in &texts {
            assert!(!text.is_empty() && !text.contains('{'), "{code}: {text:?}");
            assert!(
                !text.starts_with("rf.") && !text.starts_with("history."),
                "{code}: looks like a bare key: {text:?}"
            );
        }
    }

    let en = Tr::english();
    let value = |id: RegionId, v: &str| rf_value(en, Some(id), v);
    assert_eq!(value(FirstDayOfWeek, "0"), "Monday");
    assert_eq!(value(FirstDayOfWeek, "6"), "Sunday");
    assert!(value(FirstWeekOfYear, "2").contains("ISO 8601"));
    assert_eq!(value(FirstWeekOfYear, "0"), "Week of 1 January");
    assert_eq!(value(Measurement, "0"), "Metric");
    assert_eq!(value(Measurement, "1"), "U.S.");
    assert_eq!(value(LeadingZero, "1"), "On");
    assert_eq!(value(LeadingZero, "0"), "Off");
    assert_eq!(value(GroupingSymbol, "\u{202F}"), "\"\u{202F}\" (U+202F)");
    assert_eq!(value(DecimalSymbol, ","), "\",\"");
    assert_eq!(value(AmSymbol, ""), "(empty)");
    assert_eq!(value(NegativeNumberFormat, "1"), "-1.1");
    assert_eq!(value(CurrencyPositiveFormat, "3"), "1.1 $");
    assert_eq!(value(CurrencyNegativeFormat, "0"), "($1.1)");
    assert_eq!(value(DigitGrouping, "3;0"), "3;0");
    assert_eq!(value(DecimalDigits, "2"), "2");
    assert_eq!(value(CurrencyDecimalDigits, "2"), "2");
    assert_eq!(value(ShortDate, "dd/MM/yyyy"), "dd/MM/yyyy");
    assert_eq!(value(FirstDayOfWeek, "9"), "Unknown (9)");
    assert_eq!(value(CurrencyNegativeFormat, "16"), "Unknown (16)");
    assert_eq!(rf_value(en, None, "x;y"), "x;y");
    assert_eq!(
        history_module(en, "Region formats"),
        en.t("history.module.region_formats")
    );
    assert_eq!(
        history_module(Tr::new("fr"), "Region formats"),
        "Formats régionaux"
    );
    assert_eq!(
        rf_failure(
            en,
            &RfFailure::Mismatch {
                id: ListSeparator,
                wanted: ",".into(),
                read: ";".into(),
            }
        ),
        "List separator: Windows kept \";\" instead of \",\"."
    );
    assert_eq!(
        rf_problem(
            en,
            &RfProblem::Invalid {
                id: ShortDate,
                rule: RfRule::Letter('T'),
            }
        ),
        "Short date: Put T in single quotes to show it as text"
    );
}

#[test]
fn every_accessibility_keys_message_translates_in_every_shipped_language() {
    use super::messages::{
        ak_block, ak_description, ak_duration, ak_failure, ak_issue, ak_problem, ak_rule,
        ak_seconds, ak_section, ak_title, ak_value, history_module,
    };
    use crate::accessibility_keys::AkId::*;
    use crate::accessibility_keys::AkValue::{Flag, Number};
    use crate::accessibility_keys::{
        AkFailure, AkId, AkIssue, AkProblem, AkRule, AkSection, Block, OtherChanges,
    };

    for (code, _) in Tr::languages() {
        let tr = Tr::new(code);
        let titles: Vec<String> = AkId::ALL.map(|id| ak_title(tr, id)).into();
        let unique: BTreeSet<&String> = titles.iter().collect();
        assert_eq!(unique.len(), 18, "{code}: {titles:?}");
        let descriptions: Vec<String> = AkId::ALL.map(|id| ak_description(tr, id)).into();
        let unique: BTreeSet<&String> = descriptions.iter().collect();
        assert_eq!(unique.len(), 18, "{code}: {descriptions:?}");
        let sections: Vec<String> = AkSection::ALL.map(|s| ak_section(tr, s)).into();
        let unique: BTreeSet<&String> = sections.iter().collect();
        assert_eq!(unique.len(), 5, "{code}: {sections:?}");
        let blocks: Vec<String> = Block::ALL.map(|b| ak_block(tr, b)).into();
        let unique: BTreeSet<&String> = blocks.iter().collect();
        assert_eq!(unique.len(), 6, "{code}: {blocks:?}");
        assert_eq!(blocks[0], sections[0], "{code}");
        assert_eq!(blocks[4], ak_title(tr, KeyboardCues), "{code}");
        assert_eq!(blocks[5], ak_title(tr, NotificationTime), "{code}");
        let mut texts = titles.clone();
        texts.extend(descriptions);
        texts.extend(sections);

        // Each rule, with the arguments it must show.
        let rules: [(AkRule, Vec<&str>); 3] = [
            (AkRule::WrongShape, vec![]),
            (AkRule::OutOfRange { min: 10, max: 360 }, vec!["10", "360"]),
            (AkRule::NotAChoice, vec![]),
        ];
        let rule_texts: Vec<String> = rules.iter().map(|(r, _)| ak_rule(tr, *r)).collect();
        let unique: BTreeSet<&String> = rule_texts.iter().collect();
        assert_eq!(unique.len(), 3, "{code}: {rule_texts:?}");
        for ((_, args), text) in rules.iter().zip(&rule_texts) {
            for arg in args {
                assert!(text.contains(arg), "{code}: {arg:?} not in {text:?}");
            }
        }
        texts.extend(rule_texts);

        let speed = ak_title(tr, MouseSpeed);
        let sticky = ak_block(tr, Block::StickyKeys);
        let shortcut = ak_title(tr, StickyShortcut);
        let cues = ak_title(tr, KeyboardCues);
        let rule = ak_rule(tr, AkRule::NotAChoice);
        let problems: [(AkProblem, Vec<&str>); 9] = [
            (
                AkProblem::Invalid {
                    id: MouseSpeed,
                    rule: AkRule::NotAChoice,
                },
                vec![&speed, &rule],
            ),
            (AkProblem::UnknownSetting("X".into()), vec!["X"]),
            (
                AkProblem::UnknownSetting("mouse_speed".into()),
                vec![&speed],
            ),
            (
                AkProblem::Unreadable {
                    block: Block::StickyKeys,
                    code: 5,
                },
                vec![&sticky, "5"],
            ),
            (
                AkProblem::WrongAccount {
                    process: "X".into(),
                    session: "Y".into(),
                },
                vec!["X", "Y"],
            ),
            (AkProblem::AccountUnknown("X".into()), vec!["X"]),
            (AkProblem::NotSaved("X".into()), vec!["X"]),
            (AkProblem::NoOriginal("X".into()), vec!["X"]),
            (AkProblem::NoOriginal("mouse_speed".into()), vec![&speed]),
        ];
        for (problem, args) in problems {
            let text = ak_problem(tr, &problem);
            for arg in args {
                assert!(text.contains(arg), "{code}: {arg:?} not in {text:?}");
            }
            assert_eq!(ak_issue(tr, &AkIssue::Problem(problem)), text);
            texts.push(text);
        }

        let on = ak_value(tr, Some(StickyShortcut), &Flag(true));
        let off = ak_value(tr, Some(StickyShortcut), &Flag(false));
        let failures: [(AkFailure, Vec<&str>); 8] = [
            (
                AkFailure::SetFailed {
                    block: Block::StickyKeys,
                    code: 5,
                },
                vec![&sticky, "5"],
            ),
            (
                AkFailure::Unreadable {
                    block: Block::StickyKeys,
                    code: 5,
                },
                vec![&sticky, "5"],
            ),
            (
                AkFailure::Unverified {
                    block: Block::StickyKeys,
                    code: 5,
                },
                vec![&sticky, "5"],
            ),
            (
                AkFailure::Mismatch {
                    id: MouseSpeed,
                    wanted: Number(120),
                    read: Number(80),
                },
                vec![&speed, "120", "80"],
            ),
            (
                AkFailure::OtherBitsChanged {
                    block: Block::StickyKeys,
                    changes: OtherChanges {
                        bits: 0x10,
                        fields: vec![],
                        rows: vec![],
                    },
                },
                vec![&sticky],
            ),
            (
                AkFailure::OtherBitsChanged {
                    block: Block::StickyKeys,
                    changes: OtherChanges {
                        bits: 0x14,
                        fields: vec![],
                        rows: vec![(StickyShortcut, Flag(true), Flag(false))],
                    },
                },
                vec![&sticky, &shortcut, &on, &off],
            ),
            (AkFailure::HeldByUiEffects, vec![&cues]),
            (AkFailure::StoreNotSaved("X".into()), vec!["X"]),
        ];
        for (failure, args) in failures {
            let text = ak_failure(tr, &failure);
            for arg in args {
                assert!(text.contains(arg), "{code}: {arg:?} not in {text:?}");
            }
            assert_eq!(ak_issue(tr, &AkIssue::Failure(failure)), text);
            texts.push(text);
        }

        // Every value form.
        for id in AkId::ALL {
            match id.is_number() {
                true => texts.push(ak_value(tr, Some(id), &Number(60))),
                false => {
                    texts.push(ak_value(tr, Some(id), &Flag(true)));
                    texts.push(ak_value(tr, Some(id), &Flag(false)));
                }
            }
        }
        for secs in [1, 5, 60, 300] {
            texts.push(ak_duration(tr, secs));
        }
        texts.push(ak_seconds(tr, 3000));

        let module = history_module(tr, "Accessibility keys");
        assert_eq!(module, tr.t("history.module.accessibility_keys"), "{code}");
        assert_ne!(module, "history.module.accessibility_keys", "{code}");
        texts.push(module);

        for text in &texts {
            assert!(!text.is_empty() && !text.contains('{'), "{code}: {text:?}");
            assert!(
                !text.starts_with("ak.") && !text.starts_with("history."),
                "{code}: looks like a bare key: {text:?}"
            );
        }
    }

    let en = Tr::english();
    let value = |id: AkId, v| ak_value(en, Some(id), &v);
    assert_eq!(value(MouseNumlock, Flag(true)), "Num Lock on");
    assert_eq!(value(MouseNumlock, Flag(false)), "Num Lock off");
    assert_eq!(value(StickyKeys, Flag(false)), "Off");
    assert_eq!(value(KeyboardCues, Flag(true)), "On");
    assert_eq!(value(MouseSpeed, Number(80)), "80");
    assert_eq!(value(MouseAcceleration, Number(3000)), "3.0 s");
    assert_eq!(value(MouseAcceleration, Number(1500)), "1.5 s");
    assert_eq!(value(NotificationTime, Number(5)), "5 seconds");
    assert_eq!(value(NotificationTime, Number(60)), "1 minute");
    assert_eq!(value(NotificationTime, Number(300)), "5 minutes");
    assert_eq!(value(NotificationTime, Number(10)), "10 seconds");
    assert_eq!(value(NotificationTime, Number(1)), "1 second");
    assert_eq!(value(NotificationTime, Number(90)), "90 seconds");
    assert_eq!(ak_value(en, None, &Flag(true)), "On");
    assert_eq!(ak_value(en, None, &Number(3000)), "3000");
    assert_eq!(ak_seconds(en, 300), "0.3 s");
    assert_eq!(ak_seconds(en, 3333), "3.3 s");
    let fr = Tr::new("fr");
    assert_eq!(
        ak_value(fr, Some(MouseAcceleration), &Number(3000)),
        "3,0 s"
    );
    assert_eq!(ak_duration(fr, 60), "1 minute");
    assert_eq!(ak_duration(fr, 300), "5 minutes");
    assert_eq!(ak_duration(fr, 5), "5 secondes");
    assert_eq!(ak_duration(fr, 1), "1 seconde");
    assert_eq!(
        history_module(en, "Accessibility keys"),
        en.t("history.module.accessibility_keys")
    );
    assert_eq!(
        history_module(fr, "Accessibility keys"),
        "Touches d'accessibilit\u{e9}"
    );
    assert_eq!(
        ak_failure(
            en,
            &AkFailure::OtherBitsChanged {
                block: Block::StickyKeys,
                changes: OtherChanges {
                    bits: 0x14,
                    fields: vec![],
                    rows: vec![(StickyShortcut, Flag(true), Flag(false))],
                },
            }
        ),
        "Sticky Keys: Windows changed other options. Sticky Keys shortcut is now Off (was On)"
    );
    assert_eq!(
        ak_failure(
            en,
            &AkFailure::Mismatch {
                id: MouseAcceleration,
                wanted: Number(3000),
                read: Number(2000),
            }
        ),
        "Time to reach top speed: Windows kept 2.0 s instead of 3.0 s."
    );
}

#[test]
fn the_visual_effects_not_written_messages_translate_in_every_shipped_language() {
    use super::messages::ve_not_written;
    use crate::visual_effects::{EffectId, VeFailure};

    let reread = VeFailure::RereadFailed {
        id: EffectId::MenuFade,
        code: 5,
    };
    let not_saved = VeFailure::GatedNotSaved("disk full".into());
    for (code, _) in Tr::languages() {
        let tr = Tr::new(code);
        let texts = [
            ve_not_written(tr, &reread, "Menu fade").unwrap(),
            ve_not_written(tr, &not_saved, "").unwrap(),
        ];
        assert!(
            texts[0].contains("Menu fade") && texts[0].contains('5'),
            "{code}"
        );
        assert!(texts[1].contains("disk full"), "{code}");
        for text in &texts {
            assert!(!text.contains('{'), "{code}: {text:?}");
            assert!(!text.starts_with("ve."), "{code}: bare key {text:?}");
        }
    }
    assert_eq!(
        ve_not_written(Tr::new("fr"), &not_saved, ""),
        Some(
            "Les effets de l'interface ont été modifiés, mais les effets qui en dépendent \
             n'ont pas été écrits : les valeurs d'origine n'ont pas pu être mises à jour \
             (disk full)."
                .to_string()
        )
    );
    let other = VeFailure::StoreNotSaved("x".into());
    assert_eq!(ve_not_written(Tr::english(), &other, ""), None);
}

#[test]
fn every_user_folders_message_translates_in_every_shipped_language() {
    use super::messages::{
        history_module, uf_description, uf_failure, uf_issue, uf_problem, uf_rule, uf_title,
    };
    use crate::user_folders::{
        UfFailure, UfId, UfIssue, UfProblem, UfRead, UfRule, MAX_PATH_UNITS,
    };

    let fr_titles = [
        "Bureau",
        "Documents",
        "T\u{e9}l\u{e9}chargements",
        "Musique",
        "Images",
        "Vid\u{e9}os",
    ];
    let hresult = "0x80070005";
    for (code, _) in Tr::languages() {
        let tr = Tr::new(code);
        let titles: Vec<String> = UfId::ALL.map(|id| uf_title(tr, id)).into();
        let unique: BTreeSet<&String> = titles.iter().collect();
        assert_eq!(unique.len(), 6, "{code}: {titles:?}");
        if code == "fr" {
            assert_eq!(titles, fr_titles, "{code}");
        }
        let descriptions: Vec<String> = UfId::ALL.map(|id| uf_description(tr, id)).into();
        let unique: BTreeSet<&String> = descriptions.iter().collect();
        assert_eq!(unique.len(), 6, "{code}: {descriptions:?}");
        let mut texts = titles.clone();
        texts.extend(descriptions);

        let desktop = uf_title(tr, UfId::Desktop);
        let music = uf_title(tr, UfId::Music);
        let docs = uf_title(tr, UfId::Documents);
        let rules: [(UfRule, Vec<String>); 17] = [
            (UfRule::Empty, vec![]),
            (UfRule::NotAbsolute, vec![]),
            (UfRule::NetworkPath, vec![]),
            (UfRule::RelativeComponent, vec![]),
            (UfRule::TrailingSpaceOrDot, vec![]),
            (UfRule::TooLong, vec![MAX_PATH_UNITS.to_string()]),
            (UfRule::Missing, vec![]),
            (UfRule::NotADirectory, vec![]),
            (UfRule::NotFixedDrive, vec![]),
            (UfRule::DriveRoot, vec![]),
            (
                UfRule::SameAsOther {
                    other: UfId::Desktop,
                },
                vec![desktop.clone()],
            ),
            (
                UfRule::InsideOther {
                    other: UfId::Desktop,
                },
                vec![desktop.clone()],
            ),
            (
                UfRule::ContainsOther {
                    other: UfId::Desktop,
                },
                vec![desktop.clone()],
            ),
            (UfRule::ProfileRoot, vec![]),
            (UfRule::SystemLocation, vec![]),
            (UfRule::InsideOneDrive, vec![]),
            (UfRule::Unreadable(0x8007_0005), vec![hresult.to_string()]),
        ];
        let rule_texts: Vec<String> = rules.iter().map(|(r, _)| uf_rule(tr, *r)).collect();
        let unique: BTreeSet<&String> = rule_texts.iter().collect();
        assert_eq!(unique.len(), 17, "{code}: {rule_texts:?}");
        for ((_, args), text) in rules.iter().zip(&rule_texts) {
            for arg in args {
                assert!(text.contains(arg), "{code}: {arg:?} not in {text:?}");
            }
        }
        assert!(uf_rule(tr, UfRule::Unreadable(13)).contains("13"), "{code}");
        texts.extend(rule_texts);

        let rule = uf_rule(tr, UfRule::Empty);
        let problems: Vec<(UfProblem, Vec<&str>)> = vec![
            (
                UfProblem::Invalid {
                    id: UfId::Music,
                    rule: UfRule::Empty,
                },
                vec![&music, &rule],
            ),
            (UfProblem::UnknownSetting("nope".into()), vec!["nope"]),
            (UfProblem::UnknownSetting("music".into()), vec![&music]),
            (
                UfProblem::Unreadable {
                    what: UfRead::Folder(UfId::Music),
                    code: 0x8007_0005,
                },
                vec![&music, hresult],
            ),
            (
                UfProblem::Unreadable {
                    what: UfRead::Default(UfId::Music),
                    code: 13,
                },
                vec![&music, "13"],
            ),
            (
                UfProblem::Unreadable {
                    what: UfRead::Places,
                    code: 13,
                },
                vec!["13"],
            ),
            (
                UfProblem::WrongAccount {
                    process: "X".into(),
                    session: "Y".into(),
                },
                vec!["X", "Y"],
            ),
            (UfProblem::AccountUnknown("X".into()), vec!["X"]),
            (UfProblem::PolicyUnknown(0x8007_0005), vec![hresult]),
            (UfProblem::PolicyBlocked, vec![]),
            (
                UfProblem::ManagedByOneDrive {
                    id: UfId::Documents,
                    by_policy: true,
                },
                vec![&docs],
            ),
            (
                UfProblem::ManagedByOneDrive {
                    id: UfId::Documents,
                    by_policy: false,
                },
                vec![&docs],
            ),
            (UfProblem::ManagedNetwork { id: UfId::Music }, vec![&music]),
            (UfProblem::NotSaved("X".into()), vec!["X"]),
            (UfProblem::NoOriginal("nope".into()), vec!["nope"]),
            (UfProblem::NoOriginal("music".into()), vec![&music]),
            (
                UfProblem::OriginalMissing {
                    id: UfId::Music,
                    path: r"D:\Gone".into(),
                },
                vec![&music, r"D:\Gone"],
            ),
        ];
        for (problem, args) in problems {
            let text = uf_problem(tr, &problem);
            for arg in args {
                assert!(text.contains(arg), "{code}: {arg:?} not in {text:?}");
            }
            assert_eq!(uf_issue(tr, &UfIssue::Problem(problem)), text);
            texts.push(text);
        }
        let by_policy = uf_problem(
            tr,
            &UfProblem::ManagedByOneDrive {
                id: UfId::Documents,
                by_policy: true,
            },
        );
        let by_choice = uf_problem(
            tr,
            &UfProblem::ManagedByOneDrive {
                id: UfId::Documents,
                by_policy: false,
            },
        );
        assert_ne!(by_policy, by_choice, "{code}");

        let failures: Vec<(UfFailure, Vec<&str>)> = vec![
            (
                UfFailure::SetFailed {
                    id: UfId::Music,
                    code: 0x8007_0005,
                },
                vec![&music, hresult],
            ),
            (
                UfFailure::NotCreated {
                    id: UfId::Music,
                    code: 13,
                },
                vec![&music, "13"],
            ),
            (
                UfFailure::Unverified {
                    id: UfId::Music,
                    code: 0x8007_0005,
                },
                vec![&music, hresult],
            ),
            (
                UfFailure::Mismatch {
                    id: UfId::Music,
                    wanted: r"D:\Want".into(),
                    read: r"C:\Read".into(),
                },
                vec![&music, r"D:\Want", r"C:\Read"],
            ),
            (UfFailure::StoreNotSaved("X".into()), vec!["X"]),
        ];
        for (failure, args) in failures {
            let text = uf_failure(tr, &failure);
            for arg in args {
                assert!(text.contains(arg), "{code}: {arg:?} not in {text:?}");
            }
            assert_eq!(uf_issue(tr, &UfIssue::Failure(failure)), text);
            texts.push(text);
        }

        let module = history_module(tr, "User folders");
        assert_eq!(module, tr.t("history.module.user_folders"), "{code}");
        assert_ne!(module, "history.module.user_folders", "{code}");
        texts.push(module);

        for text in &texts {
            assert!(!text.is_empty() && !text.contains('{'), "{code}: {text:?}");
            assert!(
                !text.starts_with("uf.") && !text.starts_with("history."),
                "{code}: looks like a bare key: {text:?}"
            );
        }
    }
}

#[test]
fn the_english_rule_texts_match_what_history_logs() {
    use super::messages::uf_rule;
    use crate::user_folders::{english_rule, UfId, UfRule};
    let en = Tr::english();
    let mut rules = vec![
        UfRule::Empty,
        UfRule::NotAbsolute,
        UfRule::NetworkPath,
        UfRule::RelativeComponent,
        UfRule::TrailingSpaceOrDot,
        UfRule::TooLong,
        UfRule::Missing,
        UfRule::NotADirectory,
        UfRule::NotFixedDrive,
        UfRule::DriveRoot,
        UfRule::ProfileRoot,
        UfRule::SystemLocation,
        UfRule::InsideOneDrive,
        UfRule::Unreadable(0x8007_0005),
        UfRule::Unreadable(13),
    ];
    for other in UfId::ALL {
        rules.push(UfRule::SameAsOther { other });
        rules.push(UfRule::InsideOther { other });
        rules.push(UfRule::ContainsOther { other });
    }
    for rule in rules {
        assert_eq!(uf_rule(en, rule), english_rule(rule), "{rule:?}");
    }
    assert_eq!(
        english_rule(UfRule::TooLong),
        "The path is too long (259 characters at most)"
    );
}

#[test]
fn every_key_used_in_the_code_exists_in_english() {
    let en = keys_of("en").expect("English catalog");
    let re = regex::Regex::new(r#"\.t(?:_args)?\(\s*"([A-Za-z0-9_.]+)""#).unwrap();
    let mut files = Vec::new();
    collect_rs(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let mut missing = BTreeSet::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for cap in re.captures_iter(&text) {
            if !en.contains_key(&cap[1]) {
                missing.insert(format!("{} ({})", &cap[1], file.display()));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "keys used but missing in English: {missing:#?}"
    );
}

#[test]
fn every_tweak_and_group_has_texts_in_every_shipped_language() {
    for (code, _) in Tr::languages() {
        let tr = Tr::new(code);
        for t in crate::tweaks::catalog() {
            assert_ne!(
                messages::tweak_title(tr, t.id),
                format!("tweak.{}.title", t.id),
                "{code}"
            );
            assert_ne!(
                messages::tweak_description(tr, t.id),
                format!("tweak.{}.description", t.id),
                "{code}"
            );
        }
        for g in crate::tweaks::TweakGroup::ALL {
            assert_ne!(
                messages::group_title(tr, g),
                format!("group.{}", g.id()),
                "{code}"
            );
        }
    }
}

#[test]
fn english_tweak_texts_are_unchanged() {
    assert_eq!(
        messages::tweak_title(Tr::english(), "show_extensions"),
        "Show file extensions"
    );
}

#[test]
fn known_history_labels_are_translated_and_unknown_ones_kept() {
    use super::messages::{history_action, history_module};
    let fr = Tr::new("fr");
    assert_eq!(
        history_module(fr, "File associations"),
        fr.t("history.module.associations")
    );
    assert_eq!(
        history_action(fr, "Rollback"),
        fr.t("history.action.rollback")
    );
    assert_eq!(history_module(fr, "Legacy thing"), "Legacy thing");
}

#[test]
fn pending_changes_take_the_singular_or_the_plural_in_both_languages() {
    use super::messages::pending;
    let (en, fr) = (Tr::new("en"), Tr::new("fr"));
    assert_eq!(pending(en, 1), "1 change pending");
    assert_eq!(pending(en, 3), "3 changes pending");
    assert_eq!(pending(fr, 1), "1 modification en attente");
    assert_eq!(pending(fr, 3), "3 modifications en attente");
    // French counts 0 as singular, English as plural.
    assert!(fr.is_one(0) && !en.is_one(0));
}

#[test]
fn no_shipped_text_uses_a_parenthesised_plural() {
    let re = regex::Regex::new(r"\w\((?:s|es|x|e|ies)\)").unwrap();
    for (code, _) in Tr::languages() {
        for (key, value) in keys_of(code).unwrap() {
            assert!(
                !re.is_match(value),
                "{code}: {key:?} uses a \"(s)\" plural: {value:?}; add a {key}_one key"
            );
        }
    }
}

#[test]
fn each_catalog_keeps_one_style_of_quotes_and_apostrophes() {
    for (code, _) in Tr::languages() {
        let values = keys_of(code).unwrap();
        // English quotes with “ ”, French with « »: a straight " is a slip.
        // The engine's own drift text keeps its straight quotes.
        for (key, value) in values {
            if key != "drift.value_differs" {
                assert!(!value.contains('"'), "{code}: {key:?} has a straight \"");
            }
        }
        // One apostrophe for the whole catalog.
        let curly: Vec<&String> = values.keys().filter(|k| values[*k].contains('’')).collect();
        assert!(
            curly.is_empty(),
            "{code}: ’ where the catalog uses ': {curly:?}"
        );
    }
}

#[test]
fn every_one_key_has_its_other_form() {
    for (code, _) in Tr::languages() {
        let keys = keys_of(code).unwrap();
        for key in keys.keys().filter(|k| k.ends_with("_one")) {
            let other = key.trim_end_matches("_one");
            assert!(keys.contains_key(other), "{code}: {key:?} has no {other:?}");
        }
    }
}

#[test]
fn every_data_element_in_the_shipped_resx_is_well_formed() {
    for file in ["strings.resx", "strings.fr.resx"] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("i18n")
            .join(file);
        let text = std::fs::read_to_string(path).unwrap();
        for line in text
            .lines()
            .filter(|l| l.trim_start().starts_with("<data "))
        {
            assert!(
                line.contains("\" xml:space=\"preserve\">"),
                "{file}: ill-formed element {line:?}"
            );
        }
    }
}

//! Translation of the engines' message codes. The engines return enums
//! (`RuleProblem`, `DriftReason`, `CustomReason`, `LoadError`); the UI turns
//! them into text in the chosen language here. Arguments follow the enum
//! fields.

use super::Tr;
use crate::accessibility_keys::{
    AkFailure, AkId, AkIssue, AkProblem, AkRule, AkSection, AkValue, Block,
};
use crate::associations::{DriftField, DriftReason, RuleProblem};
use crate::context_menu::{EntryProblem, EntryStatus, ExistingState, Locked, Place, RenameProblem};
use crate::environment::{EnvProblem, EnvWarning};
use crate::mouse_keyboard::{
    MkFailure, MkIssue, MkProblem, Section, SettingId, SettingValue, WHEEL_PAGESCROLL,
};
use crate::persist::LoadError;
use crate::region_formats::{
    currency_negative_sample, currency_positive_sample, negative_number_sample, symbol_text,
    RegionId, RfControl, RfFailure, RfIssue, RfProblem, RfRule, RfSection,
};
use crate::startup::{Source, StartupLock, StartupState};
use crate::tweaks::{CustomReason, TweakGroup};
use crate::user_folders::{
    code_text, UfFailure, UfId, UfIssue, UfProblem, UfRead, UfRule, MAX_PATH_UNITS,
};
use crate::visual_effects::{EffectId, VeFailure, VeIssue, VeProblem, VeSection};

/// An action bar's count of the changes not applied yet, the same on every
/// page.
pub fn pending(tr: Tr, n: usize) -> String {
    if tr.is_one(n) {
        tr.t_args("action.pending_one", &[&n])
    } else {
        tr.t_args("action.pending", &[&n])
    }
}

/// Home's File associations status: rules turned on, rules changed by
/// another program.
pub fn home_rules_status(tr: Tr, active: usize, changed: usize) -> String {
    let active = if tr.is_one(active) {
        tr.t_args("home.rules_active_one", &[&active])
    } else {
        tr.t_args("home.rules_active", &[&active])
    };
    let changed = if tr.is_one(changed) {
        tr.t_args("home.rules_changed_one", &[&changed])
    } else {
        tr.t_args("home.rules_changed", &[&changed])
    };
    tr.t_args("home.rules_status", &[&active, &changed])
}

/// Home's Context menu status: entries, and those hidden.
pub fn home_menu_status(tr: Tr, entries: usize, hidden: usize) -> String {
    let entries = if tr.is_one(entries) {
        tr.t_args("home.menu_entries_one", &[&entries])
    } else {
        tr.t_args("home.menu_entries", &[&entries])
    };
    let hidden = if tr.is_one(hidden) {
        tr.t_args("home.menu_hidden_one", &[&hidden])
    } else {
        tr.t_args("home.menu_hidden", &[&hidden])
    };
    tr.t_args("home.menu_status", &[&entries, &hidden])
}

/// Home's Startup apps status: apps, and those turned off.
pub fn home_startup_status(tr: Tr, apps: usize, off: usize) -> String {
    let apps = if tr.is_one(apps) {
        tr.t_args("home.startup_apps_one", &[&apps])
    } else {
        tr.t_args("home.startup_apps", &[&apps])
    };
    let off = if tr.is_one(off) {
        tr.t_args("home.startup_off_one", &[&off])
    } else {
        tr.t_args("home.startup_off", &[&off])
    };
    tr.t_args("home.startup_status", &[&apps, &off])
}

/// Home's Environment variables status: variables, and folders in Path.
pub fn home_environment_status(tr: Tr, vars: usize, folders: usize) -> String {
    let vars = if tr.is_one(vars) {
        tr.t_args("home.env_vars_one", &[&vars])
    } else {
        tr.t_args("home.env_vars", &[&vars])
    };
    let folders = if tr.is_one(folders) {
        tr.t_args("home.env_folders_one", &[&folders])
    } else {
        tr.t_args("home.env_folders", &[&folders])
    };
    tr.t_args("home.environment_status", &[&vars, &folders])
}

/// History's outcome of an operation: items that succeeded, and errors
/// when there were some.
pub fn history_outcome(tr: Tr, ok: usize, errors: usize) -> String {
    let ok = if tr.is_one(ok) {
        tr.t_args("history.ok_one", &[&ok])
    } else {
        tr.t_args("history.ok", &[&ok])
    };
    if errors == 0 {
        return ok;
    }
    let errors = if tr.is_one(errors) {
        tr.t_args("history.errors_one", &[&errors])
    } else {
        tr.t_args("history.errors", &[&errors])
    };
    tr.t_args("history.ok_errors", &[&ok, &errors])
}

pub fn rule_problem(tr: Tr, p: &RuleProblem) -> String {
    match p {
        RuleProblem::InvalidExtension { ext } => tr.t_args("problem.invalid_extension", &[ext]),
        RuleProblem::ReservedExtension { ext } => tr.t_args("problem.reserved_extension", &[ext]),
        RuleProblem::InvalidProgId { prog_id } => tr.t_args("problem.invalid_prog_id", &[prog_id]),
        RuleProblem::ReservedProgId {
            prog_id,
            suggestion,
        } => tr.t_args("problem.reserved_prog_id", &[prog_id, suggestion]),
        RuleProblem::DuplicateExtension { ext } => tr.t_args("problem.duplicate_extension", &[ext]),
        RuleProblem::SharedProgId { prog_id } => tr.t_args("problem.shared_prog_id", &[prog_id]),
    }
}

/// Name of a place where an entry can appear.
pub fn place_name(tr: Tr, place: Place) -> String {
    match place {
        Place::Folder => tr.t("menu.place.folder"),
        Place::Background => tr.t("menu.place.background"),
        Place::Drive => tr.t("menu.place.drive"),
        Place::Files => tr.t("menu.place.files"),
    }
}

pub fn entry_problem(tr: Tr, p: &EntryProblem) -> String {
    match p {
        EntryProblem::EmptyLabel => tr.t("menu.problem.empty_label"),
        EntryProblem::LabelTooLong => tr.t("menu.problem.label_too_long"),
        EntryProblem::NoPlace => tr.t("menu.problem.no_place"),
        EntryProblem::ProgramNotFound => tr.t("menu.problem.program_not_found"),
        EntryProblem::NotAnExe => tr.t("menu.problem.not_an_exe"),
        EntryProblem::LeadingAt => tr.t("menu.problem.leading_at"),
        EntryProblem::IconNotFound => tr.t("menu.problem.icon_not_found"),
        EntryProblem::DuplicateLabel(place) => {
            tr.t_args("menu.problem.duplicate_label", &[&place_name(tr, *place)])
        }
        EntryProblem::ShellOnFiles => tr.t("menu.problem.shell_on_files"),
    }
}

/// Why a new name for an existing entry is refused (the same texts as an
/// added entry's label problems).
pub fn rename_problem(tr: Tr, p: &RenameProblem) -> String {
    let as_entry = match p {
        RenameProblem::Empty => EntryProblem::EmptyLabel,
        RenameProblem::TooLong => EntryProblem::LabelTooLong,
        RenameProblem::LeadingAt => EntryProblem::LeadingAt,
    };
    entry_problem(tr, &as_entry)
}

/// The state of an existing right-click entry.
pub fn existing_state(tr: Tr, s: ExistingState) -> String {
    match s {
        ExistingState::Shown => tr.t("menu.state.shown"),
        ExistingState::HiddenByWinTune => tr.t("menu.state.hidden"),
        ExistingState::HiddenElsewhere => tr.t("menu.state.hidden_elsewhere"),
    }
}

/// Why WinTune cannot change an existing entry.
pub fn locked(tr: Tr, l: &Locked) -> String {
    match l {
        Locked::MachineWide => tr.t("menu.locked.machine"),
        Locked::Unreadable(detail) => tr.t_args("menu.locked.unreadable", &[detail]),
    }
}

/// The state of a startup app.
pub fn startup_state(tr: Tr, s: StartupState) -> String {
    match s {
        StartupState::On => tr.t("startup.state.on"),
        StartupState::Off => tr.t("startup.state.off"),
        StartupState::OffElsewhere => tr.t("startup.state.off_elsewhere"),
    }
}

/// Why WinTune cannot change a startup app.
pub fn startup_lock(tr: Tr, l: &StartupLock) -> String {
    match l {
        StartupLock::Unreadable(detail) => tr.t_args("startup.locked.unreadable", &[detail]),
        StartupLock::UnknownShape => tr.t("startup.locked.unknown"),
        StartupLock::OffForEveryone => tr.t("startup.locked.machine"),
        StartupLock::AllUsersOnly => tr.t("startup.locked.all_users"),
    }
}

/// Where a startup app comes from.
pub fn startup_source(tr: Tr, s: Source) -> String {
    match s {
        Source::UserRun => tr.t("startup.source.user_run"),
        Source::MachineRun => tr.t("startup.source.machine_run"),
        Source::MachineRun32 => tr.t("startup.source.machine_run32"),
        Source::UserFolder => tr.t("startup.source.user_folder"),
        Source::CommonFolder => tr.t("startup.source.common_folder"),
    }
}

/// Why an environment variable edit is refused.
pub fn env_problem(tr: Tr, p: &EnvProblem) -> String {
    match p {
        EnvProblem::EmptyName => tr.t("env.problem.empty_name"),
        EnvProblem::NameHasEquals => tr.t("env.problem.name_equals"),
        EnvProblem::NameHasNul => tr.t("env.problem.name_nul"),
        EnvProblem::NameTooLong => tr.t("env.problem.name_too_long"),
        EnvProblem::NameTaken(name) => tr.t_args("env.problem.name_taken", &[name]),
        EnvProblem::PathName => tr.t("env.problem.path_name"),
        EnvProblem::EmptyValue => tr.t("env.problem.empty_value"),
        EnvProblem::ValueTooLong => tr.t("env.problem.value_too_long"),
        EnvProblem::ValueHasNul => tr.t("env.problem.value_nul"),
        EnvProblem::EmptyEntry => tr.t("env.problem.empty_entry"),
        EnvProblem::EntryHasSemicolon => tr.t("env.problem.entry_semicolon"),
        EnvProblem::Gone(name) => tr.t_args("env.problem.gone", &[name]),
        EnvProblem::NotText(name) => tr.t_args("env.problem.not_text", &[name]),
        EnvProblem::Twice(name) => tr.t_args("env.problem.twice", &[name]),
        EnvProblem::ChangedSinceScan(name) => tr.t_args("env.problem.changed_since_scan", &[name]),
    }
}

/// What an environment Apply asks the user to confirm first.
pub fn env_warning(tr: Tr, w: &EnvWarning) -> String {
    match w {
        EnvWarning::Removes(name) => tr.t_args("env.warning.removes", &[name]),
        EnvWarning::PathTooLong(len) => tr.t_args("env.warning.path_too_long", &[len]),
        EnvWarning::PathChangedElsewhere => tr.t("env.warning.path_changed"),
    }
}

/// The title of a mouse and keyboard setting.
pub fn mk_title(tr: Tr, id: SettingId) -> String {
    match id {
        SettingId::PointerSpeed => tr.t("mk.pointer_speed.title"),
        SettingId::PointerPrecision => tr.t("mk.pointer_precision.title"),
        SettingId::PointerTrails => tr.t("mk.pointer_trails.title"),
        SettingId::PointerSonar => tr.t("mk.pointer_sonar.title"),
        SettingId::PointerVanish => tr.t("mk.pointer_vanish.title"),
        SettingId::SnapToDefault => tr.t("mk.snap_to_default.title"),
        SettingId::SwapButtons => tr.t("mk.swap_buttons.title"),
        SettingId::DoubleClickTime => tr.t("mk.double_click_time.title"),
        SettingId::ClickLock => tr.t("mk.click_lock.title"),
        SettingId::ClickLockTime => tr.t("mk.click_lock_time.title"),
        SettingId::WheelLines => tr.t("mk.wheel_lines.title"),
        SettingId::WheelChars => tr.t("mk.wheel_chars.title"),
        SettingId::ScrollInactive => tr.t("mk.scroll_inactive.title"),
        SettingId::KeyRepeatDelay => tr.t("mk.key_repeat_delay.title"),
        SettingId::KeyRepeatRate => tr.t("mk.key_repeat_rate.title"),
        SettingId::HoverTime => tr.t("mk.hover_time.title"),
        SettingId::MenuShowDelay => tr.t("mk.menu_show_delay.title"),
        SettingId::DragFullWindows => tr.t("mk.drag_full_windows.title"),
    }
}

/// The line under a setting's title, for the settings that have one.
pub fn mk_description(tr: Tr, id: SettingId) -> Option<String> {
    let text = match id {
        SettingId::PointerPrecision => tr.t("mk.pointer_precision.description"),
        SettingId::ClickLock => tr.t("mk.click_lock.description"),
        SettingId::ClickLockTime => tr.t("mk.click_lock_time.description"),
        SettingId::KeyRepeatDelay => tr.t("mk.key_repeat_delay.description"),
        SettingId::KeyRepeatRate => tr.t("mk.key_repeat_rate.description"),
        SettingId::HoverTime => tr.t("mk.hover_time.description"),
        SettingId::MenuShowDelay => tr.t("mk.menu_show_delay.description"),
        SettingId::PointerSpeed
        | SettingId::PointerTrails
        | SettingId::PointerSonar
        | SettingId::PointerVanish
        | SettingId::SnapToDefault
        | SettingId::SwapButtons
        | SettingId::DoubleClickTime
        | SettingId::WheelLines
        | SettingId::WheelChars
        | SettingId::ScrollInactive
        | SettingId::DragFullWindows => return None,
    };
    Some(text)
}

/// The title of a section of the Mouse & keyboard page.
pub fn mk_section(tr: Tr, s: Section) -> String {
    match s {
        Section::Pointer => tr.t("mk.section.pointer"),
        Section::Buttons => tr.t("mk.section.buttons"),
        Section::Wheel => tr.t("mk.section.wheel"),
        Section::Keyboard => tr.t("mk.section.keyboard"),
        Section::WindowsMenus => tr.t("mk.section.windows"),
    }
}

/// A setting's value as the page shows it ("On", "500 ms", "One screen at a
/// time", "{6, 10, 1}"). Without an id (a key this version does not know),
/// a number is shown as it is.
pub fn mk_value(tr: Tr, id: Option<SettingId>, v: &SettingValue) -> String {
    match *v {
        SettingValue::Flag(true) => tr.t("mk.value.on"),
        SettingValue::Flag(false) => tr.t("mk.value.off"),
        SettingValue::Mouse([t1, t2, accel]) => format!("{{{t1}, {t2}, {accel}}}"),
        SettingValue::Number(n) => {
            use SettingId::*;
            match (id, n) {
                (Some(WheelLines), WHEEL_PAGESCROLL) => tr.t("mk.value.one_screen"),
                (Some(WheelLines), 0) => tr.t("mk.value.no_scroll"),
                (Some(PointerTrails), 0 | 1) | (Some(ScrollInactive), 0) => tr.t("mk.value.off"),
                (Some(ScrollInactive), 1 | 2) => tr.t("mk.value.on"),
                (Some(DoubleClickTime | ClickLockTime | HoverTime | MenuShowDelay), _) => {
                    tr.t_args("mk.value.ms", &[&n])
                }
                _ => n.to_string(),
            }
        }
    }
}

/// A setting named by its stored key: its title, else the raw key.
fn mk_key_name(tr: Tr, key: &str) -> String {
    match SettingId::from_key(key) {
        Some(id) => mk_title(tr, id),
        None => key.to_string(),
    }
}

/// Why a mouse and keyboard Apply or Restore was refused (nothing written).
pub fn mk_problem(tr: Tr, p: &MkProblem) -> String {
    match p {
        MkProblem::OutOfRange(id) => tr.t_args("mk.problem.out_of_range", &[&mk_title(tr, *id)]),
        MkProblem::UnknownSetting(key) => tr.t_args("mk.problem.unknown", &[&mk_key_name(tr, key)]),
        MkProblem::Unreadable { id, code } => {
            tr.t_args("mk.problem.unreadable", &[&mk_title(tr, *id), code])
        }
        MkProblem::WrongAccount { process, session } => {
            tr.t_args("mk.problem.wrong_account", &[process, session])
        }
        MkProblem::AccountUnknown(why) => tr.t_args("mk.problem.account_unknown", &[why]),
        MkProblem::NotSaved(why) => tr.t_args("mk.problem.not_saved", &[why]),
        MkProblem::NoOriginal(key) => tr.t_args("mk.problem.no_original", &[&mk_key_name(tr, key)]),
    }
}

/// Why one setting of a mouse and keyboard job failed.
pub fn mk_failure(tr: Tr, f: &MkFailure) -> String {
    match f {
        MkFailure::SetFailed { id, code } => {
            tr.t_args("mk.failure.set", &[&mk_title(tr, *id), code])
        }
        MkFailure::Mismatch { id, wanted, read } => tr.t_args(
            "mk.failure.mismatch",
            &[
                &mk_title(tr, *id),
                &mk_value(tr, Some(*id), read),
                &mk_value(tr, Some(*id), wanted),
            ],
        ),
        MkFailure::Unverified { id, code } => {
            tr.t_args("mk.failure.unverified", &[&mk_title(tr, *id), code])
        }
        MkFailure::StoreNotSaved(why) => tr.t_args("mk.failure.store", &[why]),
    }
}

pub fn mk_issue(tr: Tr, issue: &MkIssue) -> String {
    match issue {
        MkIssue::Problem(p) => mk_problem(tr, p),
        MkIssue::Failure(f) => mk_failure(tr, f),
    }
}

/// The two Visual effects failures that say the effects gated by UI effects
/// were not written (review T3-C6); `title` is the effect's translated
/// title. `None` for every other failure, translated with the rest of the
/// module's messages.
pub fn ve_not_written(tr: Tr, f: &VeFailure, title: &str) -> Option<String> {
    match f {
        VeFailure::RereadFailed { code, .. } => {
            Some(tr.t_args("ve.failure.reread", &[&title, code]))
        }
        VeFailure::GatedNotSaved(why) => Some(tr.t_args("ve.failure.gated_not_saved", &[why])),
        _ => None,
    }
}

/// The title of a visual effect.
pub fn ve_title(tr: Tr, id: EffectId) -> String {
    tr.t(match id {
        EffectId::UiEffects => "ve.ui_effects.title",
        EffectId::WindowAnimation => "ve.window_animation.title",
        EffectId::ClientAreaAnimation => "ve.client_area_animation.title",
        EffectId::ComboboxAnimation => "ve.combobox_animation.title",
        EffectId::ListboxSmoothScroll => "ve.listbox_smooth_scroll.title",
        EffectId::MenuAnimation => "ve.menu_animation.title",
        EffectId::MenuFade => "ve.menu_fade.title",
        EffectId::SelectionFade => "ve.selection_fade.title",
        EffectId::TooltipAnimation => "ve.tooltip_animation.title",
        EffectId::TooltipFade => "ve.tooltip_fade.title",
        EffectId::CursorShadow => "ve.cursor_shadow.title",
        EffectId::DropShadow => "ve.drop_shadow.title",
        EffectId::FontSmoothing => "ve.font_smoothing.title",
        EffectId::FontSmoothingType => "ve.font_smoothing_type.title",
        EffectId::CleartypeContrast => "ve.cleartype_contrast.title",
        EffectId::CaretWidth => "ve.caret_width.title",
        EffectId::FocusBorderWidth => "ve.focus_border_width.title",
        EffectId::FocusBorderHeight => "ve.focus_border_height.title",
    })
}

/// The line under an effect's title, for the effects that have one.
pub fn ve_description(tr: Tr, id: EffectId) -> Option<String> {
    (id == EffectId::UiEffects).then(|| tr.t("ve.ui_effects.description"))
}

/// The title of a section of the Visual effects page.
pub fn ve_section(tr: Tr, s: VeSection) -> String {
    tr.t(match s {
        VeSection::UiEffects => "ve.section.ui_effects",
        VeSection::Animations => "ve.section.animations",
        VeSection::MenusTooltips => "ve.section.menus",
        VeSection::Shadows => "ve.section.shadows",
        VeSection::Text => "ve.section.text",
        VeSection::CaretFocus => "ve.section.caret",
    })
}

/// `n` with its digits grouped by threes, `sep` between the groups.
fn grouped(n: u32, sep: &str) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push_str(sep);
        }
        out.push(c);
    }
    out
}

/// An effect's value as the page shows it ("On", "Slide", "ClearType",
/// "1,200", "2 px"). Without an id (a key this version does not know), a
/// flag is On / Off and a number is shown as it is.
pub fn ve_value(tr: Tr, id: Option<EffectId>, v: &SettingValue) -> String {
    use crate::visual_effects::{FE_CLEARTYPE, FE_STANDARD};
    use EffectId::*;
    match *v {
        SettingValue::Flag(on) => match (id, on) {
            (Some(MenuFade | TooltipFade), true) => tr.t("ve.value.fade"),
            (Some(MenuFade | TooltipFade), false) => tr.t("ve.value.slide"),
            (_, true) => tr.t("ve.value.on"),
            (_, false) => tr.t("ve.value.off"),
        },
        SettingValue::Number(n) => match id {
            Some(FontSmoothingType) if n == FE_STANDARD => tr.t("ve.value.standard"),
            Some(FontSmoothingType) if n == FE_CLEARTYPE => tr.t("ve.value.cleartype"),
            Some(FontSmoothingType) => tr.t_args("ve.value.unknown", &[&n]),
            Some(CleartypeContrast) => grouped(n, &tr.t("ve.value.thousands")),
            Some(CaretWidth | FocusBorderWidth | FocusBorderHeight) => {
                tr.t_args("ve.value.px", &[&n])
            }
            _ => n.to_string(),
        },
        SettingValue::Mouse([a, b, c]) => format!("{{{a}, {b}, {c}}}"),
    }
}

/// An effect named by its stored key: its title, else the raw key.
fn ve_key_name(tr: Tr, key: &str) -> String {
    match EffectId::from_key(key) {
        Some(id) => ve_title(tr, id),
        None => key.to_string(),
    }
}

/// Why a visual effects Apply or Restore was refused (nothing written).
pub fn ve_problem(tr: Tr, p: &VeProblem) -> String {
    match p {
        VeProblem::OutOfRange(id) => tr.t_args("ve.problem.out_of_range", &[&ve_title(tr, *id)]),
        VeProblem::UnknownSetting(key) => tr.t_args("ve.problem.unknown", &[&ve_key_name(tr, key)]),
        VeProblem::Unreadable { id, code } => {
            tr.t_args("ve.problem.unreadable", &[&ve_title(tr, *id), code])
        }
        VeProblem::WrongAccount { process, session } => {
            tr.t_args("ve.problem.wrong_account", &[process, session])
        }
        VeProblem::AccountUnknown(why) => tr.t_args("ve.problem.account_unknown", &[why]),
        VeProblem::NotSaved(why) => tr.t_args("ve.problem.not_saved", &[why]),
        VeProblem::NoOriginal(key) => tr.t_args("ve.problem.no_original", &[&ve_key_name(tr, key)]),
    }
}

/// Why one effect of a visual effects job failed. The two failures that
/// say gated rows were not written read as [`ve_not_written`] gives them.
pub fn ve_failure(tr: Tr, f: &VeFailure) -> String {
    match f {
        VeFailure::SetFailed { id, code } => {
            tr.t_args("ve.failure.set", &[&ve_title(tr, *id), code])
        }
        VeFailure::Mismatch { id, wanted, read } => tr.t_args(
            "ve.failure.mismatch",
            &[
                &ve_title(tr, *id),
                &ve_value(tr, Some(*id), read),
                &ve_value(tr, Some(*id), wanted),
            ],
        ),
        VeFailure::Unverified { id, code } => {
            tr.t_args("ve.failure.unverified", &[&ve_title(tr, *id), code])
        }
        VeFailure::HeldByMaster { id, .. } => tr.t_args("ve.failure.held", &[&ve_title(tr, *id)]),
        VeFailure::StoreNotSaved(why) => tr.t_args("ve.failure.store", &[why]),
        VeFailure::RereadFailed { id, .. } => {
            ve_not_written(tr, f, &ve_title(tr, *id)).unwrap_or_default()
        }
        // No title: the text names UI effects and the rows it gates itself.
        VeFailure::GatedNotSaved(_) => ve_not_written(tr, f, "").unwrap_or_default(),
    }
}

pub fn ve_issue(tr: Tr, issue: &VeIssue) -> String {
    match issue {
        VeIssue::Problem(p) => ve_problem(tr, p),
        VeIssue::Failure(f) => ve_failure(tr, f),
    }
}

/// The restore question's line for the master's companions: "Also
/// restores {n} effects: {titles}".
pub fn ve_companions(tr: Tr, n: usize, titles: &[String]) -> String {
    let key = if n == 1 {
        "ve.also_restores_one"
    } else {
        "ve.also_restores"
    };
    tr.t_args(key, &[&n, &titles.join(", ")])
}

/// The title of a region format.
pub fn rf_title(tr: Tr, id: RegionId) -> String {
    use RegionId::*;
    tr.t(match id {
        ShortDate => "rf.title.short_date",
        LongDate => "rf.title.long_date",
        FirstDayOfWeek => "rf.title.first_day_of_week",
        FirstWeekOfYear => "rf.title.first_week_of_year",
        LongTime => "rf.title.long_time",
        ShortTime => "rf.title.short_time",
        AmSymbol => "rf.title.am_symbol",
        PmSymbol => "rf.title.pm_symbol",
        DecimalSymbol => "rf.title.decimal_symbol",
        GroupingSymbol => "rf.title.grouping_symbol",
        DigitGrouping => "rf.title.digit_grouping",
        DecimalDigits => "rf.title.decimal_digits",
        LeadingZero => "rf.title.leading_zero",
        NegativeNumberFormat => "rf.title.negative_number_format",
        ListSeparator => "rf.title.list_separator",
        Measurement => "rf.title.measurement",
        CurrencySymbol => "rf.title.currency_symbol",
        CurrencyPositiveFormat => "rf.title.currency_positive_format",
        CurrencyNegativeFormat => "rf.title.currency_negative_format",
        CurrencyDecimalDigits => "rf.title.currency_decimal_digits",
        CurrencyDecimalSymbol => "rf.title.currency_decimal_symbol",
        CurrencyGroupingSymbol => "rf.title.currency_grouping_symbol",
    })
}

/// The line under a region format's title.
pub fn rf_description(tr: Tr, id: RegionId) -> String {
    use RegionId::*;
    tr.t(match id {
        ShortDate => "rf.desc.short_date",
        LongDate => "rf.desc.long_date",
        FirstDayOfWeek => "rf.desc.first_day_of_week",
        FirstWeekOfYear => "rf.desc.first_week_of_year",
        LongTime => "rf.desc.long_time",
        ShortTime => "rf.desc.short_time",
        AmSymbol => "rf.desc.am_symbol",
        PmSymbol => "rf.desc.pm_symbol",
        DecimalSymbol => "rf.desc.decimal_symbol",
        GroupingSymbol => "rf.desc.grouping_symbol",
        DigitGrouping => "rf.desc.digit_grouping",
        DecimalDigits => "rf.desc.decimal_digits",
        LeadingZero => "rf.desc.leading_zero",
        NegativeNumberFormat => "rf.desc.negative_number_format",
        ListSeparator => "rf.desc.list_separator",
        Measurement => "rf.desc.measurement",
        CurrencySymbol => "rf.desc.currency_symbol",
        CurrencyPositiveFormat => "rf.desc.currency_positive_format",
        CurrencyNegativeFormat => "rf.desc.currency_negative_format",
        CurrencyDecimalDigits => "rf.desc.currency_decimal_digits",
        CurrencyDecimalSymbol => "rf.desc.currency_decimal_symbol",
        CurrencyGroupingSymbol => "rf.desc.currency_grouping_symbol",
    })
}

/// The title of a section of the Region formats page.
pub fn rf_section(tr: Tr, s: RfSection) -> String {
    tr.t(match s {
        RfSection::Date => "rf.section.date",
        RfSection::Time => "rf.section.time",
        RfSection::Numbers => "rf.section.numbers",
        RfSection::Currency => "rf.section.currency",
    })
}

/// The label of an enumeration value of `id` that has a fixed one: the day,
/// week, measurement and leading zero rows.
fn rf_label(tr: Tr, id: RegionId, v: &str) -> Option<String> {
    use RegionId::*;
    let key = match (id, v) {
        (FirstDayOfWeek, "0") => "rf.value.day.0",
        (FirstDayOfWeek, "1") => "rf.value.day.1",
        (FirstDayOfWeek, "2") => "rf.value.day.2",
        (FirstDayOfWeek, "3") => "rf.value.day.3",
        (FirstDayOfWeek, "4") => "rf.value.day.4",
        (FirstDayOfWeek, "5") => "rf.value.day.5",
        (FirstDayOfWeek, "6") => "rf.value.day.6",
        (FirstWeekOfYear, "0") => "rf.value.week.0",
        (FirstWeekOfYear, "1") => "rf.value.week.1",
        (FirstWeekOfYear, "2") => "rf.value.week.2",
        (Measurement, "0") => "rf.value.metric",
        (Measurement, "1") => "rf.value.us",
        (LeadingZero, "1") => "rf.value.on",
        (LeadingZero, "0") => "rf.value.off",
        _ => return None,
    };
    Some(tr.t(key))
}

/// A format's value as History and the saved originals show it (spec 5.12):
/// a picture as its text; a symbol quoted, with its code points when it has
/// an invisible character, `(empty)` when empty; the day, week, measurement
/// and leading zero rows by label; the three format enumerations by Learn's
/// own example (`.` and `$`); digit grouping and both digit counts raw
/// (ruling R8). An enumeration value outside the documented ones is
/// "Unknown (…)". Without an id (a key this version does not know), the
/// value is shown as it is.
pub fn rf_value(tr: Tr, id: Option<RegionId>, v: &str) -> String {
    use RegionId::*;
    let Some(id) = id else {
        return v.to_string();
    };
    match id.control() {
        RfControl::Picture(_) => return v.to_string(),
        RfControl::Symbol => return symbol_text(v).unwrap_or_else(|| tr.t("rf.value.empty")),
        RfControl::Choice | RfControl::Toggle | RfControl::Segmented => {}
    }
    if !id.choices().contains(&v) {
        return tr.t_args("rf.value.unknown", &[&v]);
    }
    let sample = match id {
        NegativeNumberFormat => negative_number_sample(v, "."),
        CurrencyPositiveFormat => currency_positive_sample(v, ".", "$"),
        CurrencyNegativeFormat => currency_negative_sample(v, ".", "$"),
        _ => None,
    };
    sample
        .or_else(|| rf_label(tr, id, v))
        .unwrap_or_else(|| v.to_string())
}

/// Why a value may not be written.
pub fn rf_rule(tr: Tr, rule: RfRule) -> String {
    match rule {
        RfRule::TooLong { max } => tr.t_args("rf.rule.too_long", &[&max]),
        RfRule::Nul => tr.t("rf.rule.nul"),
        RfRule::Control => tr.t("rf.rule.control"),
        RfRule::Empty => tr.t("rf.rule.empty"),
        RfRule::Digit => tr.t("rf.rule.digit"),
        RfRule::NotInRange => tr.t("rf.rule.not_in_range"),
        RfRule::SameSymbols => tr.t("rf.rule.same_symbols"),
        RfRule::UnbalancedQuote => tr.t("rf.rule.unbalanced_quote"),
        RfRule::Letter(c) => tr.t_args("rf.rule.letter", &[&c]),
        RfRule::NoDatePart => tr.t("rf.rule.no_date_part"),
        RfRule::NoHour => tr.t("rf.rule.no_hour"),
        RfRule::Semicolon => tr.t("rf.rule.semicolon"),
    }
}

/// A format named by its stored key: its title, else the raw key.
fn rf_key_name(tr: Tr, key: &str) -> String {
    match RegionId::from_key(key) {
        Some(id) => rf_title(tr, id),
        None => key.to_string(),
    }
}

/// Why a region formats Apply or Restore was refused (nothing written).
pub fn rf_problem(tr: Tr, p: &RfProblem) -> String {
    match p {
        RfProblem::Invalid { id, rule } => tr.t_args(
            "rf.problem.invalid",
            &[&rf_title(tr, *id), &rf_rule(tr, *rule)],
        ),
        RfProblem::UnknownSetting(key) => tr.t_args("rf.problem.unknown", &[&rf_key_name(tr, key)]),
        RfProblem::Unreadable { id, code } => {
            tr.t_args("rf.problem.unreadable", &[&rf_title(tr, *id), code])
        }
        RfProblem::LocaleUnknown(code) => tr.t_args("rf.problem.locale_unknown", &[code]),
        RfProblem::LocaleChanged { scanned, now } => {
            tr.t_args("rf.problem.locale_changed", &[scanned, now])
        }
        RfProblem::WrongAccount { process, session } => {
            tr.t_args("rf.problem.wrong_account", &[process, session])
        }
        RfProblem::AccountUnknown(why) => tr.t_args("rf.problem.account_unknown", &[why]),
        RfProblem::NotSaved(why) => tr.t_args("rf.problem.not_saved", &[why]),
        RfProblem::NoOriginal(key) => tr.t_args("rf.problem.no_original", &[&rf_key_name(tr, key)]),
    }
}

/// Why one format of a region formats job failed.
pub fn rf_failure(tr: Tr, f: &RfFailure) -> String {
    match f {
        RfFailure::SetFailed { id, code } => {
            tr.t_args("rf.failure.set", &[&rf_title(tr, *id), code])
        }
        RfFailure::Mismatch { id, wanted, read } => tr.t_args(
            "rf.failure.mismatch",
            &[
                &rf_title(tr, *id),
                &rf_value(tr, Some(*id), read),
                &rf_value(tr, Some(*id), wanted),
            ],
        ),
        RfFailure::Unverified { id, code } => {
            tr.t_args("rf.failure.unverified", &[&rf_title(tr, *id), code])
        }
        RfFailure::StoreNotSaved(why) => tr.t_args("rf.failure.store", &[why]),
    }
}

pub fn rf_issue(tr: Tr, issue: &RfIssue) -> String {
    match issue {
        RfIssue::Problem(p) => rf_problem(tr, p),
        RfIssue::Failure(f) => rf_failure(tr, f),
    }
}

/// The title of an accessibility setting.
pub fn ak_title(tr: Tr, id: AkId) -> String {
    use AkId::*;
    tr.t(match id {
        StickyKeys => "ak.title.sticky_keys",
        StickyShortcut => "ak.title.sticky_shortcut",
        StickyLock => "ak.title.sticky_lock",
        StickyTwoKeysOff => "ak.title.sticky_two_keys_off",
        StickySound => "ak.title.sticky_sound",
        FilterKeys => "ak.title.filter_keys",
        FilterShortcut => "ak.title.filter_shortcut",
        FilterBeep => "ak.title.filter_beep",
        ToggleKeys => "ak.title.toggle_keys",
        ToggleShortcut => "ak.title.toggle_shortcut",
        MouseKeys => "ak.title.mouse_keys",
        MouseShortcut => "ak.title.mouse_shortcut",
        MouseSpeed => "ak.title.mouse_speed",
        MouseAcceleration => "ak.title.mouse_acceleration",
        MouseModifiers => "ak.title.mouse_modifiers",
        MouseNumlock => "ak.title.mouse_numlock",
        KeyboardCues => "ak.title.keyboard_cues",
        NotificationTime => "ak.title.notification_time",
    })
}

/// The line under an accessibility setting's title.
pub fn ak_description(tr: Tr, id: AkId) -> String {
    use AkId::*;
    tr.t(match id {
        StickyKeys => "ak.desc.sticky_keys",
        StickyShortcut => "ak.desc.sticky_shortcut",
        StickyLock => "ak.desc.sticky_lock",
        StickyTwoKeysOff => "ak.desc.sticky_two_keys_off",
        StickySound => "ak.desc.sticky_sound",
        FilterKeys => "ak.desc.filter_keys",
        FilterShortcut => "ak.desc.filter_shortcut",
        FilterBeep => "ak.desc.filter_beep",
        ToggleKeys => "ak.desc.toggle_keys",
        ToggleShortcut => "ak.desc.toggle_shortcut",
        MouseKeys => "ak.desc.mouse_keys",
        MouseShortcut => "ak.desc.mouse_shortcut",
        MouseSpeed => "ak.desc.mouse_speed",
        MouseAcceleration => "ak.desc.mouse_acceleration",
        MouseModifiers => "ak.desc.mouse_modifiers",
        MouseNumlock => "ak.desc.mouse_numlock",
        KeyboardCues => "ak.desc.keyboard_cues",
        NotificationTime => "ak.desc.notification_time",
    })
}

/// The title of a section of the Accessibility keys page.
pub fn ak_section(tr: Tr, s: AkSection) -> String {
    tr.t(match s {
        AkSection::Sticky => "ak.section.sticky",
        AkSection::Filter => "ak.section.filter",
        AkSection::Toggle => "ak.section.toggle",
        AkSection::Mouse => "ak.section.mouse",
        AkSection::Keyboard => "ak.section.keyboard",
    })
}

/// A structure by its section's name; the two plain values by their row's
/// title.
pub fn ak_block(tr: Tr, block: Block) -> String {
    match block {
        Block::StickyKeys => ak_section(tr, AkSection::Sticky),
        Block::FilterKeys => ak_section(tr, AkSection::Filter),
        Block::ToggleKeys => ak_section(tr, AkSection::Toggle),
        Block::MouseKeys => ak_section(tr, AkSection::Mouse),
        Block::KeyboardCues => ak_title(tr, AkId::KeyboardCues),
        Block::MessageDuration => ak_title(tr, AkId::NotificationTime),
    }
}

/// Milliseconds as seconds with one decimal, the separator of the UI
/// language: "3.0 s", "3,0 s" (ruling R9).
pub fn ak_seconds(tr: Tr, ms: u32) -> String {
    let tenths = (u64::from(ms) + 50) / 100;
    let number = format!("{}{}{}", tenths / 10, tr.t("ak.decimal_point"), tenths % 10);
    tr.t_args("ak.value.seconds_short", &[&number])
}

/// A notification time: whole minutes from 60 s on, else seconds.
pub fn ak_duration(tr: Tr, secs: u32) -> String {
    if secs >= 60 && secs.is_multiple_of(60) {
        let n = secs / 60;
        if tr.is_one(n as usize) {
            tr.t_args("ak.value.minutes_one", &[&n])
        } else {
            tr.t_args("ak.value.minutes", &[&n])
        }
    } else if tr.is_one(secs as usize) {
        tr.t_args("ak.value.seconds_one", &[&secs])
    } else {
        tr.t_args("ak.value.seconds", &[&secs])
    }
}

/// A setting's value as History and the page show it: "On", "Num Lock on",
/// "80", "3.0 s", "5 seconds". Without an id (a key this version does not
/// know), a flag is On / Off and a number is shown as it is.
pub fn ak_value(tr: Tr, id: Option<AkId>, v: &AkValue) -> String {
    match (id, *v) {
        (Some(AkId::MouseNumlock), AkValue::Flag(true)) => tr.t("ak.value.numlock_on"),
        (Some(AkId::MouseNumlock), AkValue::Flag(false)) => tr.t("ak.value.numlock_off"),
        (_, AkValue::Flag(true)) => tr.t("ak.value.on"),
        (_, AkValue::Flag(false)) => tr.t("ak.value.off"),
        (Some(AkId::MouseAcceleration), AkValue::Number(n)) => ak_seconds(tr, n),
        (Some(AkId::NotificationTime), AkValue::Number(n)) => ak_duration(tr, n),
        (_, AkValue::Number(n)) => n.to_string(),
    }
}

/// Why a wanted value may not be written.
pub fn ak_rule(tr: Tr, rule: AkRule) -> String {
    match rule {
        AkRule::WrongShape => tr.t("ak.rule.wrong_shape"),
        AkRule::OutOfRange { min, max } => tr.t_args("ak.rule.out_of_range", &[&min, &max]),
        AkRule::NotAChoice => tr.t("ak.rule.not_a_choice"),
    }
}

/// A setting named by its stored key: its title, else the raw key.
fn ak_key_name(tr: Tr, key: &str) -> String {
    match AkId::from_key(key) {
        Some(id) => ak_title(tr, id),
        None => key.to_string(),
    }
}

/// Why an accessibility keys Apply or Restore was refused (nothing
/// written).
pub fn ak_problem(tr: Tr, p: &AkProblem) -> String {
    match p {
        AkProblem::Invalid { id, rule } => tr.t_args(
            "ak.problem.invalid",
            &[&ak_title(tr, *id), &ak_rule(tr, *rule)],
        ),
        AkProblem::UnknownSetting(key) => tr.t_args("ak.problem.unknown", &[&ak_key_name(tr, key)]),
        AkProblem::Unreadable { block, code } => {
            tr.t_args("ak.problem.unreadable", &[&ak_block(tr, *block), code])
        }
        AkProblem::WrongAccount { process, session } => {
            tr.t_args("ak.problem.wrong_account", &[process, session])
        }
        AkProblem::AccountUnknown(why) => tr.t_args("ak.problem.account_unknown", &[why]),
        AkProblem::NotSaved(why) => tr.t_args("ak.problem.not_saved", &[why]),
        AkProblem::NoOriginal(key) => tr.t_args("ak.problem.no_original", &[&ak_key_name(tr, key)]),
    }
}

/// What went wrong in an accessibility keys job after a write started. A
/// change Windows made to other rows of the structure names each of them.
pub fn ak_failure(tr: Tr, f: &AkFailure) -> String {
    match f {
        AkFailure::SetFailed { block, code } => {
            tr.t_args("ak.failure.set", &[&ak_block(tr, *block), code])
        }
        AkFailure::Unreadable { block, code } => {
            tr.t_args("ak.failure.unreadable", &[&ak_block(tr, *block), code])
        }
        AkFailure::Unverified { block, code } => {
            tr.t_args("ak.failure.unverified", &[&ak_block(tr, *block), code])
        }
        AkFailure::Mismatch { id, wanted, read } => tr.t_args(
            "ak.failure.mismatch",
            &[
                &ak_title(tr, *id),
                &ak_value(tr, Some(*id), read),
                &ak_value(tr, Some(*id), wanted),
            ],
        ),
        AkFailure::OtherBitsChanged { block, changes } => {
            let mut text = tr.t_args("ak.failure.other_bits_changed", &[&ak_block(tr, *block)]);
            let rows: Vec<String> = changes
                .rows
                .iter()
                .map(|(id, before, after)| {
                    tr.t_args(
                        "ak.failure.other_row",
                        &[
                            &ak_title(tr, *id),
                            &ak_value(tr, Some(*id), after),
                            &ak_value(tr, Some(*id), before),
                        ],
                    )
                })
                .collect();
            if !rows.is_empty() {
                text.push(' ');
                text.push_str(&rows.join("; "));
            }
            text
        }
        AkFailure::HeldByUiEffects => tr.t_args(
            "ak.failure.held_by_ui_effects",
            &[&ak_title(tr, AkId::KeyboardCues)],
        ),
        AkFailure::StoreNotSaved(why) => tr.t_args("ak.failure.store", &[why]),
    }
}

pub fn ak_issue(tr: Tr, issue: &AkIssue) -> String {
    match issue {
        AkIssue::Problem(p) => ak_problem(tr, p),
        AkIssue::Failure(f) => ak_failure(tr, f),
    }
}

/// The title of a user folder.
pub fn uf_title(tr: Tr, id: UfId) -> String {
    tr.t(match id {
        UfId::Desktop => "uf.title.desktop",
        UfId::Documents => "uf.title.documents",
        UfId::Downloads => "uf.title.downloads",
        UfId::Music => "uf.title.music",
        UfId::Pictures => "uf.title.pictures",
        UfId::Videos => "uf.title.videos",
    })
}

/// The line under a user folder's title.
pub fn uf_description(tr: Tr, id: UfId) -> String {
    tr.t(match id {
        UfId::Desktop => "uf.desc.desktop",
        UfId::Documents => "uf.desc.documents",
        UfId::Downloads => "uf.desc.downloads",
        UfId::Music => "uf.desc.music",
        UfId::Pictures => "uf.desc.pictures",
        UfId::Videos => "uf.desc.videos",
    })
}

/// Why a folder choice is refused.
pub fn uf_rule(tr: Tr, rule: UfRule) -> String {
    match rule {
        UfRule::Empty => tr.t("uf.rule.empty"),
        UfRule::NotAbsolute => tr.t("uf.rule.not_absolute"),
        UfRule::NetworkPath => tr.t("uf.rule.network_path"),
        UfRule::RelativeComponent => tr.t("uf.rule.relative_component"),
        UfRule::TrailingSpaceOrDot => tr.t("uf.rule.trailing_space_or_dot"),
        UfRule::TooLong => tr.t_args("uf.rule.too_long", &[&MAX_PATH_UNITS]),
        UfRule::Missing => tr.t("uf.rule.missing"),
        UfRule::NotADirectory => tr.t("uf.rule.not_a_directory"),
        UfRule::NotFixedDrive => tr.t("uf.rule.not_fixed_drive"),
        UfRule::DriveRoot => tr.t("uf.rule.drive_root"),
        UfRule::SameAsOther { other } => {
            tr.t_args("uf.rule.same_as_other", &[&uf_title(tr, other)])
        }
        UfRule::InsideOther { other } => tr.t_args("uf.rule.inside_other", &[&uf_title(tr, other)]),
        UfRule::ContainsOther { other } => {
            tr.t_args("uf.rule.contains_other", &[&uf_title(tr, other)])
        }
        UfRule::ProfileRoot => tr.t("uf.rule.profile_root"),
        UfRule::SystemLocation => tr.t("uf.rule.system_location"),
        UfRule::InsideOneDrive => tr.t("uf.rule.inside_onedrive"),
        UfRule::Unreadable(code) => tr.t_args("uf.rule.unreadable", &[&code_text(code)]),
    }
}

/// A folder named by its stored key: its title, else the raw key.
fn uf_key_name(tr: Tr, key: &str) -> String {
    match UfId::from_key(key) {
        Some(id) => uf_title(tr, id),
        None => key.to_string(),
    }
}

/// What Windows could not read, as a phrase for `uf.problem.unreadable`.
fn uf_read(tr: Tr, what: &UfRead) -> String {
    match what {
        UfRead::Folder(id) => tr.t_args("uf.read.folder", &[&uf_title(tr, *id)]),
        UfRead::Default(id) => tr.t_args("uf.read.default", &[&uf_title(tr, *id)]),
        UfRead::Places => tr.t("uf.read.places"),
    }
}

/// Why a user folders Apply or Restore was refused (nothing written).
pub fn uf_problem(tr: Tr, p: &UfProblem) -> String {
    match p {
        UfProblem::Invalid { id, rule } => tr.t_args(
            "uf.problem.invalid",
            &[&uf_title(tr, *id), &uf_rule(tr, *rule)],
        ),
        UfProblem::UnknownSetting(key) => tr.t_args("uf.problem.unknown", &[&uf_key_name(tr, key)]),
        UfProblem::Unreadable { what, code } => tr.t_args(
            "uf.problem.unreadable",
            &[&uf_read(tr, what), &code_text(*code)],
        ),
        UfProblem::WrongAccount { process, session } => {
            tr.t_args("uf.problem.wrong_account", &[process, session])
        }
        UfProblem::AccountUnknown(why) => tr.t_args("uf.problem.account_unknown", &[why]),
        UfProblem::PolicyUnknown(code) => {
            tr.t_args("uf.problem.policy_unknown", &[&code_text(*code)])
        }
        UfProblem::PolicyBlocked => tr.t("uf.problem.policy_blocked"),
        UfProblem::ManagedByOneDrive { id, by_policy } => tr.t_args(
            if *by_policy {
                "uf.problem.managed_policy"
            } else {
                "uf.problem.managed_onedrive"
            },
            &[&uf_title(tr, *id)],
        ),
        UfProblem::ManagedNetwork { id } => {
            tr.t_args("uf.problem.managed_network", &[&uf_title(tr, *id)])
        }
        UfProblem::NotSaved(why) => tr.t_args("uf.problem.not_saved", &[why]),
        UfProblem::NoOriginal(key) => tr.t_args("uf.problem.no_original", &[&uf_key_name(tr, key)]),
        UfProblem::OriginalMissing { id, path } => {
            tr.t_args("uf.problem.original_missing", &[&uf_title(tr, *id), path])
        }
    }
}

/// What went wrong in a user folders job after a write started.
pub fn uf_failure(tr: Tr, f: &UfFailure) -> String {
    match f {
        UfFailure::SetFailed { id, code } => {
            tr.t_args("uf.failure.set", &[&uf_title(tr, *id), &code_text(*code)])
        }
        UfFailure::NotCreated { id, code } => tr.t_args(
            "uf.failure.not_created",
            &[&uf_title(tr, *id), &code_text(*code)],
        ),
        UfFailure::Unverified { id, code } => tr.t_args(
            "uf.failure.unverified",
            &[&uf_title(tr, *id), &code_text(*code)],
        ),
        UfFailure::Mismatch { id, wanted, read } => {
            tr.t_args("uf.failure.mismatch", &[&uf_title(tr, *id), read, wanted])
        }
        UfFailure::StoreNotSaved(why) => tr.t_args("uf.failure.store", &[why]),
    }
}

pub fn uf_issue(tr: Tr, issue: &UfIssue) -> String {
    match issue {
        UfIssue::Problem(p) => uf_problem(tr, p),
        UfIssue::Failure(f) => uf_failure(tr, f),
    }
}

/// The pill of an entry: its state in the registry.
pub fn entry_status(tr: Tr, s: &EntryStatus) -> String {
    match s {
        EntryStatus::Applied => tr.t("menu.status.applied"),
        EntryStatus::NotApplied => tr.t("menu.status.not_applied"),
        EntryStatus::Changed(_) => tr.t("menu.status.changed"),
    }
}

pub fn drift_reason(tr: Tr, r: &DriftReason) -> String {
    match r {
        DriftReason::DefaultChanged {
            ext,
            found,
            expected,
        } => tr.t_args("drift.default_changed", &[ext, found, expected]),
        DriftReason::DefaultMissing { ext, expected } => {
            tr.t_args("drift.default_missing", &[ext, expected])
        }
        DriftReason::ProgIdMissing { prog_id } => tr.t_args("drift.prog_id_missing", &[prog_id]),
        DriftReason::ValueDiffers {
            field,
            expected,
            found,
        } => {
            let label = tr.t(match field {
                DriftField::Description => "drift.field.description",
                DriftField::Icon => "drift.field.icon",
                DriftField::OpenCommand => "drift.field.open_command",
            });
            tr.t_args("drift.value_differs", &[&label, expected, found])
        }
        DriftReason::UserChoice {
            choice,
            user,
            ext,
            prog_id,
        } => tr.t_args("drift.user_choice", &[choice, user, ext, prog_id]),
        DriftReason::UserOverride { user, ext, prog_id } => {
            tr.t_args("drift.user_override", &[user, ext, prog_id])
        }
    }
}

pub fn custom_reason(tr: Tr, c: &CustomReason) -> String {
    match c {
        CustomReason::UnexpectedValue { name, value } => {
            tr.t_args("custom.unexpected_value", &[name, value])
        }
        CustomReason::UnexpectedType { name } => tr.t_args("custom.unexpected_type", &[name]),
        CustomReason::Unreadable(e) => tr.t_args("custom.unreadable", &[e]),
    }
}

/// A store or config file that could not be loaded: the path and the raw
/// serde / OS detail inside a translated sentence.
pub fn load_error(tr: Tr, e: &LoadError) -> String {
    match e {
        LoadError::Corrupt { path, detail } => {
            tr.t_args("load.corrupt", &[&path.display(), detail])
        }
        LoadError::Unreadable { path, detail } => {
            tr.t_args("load.unreadable", &[&path.display(), detail])
        }
    }
}

pub fn tweak_title(tr: Tr, id: &str) -> String {
    tr.t(&format!("tweak.{id}.title"))
}

pub fn tweak_description(tr: Tr, id: &str) -> String {
    tr.t(&format!("tweak.{id}.description"))
}

pub fn group_title(tr: Tr, g: TweakGroup) -> String {
    tr.t(&format!("group.{}", g.id()))
}

/// A module label as stored in `history.jsonl` (always English), shown in
/// the current language. Unknown labels are kept as stored.
pub fn history_module(tr: Tr, stored: &str) -> String {
    match stored {
        "File associations" => tr.t("history.module.associations"),
        "Explorer & Taskbar" => tr.t("history.module.explorer"),
        "Start & Privacy" => tr.t("history.module.start"),
        "Context menu" => tr.t("history.module.context_menu"),
        "Startup apps" => tr.t("history.module.startup"),
        "Environment variables" => tr.t("history.module.environment"),
        "Mouse & keyboard" => tr.t("history.module.mouse_keyboard"),
        "Visual effects" => tr.t("history.module.visual_effects"),
        "Region formats" => tr.t("history.module.region_formats"),
        "Accessibility keys" => tr.t("history.module.accessibility_keys"),
        "User folders" => tr.t("history.module.user_folders"),
        other => other.to_string(),
    }
}

/// An action label as stored in `history.jsonl`, shown in the current
/// language. Unknown labels are kept as stored.
pub fn history_action(tr: Tr, stored: &str) -> String {
    match stored {
        "Apply" => tr.t("history.action.apply"),
        "Rollback" => tr.t("history.action.rollback"),
        "Restore" => tr.t("history.action.restore"),
        other => other.to_string(),
    }
}

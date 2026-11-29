//! The "Region formats" page: the regional format card, then the date,
//! time, number and currency formats, each row a picture dropdown, a symbol
//! field, a choice list, a toggle or a two-choice control. Choices stay
//! pending until Apply. The page is built on top of the app wiring in
//! `region_formats_state.rs` and `jobs.rs`.

use super::region_formats_state::RfPreset;
use super::{kit, polish, ActiveTab, WinTuneApp};
use crate::i18n::messages;
use crate::region_formats::{
    account_problem, check_value, currency_negative_sample, currency_positive_sample,
    digits_sample, grouping_sample, leading_zero_sample, negative_number_sample, PictureKind,
    RegionId, RfControl, RfProblem, RfSection,
};
use eframe::egui::{self, RichText};
use kit::{primary_button, secondary_button, space, text_size, PillKind};

/// One entry of a picture or choice dropdown. `value: None` is "Custom…".
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RfEntry {
    pub(super) value: Option<String>,
    pub(super) label: String,
    pub(super) enabled: bool,
    pub(super) hint: Option<String>,
}

impl RfEntry {
    fn value(value: &str, label: String) -> Self {
        RfEntry {
            value: Some(value.to_string()),
            label,
            enabled: true,
            hint: None,
        }
    }
}

/// What the user did on a row this frame.
enum RowAction {
    /// A dropdown entry or the `…` menu's "Windows default".
    Choose(String),
    /// The "Custom…" entry.
    Custom,
    /// Typed, toggled or switched.
    Set(String),
    Restore,
}

/// Everything one row draws, read before drawing (the previews need
/// `&mut self`).
struct RowModel {
    id: RegionId,
    title: String,
    description: String,
    /// The preview or sample of the shown value, or the rule it breaks.
    note: Option<String>,
    /// Why the control is disabled.
    reason: Option<String>,
    /// The pending value, else the live one; `None` for a locked row.
    shown: Option<String>,
    entries: Vec<RfEntry>,
    selected: usize,
    custom_open: bool,
    invalid: bool,
    pending: bool,
    default_value: Option<String>,
    default_label: String,
    default_hint: Option<String>,
    /// "Restore original", when a snapshot exists, and why it is disabled.
    restore: Option<(String, Option<String>)>,
}

/// `query` is trimmed and lower case; empty matches everything.
fn title_matches(query: &str, title: &str) -> bool {
    query.is_empty() || title.to_lowercase().contains(query)
}

fn secondary_line(ui: &mut egui::Ui, text: &str) {
    let p = kit::current_palette(ui.ctx());
    ui.label(
        RichText::new(text)
            .size(text_size::SECONDARY)
            .color(p.text_secondary),
    );
}

fn note_line(ui: &mut egui::Ui, text: &str) {
    let p = kit::current_palette(ui.ctx());
    ui.label(
        RichText::new(text)
            .size(text_size::BODY)
            .color(p.text_secondary),
    );
}

/// `kit::segmented`, greyed out and showing `reason` on hover while one is
/// given (as on Visual effects). Whether the user picked another option.
fn segmented_with_reason<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    value: &mut T,
    options: &[(T, &str)],
    reason: Option<&str>,
) -> bool {
    let resp = ui
        .add_enabled_ui(reason.is_none(), |ui| kit::segmented(ui, value, options))
        .inner;
    let resp = match reason {
        Some(reason) => resp.on_disabled_hover_text(reason),
        None => resp,
    };
    resp.changed()
}

impl WinTuneApp {
    pub(super) fn show_region_formats_tab(&mut self, ctx: &egui::Context) {
        // Before the panel, so the bar spans the whole page width and the
        // progress of a running job shows.
        self.rf_action_bar(ctx);
        let tr = self.tr;
        let name = tr.t("nav.region_formats");
        let subtitle = tr.t("rf.subtitle");
        let iso = tr.t("rf.preset.iso");
        let iso_hover = tr.t("rf.preset.iso_hover");
        let defaults = tr.t("rf.preset.defaults");
        let preset_reason = self.rf_preset_disabled_reason();
        let mut preset = None;
        Self::page_panel(ctx, |ui| {
            kit::page_header(ui, &["WinTune", &name], &name, Some(&subtitle), |ui| {
                // Right to left: "Format defaults" sits at the far right.
                for (which, label, hover) in [
                    (RfPreset::Defaults, &defaults, None),
                    (RfPreset::Iso, &iso, Some(&iso_hover)),
                ] {
                    let resp = ui.add_enabled(preset_reason.is_none(), secondary_button(label));
                    let resp = match (&preset_reason, hover) {
                        (Some(reason), _) => resp.on_disabled_hover_text(reason),
                        (None, Some(hover)) => resp.on_hover_text(hover),
                        (None, None) => resp,
                    };
                    if resp.clicked() {
                        preset = Some(which);
                    }
                }
            });
            secondary_line(ui, &tr.t("rf.header_note"));
            ui.add_space(space::S);
            self.rf_locale_card(ui);
            self.rf_search_box(ui);
            ui.add_space(space::S);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| self.rf_sections(ui));
        });
        if let Some(which) = preset {
            self.apply_rf_preset(which);
        }
    }

    /// The read error of `id` in the last scan, as the page words it.
    fn rf_unreadable(&self, id: RegionId) -> Option<String> {
        let error = self.rf_scan.as_ref()?.read_error(id)?;
        let problem = RfProblem::Unreadable {
            id,
            code: error.code,
        };
        Some(messages::rf_problem(self.tr, &problem))
    }

    /// Why the control of `id` is disabled: Windows could not read it, a job
    /// runs or the store is unreadable.
    pub(super) fn rf_control_disabled_reason(&self, id: RegionId) -> Option<String> {
        self.rf_unreadable(id)
            .or_else(|| self.busy_or_blocked(&self.rf_store_error))
    }

    /// The wrong-account (or unknown-account) text of the last scan.
    fn rf_account_text(&self) -> Option<String> {
        let problem = account_problem(&self.rf_scan.as_ref()?.account)?;
        Some(messages::rf_problem(self.tr, &problem))
    }

    /// Why the two preset buttons are disabled: a running job or an
    /// unreadable store, the wrong account, or no scan yet to build on.
    fn rf_preset_disabled_reason(&self) -> Option<String> {
        self.busy_or_blocked(&self.rf_store_error)
            .or_else(|| self.rf_account_text())
            .or_else(|| self.rf_scan.is_none().then(|| self.tr.t("rf.scanning")))
    }

    /// Why Apply is disabled: an unreadable store, the wrong account, a
    /// running job, a value that breaks a rule, or no change to write.
    fn rf_apply_disabled_reason(&self) -> Option<String> {
        let tr = self.tr;
        self.rf_blocked_reason()
            .or_else(|| self.rf_account_text())
            .or_else(|| self.busy_or_blocked(&None))
            .or_else(|| {
                self.rf_any_invalid()
                    .then(|| tr.t("rf.apply_blocked_invalid"))
            })
            .or_else(|| (self.rf_pending_count() == 0).then(|| tr.t("rf.nothing_to_apply")))
    }

    /// The page's bar: how much is not applied, Discard and Apply; or the
    /// job's progress while one runs. The count and Discard both come from
    /// the choices kept, as on Visual effects.
    fn rf_action_bar(&mut self, ctx: &egui::Context) {
        let tr = self.tr;
        let pending = self.rf_pending.len();
        let status = if pending > 0 {
            messages::pending(tr, pending)
        } else {
            tr.t("rf.up_to_date")
        };
        let disabled_reason = self.rf_apply_disabled_reason();
        let p = kit::current_palette(ctx);
        let apply_label = tr.t("tweaks.apply");
        let discard_label = tr.t("tweaks.discard");
        let can_discard = pending > 0;

        let (mut apply, mut discard) = (false, false);
        // Right to left: Apply sits at the far right.
        self.page_action_bar(ctx, Some(&status), |ui| {
            let resp = ui.add_enabled(disabled_reason.is_none(), primary_button(p, &apply_label));
            let resp = match &disabled_reason {
                Some(reason) => resp.on_disabled_hover_text(reason),
                None => resp,
            };
            apply = resp.clicked();
            if can_discard {
                discard = ui.add(secondary_button(&discard_label)).clicked();
            }
        });
        if apply {
            self.start_rf_apply(ctx);
        }
        if discard {
            self.discard_rf_changes();
        }
    }

    /// "Regional format: <display name> (<locale>)", the locale alone when
    /// the display name failed (ruling P5), "unknown" when the locale
    /// failed. `None` before the first scan.
    fn rf_locale_text(&self) -> Option<String> {
        let tr = self.tr;
        let scan = self.rf_scan.as_ref()?;
        Some(match (&scan.locale, &scan.display_name) {
            (Err(_), _) => tr.t("rf.locale_unknown"),
            (Ok(locale), Err(_)) => tr.t_args("rf.locale_card_name_only", &[locale]),
            (Ok(locale), Ok(name)) => tr.t_args("rf.locale_card", &[name, locale]),
        })
    }

    /// The card with the regional format and the button to Windows'
    /// region settings. Shown with the account banner too.
    fn rf_locale_card(&mut self, ui: &mut egui::Ui) {
        let Some(text) = self.rf_locale_text() else {
            return;
        };
        let button = self.tr.t("rf.open_settings");
        let clicked = kit::card(ui, |ui| {
            kit::SettingRow {
                icon: Some(kit::Icon::Region),
                title: &text,
                description: None,
                hover: None,
            }
            .show(ui, |ui| ui.add(secondary_button(&button)).clicked())
        });
        ui.add_space(space::S);
        if clicked && !(self.env.open_region_settings)() {
            let text = self.tr.t("rf.open_settings_failed");
            self.notify(kit::ToastKind::Error, text);
        }
    }

    fn rf_search_box(&mut self, ui: &mut egui::Ui) {
        let id = polish::search_box_id(ActiveTab::RegionFormats).expect("search box");
        let mut search = std::mem::take(&mut self.rf_search);
        let resp = kit::search_box(ui, id, &mut search, &self.tr.t("rf.search"));
        self.rf_search = search;
        self.focus_search_if_requested(&resp);
    }

    /// How Windows shows `picture`, or the page's error text.
    fn rf_preview_text(&mut self, kind: PictureKind, picture: &str) -> String {
        match self.rf_preview(kind, picture) {
            Ok(text) => text,
            Err(_) => self.tr.t("rf.preview_error"),
        }
    }

    /// "<preview> (<picture>)" (spec 5.2).
    fn rf_picture_label(&mut self, kind: PictureKind, picture: &str) -> String {
        format!("{} ({picture})", self.rf_preview_text(kind, picture))
    }

    /// The sample of a choice value of `id`, built from the symbols the
    /// samples use (spec 5.2, ruling R8); `None` for the rows without one
    /// and for a value outside the documented ones.
    fn rf_choice_sample(&self, id: RegionId, v: &str) -> Option<String> {
        use RegionId::*;
        let symbol = |id| self.rf_sample_symbol(id);
        match id {
            DigitGrouping => grouping_sample(v, &symbol(GroupingSymbol)),
            DecimalDigits => digits_sample(v, &symbol(DecimalSymbol)),
            CurrencyDecimalDigits => digits_sample(v, &symbol(CurrencyDecimalSymbol)),
            NegativeNumberFormat => negative_number_sample(v, &symbol(DecimalSymbol)),
            CurrencyPositiveFormat => {
                currency_positive_sample(v, &symbol(CurrencyDecimalSymbol), &symbol(CurrencySymbol))
            }
            CurrencyNegativeFormat => {
                currency_negative_sample(v, &symbol(CurrencyDecimalSymbol), &symbol(CurrencySymbol))
            }
            _ => None,
        }
    }

    /// The label of a choice value: its sample (a digit grouping one ends
    /// with its raw value, so the four stay apart with an empty symbol),
    /// else its `rf_value` label.
    fn rf_choice_label(&self, id: RegionId, v: &str) -> String {
        match self.rf_choice_sample(id, v) {
            Some(sample) if id == RegionId::DigitGrouping => format!("{sample} ({v})"),
            Some(sample) => sample,
            None => messages::rf_value(self.tr, Some(id), v),
        }
    }

    /// A value of `id` shown outside its control (the `…` menu).
    fn rf_value_text(&self, id: RegionId, v: &str) -> String {
        match id.control() {
            RfControl::Choice => self.rf_choice_label(id, v),
            _ => messages::rf_value(self.tr, Some(id), v),
        }
    }

    /// The entries of the picture or choice dropdown of `id` (spec 5.2);
    /// empty for the other controls and before the first scan.
    pub(super) fn rf_entries(&mut self, id: RegionId) -> Vec<RfEntry> {
        let tr = self.tr;
        let Some(scan) = self.rf_scan.as_ref() else {
            return Vec::new();
        };
        let live = scan.live(id).map(str::to_string);
        let default = scan.default(id).map(str::to_string);
        let mut entries = Vec::new();
        match id.control() {
            RfControl::Picture(kind) => {
                if let Some(live) = &live {
                    let label = self.rf_picture_label(kind, live);
                    entries.push(RfEntry::value(live, tr.t_args("rf.current", &[&label])));
                }
                if let Some(default) = default.filter(|d| live.as_ref() != Some(d)) {
                    let label = self.rf_picture_label(kind, &default);
                    // Ruling R4, as narrowed by P6: only a default that
                    // fails the rules is disabled here.
                    let unusable = check_value(id, &default).is_some();
                    entries.push(RfEntry {
                        hint: unusable.then(|| self.rf_default_block(id)).flatten(),
                        enabled: !unusable,
                        ..RfEntry::value(&default, tr.t_args("rf.default_entry", &[&label]))
                    });
                }
                for picture in id.fixed_pictures() {
                    if entries.iter().any(|e| e.value.as_deref() == Some(*picture)) {
                        continue;
                    }
                    let label = self.rf_picture_label(kind, picture);
                    entries.push(RfEntry::value(picture, label));
                }
                entries.push(RfEntry {
                    value: None,
                    label: tr.t("rf.custom"),
                    enabled: true,
                    hint: None,
                });
            }
            RfControl::Choice => {
                if let Some(live) = live.filter(|l| !id.choices().contains(&l.as_str())) {
                    let value = messages::rf_value(tr, Some(id), &live);
                    entries.push(RfEntry::value(&live, tr.t_args("rf.current", &[&value])));
                }
                for v in id.choices() {
                    entries.push(RfEntry::value(v, self.rf_choice_label(id, v)));
                }
            }
            RfControl::Symbol | RfControl::Toggle | RfControl::Segmented => {}
        }
        entries
    }

    /// The line under a row's description: the rule its pending value
    /// breaks, else the preview or sample of the shown value.
    fn rf_note(&mut self, id: RegionId, shown: &str) -> Option<String> {
        if let Some(rule) = self.rf_row_rule(id) {
            return Some(messages::rf_rule(self.tr, rule));
        }
        match id.control() {
            RfControl::Picture(kind) => Some(self.rf_preview_text(kind, shown)),
            RfControl::Symbol => Some(messages::rf_value(self.tr, Some(id), shown)),
            RfControl::Choice => self.rf_choice_sample(id, shown),
            RfControl::Toggle => Some(leading_zero_sample(
                shown == "1",
                &self.rf_sample_symbol(RegionId::DecimalSymbol),
            )),
            RfControl::Segmented => None,
        }
    }

    fn rf_row_model(&mut self, id: RegionId) -> RowModel {
        let tr = self.tr;
        let shown = self.rf_display(id);
        let note = match &shown {
            Some(shown) => self.rf_note(id, shown),
            None => None,
        };
        let entries = self.rf_entries(id);
        let custom_open = self.rf_custom_is_open(id);
        let selected = match &shown {
            None => entries.len(),
            Some(_) if custom_open => entries.len().saturating_sub(1),
            Some(shown) => entries
                .iter()
                .position(|e| e.value.as_deref() == Some(shown.as_str()))
                .unwrap_or(match id.control() {
                    RfControl::Picture(_) => entries.len().saturating_sub(1),
                    _ => 0,
                }),
        };
        let reason = self.rf_control_disabled_reason(id);
        let scan = self.rf_scan.as_ref();
        let default_value = scan.and_then(|s| s.default(id)).map(str::to_string);
        let default_label = match &default_value {
            // Not "Windows default ((empty))": every 24-hour locale has
            // empty AM and PM symbols.
            Some(v) if v.is_empty() => tr.t("rf.windows_default_empty"),
            Some(v) => tr.t_args("rf.windows_default", &[&self.rf_value_text(id, v)]),
            None => tr.t("rf.windows_default_unread"),
        };
        let default_hint = reason.clone().or_else(|| self.rf_default_block(id));
        let locale = scan.and_then(|s| s.locale_name());
        let restore = self.rf_original(id).map(|original| {
            let mut label = tr.t("tweaks.restore_original");
            if locale.is_some_and(|now| now != original.locale) {
                label.push(' ');
                label.push_str(&tr.t_args("rf.saved_under", &[&original.locale]));
            }
            (label, self.busy_or_blocked(&self.rf_store_error))
        });
        RowModel {
            id,
            title: messages::rf_title(tr, id),
            description: messages::rf_description(tr, id),
            note,
            reason,
            shown,
            entries,
            selected,
            custom_open,
            invalid: self.rf_row_rule(id).is_some(),
            pending: self.rf_pending.contains_key(&id),
            default_value,
            default_label,
            default_hint,
            restore,
        }
    }

    /// The four sections, or the loading line, or the wrong-account banner.
    fn rf_sections(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr;
        let Some(scan) = &self.rf_scan else {
            kit::card(ui, |ui| note_line(ui, &tr.t("rf.scanning")));
            return;
        };
        if let Some(problem) = account_problem(&scan.account) {
            let text = messages::rf_problem(tr, &problem);
            kit::banner(ui, kit::BannerKind::Error, &text, None);
            return;
        }
        let query = self.rf_search.trim().to_lowercase();
        let mut actions = Vec::new();
        let mut shown = 0;
        for section in RfSection::ALL {
            let rows: Vec<RowModel> = RegionId::ALL
                .into_iter()
                .filter(|id| id.section() == section)
                .filter(|id| title_matches(&query, &messages::rf_title(tr, *id)))
                .map(|id| self.rf_row_model(id))
                .collect();
            if rows.is_empty() {
                continue;
            }
            shown += rows.len();
            kit::section(ui, &messages::rf_section(tr, section), |ui| {
                for row in &rows {
                    if let Some(action) = rf_row(tr, ui, row) {
                        actions.push((row.id, action));
                    }
                }
            });
        }
        if shown == 0 {
            note_line(ui, &tr.t("rf.no_match"));
        }

        // After drawing, as on the Visual effects rows.
        for (id, action) in actions {
            match action {
                RowAction::Choose(v) => self.choose_rf_entry(id, v),
                RowAction::Custom => self.open_rf_custom(id),
                // Only on a change: a live value the field would cap is
                // never written by itself (ruling P7).
                RowAction::Set(v) => self.set_rf_wanted(id, v),
                RowAction::Restore => self.request_restore_region_formats(vec![id.key().into()]),
            }
        }
    }
}

/// One format: title, description and note on the left; then, right to
/// left, the `…` menu, the control and the "Not applied" pill.
fn rf_row(tr: crate::i18n::Tr, ui: &mut egui::Ui, row: &RowModel) -> Option<RowAction> {
    let mut items = vec![kit::MenuItem {
        label: &row.default_label,
        enabled: row.default_hint.is_none(),
        disabled_hint: row.default_hint.as_deref(),
    }];
    if let Some((label, hint)) = &row.restore {
        items.push(kit::MenuItem {
            label,
            enabled: hint.is_none(),
            disabled_hint: hint.as_deref(),
        });
    }
    let more = tr.t("tweaks.more");
    let more_for = tr.t_args("tweaks.more_for", &[&row.title]);
    let not_applied = tr.t("rf.pill.not_applied");
    let setting = kit::SettingRow {
        icon: None,
        title: &row.title,
        description: Some(&row.description),
        hover: None,
    };

    let mut action = None;
    let trailing = |ui: &mut egui::Ui| {
        // The `…` sits in the same column on every row, then the control;
        // the menu is drawn last, so Tab reaches the control first.
        let slot = kit::overflow_slot(ui);
        if let Some(a) = rf_control(tr, ui, row) {
            action = Some(a);
        }
        let salt = format!("rf_more_{}", row.id.key());
        match kit::overflow_menu_in(ui, slot, &salt, &more, &more_for, &items) {
            Some(0) => action = row.default_value.clone().map(RowAction::Choose),
            Some(_) => action = Some(RowAction::Restore),
            None => {}
        }
        if row.pending {
            kit::pill(ui, &not_applied, PillKind::Accent);
        }
    };
    match &row.note {
        Some(note) => setting.show_with_note(ui, note, note, trailing),
        None => setting.show(ui, trailing),
    }
    action
}

/// The control of a row, showing its shown value; what the user did this
/// frame, if anything. A field reports only a real edit (ruling P7).
fn rf_control(tr: crate::i18n::Tr, ui: &mut egui::Ui, row: &RowModel) -> Option<RowAction> {
    let id = row.id;
    let reason = row.reason.as_deref();
    let dropdown = |ui: &mut egui::Ui| {
        let entries: Vec<kit::DropdownEntry> = row
            .entries
            .iter()
            .map(|e| kit::DropdownEntry {
                label: &e.label,
                enabled: e.enabled,
                disabled_hint: e.hint.as_deref(),
            })
            .collect();
        let mut selected = row.selected;
        let salt = format!("rf_{}", id.key());
        if kit::dropdown(ui, &salt, &mut selected, &entries, reason).changed() {
            match &row.entries[selected].value {
                Some(v) => Some(RowAction::Choose(v.clone())),
                None => Some(RowAction::Custom),
            }
        } else {
            None
        }
    };
    let field = |ui: &mut egui::Ui, max_units: usize| {
        let mut text = row.shown.clone().unwrap_or_default();
        kit::text_field(ui, &mut text, max_units, row.invalid, reason)
            .changed()
            .then_some(RowAction::Set(text))
    };
    match id.control() {
        RfControl::Picture(_) => {
            let picked = dropdown(ui);
            let typed = if row.custom_open {
                field(ui, id.max_units())
            } else {
                None
            };
            picked.or(typed)
        }
        RfControl::Symbol => field(ui, id.max_units()),
        RfControl::Choice => dropdown(ui),
        RfControl::Toggle => {
            let mut on = row.shown.as_deref() == Some("1");
            kit::toggle_enabled(ui, &mut on, reason)
                .changed()
                .then(|| RowAction::Set(if on { "1" } else { "0" }.to_string()))
        }
        RfControl::Segmented => {
            let (metric, us) = (tr.t("rf.value.metric"), tr.t("rf.value.us"));
            let mut value = row.shown.as_deref();
            let options = [(Some("0"), metric.as_str()), (Some("1"), us.as_str())];
            if segmented_with_reason(ui, &mut value, &options, reason) {
                value.map(|v| RowAction::Set(v.to_string()))
            } else {
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::super::{kit, polish, ActiveTab, WinTuneApp};
    use super::RfEntry;
    use crate::i18n::messages;
    use crate::region_formats::RegionId::{self, *};
    use crate::region_formats::{check_value, AccountCheck, RegionOriginal, RfProblem, RfSection};
    use egui::{Event, Key, Modifiers, ViewportId};
    use std::collections::BTreeSet;

    /// Size of a toggle.
    const TOGGLE: egui::Vec2 = egui::vec2(40.0, 20.0);

    /// The Region formats page, its first scan finished.
    fn page_app(fx: &TempIcons, ctx: &egui::Context) -> WinTuneApp {
        let mut app = fx.app(ctx);
        app.request_rf_scan();
        run_until_rf_scanned(&mut app, ctx);
        app.active_tab = ActiveTab::RegionFormats;
        app
    }

    fn rescan(app: &mut WinTuneApp, ctx: &egui::Context) {
        app.request_rf_scan();
        run_until_rf_scanned(app, ctx);
    }

    /// Two frames, so the layout has settled; the output of the second.
    fn settled(app: &mut WinTuneApp, ctx: &egui::Context) -> egui::FullOutput {
        frame(app, ctx, tall_input(vec![]));
        frame(app, ctx, tall_input(vec![]))
    }

    fn texts(app: &mut WinTuneApp, ctx: &egui::Context) -> Vec<String> {
        drawn_texts(&settled(app, ctx))
    }

    /// Where `text` is drawn, after two frames.
    fn center_of(app: &mut WinTuneApp, ctx: &egui::Context, text: &str) -> egui::Pos2 {
        let out = settled(app, ctx);
        text_center(&out, text)
            .unwrap_or_else(|| panic!("{text:?} not drawn: {:?}", drawn_texts(&out)))
    }

    fn click_text(app: &mut WinTuneApp, ctx: &egui::Context, text: &str) {
        let pos = center_of(app, ctx, text);
        click_at(app, ctx, pos);
    }

    fn title(app: &WinTuneApp, id: RegionId) -> String {
        messages::rf_title(app.tr, id)
    }

    fn labels(entries: &[RfEntry]) -> Vec<String> {
        entries.iter().map(|e| e.label.clone()).collect()
    }

    /// The widget of `size` on the row of `id`.
    fn row_control(
        app: &mut WinTuneApp,
        ctx: &egui::Context,
        id: RegionId,
        size: egui::Vec2,
    ) -> egui::Pos2 {
        frame(app, ctx, tall_input(vec![]));
        let title = title(app, id);
        widget_right_of(app, ctx, &title, size)
            .unwrap_or_else(|| panic!("no widget of {size:?} on row {title:?}"))
    }

    /// The text field on the row of `id`: the one widget about
    /// `kit::FIELD_WIDTH` wide right of its title.
    fn row_field(app: &mut WinTuneApp, ctx: &egui::Context, id: RegionId) -> Option<egui::Pos2> {
        frame(app, ctx, tall_input(vec![]));
        let title = title(app, id);
        let out = frame(app, ctx, tall_input(vec![]));
        let at = text_center(&out, &title)
            .unwrap_or_else(|| panic!("{title:?} not drawn: {:?}", drawn_texts(&out)));
        let width = kit::FIELD_WIDTH..kit::FIELD_WIDTH + 24.0;
        ctx.viewport_for(ViewportId::ROOT, |v| {
            v.prev_pass
                .widgets
                .layers()
                .flat_map(|(_, widgets)| widgets.iter())
                .filter(|w| width.contains(&w.rect.width()) && w.rect.height() < 40.0)
                .map(|w| w.rect.center())
                .filter(|c| c.x > at.x && (c.y - at.y).abs() < 24.0)
                .min_by(|a, b| (a.y - at.y).abs().total_cmp(&(b.y - at.y).abs()))
        })
    }

    fn command(key: Key) -> egui::RawInput {
        let mut input = tall_input(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        }]);
        input.modifiers = Modifiers::COMMAND;
        input
    }

    /// Clicks into the field of `id`, selects its text and types `text`.
    fn type_into(app: &mut WinTuneApp, ctx: &egui::Context, id: RegionId, text: &str) {
        let field = row_field(app, ctx, id).expect("no field on the row");
        click_at(app, ctx, field);
        frame(app, ctx, command(Key::A));
        frame(app, ctx, tall_input(vec![Event::Text(text.into())]));
    }

    #[test]
    fn the_page_draws_four_sections_in_catalog_order_with_the_locale_card() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);

        let out = settled(&mut app, &ctx);

        let ys: Vec<f32> = RfSection::ALL
            .iter()
            .map(|s| {
                let text = messages::rf_section(app.tr, *s);
                text_center(&out, &text)
                    .unwrap_or_else(|| panic!("{text:?} not drawn"))
                    .y
            })
            .collect();
        assert!(ys.windows(2).all(|w| w[0] < w[1]), "{ys:?}");
        let shown = drawn_texts(&out);
        for want in [
            "Regional format: French (France) (fr-FR)",
            // The notes: a preview, a quoted symbol, two samples.
            "date:dd/MM/yyyy",
            "\",\"",
            "0,7",
            "123\u{202F}456\u{202F}789",
        ] {
            assert!(
                shown.iter().any(|t| t == want),
                "{want:?} not drawn: {shown:?}"
            );
        }
        for key in [
            "rf.subtitle",
            "rf.header_note",
            "rf.open_settings",
            "rf.up_to_date",
            "rf.preset.iso",
            "rf.preset.defaults",
        ] {
            assert!(shown.contains(&app.tr.t(key)), "{key} not drawn");
        }
        for id in RegionId::ALL {
            assert!(shown.contains(&title(&app, id)), "{:?} not drawn", id);
        }
        assert!(!shown.contains(&app.tr.t("tweaks.discard")));
        assert!(!shown.contains(&app.tr.t("rf.pill.not_applied")));
    }

    #[test]
    fn picture_entries_follow_spec_5_2() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        let tr = app.tr;

        let entries = app.rf_entries(ShortDate);
        let mut want = vec!["Current: date:dd/MM/yyyy (dd/MM/yyyy)".to_string()];
        want.extend(
            ShortDate
                .fixed_pictures()
                .iter()
                .filter(|p| **p != "dd/MM/yyyy")
                .map(|p| format!("date:{p} ({p})")),
        );
        want.push("Custom…".into());
        assert_eq!(labels(&entries), want);
        assert_eq!(entries.len(), 10);
        assert_eq!(entries[0].value.as_deref(), Some("dd/MM/yyyy"));
        assert_eq!(entries[1].value.as_deref(), Some("yyyy-MM-dd"));
        assert_eq!(entries[9].value, None);
        assert!(entries.iter().all(|e| e.enabled && e.hint.is_none()));

        fx.fake_region().put_default(ShortDate, "yyyy-MM-dd");
        rescan(&mut app, &ctx);
        let entries = app.rf_entries(ShortDate);
        assert_eq!(
            entries[1].label,
            "Windows default: date:yyyy-MM-dd (yyyy-MM-dd)"
        );
        let iso = entries
            .iter()
            .filter(|e| e.value.as_deref() == Some("yyyy-MM-dd"))
            .count();
        assert_eq!(iso, 1, "{:?}", labels(&entries));
        assert_eq!(entries.len(), 10);

        // Picked, it is the shown value: the `…` item says so, but the
        // dropdown entry stays enabled (ruling P6).
        app.choose_rf_entry(ShortDate, "yyyy-MM-dd".into());
        assert_eq!(
            app.rf_default_block(ShortDate),
            Some(tr.t("rf.default_shown"))
        );
        let entries = app.rf_entries(ShortDate);
        assert!(entries[1].enabled, "{:?}", entries[1]);
        assert_eq!(entries[1].hint, None);
    }

    #[test]
    fn an_unusable_default_entry_is_disabled_with_the_reason() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        let tr = app.tr;
        fx.fake_region().put_default(ShortTime, "HH:mm;H:mm");
        fx.fake_region().fail_default(LongTime);
        rescan(&mut app, &ctx);

        let entries = app.rf_entries(ShortTime);
        let entry = entries
            .iter()
            .find(|e| e.value.as_deref() == Some("HH:mm;H:mm"))
            .expect("no default entry");
        assert_eq!(entry.label, "Windows default: time:HH:mm (HH:mm;H:mm)");
        assert!(!entry.enabled);
        assert_eq!(entry.hint, Some(tr.t("rf.default_unusable")));
        // A default Windows could not read has no entry.
        let entries = app.rf_entries(LongTime);
        assert!(
            entries
                .iter()
                .all(|e| !e.label.starts_with("Windows default")),
            "{:?}",
            labels(&entries)
        );

        // The `…` item is disabled too, and says why.
        let item = tr.t_args("rf.windows_default", &[&"HH:mm;H:mm"]);
        let more = row_control(&mut app, &ctx, ShortTime, kit::OVERFLOW_BUTTON);
        click_at(&mut app, &ctx, more);
        let at = center_of(&mut app, &ctx, &item);
        let hover = hover_texts(&mut app, &ctx, at);
        assert!(hover.contains(&tr.t("rf.default_unusable")), "{hover:?}");
        click_at(&mut app, &ctx, at);
        assert!(app.rf_pending.is_empty(), "{:?}", app.rf_pending);
    }

    #[test]
    fn an_empty_default_symbol_is_named_once() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        let tr = app.tr;
        assert_eq!(app.rf_scan.as_ref().unwrap().default(AmSymbol), Some(""));

        let item = tr.t("rf.windows_default_empty");
        assert_eq!(item, "Windows default (empty)");
        let more = row_control(&mut app, &ctx, AmSymbol, kit::OVERFLOW_BUTTON);
        click_at(&mut app, &ctx, more);
        let shown = texts(&mut app, &ctx);
        assert!(shown.contains(&item), "{shown:?}");
        assert!(!shown.iter().any(|t| t.contains("((")), "{shown:?}");
    }

    #[test]
    fn a_live_list_is_the_current_entry_and_is_not_marked() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        let tr = app.tr;
        fx.fake_region().put(ShortTime, "h:mm tt;H:mm");
        rescan(&mut app, &ctx);

        let entries = app.rf_entries(ShortTime);
        assert_eq!(entries[0].label, "Current: time:h:mm tt (h:mm tt;H:mm)");
        assert_eq!(entries[0].value.as_deref(), Some("h:mm tt;H:mm"));

        let rule = check_value(ShortTime, "h:mm tt;H:mm").expect("the rules refuse it");
        let shown = texts(&mut app, &ctx);
        assert!(shown.iter().any(|t| t == "time:h:mm tt"), "{shown:?}");
        assert!(!shown.contains(&messages::rf_rule(tr, rule)), "{shown:?}");
        assert!(!shown.contains(&tr.t("rf.pill.not_applied")));
        assert!(app.rf_pending.is_empty(), "{:?}", app.rf_pending);
        assert_eq!(
            app.rf_apply_disabled_reason(),
            Some(tr.t("rf.nothing_to_apply"))
        );
    }

    /// Ruling P7: a 4-character separator from intl.cpl is shown as it is
    /// and never becomes a pending change by itself.
    #[test]
    fn a_long_live_separator_is_shown_whole_and_never_pending() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        fx.fake_region().put(ListSeparator, ";;;;");
        rescan(&mut app, &ctx);

        let mut shown = Vec::new();
        for _ in 0..4 {
            shown.extend(drawn_texts(&frame(&mut app, &ctx, tall_input(vec![]))));
        }

        assert!(shown.iter().any(|t| t == ";;;;"), "{shown:?}");
        assert!(app.rf_pending.is_empty(), "{:?}", app.rf_pending);
        assert_eq!(
            app.rf_apply_disabled_reason(),
            Some(app.tr.t("rf.nothing_to_apply"))
        );
    }

    #[test]
    fn grouping_entries_name_their_value_even_with_an_empty_symbol() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        app.set_rf_wanted(GroupingSymbol, String::new());
        assert_eq!(
            app.rf_pending.get(&GroupingSymbol).map(String::as_str),
            Some("")
        );

        let labels = labels(&app.rf_entries(DigitGrouping));

        assert_eq!(labels.len(), 4, "{labels:?}");
        for (label, value) in labels.iter().zip(["3;0", "3;2;0", "3", "3;2"]) {
            assert!(label.ends_with(&format!("({value})")), "{label:?}");
        }
        assert_eq!(labels.iter().collect::<BTreeSet<_>>().len(), 4);
        // An empty grouping symbol passes the rules: the samples use it, and
        // only the raw values tell them apart.
        assert_eq!(labels[0], "123456789 (3;0)");
        assert_eq!(labels[2], "123456789 (3)");
    }

    #[test]
    fn choice_entries_are_samples_or_labels_and_an_unknown_live_value_comes_first() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        let tr = app.tr;

        let negative = labels(&app.rf_entries(NegativeNumberFormat));
        assert_eq!(negative, ["(1,1)", "-1,1", "- 1,1", "1,1-", "1,1 -"]);
        let digits = labels(&app.rf_entries(CurrencyDecimalDigits));
        assert_eq!(digits[0], "1");
        assert_eq!(digits[2], "1,00");
        let days = labels(&app.rf_entries(FirstDayOfWeek));
        assert_eq!(days[0], tr.t("rf.value.day.0"));
        assert_eq!(days.len(), 7);

        fx.fake_region().put(CurrencyPositiveFormat, "7");
        rescan(&mut app, &ctx);
        let entries = app.rf_entries(CurrencyPositiveFormat);
        assert_eq!(
            entries[0].label,
            tr.t_args(
                "rf.current",
                &[&messages::rf_value(tr, Some(CurrencyPositiveFormat), "7")]
            )
        );
        assert_eq!(entries[0].value.as_deref(), Some("7"));
        assert_eq!(labels(&entries[1..]), ["€1,1", "1,1€", "€ 1,1", "1,1 €"]);
    }

    #[test]
    fn choosing_custom_shows_the_field_and_an_invalid_value_its_note() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        let tr = app.tr;
        assert_eq!(row_field(&mut app, &ctx, ShortDate), None);

        click_text(&mut app, &ctx, "Current: date:dd/MM/yyyy (dd/MM/yyyy)");
        // "Custom…" is the tenth entry, below the popup's fold.
        let inside = center_of(&mut app, &ctx, "date:d/M/yyyy (d/M/yyyy)");
        frame(
            &mut app,
            &ctx,
            tall_input(vec![Event::PointerMoved(inside)]),
        );
        frame(
            &mut app,
            &ctx,
            tall_input(vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -1000.0),
                modifiers: Modifiers::NONE,
            }]),
        );
        click_text(&mut app, &ctx, &tr.t("rf.custom"));
        assert!(app.rf_custom_is_open(ShortDate));
        assert!(app.rf_pending.is_empty(), "{:?}", app.rf_pending);

        type_into(&mut app, &ctx, ShortDate, "yyyy-MM-ddT");

        assert_eq!(
            app.rf_pending.get(&ShortDate).map(String::as_str),
            Some("yyyy-MM-ddT")
        );
        let rule = app.rf_row_rule(ShortDate).expect("refused");
        let note = messages::rf_rule(tr, rule);
        assert!(note.contains('T'), "{note:?}");
        let shown = texts(&mut app, &ctx);
        for want in [note, tr.t("rf.pill.not_applied")] {
            assert!(shown.contains(&want), "{want:?} not drawn: {shown:?}");
        }
        assert_eq!(
            app.rf_apply_disabled_reason(),
            Some(tr.t("rf.apply_blocked_invalid"))
        );
    }

    #[test]
    fn a_symbol_field_sets_a_pending_value() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);

        type_into(&mut app, &ctx, ListSeparator, ",");

        assert_eq!(
            app.rf_pending.get(&ListSeparator).map(String::as_str),
            Some(",")
        );
        assert_eq!(app.rf_apply_disabled_reason(), None);
        let shown = texts(&mut app, &ctx);
        assert!(
            shown.contains(&crate::i18n::messages::pending(app.tr, 1)),
            "{shown:?}"
        );
        assert!(shown.contains(&app.tr.t("tweaks.discard")), "{shown:?}");
    }

    #[test]
    fn the_toggle_and_the_two_choices_set_pending_values() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);

        let toggle = row_control(&mut app, &ctx, LeadingZero, TOGGLE);
        click_at(&mut app, &ctx, toggle);
        assert_eq!(
            app.rf_pending.get(&LeadingZero).map(String::as_str),
            Some("0")
        );
        let shown = texts(&mut app, &ctx);
        assert!(shown.iter().any(|t| t == ",7"), "{shown:?}");

        let us = app.tr.t("rf.value.us");
        click_text(&mut app, &ctx, &us);
        assert_eq!(
            app.rf_pending.get(&Measurement).map(String::as_str),
            Some("1")
        );
    }

    #[test]
    fn a_failed_preview_shows_the_error_text() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        fx.fake_region().fail_format("dd/MM/yyyy");
        rescan(&mut app, &ctx);
        let error = app.tr.t("rf.preview_error");

        let shown = texts(&mut app, &ctx);

        assert!(shown.contains(&error), "{shown:?}");
        let current = app
            .tr
            .t_args("rf.current", &[&format!("{error} (dd/MM/yyyy)")]);
        assert_eq!(app.rf_entries(ShortDate)[0].label, current);
    }

    #[test]
    fn a_setting_windows_cannot_read_is_locked_with_the_error() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_region().fail_get(ListSeparator);
        let mut app = page_app(&fx, &ctx);
        let reason = messages::rf_problem(
            app.tr,
            &RfProblem::Unreadable {
                id: ListSeparator,
                code: 5,
            },
        );

        assert_eq!(
            app.rf_control_disabled_reason(ListSeparator),
            Some(reason.clone())
        );
        assert_eq!(app.rf_control_disabled_reason(DecimalSymbol), None);
        let field = row_field(&mut app, &ctx, ListSeparator).expect("no field");
        let hover = hover_texts(&mut app, &ctx, field);
        assert!(hover.contains(&reason), "{hover:?}");

        // A running job locks every row.
        let release = hold_job(&mut app);
        assert!(app.rf_control_disabled_reason(DecimalSymbol).is_some());
        release.send(()).unwrap();
        run_until_idle(&mut app, &ctx);
    }

    #[test]
    fn the_wrong_account_shows_a_banner_and_keeps_the_card() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        fx.set_account(AccountCheck::Different {
            process: "PC\\Admin".into(),
            session: "PC\\Ana".into(),
        });
        rescan(&mut app, &ctx);
        let banner = messages::rf_problem(
            app.tr,
            &RfProblem::WrongAccount {
                process: "PC\\Admin".into(),
                session: "PC\\Ana".into(),
            },
        );
        assert!(banner.contains("PC\\Admin") && banner.contains("PC\\Ana"));

        let shown = texts(&mut app, &ctx);
        assert!(shown.contains(&banner), "{shown:?}");
        for s in RfSection::ALL {
            let section = messages::rf_section(app.tr, s);
            assert!(!shown.contains(&section), "{section:?} drawn");
        }
        assert!(
            shown
                .iter()
                .any(|t| t == "Regional format: French (France) (fr-FR)"),
            "{shown:?}"
        );
        assert!(shown.contains(&app.tr.t("rf.open_settings")), "{shown:?}");

        // The presets are disabled, and Apply says why.
        let text = app.tr.t("rf.preset.iso");
        click_text(&mut app, &ctx, &text);
        assert!(app.rf_pending.is_empty(), "{:?}", app.rf_pending);
        assert_eq!(app.rf_apply_disabled_reason(), Some(banner));
    }

    #[test]
    fn the_settings_button_opens_settings_or_says_it_could_not() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        let button = app.tr.t("rf.open_settings");
        let failed = app.tr.t("rf.open_settings_failed");

        click_text(&mut app, &ctx, &button);
        assert_eq!(fx.settings_opens(), 1);
        assert_ne!(app.last_notice(), failed);

        fx.set_settings_open_result(false);
        click_text(&mut app, &ctx, &button);
        assert_eq!(fx.settings_opens(), 2);
        assert_eq!(app.last_notice(), failed);
    }

    #[test]
    fn the_preset_buttons_only_fill_pending_values() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);

        let iso = app.tr.t("rf.preset.iso");
        let at = center_of(&mut app, &ctx, &iso);
        let hover = hover_texts(&mut app, &ctx, at);
        assert!(
            hover.contains(&app.tr.t("rf.preset.iso_hover")),
            "{hover:?}"
        );
        click_at(&mut app, &ctx, at);
        assert_eq!(app.rf_pending_count(), 1, "{:?}", app.rf_pending);
        assert_eq!(fx.fake_region().sets(), []);
        let shown = texts(&mut app, &ctx);
        assert!(
            shown.contains(&app.tr.t("rf.pill.not_applied")),
            "{shown:?}"
        );

        let text = app.tr.t("tweaks.discard");
        click_text(&mut app, &ctx, &text);
        assert_eq!(app.rf_pending_count(), 0);

        let text = app.tr.t("rf.preset.defaults");
        fx.fake_region().put(ListSeparator, ",");
        rescan(&mut app, &ctx);
        click_text(&mut app, &ctx, &text);
        assert_eq!(
            app.rf_pending.get(&ListSeparator).map(String::as_str),
            Some(";")
        );
        assert_eq!(fx.fake_region().sets(), []);
    }

    #[test]
    fn apply_writes_the_pending_values() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        app.set_rf_wanted(ListSeparator, ",".into());

        let apply = app.tr.t("tweaks.apply");
        click_text(&mut app, &ctx, &apply);
        run_until_idle(&mut app, &ctx);

        assert_eq!(
            fx.fake_region().value(ListSeparator),
            ",",
            "{}",
            app.last_notice()
        );
        assert!(app.rf_pending.is_empty());
    }

    #[test]
    fn the_restore_item_names_the_locale_it_was_saved_under() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        app.rf_store.record_first(
            "TEST\\user",
            "short_date",
            "x",
            RegionOriginal {
                value: "M/d/yyyy".into(),
                locale: "en-US".into(),
            },
        );
        let item = format!(
            "{} {}",
            app.tr.t("tweaks.restore_original"),
            app.tr.t_args("rf.saved_under", &[&"en-US"])
        );

        let more = row_control(&mut app, &ctx, ShortDate, kit::OVERFLOW_BUTTON);
        click_at(&mut app, &ctx, more);
        click_text(&mut app, &ctx, &item);

        assert!(
            app.pending_confirm.is_some(),
            "Restore original was disabled"
        );
    }

    #[test]
    fn ctrl_f_focuses_the_region_formats_search() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        frame(&mut app, &ctx, tall_input(vec![]));

        frame(&mut app, &ctx, command(Key::F));
        frame(&mut app, &ctx, tall_input(vec![]));

        let id = polish::search_box_id(ActiveTab::RegionFormats);
        assert_eq!(id, Some(egui::Id::new("search_region_formats")));
        assert!(ctx.memory(|m| m.has_focus(id.unwrap())));
    }

    #[test]
    fn search_filters_rows_by_title() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);

        // Typed into the box, upper case.
        let id = polish::search_box_id(ActiveTab::RegionFormats).unwrap();
        ctx.memory_mut(|m| m.request_focus(id));
        frame(&mut app, &ctx, tall_input(vec![]));
        frame(
            &mut app,
            &ctx,
            tall_input(vec![Event::Text("SYMBOL".into())]),
        );

        let shown = texts(&mut app, &ctx);
        for id in [DecimalSymbol, CurrencySymbol, AmSymbol] {
            assert!(shown.contains(&title(&app, id)), "{shown:?}");
        }
        for hidden in [
            title(&app, ShortDate),
            messages::rf_section(app.tr, RfSection::Date),
        ] {
            assert!(!shown.contains(&hidden), "{hidden:?} drawn");
        }

        app.rf_search = "nothing like it".into();
        let shown = texts(&mut app, &ctx);
        assert!(shown.contains(&app.tr.t("rf.no_match")), "{shown:?}");
    }

    #[test]
    fn the_page_shows_the_loading_line_until_the_first_scan() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.rf_scan_needed = false;
        app.active_tab = ActiveTab::RegionFormats;
        let scanning = app.tr.t("rf.scanning");
        let short_date = title(&app, ShortDate);

        let shown = texts(&mut app, &ctx);
        assert!(shown.contains(&scanning), "{shown:?}");
        assert!(!shown.contains(&short_date));

        app.request_rf_scan();
        run_until_rf_scanned(&mut app, &ctx);
        let shown = texts(&mut app, &ctx);
        assert!(!shown.contains(&scanning), "{shown:?}");
        assert!(shown.contains(&short_date), "{shown:?}");
    }

    #[test]
    fn opening_the_page_requests_a_scan_and_reloads_the_store() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.rf_scan_needed = false;
        app.active_tab = ActiveTab::Home;
        assert!(app.rf_store_error.is_none());
        std::fs::write(&app.env.rf_store_path, "not json").unwrap();

        app.open_page(ActiveTab::RegionFormats);

        assert_eq!(app.active_tab, ActiveTab::RegionFormats);
        assert!(app.rf_scan_needed);
        assert!(app.rf_store_error.is_some(), "the store was not reloaded");

        // Already on the page: no new scan.
        app.rf_scan_needed = false;
        app.open_page(ActiveTab::RegionFormats);
        assert!(!app.rf_scan_needed);
    }
}

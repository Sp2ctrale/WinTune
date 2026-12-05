//! The "Accessibility keys" page: Sticky Keys, Filter Keys, Toggle Keys,
//! Mouse Keys, and the keyboard cues and notification time, each row a
//! toggle, a two-choice control, a slider or a dropdown. Choices stay
//! pending until Apply. The page is built on top of the app wiring in
//! `accessibility_keys_state.rs` and `jobs.rs`.

use super::polish::{note_line, secondary_line, segmented_with_reason, title_matches};
use super::{kit, polish, ActiveTab, WinTuneApp};
use crate::accessibility_keys::{
    account_problem, AkControl, AkId, AkProblem, AkSection, AkValue, DURATIONS,
};
use crate::i18n::messages;
use eframe::egui;
use kit::{primary_button, secondary_button, space, PillKind};

/// What the user did on a row this frame.
enum RowAction {
    Set(AkValue),
    Restore,
}

impl WinTuneApp {
    pub(super) fn show_accessibility_keys_tab(&mut self, ctx: &egui::Context) {
        // Before the panel, so the bar spans the whole page width and the
        // progress of a running job shows.
        self.ak_action_bar(ctx);
        let tr = self.tr;
        let name = tr.t("nav.accessibility_keys");
        let subtitle = tr.t("ak.subtitle");
        let preset_label = tr.t("ak.preset.shortcuts_off");
        let preset_hover = tr.t("ak.preset.shortcuts_off_hover");
        let preset_reason = self.ak_preset_disabled_reason();
        let mut preset = false;
        Self::page_panel(ctx, |ui| {
            kit::page_header(ui, &["WinTune", &name], &name, Some(&subtitle), |ui| {
                let resp = ui.add_enabled(preset_reason.is_none(), secondary_button(&preset_label));
                let resp = match &preset_reason {
                    Some(reason) => resp.on_disabled_hover_text(reason),
                    None => resp.on_hover_text(&preset_hover),
                };
                preset = resp.clicked();
            });
            secondary_line(ui, &tr.t("ak.header_note"));
            ui.add_space(space::S);
            self.ak_search_box(ui);
            ui.add_space(space::S);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| self.ak_sections(ui));
        });
        if preset {
            self.apply_ak_shortcuts_off();
        }
    }

    /// The read error of the structure of `id` in the last scan, as the
    /// page words it.
    fn ak_unreadable(&self, id: AkId) -> Option<String> {
        let error = self.ak_scan.as_ref()?.read_error(id)?;
        let problem = AkProblem::Unreadable {
            block: id.block(),
            code: error.code,
        };
        Some(messages::ak_problem(self.tr, &problem))
    }

    /// Why the control of `id` is disabled: Windows could not read it, a job
    /// runs or the store is unreadable.
    pub(super) fn ak_control_disabled_reason(&self, id: AkId) -> Option<String> {
        self.ak_unreadable(id)
            .or_else(|| self.busy_or_blocked(&self.ak_store_error))
    }

    /// The wrong-account (or unknown-account) text of the last scan.
    fn ak_account_text(&self) -> Option<String> {
        let problem = account_problem(&self.ak_scan.as_ref()?.account)?;
        Some(messages::ak_problem(self.tr, &problem))
    }

    /// Why the preset button is disabled: a running job or an unreadable
    /// store, the wrong account, or no scan yet to build on.
    fn ak_preset_disabled_reason(&self) -> Option<String> {
        self.busy_or_blocked(&self.ak_store_error)
            .or_else(|| self.ak_account_text())
            .or_else(|| self.ak_scan.is_none().then(|| self.tr.t("ak.scanning")))
    }

    /// Why Apply is disabled: an unreadable store, the wrong account, a
    /// running job, a value that breaks a rule, or no change to write.
    fn ak_apply_disabled_reason(&self) -> Option<String> {
        let tr = self.tr;
        self.ak_blocked_reason()
            .or_else(|| self.ak_account_text())
            .or_else(|| self.busy_or_blocked(&None))
            .or_else(|| {
                self.ak_any_invalid()
                    .then(|| tr.t("ak.apply_blocked_invalid"))
            })
            .or_else(|| (self.ak_pending_count() == 0).then(|| tr.t("ak.nothing_to_apply")))
    }

    /// The notification times the dropdown offers: a live value off the
    /// list first as the current one, then the six of the list.
    pub(super) fn ak_duration_entries(&self) -> Vec<(u32, String)> {
        let tr = self.tr;
        let mut entries = Vec::new();
        if let Some(AkValue::Number(n)) = self.ak_live(AkId::NotificationTime) {
            if !DURATIONS.contains(&n) {
                let value = tr.t_args("ak.value.seconds_short", &[&n]);
                entries.push((n, tr.t_args("ak.current", &[&value])));
            }
        }
        entries.extend(
            DURATIONS
                .iter()
                .map(|&secs| (secs, messages::ak_duration(tr, secs))),
        );
        entries
    }

    /// The page's bar: how much is not applied, Discard and Apply; or the
    /// job's progress while one runs.
    fn ak_action_bar(&mut self, ctx: &egui::Context) {
        let tr = self.tr;
        let pending = self.ak_pending_count();
        let status = if pending > 0 {
            messages::pending(tr, pending)
        } else {
            tr.t("ak.up_to_date")
        };
        let disabled_reason = self.ak_apply_disabled_reason();
        let p = kit::current_palette(ctx);
        let apply_label = tr.t("tweaks.apply");
        let discard_label = tr.t("tweaks.discard");
        let can_discard = !self.ak_pending.is_empty();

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
            self.start_ak_apply(ctx);
        }
        if discard {
            self.discard_ak_changes();
        }
    }

    fn ak_search_box(&mut self, ui: &mut egui::Ui) {
        let id = polish::search_box_id(ActiveTab::AccessibilityKeys).expect("search box");
        let mut search = std::mem::take(&mut self.ak_search);
        let resp = kit::search_box(ui, id, &mut search, &self.tr.t("ak.search"));
        self.ak_search = search;
        self.focus_search_if_requested(&resp);
    }

    /// The five sections, or the loading line, or the wrong-account banner.
    fn ak_sections(&mut self, ui: &mut egui::Ui) {
        let tr = self.tr;
        let Some(scan) = &self.ak_scan else {
            kit::card(ui, |ui| note_line(ui, &tr.t("ak.scanning")));
            return;
        };
        if let Some(problem) = account_problem(&scan.account) {
            let text = messages::ak_problem(tr, &problem);
            kit::banner(ui, kit::BannerKind::Error, &text, None);
            return;
        }
        let query = self.ak_search.trim().to_lowercase();
        let mut actions = Vec::new();
        let mut shown = 0;
        for section in AkSection::ALL {
            let ids: Vec<AkId> = AkId::ALL
                .into_iter()
                .filter(|id| id.section() == section)
                .filter(|id| title_matches(&query, &messages::ak_title(tr, *id)))
                .collect();
            if ids.is_empty() {
                continue;
            }
            shown += ids.len();
            kit::section(ui, &messages::ak_section(tr, section), |ui| {
                for id in ids {
                    if let Some(action) = self.ak_row(ui, id) {
                        actions.push((id, action));
                    }
                }
            });
        }
        if shown == 0 {
            note_line(ui, &tr.t("ak.no_match"));
        }

        // After drawing, as on the other module pages.
        for (id, action) in actions {
            match action {
                RowAction::Set(value) => self.set_ak_wanted(id, value),
                RowAction::Restore => {
                    self.request_restore_accessibility_keys(vec![id.key().into()])
                }
            }
        }
    }

    /// One setting: title, description and note on the left; then, right to
    /// left, the `…` menu, the control and the "Not applied" pill.
    fn ak_row(&self, ui: &mut egui::Ui, id: AkId) -> Option<RowAction> {
        let tr = self.tr;
        let title = messages::ak_title(tr, id);
        let description = messages::ak_description(tr, id);
        let shown = self.ak_display(id);
        let reason = self.ak_control_disabled_reason(id);
        let note = match self.ak_row_rule(id) {
            Some(rule) => Some(messages::ak_rule(tr, rule)),
            None if id == AkId::FilterShortcut && self.ak_filter_note() => {
                Some(tr.t("ak.note.filter_shortcut_off"))
            }
            None => None,
        };
        let busy = self.busy_or_blocked(&self.ak_store_error);
        let restore = tr.t("tweaks.restore_original");
        let items = [kit::MenuItem {
            label: &restore,
            enabled: busy.is_none(),
            disabled_hint: busy.as_deref(),
        }];
        let has_original = self.ak_original(id).is_some();
        let more = tr.t("tweaks.more");
        let more_for = tr.t_args("tweaks.more_for", &[&title]);
        let pending = self.ak_pending.contains_key(&id);
        let not_applied = tr.t("ak.pill.not_applied");
        let setting = kit::SettingRow {
            icon: None,
            title: &title,
            description: Some(&description),
            hover: None,
        };

        let mut action = None;
        let trailing = |ui: &mut egui::Ui| {
            // The `…` sits in the same column on every row, then the
            // control; the menu is drawn last, so Tab reaches the control
            // first. Only a saved original gives a menu (spec 5.8).
            let slot = kit::overflow_slot(ui);
            if let Some(value) = self.ak_control(ui, id, shown, reason.as_deref()) {
                action = Some(RowAction::Set(value));
            }
            if has_original {
                let salt = format!("ak_{}", id.key());
                if kit::overflow_menu_in(ui, slot, &salt, &more, &more_for, &items).is_some() {
                    action = Some(RowAction::Restore);
                }
            }
            if pending {
                kit::pill(ui, &not_applied, PillKind::Accent);
            }
        };
        match &note {
            Some(note) => setting.show_with_note(ui, note, note, trailing),
            None => setting.show(ui, trailing),
        }
        action
    }

    /// The control of `id`, showing `shown`; the value the user picked this
    /// frame, if any. A live value off the control's steps or range is shown
    /// as it is and never written unless the control is moved.
    fn ak_control(
        &self,
        ui: &mut egui::Ui,
        id: AkId,
        shown: Option<AkValue>,
        reason: Option<&str>,
    ) -> Option<AkValue> {
        let tr = self.tr;
        match id.control() {
            AkControl::Toggle => {
                let mut on = shown == Some(AkValue::Flag(true));
                kit::toggle_enabled(ui, &mut on, reason)
                    .changed()
                    .then_some(AkValue::Flag(on))
            }
            AkControl::NumLock => {
                let (on, off) = (tr.t("ak.value.numlock_on"), tr.t("ak.value.numlock_off"));
                let mut value = match shown {
                    Some(AkValue::Flag(flag)) => Some(flag),
                    _ => None,
                };
                let options = [(Some(true), on.as_str()), (Some(false), off.as_str())];
                if segmented_with_reason(ui, &mut value, &options, reason) {
                    value.map(AkValue::Flag)
                } else {
                    None
                }
            }
            AkControl::Slider { min, max, step } => {
                let mut n = match shown {
                    Some(AkValue::Number(n)) => n,
                    _ => min,
                };
                let label = shown
                    .map(|v| messages::ak_value(tr, Some(id), &v))
                    .unwrap_or_default();
                kit::slider(ui, &mut n, (min, max, step), &label, reason)
                    .changed()
                    .then_some(AkValue::Number(n))
            }
            AkControl::Duration => {
                let entries = self.ak_duration_entries();
                let mut selected = match shown {
                    Some(AkValue::Number(n)) => entries
                        .iter()
                        .position(|(secs, _)| *secs == n)
                        .unwrap_or(entries.len()),
                    _ => entries.len(),
                };
                let items: Vec<kit::DropdownEntry> = entries
                    .iter()
                    .map(|(_, label)| kit::DropdownEntry {
                        label,
                        enabled: true,
                        disabled_hint: None,
                    })
                    .collect();
                let salt = format!("ak_{}", id.key());
                if kit::dropdown(ui, &salt, &mut selected, &items, reason).changed() {
                    entries
                        .get(selected)
                        .map(|(secs, _)| AkValue::Number(*secs))
                } else {
                    None
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::confirm::ConfirmAction;
    use super::super::test_support::*;
    use super::super::{kit, polish, ActiveTab, WinTuneApp};
    use crate::accessibility_keys::AkId::{self, *};
    use crate::accessibility_keys::AkValue::*;
    use crate::accessibility_keys::{
        AccountCheck, AkProblem, AkSection, Block, BlockValue, DURATIONS,
    };
    use crate::i18n::messages;
    use egui::{Event, Key, Modifiers};

    /// Size of a toggle.
    const TOGGLE: egui::Vec2 = egui::vec2(40.0, 20.0);

    /// The Accessibility keys page, its first scan finished.
    fn page_app(fx: &TempIcons, ctx: &egui::Context) -> WinTuneApp {
        let mut app = fx.app(ctx);
        rescan(&mut app, ctx);
        app.active_tab = ActiveTab::AccessibilityKeys;
        app
    }

    fn rescan(app: &mut WinTuneApp, ctx: &egui::Context) {
        app.request_ak_scan();
        run_until_ak_scanned(app, ctx);
    }

    /// Two frames, so the layout has settled; the output of the second.
    fn settled(app: &mut WinTuneApp, ctx: &egui::Context) -> egui::FullOutput {
        frame(app, ctx, tall_input(vec![]));
        frame(app, ctx, tall_input(vec![]))
    }

    fn texts(app: &mut WinTuneApp, ctx: &egui::Context) -> Vec<String> {
        drawn_texts(&settled(app, ctx))
    }

    fn center_of(app: &mut WinTuneApp, ctx: &egui::Context, text: &str) -> egui::Pos2 {
        let out = settled(app, ctx);
        text_center(&out, text)
            .unwrap_or_else(|| panic!("{text:?} not drawn: {:?}", drawn_texts(&out)))
    }

    fn click_text(app: &mut WinTuneApp, ctx: &egui::Context, text: &str) {
        let pos = center_of(app, ctx, text);
        click_at(app, ctx, pos);
    }

    /// The widget of `size` on the row of `id`, found through the row's
    /// description (a title may equal a section's).
    fn control_of(
        app: &mut WinTuneApp,
        ctx: &egui::Context,
        id: AkId,
        size: egui::Vec2,
    ) -> Option<egui::Pos2> {
        let description = messages::ak_description(app.tr, id);
        widget_right_of(app, ctx, &description, size)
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

    fn mouse(max_speed: u32, time_to_max: u32) -> BlockValue {
        BlockValue::Mouse {
            flags: 0x1000003E,
            max_speed,
            time_to_max,
            ctrl_speed: 0,
            reserved1: 0,
            reserved2: 0,
        }
    }

    #[test]
    fn the_page_draws_five_sections_in_catalog_order() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);

        let out = settled(&mut app, &ctx);

        let ys: Vec<f32> = AkSection::ALL
            .iter()
            .map(|s| {
                let text = messages::ak_section(app.tr, *s);
                text_center(&out, &text)
                    .unwrap_or_else(|| panic!("{text:?} not drawn"))
                    .y
            })
            .collect();
        assert!(ys.windows(2).all(|w| w[0] < w[1]), "{ys:?}");
        let shown = drawn_texts(&out);
        for key in [
            "ak.subtitle",
            "ak.header_note",
            "ak.up_to_date",
            "ak.preset.shortcuts_off",
        ] {
            assert!(shown.contains(&app.tr.t(key)), "{key} not drawn");
        }
        for id in AkId::ALL {
            let title = messages::ak_title(app.tr, id);
            assert!(shown.contains(&title), "{id:?} not drawn");
        }
        assert!(!shown.contains(&app.tr.t("tweaks.discard")));
        assert!(!shown.contains(&app.tr.t("ak.pill.not_applied")));
    }

    #[test]
    fn a_locked_block_disables_its_rows() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_access_keys().fail_get(Block::MouseKeys);
        let mut app = page_app(&fx, &ctx);
        let reason = messages::ak_problem(
            app.tr,
            &AkProblem::Unreadable {
                block: Block::MouseKeys,
                code: 5,
            },
        );
        assert!(reason.contains('5'), "{reason:?}");

        let toggle = control_of(&mut app, &ctx, MouseKeys, TOGGLE).expect("no toggle");
        let hover = hover_texts(&mut app, &ctx, toggle);
        assert!(hover.contains(&reason), "{hover:?}");
        click_at(&mut app, &ctx, toggle);
        assert!(app.ak_pending.is_empty(), "{:?}", app.ak_pending);
        assert_eq!(app.ak_control_disabled_reason(MouseKeys), Some(reason));
        assert_eq!(app.ak_control_disabled_reason(StickyKeys), None);
    }

    #[test]
    fn the_wrong_account_shows_a_banner() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        fx.set_account(AccountCheck::Different {
            process: "PC\\Admin".into(),
            session: "PC\\Ana".into(),
        });
        rescan(&mut app, &ctx);
        let banner = messages::ak_problem(
            app.tr,
            &AkProblem::WrongAccount {
                process: "PC\\Admin".into(),
                session: "PC\\Ana".into(),
            },
        );
        assert!(banner.contains("PC\\Admin") && banner.contains("PC\\Ana"));

        let shown = texts(&mut app, &ctx);

        assert!(shown.contains(&banner), "{shown:?}");
        for s in AkSection::ALL {
            let section = messages::ak_section(app.tr, s);
            assert!(!shown.contains(&section), "{section:?} drawn");
        }
        assert_eq!(app.ak_apply_disabled_reason(), Some(banner));
    }

    #[test]
    fn a_toggle_sets_a_pending_value_and_shows_the_pill() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);

        let toggle = control_of(&mut app, &ctx, StickyKeys, TOGGLE).expect("no toggle");
        click_at(&mut app, &ctx, toggle);

        assert_eq!(app.ak_pending.get(&StickyKeys), Some(&Flag(true)));
        let shown = texts(&mut app, &ctx);
        assert!(
            shown.contains(&app.tr.t("ak.pill.not_applied")),
            "{shown:?}"
        );
        assert!(shown.contains(&messages::pending(app.tr, 1)), "{shown:?}");
        assert!(shown.contains(&app.tr.t("tweaks.discard")), "{shown:?}");
        assert_eq!(app.ak_apply_disabled_reason(), None);
    }

    #[test]
    fn the_preset_button_only_fills_pending_values() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);

        let label = app.tr.t("ak.preset.shortcuts_off");
        let at = center_of(&mut app, &ctx, &label);
        let hover = hover_texts(&mut app, &ctx, at);
        assert!(
            hover.contains(&app.tr.t("ak.preset.shortcuts_off_hover")),
            "{hover:?}"
        );
        click_at(&mut app, &ctx, at);

        assert_eq!(app.ak_pending_count(), 4, "{:?}", app.ak_pending);
        assert_eq!(fx.fake_access_keys().sets(), []);
    }

    #[test]
    fn a_live_notification_time_off_the_list_is_the_current_entry() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        assert_eq!(app.ak_duration_entries().len(), 6);
        fx.fake_access_keys().put(BlockValue::Duration(10));
        rescan(&mut app, &ctx);

        let entries = app.ak_duration_entries();

        assert_eq!(entries[0], (10, "Current: 10 s".to_string()));
        let rest: Vec<(u32, String)> = DURATIONS
            .iter()
            .map(|&s| (s, messages::ak_duration(app.tr, s)))
            .collect();
        assert_eq!(entries[1..], rest[..]);
        assert!(app.ak_pending.is_empty());
        let shown = texts(&mut app, &ctx);
        assert!(shown.contains(&"Current: 10 s".to_string()), "{shown:?}");
    }

    #[test]
    fn an_off_step_live_value_is_shown_as_it_is() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        fx.fake_access_keys().put(mouse(85, 3333));
        rescan(&mut app, &ctx);

        let shown = texts(&mut app, &ctx);

        for want in ["85", "3.3 s"] {
            assert!(shown.iter().any(|t| t == want), "{want:?}: {shown:?}");
        }
        assert!(app.ak_pending.is_empty(), "{:?}", app.ak_pending);

        // Tabbing through every control, the sliders included, moves
        // nothing: a focused slider is not a moved slider.
        let tab = Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        for _ in 0..40 {
            frame(&mut app, &ctx, tall_input(vec![tab.clone()]));
            frame(&mut app, &ctx, tall_input(vec![]));
            assert!(app.ak_pending.is_empty(), "{:?}", app.ak_pending);
        }
    }

    #[test]
    fn the_more_menu_shows_only_with_a_snapshot() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        assert_eq!(
            control_of(&mut app, &ctx, StickySound, kit::OVERFLOW_BUTTON),
            None
        );

        app.ak_store
            .record_first("TEST\\user", "sticky_sound", "x", Flag(true));
        let more = control_of(&mut app, &ctx, StickySound, kit::OVERFLOW_BUTTON)
            .expect("no … with a snapshot");
        click_at(&mut app, &ctx, more);
        let out = settled(&mut app, &ctx);
        let restore = app.tr.t("tweaks.restore_original");
        assert_eq!(text_centers(&out, &restore).len(), 1, "one item only");
        click_text(&mut app, &ctx, &restore);

        let confirm = app.pending_confirm.as_ref().expect("no question");
        assert_eq!(
            confirm.action,
            ConfirmAction::RestoreAccessibilityKeys(vec!["sticky_sound".into()])
        );
    }

    #[test]
    fn the_filter_shortcut_note_shows_when_filter_keys_is_on() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        fx.fake_access_keys().put(BlockValue::Filter {
            flags: 0x7F,
            wait: 1000,
            delay: 1000,
            repeat: 500,
            bounce: 0,
        });
        rescan(&mut app, &ctx);
        let note = app.tr.t("ak.note.filter_shortcut_off");
        assert!(!texts(&mut app, &ctx).contains(&note));

        app.set_ak_wanted(FilterShortcut, Flag(false));

        let shown = texts(&mut app, &ctx);
        assert!(shown.contains(&note), "{shown:?}");
    }

    #[test]
    fn apply_with_filter_keys_on_opens_the_question() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        app.set_ak_wanted(FilterKeys, Flag(true));

        let apply = app.tr.t("tweaks.apply");
        click_text(&mut app, &ctx, &apply);

        let confirm = app.pending_confirm.as_ref().expect("no question");
        assert_eq!(
            confirm.action,
            ConfirmAction::ApplyAccessibilityKeysFilterOn
        );
        assert_eq!(fx.fake_access_keys().sets(), []);
    }

    #[test]
    fn ctrl_f_focuses_the_accessibility_keys_search() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        frame(&mut app, &ctx, tall_input(vec![]));

        frame(&mut app, &ctx, command(Key::F));
        frame(&mut app, &ctx, tall_input(vec![]));

        let id = polish::search_box_id(ActiveTab::AccessibilityKeys);
        assert_eq!(id, Some(egui::Id::new("search_accessibility_keys")));
        assert!(ctx.memory(|m| m.has_focus(id.unwrap())));
    }

    #[test]
    fn search_filters_rows_by_title() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);

        // Typed into the box, upper case.
        let id = polish::search_box_id(ActiveTab::AccessibilityKeys).unwrap();
        ctx.memory_mut(|m| m.request_focus(id));
        frame(&mut app, &ctx, tall_input(vec![]));
        frame(
            &mut app,
            &ctx,
            tall_input(vec![Event::Text("SHORTCUT".into())]),
        );

        let shown = texts(&mut app, &ctx);
        for id in [
            StickyShortcut,
            FilterShortcut,
            ToggleShortcut,
            MouseShortcut,
        ] {
            let title = messages::ak_title(app.tr, id);
            assert!(shown.contains(&title), "{title:?}: {shown:?}");
        }
        for hidden in [
            messages::ak_title(app.tr, MouseSpeed),
            messages::ak_section(app.tr, AkSection::Keyboard),
        ] {
            assert!(!shown.contains(&hidden), "{hidden:?} drawn");
        }

        app.ak_search = "nothing like it".into();
        let shown = texts(&mut app, &ctx);
        assert!(shown.contains(&app.tr.t("ak.no_match")), "{shown:?}");
    }

    #[test]
    fn the_page_shows_the_loading_line_until_the_first_scan() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.ak_scan_needed = false;
        app.active_tab = ActiveTab::AccessibilityKeys;
        let scanning = app.tr.t("ak.scanning");
        let speed = messages::ak_title(app.tr, MouseSpeed);

        let shown = texts(&mut app, &ctx);
        assert!(shown.contains(&scanning), "{shown:?}");
        assert!(!shown.contains(&speed));

        rescan(&mut app, &ctx);
        let shown = texts(&mut app, &ctx);
        assert!(!shown.contains(&scanning), "{shown:?}");
        assert!(shown.contains(&speed), "{shown:?}");
    }

    #[test]
    fn opening_the_page_requests_a_scan_and_reloads_the_store() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.ak_scan_needed = false;
        app.active_tab = ActiveTab::Home;
        assert!(app.ak_store_error.is_none());
        std::fs::write(&app.env.ak_store_path, "not json").unwrap();

        app.open_page(ActiveTab::AccessibilityKeys);

        assert_eq!(app.active_tab, ActiveTab::AccessibilityKeys);
        assert!(app.ak_scan_needed);
        assert!(app.ak_store_error.is_some(), "the store was not reloaded");

        // Already on the page: no new scan.
        app.ak_scan_needed = false;
        app.open_page(ActiveTab::AccessibilityKeys);
        assert!(!app.ak_scan_needed);
    }
}

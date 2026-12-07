//! The "User folders" page (spec 5.12): the six folders, each with the path
//! it shows, "Change…" and a `…` menu (Restore original, Windows default,
//! Open folder, Open old folder). Choices stay pending until Apply, which
//! always asks first. Built on `user_folders_state.rs` (scan, choices),
//! `user_folders_rows.rs` (menu, notes), `user_folders_jobs.rs` and
//! `user_folders_confirm.rs`.

use super::polish::{note_line, secondary_line, title_matches};
use super::user_folders_rows::UfMenuAction;
use super::{kit, polish, ActiveTab, WinTuneApp};
use crate::i18n::messages;
use crate::user_folders::{account_problem, UfId, UfLock, UfProblem, UfRule};
use eframe::egui;
use kit::{primary_button, secondary_button, space, PillKind};

/// What the user did on a row this frame.
enum RowAction {
    Change,
    Menu(UfMenuAction),
}

impl WinTuneApp {
    pub(super) fn show_user_folders_tab(&mut self, ctx: &egui::Context) {
        // Built once per frame and passed down: every row and Apply ask.
        let policy = self.uf_policy_text();
        // Before the panel, so the bar spans the whole page width and the
        // progress of a running job shows.
        self.uf_action_bar(ctx, policy.as_deref());
        let tr = self.tr;
        let name = tr.t("nav.user_folders");
        let subtitle = tr.t("uf.subtitle");
        Self::page_panel(ctx, |ui| {
            kit::page_header(ui, &["WinTune", &name], &name, Some(&subtitle), |_| {});
            secondary_line(ui, &tr.t("uf.header_note"));
            ui.add_space(space::S);
            self.uf_search_box(ui);
            ui.add_space(space::S);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| self.uf_sections(ui, policy.as_deref()));
        });
    }

    /// Why OneDrive or a network location holds the row (spec 5.9).
    fn uf_lock_text(&self, id: UfId) -> Option<String> {
        let problem = match self.uf_scan.as_ref()?.lock(id)? {
            UfLock::OneDrive { by_policy } => UfProblem::ManagedByOneDrive { id, by_policy },
            UfLock::Network => UfProblem::ManagedNetwork { id },
        };
        Some(messages::uf_problem(self.tr, &problem))
    }

    /// Why "Change…", "Windows default" and "Restore original" of `id` are
    /// disabled: a running job or an unreadable store, the policy (`policy`,
    /// `uf_policy_text` of this frame), the live path unreadable, or a lock.
    /// An open question needs no reason: its dialog takes every click.
    pub(super) fn uf_control_disabled_reason(
        &self,
        id: UfId,
        policy: Option<&str>,
    ) -> Option<String> {
        self.busy_or_blocked(&self.uf_store_error)
            .or_else(|| policy.map(str::to_string))
            .or_else(|| self.uf_unreadable(id))
            .or_else(|| self.uf_lock_text(id))
    }

    /// The wrong-account (or unknown-account) text of the last scan.
    fn uf_account_text(&self) -> Option<String> {
        let problem = account_problem(&self.uf_scan.as_ref()?.account)?;
        Some(messages::uf_problem(self.tr, &problem))
    }

    /// Why Apply is disabled, first reason first: a running job, the
    /// unreadable store, the wrong account, the policy, a folder Windows
    /// could not read (the engine refuses every Apply then, pre-flight F8),
    /// the places unreadable (ruling R7), an invalid choice, nothing to
    /// write. The account and the policy come before "Nothing to apply":
    /// they are why nothing would be written.
    pub(super) fn uf_apply_disabled_reason(&self, policy: Option<&str>) -> Option<String> {
        let tr = self.tr;
        let scan = self.uf_scan.as_ref();
        self.busy_or_blocked(&None)
            .or_else(|| self.uf_blocked_reason())
            .or_else(|| self.uf_account_text())
            .or_else(|| policy.map(str::to_string))
            .or_else(|| UfId::ALL.into_iter().find_map(|id| self.uf_unreadable(id)))
            .or_else(|| {
                let e = scan?.places.as_ref().err()?;
                Some(messages::uf_rule(tr, UfRule::Unreadable(e.code)))
            })
            .or_else(|| {
                self.uf_any_invalid()
                    .then(|| tr.t("uf.apply_blocked_invalid"))
            })
            .or_else(|| (self.uf_pending_count() == 0).then(|| tr.t("uf.nothing_to_apply")))
    }

    /// The page's bar: how many choices are not applied, Discard and Apply;
    /// or the job's progress while one runs.
    fn uf_action_bar(&mut self, ctx: &egui::Context, policy: Option<&str>) {
        let tr = self.tr;
        // Every choice drawn "Not applied", an invalid one included.
        let pending = self.uf_pending.len();
        let status = if pending > 0 {
            messages::pending(tr, pending)
        } else {
            tr.t("uf.up_to_date")
        };
        let disabled_reason = self.uf_apply_disabled_reason(policy);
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
            self.start_uf_apply(ctx);
        }
        if discard {
            self.discard_uf_changes();
        }
    }

    fn uf_search_box(&mut self, ui: &mut egui::Ui) {
        let id = polish::search_box_id(ActiveTab::UserFolders).expect("search box");
        let mut search = std::mem::take(&mut self.uf_search);
        let resp = kit::search_box(ui, id, &mut search, &self.tr.t("uf.search"));
        self.uf_search = search;
        self.focus_search_if_requested(&resp);
    }

    /// The loading line, or the wrong-account banner, or the policy banner
    /// over the section of the folders the search keeps.
    fn uf_sections(&mut self, ui: &mut egui::Ui, policy: Option<&str>) {
        let tr = self.tr;
        let Some(scan) = &self.uf_scan else {
            kit::card(ui, |ui| note_line(ui, &tr.t("uf.scanning")));
            return;
        };
        if let Some(problem) = account_problem(&scan.account) {
            let text = messages::uf_problem(tr, &problem);
            kit::banner(ui, kit::BannerKind::Error, &text, None);
            return;
        }
        if let Some(text) = policy {
            kit::banner(ui, kit::BannerKind::Warning, text, None);
            ui.add_space(space::S);
        }
        let query = self.uf_search.trim().to_lowercase();
        let ids: Vec<UfId> = UfId::ALL
            .into_iter()
            .filter(|id| title_matches(&query, &messages::uf_title(tr, *id)))
            .collect();
        if ids.is_empty() {
            note_line(ui, &tr.t("uf.no_match"));
            return;
        }
        let mut actions = Vec::new();
        kit::section(ui, &tr.t("uf.section.folders"), |ui| {
            for id in ids {
                if let Some(action) = self.uf_row(ui, id, policy) {
                    actions.push((id, action));
                }
            }
        });

        // After drawing, as on the other module pages.
        for (id, action) in actions {
            match action {
                RowAction::Change => self.pick_uf_folder(id),
                RowAction::Menu(action) => self.uf_menu_action(id, action),
            }
        }
    }

    /// The pills of a row: "Not applied", "Folder missing", then its lock.
    fn uf_pills(&self, id: UfId) -> Vec<(String, PillKind)> {
        let tr = self.tr;
        let mut pills = Vec::new();
        if self.uf_pending.contains_key(&id) {
            // Red when the choice breaks a rule: Apply's reason says
            // "Fix the folders marked in red first".
            let kind = if self.uf_row_rule(id).is_some() {
                PillKind::Danger
            } else {
                PillKind::Accent
            };
            pills.push((tr.t("uf.pill.not_applied"), kind));
        }
        if self.uf_live_missing(id) {
            pills.push((tr.t("uf.pill.missing"), PillKind::Warning));
        }
        let lock = self.uf_scan.as_ref().and_then(|scan| scan.lock(id));
        let key = match lock {
            Some(UfLock::OneDrive { by_policy: true }) => Some("uf.pill.managed"),
            Some(UfLock::OneDrive { by_policy: false }) => Some("uf.pill.onedrive"),
            Some(UfLock::Network) => Some("uf.pill.network"),
            None => None,
        };
        if let Some(key) = key {
            pills.push((tr.t(key), PillKind::Neutral));
        }
        pills
    }

    /// One folder: title, description and note on the left; then, right to
    /// left, the `…` menu, "Change…", the shown path and the pills.
    fn uf_row(&self, ui: &mut egui::Ui, id: UfId, policy: Option<&str>) -> Option<RowAction> {
        let tr = self.tr;
        let title = messages::uf_title(tr, id);
        let description = messages::uf_description(tr, id);
        let shown = self
            .uf_shown(id)
            .unwrap_or_else(|| tr.t("uf.unknown_location"));
        let reason = self.uf_control_disabled_reason(id, policy);
        let note = self.uf_row_note(id);
        let menu = self.uf_menu(id, reason.as_deref());
        let items: Vec<kit::MenuItem> = menu
            .iter()
            .map(|(_, label, why)| kit::MenuItem {
                label,
                enabled: why.is_none(),
                disabled_hint: why.as_deref(),
            })
            .collect();
        let pills = self.uf_pills(id);
        let change = tr.t("uf.change");
        let more = tr.t("tweaks.more");
        let more_for = tr.t_args("tweaks.more_for", &[&title]);
        let setting = kit::SettingRow {
            icon: None,
            title: &title,
            description: Some(&description),
            hover: None,
        };

        let mut action = None;
        let trailing = |ui: &mut egui::Ui| {
            // The `…` sits in the same column on every row; it is drawn
            // last, so Tab reaches "Change…" first.
            let slot = kit::overflow_slot(ui);
            let resp = ui.add_enabled(reason.is_none(), secondary_button(&change));
            let resp = match &reason {
                Some(reason) => resp.on_disabled_hover_text(reason),
                None => resp,
            };
            if resp.clicked() {
                action = Some(RowAction::Change);
            }
            kit::path_label(ui, &shown);
            let salt = format!("uf_{}", id.key());
            if let Some(i) = kit::overflow_menu_in(ui, slot, &salt, &more, &more_for, &items) {
                action = menu.get(i).map(|(a, ..)| RowAction::Menu(*a));
            }
            for (text, kind) in &pills {
                kit::pill(ui, text, *kind);
            }
        };
        match &note {
            Some(note) => setting.show_with_note(ui, note, note, trailing),
            None => setting.show(ui, trailing),
        }
        action
    }
}

#[cfg(test)]
mod tests {
    use super::super::confirm::ConfirmAction;
    use super::super::test_support::*;
    use super::super::user_folders_rows::UfMenuAction::{self, *};
    use super::super::{kit, polish, ActiveTab, WinTuneApp};
    use crate::i18n::messages;
    use crate::mouse_keyboard::AccountCheck;
    use crate::user_folders::UfId::{self, *};
    use crate::user_folders::{
        account_problem, FoldersApi, PathFacts, PathKind, PolicyState, UfCall, UfChoice, UfProblem,
        UfRead, UfRule, FAKE_ERROR,
    };
    use egui::{Event, Key, Modifiers};
    use std::path::PathBuf;

    const USER: &str = "TEST\\user";
    const LIVE_DL: &str = r"C:\Users\Demo\Downloads";

    /// The User folders page, its first scan finished.
    fn page_app(fx: &TempIcons, ctx: &egui::Context) -> WinTuneApp {
        let mut app = fx.app(ctx);
        rescan(&mut app, ctx);
        app.active_tab = ActiveTab::UserFolders;
        app
    }

    fn rescan(app: &mut WinTuneApp, ctx: &egui::Context) {
        app.request_uf_scan();
        run_until_uf_scanned(app, ctx);
    }

    /// Two frames, so the layout has settled; the output of the second.
    fn settled(app: &mut WinTuneApp, ctx: &egui::Context) -> egui::FullOutput {
        frame(app, ctx, tall_input(vec![]));
        frame(app, ctx, tall_input(vec![]))
    }

    fn texts(app: &mut WinTuneApp, ctx: &egui::Context) -> Vec<String> {
        drawn_texts(&settled(app, ctx))
    }

    fn drawn_containing(shown: &[String], part: &str) -> bool {
        shown.iter().any(|t| t.contains(part))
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

    fn key_press(key: Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    fn picked(path: &str) -> Option<PathBuf> {
        Some(PathBuf::from(path))
    }

    /// Why the controls of `id` are disabled, as the page asks this frame.
    fn control(app: &WinTuneApp, id: UfId) -> Option<String> {
        let policy = app.uf_policy_text();
        app.uf_control_disabled_reason(id, policy.as_deref())
    }

    /// The `…` menu of `id`, as the page builds it this frame.
    fn menu(app: &WinTuneApp, id: UfId) -> Vec<(UfMenuAction, String, Option<String>)> {
        let reason = control(app, id);
        app.uf_menu(id, reason.as_deref())
    }

    fn actions(app: &WinTuneApp, id: UfId) -> Vec<UfMenuAction> {
        menu(app, id).into_iter().map(|(a, ..)| a).collect()
    }

    /// The label and disabled reason of `action` in the menu of `id`.
    fn item(app: &WinTuneApp, id: UfId, action: UfMenuAction) -> (String, Option<String>) {
        menu(app, id)
            .into_iter()
            .find(|(a, ..)| *a == action)
            .map(|(_, label, why)| (label, why))
            .unwrap_or_else(|| panic!("no {action:?} for {id:?}"))
    }

    /// Center of the "Change…" button on the row of `id`.
    fn change_of(app: &mut WinTuneApp, ctx: &egui::Context, id: UfId) -> egui::Pos2 {
        let out = settled(app, ctx);
        let description = messages::uf_description(app.tr, id);
        let row = text_center(&out, &description).expect("row not drawn");
        text_centers(&out, &app.tr.t("uf.change"))
            .into_iter()
            .min_by(|a, b| (a.y - row.y).abs().total_cmp(&(b.y - row.y).abs()))
            .expect("no Change…")
    }

    /// Opens the `…` menu of `id`.
    fn open_menu(app: &mut WinTuneApp, ctx: &egui::Context, id: UfId) {
        let description = messages::uf_description(app.tr, id);
        let more =
            widget_right_of(app, ctx, &description, kit::OVERFLOW_BUTTON).expect("no … on the row");
        click_at(app, ctx, more);
    }

    fn apply_hover(app: &mut WinTuneApp, ctx: &egui::Context) -> Vec<String> {
        let apply = app.tr.t("tweaks.apply");
        let at = center_of(app, ctx, &apply);
        hover_texts(app, ctx, at)
    }

    fn put_onedrive(fx: &TempIcons) -> &'static str {
        let fake = fx.fake_folders();
        let mut places = fake.places().unwrap();
        places.onedrive = vec![r"C:\Users\Demo\OneDrive".into()];
        fake.set_places(Ok(places));
        let in_onedrive = r"C:\Users\Demo\OneDrive\Pictures";
        fake.add_dir(in_onedrive);
        fake.put(Pictures, in_onedrive);
        in_onedrive
    }

    #[test]
    fn the_page_draws_six_rows_in_catalog_order() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);

        for lang in ["en", "fr"] {
            app.set_language(lang);
            let out = settled(&mut app, &ctx);
            let ys: Vec<f32> = UfId::ALL
                .iter()
                .map(|id| {
                    let title = messages::uf_title(app.tr, *id);
                    text_center(&out, &title)
                        .unwrap_or_else(|| panic!("{lang}: {title:?} not drawn"))
                        .y
                })
                .collect();
            assert!(ys.windows(2).all(|w| w[0] < w[1]), "{lang}: {ys:?}");
            let shown = drawn_texts(&out);
            for key in [
                "nav.user_folders",
                "uf.subtitle",
                "uf.header_note",
                "uf.section.folders",
                "uf.up_to_date",
            ] {
                assert!(shown.contains(&app.tr.t(key)), "{lang}: {key} not drawn");
            }
            assert!(shown.contains(&LIVE_DL.to_string()), "{lang}: {shown:?}");
            assert!(!shown.contains(&app.tr.t("uf.pill.not_applied")));
            assert!(!shown.contains(&app.tr.t("tweaks.discard")));
        }
    }

    #[test]
    fn a_pick_becomes_pending_with_now_and_not_applied() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        fx.fake_folders().add_dir(r"D:\Dl");
        fx.set_picked(picked(r"D:\Dl"));

        let change = change_of(&mut app, &ctx, Downloads);
        click_at(&mut app, &ctx, change);

        assert_eq!(fx.pick_starts().last(), Some(&picked(LIVE_DL)));
        let pending = app.uf_pending.get(&Downloads).expect("pending");
        assert_eq!(pending.target, Ok(r"D:\Dl".to_string()));
        let shown = texts(&mut app, &ctx);
        let now = app.tr.t_args("uf.now", &[&LIVE_DL]);
        assert!(shown.contains(&now), "{now:?}: {shown:?}");
        for drawn in [
            app.tr.t("uf.pill.not_applied"),
            r"D:\Dl".to_string(),
            messages::pending(app.tr, 1),
            app.tr.t("tweaks.discard"),
        ] {
            assert!(shown.contains(&drawn), "{drawn:?}: {shown:?}");
        }
        assert_eq!(app.uf_apply_disabled_reason(None), None);

        // Discard forgets it.
        let label = app.tr.t("tweaks.discard");
        click_text(&mut app, &ctx, &label);
        assert!(app.uf_pending.is_empty());
    }

    /// "Fix the folders marked in red first": an invalid choice's pill is
    /// red, a valid one's stays the accent.
    #[test]
    fn an_invalid_choice_has_a_red_pill() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        fx.fake_folders().add_dir(r"D:\Dl");
        app.set_uf_wanted(Downloads, UfChoice::Folder(r"D:\Dl".into()));
        app.set_uf_wanted(Music, UfChoice::Folder(r"\\srv\m".into()));
        assert_eq!(app.uf_row_rule(Music), Some(UfRule::NetworkPath));
        let not_applied = app.tr.t("uf.pill.not_applied");

        assert_eq!(
            app.uf_pills(Downloads),
            [(not_applied.clone(), kit::PillKind::Accent)]
        );
        assert_eq!(app.uf_pills(Music), [(not_applied, kit::PillKind::Danger)]);
    }

    #[test]
    fn an_invalid_pick_disables_apply_with_its_rule() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        let usb = PathFacts {
            kind: PathKind::NotProbed,
            drive: 2,
            volume_root: None,
            final_path: None,
        };
        fx.fake_folders().put_facts(r"F:\X", usb);
        fx.set_picked(picked(r"F:\X"));

        let change = change_of(&mut app, &ctx, Downloads);
        click_at(&mut app, &ctx, change);

        let rule = messages::uf_rule(app.tr, UfRule::NotFixedDrive);
        let shown = texts(&mut app, &ctx);
        assert!(drawn_containing(&shown, &rule), "{rule:?}: {shown:?}");
        let invalid = app.tr.t("uf.apply_blocked_invalid");
        assert_eq!(app.uf_apply_disabled_reason(None), Some(invalid.clone()));
        let hover = apply_hover(&mut app, &ctx);
        assert!(hover.contains(&invalid), "{hover:?}");
    }

    #[test]
    fn apply_opens_the_confirmation() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        fx.fake_folders().add_dir(r"D:\Dl");
        app.set_uf_wanted(Downloads, UfChoice::Folder(r"D:\Dl".into()));

        let label = app.tr.t("tweaks.apply");

        click_text(&mut app, &ctx, &label);

        let confirm = app.pending_confirm.as_ref().expect("no question");
        assert_eq!(confirm.action, ConfirmAction::ApplyUserFolders);
        assert_eq!(fx.fake_folders().sets(), []);
    }

    #[test]
    fn the_missing_pill_and_note() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_folders().put(Videos, r"E:\Videos");
        let mut app = page_app(&fx, &ctx);

        let shown = texts(&mut app, &ctx);
        let title = messages::uf_title(app.tr, Videos);
        for drawn in [
            app.tr.t("uf.pill.missing"),
            app.tr.t_args("uf.note.missing", &[&title]),
        ] {
            assert!(shown.contains(&drawn), "{drawn:?}: {shown:?}");
        }
        assert_eq!(control(&app, Videos), None);
        let missing = app.tr.t("uf.pill.missing");
        assert_eq!(item(&app, Videos, OpenFolder).1, Some(missing));
        assert_eq!(item(&app, Videos, WindowsDefault).1, None);

        // Change… is enabled: the picker opens (nowhere, the folder is gone).
        let change = change_of(&mut app, &ctx, Videos);
        click_at(&mut app, &ctx, change);
        assert_eq!(fx.pick_starts(), [None]);
    }

    #[test]
    fn the_three_locks_disable_their_controls() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let in_onedrive = put_onedrive(&fx);
        fx.fake_folders().put(Music, r"\\srv\m");
        let mut app = fx.app(&ctx);
        app.uf_store
            .record_first(USER, "pictures", "x", r"C:\Users\Demo\Pictures".into());
        app.uf_store
            .record_first(USER, "music", "x", r"C:\Users\Demo\Music".into());
        rescan(&mut app, &ctx);
        app.active_tab = ActiveTab::UserFolders;
        let tr = app.tr;

        let shown = texts(&mut app, &ctx);
        for key in [
            "uf.pill.onedrive",
            "uf.note.onedrive",
            "uf.pill.network",
            "uf.note.network",
        ] {
            assert!(shown.contains(&tr.t(key)), "{key}: {shown:?}");
        }
        assert!(!shown.contains(&tr.t("uf.pill.managed")));
        let onedrive = messages::uf_problem(
            tr,
            &UfProblem::ManagedByOneDrive {
                id: Pictures,
                by_policy: false,
            },
        );
        let network = messages::uf_problem(tr, &UfProblem::ManagedNetwork { id: Music });
        for (id, lock) in [(Pictures, &onedrive), (Music, &network)] {
            assert_eq!(control(&app, id).as_ref(), Some(lock), "{id:?}");
            assert_eq!(item(&app, id, WindowsDefault).1.as_ref(), Some(lock));
            assert_eq!(item(&app, id, RestoreOriginal).1.as_ref(), Some(lock));
            assert_eq!(item(&app, id, OpenFolder).1, None, "{id:?}");
            let change = change_of(&mut app, &ctx, id);
            click_at(&mut app, &ctx, change);
            assert_eq!(fx.pick_starts(), [], "{id:?}: the picker opened");
        }
        let change = change_of(&mut app, &ctx, Pictures);
        let hover = hover_texts(&mut app, &ctx, change);
        assert!(hover.contains(&onedrive), "{hover:?}");
        assert_eq!(control(&app, Documents), None);

        // OneDrive's policy: the KFM folder is managed by the organization.
        let blocked = PolicyState {
            kfm_block_opt_out: true,
            ..PolicyState::default()
        };
        fx.fake_folders().set_policy(Ok(blocked));
        rescan(&mut app, &ctx);
        let shown = texts(&mut app, &ctx);
        assert!(shown.contains(&tr.t("uf.pill.managed")), "{shown:?}");
        assert!(!shown.contains(&tr.t("uf.pill.onedrive")));
        assert!(!shown.contains(&tr.t("uf.note.onedrive")));
        assert!(control(&app, Pictures).is_some());
        assert_eq!(item(&app, Pictures, OpenFolder).1, None);
        app.uf_menu_action(Pictures, OpenFolder);
        assert_eq!(fx.opened_folders(), [PathBuf::from(in_onedrive)]);
    }

    #[test]
    fn the_policy_and_account_banners() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let fake = fx.fake_folders();
        let mut app = page_app(&fx, &ctx);
        let tr = app.tr;
        let disabled = PolicyState {
            personal_dir_change_disabled: true,
            ..PolicyState::default()
        };
        fake.set_policy(Ok(disabled));
        rescan(&mut app, &ctx);

        let policy = messages::uf_problem(tr, &UfProblem::PolicyBlocked);
        let shown = texts(&mut app, &ctx);
        assert!(shown.contains(&policy), "{shown:?}");
        for id in UfId::ALL {
            assert!(shown.contains(&messages::uf_title(tr, id)), "{id:?}");
            assert_eq!(control(&app, id), Some(policy.clone()), "{id:?}");
            assert_eq!(item(&app, id, OpenFolder).1, None, "{id:?}");
        }
        let change = change_of(&mut app, &ctx, Desktop);
        click_at(&mut app, &ctx, change);
        assert_eq!(fx.pick_starts(), [], "the picker opened under the policy");
        // The silent no-op Apply says why.
        assert_eq!(
            app.uf_apply_disabled_reason(Some(&policy)),
            Some(policy.clone())
        );
        let hover = apply_hover(&mut app, &ctx);
        assert!(hover.contains(&policy), "{hover:?}");

        fake.set_policy(Err(FAKE_ERROR));
        rescan(&mut app, &ctx);
        let unknown = messages::uf_problem(tr, &UfProblem::PolicyUnknown(FAKE_ERROR.code));
        assert!(texts(&mut app, &ctx).contains(&unknown));

        // Another account: the banner replaces the section, and Apply names it
        // even with a choice kept.
        fake.set_policy(Ok(PolicyState::default()));
        rescan(&mut app, &ctx);
        fake.add_dir(r"D:\Dl");
        app.set_uf_wanted(Downloads, UfChoice::Folder(r"D:\Dl".into()));
        let wrong = AccountCheck::Different {
            process: "PC\\Admin".into(),
            session: "PC\\Ana".into(),
        };
        fx.set_account(wrong.clone());
        rescan(&mut app, &ctx);
        let banner = messages::uf_problem(tr, &account_problem(&wrong).unwrap());
        assert!(banner.contains("PC\\Admin") && banner.contains("PC\\Ana"));
        let shown = texts(&mut app, &ctx);
        assert!(shown.contains(&banner), "{shown:?}");
        for id in UfId::ALL {
            assert!(!shown.contains(&messages::uf_title(tr, id)), "{id:?} drawn");
        }
        assert!(app.uf_pending.contains_key(&Downloads));
        assert_eq!(app.uf_apply_disabled_reason(None), Some(banner.clone()));
        let hover = apply_hover(&mut app, &ctx);
        assert!(hover.contains(&banner), "{hover:?}");
    }

    #[test]
    fn windows_default_disabled_cases() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let fake = fx.fake_folders();
        fake.fail_default(Music);
        fake.add_dir(r"D:\Docs");
        let mut app = page_app(&fx, &ctx);
        let tr = app.tr;

        let (label, why) = item(&app, Downloads, WindowsDefault);
        assert_eq!(label, tr.t_args("uf.windows_default", &[&LIVE_DL]));
        assert_eq!(why, Some(tr.t("uf.default_same")));

        let (label, why) = item(&app, Music, WindowsDefault);
        let unknown = tr.t("uf.unknown_location");
        assert_eq!(label, tr.t_args("uf.windows_default", &[&unknown]));
        let error = messages::uf_problem(
            tr,
            &UfProblem::Unreadable {
                what: UfRead::Default(Music),
                code: FAKE_ERROR.code,
            },
        );
        assert_eq!(why, Some(error.clone()));
        open_menu(&mut app, &ctx, Music);
        let at = center_of(&mut app, &ctx, &label);
        let hover = hover_texts(&mut app, &ctx, at);
        assert!(hover.contains(&error), "{hover:?}");
        frame(&mut app, &ctx, tall_input(vec![key_press(Key::Escape)]));

        // A pick elsewhere: the default is offered again; once chosen, the
        // row shows it and the item is disabled.
        app.set_uf_wanted(Documents, UfChoice::Folder(r"D:\Docs".into()));
        assert_eq!(item(&app, Documents, WindowsDefault).1, None);
        app.uf_menu_action(Documents, WindowsDefault);
        assert!(
            !app.uf_pending.contains_key(&Documents),
            "back at the live path"
        );
    }

    /// Review Focus 5: a default folder that is gone stays offered, and
    /// choosing it creates it.
    #[test]
    fn windows_default_is_offered_for_a_missing_default_folder() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let gone = PathFacts {
            kind: PathKind::Missing,
            drive: 3,
            volume_root: Some(r"C:\".into()),
            final_path: None,
        };
        fx.fake_folders().put_facts(LIVE_DL, gone);
        let mut app = page_app(&fx, &ctx);
        assert_eq!(item(&app, Downloads, WindowsDefault).1, None);

        open_menu(&mut app, &ctx, Downloads);
        let (label, _) = item(&app, Downloads, WindowsDefault);
        click_text(&mut app, &ctx, &label);
        let pending = app.uf_pending.get(&Downloads).expect("pending");
        assert_eq!(pending.choice, UfChoice::WindowsDefault);
        assert_eq!(
            item(&app, Downloads, WindowsDefault).1,
            Some(app.tr.t("uf.default_same")),
            "already chosen"
        );

        let label = app.tr.t("tweaks.apply");

        click_text(&mut app, &ctx, &label);
        assert_eq!(
            app.pending_confirm.as_ref().map(|c| c.action.clone()),
            Some(ConfirmAction::ApplyUserFolders)
        );
        app.resolve_confirm(&ctx, true);
        run_until_idle(&mut app, &ctx);
        let creates: Vec<UfCall> = fx
            .fake_folders()
            .calls()
            .into_iter()
            .filter(|c| matches!(c, UfCall::Create(_)))
            .collect();
        assert_eq!(
            creates,
            [UfCall::Create(Downloads)],
            "{}",
            app.last_notice()
        );
    }

    #[test]
    fn restore_and_open_old_folder_follow_the_snapshot() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let fake = fx.fake_folders();
        for dir in [r"D:\OldV", r"D:\NewV"] {
            fake.add_dir(dir);
        }
        fake.put(Videos, r"D:\NewV");
        let mut app = page_app(&fx, &ctx);
        assert_eq!(
            actions(&app, Videos),
            [WindowsDefault, OpenFolder],
            "no snapshot"
        );

        app.uf_store
            .record_first(USER, "music", "x", r"E:\Gone".into());
        app.uf_store
            .record_first(USER, "videos", "x", r"D:\OldV".into());
        app.uf_store
            .record_first(USER, "documents", "x", r"D:\NewV".into());
        rescan(&mut app, &ctx);
        let tr = app.tr;

        assert_eq!(
            actions(&app, Music),
            [RestoreOriginal, WindowsDefault, OpenFolder, OpenOldFolder]
        );
        let missing = Some(tr.t("uf.original_missing"));
        assert_eq!(item(&app, Music, RestoreOriginal).1, missing);
        assert_eq!(item(&app, Music, OpenOldFolder).1, missing);
        let videos = messages::uf_title(tr, Videos);
        assert_eq!(
            item(&app, Documents, RestoreOriginal).1,
            Some(tr.t_args("uf.restore_blocked", &[&videos])),
            "Videos is in the way"
        );
        assert_eq!(item(&app, Videos, RestoreOriginal).1, None);
        assert_eq!(item(&app, Videos, OpenOldFolder).1, None);

        open_menu(&mut app, &ctx, Videos);
        click_text(&mut app, &ctx, &tr.t("uf.open_old_folder"));
        assert_eq!(fx.opened_folders().last(), Some(&PathBuf::from(r"D:\OldV")));
        open_menu(&mut app, &ctx, Videos);
        click_text(&mut app, &ctx, &tr.t("uf.open_folder"));
        assert_eq!(fx.opened_folders().last(), Some(&PathBuf::from(r"D:\NewV")));
        open_menu(&mut app, &ctx, Videos);
        click_text(&mut app, &ctx, &tr.t("tweaks.restore_original"));
        assert_eq!(
            app.pending_confirm.as_ref().map(|c| c.action.clone()),
            Some(ConfirmAction::RestoreUserFolders(vec!["videos".into()]))
        );
    }

    #[test]
    fn the_files_stay_note_shows_after_a_change() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        let note = app.tr.t("uf.files_stay");
        app.uf_store
            .record_first(USER, "music", "x", r"c:\users\demo\MUSIC\".into());
        assert!(!texts(&mut app, &ctx).contains(&note), "same folder");

        fx.fake_folders().add_dir(r"D:\M");
        fx.fake_folders().put(Music, r"D:\M");
        rescan(&mut app, &ctx);

        let shown = texts(&mut app, &ctx);
        assert!(shown.contains(&note), "{shown:?}");
        assert_eq!(app.uf_row_note(Music), Some(note));
        assert_eq!(app.uf_row_note(Videos), None);
    }

    #[test]
    fn row_controls_wait_for_a_job_and_a_question() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_folders().add_dir(r"D:\Dl");
        let mut app = page_app(&fx, &ctx);
        app.uf_store
            .record_first(USER, "music", "x", r"C:\Users\Demo\Music".into());
        rescan(&mut app, &ctx);

        let release = hold_job(&mut app);
        let busy = control(&app, Music).expect("enabled during a job");
        assert!(busy.contains(&app.tr.t("job.name.build_pak")), "{busy}");
        for action in [RestoreOriginal, WindowsDefault] {
            assert_eq!(
                item(&app, Music, action).1,
                Some(busy.clone()),
                "{action:?}"
            );
        }
        assert_eq!(item(&app, Music, OpenFolder).1, None);
        fx.set_picked(picked(r"D:\Dl"));
        let change = change_of(&mut app, &ctx, Downloads);
        click_at(&mut app, &ctx, change);
        assert_eq!(fx.pick_starts(), [], "picked during a job");
        release.send(()).unwrap();
        run_until_idle(&mut app, &ctx);

        // A question open: the dialog takes the click (as on every page).
        app.set_uf_wanted(Downloads, UfChoice::Folder(r"D:\Dl".into()));
        app.start_uf_apply(&ctx);
        assert!(app.pending_confirm.is_some());
        let change = change_of(&mut app, &ctx, Music);
        click_at(&mut app, &ctx, change);
        assert_eq!(fx.pick_starts(), [], "picked behind the question");
    }

    /// Ruling R7: without the places, every choice is unreadable.
    #[test]
    fn unreadable_places_mark_every_choice_and_block_apply() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_folders().set_places(Err(FAKE_ERROR));
        fx.fake_folders().add_dir(r"D:\Dl");
        let mut app = page_app(&fx, &ctx);
        let rule = messages::uf_rule(app.tr, UfRule::Unreadable(FAKE_ERROR.code));
        assert_eq!(app.uf_apply_disabled_reason(None), Some(rule.clone()));

        app.set_uf_wanted(Downloads, UfChoice::Folder(r"D:\Dl".into()));

        let shown = texts(&mut app, &ctx);
        assert!(drawn_containing(&shown, &rule), "{shown:?}");
        let hover = apply_hover(&mut app, &ctx);
        assert!(hover.contains(&rule), "{hover:?}");
    }

    /// Pre-flight F8: a folder Windows could not read refuses every Apply.
    #[test]
    fn a_failed_read_locks_its_row_and_apply() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_folders().fail_get(Music);
        fx.fake_folders().add_dir(r"D:\Dl");
        let mut app = page_app(&fx, &ctx);
        let error = messages::uf_problem(
            app.tr,
            &UfProblem::Unreadable {
                what: UfRead::Folder(Music),
                code: FAKE_ERROR.code,
            },
        );
        app.set_uf_wanted(Downloads, UfChoice::Folder(r"D:\Dl".into()));

        assert_eq!(control(&app, Music), Some(error.clone()));
        assert_eq!(item(&app, Music, OpenFolder).1, Some(error.clone()));
        assert_eq!(control(&app, Downloads), None);
        assert_eq!(app.uf_apply_disabled_reason(None), Some(error));
    }

    #[test]
    fn ctrl_f_focuses_the_user_folders_search() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);
        frame(&mut app, &ctx, tall_input(vec![]));

        frame(&mut app, &ctx, command(Key::F));
        frame(&mut app, &ctx, tall_input(vec![]));

        let id = polish::search_box_id(ActiveTab::UserFolders);
        assert_eq!(id, Some(egui::Id::new("search_user_folders")));
        assert!(ctx.memory(|m| m.has_focus(id.unwrap())));
    }

    #[test]
    fn search_filters_rows_by_title() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = page_app(&fx, &ctx);

        let id = polish::search_box_id(ActiveTab::UserFolders).unwrap();
        ctx.memory_mut(|m| m.request_focus(id));
        frame(&mut app, &ctx, tall_input(vec![]));
        frame(&mut app, &ctx, tall_input(vec![Event::Text("DOW".into())]));

        let shown = texts(&mut app, &ctx);
        assert!(shown.contains(&messages::uf_title(app.tr, Downloads)));
        for hidden in [Desktop, Documents, Music, Pictures, Videos] {
            let title = messages::uf_title(app.tr, hidden);
            assert!(!shown.contains(&title), "{title:?} drawn");
        }

        app.uf_search = "nothing like it".into();
        let shown = texts(&mut app, &ctx);
        assert!(shown.contains(&app.tr.t("uf.no_match")), "{shown:?}");
        assert!(!shown.contains(&app.tr.t("uf.section.folders")));
    }

    #[test]
    fn the_page_shows_the_loading_line_until_the_first_scan() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.uf_scan_needed = false;
        app.active_tab = ActiveTab::UserFolders;
        let scanning = app.tr.t("uf.scanning");
        let music = messages::uf_title(app.tr, Music);

        let shown = texts(&mut app, &ctx);
        assert!(shown.contains(&scanning), "{shown:?}");
        assert!(!shown.contains(&music));

        rescan(&mut app, &ctx);
        let shown = texts(&mut app, &ctx);
        assert!(!shown.contains(&scanning), "{shown:?}");
        assert!(shown.contains(&music), "{shown:?}");
    }

    #[test]
    fn opening_the_page_requests_a_scan() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.uf_scan_needed = false;
        app.active_tab = ActiveTab::Home;
        assert!(app.uf_store_error.is_none());
        std::fs::write(&app.env.uf_store_path, "not json").unwrap();

        app.open_page(ActiveTab::UserFolders);

        assert_eq!(app.active_tab, ActiveTab::UserFolders);
        assert!(app.uf_scan_needed);
        assert!(app.uf_store_error.is_some(), "the store was not reloaded");

        // Already on the page: no new scan.
        app.uf_scan_needed = false;
        app.open_page(ActiveTab::UserFolders);
        assert!(!app.uf_scan_needed);
    }
}

//! Operation history: every registry job is appended to history.jsonl and
//! listed (newest first) on the History page.

use super::{kit, WinTuneApp};
use crate::associations::OperationReport;
use crate::history::{append_entry, read_recent, HistoryEntry};
use crate::i18n::messages;
use eframe::egui::{self, RichText};

/// Entries kept in memory.
pub(super) const HISTORY_LIMIT: usize = 200;

/// Operations drawn before "Show all".
const RECENT_SHOWN: usize = 20;

/// Module filter of the operations list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum HistoryFilter {
    All,
    Associations,
    Explorer,
    Start,
    ContextMenu,
    Startup,
    Environment,
    MouseKeyboard,
    VisualEffects,
    RegionFormats,
    AccessibilityKeys,
    UserFolders,
}

impl HistoryFilter {
    /// Whether an entry stored under `stored_module` (the English label
    /// written to history.jsonl) passes the filter.
    pub(super) fn matches(self, stored_module: &str) -> bool {
        match self {
            Self::All => true,
            Self::Associations => stored_module == "File associations",
            Self::Explorer => stored_module == "Explorer & Taskbar",
            Self::Start => stored_module == "Start & Privacy",
            Self::ContextMenu => stored_module == "Context menu",
            Self::Startup => stored_module == "Startup apps",
            Self::Environment => stored_module == "Environment variables",
            Self::MouseKeyboard => stored_module == "Mouse & keyboard",
            Self::VisualEffects => stored_module == "Visual effects",
            Self::RegionFormats => stored_module == "Region formats",
            Self::AccessibilityKeys => stored_module == "Accessibility keys",
            Self::UserFolders => stored_module == "User folders",
        }
    }
}

impl WinTuneApp {
    pub(super) fn reload_history(&mut self) {
        self.history = read_recent(&self.env.history_path, HISTORY_LIMIT).unwrap_or_default();
    }

    /// Logs a finished operation. A failure to write the log never hides the
    /// operation's own outcome: it gets its own error toast.
    pub(super) fn record_history(&mut self, module: &str, action: &str, report: &OperationReport) {
        let entry = HistoryEntry::from_report(module, action, report);
        if let Err(e) = append_entry(&self.env.history_path, &entry) {
            let text = self.tr.t_args("notice.history_not_saved", &[&e]);
            self.notify(kit::ToastKind::Error, text);
        }
        self.history.insert(0, entry);
        self.history.truncate(HISTORY_LIMIT);
    }

    /// The History page: the saved originals, then the operations list.
    pub(super) fn show_history_page(&mut self, ctx: &egui::Context) {
        let title = self.tr.t("nav.history");
        Self::page_panel(ctx, |ui| {
            kit::page_header(ui, &["WinTune", &title], &title, None, |_| {});
            egui::ScrollArea::vertical().show(ui, |ui| {
                self.show_originals(ui);
                self.show_operations(ui);
            });
        });
    }

    /// The "Operations" section: module filter and one expandable row per
    /// recorded operation, newest first.
    fn show_operations(&mut self, ui: &mut egui::Ui) {
        let p = kit::current_palette(ui.ctx());
        let tr = self.tr;
        let heading = tr.t("history.operations");
        let labels = [
            tr.t("history.filter.all"),
            tr.t("history.module.associations"),
            tr.t("history.module.explorer"),
            tr.t("history.module.start"),
            tr.t("history.module.context_menu"),
            tr.t("history.module.startup"),
            tr.t("history.module.environment"),
            tr.t("history.module.mouse_keyboard"),
            tr.t("history.module.visual_effects"),
            tr.t("history.module.region_formats"),
            tr.t("history.module.accessibility_keys"),
            tr.t("history.module.user_folders"),
        ];
        let options = [
            (HistoryFilter::All, labels[0].as_str()),
            (HistoryFilter::Associations, labels[1].as_str()),
            (HistoryFilter::Explorer, labels[2].as_str()),
            (HistoryFilter::Start, labels[3].as_str()),
            (HistoryFilter::ContextMenu, labels[4].as_str()),
            (HistoryFilter::Startup, labels[5].as_str()),
            (HistoryFilter::Environment, labels[6].as_str()),
            (HistoryFilter::MouseKeyboard, labels[7].as_str()),
            (HistoryFilter::VisualEffects, labels[8].as_str()),
            (HistoryFilter::RegionFormats, labels[9].as_str()),
            (HistoryFilter::AccessibilityKeys, labels[10].as_str()),
            (HistoryFilter::UserFolders, labels[11].as_str()),
        ];
        kit::section(ui, &heading, |ui| {
            if self.history.is_empty() {
                kit::empty_state(ui, kit::Icon::History, &tr.t("history.empty"), None);
                return;
            }
            let before = self.history_filter;
            // Twelve chips are wider than the window at its default size.
            egui::ScrollArea::horizontal()
                .id_salt("history_filter_chips")
                .show(ui, |ui| {
                    kit::segmented(ui, &mut self.history_filter, &options);
                });
            if self.history_filter != before {
                self.history_show_all = false;
            }
            ui.add_space(kit::space::S);
            let filter = self.history_filter;
            let matching = self
                .history
                .iter()
                .filter(|e| filter.matches(&e.module))
                .count();
            let limit = if self.history_show_all {
                usize::MAX
            } else {
                RECENT_SHOWN
            };
            let len = self.history.len();
            let mut shown = 0;
            for (i, entry) in self.history.iter().enumerate() {
                if !filter.matches(&entry.module) {
                    continue;
                }
                if shown == limit {
                    break;
                }
                shown += 1;
                let errors = if entry.is_success() {
                    0
                } else {
                    entry.errors.len()
                };
                let summary = messages::history_outcome(tr, entry.succeeded.len(), errors);
                let title = format!(
                    "{} \u{b7} {} \u{b7} {} \u{b7} {}",
                    entry.time,
                    messages::history_module(tr, &entry.module),
                    messages::history_action(tr, &entry.action),
                    summary
                );
                // Counted from the oldest entry, so recording a new one does
                // not move an opened row's id.
                let salt = format!(
                    "history_{}_{}_{}_{}",
                    len - i,
                    entry.time,
                    entry.module,
                    entry.action
                );
                kit::disclosure(ui, &salt, &title, false, |ui| {
                    if !entry.succeeded.is_empty() {
                        ui.label(tr.t_args("history.succeeded", &[&entry.succeeded.join(", ")]));
                    }
                    for e in &entry.errors {
                        ui.label(RichText::new(e).color(p.danger));
                    }
                    for w in &entry.warnings {
                        ui.label(RichText::new(w).color(p.warning));
                    }
                    if let Some(path) = &entry.reg_backup {
                        ui.label(RichText::new(path).color(p.text_secondary));
                        if ui.small_button(tr.t("history.copy_reg")).clicked() {
                            ui.ctx().copy_text(path.clone());
                        }
                    }
                });
            }
            if shown == 0 {
                ui.label(RichText::new(tr.t("history.no_match")).color(p.text_secondary));
            } else if matching > shown {
                let label = tr.t_args("history.show_all", &[&matching]);
                if ui.add(kit::secondary_button(&label)).clicked() {
                    self.history_show_all = true;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::super::ActiveTab;
    use super::*;
    use egui::RawInput;

    #[test]
    fn an_association_apply_is_logged_and_listed() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let mut app = fx.app_with_rules(&ctx, &[".foo"]);
        let rules = app.config.extensions.clone();

        app.start_apply(&ctx, rules);
        run_until_idle(&mut app, &ctx);

        assert_eq!(app.history.len(), 1);
        let e = &app.history[0];
        assert_eq!(
            (e.module.as_str(), e.action.as_str()),
            ("File associations", "Apply")
        );
        assert_eq!(e.succeeded, vec![".foo".to_string()]);
        assert!(e.reg_backup.is_some());
        let on_disk = read_recent(&fx.dir.join("history.jsonl"), 10).unwrap();
        assert_eq!(on_disk, app.history);
    }

    #[test]
    fn a_tweak_apply_is_logged_too() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let mut app = fx.app_with_rules(&ctx, &[".foo"]);
        app.refresh_tweak_statuses();
        app.tweak_desired.insert("show_extensions", true);

        app.start_apply_tweaks(&ctx);
        run_until_idle(&mut app, &ctx);

        assert_eq!(app.history[0].module, "Explorer & Taskbar");
        assert_eq!(
            app.history[0].succeeded,
            vec!["show_extensions".to_string()]
        );
    }

    #[test]
    fn history_is_reloaded_newest_first() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let mut app = fx.app_with_rules(&ctx, &[".foo"]);
        let report = OperationReport {
            succeeded: vec![".a".into()],
            ..Default::default()
        };
        app.record_history("File associations", "Apply", &report);
        app.record_history("File associations", "Rollback", &report);

        app.history.clear();
        app.reload_history();

        let actions: Vec<&str> = app.history.iter().map(|e| e.action.as_str()).collect();
        assert_eq!(actions, ["Rollback", "Apply"]);
    }

    #[test]
    fn the_page_renders_with_entries_and_empty() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let mut app = fx.app_with_rules(&ctx, &[".foo"]);
        let report = OperationReport {
            succeeded: vec![".a".into()],
            errors: vec![".b: failed".into()],
            ..Default::default()
        };
        app.record_history("File associations", "Apply", &report);

        app.active_tab = ActiveTab::History;
        let out = frame(&mut app, &ctx, RawInput::default());
        let texts = drawn_texts(&out);
        assert!(
            texts.iter().any(|t| t.ends_with(" · 1 ok, 1 error")),
            "{texts:?}"
        );

        app.history.clear();
        let out = frame(&mut app, &ctx, RawInput::default());
        assert!(drawn_texts(&out).contains(&"No operation recorded yet.".to_string()));
    }

    fn entry(module: &str, action: &str) -> HistoryEntry {
        let report = OperationReport {
            succeeded: vec!["a".into()],
            ..Default::default()
        };
        HistoryEntry::from_report(module, action, &report)
    }

    fn title_of(e: &HistoryEntry, module: &str) -> String {
        format!("{} · {} · Apply · 1 ok", e.time, module)
    }

    fn history_app(fx: &TempIcons, ctx: &egui::Context, entries: Vec<HistoryEntry>) -> WinTuneApp {
        let mut app = fx.app_with_rules(ctx, &[".foo"]);
        app.history = entries;
        app.active_tab = ActiveTab::History;
        app
    }

    #[test]
    fn the_filter_keeps_only_the_chosen_module() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let assoc = entry("File associations", "Apply");
        let tweak = entry("Explorer & Taskbar", "Apply");
        let mut app = history_app(&fx, &ctx, vec![assoc.clone(), tweak.clone()]);
        app.history_filter = HistoryFilter::Explorer;

        let texts = drawn_texts(&frame(&mut app, &ctx, RawInput::default()));
        assert!(
            texts.contains(&title_of(&tweak, "Explorer & Taskbar")),
            "{texts:?}"
        );
        assert!(
            !texts.contains(&title_of(&assoc, "File associations")),
            "{texts:?}"
        );
    }

    #[test]
    fn the_context_menu_chip_filters_operations() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let menu = entry("Context menu", "Apply");
        let assoc = entry("File associations", "Apply");
        let mut app = history_app(&fx, &ctx, vec![menu.clone(), assoc.clone()]);
        assert!(HistoryFilter::ContextMenu.matches("Context menu"));
        assert!(!HistoryFilter::ContextMenu.matches("Start & Privacy"));

        // The chip is drawn, right of the sidebar, and clicking it filters.
        let label = app.tr.t("history.module.context_menu");
        let out = settled(&mut app, &ctx);
        let at = text_centers(&out, &label)
            .into_iter()
            .rfind(|c| c.x > 220.0)
            .expect("context menu chip");
        click_at(&mut app, &ctx, at);
        let out = settled(&mut app, &ctx);
        assert_eq!(app.history_filter, HistoryFilter::ContextMenu);
        let texts = drawn_texts(&out);
        assert!(
            texts.contains(&title_of(&menu, "Context menu")),
            "{texts:?}"
        );
        assert!(
            !texts.contains(&title_of(&assoc, "File associations")),
            "{texts:?}"
        );
    }

    #[test]
    fn the_startup_filter_shows_only_startup_operations() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let startup = entry("Startup apps", "Apply");
        let menu = entry("Context menu", "Apply");
        let mut app = history_app(&fx, &ctx, vec![startup.clone(), menu.clone()]);
        assert!(HistoryFilter::Startup.matches("Startup apps"));
        assert!(!HistoryFilter::Startup.matches("Context menu"));

        let label = app.tr.t("history.module.startup");
        let out = settled(&mut app, &ctx);
        let at = text_centers(&out, &label)
            .into_iter()
            .rfind(|c| c.x > 220.0)
            .expect("startup chip");
        click_at(&mut app, &ctx, at);
        let out = settled(&mut app, &ctx);
        assert_eq!(app.history_filter, HistoryFilter::Startup);
        let texts = drawn_texts(&out);
        assert!(
            texts.contains(&title_of(&startup, "Startup apps")),
            "{texts:?}"
        );
        assert!(
            !texts.contains(&title_of(&menu, "Context menu")),
            "{texts:?}"
        );
    }

    #[test]
    fn the_environment_filter_shows_only_environment_operations() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let env = entry("Environment variables", "Apply");
        let startup = entry("Startup apps", "Apply");
        let mut app = history_app(&fx, &ctx, vec![env.clone(), startup.clone()]);
        assert!(HistoryFilter::Environment.matches("Environment variables"));
        assert!(!HistoryFilter::Environment.matches("Startup apps"));

        let label = app.tr.t("history.module.environment");
        let out = settled(&mut app, &ctx);
        let at = text_centers(&out, &label)
            .into_iter()
            .rfind(|c| c.x > 220.0)
            .expect("environment chip");
        click_at(&mut app, &ctx, at);
        let out = settled(&mut app, &ctx);
        assert_eq!(app.history_filter, HistoryFilter::Environment);
        let texts = drawn_texts(&out);
        assert!(
            texts.contains(&title_of(&env, "Environment variables")),
            "{texts:?}"
        );
        assert!(
            !texts.contains(&title_of(&startup, "Startup apps")),
            "{texts:?}"
        );
    }

    #[test]
    fn the_mouse_keyboard_filter_shows_only_its_operations() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let mk = entry("Mouse & keyboard", "Apply");
        let env = entry("Environment variables", "Apply");
        let mut app = history_app(&fx, &ctx, vec![mk.clone(), env.clone()]);
        assert!(HistoryFilter::MouseKeyboard.matches("Mouse & keyboard"));
        assert!(!HistoryFilter::MouseKeyboard.matches("Environment variables"));

        let label = app.tr.t("history.module.mouse_keyboard");
        // A window wide enough for the eight chips, the last of which is
        // otherwise reached by scrolling the chip row.
        fn wide(events: Vec<egui::Event>) -> RawInput {
            RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1600.0, 4000.0),
                )),
                events,
                ..Default::default()
            }
        }
        frame(&mut app, &ctx, wide(vec![]));
        let out = frame(&mut app, &ctx, wide(vec![]));
        let at = text_centers(&out, &label)
            .into_iter()
            .rfind(|c| c.x > 220.0)
            .expect("mouse & keyboard chip");
        click_at_with(&mut app, &ctx, wide, at);
        frame(&mut app, &ctx, wide(vec![]));
        let out = frame(&mut app, &ctx, wide(vec![]));
        assert_eq!(app.history_filter, HistoryFilter::MouseKeyboard);
        let texts = drawn_texts(&out);
        assert!(
            texts.contains(&title_of(&mk, "Mouse & keyboard")),
            "{texts:?}"
        );
        assert!(
            !texts.contains(&title_of(&env, "Environment variables")),
            "{texts:?}"
        );
    }

    #[test]
    fn the_visual_effects_filter_shows_only_its_operations() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let ve = entry("Visual effects", "Apply");
        let mk = entry("Mouse & keyboard", "Apply");
        let mut app = history_app(&fx, &ctx, vec![ve.clone(), mk.clone()]);
        assert!(HistoryFilter::VisualEffects.matches("Visual effects"));
        assert!(!HistoryFilter::VisualEffects.matches("Mouse & keyboard"));

        let label = app.tr.t("history.module.visual_effects");
        // A window wide enough for the nine chips, the last of which is
        // otherwise reached by scrolling the chip row.
        fn wide(events: Vec<egui::Event>) -> RawInput {
            RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1800.0, 4000.0),
                )),
                events,
                ..Default::default()
            }
        }
        frame(&mut app, &ctx, wide(vec![]));
        let out = frame(&mut app, &ctx, wide(vec![]));
        let at = text_centers(&out, &label)
            .into_iter()
            .rfind(|c| c.x > 220.0)
            .expect("visual effects chip");
        click_at_with(&mut app, &ctx, wide, at);
        frame(&mut app, &ctx, wide(vec![]));
        let out = frame(&mut app, &ctx, wide(vec![]));
        assert_eq!(app.history_filter, HistoryFilter::VisualEffects);
        let texts = drawn_texts(&out);
        assert!(
            texts.contains(&title_of(&ve, "Visual effects")),
            "{texts:?}"
        );
        assert!(
            !texts.contains(&title_of(&mk, "Mouse & keyboard")),
            "{texts:?}"
        );
    }

    #[test]
    fn the_region_formats_filter_shows_only_its_operations() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let rf = entry("Region formats", "Apply");
        let ve = entry("Visual effects", "Apply");
        let mut app = history_app(&fx, &ctx, vec![rf.clone(), ve.clone()]);
        assert!(HistoryFilter::RegionFormats.matches("Region formats"));
        assert!(!HistoryFilter::RegionFormats.matches("Visual effects"));
        assert!(!HistoryFilter::VisualEffects.matches("Region formats"));

        let label = app.tr.t("history.module.region_formats");
        // A window wide enough for the eleven chips, so the Region formats
        // chip is not hidden behind the chip row's scroll.
        fn wide(events: Vec<egui::Event>) -> RawInput {
            RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(2000.0, 4000.0),
                )),
                events,
                ..Default::default()
            }
        }
        frame(&mut app, &ctx, wide(vec![]));
        let out = frame(&mut app, &ctx, wide(vec![]));
        let at = text_centers(&out, &label)
            .into_iter()
            .rfind(|c| c.x > 220.0)
            .expect("region formats chip");
        click_at_with(&mut app, &ctx, wide, at);
        frame(&mut app, &ctx, wide(vec![]));
        let out = frame(&mut app, &ctx, wide(vec![]));
        assert_eq!(app.history_filter, HistoryFilter::RegionFormats);
        let texts = drawn_texts(&out);
        assert!(
            texts.contains(&title_of(&rf, "Region formats")),
            "{texts:?}"
        );
        assert!(
            !texts.contains(&title_of(&ve, "Visual effects")),
            "{texts:?}"
        );
    }

    #[test]
    fn the_accessibility_keys_filter_shows_only_its_operations() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let ak = entry("Accessibility keys", "Apply");
        let rf = entry("Region formats", "Apply");
        let mut app = history_app(&fx, &ctx, vec![ak.clone(), rf.clone()]);
        assert!(HistoryFilter::AccessibilityKeys.matches("Accessibility keys"));
        assert!(!HistoryFilter::AccessibilityKeys.matches("Region formats"));
        assert!(!HistoryFilter::RegionFormats.matches("Accessibility keys"));

        let label = app.tr.t("history.module.accessibility_keys");
        // A window wide enough for the eleven chips.
        fn wide(events: Vec<egui::Event>) -> RawInput {
            RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(2400.0, 4000.0),
                )),
                events,
                ..Default::default()
            }
        }
        frame(&mut app, &ctx, wide(vec![]));
        let out = frame(&mut app, &ctx, wide(vec![]));
        let at = text_centers(&out, &label)
            .into_iter()
            .rfind(|c| c.x > 220.0)
            .expect("accessibility keys chip");
        click_at_with(&mut app, &ctx, wide, at);
        frame(&mut app, &ctx, wide(vec![]));
        let out = frame(&mut app, &ctx, wide(vec![]));
        assert_eq!(app.history_filter, HistoryFilter::AccessibilityKeys);
        let texts = drawn_texts(&out);
        assert!(
            texts.contains(&title_of(&ak, "Accessibility keys")),
            "{texts:?}"
        );
        assert!(
            !texts.contains(&title_of(&rf, "Region formats")),
            "{texts:?}"
        );
    }

    #[test]
    fn the_user_folders_filter_shows_only_its_operations() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let uf = entry("User folders", "Apply");
        let ak = entry("Accessibility keys", "Apply");
        let mut app = history_app(&fx, &ctx, vec![uf.clone(), ak.clone()]);
        assert!(HistoryFilter::UserFolders.matches("User folders"));
        assert!(!HistoryFilter::UserFolders.matches("Accessibility keys"));
        assert!(!HistoryFilter::AccessibilityKeys.matches("User folders"));

        let label = app.tr.t("history.module.user_folders");
        // A window wide enough for the twelve chips.
        fn wide(events: Vec<egui::Event>) -> RawInput {
            RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(2600.0, 4000.0),
                )),
                events,
                ..Default::default()
            }
        }
        frame(&mut app, &ctx, wide(vec![]));
        let out = frame(&mut app, &ctx, wide(vec![]));
        let chips: Vec<egui::Pos2> = text_centers(&out, &label)
            .into_iter()
            .filter(|c| c.x > 220.0)
            .collect();
        // Right after the Accessibility keys chip, on its line.
        let ak_chip = text_centers(&out, &app.tr.t("history.module.accessibility_keys"))
            .into_iter()
            .rfind(|c| c.x > 220.0)
            .expect("accessibility keys chip");
        let at = chips
            .into_iter()
            .find(|c| c.x > ak_chip.x && (c.y - ak_chip.y).abs() < 4.0)
            .expect("user folders chip after the accessibility keys chip");
        click_at_with(&mut app, &ctx, wide, at);
        frame(&mut app, &ctx, wide(vec![]));
        let out = frame(&mut app, &ctx, wide(vec![]));
        assert_eq!(app.history_filter, HistoryFilter::UserFolders);
        let texts = drawn_texts(&out);
        assert!(texts.contains(&title_of(&uf, "User folders")), "{texts:?}");
        assert!(
            !texts.contains(&title_of(&ak, "Accessibility keys")),
            "{texts:?}"
        );
    }

    #[test]
    fn an_unknown_module_is_shown_as_stored_under_all() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let legacy = entry("Legacy thing", "Apply");
        let mut app = history_app(&fx, &ctx, vec![legacy.clone()]);

        let texts = drawn_texts(&frame(&mut app, &ctx, RawInput::default()));
        assert!(
            texts.contains(&title_of(&legacy, "Legacy thing")),
            "{texts:?}"
        );

        app.history_filter = HistoryFilter::Associations;
        let texts = drawn_texts(&frame(&mut app, &ctx, RawInput::default()));
        assert!(
            !texts.contains(&title_of(&legacy, "Legacy thing")),
            "{texts:?}"
        );
        assert!(
            texts.contains(&"No operation for this module.".to_string()),
            "{texts:?}"
        );
    }

    #[test]
    fn opening_an_entry_shows_its_errors_and_reg_path() {
        use egui::{Event, Modifiers, PointerButton};
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let mut e = entry("File associations", "Apply");
        e.errors = vec![".b: failed".into()];
        e.reg_backup = Some("C:\\backups\\x.reg".into());
        let title = format!("{} · File associations · Apply · 1 ok, 1 error", e.time);
        let mut app = history_app(&fx, &ctx, vec![e]);

        frame(&mut app, &ctx, RawInput::default());
        let out = frame(&mut app, &ctx, RawInput::default());
        assert!(!drawn_texts(&out).contains(&".b: failed".to_string()));
        let at = text_center(&out, &title).unwrap_or_else(|| panic!("{title:?} not drawn"));
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::default(),
        };
        for events in [
            vec![Event::PointerMoved(at)],
            vec![button(true)],
            vec![button(false)],
        ] {
            frame(
                &mut app,
                &ctx,
                RawInput {
                    events,
                    ..Default::default()
                },
            );
        }
        let texts = drawn_texts(&frame(&mut app, &ctx, RawInput::default()));
        assert!(texts.contains(&".b: failed".to_string()), "{texts:?}");
        assert!(
            texts.contains(&"C:\\backups\\x.reg".to_string()),
            "{texts:?}"
        );
        assert!(texts.contains(&"Done: a".to_string()), "{texts:?}");
    }

    fn settled(app: &mut WinTuneApp, ctx: &egui::Context) -> egui::FullOutput {
        frame(app, ctx, tall_input(vec![]));
        frame(app, ctx, tall_input(vec![]))
    }

    fn operation_titles(out: &egui::FullOutput) -> usize {
        drawn_texts(out)
            .iter()
            .filter(|t| t.ends_with(" · Apply · 1 ok"))
            .count()
    }

    #[test]
    fn saved_originals_are_drawn_above_operations() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let mut app = history_app(&fx, &ctx, vec![entry("File associations", "Apply")]);

        let out = settled(&mut app, &ctx);
        let originals = text_center(&out, &app.tr.t("originals.title")).expect("originals");
        let operations = text_center(&out, &app.tr.t("history.operations")).expect("operations");
        assert!(originals.y < operations.y, "{originals:?} {operations:?}");
    }

    #[test]
    fn only_the_20_most_recent_entries_show_until_show_all() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let entries = (0..25)
            .map(|_| entry("File associations", "Apply"))
            .collect();
        let mut app = history_app(&fx, &ctx, entries);

        let out = settled(&mut app, &ctx);
        assert_eq!(operation_titles(&out), 20);
        let label = app.tr.t_args("history.show_all", &[&25]);
        let at = text_center(&out, &label).unwrap_or_else(|| panic!("{label:?} not drawn"));
        click_at(&mut app, &ctx, at);

        let out = settled(&mut app, &ctx);
        assert_eq!(operation_titles(&out), 25);
        assert!(text_center(&out, &label).is_none(), "button stays");

        // Changing the filter (a click on its chip, right of the sidebar)
        // folds the list back to 20.
        fn chip(shape: &egui::epaint::Shape, found: &mut Vec<egui::Pos2>) {
            match shape {
                egui::epaint::Shape::Text(t) if t.galley.text() == "File associations" => {
                    found.push(t.pos + t.galley.rect.center().to_vec2());
                }
                egui::epaint::Shape::Vec(shapes) => shapes.iter().for_each(|s| chip(s, found)),
                _ => {}
            }
        }
        let mut found = Vec::new();
        out.shapes.iter().for_each(|c| chip(&c.shape, &mut found));
        let at = *found.iter().find(|c| c.x > 220.0).expect("filter chip");
        click_at(&mut app, &ctx, at);
        let out = settled(&mut app, &ctx);
        assert_eq!(app.history_filter, HistoryFilter::Associations);
        assert!(!app.history_show_all);
        assert_eq!(operation_titles(&out), 20);
    }

    #[test]
    fn an_opened_entry_stays_open_when_a_new_one_is_recorded() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let mut e = entry("File associations", "Apply");
        e.errors = vec![".b: failed".into()];
        let title = format!("{} · File associations · Apply · 1 ok, 1 error", e.time);
        let mut app = history_app(&fx, &ctx, vec![e]);

        let out = settled(&mut app, &ctx);
        let at = text_center(&out, &title).expect("title");
        click_at(&mut app, &ctx, at);
        let texts = drawn_texts(&settled(&mut app, &ctx));
        assert!(texts.contains(&".b: failed".to_string()), "{texts:?}");

        let report = OperationReport {
            succeeded: vec!["x".into()],
            ..Default::default()
        };
        app.record_history("Explorer & Taskbar", "Apply", &report);
        let texts = drawn_texts(&settled(&mut app, &ctx));
        assert!(texts.contains(&".b: failed".to_string()), "{texts:?}");
    }

    #[test]
    fn an_entry_with_no_success_has_no_done_line() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let report = OperationReport {
            errors: vec![".b: failed".into()],
            ..Default::default()
        };
        let e = HistoryEntry::from_report("File associations", "Apply", &report);
        let title = format!("{} · File associations · Apply · 0 ok, 1 error", e.time);
        let mut app = history_app(&fx, &ctx, vec![e]);

        let out = settled(&mut app, &ctx);
        let at = text_center(&out, &title).unwrap_or_else(|| panic!("{title:?} not drawn"));
        click_at(&mut app, &ctx, at);
        let texts = drawn_texts(&settled(&mut app, &ctx));
        assert!(texts.contains(&".b: failed".to_string()), "{texts:?}");
        assert!(!texts.iter().any(|t| t.starts_with("Done:")), "{texts:?}");
    }
}

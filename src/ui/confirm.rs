//! Confirmation dialog for destructive actions (removing a rule, rolling back
//! extensions). The request is stored on the app; nothing happens until the
//! user accepts it in the dialog.

use super::{kit, WinTuneApp};
use crate::backups::Snapshot;
use crate::context_menu::fileinfo::decode_utf16le;
use crate::environment::{
    is_path_name, removed_entries, split_entries, EnvScan, PathBasis, REG_EXPAND_SZ_KIND,
    REG_SZ_KIND,
};
use crate::i18n::{messages, Tr};
use eframe::egui;

/// Entry names listed in the restore question before it gives a count.
const MAX_NAMED: usize = 3;

/// The distinct `names` joined by commas, or a count (`many_key`, "{0}
/// apps") past `MAX_NAMED`.
fn named_list(tr: Tr, names: impl Iterator<Item = String>, many_key: &str) -> String {
    let mut distinct: Vec<String> = Vec::new();
    for name in names {
        if !distinct.contains(&name) {
            distinct.push(name);
        }
    }
    if distinct.len() > MAX_NAMED {
        tr.t_args(many_key, &[&distinct.len()])
    } else {
        distinct.join(", ")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum ConfirmAction {
    /// `index` is a hint: the rule is found again by `extension` in case the
    /// list changed while the dialog was open.
    RemoveRule {
        index: usize,
        extension: String,
    },
    Rollback(Vec<String>),
    /// Tweak ids whose original state must be put back.
    RestoreTweaks(Vec<String>),
    /// Context menu registry keys (`entry_key` paths) whose original must be
    /// put back.
    RestoreMenuKeys(Vec<String>),
    /// Takes a context menu entry out of the list; its registry keys go at
    /// the next Apply.
    RemoveMenuEntry {
        id: String,
    },
    /// Applies the context menu list and pending changes, once the side
    /// effects of the hides were read.
    ApplyMenu,
    /// Startup switch slot ids whose original must be put back.
    RestoreStartup(Vec<String>),
    /// Writes the pending environment changes, once the user saw what they
    /// do beyond the plain edit. Carries the `Path` the question was computed
    /// from, so a `Path` changed before the answer is refused, not written.
    ApplyEnvironment(PathBasis),
    /// Variable slot ids (a rename's partners included) whose original must
    /// be put back.
    RestoreEnvironment(Vec<String>),
    /// Writes the pending mouse and keyboard choices, once the user read
    /// that the buttons swap.
    ApplyMouseKeyboard,
    /// Mouse and keyboard settings (`SettingId::key` strings) whose original
    /// must be put back.
    RestoreMouseKeyboard(Vec<String>),
    /// Visual effects (`EffectId::key` strings) whose original must be put
    /// back; the master brings its companions.
    RestoreVisualEffects(Vec<String>),
    /// Region formats (`RegionId::key` strings) whose original must be put
    /// back.
    RestoreRegionFormats(Vec<String>),
    /// Writes the pending accessibility keys, once the user read what
    /// turning Filter Keys on does to the keyboard.
    ApplyAccessibilityKeysFilterOn,
    /// Accessibility keys (`AkId::key` strings) whose original must be put
    /// back.
    RestoreAccessibilityKeys(Vec<String>),
    /// Writes the pending user folders, once the user read each folder as
    /// old → new (spec 5.6).
    ApplyUserFolders,
    /// User folders (`UfId::key` strings) whose original must be put back.
    RestoreUserFolders(Vec<String>),
}

#[derive(Debug, Clone)]
pub(super) struct Confirm {
    pub title: String,
    pub message: String,
    pub confirm_label: String,
    pub action: ConfirmAction,
}

impl WinTuneApp {
    pub(super) fn request_remove_rule(&mut self, index: usize) {
        let Some(rule) = self.config.extensions.get(index) else {
            return;
        };
        let extension = rule.extension.clone();
        let tr = self.tr;
        self.pending_confirm = Some(Confirm {
            title: tr.t("confirm.remove_rule.title"),
            message: format!(
                "{}\n\n{}",
                tr.t_args("confirm.remove_rule.body", &[&extension]),
                tr.t("confirm.remove_rule.note")
            ),
            confirm_label: tr.t("confirm.remove"),
            action: ConfirmAction::RemoveRule { index, extension },
        });
    }

    /// Asks before restoring the original of one rule (the associations
    /// page's "Restore original").
    pub(super) fn request_restore_rule(&mut self, extension: &str) {
        self.confirm_rollback(vec![extension.to_string()]);
    }

    /// Asks before restoring every saved association original (History's
    /// "Restore all" of the associations group).
    pub(super) fn request_restore_all_rules(&mut self) {
        if self.backup_store.backups.is_empty() {
            return;
        }
        let mut extensions: Vec<String> = self.backup_store.backups.keys().cloned().collect();
        extensions.sort();
        self.confirm_rollback(extensions);
    }

    /// Asks before taking a context menu entry out of the list.
    pub(super) fn request_remove_menu_entry(&mut self, id: &str) {
        let Some(entry) = self.menu_entries().iter().find(|e| e.id == id) else {
            return;
        };
        let name = entry.label.trim();
        let name = if name.is_empty() { id } else { name };
        let tr = self.tr;
        self.pending_confirm = Some(Confirm {
            title: tr.t("menu.remove_title"),
            message: tr.t_args("menu.remove_message", &[&name]),
            confirm_label: tr.t("menu.remove"),
            action: ConfirmAction::RemoveMenuEntry { id: id.to_string() },
        });
    }

    /// Asks before putting context menu keys back to what was there before
    /// WinTune changed them (History's "Restore original").
    pub(super) fn request_restore_menu_keys(&mut self, keys: Vec<String>) {
        if keys.is_empty() {
            return;
        }
        let tr = self.tr;
        let named = named_list(
            tr,
            keys.iter().map(|k| self.menu_key_title(k)),
            "menu.restore_many",
        );
        self.pending_confirm = Some(Confirm {
            title: tr.t("menu.restore_title"),
            message: tr.t_args("menu.restore_message", &[&named]),
            confirm_label: tr.t("confirm.restore"),
            action: ConfirmAction::RestoreMenuKeys(keys),
        });
    }

    /// Asks before putting startup switches (slot ids) back to what they
    /// were before WinTune changed them.
    pub(super) fn request_restore_startup(&mut self, ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        let tr = self.tr;
        let named = named_list(
            tr,
            ids.iter().map(|id| self.startup_slot_name(id)),
            "startup.restore_many",
        );
        self.pending_confirm = Some(Confirm {
            title: tr.t("startup.restore_title"),
            message: tr.t_args("startup.restore_message", &[&named]),
            confirm_label: tr.t("confirm.restore"),
            action: ConfirmAction::RestoreStartup(ids),
        });
    }

    /// Asks before an environment Apply, with one paragraph per warning.
    pub(super) fn request_apply_environment(&mut self, lines: &[String], path_basis: PathBasis) {
        let tr = self.tr;
        self.pending_confirm = Some(Confirm {
            title: tr.t("env.apply_title"),
            message: tr.t_args("env.apply_message", &[&lines.join("\n\n")]),
            confirm_label: tr.t("tweaks.apply"),
            action: ConfirmAction::ApplyEnvironment(path_basis),
        });
    }

    /// Asks before putting variables (slot ids) back to what they were before
    /// WinTune changed them. The partners of a rename come with them; a
    /// restored `Path` names the folders that go and come back.
    pub(super) fn request_restore_environment(&mut self, ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        let tr = self.tr;
        let user = self.env.user_label.clone();
        let all = self.env_store.with_partners(&user, &ids);
        let named = named_list(
            tr,
            all.iter().map(|id| self.env_slot_name(id)),
            "env.restore_many",
        );
        let message_key = if all.len() == 1 {
            "env.restore_message_one"
        } else {
            "env.restore_message"
        };
        let mut paragraphs = vec![tr.t_args(message_key, &[&named])];
        if let Some(path_id) = all.iter().find(|id| is_path_name(&self.env_slot_name(id))) {
            paragraphs.extend(self.restore_path_diff(&user, path_id));
        }
        self.pending_confirm = Some(Confirm {
            title: tr.t("env.restore_title"),
            message: paragraphs.join("\n\n"),
            confirm_label: tr.t("confirm.restore"),
            action: ConfirmAction::RestoreEnvironment(all),
        });
    }

    /// The `Path` folders a restore removes and puts back, as paragraphs.
    fn restore_path_diff(&self, user: &str, path_id: &str) -> Vec<String> {
        let tr = self.tr;
        let original = self
            .env_store
            .snapshots
            .find_id(user, path_id)
            .and_then(|id| self.env_store.snapshots.backups_of(user)?.get(id))
            .and_then(|backup| match &backup.snapshot {
                Snapshot::Value(v)
                    if v.exists && matches!(v.kind, REG_SZ_KIND | REG_EXPAND_SZ_KIND) =>
                {
                    Some(split_entries(&decode_utf16le(&v.data)))
                }
                _ => None,
            })
            .unwrap_or_default();
        let current = self
            .env_scan
            .as_ref()
            .map(EnvScan::user_path_entries)
            .unwrap_or_default();
        let mut paragraphs = Vec::new();
        for (key, entries) in [
            (
                "env.confirm.path_removed",
                removed_entries(&current, &original),
            ),
            (
                "env.confirm.path_added",
                removed_entries(&original, &current),
            ),
        ] {
            if !entries.is_empty() {
                paragraphs.push(tr.t_args(key, &[&entries.join("\n")]));
            }
        }
        paragraphs
    }

    /// Asks before a mouse and keyboard Apply that swaps the buttons.
    pub(super) fn request_apply_mouse_keyboard(&mut self) {
        let tr = self.tr;
        self.pending_confirm = Some(Confirm {
            title: tr.t("mk.apply_title"),
            message: tr.t("mk.swap_warning"),
            confirm_label: tr.t("tweaks.apply"),
            action: ConfirmAction::ApplyMouseKeyboard,
        });
    }

    /// Asks before putting mouse and keyboard settings back to what they were
    /// before WinTune changed them, warning when the buttons swap back.
    pub(super) fn request_restore_mouse_keyboard(&mut self, ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        let tr = self.tr;
        let named = named_list(
            tr,
            ids.iter().map(|key| self.mk_slot_name(key)),
            "mk.restore_many",
        );
        let distinct: std::collections::BTreeSet<&String> = ids.iter().collect();
        let message_key = if distinct.len() == 1 {
            "mk.restore_message_one"
        } else {
            "mk.restore_message"
        };
        let mut message = tr.t_args(message_key, &[&named]);
        if ids
            .iter()
            .any(|key| key == crate::mouse_keyboard::SettingId::SwapButtons.key())
        {
            message.push_str("\n\n");
            message.push_str(&tr.t("mk.swap_warning"));
        }
        self.pending_confirm = Some(Confirm {
            title: tr.t("mk.restore_title"),
            message,
            confirm_label: tr.t("confirm.restore"),
            action: ConfirmAction::RestoreMouseKeyboard(ids),
        });
    }

    /// Asks before putting visual effects back to what they were before
    /// WinTune changed them. Restoring the master names the companions it
    /// restores with it (spec 5.3).
    pub(super) fn request_restore_visual_effects(&mut self, ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        let tr = self.tr;
        let named = named_list(
            tr,
            ids.iter().map(|key| self.ve_slot_name(key)),
            "ve.restore_many",
        );
        let distinct: std::collections::BTreeSet<&String> = ids.iter().collect();
        let message_key = if distinct.len() == 1 {
            "ve.restore_message_one"
        } else {
            "ve.restore_message"
        };
        let mut message = tr.t_args(message_key, &[&named]);
        let master = crate::visual_effects::EffectId::UiEffects.key();
        if ids.iter().any(|key| key == master) {
            let mut companions: Vec<String> = self
                .ve_store
                .companions_of(&self.env.user_label, master)
                .into_iter()
                .filter(|key| !ids.contains(key))
                .collect();
            companions.sort_by_key(|key| crate::visual_effects::EffectId::from_key(key));
            if !companions.is_empty() {
                let titles: Vec<String> = companions
                    .iter()
                    .map(|key| self.ve_slot_name(key))
                    .collect();
                message.push_str("\n\n");
                message.push_str(&messages::ve_companions(tr, titles.len(), &titles));
            }
        }
        self.pending_confirm = Some(Confirm {
            title: tr.t("ve.restore_title"),
            message,
            confirm_label: tr.t("confirm.restore"),
            action: ConfirmAction::RestoreVisualEffects(ids),
        });
    }

    /// Asks before putting region formats back to what they were before
    /// WinTune changed them. When the last scan read the locale, each saved
    /// locale that differs from it adds a line naming both (spec 5.8).
    pub(super) fn request_restore_region_formats(&mut self, ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        let tr = self.tr;
        let named = named_list(
            tr,
            ids.iter().map(|key| self.rf_slot_name(key)),
            "rf.restore_many",
        );
        let distinct: std::collections::BTreeSet<&String> = ids.iter().collect();
        let message_key = if distinct.len() == 1 {
            "rf.restore_message_one"
        } else {
            "rf.restore_message"
        };
        let mut message = tr.t_args(message_key, &[&named]);
        if let Some(now) = self.rf_scan.as_ref().and_then(|s| s.locale_name()) {
            let user = &self.env.user_label;
            let saved_under: std::collections::BTreeSet<&str> = distinct
                .iter()
                .filter_map(|key| self.rf_store.original(user, key))
                .map(|original| original.locale.as_str())
                .filter(|&locale| locale != now)
                .collect();
            for locale in saved_under {
                message.push_str("\n\n");
                message.push_str(&tr.t_args("rf.confirm.other_locale", &[&locale, &now]));
            }
        }
        self.pending_confirm = Some(Confirm {
            title: tr.t("rf.restore_title"),
            message,
            confirm_label: tr.t("confirm.restore"),
            action: ConfirmAction::RestoreRegionFormats(ids),
        });
    }

    /// Asks before an Apply that turns Filter Keys on (spec 5.7): it can
    /// make the keyboard look dead, so the question says how long a key
    /// must be held and how to turn it off again.
    pub(super) fn request_apply_ak_filter_on(&mut self) {
        let tr = self.tr;
        self.pending_confirm = Some(Confirm {
            title: tr.t("ak.confirm.filter_on.title"),
            message: self.ak_filter_warning(),
            confirm_label: tr.t("ak.confirm.filter_on.button"),
            action: ConfirmAction::ApplyAccessibilityKeysFilterOn,
        });
    }

    /// Asks before putting accessibility keys back to what they were before
    /// WinTune changed them. A restore that turns Filter Keys back on adds
    /// the Filter Keys warning (spec 5.9).
    pub(super) fn request_restore_accessibility_keys(&mut self, ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        let tr = self.tr;
        let named = named_list(
            tr,
            ids.iter().map(|key| self.ak_slot_name(key)),
            "ak.restore_many",
        );
        let distinct: std::collections::BTreeSet<&String> = ids.iter().collect();
        let message_key = if distinct.len() == 1 {
            "ak.restore_message_one"
        } else {
            "ak.restore_message"
        };
        let mut message = tr.t_args(message_key, &[&named]);
        let filter = crate::accessibility_keys::AkId::FilterKeys;
        let on = crate::accessibility_keys::AkValue::Flag(true);
        if ids.iter().any(|key| key == filter.key())
            && self.ak_original(filter) == Some(on)
            && self.ak_live(filter) != Some(on)
        {
            // The shortcut Windows will have after this restore: its original
            // when the job restores it, else the live value. A pending value
            // is never written by a restore, so it does not count.
            let shortcut_id = crate::accessibility_keys::AkId::FilterShortcut;
            let shortcut = ids
                .iter()
                .any(|key| key == shortcut_id.key())
                .then(|| self.ak_original(shortcut_id))
                .flatten()
                .or_else(|| self.ak_live(shortcut_id));
            message.push_str("\n\n");
            message.push_str(&self.ak_filter_warning_for(shortcut));
        }
        self.pending_confirm = Some(Confirm {
            title: tr.t("ak.restore_title"),
            message,
            confirm_label: tr.t("confirm.restore"),
            action: ConfirmAction::RestoreAccessibilityKeys(ids),
        });
    }

    /// Asks before an Apply whose hides do more than remove a menu item:
    /// one line per side effect.
    pub(super) fn request_apply_menu(&mut self, warnings: &[String]) {
        let tr = self.tr;
        self.pending_confirm = Some(Confirm {
            title: tr.t("menu.apply_title"),
            message: tr.t_args("menu.apply_message", &[&warnings.join("\n")]),
            confirm_label: tr.t("menu.apply"),
            action: ConfirmAction::ApplyMenu,
        });
    }

    fn confirm_rollback(&mut self, extensions: Vec<String>) {
        let tr = self.tr;
        self.pending_confirm = Some(Confirm {
            title: tr.t("confirm.rollback.title"),
            message: format!(
                "{}\n\n{}\n\n{}",
                tr.plural(
                    extensions.len(),
                    tr.t_args("confirm.rollback.body_one", &[&extensions.len()]),
                    tr.t_args("confirm.rollback.body", &[&extensions.len()]),
                ),
                extensions.join(", "),
                tr.t("confirm.rollback.note")
            ),
            confirm_label: tr.t("confirm.restore"),
            action: ConfirmAction::Rollback(extensions),
        });
    }

    pub(super) fn resolve_confirm(&mut self, ctx: &egui::Context, accepted: bool) {
        let Some(confirm) = self.pending_confirm.take() else {
            return;
        };
        if !accepted {
            let text = self.tr.t("notice.cancelled");
            self.notify(kit::ToastKind::Info, text);
            return;
        }
        match confirm.action {
            ConfirmAction::RemoveRule { index, extension } => self.remove_rule(index, &extension),
            ConfirmAction::Rollback(extensions) => self.start_rollback(ctx, extensions),
            ConfirmAction::RestoreTweaks(ids) => self.start_restore_tweaks(ctx, ids),
            ConfirmAction::RestoreMenuKeys(keys) => self.start_menu_restore(ctx, keys),
            ConfirmAction::RemoveMenuEntry { id } => self.remove_menu_entry(&id),
            ConfirmAction::ApplyMenu => self.run_menu_apply(ctx),
            ConfirmAction::RestoreStartup(ids) => self.start_startup_restore(ctx, ids),
            ConfirmAction::ApplyEnvironment(basis) => self.run_env_apply(ctx, basis),
            ConfirmAction::RestoreEnvironment(ids) => self.start_env_restore(ctx, ids),
            ConfirmAction::ApplyMouseKeyboard => self.run_mk_apply(ctx),
            ConfirmAction::RestoreMouseKeyboard(ids) => self.start_mk_restore(ctx, ids),
            ConfirmAction::RestoreVisualEffects(ids) => self.start_ve_restore(ctx, ids),
            ConfirmAction::RestoreRegionFormats(ids) => self.start_rf_restore(ctx, ids),
            ConfirmAction::ApplyAccessibilityKeysFilterOn => self.run_ak_apply(ctx),
            ConfirmAction::RestoreAccessibilityKeys(ids) => self.start_ak_restore(ctx, ids),
            ConfirmAction::ApplyUserFolders => self.run_uf_apply(ctx),
            ConfirmAction::RestoreUserFolders(ids) => self.start_uf_restore(ctx, ids),
        }
    }

    /// Takes the entry out of the list. Its keys stay in the registry until
    /// the next Apply (they show as pending), and the original stays in History.
    fn remove_menu_entry(&mut self, id: &str) {
        if !self.menu_entries().iter().any(|e| e.id == id) {
            return;
        }
        self.menu_entries_mut().retain(|e| e.id != id);
        if self.selected_menu_entry.as_deref() == Some(id) {
            self.selected_menu_entry = None;
        }
        self.refresh_menu_statuses_if_idle();
    }

    fn remove_rule(&mut self, hint: usize, extension: &str) {
        let rules = &self.config.extensions;
        let index = if rules.get(hint).is_some_and(|r| r.extension == extension) {
            Some(hint)
        } else {
            rules.iter().position(|r| r.extension == extension)
        };
        let Some(index) = index else {
            let text = self.tr.t_args("notice.rule_gone", &[&extension]);
            self.notify(kit::ToastKind::Info, text);
            return;
        };
        self.config.extensions.remove(index);
        if self.selected_ext_index >= self.config.extensions.len() {
            self.selected_ext_index = self.config.extensions.len().saturating_sub(1);
        }
        let text = self.tr.t_args("notice.rule_removed", &[&extension]);
        self.notify(kit::ToastKind::Success, text);
    }

    /// Modal kit dialog. Focus starts on Cancel, so Enter cancels; Escape
    /// cancels too. Nothing runs until the user presses the confirm button.
    pub(super) fn show_confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(confirm) = &self.pending_confirm else {
            return;
        };
        let (title, message, confirm_label) = (
            confirm.title.clone(),
            confirm.message.clone(),
            confirm.confirm_label.clone(),
        );
        let cancel_label = self.tr.t("dialog.cancel");

        let mut decision: Option<bool> = None;
        kit::dialog(ctx, "confirm", &title, 440.0, |ui| {
            ui.label(message);
            ui.add_space(kit::space::L);
            decision = kit::dialog_buttons(ui, "confirm", &confirm_label, &cancel_label);
        });

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            decision = Some(false);
        }
        if let Some(accepted) = decision {
            self.resolve_confirm(ctx, accepted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::environment_state::VarKey;
    use super::super::test_support::*;
    use super::*;
    use crate::environment::{EnvWarning, VarEdit};
    use crate::i18n::messages;
    use crate::mouse_keyboard::SettingId::{PointerSpeed, SwapButtons};
    use crate::mouse_keyboard::SettingValue::{Flag, Number};
    use crate::mouse_keyboard::Wanted;
    use egui::RawInput;

    fn exts(app: &WinTuneApp) -> Vec<String> {
        app.config
            .extensions
            .iter()
            .map(|r| r.extension.clone())
            .collect()
    }

    #[test]
    fn removing_a_rule_waits_for_confirmation() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let mut app = fx.app_with_rules(&ctx, &[".a", ".b"]);

        app.request_remove_rule(1);

        assert!(app.pending_confirm.is_some());
        assert_eq!(exts(&app), [".a", ".b"]);
    }

    #[test]
    fn cancelling_keeps_the_rule() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let mut app = fx.app_with_rules(&ctx, &[".a", ".b"]);
        app.request_remove_rule(1);

        app.resolve_confirm(&ctx, false);

        assert!(app.pending_confirm.is_none());
        assert_eq!(exts(&app), [".a", ".b"]);
    }

    #[test]
    fn accepting_removes_exactly_that_rule() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let mut app = fx.app_with_rules(&ctx, &[".a", ".b", ".c"]);
        app.request_remove_rule(1);

        app.resolve_confirm(&ctx, true);

        assert!(app.pending_confirm.is_none());
        assert_eq!(exts(&app), [".a", ".c"]);
    }

    #[test]
    fn accepting_after_the_list_changed_removes_the_requested_extension() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let mut app = fx.app_with_rules(&ctx, &[".a", ".b"]);
        app.request_remove_rule(1);
        app.config.extensions.insert(0, rule(".z"));

        app.resolve_confirm(&ctx, true);

        assert_eq!(exts(&app), [".z", ".a"]);
    }

    #[test]
    fn restoring_all_rules_waits_for_confirmation_then_restores() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let mut app = fx.app_with_rules(&ctx, &[".foo"]);
        let rules = app.config.extensions.clone();
        app.start_apply(&ctx, rules);
        run_until_idle(&mut app, &ctx);
        assert!(fx.key_exists(&fx.classes(".foo")), "{}", app.last_notice());

        app.request_restore_all_rules();
        assert!(app.pending_confirm.is_some());
        assert!(!app.is_busy(), "rollback started without confirmation");
        app.resolve_confirm(&ctx, true);
        run_until_idle(&mut app, &ctx);

        assert!(!fx.key_exists(&fx.classes(".foo")), "{}", app.last_notice());
        assert!(app.backup_store.backups.is_empty());
    }

    #[test]
    fn restoring_all_rules_with_no_saved_original_asks_nothing() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let mut app = fx.app_with_rules(&ctx, &[".foo"]);

        app.request_restore_all_rules();

        assert!(app.pending_confirm.is_none());
    }

    #[test]
    fn the_dialog_renders_on_every_tab() {
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let mut app = fx.app_with_rules(&ctx, &[".a"]);
        app.request_remove_rule(0);
        assert!(app.pending_confirm.is_some());

        for tab in super::super::ActiveTab::ALL {
            app.active_tab = tab;
            frame(&mut app, &ctx, RawInput::default());
        }
        assert!(
            app.pending_confirm.is_some(),
            "rendering must not resolve it"
        );
    }

    const GIVE_ACCESS: &str = "{F81E9010-6EA4-11CE-A7FF-00AA003CA9F6}";

    fn blocked_value(fx: &TempIcons, clsid: &str) -> bool {
        let path = fx.hkcu(crate::context_menu::BLOCKED_KEY);
        fx.sandbox
            .root
            .open_subkey(path)
            .is_ok_and(|k| k.get_raw_value(clsid).is_ok())
    }

    #[test]
    fn hiding_give_access_asks_first_with_its_side_effect() {
        use super::super::menu_existing_state::PendingExisting;
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.seed_machine_clsid(GIVE_ACCESS);
        let mut app = fx.app(&ctx);
        scan_now(&mut app, &ctx);
        assert!(app
            .menu_scan
            .as_ref()
            .unwrap()
            .find("win:give_access")
            .is_some());
        app.menu_pending.insert(
            "win:give_access".into(),
            PendingExisting {
                hidden: Some(true),
                label: None,
            },
        );

        app.start_menu_apply(&ctx);

        let confirm = app.pending_confirm.as_ref().expect("asks first");
        assert_eq!(confirm.action, ConfirmAction::ApplyMenu);
        let side_effect = app.tr.t("menu.also.sharing_tab");
        assert!(
            confirm.message.contains(&side_effect),
            "{}",
            confirm.message
        );
        assert!(
            confirm.message.contains(&app.tr.t("menu.win.give_access")),
            "{}",
            confirm.message
        );
        assert_eq!(confirm.confirm_label, app.tr.t("menu.apply"));
        assert!(!app.is_busy(), "applied before the answer");
        assert!(!blocked_value(&fx, GIVE_ACCESS));

        app.resolve_confirm(&ctx, true);
        assert!(app.is_busy(), "{}", app.last_notice());
        run_until_idle(&mut app, &ctx);
        assert!(blocked_value(&fx, GIVE_ACCESS), "{}", app.last_notice());
        assert!(app.menu_pending.is_empty());
    }

    #[test]
    fn hiding_another_programs_handler_names_it_in_the_question() {
        use super::super::menu_existing_state::PendingExisting;
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let clsid = "{23170F69-40C1-278A-1000-000100020000}";
        let machine = fx.machine_key();
        let handler = r"Software\Classes\*\shellex\ContextMenuHandlers\7-Zip";
        let (k, _) = machine.create_subkey(handler).unwrap();
        k.set_value("", &clsid).unwrap();
        let server = format!(r"Software\Classes\CLSID\{clsid}\InprocServer32");
        let (k, _) = machine.create_subkey(server).unwrap();
        k.set_value("", &r"C:\Apps\7-zip.dll").unwrap();
        let mut app = fx.app(&ctx);
        scan_now(&mut app, &ctx);
        let id = format!("clsid:{clsid}");
        assert!(app.menu_scan.as_ref().unwrap().find(&id).is_some());
        app.menu_pending.insert(
            id,
            PendingExisting {
                hidden: Some(true),
                label: None,
            },
        );

        app.start_menu_apply(&ctx);
        let confirm = app.pending_confirm.as_ref().expect("asks first");
        let line = app.tr.t_args("menu.also.handler", &[&"7-Zip"]);
        assert!(confirm.message.contains(&line), "{}", confirm.message);

        // Cancelled: nothing written, the change stays pending.
        app.resolve_confirm(&ctx, false);
        assert!(!app.is_busy());
        assert!(!blocked_value(&fx, clsid));
        assert_eq!(app.menu_pending.len(), 1);
    }

    #[test]
    fn hiding_a_verb_applies_without_asking() {
        use super::super::menu_existing_state::PendingExisting;
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.seed_machine_verb("Directory", "AppVerb", "Open with App");
        let mut app = fx.app(&ctx);
        scan_now(&mut app, &ctx);
        let id = app.menu_scan.as_ref().unwrap().others[0].id.clone();
        app.menu_pending.insert(
            id,
            PendingExisting {
                hidden: Some(true),
                label: None,
            },
        );
        app.start_menu_apply(&ctx);
        assert!(app.pending_confirm.is_none());
        assert!(app.is_busy());
        run_until_idle(&mut app, &ctx);
    }

    #[test]
    fn restoring_a_startup_app_asks_first_and_restores() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.seed_run(false, "App", r#""C:\Apps\app.exe""#);
        let mut app = fx.app(&ctx);
        app.request_startup_scan();
        run_until_startup_scanned(&mut app, &ctx);
        app.startup_pending.insert("run:app".into(), false);
        app.start_startup_apply(&ctx);
        run_until_idle(&mut app, &ctx);
        assert!(fx.user_switch("App").is_some(), "{}", app.last_notice());

        let id = crate::startup::Approved::Run.slot("App").id();
        app.request_restore_startup(vec![id.clone()]);
        let confirm = app.pending_confirm.as_ref().expect("asks first");
        assert_eq!(confirm.action, ConfirmAction::RestoreStartup(vec![id]));
        assert!(confirm.message.contains("App"), "{}", confirm.message);
        assert!(!app.is_busy(), "restored without confirmation");

        app.resolve_confirm(&ctx, true);
        assert!(app.is_busy(), "{}", app.last_notice());
        run_until_idle(&mut app, &ctx);

        assert_eq!(fx.user_switch("App"), None);
        let last = app.history.first().expect("history entry");
        assert_eq!(
            (last.module.as_str(), last.action.as_str()),
            ("Startup apps", "Restore")
        );
    }

    #[test]
    fn a_startup_restore_names_at_most_three_apps() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        let slots = |names: &[&str]| -> Vec<String> {
            names
                .iter()
                .map(|n| crate::startup::Approved::Run.slot(n).id())
                .collect()
        };
        app.request_restore_startup(slots(&["A", "B"]));
        assert!(app
            .pending_confirm
            .as_ref()
            .unwrap()
            .message
            .contains("A, B"));
        app.request_restore_startup(slots(&["A", "B", "C", "D"]));
        assert!(
            app.pending_confirm
                .as_ref()
                .unwrap()
                .message
                .contains("4 apps"),
            "{}",
            app.pending_confirm.as_ref().unwrap().message
        );
        app.pending_confirm = None;
        app.request_restore_startup(Vec::new());
        assert!(app.pending_confirm.is_none());
    }

    fn scanned_env_app(fx: &TempIcons, ctx: &egui::Context) -> WinTuneApp {
        let mut app = fx.app(ctx);
        app.request_env_scan();
        run_until_env_scanned(&mut app, ctx);
        app
    }

    fn pending_edit(app: &mut WinTuneApp, original: &str, wanted: Option<(&str, &str)>) {
        app.env_pending.vars.insert(
            VarKey::Existing(original.to_ascii_lowercase()),
            VarEdit {
                original: Some(original.to_string()),
                wanted: wanted.map(|(n, v)| (n.to_string(), v.to_string())),
            },
        );
    }

    #[test]
    fn deleting_a_protected_variable_asks_first() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.seed_env(false, "TEMP", 1, r"C:\t");
        let mut app = scanned_env_app(&fx, &ctx);
        pending_edit(&mut app, "TEMP", None);

        app.start_env_apply(&ctx);

        let confirm = app.pending_confirm.as_ref().expect("asks first");
        assert!(matches!(confirm.action, ConfirmAction::ApplyEnvironment(_)));
        let warning = messages::env_warning(app.tr, &EnvWarning::Removes("TEMP".into()));
        assert!(confirm.message.contains(&warning), "{}", confirm.message);
        let deleted = app.tr.t_args("env.confirm.deleted", &[&"TEMP"]);
        assert!(confirm.message.contains(&deleted), "{}", confirm.message);
        assert_eq!(confirm.confirm_label, app.tr.t("tweaks.apply"));
        assert!(!app.is_busy(), "applied before the answer");
        assert!(fx.user_env("TEMP").is_some());

        app.resolve_confirm(&ctx, true);
        assert!(app.is_busy(), "{}", app.last_notice());
        run_until_idle(&mut app, &ctx);
        assert_eq!(fx.user_env("TEMP"), None, "{}", app.last_notice());
    }

    #[test]
    fn a_plain_edit_applies_without_asking() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.seed_env(false, "FOO", 1, "1");
        let mut app = scanned_env_app(&fx, &ctx);
        pending_edit(&mut app, "FOO", Some(("FOO", "2")));

        app.start_env_apply(&ctx);

        assert!(app.pending_confirm.is_none());
        assert!(app.is_busy(), "{}", app.last_notice());
        run_until_idle(&mut app, &ctx);
        assert_eq!(fx.user_env("FOO"), Some((1, "2".to_string())));
    }

    #[test]
    fn a_path_changed_elsewhere_is_named_in_the_confirmation() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.seed_env(false, "Path", 2, "A;B");
        let mut app = scanned_env_app(&fx, &ctx);
        app.env_path_edit_mut().unwrap().move_down(0);
        // An installer added a folder after the edit started.
        fx.seed_env(false, "Path", 2, "A;B;C");
        app.request_env_scan();
        run_until_env_scanned(&mut app, &ctx);

        app.start_env_apply(&ctx);

        let confirm = app.pending_confirm.as_ref().expect("asks first");
        let elsewhere = messages::env_warning(app.tr, &EnvWarning::PathChangedElsewhere);
        assert!(confirm.message.contains(&elsewhere), "{}", confirm.message);
        let removed = app.tr.t_args("env.confirm.path_removed", &[&"C"]);
        assert!(confirm.message.contains(&removed), "{}", confirm.message);
        assert!(!app.is_busy());
        assert_eq!(fx.user_env("Path"), Some((2, "A;B;C".to_string())));
    }

    #[test]
    fn restoring_path_names_removed_and_added_back_entries() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.seed_env(false, "Path", 2, "A;B");
        let mut app = scanned_env_app(&fx, &ctx);
        {
            let edit = app.env_path_edit_mut().unwrap();
            edit.remove(1);
            edit.add("C".into());
        }
        app.start_env_apply(&ctx);
        // Dropping B asks first.
        assert!(app.pending_confirm.is_some(), "{}", app.last_notice());
        app.resolve_confirm(&ctx, true);
        run_until_idle(&mut app, &ctx);
        assert_eq!(fx.user_env("Path"), Some((2, "A;C".to_string())));

        // A program then added D.
        fx.seed_env(false, "Path", 2, "A;C;D");
        app.request_env_scan();
        run_until_env_scanned(&mut app, &ctx);

        let id = crate::environment::env_slot(crate::environment::PATH_NAME).id();
        app.request_restore_environment(vec![id]);
        let confirm = app.pending_confirm.as_ref().expect("asks first");
        let removed = app.tr.t_args("env.confirm.path_removed", &[&"C\nD"]);
        let added = app.tr.t_args("env.confirm.path_added", &[&"B"]);
        assert!(confirm.message.contains(&removed), "{}", confirm.message);
        assert!(confirm.message.contains(&added), "{}", confirm.message);
        assert_eq!(confirm.confirm_label, app.tr.t("confirm.restore"));
        assert!(!app.is_busy(), "restored without confirmation");

        app.resolve_confirm(&ctx, true);
        run_until_idle(&mut app, &ctx);
        assert_eq!(
            fx.user_env("Path"),
            Some((2, "A;B".to_string())),
            "{}",
            app.last_notice()
        );
        let last = app.history.first().expect("history entry");
        assert_eq!(
            (last.module.as_str(), last.action.as_str()),
            ("Environment variables", "Restore")
        );
    }

    #[test]
    fn restoring_one_half_of_a_rename_restores_both() {
        use crate::environment::env_slot;
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.seed_env(false, "OLD", 1, "1");
        let mut app = scanned_env_app(&fx, &ctx);
        pending_edit(&mut app, "OLD", Some(("NEW", "1")));
        app.start_env_apply(&ctx);
        run_until_idle(&mut app, &ctx);
        assert_eq!(fx.user_env("NEW"), Some((1, "1".to_string())));
        assert_eq!(fx.user_env("OLD"), None);

        let (old, new) = (env_slot("OLD").id(), env_slot("NEW").id());
        app.request_restore_environment(vec![new.clone()]);
        let confirm = app.pending_confirm.as_ref().expect("asks first");
        assert_eq!(
            confirm.action,
            ConfirmAction::RestoreEnvironment(vec![new, old])
        );
        assert!(confirm.message.contains("OLD"), "{}", confirm.message);
        assert!(confirm.message.contains("NEW"), "{}", confirm.message);

        app.resolve_confirm(&ctx, true);
        run_until_idle(&mut app, &ctx);
        assert_eq!(fx.user_env("OLD"), Some((1, "1".to_string())));
        assert_eq!(fx.user_env("NEW"), None);
    }

    #[test]
    fn restoring_nothing_asks_nothing_and_many_variables_are_counted() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.request_restore_environment(Vec::new());
        assert!(app.pending_confirm.is_none());
        let ids = ["A", "B", "C", "D"].map(|n| crate::environment::env_slot(n).id());
        app.request_restore_environment(ids.to_vec());
        let message = &app.pending_confirm.as_ref().unwrap().message;
        assert!(message.contains("4 variables"), "{message}");
    }

    #[test]
    fn restoring_one_variable_reads_singular() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.request_restore_environment(vec![crate::environment::env_slot("FOO").id()]);
        let message = &app.pending_confirm.as_ref().unwrap().message;
        let one = app.tr.t_args("env.restore_message_one", &[&"FOO"]);
        assert_eq!(message, &one);

        let ids = ["A", "B"].map(|n| crate::environment::env_slot(n).id());
        app.request_restore_environment(ids.to_vec());
        let message = &app.pending_confirm.as_ref().unwrap().message;
        let many = app.tr.t_args("env.restore_message", &[&"A, B"]);
        assert_eq!(message, &many);
    }

    fn scanned_mk_app(fx: &TempIcons, ctx: &egui::Context) -> WinTuneApp {
        let mut app = fx.app(ctx);
        app.request_mk_scan();
        run_until_mk_scanned(&mut app, ctx);
        app
    }

    /// Asks for the swap, accepts and waits for the job.
    fn apply_swap(app: &mut WinTuneApp, ctx: &egui::Context, on: bool) {
        app.mk_pending.insert(SwapButtons, Wanted::Value(Flag(on)));
        app.start_mk_apply(ctx);
        let confirm = app.pending_confirm.as_ref().expect("asks first");
        assert_eq!(confirm.action, ConfirmAction::ApplyMouseKeyboard);
        assert!(!app.is_busy(), "applied before the answer");
        app.resolve_confirm(ctx, true);
        assert!(app.is_busy(), "{}", app.last_notice());
        run_until_idle(app, ctx);
    }

    #[test]
    fn applying_a_swap_asks_first_either_way() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = scanned_mk_app(&fx, &ctx);
        app.mk_pending
            .insert(SwapButtons, Wanted::Value(Flag(true)));

        app.start_mk_apply(&ctx);

        let confirm = app.pending_confirm.as_ref().expect("asks first");
        assert_eq!(confirm.action, ConfirmAction::ApplyMouseKeyboard);
        assert_eq!(confirm.title, app.tr.t("mk.apply_title"));
        assert_eq!(confirm.message, app.tr.t("mk.swap_warning"));
        assert_eq!(confirm.confirm_label, app.tr.t("tweaks.apply"));
        assert!(!app.is_busy(), "applied before the answer");
        assert_eq!(fx.fake_input().sets(), []);
        app.resolve_confirm(&ctx, true);
        assert!(app.is_busy(), "{}", app.last_notice());
        run_until_idle(&mut app, &ctx);
        assert_eq!(fx.fake_input().value(SwapButtons), Flag(true));

        // Swapping back asks too; cancelled, nothing is written.
        run_until_mk_scanned(&mut app, &ctx);
        app.mk_pending
            .insert(SwapButtons, Wanted::Value(Flag(false)));
        app.start_mk_apply(&ctx);
        let confirm = app.pending_confirm.as_ref().expect("asks again");
        assert_eq!(confirm.action, ConfirmAction::ApplyMouseKeyboard);
        app.resolve_confirm(&ctx, false);
        assert!(!app.is_busy());
        assert_eq!(fx.fake_input().value(SwapButtons), Flag(true));
        assert_eq!(app.mk_pending.len(), 1, "the choice is kept");

        // A batch without the swap applies at once.
        app.discard_mk_changes();
        app.mk_pending
            .insert(PointerSpeed, Wanted::Value(Number(14)));
        app.start_mk_apply(&ctx);
        assert!(app.pending_confirm.is_none());
        assert!(app.is_busy(), "{}", app.last_notice());
        run_until_idle(&mut app, &ctx);
        assert_eq!(fx.fake_input().value(PointerSpeed), Number(14));
    }

    #[test]
    fn restoring_the_swap_warns() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = scanned_mk_app(&fx, &ctx);
        apply_swap(&mut app, &ctx, true);
        assert_eq!(fx.fake_input().value(SwapButtons), Flag(true));
        let warning = app.tr.t("mk.swap_warning");

        app.request_restore_mouse_keyboard(vec!["swap_buttons".into()]);
        let confirm = app.pending_confirm.as_ref().expect("asks first");
        assert_eq!(
            confirm.action,
            ConfirmAction::RestoreMouseKeyboard(vec!["swap_buttons".into()])
        );
        assert_eq!(confirm.title, app.tr.t("mk.restore_title"));
        assert_eq!(confirm.confirm_label, app.tr.t("confirm.restore"));
        assert!(
            confirm
                .message
                .contains("Swap the primary and secondary buttons"),
            "{}",
            confirm.message
        );
        assert!(confirm.message.contains(&warning), "{}", confirm.message);
        assert!(!app.is_busy(), "restored without confirmation");
        app.resolve_confirm(&ctx, true);
        assert!(app.is_busy(), "{}", app.last_notice());
        run_until_idle(&mut app, &ctx);
        assert_eq!(fx.fake_input().value(SwapButtons), Flag(false));

        app.request_restore_mouse_keyboard(vec!["pointer_speed".into()]);
        let message = &app.pending_confirm.as_ref().unwrap().message;
        assert!(!message.contains(&warning), "{message}");
    }

    #[test]
    fn a_mouse_keyboard_restore_reads_singular_or_counts() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.request_restore_mouse_keyboard(Vec::new());
        assert!(app.pending_confirm.is_none());

        app.request_restore_mouse_keyboard(vec!["pointer_speed".into()]);
        let message = &app.pending_confirm.as_ref().unwrap().message;
        let one = app.tr.t_args("mk.restore_message_one", &[&"Pointer speed"]);
        assert_eq!(message, &one);

        app.request_restore_mouse_keyboard(vec!["pointer_speed".into(), "caret_blink".into()]);
        let message = &app.pending_confirm.as_ref().unwrap().message;
        let two = app
            .tr
            .t_args("mk.restore_message", &[&"Pointer speed, caret_blink"]);
        assert_eq!(message, &two);

        let keys = ["pointer_speed", "wheel_lines", "hover_time", "click_lock"];
        app.request_restore_mouse_keyboard(keys.map(String::from).to_vec());
        let message = &app.pending_confirm.as_ref().unwrap().message;
        assert!(message.contains("4 settings"), "{message}");
    }

    #[test]
    fn restoring_the_master_names_its_companions() {
        use crate::visual_effects::EffectId::UiEffects;
        use crate::visual_effects::SettingValue::Flag as VeFlag;
        use crate::visual_effects::MASTER_COMPANIONS;
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.request_restore_visual_effects(Vec::new());
        assert!(app.pending_confirm.is_none());
        app.request_ve_scan();
        run_until_ve_scanned(&mut app, &ctx);
        app.set_ve_wanted(UiEffects, VeFlag(false));
        app.start_ve_apply(&ctx);
        run_until_idle(&mut app, &ctx);
        assert_eq!(fx.fake_effects().value(UiEffects), VeFlag(false));
        let tr = app.tr;

        app.request_restore_visual_effects(vec!["ui_effects".into()]);
        let confirm = app.pending_confirm.clone().expect("asks first");
        assert_eq!(
            confirm.action,
            ConfirmAction::RestoreVisualEffects(vec!["ui_effects".into()])
        );
        assert_eq!(confirm.title, tr.t("ve.restore_title"));
        assert_eq!(confirm.confirm_label, tr.t("confirm.restore"));
        let titles: Vec<String> = MASTER_COMPANIONS
            .iter()
            .map(|&id| messages::ve_title(tr, id))
            .collect();
        let companions = messages::ve_companions(tr, 8, &titles);
        assert!(companions.contains("Menu animation"), "{companions}");
        assert_eq!(
            confirm.message,
            format!(
                "{}\n\n{companions}",
                tr.t_args("ve.restore_message_one", &[&"UI effects"])
            )
        );
        assert!(!app.is_busy(), "restored without confirmation");
        app.resolve_confirm(&ctx, true);
        assert!(app.is_busy(), "{}", app.last_notice());
        run_until_idle(&mut app, &ctx);
        assert_eq!(fx.fake_effects().value(UiEffects), VeFlag(true));

        app.request_restore_visual_effects(vec!["caret_width".into()]);
        let message = &app.pending_confirm.as_ref().unwrap().message;
        assert_eq!(
            message,
            &tr.t_args("ve.restore_message_one", &[&"Text cursor width"]),
            "no companions line"
        );
    }

    #[test]
    fn a_visual_effects_restore_reads_singular_or_counts() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        let message = |app: &WinTuneApp| app.pending_confirm.as_ref().unwrap().message.clone();

        app.request_restore_visual_effects(vec!["caret_width".into()]);
        assert_eq!(
            message(&app),
            "Text cursor width: the value from before WinTune changed it will be restored."
        );
        app.request_restore_visual_effects(vec!["caret_width".into(), "caret_width".into()]);
        assert!(
            message(&app).contains("it will be restored"),
            "one distinct id"
        );

        app.request_restore_visual_effects(vec!["caret_width".into(), "hot_tracking".into()]);
        assert_eq!(
            message(&app),
            app.tr
                .t_args("ve.restore_message", &[&"Text cursor width, hot_tracking"])
        );
        let keys = ["caret_width", "drop_shadow", "menu_fade", "cursor_shadow"];
        app.request_restore_visual_effects(keys.map(String::from).to_vec());
        assert!(message(&app).contains("4 settings"), "{}", message(&app));

        app.set_language("fr");
        app.request_restore_visual_effects(vec!["caret_width".into()]);
        assert_eq!(
            message(&app),
            "\u{c9}paisseur du curseur de texte : la valeur d'avant les changements de \
             WinTune sera r\u{e9}tablie."
        );
        app.request_restore_visual_effects(vec!["caret_width".into(), "drop_shadow".into()]);
        assert_eq!(
            message(&app),
            "\u{c9}paisseur du curseur de texte, Afficher des ombres sous les fen\u{ea}tres : \
             les valeurs d'avant les changements de WinTune seront r\u{e9}tablies."
        );
    }

    /// Two region formats originals: the short date saved under fr-FR, the
    /// list separator under de-DE.
    fn rf_app_with_originals(fx: &TempIcons, ctx: &egui::Context) -> WinTuneApp {
        use crate::region_formats::RegionOriginal;
        let mut app = fx.app(ctx);
        for (key, value, locale) in [
            ("short_date", "dd/MM/yyyy", "fr-FR"),
            ("list_separator", ";", "de-DE"),
        ] {
            let original = RegionOriginal {
                value: value.into(),
                locale: locale.into(),
            };
            app.rf_store.record_first("TEST\\user", key, "x", original);
        }
        app
    }

    #[test]
    fn a_restore_under_another_locale_names_both() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = rf_app_with_originals(&fx, &ctx);
        let tr = app.tr;
        app.request_rf_scan();
        run_until_rf_scanned(&mut app, &ctx);
        fx.fake_region().set_locale("en-US");
        app.request_rf_scan();
        run_until_rf_scanned(&mut app, &ctx);
        let both = vec!["short_date".to_string(), "list_separator".to_string()];

        app.request_restore_region_formats(both.clone());

        let confirm = app.pending_confirm.clone().expect("asks first");
        assert_eq!(confirm.action, ConfirmAction::RestoreRegionFormats(both));
        assert_eq!(confirm.title, tr.t("rf.restore_title"));
        assert_eq!(confirm.confirm_label, tr.t("confirm.restore"));
        let line = |saved: &str| tr.t_args("rf.confirm.other_locale", &[&saved, &"en-US"]);
        assert_eq!(
            confirm.message,
            format!(
                "{}\n\n{}\n\n{}",
                tr.t_args("rf.restore_message", &[&"Short date, List separator"]),
                line("de-DE"),
                line("fr-FR")
            )
        );
        assert_eq!(
            line("de-DE"),
            "Saved under de-DE; your format is now en-US."
        );

        fx.fake_region().set_locale("fr-FR");
        app.request_rf_scan();
        run_until_rf_scanned(&mut app, &ctx);
        app.request_restore_region_formats(vec!["short_date".into()]);
        let message = &app.pending_confirm.as_ref().unwrap().message;
        assert_eq!(
            message,
            &tr.t_args("rf.restore_message_one", &[&"Short date"]),
            "no locale line"
        );
        app.request_restore_region_formats(vec!["list_separator".into()]);
        let message = &app.pending_confirm.as_ref().unwrap().message;
        assert!(
            message.ends_with("Saved under de-DE; your format is now fr-FR."),
            "{message}"
        );
    }

    #[test]
    fn a_region_restore_without_a_known_locale_adds_no_line() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = rf_app_with_originals(&fx, &ctx);
        app.request_restore_region_formats(Vec::new());
        assert!(app.pending_confirm.is_none());
        // Before any scan, then with the locale unreadable.
        app.request_restore_region_formats(vec!["list_separator".into()]);
        let message = app.pending_confirm.as_ref().unwrap().message.clone();
        assert!(!message.contains("de-DE"), "{message}");
        fx.fake_region().fail_locale(true);
        app.request_rf_scan();
        run_until_rf_scanned(&mut app, &ctx);
        app.request_restore_region_formats(vec!["list_separator".into()]);
        let message = app.pending_confirm.as_ref().unwrap().message.clone();
        assert!(!message.contains("de-DE"), "{message}");
    }

    #[test]
    fn a_region_formats_restore_reads_singular_or_counts() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        let message = |app: &WinTuneApp| app.pending_confirm.as_ref().unwrap().message.clone();

        app.request_restore_region_formats(vec!["short_date".into()]);
        assert_eq!(
            message(&app),
            "Short date: the value from before WinTune changed it will be restored."
        );
        app.request_restore_region_formats(vec!["short_date".into(), "short_date".into()]);
        assert!(
            message(&app).contains("it will be restored"),
            "one distinct id"
        );
        app.request_restore_region_formats(vec!["short_date".into(), "sdate".into()]);
        assert_eq!(
            message(&app),
            "Short date, sdate will get back the value they had before WinTune changed them."
        );
        let keys = ["short_date", "long_date", "list_separator", "measurement"];
        app.request_restore_region_formats(keys.map(String::from).to_vec());
        assert!(message(&app).contains("4 formats"), "{}", message(&app));

        app.set_language("fr");
        app.request_restore_region_formats(vec!["short_date".into()]);
        assert_eq!(
            message(&app),
            "Date courte : la valeur d'avant les changements de WinTune sera r\u{e9}tablie."
        );
        let accepted = app.pending_confirm.as_ref().unwrap().action.clone();
        assert_eq!(
            accepted,
            ConfirmAction::RestoreRegionFormats(vec!["short_date".into()])
        );
    }

    #[test]
    fn an_accepted_region_restore_runs_the_job() {
        use crate::region_formats::RegionId::ShortDate;
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = rf_app_with_originals(&fx, &ctx);
        fx.fake_region().put(ShortDate, "yyyy-MM-dd");
        app.request_restore_region_formats(vec!["short_date".into()]);
        assert!(!app.is_busy(), "restored without confirmation");

        app.resolve_confirm(&ctx, true);
        assert!(app.is_busy(), "{}", app.last_notice());
        run_until_idle(&mut app, &ctx);

        assert_eq!(fx.fake_region().value(ShortDate), "dd/MM/yyyy");
        assert!(!app.rf_store.has_backup("TEST\\user", "short_date"));
    }

    #[test]
    fn a_restore_of_filter_keys_on_adds_the_warning() {
        use crate::accessibility_keys::AkValue::Flag as AkFlag;
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.request_ak_scan();
        run_until_ak_scanned(&mut app, &ctx);
        let tr = app.tr;
        // Filter Keys was on before WinTune; it is off now (the seed).
        app.ak_store
            .record_first("TEST\\user", "filter_keys", "x", AkFlag(true));
        app.ak_store
            .record_first("TEST\\user", "sticky_keys", "x", AkFlag(true));
        let warning = app.ak_filter_warning();

        app.request_restore_accessibility_keys(vec!["filter_keys".into()]);
        let confirm = app.pending_confirm.clone().expect("asks first");
        assert_eq!(
            confirm.action,
            ConfirmAction::RestoreAccessibilityKeys(vec!["filter_keys".into()])
        );
        assert_eq!(confirm.title, tr.t("ak.restore_title"));
        assert_eq!(confirm.confirm_label, tr.t("confirm.restore"));
        assert_eq!(
            confirm.message,
            format!(
                "{}\n\n{warning}",
                tr.t_args("ak.restore_message_one", &[&"Filter Keys"])
            )
        );

        app.request_restore_accessibility_keys(vec!["sticky_keys".into()]);
        let message = &app.pending_confirm.as_ref().unwrap().message;
        assert!(!message.contains(&warning), "{message}");

        // Filter Keys already on: nothing to warn about.
        fx.fake_access_keys()
            .put(crate::accessibility_keys::BlockValue::Filter {
                flags: 0x7F,
                wait: 1000,
                delay: 1000,
                repeat: 500,
                bounce: 0,
            });
        app.request_ak_scan();
        run_until_ak_scanned(&mut app, &ctx);
        app.request_restore_accessibility_keys(vec!["filter_keys".into()]);
        let message = &app.pending_confirm.as_ref().unwrap().message;
        assert_eq!(
            message,
            &tr.t_args("ak.restore_message_one", &[&"Filter Keys"])
        );
    }

    /// The restore warning names the right Shift shortcut only when Windows
    /// will have it on after the restore: the original of `filter_shortcut`
    /// when the job restores it, else its live value. A pending value never
    /// counts (a restore does not write it), and unknown reads as off.
    #[test]
    fn the_restore_warning_names_the_shortcut_windows_will_have() {
        use crate::accessibility_keys::{AkId::FilterShortcut, AkValue::Flag as AkFlag};
        use crate::accessibility_keys::{Block, BlockValue};
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let fake = fx.fake_access_keys();
        let mut app = fx.app(&ctx);
        app.request_ak_scan();
        run_until_ak_scanned(&mut app, &ctx);
        let tr = app.tr;
        let shortcut = tr.t("ak.confirm.filter_on.shortcut");
        let shortcut_off = tr.t("ak.confirm.filter_on.shortcut_off");
        let both = || vec!["filter_keys".to_string(), "filter_shortcut".to_string()];
        let message = |app: &WinTuneApp| app.pending_confirm.as_ref().unwrap().message.clone();
        let user = "TEST\\user";
        // Filter Keys was on before WinTune; it is off now (the seed, whose
        // shortcut is live on).
        app.ak_store
            .record_first(user, "filter_keys", "x", AkFlag(true));

        // The shortcut row restored to off: the job turns it off.
        app.ak_store
            .record_first(user, "filter_shortcut", "x", AkFlag(false));
        app.request_restore_accessibility_keys(both());
        let text = message(&app);
        assert!(text.ends_with(&shortcut_off), "restored off: {text}");
        assert!(!text.contains(&shortcut), "restored off: {text}");

        // Not in the restore, live on, pending off: the live value counts.
        app.set_ak_wanted(FilterShortcut, AkFlag(false));
        app.request_restore_accessibility_keys(vec!["filter_keys".into()]);
        let text = message(&app);
        assert!(text.ends_with(&shortcut), "live on, pending off: {text}");
        app.discard_ak_changes();

        // The shortcut row restored to on, while it is live off.
        fake.put(BlockValue::Filter {
            flags: 0x7A,
            wait: 1000,
            delay: 1000,
            repeat: 500,
            bounce: 0,
        });
        app.request_ak_scan();
        run_until_ak_scanned(&mut app, &ctx);
        app.ak_store.forget(user, "filter_shortcut");
        app.ak_store
            .record_first(user, "filter_shortcut", "x", AkFlag(true));
        app.request_restore_accessibility_keys(both());
        let text = message(&app);
        assert!(text.ends_with(&shortcut), "restored on: {text}");

        // Not in the restore, live off, pending on: still off afterwards.
        app.set_ak_wanted(FilterShortcut, AkFlag(true));
        app.request_restore_accessibility_keys(vec!["filter_keys".into()]);
        let text = message(&app);
        assert!(
            text.ends_with(&shortcut_off),
            "live off, pending on: {text}"
        );
        assert!(!text.contains(&shortcut), "live off, pending on: {text}");
        app.discard_ak_changes();

        // The live value unknown, the row not in the restore: the off line.
        fake.fail_get(Block::FilterKeys);
        app.request_ak_scan();
        run_until_ak_scanned(&mut app, &ctx);
        app.request_restore_accessibility_keys(vec!["filter_keys".into()]);
        let text = message(&app);
        assert!(text.ends_with(&shortcut_off), "live unknown: {text}");
        assert!(!text.contains(&shortcut), "live unknown: {text}");
    }

    #[test]
    fn an_accessibility_keys_restore_reads_singular_or_counts() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        let message = |app: &WinTuneApp| app.pending_confirm.as_ref().unwrap().message.clone();
        app.request_restore_accessibility_keys(Vec::new());
        assert!(app.pending_confirm.is_none());

        app.request_restore_accessibility_keys(vec!["mouse_speed".into()]);
        assert_eq!(
            message(&app),
            "Pointer top speed: the value from before WinTune changed it will be restored."
        );
        app.request_restore_accessibility_keys(vec!["mouse_speed".into(), "mouse_speed".into()]);
        assert!(
            message(&app).contains("it will be restored"),
            "one distinct id"
        );
        app.request_restore_accessibility_keys(vec!["mouse_speed".into(), "sticky".into()]);
        assert_eq!(
            message(&app),
            "Pointer top speed, sticky will get back the value they had before WinTune \
             changed them."
        );
        let keys = ["mouse_speed", "sticky_keys", "filter_keys", "toggle_keys"];
        app.request_restore_accessibility_keys(keys.map(String::from).to_vec());
        assert!(message(&app).contains("4 settings"), "{}", message(&app));

        app.set_language("fr");
        app.request_restore_accessibility_keys(vec!["mouse_speed".into()]);
        assert_eq!(
            message(&app),
            "Vitesse maximale du pointeur : la valeur d'avant les changements de WinTune \
             sera r\u{e9}tablie."
        );
    }

    #[test]
    fn an_accepted_accessibility_restore_runs_the_job() {
        use crate::accessibility_keys::AkValue::Flag as AkFlag;
        use crate::accessibility_keys::{Block, BlockValue};
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.ak_store
            .record_first("TEST\\user", "sticky_shortcut", "x", AkFlag(false));
        app.request_restore_accessibility_keys(vec!["sticky_shortcut".into()]);
        assert!(!app.is_busy(), "restored without confirmation");

        app.resolve_confirm(&ctx, true);
        assert!(app.is_busy(), "{}", app.last_notice());
        run_until_idle(&mut app, &ctx);

        assert_eq!(
            fx.fake_access_keys().value(Block::StickyKeys),
            BlockValue::Sticky { flags: 0x1FA }
        );
        assert!(!app.ak_store.has_backup("TEST\\user", "sticky_shortcut"));
    }

    #[test]
    fn the_confirm_dialog_starts_on_cancel_and_enter_cancels() {
        use egui::{Event, Key, Modifiers};
        let fx = TempIcons::new(&["foo"]);
        let ctx = egui::Context::default();
        let mut app = fx.app_with_rules(&ctx, &[".a", ".b"]);
        app.request_remove_rule(0);
        frame(&mut app, &ctx, RawInput::default());
        frame(&mut app, &ctx, RawInput::default());

        let enter = |pressed| RawInput {
            events: vec![Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        };
        frame(&mut app, &ctx, enter(true));
        frame(&mut app, &ctx, enter(false));

        assert!(app.pending_confirm.is_none());
        assert_eq!(exts(&app), [".a", ".b"]);
    }
}

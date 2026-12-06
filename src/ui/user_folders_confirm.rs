//! The User folders questions (spec 5.6, 5.8): Apply always asks, with
//! each folder as old → new and what the change does not do; Restore asks
//! the same way, and says why a folder cannot go back yet when another one
//! is in the way of its original (the swap-back case, ruling R11).

use super::confirm::{Confirm, ConfirmAction};
use super::WinTuneApp;
use crate::i18n::messages::uf_title;
use crate::user_folders::{is_default_choice, PathKind, UfId, UfRule};
use std::collections::BTreeSet;

/// The folder an overlap rule names.
fn other_of(rule: UfRule) -> Option<UfId> {
    match rule {
        UfRule::SameAsOther { other }
        | UfRule::InsideOther { other }
        | UfRule::ContainsOther { other } => Some(other),
        _ => None,
    }
}

impl WinTuneApp {
    /// Asks before every Apply: one line per change in catalog order,
    /// "{title}: {old} → {new}", marked when it is Windows' default and
    /// when Windows will create it; then what stays where it was, and the
    /// Desktop sentence when Desktop changes.
    pub(super) fn request_apply_user_folders(&mut self) {
        let Some(scan) = self.uf_scan.as_ref() else {
            return;
        };
        let changes = self.uf_changes();
        if changes.is_empty() {
            return;
        }
        let tr = self.tr;
        let unknown = tr.t("uf.unknown_location");
        let mut lines = Vec::new();
        for id in changes.iter().map(|c| c.id) {
            let Some(p) = self.uf_pending.get(&id) else {
                continue;
            };
            let Ok(target) = &p.target else {
                continue;
            };
            let live = scan.live(id).unwrap_or(unknown.as_str());
            let mut line = tr.t_args("uf.confirm.line", &[&uf_title(tr, id), &live, target]);
            if is_default_choice(scan, id, p) {
                line.push(' ');
                line.push_str(&tr.t("uf.confirm.default"));
            }
            if p.facts
                .as_ref()
                .is_some_and(|f| f.kind == PathKind::Missing)
            {
                line.push(' ');
                line.push_str(&tr.t("uf.confirm.will_create"));
            }
            lines.push(line);
        }
        lines.push(String::new());
        lines.push(tr.t("uf.confirm.files_stay"));
        lines.push(tr.t("uf.confirm.open_programs"));
        if changes.iter().any(|c| c.id == UfId::Desktop) {
            lines.push(tr.t("uf.confirm.desktop"));
        }
        let n = changes.len();
        let title_key = if tr.is_one(n) {
            "uf.confirm.title_one"
        } else {
            "uf.confirm.title"
        };
        self.pending_confirm = Some(Confirm {
            title: tr.t_args(title_key, &[&n]),
            message: lines.join("\n"),
            confirm_label: tr.t("uf.confirm.button"),
            action: ConfirmAction::ApplyUserFolders,
        });
    }

    /// Asks before putting folders (`UfId::key` strings) back to their
    /// saved originals: one line per folder, keys this version does not
    /// know first and raw, then the others in catalog order, each as
    /// "{title}: {now} → {original}"; then why a folder cannot go back yet.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "first used by the User folders page (Task 5) and Saved originals (Task 6)"
        )
    )]
    pub(super) fn request_restore_user_folders(&mut self, ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        let tr = self.tr;
        let user = self.env.user_label.as_str();
        let unknown = tr.t("uf.unknown_location");
        let mut unknown_keys: Vec<&str> = Vec::new();
        let mut known = BTreeSet::new();
        for key in &ids {
            match UfId::from_key(key) {
                Some(id) => {
                    known.insert(id);
                }
                None if !unknown_keys.contains(&key.as_str()) => unknown_keys.push(key),
                None => {}
            }
        }
        let original = |key: &str| {
            self.uf_store
                .original(user, key)
                .map_or(unknown.as_str(), String::as_str)
        };
        let live = |id: UfId| {
            self.uf_scan
                .as_ref()
                .and_then(|scan| scan.live(id))
                .unwrap_or(unknown.as_str())
        };
        let line = |name: String, now: &str, then: &str| {
            tr.t_args("uf.confirm.line", &[&name, &now, &then])
        };
        let mut lines: Vec<String> = unknown_keys
            .iter()
            .map(|&key| line(self.uf_slot_name(key), &unknown, original(key)))
            .collect();
        lines.extend(
            known
                .iter()
                .map(|&id| line(uf_title(tr, id), live(id), original(id.key()))),
        );
        lines.push(String::new());
        for &id in &known {
            if let Some(other) = self.uf_restore_blocker(id).and_then(other_of) {
                let (name, other) = (uf_title(tr, id), uf_title(tr, other));
                lines.push(tr.t_args("uf.confirm.restore_blocked", &[&name, &other]));
            }
        }
        lines.push(tr.t("uf.confirm.files_stay"));
        lines.push(tr.t("uf.confirm.open_programs"));
        let n = unknown_keys.len() + known.len();
        let title_key = if tr.is_one(n) {
            "uf.confirm.restore_title_one"
        } else {
            "uf.confirm.restore_title"
        };
        let title = tr.t_args(title_key, &[&n]);
        let message = lines.join("\n");
        self.pending_confirm = Some(Confirm {
            title,
            message,
            confirm_label: tr.t("uf.confirm.restore_button"),
            action: ConfirmAction::RestoreUserFolders(ids),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::confirm::ConfirmAction;
    use super::super::test_support::*;
    use super::super::WinTuneApp;
    use crate::user_folders::UfChoice;
    use crate::user_folders::UfId::*;
    use eframe::egui;

    const USER: &str = "TEST\\user";

    fn scanned(fx: &TempIcons, ctx: &egui::Context) -> WinTuneApp {
        let mut app = fx.app(ctx);
        app.request_uf_scan();
        run_until_uf_scanned(&mut app, ctx);
        app
    }

    #[test]
    fn the_apply_confirmation_lists_old_and_new() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let fake = fx.fake_folders();
        // Desktop lives elsewhere and its default folder was deleted.
        fake.add_dir(r"D:\Desk");
        fake.put(Desktop, r"D:\Desk");
        fake.put_facts(
            r"C:\Users\Demo\Desktop",
            crate::user_folders::PathFacts {
                kind: crate::user_folders::PathKind::Missing,
                drive: 3,
                volume_root: Some(r"C:\".into()),
                final_path: None,
            },
        );
        fake.add_dir(r"D:\Docs");
        let mut app = scanned(&fx, &ctx);
        app.set_uf_wanted(Documents, UfChoice::Folder(r"D:\Docs".into()));
        app.set_uf_wanted(Desktop, UfChoice::WindowsDefault);
        assert!(!app.uf_any_invalid(), "{:?}", app.uf_pending);

        app.start_uf_apply(&ctx);
        let confirm = app.pending_confirm.clone().expect("asks first");
        assert_eq!(confirm.action, ConfirmAction::ApplyUserFolders);
        assert_eq!(confirm.title, "Change 2 folders?");
        assert_eq!(confirm.confirm_label, "Change folders");
        assert_eq!(
            confirm.message,
            [
                r"Desktop: D:\Desk → C:\Users\Demo\Desktop (Windows default) (Windows will create it)",
                r"Documents: C:\Users\Demo\Documents → D:\Docs",
                "",
                "Files already in the old folders stay there. WinTune does not move, copy or delete any file.",
                "Programs that are open may keep using the old folders until you restart them.",
                "Your desktop will show the new folder. Shortcuts and files on your desktop now stay in the old folder.",
            ]
            .join("\n")
        );
        assert_eq!(fake.sets(), [], "written before the answer");

        // Documents alone: one folder, no Desktop sentence.
        app.resolve_confirm(&ctx, false);
        app.uf_pending.remove(&Desktop);
        app.start_uf_apply(&ctx);
        let confirm = app.pending_confirm.clone().expect("asks first");
        assert_eq!(confirm.title, "Change 1 folder?");
        let desktop = app.tr.t("uf.confirm.desktop");
        assert!(!confirm.message.contains(&desktop), "{}", confirm.message);
        assert!(confirm.message.contains(&app.tr.t("uf.confirm.files_stay")));

        // French counts 0 and 1 alike, and words every line.
        app.resolve_confirm(&ctx, false);
        app.set_language("fr");
        app.start_uf_apply(&ctx);
        let confirm = app.pending_confirm.clone().expect("asks first");
        assert_eq!(confirm.title, "Modifier 1 dossier ?");
        assert!(
            confirm
                .message
                .starts_with(r"Documents : C:\Users\Demo\Documents → D:\Docs"),
            "{}",
            confirm.message
        );
    }

    #[test]
    fn the_restore_confirmation_names_unknown_keys_raw() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.uf_store.record_first(USER, "zzz", "x", r"E:\Z".into());
        app.uf_store
            .record_first(USER, "music", "x", r"D:\OldMusic".into());

        app.request_restore_user_folders(Vec::new());
        assert!(app.pending_confirm.is_none(), "asked for nothing");

        // Before a scan the live folder is not known.
        app.request_restore_user_folders(vec!["music".into()]);
        let confirm = app.pending_confirm.take().expect("asks first");
        assert_eq!(confirm.title, "Restore 1 folder?");
        assert!(
            confirm
                .message
                .starts_with(r"Music: unknown location → D:\OldMusic"),
            "{}",
            confirm.message
        );

        app.request_uf_scan();
        run_until_uf_scanned(&mut app, &ctx);
        let ids = vec!["music".to_string(), "zzz".into(), "music".into()];
        app.request_restore_user_folders(ids.clone());
        let confirm = app.pending_confirm.clone().expect("asks first");
        assert_eq!(confirm.action, ConfirmAction::RestoreUserFolders(ids));
        assert_eq!(confirm.title, "Restore 2 folders?");
        assert_eq!(confirm.confirm_label, "Restore folders");
        assert_eq!(
            confirm.message,
            [
                r"zzz: unknown location → E:\Z",
                r"Music: C:\Users\Demo\Music → D:\OldMusic",
                "",
                "Files already in the old folders stay there. WinTune does not move, copy or delete any file.",
                "Programs that are open may keep using the old folders until you restart them.",
            ]
            .join("\n")
        );
    }

    #[test]
    fn the_restore_confirmation_says_who_is_in_the_way() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_folders().put(Videos, r"C:\Users\Demo\Old\Music");
        let mut app = fx.app(&ctx);
        app.uf_store
            .record_first(USER, "music", "x", r"C:\Users\Demo\Old".into());
        app.request_uf_scan();
        run_until_uf_scanned(&mut app, &ctx);

        app.request_restore_user_folders(vec!["music".into()]);
        let confirm = app.pending_confirm.clone().expect("asks first");
        let why = "Music cannot go back yet: Videos is in the way. \
                   Move Videos somewhere else first, then restore Music.";
        assert!(confirm.message.contains(why), "{}", confirm.message);
    }
}

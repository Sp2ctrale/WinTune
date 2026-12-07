//! User folders: the Apply and Restore jobs (spec 5.5, 5.8). Apply always
//! asks first (spec 5.6, `user_folders_confirm`); the answer runs
//! `run_uf_apply`, which checks again before the job starts. Every
//! known-folder call, the account check, the store save and the `.reg` run
//! on the job's thread, never on the UI thread.

use super::jobs::{repaint, RunningJob};
use super::{kit::ToastKind, ReportKind, WinTuneApp};
use crate::associations::OperationReport;
use crate::i18n::messages;
use crate::tasks::BackgroundJob;
use crate::user_folders::{
    apply_user_folders, restore_user_folders, FoldersApi, UfBackupStore, UfOptions, UfReport,
};
use eframe::egui;

/// Result of a user folders job, with the snapshot store after it.
pub(super) struct UfOutcome {
    /// The English report (History), the issues it was written from
    /// (translated for the toast) and the folders done.
    report: UfReport,
    store: UfBackupStore,
    /// True for "restore", false for "apply".
    restored: bool,
}

impl WinTuneApp {
    /// Why a user folders change cannot start: the unreadable snapshot
    /// store (which the next save would overwrite). Shown as the toast and
    /// as the hover of the disabled Apply button.
    pub(super) fn uf_blocked_reason(&self) -> Option<String> {
        self.uf_store_error.as_ref().map(|e| {
            let detail = messages::load_error(self.tr, e);
            self.tr.t_args("tweaks.blocked", &[&detail])
        })
    }

    /// Refuses with a toast while a job runs, a question is open, the store
    /// is unreadable or a pending choice breaks a rule. True when refused.
    fn refuse_uf_apply(&mut self) -> bool {
        if self.refuse_if_busy() {
            return true;
        }
        if let Some(reason) = self.uf_blocked_reason() {
            self.notify(ToastKind::Error, reason);
            return true;
        }
        if self.uf_any_invalid() {
            let text = self.tr.t("uf.apply_blocked_invalid");
            self.notify(ToastKind::Error, text);
            return true;
        }
        false
    }

    /// The Apply button: refused while a pending choice breaks a rule, else
    /// it always asks first (spec 5.6): a folder change empties what the
    /// user sees in Explorer. `_ctx` keeps the call alike to every page's
    /// Apply; the job starts from the answer.
    pub(super) fn start_uf_apply(&mut self, _ctx: &egui::Context) {
        if self.refuse_uf_apply() || self.uf_changes().is_empty() {
            return;
        }
        self.request_apply_user_folders();
    }

    /// Writes the pending choices once the question is answered. Checks
    /// again (Review Focus 1): a scan may have finished, or the store
    /// become unreadable, while the question was open. The engine reads
    /// every folder again itself.
    pub(super) fn run_uf_apply(&mut self, ctx: &egui::Context) {
        if self.refuse_uf_apply() {
            return;
        }
        let changes = self.uf_changes();
        if changes.is_empty() {
            let text = self.tr.t("uf.nothing_to_apply");
            self.notify(ToastKind::Info, text);
            return;
        }
        self.spawn_uf_job(
            ctx,
            false,
            "Changing user folders",
            move |api, store, opts| apply_user_folders(api, store, &changes, opts),
        );
    }

    /// Puts the given folders (`UfId::key` strings) back to their saved
    /// originals. Only an unreadable store stops it here: the engine
    /// refuses a wrong account and the policy itself, before any write.
    pub(super) fn start_uf_restore(&mut self, ctx: &egui::Context, ids: Vec<String>) {
        if self.refuse_if_busy() {
            return;
        }
        if let Some(reason) = self.uf_blocked_reason() {
            self.notify(ToastKind::Error, reason);
            return;
        }
        self.spawn_uf_job(
            ctx,
            true,
            "Restoring user folders",
            move |api, store, opts| restore_user_folders(api, store, &ids, opts),
        );
    }

    /// Runs `run` on the job's worker thread with the store as last loaded
    /// or as the previous job left it. The account check and the `.reg`
    /// source are Mouse & keyboard's (spec 5.11).
    fn spawn_uf_job(
        &mut self,
        ctx: &egui::Context,
        restored: bool,
        title: &'static str,
        run: impl FnOnce(&dyn FoldersApi, &mut UfBackupStore, &UfOptions) -> UfReport + Send + 'static,
    ) {
        let env = self.env.clone();
        let mut store = self.uf_store.clone();
        let user = self.env.user_label.clone();
        let job = BackgroundJob::spawn(title, repaint(ctx), move |sink| {
            let progress = |done: usize, total: usize, label: &str| sink.report(done, total, label);
            let reg_source = (env.mk_reg_source)();
            let opts = UfOptions {
                user,
                store_path: env.uf_store_path.clone(),
                reg_backup_dir: env.reg_backup_dir.clone(),
                reg_source: &reg_source,
                account: &*env.input_account,
                progress: &progress,
            };
            let report = run(&*env.folders, &mut store, &opts);
            UfOutcome {
                report,
                store,
                restored,
            }
        });
        self.job = Some(RunningJob::UserFolders {
            job,
            restore: restored,
        });
    }

    pub(super) fn finish_uf_job(&mut self, outcome: UfOutcome) {
        let UfOutcome {
            report:
                UfReport {
                    report,
                    issues,
                    done,
                },
            store,
            restored,
        } = outcome;
        self.uf_store = store;
        // A clean apply did everything asked. After a refused or partial
        // one, or a restore, only the folders written lose their choice:
        // Apply can be tried again, and a restored folder keeps no choice
        // that would undo it (spec 5.8 step 5).
        if !restored && report.errors.is_empty() {
            self.uf_pending.clear();
        } else {
            for id in &done {
                self.uf_pending.remove(id);
            }
        }
        // The toast shows the issues in the UI language; History keeps the
        // English lines.
        let tr = self.tr;
        let shown = OperationReport {
            succeeded: report.succeeded.clone(),
            removed: report.removed.clone(),
            errors: issues.iter().map(|i| messages::uf_issue(tr, i)).collect(),
            warnings: report.warnings.clone(),
            reg_backup_file: report.reg_backup_file.clone(),
        };
        let kind = if restored {
            ReportKind::RestoredUserFolders
        } else {
            ReportKind::AppliedUserFolders
        };
        self.show_report(kind, &shown);
        let action = if restored { "Restore" } else { "Apply" };
        self.record_history("User folders", action, &report);
    }
}

#[cfg(test)]
mod tests {
    use super::super::confirm::ConfirmAction;
    use super::super::jobs::RunningJob;
    use super::super::kit::ToastKind;
    use super::super::test_support::*;
    use super::super::WinTuneApp;
    use super::UfOutcome;
    use crate::i18n::{messages, Tr};
    use crate::mouse_keyboard::AccountCheck;
    use crate::tasks::BackgroundJob;
    use crate::user_folders::UfId::*;
    use crate::user_folders::{
        english_issue, UfBackupStore, UfChoice, UfFailure, UfIssue, UfProblem, UfReport, UfRule,
        FAKE_ERROR,
    };
    use eframe::egui;
    use std::path::PathBuf;

    const USER: &str = "TEST\\user";

    fn scanned(fx: &TempIcons, ctx: &egui::Context) -> WinTuneApp {
        let mut app = fx.app(ctx);
        app.request_uf_scan();
        run_until_uf_scanned(&mut app, ctx);
        assert!(app.uf_scan.as_ref().is_some_and(|s| s.account_ok()));
        app
    }

    fn pick(path: &str) -> UfChoice {
        UfChoice::Folder(path.into())
    }

    fn reg_files(app: &WinTuneApp) -> Vec<PathBuf> {
        std::fs::read_dir(&app.env.reg_backup_dir)
            .map(|d| d.map(|e| e.unwrap().path()).collect())
            .unwrap_or_default()
    }

    /// Apply, answer yes, wait for the job.
    fn apply_confirmed(app: &mut WinTuneApp, ctx: &egui::Context) {
        app.start_uf_apply(ctx);
        let action = app.pending_confirm.as_ref().map(|c| c.action.clone());
        assert_eq!(action, Some(ConfirmAction::ApplyUserFolders));
        app.resolve_confirm(ctx, true);
        assert!(app.is_busy(), "{}", app.last_notice());
        run_until_idle(app, ctx);
    }

    fn last_entry(app: &WinTuneApp) -> (&str, &str, &[String]) {
        let last = app.history.first().expect("history entry");
        (&last.module, &last.action, &last.errors)
    }

    #[test]
    fn a_user_folders_apply_asks_writes_logs_and_clears_pending() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_folders().add_dir(r"D:\Dl");
        let mut app = scanned(&fx, &ctx);
        app.set_uf_wanted(Downloads, pick(r"D:\Dl"));

        app.start_uf_apply(&ctx);
        let confirm = app.pending_confirm.clone().expect("asks first");
        assert_eq!(confirm.action, ConfirmAction::ApplyUserFolders);
        assert!(!app.is_busy(), "applied before the answer");
        assert_eq!(fx.fake_folders().sets(), []);

        app.resolve_confirm(&ctx, true);
        assert!(app.is_busy(), "{}", app.last_notice());
        run_until_idle(&mut app, &ctx);

        assert_eq!(
            fx.fake_folders().sets(),
            [(Downloads, r"D:\Dl".to_string())]
        );
        assert_eq!(
            app.uf_store.original(USER, "downloads").map(String::as_str),
            Some(r"C:\Users\Demo\Downloads")
        );
        assert!(app.env.uf_store_path.exists(), "store not saved");
        let (module, action, errors) = last_entry(&app);
        assert_eq!((module, action), ("User folders", "Apply"));
        assert!(errors.is_empty(), "{errors:?}");
        assert!(app.uf_pending.is_empty());
        let files = reg_files(&app);
        assert_eq!(files.len(), 1, "{files:?}");
        assert!(files[0].to_string_lossy().ends_with("-user-folders.reg"));
        assert!(
            app.last_notice().starts_with("1 folder changed"),
            "{}",
            app.last_notice()
        );
    }

    #[test]
    fn cancel_writes_nothing_and_keeps_pending() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_folders().add_dir(r"D:\Dl");
        let mut app = scanned(&fx, &ctx);
        app.set_uf_wanted(Downloads, pick(r"D:\Dl"));
        let calls = fx.fake_folders().calls().len();

        app.start_uf_apply(&ctx);
        assert!(app.pending_confirm.is_some(), "asks first");
        app.resolve_confirm(&ctx, false);

        assert!(!app.is_busy());
        assert_eq!(app.last_notice(), app.tr.t("notice.cancelled"));
        assert_eq!(
            fx.fake_folders().calls().len(),
            calls,
            "the backend was called"
        );
        assert!(reg_files(&app).is_empty(), ".reg written");
        assert!(!app.env.uf_store_path.exists(), "store written");
        assert!(app.uf_pending.contains_key(&Downloads), "kept");
    }

    #[test]
    fn an_apply_with_nothing_pending_asks_nothing() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = scanned(&fx, &ctx);
        app.start_uf_apply(&ctx);
        assert!(app.pending_confirm.is_none());
        assert!(!app.is_busy());
    }

    /// Review Focus 1, without a rescan: the page still thinks the choice
    /// is fine, and the engine's fresh reads refuse it.
    #[test]
    fn a_change_while_the_confirmation_is_open_writes_nothing() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_folders().add_dir(r"D:\Dl");
        let mut app = scanned(&fx, &ctx);
        app.set_language("fr");
        app.set_uf_wanted(Downloads, pick(r"D:\Dl"));
        app.start_uf_apply(&ctx);
        assert!(app.pending_confirm.is_some(), "asks first");

        // Explorer moved Music there meanwhile.
        fx.fake_folders().put(Music, r"D:\Dl");
        app.resolve_confirm(&ctx, true);
        assert!(app.is_busy(), "{}", app.last_notice());
        run_until_idle(&mut app, &ctx);

        assert_eq!(fx.fake_folders().sets(), []);
        assert!(reg_files(&app).is_empty(), ".reg written");
        assert!(!app.uf_store.has_backup(USER, "downloads"));
        assert!(app.uf_pending.contains_key(&Downloads), "kept");
        assert!(
            app.last_notice()
                .contains("Téléchargements : Même dossier que Musique"),
            "{}",
            app.last_notice()
        );
        let (_, _, errors) = last_entry(&app);
        assert_eq!(errors, ["Downloads: Same folder as Music"]);
    }

    /// Review Focus 1, with a rescan: the page's own check refuses first.
    #[test]
    fn a_rescan_while_the_confirmation_is_open_refuses_on_the_page() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_folders().add_dir(r"D:\Dl");
        let mut app = scanned(&fx, &ctx);
        app.set_uf_wanted(Downloads, pick(r"D:\Dl"));
        app.start_uf_apply(&ctx);
        assert!(app.pending_confirm.is_some(), "asks first");

        fx.fake_folders().put(Music, r"D:\Dl");
        app.request_uf_scan();
        run_until_uf_scanned(&mut app, &ctx);
        assert!(app.pending_confirm.is_some(), "still open");
        assert_eq!(
            app.uf_row_rule(Downloads),
            Some(UfRule::SameAsOther { other: Music })
        );
        let calls = fx.fake_folders().calls().len();

        app.resolve_confirm(&ctx, true);

        assert!(!app.is_busy());
        assert_eq!(app.last_notice(), app.tr.t("uf.apply_blocked_invalid"));
        assert_eq!(
            fx.fake_folders().calls().len(),
            calls,
            "the backend was called"
        );
        assert_eq!(fx.fake_folders().sets(), []);
        assert!(reg_files(&app).is_empty(), ".reg written");
        assert!(app.uf_pending.contains_key(&Downloads), "kept");
    }

    /// A scan finished behind the open question and dropped the only
    /// choice (Explorer made the same change): confirming says so.
    #[test]
    fn confirming_with_every_choice_dropped_by_a_rescan_says_nothing_to_apply() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_folders().add_dir(r"D:\Dl");
        let mut app = scanned(&fx, &ctx);
        app.set_uf_wanted(Downloads, pick(r"D:\Dl"));
        app.start_uf_apply(&ctx);
        assert!(app.pending_confirm.is_some(), "asks first");

        fx.fake_folders().put(Downloads, r"D:\Dl");
        app.request_uf_scan();
        run_until_uf_scanned(&mut app, &ctx);
        assert!(app.uf_changes().is_empty(), "the rescan keeps a choice");
        let calls = fx.fake_folders().calls().len();

        app.resolve_confirm(&ctx, true);

        assert!(!app.is_busy());
        assert_eq!(app.last_notice(), app.tr.t("uf.nothing_to_apply"));
        assert_eq!(
            fx.fake_folders().calls().len(),
            calls,
            "the backend was called"
        );
        assert_eq!(fx.fake_folders().sets(), []);
        assert!(reg_files(&app).is_empty(), ".reg written");
        assert!(app.history.is_empty(), "history written");
    }

    #[test]
    fn a_partial_apply_keeps_only_the_failed_choice() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let fake = fx.fake_folders();
        fake.add_dir(r"D:\Desk");
        fake.add_dir(r"D:\M");
        let mut app = scanned(&fx, &ctx);
        app.set_language("fr");
        app.set_uf_wanted(Desktop, pick(r"D:\Desk"));
        app.set_uf_wanted(Music, pick(r"D:\M"));
        fake.fail_set(Desktop);

        apply_confirmed(&mut app, &ctx);

        assert_eq!(fake.sets(), [(Music, r"D:\M".to_string())]);
        let kept: Vec<_> = app.uf_pending.keys().copied().collect();
        assert_eq!(kept, [Desktop]);
        let refused = UfFailure::SetFailed {
            id: Desktop,
            code: FAKE_ERROR.code,
        };
        let french = messages::uf_failure(app.tr, &refused);
        assert_ne!(french, messages::uf_failure(Tr::english(), &refused));
        assert!(app.last_notice().contains(&french), "{}", app.last_notice());
        let (module, action, errors) = last_entry(&app);
        assert_eq!((module, action), ("User folders", "Apply"));
        assert_eq!(errors, [english_issue(&UfIssue::Failure(refused))]);

        run_until_uf_scanned(&mut app, &ctx);
        let kept: Vec<_> = app.uf_pending.keys().copied().collect();
        assert_eq!(kept, [Desktop], "the next scan keeps it too");
    }

    /// Review Focus 4: Music and Videos traded places; each original is
    /// the other's live folder, so neither can go back first.
    #[test]
    fn a_swap_back_takes_two_restores() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let fake = fx.fake_folders();
        let (music, videos) = (r"C:\Users\Demo\Music", r"C:\Users\Demo\Videos");
        fake.put(Music, videos);
        fake.put(Videos, music);
        let mut app = fx.app(&ctx);
        app.uf_store.record_first(USER, "music", "x", music.into());
        app.uf_store
            .record_first(USER, "videos", "x", videos.into());
        app.request_uf_scan();
        run_until_uf_scanned(&mut app, &ctx);

        app.request_restore_user_folders(vec!["music".into(), "videos".into()]);
        let confirm = app.pending_confirm.clone().expect("asks first");
        let tr = app.tr;
        for (id, other) in [(Music, Videos), (Videos, Music)] {
            let (id, other) = (messages::uf_title(tr, id), messages::uf_title(tr, other));
            let why = tr.t_args("uf.confirm.restore_blocked", &[&id, &other]);
            assert!(confirm.message.contains(&why), "{}", confirm.message);
        }
        app.resolve_confirm(&ctx, true);
        assert!(app.is_busy(), "{}", app.last_notice());
        run_until_idle(&mut app, &ctx);

        assert_eq!(fake.sets(), []);
        let invalid = |id, other| {
            english_issue(&UfIssue::Problem(UfProblem::Invalid {
                id,
                rule: UfRule::SameAsOther { other },
            }))
        };
        let (module, action, errors) = last_entry(&app);
        assert_eq!((module, action), ("User folders", "Restore"));
        assert_eq!(errors, [invalid(Music, Videos), invalid(Videos, Music)]);
        assert!(app.uf_store.has_backup(USER, "music"));
        assert!(app.uf_store.has_backup(USER, "videos"));

        // The way out: Videos somewhere else first, then each one back.
        run_until_uf_scanned(&mut app, &ctx);
        fake.add_dir(r"D:\Tmp");
        app.set_uf_wanted(Videos, pick(r"D:\Tmp"));
        apply_confirmed(&mut app, &ctx);
        for key in ["music", "videos"] {
            run_until_uf_scanned(&mut app, &ctx);
            app.request_restore_user_folders(vec![key.into()]);
            app.resolve_confirm(&ctx, true);
            assert!(app.is_busy(), "{}", app.last_notice());
            run_until_idle(&mut app, &ctx);
            let (_, action, errors) = last_entry(&app);
            assert_eq!(action, "Restore");
            assert!(errors.is_empty(), "{key}: {errors:?}");
        }
        assert_eq!(fake.value(Music), music);
        assert_eq!(fake.value(Videos), videos);
        assert!(app.uf_store.own_backups(USER).is_empty(), "store not empty");
    }

    #[test]
    fn an_unreadable_store_blocks_apply_and_restore() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_folders().add_dir(r"D:\Dl");
        let mut app = scanned(&fx, &ctx);
        app.set_uf_wanted(Downloads, pick(r"D:\Dl"));
        assert_eq!(app.uf_pending_count(), 1);
        app.uf_store_error = Some(corrupt("user-folders-backups.json", "bad json"));
        assert!(app.uf_blocked_reason().is_some());
        let calls = fx.fake_folders().calls().len();

        app.start_uf_apply(&ctx);
        assert!(!app.is_busy());
        assert!(app.pending_confirm.is_none(), "asked anyway");
        assert!(
            app.last_notice().starts_with("Changes are blocked"),
            "{}",
            app.last_notice()
        );

        app.notify(ToastKind::Info, "marker");
        app.run_uf_apply(&ctx);
        assert!(!app.is_busy());
        assert!(app.last_notice().starts_with("Changes are blocked"));

        app.notify(ToastKind::Info, "marker");
        app.start_uf_restore(&ctx, vec!["downloads".into()]);
        assert!(!app.is_busy());
        assert!(
            app.last_notice().starts_with("Changes are blocked"),
            "{}",
            app.last_notice()
        );
        assert_eq!(
            fx.fake_folders().calls().len(),
            calls,
            "the backend was called"
        );
        assert!(!app.env.uf_store_path.exists(), "store written");
        assert!(reg_files(&app).is_empty(), ".reg written");

        // The same apply runs once the store is readable again.
        app.uf_store_error = None;
        apply_confirmed(&mut app, &ctx);
        assert_eq!(fx.fake_folders().value(Downloads), r"D:\Dl");
    }

    #[test]
    fn a_restore_as_the_wrong_account_is_refused() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_folders().add_dir(r"D:\Dl");
        let mut app = scanned(&fx, &ctx);
        app.set_uf_wanted(Downloads, pick(r"D:\Dl"));
        apply_confirmed(&mut app, &ctx);
        assert_eq!(fx.fake_folders().value(Downloads), r"D:\Dl");
        fx.set_account(AccountCheck::Different {
            process: "PC\\Admin".into(),
            session: "PC\\Ana".into(),
        });
        let sets = fx.fake_folders().sets().len();

        app.start_uf_restore(&ctx, vec!["downloads".into()]);
        assert!(app.is_busy(), "{}", app.last_notice());
        run_until_idle(&mut app, &ctx);

        assert_eq!(fx.fake_folders().value(Downloads), r"D:\Dl");
        assert_eq!(fx.fake_folders().sets().len(), sets, "a SET was made");
        assert!(app.uf_store.has_backup(USER, "downloads"));
        let (module, action, errors) = last_entry(&app);
        assert_eq!((module, action), ("User folders", "Restore"));
        assert!(
            errors.iter().any(|e| e.contains("runs as PC\\Admin")),
            "{errors:?}"
        );
    }

    #[test]
    fn a_panicking_user_folders_job_is_logged_and_reloads_the_store() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_folders().add_dir(r"D:\Dl");
        let mut app = scanned(&fx, &ctx);
        app.uf_store_error = Some(corrupt("user-folders-backups.json", "sentinel"));
        app.set_uf_wanted(Downloads, pick(r"D:\Dl"));
        let calls = fx.fake_folders().calls().len();
        app.job = Some(RunningJob::UserFolders {
            job: BackgroundJob::spawn(
                "Changing user folders",
                || {},
                |_| -> UfOutcome { panic!("boom") },
            ),
            restore: false,
        });
        run_until_idle(&mut app, &ctx);
        assert_eq!(app.uf_store_error, None);
        // The folders may have changed: they are read again.
        run_until_uf_scanned(&mut app, &ctx);
        assert!(fx.fake_folders().calls().len() > calls, "no rescan");
        assert_eq!(app.uf_pending_count(), 1);
        let (module, action, _) = last_entry(&app);
        assert_eq!((module, action), ("User folders", "Apply"));
        assert!(app.last_notice().contains("failed unexpectedly"));
    }

    #[test]
    fn the_user_folders_jobs_have_their_texts() {
        let tr = Tr::english();
        for restore in [false, true] {
            let job = RunningJob::UserFolders {
                job: BackgroundJob::spawn(
                    "x",
                    || {},
                    move |_| UfOutcome {
                        report: UfReport::default(),
                        store: UfBackupStore::default(),
                        restored: restore,
                    },
                ),
                restore,
            };
            for key in [job.title_key(), job.name_key()] {
                assert!(key.contains("user_folders"), "{key}");
                assert_ne!(tr.t(key), key);
            }
            let action = if restore { "Restore" } else { "Apply" };
            assert_eq!(job.history_label(), Some(("User folders", action)));
        }
    }
}

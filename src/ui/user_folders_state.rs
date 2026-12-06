//! User folders: the background scan, the folder choices not applied yet,
//! the row locks and the page's own check of each choice (`pending_rules`,
//! for display only: the engine stays the authority). Apply and Restore are
//! in `user_folders_jobs`, their questions in `user_folders_confirm`.

use super::{kit, WinTuneApp};
use crate::i18n::messages;
use crate::tasks::{BackgroundJob, JobPoll};
use crate::user_folders::{
    load_uf_store, pending_rules, resolve_pending, restore_blocker, same_path, scan_user_folders,
    PathFacts, PathKind, UfBackupStore, UfChange, UfChoice, UfId, UfPending, UfProblem, UfRule,
    UfScan,
};
use eframe::egui;
use std::path::PathBuf;

pub(super) type UfScanJob = BackgroundJob<UfScan>;

impl WinTuneApp {
    pub(super) fn reload_uf_store(&mut self) {
        match load_uf_store(&self.env.uf_store_path) {
            Ok(store) => {
                self.uf_store = store;
                self.uf_store_error = None;
            }
            Err(e) => {
                self.uf_store = UfBackupStore::default();
                let text = messages::load_error(self.tr, &e);
                self.notify(kit::ToastKind::Error, text);
                self.uf_store_error = Some(e);
            }
        }
    }

    /// Schedules a scan; it starts as soon as no job is running.
    pub(super) fn request_uf_scan(&mut self) {
        self.uf_scan_needed = true;
    }

    /// Called every frame: collects a finished scan and starts a pending one.
    /// The last result stays shown while the next scan runs. Every
    /// known-folder call of a scan runs on its thread.
    pub(super) fn pump_uf_scan(&mut self, ctx: &egui::Context) {
        if let Some(job) = self.uf_scan_job.as_mut() {
            match job.poll() {
                JobPoll::Running => return,
                JobPoll::Finished(scan) => self.adopt_uf_scan(scan),
                JobPoll::Panicked(msg) => {
                    let text = self.tr.t_args("uf.scan_failed", &[&msg]);
                    self.notify(kit::ToastKind::Error, text);
                }
            }
            self.uf_scan_job = None;
        }

        // Reading while a job writes would show transient paths.
        if !self.uf_scan_needed || self.is_busy() {
            return;
        }
        self.uf_scan_needed = false;

        let env = self.env.clone();
        let store = self.uf_store.clone();
        let user = self.env.user_label.clone();
        let repaint_ctx = ctx.clone();
        self.uf_scan_job = Some(BackgroundJob::spawn(
            "Reading the user folders",
            move || repaint_ctx.request_repaint(),
            move |_| scan_user_folders(&*env.folders, &store, &user, &*env.input_account),
        ));
    }

    /// Takes a finished scan (spec 5.10, the Accessibility keys R6 pattern):
    /// a choice on a row it locks goes, a Windows default is read again
    /// from it, and a picked folder the live path already matches goes. A
    /// pick keeps the probe made when it was picked.
    fn adopt_uf_scan(&mut self, scan: UfScan) {
        self.uf_scan = Some(scan);
        let pending = std::mem::take(&mut self.uf_pending);
        for (id, p) in pending {
            if let Some(kept) = self.uf_choice_after_scan(id, p) {
                self.uf_pending.insert(id, kept);
            }
        }
    }

    fn uf_choice_after_scan(&self, id: UfId, p: UfPending) -> Option<UfPending> {
        if self.uf_row_locked(id) {
            return None;
        }
        let scan = self.uf_scan.as_ref()?;
        match p.choice {
            // Never probes: the scan probed the default.
            UfChoice::WindowsDefault => {
                let folders = &self.env.folders;
                resolve_pending(scan, id, UfChoice::WindowsDefault, &|path| {
                    folders.probe(path)
                })
            }
            UfChoice::Folder(_) => {
                let live = scan.live(id);
                let reached = matches!((&p.target, live), (Ok(t), Some(l)) if same_path(t, l));
                (!reached).then_some(p)
            }
        }
    }

    /// Why no folder can change, as the page's banner says it: the policy
    /// forbids it, or it could not be read (spec 5.9). `None` before the
    /// first scan.
    pub(super) fn uf_policy_text(&self) -> Option<String> {
        let problem = match &self.uf_scan.as_ref()?.policy {
            Ok(p) if p.personal_dir_change_disabled => UfProblem::PolicyBlocked,
            Ok(_) => return None,
            Err(e) => UfProblem::PolicyUnknown(e.code),
        };
        Some(messages::uf_problem(self.tr, &problem))
    }

    /// Whether the row takes no choice: not read yet, its path unreadable,
    /// managed by OneDrive or on a network location, or every row under the
    /// policy. The engine would refuse such a choice before naming the
    /// lock, so the page never records one.
    pub(super) fn uf_row_locked(&self, id: UfId) -> bool {
        let Some(scan) = self.uf_scan.as_ref() else {
            return true;
        };
        scan.read_error(id).is_some() || scan.lock(id).is_some() || self.uf_policy_text().is_some()
    }

    /// The path the row shows and its probe: the accepted target of a
    /// pending choice, the text of a refused pick (never probed), else the
    /// live path and the scan's probe of it.
    fn uf_shown_facts(&self, id: UfId) -> Option<(String, Option<&PathFacts>)> {
        match self.uf_pending.get(&id) {
            Some(UfPending {
                target: Ok(target),
                facts,
                ..
            }) => Some((target.clone(), facts.as_ref())),
            Some(UfPending {
                choice: UfChoice::Folder(raw),
                ..
            }) => Some((raw.clone(), None)),
            _ => {
                let scan = self.uf_scan.as_ref()?;
                let facts = scan.folders.get(&id)?.live_facts.as_ref();
                Some((scan.live(id)?.to_string(), facts))
            }
        }
    }

    /// The path the row shows: the pending target, the raw text of a
    /// refused pick, else the live path. `None` when none is known.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "first used by the User folders page (Task 5)")
    )]
    pub(super) fn uf_shown(&self, id: UfId) -> Option<String> {
        self.uf_shown_facts(id).map(|(path, _)| path)
    }

    /// Whether the shown path is an existing directory (the picker opens
    /// there).
    pub(super) fn uf_shown_is_dir(&self, id: UfId) -> bool {
        self.uf_shown_facts(id)
            .and_then(|(_, facts)| facts)
            .is_some_and(|f| f.kind == PathKind::Dir)
    }

    /// Records a choice; one that changes nothing removes the pending entry.
    /// Nothing happens on a locked row (before the first scan included). A
    /// picked folder is probed here, on the UI thread (spec 5.10).
    pub(super) fn set_uf_wanted(&mut self, id: UfId, choice: UfChoice) {
        if self.uf_row_locked(id) {
            return;
        }
        let Some(scan) = self.uf_scan.as_ref() else {
            return;
        };
        let folders = &self.env.folders;
        let resolved = resolve_pending(scan, id, choice, &|path| folders.probe(path));
        match resolved {
            None => {
                self.uf_pending.remove(&id);
            }
            Some(p) => {
                self.uf_pending.insert(id, p);
            }
        }
    }

    /// "Change…": the picker opens at the shown folder when it exists; a
    /// cancel changes nothing. Never on a locked row.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "first used by the User folders page (Task 5)")
    )]
    pub(super) fn pick_uf_folder(&mut self, id: UfId) {
        if self.uf_row_locked(id) {
            return;
        }
        let start = self
            .uf_shown_is_dir(id)
            .then(|| self.uf_shown_facts(id))
            .flatten()
            .map(|(path, _)| PathBuf::from(path));
        if let Some(folder) = (self.env.pick_folder)(start.as_deref()) {
            let raw = folder.to_string_lossy().into_owned();
            self.set_uf_wanted(id, UfChoice::Folder(raw));
        }
    }

    /// The rule the pending choice of `id` breaks, as Apply would report
    /// it; `None` without a pending choice or when it may be written.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "first used by the User folders page (Task 5)")
    )]
    pub(super) fn uf_row_rule(&self, id: UfId) -> Option<UfRule> {
        let scan = self.uf_scan.as_ref()?;
        pending_rules(scan, &self.uf_pending).get(&id).copied()
    }

    /// Whether any pending choice breaks a rule: Apply is refused.
    pub(super) fn uf_any_invalid(&self) -> bool {
        self.uf_scan
            .as_ref()
            .is_some_and(|scan| !pending_rules(scan, &self.uf_pending).is_empty())
    }

    /// What would stop restoring `id` alone: another folder in the way of
    /// this user's saved original (spec 5.8 step 3, ruling R11).
    pub(super) fn uf_restore_blocker(&self, id: UfId) -> Option<UfRule> {
        let scan = self.uf_scan.as_ref()?;
        let original = self.uf_store.original(&self.env.user_label, id.key())?;
        restore_blocker(scan, id, original)
    }

    /// The changes Apply writes, in catalog order: each pending choice of
    /// an unlocked row with an accepted target, a pick as its accepted form
    /// (ruling R1). Empty before the first scan, while WinTune runs as
    /// another account than the session's, and under the policy.
    pub(super) fn uf_changes(&self) -> Vec<UfChange> {
        let Some(scan) = self.uf_scan.as_ref() else {
            return Vec::new();
        };
        if !scan.account_ok() || self.uf_policy_text().is_some() {
            return Vec::new();
        }
        self.uf_pending
            .iter()
            .filter(|&(&id, _)| !self.uf_row_locked(id))
            .filter_map(|(&id, p)| {
                let target = p.target.as_ref().ok()?;
                let choice = match p.choice {
                    UfChoice::WindowsDefault => UfChoice::WindowsDefault,
                    UfChoice::Folder(_) => UfChoice::Folder(target.clone()),
                };
                Some(UfChange { id, choice })
            })
            .collect()
    }

    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "first used by the User folders page (Task 5)")
    )]
    pub(super) fn uf_pending_count(&self) -> usize {
        self.uf_changes().len()
    }

    /// "Discard": forgets the pending choices.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "first used by the User folders page (Task 5)")
    )]
    pub(super) fn discard_uf_changes(&mut self) {
        self.uf_pending.clear();
    }

    /// How the UI names a saved folder (as in History's saved originals):
    /// its title, else the raw key of a folder this version does not know.
    pub(super) fn uf_slot_name(&self, key: &str) -> String {
        match UfId::from_key(key) {
            Some(id) => messages::uf_title(self.tr, id),
            None => key.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::super::WinTuneApp;
    use crate::i18n::messages;
    use crate::mouse_keyboard::AccountCheck;
    use crate::tasks::BackgroundJob;
    use crate::user_folders::UfId::*;
    use crate::user_folders::{
        FoldersApi, PathFacts, PathKind, PolicyState, UfCall, UfChange, UfChoice, UfId, UfPending,
        UfProblem, UfRule, UfScan, FAKE_ERROR,
    };
    use eframe::egui::{self, RawInput};
    use std::path::PathBuf;

    fn scanned(fx: &TempIcons, ctx: &egui::Context) -> WinTuneApp {
        let mut app = fx.app(ctx);
        rescan(&mut app, ctx);
        app
    }

    fn rescan(app: &mut WinTuneApp, ctx: &egui::Context) {
        app.request_uf_scan();
        run_until_uf_scanned(app, ctx);
    }

    fn pick(path: &str) -> UfChoice {
        UfChoice::Folder(path.into())
    }

    fn picked(path: &str) -> Option<PathBuf> {
        Some(PathBuf::from(path))
    }

    #[test]
    fn the_scan_runs_in_background_and_waits_for_jobs() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        assert!(app.uf_scan.is_none());
        let release = hold_job(&mut app);

        app.request_uf_scan();
        frame(&mut app, &ctx, RawInput::default());
        assert!(app.uf_scan_job.is_none(), "scan started during a job");
        assert!(app.uf_scan_needed);
        assert_eq!(fx.fake_folders().calls(), [], "read during a job");

        release.send(()).unwrap();
        run_until_idle(&mut app, &ctx);
        run_until_uf_scanned(&mut app, &ctx);
        let scan = app.uf_scan.as_ref().expect("scanned");
        assert!(scan.account_ok());
        let calls = fx.fake_folders().calls();
        let gets: Vec<UfCall> = calls
            .iter()
            .filter(|c| matches!(c, UfCall::Get(_)))
            .cloned()
            .collect();
        assert_eq!(gets, UfId::ALL.map(UfCall::Get).to_vec(), "one GET each");
        assert!(
            !calls
                .iter()
                .any(|c| matches!(c, UfCall::Set(..) | UfCall::Create(_))),
            "a scan never writes: {calls:?}"
        );
    }

    #[test]
    fn a_panicking_scan_is_a_toast() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        app.uf_scan_job = Some(BackgroundJob::spawn(
            "Reading the user folders",
            || {},
            |_| -> UfScan { panic!("boom") },
        ));
        run_until_uf_scanned(&mut app, &ctx);
        assert!(
            app.last_notice()
                .starts_with("Could not read the folder locations: "),
            "{}",
            app.last_notice()
        );
        assert!(app.uf_scan.is_none());
    }

    /// Review Focus 2: the picker's answer is the folder's own location (in
    /// another case, with a trailing `\`) or nothing.
    #[test]
    fn picking_the_current_folder_or_cancelling_is_not_a_change() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = scanned(&fx, &ctx);
        let calls = fx.fake_folders().calls().len();

        fx.set_picked(picked(r"c:\users\demo\DOWNLOADS\"));
        app.pick_uf_folder(Downloads);
        assert!(app.uf_pending.is_empty(), "{:?}", app.uf_pending);

        fx.set_picked(None);
        app.pick_uf_folder(Downloads);
        assert!(app.uf_pending.is_empty(), "{:?}", app.uf_pending);
        assert_eq!(app.uf_pending_count(), 0);
        assert_eq!(fx.fake_folders().calls().len(), calls, "a probe was added");

        fx.fake_folders().add_dir(r"D:\Dl");
        fx.set_picked(picked(r"D:\Dl"));
        app.pick_uf_folder(Downloads);
        let pending = app.uf_pending.get(&Downloads).expect("pending");
        assert_eq!(pending.target, Ok(r"D:\Dl".to_string()));
        assert_eq!(
            fx.fake_folders().calls()[calls..],
            [UfCall::Probe(r"D:\Dl".into())],
            "the picked folder is probed once"
        );
        assert_eq!(app.uf_pending_count(), 1);
        let live = picked(r"C:\Users\Demo\Downloads");
        assert_eq!(fx.pick_starts(), [live.clone(), live.clone(), live]);

        // The picker opens where the row now points; a cancel keeps it.
        fx.set_picked(None);
        app.pick_uf_folder(Downloads);
        assert_eq!(fx.pick_starts().last(), Some(&picked(r"D:\Dl")));
        assert!(app.uf_pending.contains_key(&Downloads));
    }

    #[test]
    fn an_invalid_pick_shows_its_rule() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = scanned(&fx, &ctx);
        let usb = PathFacts {
            kind: PathKind::NotProbed,
            drive: 2,
            volume_root: None,
            final_path: None,
        };
        fx.fake_folders().put_facts(r"F:\X", usb);
        assert!(!app.uf_any_invalid());

        fx.set_picked(picked(r"F:\X"));
        app.pick_uf_folder(Downloads);
        assert_eq!(app.uf_row_rule(Downloads), Some(UfRule::NotFixedDrive));
        assert_eq!(app.uf_row_rule(Documents), None);
        assert!(app.uf_any_invalid());
        assert_eq!(app.uf_shown(Downloads).as_deref(), Some(r"F:\X"));
        assert!(!app.uf_shown_is_dir(Downloads));

        // A form the rules refuse is shown as typed, never probed.
        let calls = fx.fake_folders().calls().len();
        app.set_uf_wanted(Music, pick(r"\\srv\m"));
        assert_eq!(app.uf_row_rule(Music), Some(UfRule::NetworkPath));
        assert_eq!(app.uf_shown(Music).as_deref(), Some(r"\\srv\m"));
        assert_eq!(fx.fake_folders().calls().len(), calls, "probed");
        assert_eq!(
            app.uf_changes(),
            [UfChange {
                id: Downloads,
                choice: pick(r"F:\X")
            }],
            "only an accepted form can be written"
        );

        // A folder that is not a directory opens the picker nowhere.
        fx.set_picked(None);
        app.pick_uf_folder(Downloads);
        assert_eq!(fx.pick_starts().last(), Some(&None));
        assert!(app.uf_shown_is_dir(Documents));
    }

    #[test]
    fn a_locked_row_takes_no_choice() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let fake = fx.fake_folders();
        let mut places = fake.places().unwrap();
        places.onedrive = vec![r"C:\Users\Demo\OneDrive".into()];
        fake.set_places(Ok(places));
        let in_onedrive = r"C:\Users\Demo\OneDrive\Pictures";
        fake.add_dir(in_onedrive);
        fake.put(Pictures, in_onedrive);
        fake.add_dir(r"D:\P");
        let mut app = fx.app(&ctx);

        app.set_uf_wanted(Music, pick(r"D:\P"));
        assert!(app.uf_pending.is_empty(), "before any scan");
        assert!(app.uf_row_locked(Music), "not read yet");

        rescan(&mut app, &ctx);
        assert!(app.uf_row_locked(Pictures));
        assert!(!app.uf_row_locked(Music));
        app.set_uf_wanted(Pictures, pick(r"D:\P"));
        fx.set_picked(picked(r"D:\P"));
        app.pick_uf_folder(Pictures);
        assert!(app.uf_pending.is_empty(), "{:?}", app.uf_pending);
        assert_eq!(fx.pick_starts(), [], "the picker opened on a locked row");

        // A policy locks every row: the choices go.
        app.set_uf_wanted(Music, pick(r"D:\P"));
        assert_eq!(app.uf_pending.len(), 1);
        assert_eq!(app.uf_policy_text(), None);
        let disabled = PolicyState {
            personal_dir_change_disabled: true,
            ..PolicyState::default()
        };
        fake.set_policy(Ok(disabled));
        rescan(&mut app, &ctx);
        let tr = app.tr;
        assert_eq!(
            app.uf_policy_text(),
            Some(messages::uf_problem(tr, &UfProblem::PolicyBlocked))
        );
        assert!(app.uf_row_locked(Music));
        assert!(app.uf_pending.is_empty(), "{:?}", app.uf_pending);
        assert_eq!(app.uf_changes(), []);
        app.set_uf_wanted(Music, pick(r"D:\P"));
        assert!(app.uf_pending.is_empty());

        fake.set_policy(Err(FAKE_ERROR));
        rescan(&mut app, &ctx);
        let unknown = UfProblem::PolicyUnknown(FAKE_ERROR.code);
        assert_eq!(
            app.uf_policy_text(),
            Some(messages::uf_problem(tr, &unknown))
        );
        assert!(app.uf_row_locked(Music));
    }

    #[test]
    fn a_scan_drops_choices_it_locks_or_already_matches() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let fake = fx.fake_folders();
        for dir in [r"D:\M", r"D:\V", r"D:\Docs", r"D:\Desk", r"D:\Dl"] {
            fake.add_dir(dir);
        }
        fake.put(Desktop, r"D:\Desk");
        fake.put(Downloads, r"D:\Dl");
        let mut app = scanned(&fx, &ctx);
        app.set_uf_wanted(Music, pick(r"D:\M"));
        app.set_uf_wanted(Videos, pick(r"D:\V"));
        app.set_uf_wanted(Documents, pick(r"D:\Docs"));
        app.set_uf_wanted(Desktop, UfChoice::WindowsDefault);
        app.set_uf_wanted(Downloads, UfChoice::WindowsDefault);
        assert_eq!(app.uf_pending.len(), 5);

        // Changed outside WinTune: Music already there, Videos now on the
        // network, Desktop back at its default, Downloads' default moved.
        fake.put(Music, r"D:\M");
        fake.put(Videos, r"\\srv\v");
        fake.put(Desktop, r"C:\Users\Demo\Desktop");
        fake.add_dir(r"C:\Users\Demo\Dl2");
        fake.put_default(Downloads, r"C:\Users\Demo\Dl2");
        rescan(&mut app, &ctx);

        let kept: Vec<UfId> = app.uf_pending.keys().copied().collect();
        assert_eq!(kept, [Documents, Downloads]);
        assert!(app.uf_row_locked(Videos));
        let downloads = &app.uf_pending[&Downloads];
        assert_eq!(downloads.choice, UfChoice::WindowsDefault);
        assert_eq!(
            downloads.target,
            Ok(r"C:\Users\Demo\Dl2".to_string()),
            "re-read from the new scan"
        );
        assert_eq!(
            app.uf_pending[&Documents].facts.as_ref().map(|f| f.kind),
            Some(PathKind::Dir),
            "the pick's probe is kept"
        );
    }

    #[test]
    fn changes_are_empty_before_the_first_scan_and_for_the_wrong_account() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_folders().add_dir(r"D:\Docs");
        fx.fake_folders().add_dir(r"D:\M");
        let mut app = fx.app(&ctx);
        app.uf_pending.insert(
            Documents,
            UfPending {
                choice: pick(r"D:\Docs"),
                target: Ok(r"D:\Docs".into()),
                facts: Some(fx.fake_folders().probe(r"D:\Docs")),
            },
        );
        assert_eq!(app.uf_changes(), []);
        assert_eq!(app.uf_pending_count(), 0);

        rescan(&mut app, &ctx);
        app.set_uf_wanted(Music, pick("d:/M/"));
        assert_eq!(
            app.uf_changes(),
            [
                UfChange {
                    id: Documents,
                    choice: pick(r"D:\Docs")
                },
                UfChange {
                    id: Music,
                    choice: pick(r"D:\M")
                },
            ],
            "in catalog order, as the accepted form"
        );
        assert_eq!(app.uf_pending_count(), 2);

        fx.set_account(AccountCheck::Different {
            process: "PC\\Admin".into(),
            session: "PC\\Ana".into(),
        });
        rescan(&mut app, &ctx);
        assert_eq!(app.uf_changes(), []);
        assert_eq!(app.uf_pending_count(), 0);
        assert_eq!(app.uf_pending.len(), 2, "the choices are kept");

        app.discard_uf_changes();
        assert!(app.uf_pending.is_empty());
    }

    #[test]
    fn a_slot_is_named_by_its_title_or_its_raw_key() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        let mut app = fx.app(&ctx);
        assert_eq!(app.uf_slot_name("music"), "Music");
        assert_eq!(app.uf_slot_name("zzz"), "zzz");
        app.set_language("fr");
        assert_eq!(app.uf_slot_name("downloads"), "Téléchargements");
    }

    #[test]
    fn the_restore_blocker_reads_this_users_original() {
        let fx = TempIcons::new(&[]);
        let ctx = egui::Context::default();
        fx.fake_folders().put(Videos, r"D:\Old");
        let mut app = scanned(&fx, &ctx);
        assert_eq!(app.uf_restore_blocker(Music), None, "no snapshot");
        app.uf_store
            .record_first("OTHER\\user", "music", "x", r"D:\Old".into());
        assert_eq!(app.uf_restore_blocker(Music), None, "another user's");
        app.uf_store
            .record_first("TEST\\user", "music", "x", r"D:\Old".into());
        assert_eq!(
            app.uf_restore_blocker(Music),
            Some(UfRule::SameAsOther { other: Videos })
        );
    }
}

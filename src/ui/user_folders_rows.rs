//! The rows of the User folders page, without drawing: the `…` menu of
//! each folder with why an entry is disabled, what an entry does, and the
//! note under a row (spec 5.12). The page itself is `user_folders_tab.rs`.

use super::user_folders_confirm::other_of;
use super::WinTuneApp;
use crate::i18n::messages;
use crate::user_folders::{same_path, PathKind, UfChoice, UfId, UfLock, UfProblem, UfRead};
use std::path::Path;

/// An entry of a row's `…` menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum UfMenuAction {
    RestoreOriginal,
    WindowsDefault,
    OpenFolder,
    OpenOldFolder,
}

impl WinTuneApp {
    /// The read error of the live path of `id`, as the page words it.
    pub(super) fn uf_unreadable(&self, id: UfId) -> Option<String> {
        let error = self.uf_scan.as_ref()?.read_error(id)?;
        let problem = UfProblem::Unreadable {
            what: UfRead::Folder(id),
            code: error.code,
        };
        Some(messages::uf_problem(self.tr, &problem))
    }

    /// Whether the live folder of `id` is gone (the scan's probe).
    pub(super) fn uf_live_missing(&self, id: UfId) -> bool {
        self.uf_scan
            .as_ref()
            .and_then(|scan| scan.folders.get(&id)?.live_facts.as_ref())
            .is_some_and(|f| f.kind == PathKind::Missing)
    }

    /// The `…` menu of `id`, in order, each entry with its label and why it
    /// is disabled; `control` is `uf_control_disabled_reason` of this frame.
    /// "Restore original" and "Open old folder" only with a snapshot.
    pub(super) fn uf_menu(
        &self,
        id: UfId,
        control: Option<&str>,
    ) -> Vec<(UfMenuAction, String, Option<String>)> {
        let tr = self.tr;
        let Some(scan) = self.uf_scan.as_ref() else {
            return Vec::new();
        };
        let control = || control.map(str::to_string);
        let has_original = self
            .uf_store
            .original(&self.env.user_label, id.key())
            .is_some();
        let original_gone = !scan
            .folders
            .get(&id)
            .and_then(|f| f.original_facts.as_ref())
            .is_some_and(|f| f.kind == PathKind::Dir);
        let original_missing = || original_gone.then(|| tr.t("uf.original_missing"));
        let mut menu = Vec::new();
        if has_original {
            let why = control().or_else(original_missing).or_else(|| {
                let other = other_of(self.uf_restore_blocker(id)?)?;
                let other = messages::uf_title(tr, other);
                Some(tr.t_args("uf.restore_blocked", &[&other]))
            });
            menu.push((
                UfMenuAction::RestoreOriginal,
                tr.t("tweaks.restore_original"),
                why,
            ));
        }

        // Spec 5.7: compared with the shown path; a default folder that is
        // gone stays offered while nothing is pending (plan call 5).
        let default = scan.default(id);
        let unknown = tr.t("uf.unknown_location");
        let label = tr.t_args("uf.windows_default", &[&default.unwrap_or(&unknown)]);
        let waived = !self.uf_pending.contains_key(&id) && self.uf_live_missing(id);
        let why = control()
            .or_else(|| {
                let code = scan.default_error(id)?.code;
                let what = UfRead::Default(id);
                Some(messages::uf_problem(
                    tr,
                    &UfProblem::Unreadable { what, code },
                ))
            })
            .or_else(|| {
                let shown = self.uf_shown(id);
                let same = matches!((&shown, default), (Some(s), Some(d)) if same_path(s, d));
                (same && !waived).then(|| tr.t("uf.default_same"))
            });
        menu.push((UfMenuAction::WindowsDefault, label, why));

        let why = self
            .uf_unreadable(id)
            .or_else(|| self.uf_live_missing(id).then(|| tr.t("uf.pill.missing")));
        menu.push((UfMenuAction::OpenFolder, tr.t("uf.open_folder"), why));
        if has_original {
            menu.push((
                UfMenuAction::OpenOldFolder,
                tr.t("uf.open_old_folder"),
                original_missing(),
            ));
        }
        menu
    }

    /// Runs a `…` menu entry of `id`.
    pub(super) fn uf_menu_action(&mut self, id: UfId, action: UfMenuAction) {
        let original = || self.uf_store.original(&self.env.user_label, id.key());
        match action {
            UfMenuAction::RestoreOriginal => {
                self.request_restore_user_folders(vec![id.key().to_string()]);
            }
            UfMenuAction::WindowsDefault => self.set_uf_wanted(id, UfChoice::WindowsDefault),
            UfMenuAction::OpenFolder => {
                if let Some(live) = self.uf_scan.as_ref().and_then(|scan| scan.live(id)) {
                    (self.env.open_folder)(Path::new(live));
                }
            }
            UfMenuAction::OpenOldFolder => {
                if let Some(path) = original() {
                    (self.env.open_folder)(Path::new(path));
                }
            }
        }
    }

    /// The note under a row, the first that applies (plan call 12): how to
    /// move a folder OneDrive or a network holds; "Now: {live}" while a
    /// choice is pending, with the rule it breaks; the missing folder; or
    /// that files stay in the old folder once the row left its original.
    pub(super) fn uf_row_note(&self, id: UfId) -> Option<String> {
        let tr = self.tr;
        let scan = self.uf_scan.as_ref()?;
        match scan.lock(id) {
            Some(UfLock::OneDrive { by_policy: false }) => return Some(tr.t("uf.note.onedrive")),
            Some(UfLock::Network) => return Some(tr.t("uf.note.network")),
            _ => {}
        }
        let live = scan.live(id);
        if self.uf_pending.contains_key(&id) {
            let unknown = tr.t("uf.unknown_location");
            let mut note = tr.t_args("uf.now", &[&live.unwrap_or(&unknown)]);
            if let Some(rule) = self.uf_row_rule(id) {
                note.push_str(" · ");
                note.push_str(&messages::uf_rule(tr, rule));
            }
            return Some(note);
        }
        if self.uf_live_missing(id) {
            let title = messages::uf_title(tr, id);
            return Some(tr.t_args("uf.note.missing", &[&title]));
        }
        let original = self.uf_store.original(&self.env.user_label, id.key())?;
        let moved = live.is_some_and(|live| !same_path(original, live));
        moved.then(|| tr.t("uf.files_stay"))
    }
}

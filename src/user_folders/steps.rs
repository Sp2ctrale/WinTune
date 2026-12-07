//! The steps Apply (spec 5.5) and Restore (spec 5.8) share: the options and
//! the report, the account and policy gate, the fresh reads and probes, one
//! SET with its readback, and the forget-and-save that ends both.

use super::{
    account_problem, english_issue, normalize_path, same_path, save_uf_store, FoldersApi,
    PathFacts, Places, PolicyState, UfBackupStore, UfFailure, UfId, UfIssue, UfLock, UfProblem,
    UfRead,
};
use crate::associations::OperationReport;
use crate::backups::RegTarget;
use crate::sysparams::AccountCheck;
use std::collections::BTreeMap;
use std::path::PathBuf;

pub struct UfOptions<'a> {
    /// Key of this user's snapshots in the store.
    pub user: String,
    pub store_path: PathBuf,
    pub reg_backup_dir: PathBuf,
    /// Where the `.reg` net reads `User Shell Folders` (read only).
    pub reg_source: &'a RegTarget,
    pub account: &'a dyn Fn() -> AccountCheck,
    pub progress: &'a dyn Fn(usize, usize, &str),
}

/// `report.errors[i]` is `english_issue(&issues[i])`, one line per issue and
/// nothing else; `report.succeeded` holds one `"{title}: {old} → {new}"`
/// line per folder whose readback matched, and `done` those ids.
#[derive(Debug, Default)]
pub struct UfReport {
    pub report: OperationReport,
    pub issues: Vec<UfIssue>,
    pub done: Vec<UfId>,
}

impl UfReport {
    pub(super) fn push(&mut self, issue: UfIssue) {
        self.report.errors.push(english_issue(&issue));
        self.issues.push(issue);
    }

    pub(super) fn problem(&mut self, problem: UfProblem) {
        self.push(UfIssue::Problem(problem));
    }

    pub(super) fn failure(&mut self, failure: UfFailure) {
        self.push(UfIssue::Failure(failure));
    }
}

/// The probe of `path`'s accepted form, or `None` when `normalize_path`
/// refuses it (spec 5.4: `probe` never sees a UNC or device path).
pub(super) fn probe_if_local(api: &dyn FoldersApi, path: &str) -> Option<PathFacts> {
    normalize_path(path).ok().map(|p| api.probe(&p))
}

/// The probe of each of the six live paths, in catalog order (ruling R2,
/// widened to the untouched folders): the overlap rules then see the
/// directory behind a junction of a folder that is not touched. A path
/// `normalize_path` refuses (a UNC path) gets no entry.
pub(super) fn probe_live(
    api: &dyn FoldersApi,
    live: &BTreeMap<UfId, String>,
) -> BTreeMap<UfId, PathFacts> {
    live.iter()
        .filter_map(|(&id, path)| probe_if_local(api, path).map(|facts| (id, facts)))
        .collect()
}

/// The problem a locked row reports.
pub(super) fn lock_problem(id: UfId, lock: UfLock) -> UfProblem {
    match lock {
        UfLock::OneDrive { by_policy } => UfProblem::ManagedByOneDrive { id, by_policy },
        UfLock::Network => UfProblem::ManagedNetwork { id },
    }
}

/// The account, before any call, then the policy (spec 5.5 steps 1-2,
/// 5.8 step 1). `None` when either refuses (the problem is in `out`).
pub(super) fn gate(
    api: &dyn FoldersApi,
    opts: &UfOptions,
    out: &mut UfReport,
) -> Option<PolicyState> {
    if let Some(p) = account_problem(&(opts.account)()) {
        out.problem(p);
        return None;
    }
    match api.policy() {
        Err(e) => out.problem(UfProblem::PolicyUnknown(e.code)),
        Ok(p) if p.personal_dir_change_disabled => out.problem(UfProblem::PolicyBlocked),
        Ok(p) => return Some(p),
    }
    None
}

/// `get` of all six folders, then `places()`. Every failure is reported
/// (`Unreadable`); `None` when any read failed, else all six paths.
pub(super) fn read_live(
    api: &dyn FoldersApi,
    out: &mut UfReport,
) -> Option<(BTreeMap<UfId, String>, Places)> {
    let mut live = BTreeMap::new();
    for id in UfId::ALL {
        match api.get(id) {
            Ok(path) => {
                live.insert(id, path);
            }
            Err(e) => out.problem(UfProblem::Unreadable {
                what: UfRead::Folder(id),
                code: e.code,
            }),
        }
    }
    let places = match api.places() {
        Ok(places) => Some(places),
        Err(e) => {
            out.problem(UfProblem::Unreadable {
                what: UfRead::Places,
                code: e.code,
            });
            None
        }
    };
    places
        .filter(|_| live.len() == UfId::ALL.len())
        .map(|places| (live, places))
}

/// What one SET plus its readback left behind.
pub(super) enum Written {
    /// The SET was refused: the path is still the one read before.
    Refused,
    /// The SET returned `Ok` but the readback failed: the path is unknown.
    Unknown,
    /// The SET returned `Ok` and this was read back (a mismatch is already
    /// reported).
    Read(String),
}

impl Written {
    /// The folder's path after the write, `live` being the path read
    /// before it; `None` when unknown, so the snapshot stays.
    pub(super) fn after(self, live: &str) -> Option<String> {
        match self {
            Written::Refused => Some(live.to_string()),
            Written::Unknown => None,
            Written::Read(read) => Some(read),
        }
    }
}

/// SET `to`; when `create`, the create GET (spec 5.7); then `get` as the
/// readback, compared by key. Each failure goes to `out`; a match adds `id`
/// to `done` and the line `"{title}: {from} → {to}"`. A failed create does
/// not stop the readback (the redirect stays).
pub(super) fn write_and_read_back(
    api: &dyn FoldersApi,
    id: UfId,
    from: &str,
    to: &str,
    create: bool,
    out: &mut UfReport,
) -> Written {
    if let Err(e) = api.set(id, to) {
        out.failure(UfFailure::SetFailed { id, code: e.code });
        return Written::Refused;
    }
    if create {
        if let Err(e) = api.create_current(id) {
            out.failure(UfFailure::NotCreated { id, code: e.code });
        }
    }
    match api.get(id) {
        Err(e) => {
            out.failure(UfFailure::Unverified { id, code: e.code });
            Written::Unknown
        }
        Ok(read) => {
            if same_path(&read, to) {
                out.done.push(id);
                out.report
                    .succeeded
                    .push(format!("{}: {from} → {to}", id.english_title()));
            } else {
                out.failure(UfFailure::Mismatch {
                    id,
                    wanted: to.to_string(),
                    read: read.clone(),
                });
            }
            Written::Read(read)
        }
    }
}

/// Forgets each snapshot whose folder is back at its original (by key),
/// then saves the store when it differs from `saved` (`StoreNotSaved`).
pub(super) fn forget_and_save(
    store: &mut UfBackupStore,
    saved: &UfBackupStore,
    after: &[(UfId, String)],
    opts: &UfOptions,
    out: &mut UfReport,
) {
    let user = opts.user.as_str();
    for (id, path) in after {
        if store
            .original(user, id.key())
            .is_some_and(|original| same_path(original, path))
        {
            store.forget(user, id.key());
        }
    }
    if store != saved {
        if let Err(e) = save_uf_store(store, &opts.store_path) {
            out.failure(UfFailure::StoreNotSaved(e));
        }
    }
}

//! Scan (spec 5.10) and Apply (spec 5.5). Apply's order: account, policy,
//! fresh reads and probes, validation and locks, snapshot on first touch,
//! store then `.reg`, then per folder in catalog order SET (and create for
//! a Windows default) with readback, then forget. Nothing is written before
//! the store and the `.reg` are saved; every failure after that is reported
//! and the next folder is still written. No notification (spec 3.8).
//! Restore reuses the `pub(super)` steps.

use super::{
    account_problem, check_target, english_issue, export_user_folders, final_forms, lock_of,
    normalize_path, same_path, save_uf_store, FoldersApi, PathFacts, PathKind, Places, PolicyState,
    UfBackupStore, UfChange, UfChoice, UfContext, UfFailure, UfId, UfIssue, UfLock, UfProblem,
    UfRead,
};
use crate::associations::OperationReport;
use crate::backups::RegTarget;
use crate::clock;
use crate::sysparams::{AccountCheck, ApiError};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// One folder as the scan read it. A path `normalize_path` refuses (a UNC
/// path, for example) is never probed: its facts are `None`.
#[derive(Debug, Clone, PartialEq)]
pub struct UfFolderScan {
    pub live: Result<String, ApiError>,
    pub default: Result<String, ApiError>,
    pub live_facts: Option<PathFacts>,
    pub default_facts: Option<PathFacts>,
    /// The probe of the stored original, when a snapshot exists.
    pub original_facts: Option<PathFacts>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UfScan {
    pub folders: BTreeMap<UfId, UfFolderScan>,
    pub places: Result<Places, ApiError>,
    pub policy: Result<PolicyState, ApiError>,
    pub account: AccountCheck,
}

impl UfScan {
    pub fn live(&self, id: UfId) -> Option<&str> {
        self.folders.get(&id)?.live.as_deref().ok()
    }

    pub fn default(&self, id: UfId) -> Option<&str> {
        self.folders.get(&id)?.default.as_deref().ok()
    }

    pub fn read_error(&self, id: UfId) -> Option<ApiError> {
        self.folders.get(&id)?.live.as_ref().err().copied()
    }

    pub fn default_error(&self, id: UfId) -> Option<ApiError> {
        self.folders.get(&id)?.default.as_ref().err().copied()
    }

    /// The row's lock (spec 5.9), when the live path, the places and the
    /// policy were read; `None` otherwise.
    pub fn lock(&self, id: UfId) -> Option<UfLock> {
        let folder = self.folders.get(&id)?;
        let live = folder.live.as_deref().ok()?;
        let places = self.places.as_ref().ok()?;
        let policy = self.policy.as_ref().ok()?;
        lock_of(id, live, folder.live_facts.as_ref(), places, policy)
    }

    pub fn account_ok(&self) -> bool {
        self.account == AccountCheck::Same
    }
}

/// Per folder in catalog order `get`, `get_default`, then the probes of the
/// live path, the default and the stored original (each only when
/// `normalize_path` accepts it); then `places()`, `policy()` and the
/// account. Never a SET, never a create.
pub fn scan_user_folders(
    api: &dyn FoldersApi,
    store: &UfBackupStore,
    user: &str,
    account: &dyn Fn() -> AccountCheck,
) -> UfScan {
    let mut folders = BTreeMap::new();
    for id in UfId::ALL {
        let live = api.get(id);
        let default = api.get_default(id);
        let probe = |path: Option<&str>| path.and_then(|p| probe_if_local(api, p));
        let live_facts = probe(live.as_deref().ok());
        let default_facts = probe(default.as_deref().ok());
        let original_facts = probe(store.original(user, id.key()).map(String::as_str));
        folders.insert(
            id,
            UfFolderScan {
                live,
                default,
                live_facts,
                default_facts,
                original_facts,
            },
        );
    }
    UfScan {
        folders,
        places: api.places(),
        policy: api.policy(),
        account: account(),
    }
}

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

/// A resolved choice: the accepted form to write.
struct Target {
    path: String,
    /// The Windows default (spec 5.7): `Missing` is waived and the folder
    /// is created after the SET.
    is_default: bool,
}

/// Step 3's `get_default` of each touched id and the resolution of its
/// choice to an accepted form; a target same as the live path is dropped,
/// except a Windows default whose folder is missing: it is written and
/// created again (spec 5.10, "Windows default stays available").
fn resolve(
    api: &dyn FoldersApi,
    wanted: &BTreeMap<UfId, &UfChoice>,
    live: &BTreeMap<UfId, String>,
    out: &mut UfReport,
) -> BTreeMap<UfId, Target> {
    let mut targets = BTreeMap::new();
    for (&id, choice) in wanted {
        // Ruling R4: a failed default refuses only a Windows default.
        let default = api.get_default(id);
        let target = match choice {
            UfChoice::Folder(raw) => normalize_path(raw).map(|path| Target {
                is_default: default.as_deref().is_ok_and(|d| same_path(&path, d)),
                path,
            }),
            UfChoice::WindowsDefault => match &default {
                Err(e) => {
                    out.problem(UfProblem::Unreadable {
                        what: UfRead::Default(id),
                        code: e.code,
                    });
                    continue;
                }
                Ok(d) => normalize_path(d).map(|path| Target {
                    path,
                    is_default: true,
                }),
            },
        };
        match target {
            Err(rule) => out.problem(UfProblem::Invalid { id, rule }),
            Ok(t) if live.get(&id).is_some_and(|l| same_path(&t.path, l)) => {
                let recreate = matches!(choice, UfChoice::WindowsDefault)
                    && api.probe(&t.path).kind == PathKind::Missing;
                if recreate {
                    targets.insert(id, t);
                }
            }
            Ok(t) => {
                targets.insert(id, t);
            }
        }
    }
    targets
}

/// Step 6: the store, then the `.reg` net. On a failure the store is put
/// back as `before` (in memory, and in its file after a failed `.reg`) and
/// `NotSaved` is reported; `false` then.
fn save_store_and_reg(
    store: &mut UfBackupStore,
    before: UfBackupStore,
    opts: &UfOptions,
    out: &mut UfReport,
) -> bool {
    if let Err(e) = save_uf_store(store, &opts.store_path) {
        *store = before;
        out.problem(UfProblem::NotSaved(e));
        return false;
    }
    match export_user_folders(opts.reg_source, &opts.reg_backup_dir) {
        Ok(file) => {
            out.report.reg_backup_file = Some(file);
            true
        }
        Err(e) => {
            *store = before;
            let why = match save_uf_store(store, &opts.store_path) {
                Ok(()) => e,
                Err(back) => {
                    format!("{e}; the saved originals could not be put back either: {back}")
                }
            };
            out.problem(UfProblem::NotSaved(why));
            false
        }
    }
}

/// Applies `changes` in the order of spec 5.5. Every refusal before the
/// first SET leaves the folders, the store (file and memory) and the `.reg`
/// folder as they were. A later change of the same id replaces an earlier
/// one; no change, no call.
pub fn apply_user_folders(
    api: &dyn FoldersApi,
    store: &mut UfBackupStore,
    changes: &[UfChange],
    opts: &UfOptions,
) -> UfReport {
    let mut out = UfReport::default();
    // Keyed by id: catalog order, and the last change of an id wins.
    let wanted: BTreeMap<UfId, &UfChoice> = changes.iter().map(|c| (c.id, &c.choice)).collect();
    if wanted.is_empty() {
        return out;
    }

    // 1-2. Account, then policy.
    let Some(policy) = gate(api, opts, &mut out) else {
        return out;
    };

    // 3. Fresh reads, the targets, then the probes (ruling R2).
    let Some((live, places)) = read_live(api, &mut out) else {
        return out;
    };
    let targets = resolve(api, &wanted, &live, &mut out);
    if !out.issues.is_empty() || targets.is_empty() {
        return out;
    }
    let mut live_facts = BTreeMap::new();
    let mut facts = BTreeMap::new();
    for (&id, t) in &targets {
        if let Some(f) = live.get(&id).and_then(|l| probe_if_local(api, l)) {
            live_facts.insert(id, f);
        }
        facts.insert(id, api.probe(&t.path));
    }

    // 4. Locks, then the rules; a locked id reports only its lock.
    let pending: BTreeMap<UfId, String> = targets
        .iter()
        .map(|(&id, t)| (id, t.path.clone()))
        .collect();
    let finals = final_forms(live_facts.iter().chain(&facts).map(|(&id, f)| (id, f)));
    let ctx = UfContext {
        live: &live,
        pending: &pending,
        finals: &finals,
        places: &places,
    };
    for (&id, t) in &targets {
        let live_path = live.get(&id).map_or("", String::as_str);
        if let Some(lock) = lock_of(id, live_path, live_facts.get(&id), &places, &policy) {
            out.problem(lock_problem(id, lock));
        } else if let Some(rule) = facts
            .get(&id)
            .and_then(|f| check_target(id, &t.path, f, t.is_default, &ctx))
        {
            out.problem(UfProblem::Invalid { id, rule });
        }
    }
    if !out.issues.is_empty() {
        return out;
    }

    // 5. Snapshot on first touch: the live path read in step 3.
    let before = store.clone();
    let timestamp = clock::now_local();
    for (&id, path) in live.iter().filter(|(id, _)| targets.contains_key(id)) {
        store.record_first(&opts.user, id.key(), &timestamp, path.clone());
    }

    // 6. Save the store, then the `.reg`; nothing is written otherwise.
    if !save_store_and_reg(store, before, opts, &mut out) {
        return out;
    }
    let saved = store.clone();

    // 7. Write in catalog order, each SET followed by its readback.
    let total = targets.len();
    let mut after = Vec::new();
    for (n, (&id, t)) in targets.iter().enumerate() {
        (opts.progress)(n, total, id.english_title());
        let from = live.get(&id).map_or("", String::as_str);
        let written = write_and_read_back(api, id, from, &t.path, t.is_default, &mut out);
        if let Some(path) = written.after(from) {
            after.push((id, path));
        }
    }

    // 8. Forget what is back at its original; save if that changed.
    forget_and_save(store, &saved, &after, opts, &mut out);
    (opts.progress)(total, total, "Apply finished");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::user_folders::fake::{FakeFolders, UfCall, FAKE_ERROR};
    use crate::user_folders::store::test_support::{fixture, store_path, Fixture, USER};
    use crate::user_folders::{
        load_uf_store, normalize_path, save_uf_store, PathKind, UfChoice, UfRead, UfRule,
    };
    use std::cell::RefCell;
    use UfId::*;

    const CODE: u32 = FAKE_ERROR.code;
    const DL: &str = r"C:\Users\Demo\Downloads";

    fn same() -> AccountCheck {
        AccountCheck::Same
    }

    fn pick(id: UfId, path: &str) -> UfChange {
        UfChange {
            id,
            choice: UfChoice::Folder(path.into()),
        }
    }

    fn windows_default(id: UfId) -> UfChange {
        UfChange {
            id,
            choice: UfChoice::WindowsDefault,
        }
    }

    fn problem(p: UfProblem) -> UfIssue {
        UfIssue::Problem(p)
    }

    fn failure(f: UfFailure) -> UfIssue {
        UfIssue::Failure(f)
    }

    fn invalid(id: UfId, rule: UfRule) -> UfIssue {
        problem(UfProblem::Invalid { id, rule })
    }

    fn assert_errors_match(r: &UfReport) {
        assert_eq!(r.report.errors.len(), r.issues.len(), "{:?}", r.issues);
        for (line, issue) in r.report.errors.iter().zip(&r.issues) {
            assert_eq!(line, &english_issue(issue));
        }
    }

    fn creates(calls: &[UfCall]) -> usize {
        calls
            .iter()
            .filter(|c| matches!(c, UfCall::Create(_)))
            .count()
    }

    /// Every SET (refused ones included) and every create.
    fn writes(fake: &FakeFolders) -> Vec<UfCall> {
        fake.calls()
            .into_iter()
            .filter(|c| matches!(c, UfCall::Set(..) | UfCall::Create(_)))
            .collect()
    }

    fn set_ids(fake: &FakeFolders) -> Vec<UfId> {
        fake.sets().into_iter().map(|(id, _)| id).collect()
    }

    fn path_facts(kind: PathKind, path: &str, final_path: Option<&str>) -> PathFacts {
        PathFacts {
            kind,
            drive: 3,
            volume_root: Some(format!("{}:\\", &path[..1])),
            final_path: final_path.map(String::from),
        }
    }

    /// The fake's seeded places, with one OneDrive folder.
    fn places_with_onedrive(onedrive: &str) -> Places {
        let mut places = FakeFolders::new().places().unwrap();
        places.onedrive = vec![onedrive.to_string()];
        places
    }

    /// Pictures kept in OneDrive (Known Folder Move).
    fn pictures_in_onedrive(fake: &FakeFolders) {
        fake.set_places(Ok(places_with_onedrive(r"C:\Users\Demo\OneDrive")));
        fake.put(Pictures, r"C:\Users\Demo\OneDrive\Pictures");
    }

    /// A fake, a sandbox, a store and the progress calls.
    struct H {
        f: Fixture,
        fake: FakeFolders,
        store: UfBackupStore,
        progress: RefCell<Vec<(usize, usize, String)>>,
    }

    impl H {
        fn new() -> Self {
            H {
                f: fixture(),
                fake: FakeFolders::new(),
                store: UfBackupStore::default(),
                progress: RefCell::new(Vec::new()),
            }
        }

        fn apply(&mut self, changes: &[UfChange]) -> UfReport {
            let progress = |i: usize, n: usize, title: &str| {
                self.progress.borrow_mut().push((i, n, title.to_string()))
            };
            let opts = UfOptions {
                user: USER.into(),
                store_path: store_path(&self.f),
                reg_backup_dir: self.f.reg_dir(),
                reg_source: &self.f.source,
                account: &same,
                progress: &progress,
            };
            let r = apply_user_folders(&self.fake, &mut self.store, changes, &opts);
            assert_errors_match(&r);
            r
        }

        fn original(&self, key: &str) -> Option<&str> {
            self.store.original(USER, key).map(String::as_str)
        }

        /// The store as its file holds it.
        fn on_disk(&self) -> UfBackupStore {
            load_uf_store(&store_path(&self.f)).unwrap()
        }

        /// Downloads already moved to `D:\Downloads`, so its Windows
        /// default is a real change.
        fn downloads_moved(&self) {
            self.fake.put(Downloads, r"D:\Downloads");
            self.fake.add_dir(r"D:\Downloads");
        }
    }

    // ---- scan ----

    #[test]
    fn the_scan_reads_probes_and_never_writes() {
        let fake = FakeFolders::new();
        fake.fail_default(Music);
        fake.put(Pictures, r"\\srv\p");
        fake.add_dir(r"E:\OldDl");
        let mut store = UfBackupStore::default();
        store.record_first(USER, "downloads", "x", r"E:\OldDl".into());
        store.record_first(USER, "videos", "x", r"\\srv\v".into());

        let scan = scan_user_folders(&fake, &store, USER, &same);

        assert_eq!(scan.default_error(Music), Some(FAKE_ERROR));
        assert_eq!(scan.default(Music), None);
        assert_eq!(scan.live(Music), Some(r"C:\Users\Demo\Music"));
        assert_eq!(scan.read_error(Music), None);
        assert_eq!(scan.folders[&Music].default_facts, None);
        assert_eq!(scan.default(Desktop), Some(r"C:\Users\Demo\Desktop"));
        let desktop = &scan.folders[&Desktop];
        assert_eq!(
            desktop.live_facts.as_ref().map(|f| f.kind),
            Some(PathKind::Dir)
        );
        assert_eq!(
            desktop.default_facts.as_ref().map(|f| f.kind),
            Some(PathKind::Dir)
        );
        assert_eq!(desktop.original_facts, None);

        assert_eq!(scan.live(Pictures), Some(r"\\srv\p"));
        assert_eq!(scan.folders[&Pictures].live_facts, None);
        assert_eq!(scan.lock(Pictures), Some(UfLock::Network));
        assert_eq!(scan.lock(Music), None);

        let original = scan.folders[&Downloads].original_facts.as_ref();
        assert_eq!(original.map(|f| f.kind), Some(PathKind::Dir));
        assert_eq!(scan.folders[&Videos].original_facts, None, "UNC: no probe");

        assert!(scan.places.is_ok());
        assert_eq!(scan.policy, Ok(PolicyState::default()));
        assert!(scan.account_ok());

        let calls = fake.calls();
        assert!(!calls
            .iter()
            .any(|c| matches!(c, UfCall::Set(..) | UfCall::Create(_))));
        for call in &calls {
            if let UfCall::Probe(p) = call {
                assert!(normalize_path(p).is_ok(), "{p}");
            }
        }
        assert!(calls.contains(&UfCall::Probe(r"E:\OldDl".into())));
        assert_eq!(
            calls[..4],
            [
                UfCall::Get(Desktop),
                UfCall::GetDefault(Desktop),
                UfCall::Probe(r"C:\Users\Demo\Desktop".into()),
                UfCall::Probe(r"C:\Users\Demo\Desktop".into()),
            ]
        );
        assert_eq!(calls[calls.len() - 2..], [UfCall::Places, UfCall::Policy]);
    }

    #[test]
    fn the_scan_keeps_what_it_could_not_read() {
        let fake = FakeFolders::new();
        fake.fail_get(Videos);
        fake.set_places(Err(FAKE_ERROR));
        let different = || AccountCheck::Different {
            process: "a".into(),
            session: "b".into(),
        };

        let scan = scan_user_folders(&fake, &UfBackupStore::default(), USER, &different);

        assert_eq!(scan.read_error(Videos), Some(FAKE_ERROR));
        assert_eq!(scan.live(Videos), None);
        assert_eq!(scan.folders[&Videos].live_facts, None);
        assert_eq!(scan.places, Err(FAKE_ERROR));
        assert_eq!(scan.lock(Desktop), None, "no places, no lock");
        assert!(!scan.account_ok());
    }

    // ---- apply ----

    #[test]
    fn apply_snapshots_writes_and_reads_back() {
        let mut h = H::new();
        h.fake.add_dir(r"D:\Downloads");

        // A later change of an id replaces an earlier one.
        let r = h.apply(&[
            pick(Downloads, r"E:\Nope"),
            pick(Downloads, r"d:/Downloads/"),
        ]);

        assert_eq!(r.issues, []);
        assert_eq!(h.fake.sets(), [(Downloads, r"D:\Downloads".to_string())]);
        assert_eq!(h.fake.value(Downloads), r"D:\Downloads");
        assert_eq!(h.original("downloads"), Some(DL));
        assert_eq!(h.on_disk(), h.store);
        let reg = h.f.reg_files();
        assert_eq!(reg.len(), 1);
        assert_eq!(r.report.reg_backup_file.as_ref(), Some(&reg[0]));
        assert_eq!(r.done, [Downloads]);
        assert_eq!(
            r.report.succeeded,
            [r"Downloads: C:\Users\Demo\Downloads → D:\Downloads"]
        );
        assert_eq!(creates(&h.fake.calls()), 0);
        assert_eq!(
            *h.progress.borrow(),
            [
                (0, 1, "Downloads".to_string()),
                (1, 1, "Apply finished".to_string())
            ]
        );
    }

    #[test]
    fn no_change_makes_no_call() {
        let mut h = H::new();

        let r = h.apply(&[]);

        assert_eq!(r.issues, []);
        assert!(h.fake.calls().is_empty());
        assert!(h.f.reg_files().is_empty());
    }

    #[test]
    fn a_change_to_the_live_path_is_dropped() {
        let mut h = H::new();

        let r = h.apply(&[pick(Downloads, r"c:\users\demo\downloads\")]);

        assert_eq!(r.issues, []);
        assert!(r.done.is_empty());
        assert!(writes(&h.fake).is_empty());
        assert_eq!(h.store, UfBackupStore::default());
        assert!(!store_path(&h.f).exists());
        assert!(h.f.reg_files().is_empty());
    }

    enum Break {
        Nothing,
        StoreIsFolder,
        RegIsFile,
    }

    /// Applies `changes` on a fresh fake (with `D:\Downloads`, `D:\M` and
    /// `D:\Pics` as folders) set up by `setup`, and checks that exactly one
    /// issue came back and nothing was written: no SET, no create, the
    /// store (memory and file) as before, no `.reg`. The store starts with
    /// a saved original, so a refusal that cleared it would show.
    fn refused(
        setup: &dyn Fn(&FakeFolders),
        account: AccountCheck,
        changes: &[UfChange],
        brk: Break,
    ) -> (UfIssue, Vec<UfCall>) {
        let f = fixture();
        let fake = FakeFolders::new();
        for dir in [r"D:\Downloads", r"D:\M", r"D:\Pics"] {
            fake.add_dir(dir);
        }
        setup(&fake);
        let mut store = UfBackupStore::default();
        store.record_first(USER, "videos", "x", r"E:\OldVideos".into());
        save_uf_store(&store, &store_path(&f)).unwrap();
        let before = store.clone();
        let account = move || account.clone();
        let no_progress = |_: usize, _: usize, _: &str| {};
        let mut o = UfOptions {
            user: USER.into(),
            store_path: store_path(&f),
            reg_backup_dir: f.reg_dir(),
            reg_source: &f.source,
            account: &account,
            progress: &no_progress,
        };
        match brk {
            Break::Nothing => {}
            Break::StoreIsFolder => {
                let dir = f.tmp.join("store-folder");
                std::fs::create_dir_all(&dir).unwrap();
                o.store_path = dir;
            }
            Break::RegIsFile => {
                let file = f.tmp.join("a-file");
                std::fs::write(&file, "x").unwrap();
                o.reg_backup_dir = file;
            }
        }

        let r = apply_user_folders(&fake, &mut store, changes, &o);

        assert_errors_match(&r);
        assert_eq!(r.issues.len(), 1, "{:?}", r.issues);
        assert!(writes(&fake).is_empty(), "{:?}", fake.calls());
        assert!(r.done.is_empty());
        assert!(r.report.succeeded.is_empty());
        assert!(r.report.reg_backup_file.is_none());
        assert_eq!(store, before, "the store in memory is as before");
        assert_eq!(load_uf_store(&store_path(&f)).unwrap(), before);
        assert!(f.reg_files().is_empty());
        (r.issues[0].clone(), fake.calls())
    }

    #[test]
    fn every_refusal_writes_nothing() {
        let none = |_: &FakeFolders| {};
        let to_d = [pick(Downloads, r"D:\Downloads")];

        let different = AccountCheck::Different {
            process: "PC\\admin".into(),
            session: "PC\\me".into(),
        };
        let (issue, calls) = refused(&none, different, &to_d, Break::Nothing);
        assert_eq!(
            issue,
            problem(UfProblem::WrongAccount {
                process: "PC\\admin".into(),
                session: "PC\\me".into()
            })
        );
        assert!(calls.is_empty(), "{calls:?}");

        let unknown = AccountCheck::Unknown("why".into());
        let (issue, calls) = refused(&none, unknown, &to_d, Break::Nothing);
        assert_eq!(issue, problem(UfProblem::AccountUnknown("why".into())));
        assert!(calls.is_empty(), "{calls:?}");

        let blocked = |f: &FakeFolders| {
            f.set_policy(Ok(PolicyState {
                personal_dir_change_disabled: true,
                ..PolicyState::default()
            }))
        };
        let (issue, _) = refused(&blocked, same(), &to_d, Break::Nothing);
        assert_eq!(issue, problem(UfProblem::PolicyBlocked));

        let unreadable_policy = |f: &FakeFolders| f.set_policy(Err(FAKE_ERROR));
        let (issue, _) = refused(&unreadable_policy, same(), &to_d, Break::Nothing);
        assert_eq!(issue, problem(UfProblem::PolicyUnknown(0x8007_0005)));

        let (issue, _) = refused(&none, same(), &[pick(Downloads, "C:x")], Break::Nothing);
        assert_eq!(issue, invalid(Downloads, UfRule::NotAbsolute));

        let missing = [pick(Downloads, r"E:\Nope")];
        let (issue, _) = refused(&none, same(), &missing, Break::Nothing);
        assert_eq!(issue, invalid(Downloads, UfRule::Missing));

        let videos_unreadable = |f: &FakeFolders| f.fail_get(Videos);
        let (issue, _) = refused(&videos_unreadable, same(), &to_d, Break::Nothing);
        assert_eq!(
            issue,
            problem(UfProblem::Unreadable {
                what: UfRead::Folder(Videos),
                code: CODE
            })
        );

        let no_places = |f: &FakeFolders| f.set_places(Err(FAKE_ERROR));
        let (issue, _) = refused(&no_places, same(), &to_d, Break::Nothing);
        assert_eq!(
            issue,
            problem(UfProblem::Unreadable {
                what: UfRead::Places,
                code: CODE
            })
        );

        let pics = [pick(Pictures, r"D:\Pics")];
        let (issue, _) = refused(&pictures_in_onedrive, same(), &pics, Break::Nothing);
        assert_eq!(
            issue,
            problem(UfProblem::ManagedByOneDrive {
                id: Pictures,
                by_policy: false
            })
        );

        let music_on_network = |f: &FakeFolders| f.put(Music, r"\\srv\m");
        let (issue, calls) = refused(
            &music_on_network,
            same(),
            &[pick(Music, r"D:\M")],
            Break::Nothing,
        );
        assert_eq!(issue, problem(UfProblem::ManagedNetwork { id: Music }));
        assert!(!calls.contains(&UfCall::Probe(r"\\srv\m".into())));

        let (issue, _) = refused(&none, same(), &to_d, Break::StoreIsFolder);
        assert!(
            matches!(issue, UfIssue::Problem(UfProblem::NotSaved(_))),
            "{issue:?}"
        );

        let (issue, _) = refused(&none, same(), &to_d, Break::RegIsFile);
        assert!(
            matches!(issue, UfIssue::Problem(UfProblem::NotSaved(_))),
            "{issue:?}"
        );
    }

    #[test]
    fn writes_follow_catalog_order() {
        let mut h = H::new();
        for dir in [r"D:\V", r"D:\D", r"D:\M"] {
            h.fake.add_dir(dir);
        }

        let r = h.apply(&[
            pick(Videos, r"D:\V"),
            pick(Desktop, r"D:\D"),
            pick(Music, r"D:\M"),
        ]);

        assert_eq!(r.issues, []);
        assert_eq!(set_ids(&h.fake), [Desktop, Music, Videos]);
        assert_eq!(r.done, [Desktop, Music, Videos]);
        assert_eq!(
            *h.progress.borrow(),
            [
                (0, 3, "Desktop".to_string()),
                (1, 3, "Music".to_string()),
                (2, 3, "Videos".to_string()),
                (3, 3, "Apply finished".to_string()),
            ]
        );
    }

    /// Four changes: Desktop's SET is refused, Documents' readback fails,
    /// Windows keeps another path for Music, Videos goes through.
    fn four_changes_with_three_failures() -> (H, UfReport) {
        let mut h = H::new();
        for dir in [r"D:\D", r"D:\Docs", r"D:\M", r"D:\V"] {
            h.fake.add_dir(dir);
        }
        h.fake.fail_set(Desktop);
        h.fake.fail_readback(Documents);
        h.fake.keep_on_set(Music, r"D:\Other");
        let r = h.apply(&[
            pick(Desktop, r"D:\D"),
            pick(Documents, r"D:\Docs"),
            pick(Music, r"D:\M"),
            pick(Videos, r"D:\V"),
        ]);
        (h, r)
    }

    #[test]
    fn failures_are_reported_and_the_next_folder_is_still_written() {
        let (h, r) = four_changes_with_three_failures();

        assert_eq!(
            r.issues,
            [
                failure(UfFailure::SetFailed {
                    id: Desktop,
                    code: CODE
                }),
                failure(UfFailure::Unverified {
                    id: Documents,
                    code: CODE
                }),
                failure(UfFailure::Mismatch {
                    id: Music,
                    wanted: r"D:\M".into(),
                    read: r"D:\Other".into()
                }),
            ]
        );
        assert_eq!(r.done, [Videos]);
        assert_eq!(set_ids(&h.fake), [Documents, Music, Videos]);
        assert_eq!(r.report.succeeded, [r"Videos: C:\Users\Demo\Videos → D:\V"]);
        // The refused SET is back at its original: forgotten; an unknown
        // or another path keeps its snapshot.
        assert_eq!(h.original("desktop"), None);
        assert_eq!(h.original("documents"), Some(r"C:\Users\Demo\Documents"));
        assert_eq!(h.original("music"), Some(r"C:\Users\Demo\Music"));
        assert_eq!(h.original("videos"), Some(r"C:\Users\Demo\Videos"));
        assert_eq!(h.on_disk(), h.store);
    }

    #[test]
    fn english_lines_match_the_issues() {
        let (_h, r) = four_changes_with_three_failures();

        assert_eq!(r.issues.len(), 3);
        assert_eq!(r.report.errors.len(), 3);
        for (line, issue) in r.report.errors.iter().zip(&r.issues) {
            assert_eq!(line, &english_issue(issue));
        }
        assert_eq!(
            r.report.errors[2],
            r"Music: Windows kept D:\Other instead of D:\M"
        );
    }

    #[test]
    fn windows_default_creates_once_and_never_for_a_pick() {
        // The default, written with a trailing `\`, is missing.
        let mut h = H::new();
        h.downloads_moved();
        h.fake.put_default(Downloads, r"C:\Users\Demo\Downloads\");
        h.fake.put_facts(
            DL,
            PathFacts {
                kind: PathKind::Missing,
                drive: 3,
                volume_root: Some("C:\\".into()),
                final_path: None,
            },
        );

        let r = h.apply(&[windows_default(Downloads)]);

        assert_eq!(r.issues, []);
        let accepted = normalize_path(r"C:\Users\Demo\Downloads\").unwrap();
        assert_eq!(accepted, DL);
        assert_eq!(
            writes(&h.fake),
            [
                UfCall::Set(Downloads, accepted.clone()),
                UfCall::Create(Downloads)
            ]
        );
        assert_eq!(r.done, [Downloads]);
        assert_eq!(h.original("downloads"), Some(r"D:\Downloads"));

        // A picked folder is never created.
        let mut h = H::new();
        h.fake.add_dir(r"D:\X");
        let r = h.apply(&[pick(Downloads, r"D:\X")]);
        assert_eq!(r.issues, []);
        assert_eq!(creates(&h.fake.calls()), 0);

        // A failed create is reported, the readback still runs and the next
        // folder is still written.
        let mut h = H::new();
        h.downloads_moved();
        h.fake.add_dir(r"D:\M");
        h.fake.fail_create(Downloads);
        let r = h.apply(&[windows_default(Downloads), pick(Music, r"D:\M")]);
        assert_eq!(
            r.issues,
            [failure(UfFailure::NotCreated {
                id: Downloads,
                code: CODE
            })]
        );
        let calls = h.fake.calls();
        let at = calls
            .iter()
            .position(|c| *c == UfCall::Create(Downloads))
            .unwrap();
        assert_eq!(
            calls[at - 1..],
            [
                UfCall::Set(Downloads, DL.into()),
                UfCall::Create(Downloads),
                UfCall::Get(Downloads),
                UfCall::Set(Music, r"D:\M".into()),
                UfCall::Get(Music),
            ]
        );
        assert_eq!(r.done, [Downloads, Music]);
        assert_eq!(h.fake.value(Music), r"D:\M");
    }

    #[test]
    fn windows_default_recreates_a_deleted_default_folder() {
        // Downloads is at its default, and that folder was deleted.
        let mut h = H::new();
        h.fake
            .put_facts(DL, path_facts(PathKind::Missing, DL, None));

        let r = h.apply(&[windows_default(Downloads)]);

        assert_eq!(r.issues, []);
        let calls = h.fake.calls();
        let at = calls
            .iter()
            .position(|c| matches!(c, UfCall::Set(..)))
            .expect("a SET");
        assert_eq!(
            calls[at..],
            [
                UfCall::Set(Downloads, DL.into()),
                UfCall::Create(Downloads),
                UfCall::Get(Downloads),
            ]
        );
        assert_eq!(r.done, [Downloads]);
        assert_eq!(h.fake.probe(DL).kind, PathKind::Dir);
        assert_eq!(h.original("downloads"), None, "back at its original");
        assert_eq!(h.on_disk(), UfBackupStore::default());

        // The default exists: no change, no call.
        let mut h = H::new();
        let r = h.apply(&[windows_default(Downloads)]);
        assert_eq!(r.issues, []);
        assert!(writes(&h.fake).is_empty());
        assert!(h.f.reg_files().is_empty());

        // A picked folder equal to the missing live path stays no change.
        let mut h = H::new();
        h.fake
            .put_facts(DL, path_facts(PathKind::Missing, DL, None));
        let r = h.apply(&[pick(Downloads, DL)]);
        assert_eq!(r.issues, []);
        assert!(writes(&h.fake).is_empty());
    }

    #[test]
    fn a_pick_equal_to_the_default_is_a_default() {
        let mut h = H::new();
        h.downloads_moved();
        let r = h.apply(&[pick(Downloads, r"c:\users\demo\downloads")]);
        assert_eq!(r.issues, []);
        assert_eq!(
            writes(&h.fake),
            [
                UfCall::Set(Downloads, r"C:\users\demo\downloads".into()),
                UfCall::Create(Downloads)
            ]
        );

        // No default read: the same pick is a plain folder (it exists).
        let mut h = H::new();
        h.downloads_moved();
        h.fake.fail_default(Downloads);
        let r = h.apply(&[pick(Downloads, r"c:\users\demo\downloads")]);
        assert_eq!(r.issues, []);
        assert_eq!(
            writes(&h.fake),
            [UfCall::Set(Downloads, r"C:\users\demo\downloads".into())]
        );

        // ... but a Windows default cannot be resolved.
        let mut h = H::new();
        h.downloads_moved();
        h.fake.fail_default(Downloads);
        let r = h.apply(&[windows_default(Downloads)]);
        assert_eq!(
            r.issues,
            [problem(UfProblem::Unreadable {
                what: UfRead::Default(Downloads),
                code: CODE
            })]
        );
        assert!(writes(&h.fake).is_empty());
        assert!(h.f.reg_files().is_empty());
    }

    #[test]
    fn a_default_that_normalize_refuses_is_invalid() {
        let mut h = H::new();
        h.downloads_moved();
        h.fake.put_default(Downloads, r"\\srv\home\Downloads");

        let r = h.apply(&[windows_default(Downloads)]);

        assert_eq!(r.issues, [invalid(Downloads, UfRule::NetworkPath)]);
        assert!(writes(&h.fake).is_empty());
        assert!(!h
            .fake
            .calls()
            .contains(&UfCall::Probe(r"\\srv\home\Downloads".into())));
    }

    #[test]
    fn a_file_at_the_default_path_writes_nothing() {
        let mut h = H::new();
        h.downloads_moved();
        h.fake.put_facts(DL, path_facts(PathKind::NotDir, DL, None));

        let r = h.apply(&[windows_default(Downloads)]);

        assert_eq!(r.issues, [invalid(Downloads, UfRule::NotADirectory)]);
        assert!(writes(&h.fake).is_empty());
        assert_eq!(h.store, UfBackupStore::default());
        assert!(h.f.reg_files().is_empty());
    }

    #[test]
    fn a_locked_id_reports_only_its_lock() {
        let mut h = H::new();
        pictures_in_onedrive(&h.fake);
        let r = h.apply(&[pick(Pictures, r"E:\Nope")]);
        assert_eq!(
            r.issues,
            [problem(UfProblem::ManagedByOneDrive {
                id: Pictures,
                by_policy: false
            })]
        );

        let mut h = H::new();
        pictures_in_onedrive(&h.fake);
        h.fake.set_policy(Ok(PolicyState {
            kfm_block_opt_out: true,
            ..PolicyState::default()
        }));
        let r = h.apply(&[pick(Pictures, r"E:\Nope")]);
        assert_eq!(
            r.issues,
            [problem(UfProblem::ManagedByOneDrive {
                id: Pictures,
                by_policy: true
            })]
        );

        let mut h = H::new();
        h.fake.put(Music, r"\\srv\m");
        let r = h.apply(&[pick(Music, r"E:\Nope")]);
        assert_eq!(r.issues, [problem(UfProblem::ManagedNetwork { id: Music })]);

        // A mapped network drive: only the live probe tells.
        let mut h = H::new();
        h.fake.put(Music, r"Z:\Music");
        h.fake.put_facts(
            r"Z:\Music",
            PathFacts {
                drive: 4,
                ..path_facts(PathKind::Dir, r"Z:\Music", None)
            },
        );
        let r = h.apply(&[pick(Music, r"E:\Nope")]);
        assert_eq!(r.issues, [problem(UfProblem::ManagedNetwork { id: Music })]);
        assert!(writes(&h.fake).is_empty());
    }

    #[test]
    fn a_change_made_outside_after_the_scan_is_seen() {
        let mut h = H::new();
        h.fake.add_dir(r"D:\Target");
        let scan = scan_user_folders(&h.fake, &h.store, USER, &same);
        assert_eq!(scan.live(Music), Some(r"C:\Users\Demo\Music"));

        h.fake.put(Music, r"D:\Target");
        let r = h.apply(&[pick(Downloads, r"D:\Target")]);

        assert_eq!(
            r.issues,
            [invalid(Downloads, UfRule::SameAsOther { other: Music })]
        );
        assert!(writes(&h.fake).is_empty());
        assert!(h.f.reg_files().is_empty());
    }

    #[test]
    fn a_junction_is_written_as_picked() {
        let mut h = H::new();
        h.fake.put_facts(
            r"D:\Link",
            path_facts(PathKind::Dir, r"D:\Link", Some(r"\\?\D:\Data\Music")),
        );
        let r = h.apply(&[pick(Music, r"D:\Link")]);
        assert_eq!(r.issues, []);
        assert_eq!(h.fake.sets(), [(Music, r"D:\Link".to_string())]);
        assert_eq!(r.done, [Music]);

        let mut h = H::new();
        h.fake.put_facts(
            r"D:\Link",
            path_facts(PathKind::Dir, r"D:\Link", Some(r"\\?\C:\Program Files\X")),
        );
        let r = h.apply(&[pick(Music, r"D:\Link")]);
        assert_eq!(r.issues, [invalid(Music, UfRule::SystemLocation)]);
        assert!(writes(&h.fake).is_empty());
    }

    #[test]
    fn overlap_sees_the_other_folders_final_forms() {
        // Two junction names that lead to one directory.
        let mut h = H::new();
        for link in [r"D:\LinkA", r"D:\LinkB"] {
            h.fake
                .put_facts(link, path_facts(PathKind::Dir, link, Some(r"\\?\E:\Data")));
        }
        let r = h.apply(&[pick(Music, r"D:\LinkA"), pick(Downloads, r"D:\LinkB")]);
        assert_eq!(
            r.issues,
            [
                invalid(Downloads, UfRule::SameAsOther { other: Music }),
                invalid(Music, UfRule::SameAsOther { other: Downloads }),
            ]
        );
        assert!(writes(&h.fake).is_empty());

        // The real directory behind another touched folder's live junction.
        let mut h = H::new();
        h.fake.put(Music, r"D:\MLink");
        h.fake.put_facts(
            r"D:\MLink",
            path_facts(PathKind::Dir, r"D:\MLink", Some(r"\\?\E:\RealMusic")),
        );
        h.fake.add_dir(r"D:\NewM");
        h.fake.add_dir(r"E:\RealMusic");
        let r = h.apply(&[pick(Music, r"D:\NewM"), pick(Downloads, r"E:\RealMusic")]);
        assert_eq!(
            r.issues,
            [invalid(Downloads, UfRule::SameAsOther { other: Music })]
        );
        assert!(writes(&h.fake).is_empty());
    }

    #[test]
    fn the_readback_is_compared_by_key() {
        let mut h = H::new();
        h.fake.add_dir(r"D:\Downloads");
        h.fake.keep_on_set(Downloads, r"d:\downloads");

        let r = h.apply(&[pick(Downloads, r"D:\Downloads")]);

        assert_eq!(r.issues, []);
        assert_eq!(r.done, [Downloads]);
    }

    #[test]
    fn a_second_apply_keeps_the_first_snapshot() {
        let mut h = H::new();
        h.fake.add_dir(r"D:\A");
        h.fake.add_dir(r"D:\B");

        assert_eq!(h.apply(&[pick(Downloads, r"D:\A")]).issues, []);
        assert_eq!(h.apply(&[pick(Downloads, r"D:\B")]).issues, []);

        assert_eq!(h.fake.value(Downloads), r"D:\B");
        assert_eq!(h.original("downloads"), Some(DL));
        assert_eq!(h.on_disk(), h.store);
    }

    #[test]
    fn a_folder_back_at_its_original_is_forgotten() {
        let mut h = H::new();
        h.fake.add_dir(r"D:\X");
        assert_eq!(h.apply(&[pick(Downloads, r"D:\X")]).issues, []);
        assert_eq!(h.original("downloads"), Some(DL));

        let r = h.apply(&[windows_default(Downloads)]);

        assert_eq!(r.issues, []);
        assert_eq!(h.fake.value(Downloads), DL);
        assert_eq!(h.original("downloads"), None);
        assert_eq!(h.store, UfBackupStore::default());
        assert_eq!(h.on_disk(), UfBackupStore::default());
    }

    #[test]
    fn a_refused_set_forgets_the_snapshot_it_took() {
        let mut h = H::new();
        h.fake.add_dir(r"D:\X");
        h.fake.fail_set(Downloads);

        let r = h.apply(&[pick(Downloads, r"D:\X")]);

        assert_eq!(
            r.issues,
            [failure(UfFailure::SetFailed {
                id: Downloads,
                code: CODE
            })]
        );
        assert!(r.done.is_empty());
        assert_eq!(h.f.reg_files().len(), 1, "the net was taken first");
        assert_eq!(h.original("downloads"), None);
        assert_eq!(h.on_disk(), UfBackupStore::default());
    }
}

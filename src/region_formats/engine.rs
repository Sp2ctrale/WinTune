//! Scan, Apply and Restore. Apply follows spec 5.5 (account check, validate,
//! read, snapshot: store then `.reg`, write with readback, forget,
//! broadcast); Restore follows spec 5.6.

use super::{
    account_problem, check_pair, check_restore, check_value, export_international, save_rf_store,
    ApiError, RegionApi, RegionId, RegionOriginal, RfBackupStore, RfChange, RfFailure, RfIssue,
    RfProblem, RfRule, SYMBOL_PAIRS,
};
use crate::associations::OperationReport;
use crate::backups::RegTarget;
use crate::clock;
pub use crate::sysparams::AccountCheck;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// What a scan read: every format and its locale default (or their read
/// errors), the account check, the locale name and its display name.
#[derive(Debug, Clone, PartialEq)]
pub struct RfScan {
    pub values: BTreeMap<RegionId, Result<String, ApiError>>,
    pub defaults: BTreeMap<RegionId, Result<String, ApiError>>,
    pub account: AccountCheck,
    pub locale: Result<String, ApiError>,
    pub display_name: Result<String, ApiError>,
}

impl RfScan {
    pub fn live(&self, id: RegionId) -> Option<&str> {
        self.values.get(&id)?.as_deref().ok()
    }

    pub fn default(&self, id: RegionId) -> Option<&str> {
        self.defaults.get(&id)?.as_deref().ok()
    }

    pub fn read_error(&self, id: RegionId) -> Option<ApiError> {
        self.values.get(&id)?.as_ref().err().copied()
    }

    pub fn default_error(&self, id: RegionId) -> Option<ApiError> {
        self.defaults.get(&id)?.as_ref().err().copied()
    }

    pub fn locale_name(&self) -> Option<&str> {
        self.locale.as_deref().ok()
    }

    pub fn account_ok(&self) -> bool {
        self.account == AccountCheck::Same
    }
}

/// `get` then `get_default` per id in catalog order, then the locale name,
/// the display name and the account check. Never a SET.
pub fn scan_region_formats(api: &dyn RegionApi, account: &dyn Fn() -> AccountCheck) -> RfScan {
    let mut values = BTreeMap::new();
    let mut defaults = BTreeMap::new();
    for id in RegionId::ALL {
        values.insert(id, api.get(id));
        defaults.insert(id, api.get_default(id));
    }
    let locale = api.locale_name();
    let display_name = api.display_name();
    RfScan {
        values,
        defaults,
        account: account(),
        locale,
        display_name,
    }
}

pub struct RfOptions<'a> {
    /// Key of this user's snapshots in the store.
    pub user: String,
    pub store_path: PathBuf,
    pub reg_backup_dir: PathBuf,
    /// Where the `.reg` net reads `Control Panel\International` (read only).
    pub reg_source: &'a RegTarget,
    pub account: &'a dyn Fn() -> AccountCheck,
    /// Tells running programs the formats changed (`broadcast_intl`).
    pub notify: &'a dyn Fn(),
    pub progress: &'a dyn Fn(usize, usize, &str),
}

/// `report.errors[i]` is `english_issue(&issues[i])`, one line per issue and
/// nothing else; `report.succeeded` holds `RegionId::key` strings.
#[derive(Debug, Default)]
pub struct RfReport {
    pub report: OperationReport,
    pub issues: Vec<RfIssue>,
}

impl RfReport {
    fn push(&mut self, issue: RfIssue) {
        self.report.errors.push(english_issue(&issue));
        self.issues.push(issue);
    }

    fn problem(&mut self, problem: RfProblem) {
        self.push(RfIssue::Problem(problem));
    }

    fn failure(&mut self, failure: RfFailure) {
        self.push(RfIssue::Failure(failure));
    }
}

/// The English text of a rule, as the `rf.rule.*` strings word it
/// (pre-flight ruling P9: never the `Debug` form).
fn english_rule(rule: RfRule) -> String {
    match rule {
        RfRule::TooLong { max } => format!("At most {max} characters"),
        RfRule::Nul => "Contains a NUL character".to_string(),
        RfRule::Control => "Remove the control character".to_string(),
        RfRule::Empty => "Cannot be empty".to_string(),
        RfRule::Digit => "Cannot contain a digit".to_string(),
        RfRule::NotInRange => "Not a value Windows documents".to_string(),
        RfRule::SameSymbols => "The decimal and grouping symbols must differ".to_string(),
        RfRule::UnbalancedQuote => "A quoted text is not closed".to_string(),
        RfRule::Letter(c) => format!("Put {c} in single quotes to show it as text"),
        RfRule::NoDatePart => "Needs a day, month or year".to_string(),
        RfRule::NoHour => "Needs an hour (h or H)".to_string(),
        RfRule::Semicolon => "Only one pattern: remove the ;".to_string(),
    }
}

/// The English line for History and logs; the UI translates the enum.
pub fn english_issue(issue: &RfIssue) -> String {
    match issue {
        RfIssue::Problem(p) => match p {
            RfProblem::Invalid { id, rule } => format!("{}: {}", id.key(), english_rule(*rule)),
            RfProblem::UnknownSetting(key) => {
                format!("{key} is a format this version of WinTune does not know")
            }
            RfProblem::Unreadable { id, code } => format!(
                "{}: Windows could not read this format (error {code})",
                id.key()
            ),
            RfProblem::LocaleUnknown(code) => format!(
                "WinTune could not read your regional format (error {code}), so it changes nothing"
            ),
            RfProblem::LocaleChanged { scanned, now } => {
                format!("Your regional format changed from {scanned} to {now}; nothing was applied")
            }
            RfProblem::WrongAccount { process, session } => {
                format!("WinTune runs as {process}, but {session} is signed in")
            }
            RfProblem::AccountUnknown(why) => format!(
                "WinTune cannot tell which account is signed in ({why}), \
                 so it does not change region formats"
            ),
            RfProblem::NotSaved(why) => format!(
                "Nothing applied: the originals or the .reg backup could not be saved ({why})"
            ),
            RfProblem::NoOriginal(key) => format!("{key}: no original value is saved"),
        },
        RfIssue::Failure(f) => match f {
            RfFailure::SetFailed { id, code } => {
                format!("{}: Windows refused the change (error {code})", id.key())
            }
            RfFailure::Unverified { id, code } => format!(
                "{}: WinTune could not read the format back (error {code})",
                id.key()
            ),
            RfFailure::Mismatch { id, wanted, read } => {
                format!(
                    r#"{}: Windows kept "{read}" instead of "{wanted}""#,
                    id.key()
                )
            }
            RfFailure::StoreNotSaved(why) => {
                format!("The change was made, but the saved originals could not be updated: {why}")
            }
        },
    }
}

/// What one SET plus its readback left behind.
enum Written {
    /// The SET was refused: the live value is unchanged.
    Refused,
    /// The SET returned `Ok` but the readback failed: the live value is
    /// unknown, so the snapshot stays.
    Unknown,
    /// The SET returned `Ok` and this was read back (a mismatch is already
    /// reported).
    Read(String),
}

impl Written {
    fn set_ok(&self) -> bool {
        !matches!(self, Written::Refused)
    }
}

/// SET `value`, then GET it back, reporting a failure in `out`.
fn write_and_read_back(
    api: &dyn RegionApi,
    id: RegionId,
    value: &str,
    out: &mut RfReport,
) -> Written {
    if let Err(e) = api.set(id, value) {
        out.failure(RfFailure::SetFailed { id, code: e.code });
        return Written::Refused;
    }
    match api.get(id) {
        Err(e) => {
            out.failure(RfFailure::Unverified { id, code: e.code });
            Written::Unknown
        }
        Ok(read) => {
            if read != value {
                out.failure(RfFailure::Mismatch {
                    id,
                    wanted: value.to_string(),
                    read: read.clone(),
                });
            }
            Written::Read(read)
        }
    }
}

/// Saves the store after the writes, when they changed it.
fn save_if_changed(
    store: &RfBackupStore,
    saved: &RfBackupStore,
    opts: &RfOptions,
    out: &mut RfReport,
) {
    if store != saved {
        if let Err(e) = save_rf_store(store, &opts.store_path) {
            out.failure(RfFailure::StoreNotSaved(e));
        }
    }
}

/// Applies `changes` in the order of spec 5.5. Every refusal before the
/// first SET leaves the formats, the store (file and memory) and the `.reg`
/// folder as they were. A later change of the same id replaces an earlier
/// one; no change, no call. `expected_locale` is the locale name the
/// changes were chosen under (`None` when unknown): another name read in
/// step 3 refuses the apply.
pub fn apply_region_formats(
    api: &dyn RegionApi,
    store: &mut RfBackupStore,
    changes: &[RfChange],
    expected_locale: Option<&str>,
    opts: &RfOptions,
) -> RfReport {
    let mut out = RfReport::default();
    let user = opts.user.as_str();

    // 1. The account, before any call.
    if let Some(p) = account_problem(&(opts.account)()) {
        out.problem(p);
        return out;
    }

    // 2. Validate every change as given; the pair rules wait for step 3.
    for c in changes {
        if let Some(rule) = check_value(c.id, &c.value) {
            out.problem(RfProblem::Invalid { id: c.id, rule });
        }
    }
    if !out.issues.is_empty() || changes.is_empty() {
        return out;
    }
    // Keyed by id, so catalog order and the last change of an id wins.
    let wanted: BTreeMap<RegionId, String> =
        changes.iter().map(|c| (c.id, c.value.clone())).collect();

    // 3. Read each touched id, the locale name, and the untouched side of a
    // symbol pair with one side touched; then check both pair rules on the
    // resulting values.
    let mut live: BTreeMap<RegionId, String> = BTreeMap::new();
    for &id in wanted.keys() {
        match api.get(id) {
            Ok(v) => {
                live.insert(id, v);
            }
            Err(e) => out.problem(RfProblem::Unreadable { id, code: e.code }),
        }
    }
    let locale = match api.locale_name() {
        Ok(name) => Some(name),
        Err(e) => {
            out.problem(RfProblem::LocaleUnknown(e.code));
            None
        }
    };
    let mut partners: BTreeMap<RegionId, String> = BTreeMap::new();
    for (a, b) in SYMBOL_PAIRS {
        let partner = match (wanted.contains_key(&a), wanted.contains_key(&b)) {
            (true, false) => b,
            (false, true) => a,
            _ => continue,
        };
        match api.get(partner) {
            Ok(v) => {
                partners.insert(partner, v);
            }
            Err(e) => out.problem(RfProblem::Unreadable {
                id: partner,
                code: e.code,
            }),
        }
    }
    // The values were chosen under the scan's regional format (ruling R2):
    // refuse when Windows now reports another one. An unknown side is left
    // alone, as the scan does.
    if let (Some(scanned), Some(now)) = (expected_locale, locale.as_deref()) {
        if scanned != now {
            out.problem(RfProblem::LocaleChanged {
                scanned: scanned.to_string(),
                now: now.to_string(),
            });
        }
    }
    if !out.issues.is_empty() {
        return out;
    }
    let locale = locale.unwrap_or_default();
    for (a, b) in SYMBOL_PAIRS {
        let resulting = |id| wanted.get(&id).or_else(|| partners.get(&id));
        let (Some(first), Some(second)) = (resulting(a), resulting(b)) else {
            continue; // Neither side is touched.
        };
        if let Some(rule) = check_pair(first, second) {
            let id = if wanted.contains_key(&a) { a } else { b };
            out.problem(RfProblem::Invalid { id, rule });
        }
    }
    if !out.issues.is_empty() {
        return out;
    }

    // 4. Snapshot on first touch: the value and the locale read in step 3.
    let before = store.clone();
    let timestamp = clock::now_local();
    for &id in wanted.keys() {
        let original = RegionOriginal {
            value: live[&id].clone(),
            locale: locale.clone(),
        };
        store.record_first(user, id.key(), &timestamp, original);
    }

    // 5. Save the store, then write the `.reg`.
    if let Err(e) = save_rf_store(store, &opts.store_path) {
        // Keep the store in memory as the file still is.
        *store = before;
        out.problem(RfProblem::NotSaved(e));
        return out;
    }
    match export_international(opts.reg_source, &opts.reg_backup_dir) {
        Ok(file) => out.report.reg_backup_file = Some(file),
        Err(e) => {
            // Nothing is applied: put the store back, in memory and in its
            // file; a failure of that save is part of the reason.
            *store = before;
            let why = match save_rf_store(store, &opts.store_path) {
                Ok(()) => e,
                Err(back) => {
                    format!("{e}; the saved originals could not be put back either: {back}")
                }
            };
            out.problem(RfProblem::NotSaved(why));
            return out;
        }
    }
    let saved = store.clone();

    // 6. Write in catalog order, each SET followed by its GET.
    let total = wanted.len();
    let mut any_set = false;
    let mut after: Vec<(RegionId, String)> = Vec::new();
    for (n, (&id, value)) in wanted.iter().enumerate() {
        (opts.progress)(n, total, &format!("Writing {}", id.key()));
        let written = write_and_read_back(api, id, value, &mut out);
        any_set |= written.set_ok();
        match written {
            Written::Read(read) => {
                if &read == value {
                    out.report.succeeded.push(id.key().to_string());
                }
                after.push((id, read));
            }
            // Ruling R6: a refused SET left the value read in step 3.
            Written::Refused => after.push((id, live[&id].clone())),
            // The live value is unknown: the snapshot stays.
            Written::Unknown => {}
        }
    }

    // 7. Forget each snapshot whose value is back at its original (the
    // value only, not the locale).
    for (id, value) in after {
        if store
            .original(user, id.key())
            .is_some_and(|o| o.value == value)
        {
            store.forget(user, id.key());
        }
    }
    save_if_changed(store, &saved, opts, &mut out);
    (opts.progress)(total, total, "Apply finished");

    // 8. Broadcast once when any SET returned `Ok`.
    if any_set {
        (opts.notify)();
    }
    out
}

/// Sets each id back to its stored original exactly (no check beyond NUL),
/// in catalog order, and forgets the snapshot when the readback matches.
/// An unknown id, an id without a snapshot and a stored NUL are reported
/// and skipped while the others are restored (rulings R5, R7); an id given
/// twice is written once. No `.reg`,
/// no locale read (pre-flight ruling P10).
pub fn restore_region_formats(
    api: &dyn RegionApi,
    store: &mut RfBackupStore,
    ids: &[String],
    opts: &RfOptions,
) -> RfReport {
    let mut out = RfReport::default();
    let user = opts.user.as_str();

    if let Some(p) = account_problem(&(opts.account)()) {
        out.problem(p);
        return out;
    }

    // Keyed by id: catalog order, one write per id.
    let mut targets: BTreeMap<RegionId, String> = BTreeMap::new();
    for key in ids {
        let Some(id) = RegionId::from_key(key) else {
            out.problem(RfProblem::UnknownSetting(key.clone()));
            continue;
        };
        let Some(original) = store.original(user, key) else {
            out.problem(RfProblem::NoOriginal(key.clone()));
            continue;
        };
        if let Some(rule) = check_restore(&original.value) {
            out.problem(RfProblem::Invalid { id, rule });
            continue;
        }
        targets.insert(id, original.value.clone());
    }

    let saved = store.clone();
    let total = targets.len();
    let mut any_set = false;
    for (n, (id, value)) in targets.into_iter().enumerate() {
        let key = id.key();
        (opts.progress)(n, total, &format!("Restoring {key}"));
        let written = write_and_read_back(api, id, &value, &mut out);
        any_set |= written.set_ok();
        if matches!(&written, Written::Read(read) if *read == value) {
            store.forget(user, key);
            out.report.succeeded.push(key.to_string());
        }
    }
    save_if_changed(store, &saved, opts, &mut out);
    (opts.progress)(total, total, "Restore finished");
    if any_set {
        (opts.notify)();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::region_formats::backend::{FakeRegion, RfCall};
    use crate::region_formats::load_rf_store;
    use crate::region_formats::store::test_support::{
        fixture, international, store_path, Fixture, USER,
    };
    use crate::region_formats::RegionId::*;
    use std::cell::{Cell, RefCell};

    const DENIED: u32 = 5;

    fn same() -> AccountCheck {
        AccountCheck::Same
    }

    fn no_progress(_: usize, _: usize, _: &str) {}

    fn opts<'a>(
        f: &'a Fixture,
        account: &'a dyn Fn() -> AccountCheck,
        notify: &'a dyn Fn(),
    ) -> RfOptions<'a> {
        RfOptions {
            user: USER.into(),
            store_path: store_path(f),
            reg_backup_dir: f.reg_dir(),
            reg_source: &f.source,
            account,
            notify,
            progress: &no_progress,
        }
    }

    fn change(id: RegionId, value: &str) -> RfChange {
        RfChange {
            id,
            value: value.into(),
        }
    }

    fn original(value: &str, locale: &str) -> RegionOriginal {
        RegionOriginal {
            value: value.into(),
            locale: locale.into(),
        }
    }

    fn problem(p: RfProblem) -> RfIssue {
        RfIssue::Problem(p)
    }

    fn failure(f: RfFailure) -> RfIssue {
        RfIssue::Failure(f)
    }

    fn assert_errors_match(r: &RfReport) {
        assert_eq!(r.report.errors.len(), r.issues.len());
        for (line, issue) in r.report.errors.iter().zip(&r.issues) {
            assert_eq!(line, &english_issue(issue));
        }
    }

    fn set_ids(sets: &[(RegionId, String)]) -> Vec<RegionId> {
        sets.iter().map(|(id, _)| *id).collect()
    }

    /// A fake, a sandbox, a store and a broadcast counter.
    struct H {
        f: Fixture,
        fake: FakeRegion,
        store: RfBackupStore,
        notified: Cell<usize>,
    }

    impl H {
        fn new() -> Self {
            H {
                f: fixture(),
                fake: FakeRegion::new(),
                store: RfBackupStore::default(),
                notified: Cell::new(0),
            }
        }

        fn apply(&mut self, changes: &[RfChange]) -> RfReport {
            self.apply_under(None, changes)
        }

        /// Applies changes chosen under `scanned` (the scan's locale name).
        fn apply_under(&mut self, scanned: Option<&str>, changes: &[RfChange]) -> RfReport {
            let notify = || self.notified.set(self.notified.get() + 1);
            let r = apply_region_formats(
                &self.fake,
                &mut self.store,
                changes,
                scanned,
                &opts(&self.f, &same, &notify),
            );
            assert_errors_match(&r);
            r
        }

        fn restore(&mut self, ids: &[&str]) -> RfReport {
            let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
            let notify = || self.notified.set(self.notified.get() + 1);
            let r = restore_region_formats(
                &self.fake,
                &mut self.store,
                &ids,
                &opts(&self.f, &same, &notify),
            );
            assert_errors_match(&r);
            r
        }

        fn notified(&self) -> usize {
            self.notified.get()
        }

        /// The store as its file holds it.
        fn on_disk(&self) -> RfBackupStore {
            load_rf_store(&store_path(&self.f)).unwrap()
        }

        fn record(&mut self, key: &str, value: &str, locale: &str) {
            self.store
                .record_first(USER, key, "x", original(value, locale));
        }
    }

    // ---- scan ----

    #[test]
    fn the_scan_reads_values_defaults_locale_and_name() {
        let fake = FakeRegion::new();
        fake.fail_get(LongDate);
        fake.fail_default(ShortTime);
        fake.fail_locale(true);

        let scan = scan_region_formats(&fake, &same);

        assert_eq!(scan.read_error(LongDate), Some(ApiError { code: DENIED }));
        assert_eq!(scan.live(LongDate), None);
        assert_eq!(scan.default(LongDate), Some("dddd d MMMM yyyy"));
        assert_eq!(scan.read_error(ShortDate), None);
        assert_eq!(scan.live(ShortDate), Some("dd/MM/yyyy"));
        assert!(scan.default_error(ShortTime).is_some());
        assert_eq!(scan.default(ShortTime), None);
        assert_eq!(scan.live(ShortTime), Some("HH:mm"));
        assert_eq!(scan.default_error(ShortDate), None);
        assert_eq!(scan.locale_name(), None);
        assert_eq!(scan.locale, Err(ApiError { code: DENIED }));
        assert_eq!(scan.display_name, Ok("French (France)".to_string()));
        assert!(scan.account_ok());

        let mut want = Vec::new();
        for id in RegionId::ALL {
            want.push(RfCall::Get(id));
            want.push(RfCall::GetDefault(id));
        }
        want.push(RfCall::LocaleName);
        want.push(RfCall::DisplayName);
        assert_eq!(fake.calls(), want);
        assert!(fake.sets().is_empty());

        fake.fail_locale(false);
        let other = scan_region_formats(&fake, &|| AccountCheck::Unknown("x".into()));
        assert!(!other.account_ok());
        assert_eq!(other.locale_name(), Some("fr-FR"));
    }

    // ---- apply ----

    #[test]
    fn apply_sets_reads_back_snapshots_value_and_locale_and_broadcasts_once() {
        let mut h = H::new();

        let r = h.apply(&[change(ShortDate, "yyyy-MM-dd")]);

        assert!(r.issues.is_empty(), "{:?}", r.issues);
        assert_eq!(r.report.succeeded, ["short_date"]);
        assert_eq!(h.fake.value(ShortDate), "yyyy-MM-dd");
        assert_eq!(
            h.store.original(USER, "short_date"),
            Some(&original("dd/MM/yyyy", "fr-FR"))
        );
        assert_eq!(h.on_disk(), h.store);
        assert_eq!(h.f.reg_files().len(), 1);
        assert_eq!(r.report.reg_backup_file.as_ref(), Some(&h.f.reg_files()[0]));
        assert_eq!(h.notified(), 1);
        assert_eq!(
            h.fake.calls(),
            [
                RfCall::Get(ShortDate),
                RfCall::LocaleName,
                RfCall::Set(ShortDate, "yyyy-MM-dd".into()),
                RfCall::Get(ShortDate),
            ]
        );
    }

    #[test]
    fn no_change_makes_no_call() {
        let mut h = H::new();

        let r = h.apply(&[]);

        assert!(r.issues.is_empty());
        assert!(h.fake.calls().is_empty());
        assert!(h.f.reg_files().is_empty());
        assert_eq!(h.notified(), 0);
    }

    #[test]
    fn a_second_apply_keeps_the_first_snapshot() {
        let mut h = H::new();
        h.apply(&[change(ShortDate, "yyyy-MM-dd")]);
        // Apply keeps first-touch snapshots even after the locale changed.
        h.fake.set_locale("en-US");

        let r = h.apply(&[change(ShortDate, "dd.MM.yyyy")]);

        assert!(r.issues.is_empty(), "{:?}", r.issues);
        assert_eq!(h.fake.value(ShortDate), "dd.MM.yyyy");
        assert_eq!(
            h.store.original(USER, "short_date"),
            Some(&original("dd/MM/yyyy", "fr-FR"))
        );
        assert_eq!(h.on_disk(), h.store);
    }

    #[test]
    fn a_later_change_of_an_id_replaces_an_earlier_one() {
        let mut h = H::new();

        let r = h.apply(&[
            change(ShortDate, "yyyy-MM-dd"),
            change(ShortDate, "dd.MM.yyyy"),
        ]);

        assert!(r.issues.is_empty(), "{:?}", r.issues);
        assert_eq!(h.fake.sets(), [(ShortDate, "dd.MM.yyyy".to_string())]);
        assert_eq!(r.report.succeeded, ["short_date"]);
    }

    enum Break {
        Nothing,
        /// The store path is a folder: the store cannot be saved.
        StoreIsFolder,
        /// The `.reg` folder is a file: the net cannot be written.
        RegIsFile,
    }

    /// Runs one refused apply on a fresh fake and fixture, checks everything
    /// that must hold for any refusal, and returns its one issue, its line
    /// and the fake's calls.
    fn refused(
        setup: &dyn Fn(&FakeRegion),
        account: AccountCheck,
        changes: &[RfChange],
        brk: Break,
    ) -> (RfIssue, String, Vec<RfCall>) {
        refused_under(None, setup, account, changes, brk)
    }

    /// `refused` for changes chosen under the locale name `scanned`. The
    /// store starts with an existing original, saved, so a refusal that
    /// cleared the store instead of putting it back would show.
    fn refused_under(
        scanned: Option<&str>,
        setup: &dyn Fn(&FakeRegion),
        account: AccountCheck,
        changes: &[RfChange],
        brk: Break,
    ) -> (RfIssue, String, Vec<RfCall>) {
        let f = fixture();
        let fake = FakeRegion::new();
        setup(&fake);
        let mut store = RfBackupStore::default();
        store.record_first(
            USER,
            "long_date",
            "x",
            original("dddd d. MMMM yyyy", "de-DE"),
        );
        save_rf_store(&store, &store_path(&f)).unwrap();
        let before = store.clone();
        let notified = Cell::new(0);
        let notify = || notified.set(notified.get() + 1);
        let account = move || account.clone();
        let mut o = opts(&f, &account, &notify);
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

        let r = apply_region_formats(&fake, &mut store, changes, scanned, &o);

        assert_errors_match(&r);
        assert_eq!(r.issues.len(), 1, "{:?}", r.issues);
        assert!(fake.sets().is_empty(), "{:?}", fake.sets());
        assert_eq!(notified.get(), 0);
        assert!(r.report.succeeded.is_empty());
        assert!(r.report.reg_backup_file.is_none());
        assert_eq!(store, before, "the store in memory is as before");
        assert_eq!(
            store.original(USER, "long_date"),
            Some(&original("dddd d. MMMM yyyy", "de-DE")),
            "the existing original survives"
        );
        // P11 (RegIsFile): the store was saved, then put back and saved
        // again; the other refusals never touch its file.
        assert_eq!(load_rf_store(&store_path(&f)).unwrap(), before);
        if let Break::StoreIsFolder = brk {
            assert!(o.store_path.is_dir());
        }
        assert!(f.reg_files().is_empty());
        (
            r.issues[0].clone(),
            r.report.errors[0].clone(),
            fake.calls(),
        )
    }

    #[test]
    fn a_locale_changed_since_the_scan_refuses_the_apply() {
        let en_us = |f: &FakeRegion| f.set_locale("en-US");
        let (issue, line, calls) = refused_under(
            Some("fr-FR"),
            &en_us,
            AccountCheck::Same,
            &[change(ShortDate, "yyyy-MM-dd")],
            Break::Nothing,
        );
        assert_eq!(
            issue,
            problem(RfProblem::LocaleChanged {
                scanned: "fr-FR".into(),
                now: "en-US".into()
            })
        );
        assert_eq!(
            line,
            "Your regional format changed from fr-FR to en-US; nothing was applied"
        );
        // Every step-3 read, then nothing.
        assert_eq!(calls, [RfCall::Get(ShortDate), RfCall::LocaleName]);
    }

    #[test]
    fn the_same_or_an_unknown_locale_does_not_refuse() {
        let mut h = H::new();
        let r = h.apply_under(Some("fr-FR"), &[change(ShortDate, "yyyy-MM-dd")]);
        assert!(r.issues.is_empty(), "{:?}", r.issues);
        assert_eq!(h.fake.value(ShortDate), "yyyy-MM-dd");

        // No scanned name: nothing to compare.
        h.fake.set_locale("en-US");
        let r = h.apply_under(None, &[change(LongTime, "H:mm:ss")]);
        assert!(r.issues.is_empty(), "{:?}", r.issues);
        assert_eq!(h.fake.value(LongTime), "H:mm:ss");

        // Windows cannot say: the locale read refuses it, not the compare.
        h.fake.fail_locale(true);
        let r = h.apply_under(Some("fr-FR"), &[change(ListSeparator, ",")]);
        assert_eq!(r.issues, [problem(RfProblem::LocaleUnknown(DENIED))]);
    }

    fn not_saved(issue: &RfIssue) -> bool {
        matches!(issue, RfIssue::Problem(RfProblem::NotSaved(_)))
    }

    #[test]
    fn every_refusal_writes_nothing_and_does_not_broadcast() {
        let none = |_: &FakeRegion| {};
        let ok = AccountCheck::Same;
        let date = [change(ShortDate, "yyyy-MM-dd")];

        let (issue, line, calls) = refused(
            &none,
            AccountCheck::Different {
                process: "PC\\Admin".into(),
                session: "PC\\Ana".into(),
            },
            &date,
            Break::Nothing,
        );
        assert_eq!(
            issue,
            problem(RfProblem::WrongAccount {
                process: "PC\\Admin".into(),
                session: "PC\\Ana".into()
            })
        );
        assert_eq!(line, "WinTune runs as PC\\Admin, but PC\\Ana is signed in");
        assert!(calls.is_empty(), "{calls:?}");

        let (issue, line, calls) = refused(
            &none,
            ok.clone(),
            &[change(ShortDate, "yyyy-MM-ddT")],
            Break::Nothing,
        );
        assert_eq!(
            issue,
            problem(RfProblem::Invalid {
                id: ShortDate,
                rule: RfRule::Letter('T')
            })
        );
        // P9: a plain sentence, never the rule's Debug text.
        assert_eq!(
            line,
            "short_date: Put T in single quotes to show it as text"
        );
        assert!(calls.is_empty(), "{calls:?}");

        // The live grouping symbol is U+202F.
        let (issue, line, _) = refused(
            &none,
            ok.clone(),
            &[change(DecimalSymbol, "\u{202F}")],
            Break::Nothing,
        );
        assert_eq!(
            issue,
            problem(RfProblem::Invalid {
                id: DecimalSymbol,
                rule: RfRule::SameSymbols
            })
        );
        assert_eq!(
            line,
            "decimal_symbol: The decimal and grouping symbols must differ"
        );

        // The live decimal symbol is ",".
        let (issue, _, _) = refused(
            &none,
            ok.clone(),
            &[change(GroupingSymbol, ",")],
            Break::Nothing,
        );
        assert_eq!(
            issue,
            problem(RfProblem::Invalid {
                id: GroupingSymbol,
                rule: RfRule::SameSymbols
            })
        );

        // P8: the currency pair (live currency grouping U+202F).
        let (issue, _, _) = refused(
            &none,
            ok.clone(),
            &[change(CurrencyDecimalSymbol, "\u{202F}")],
            Break::Nothing,
        );
        assert_eq!(
            issue,
            problem(RfProblem::Invalid {
                id: CurrencyDecimalSymbol,
                rule: RfRule::SameSymbols
            })
        );

        let (issue, _, _) = refused(
            &|f| f.fail_get(LongDate),
            ok.clone(),
            &[change(LongDate, "d MMMM yyyy")],
            Break::Nothing,
        );
        assert_eq!(
            issue,
            problem(RfProblem::Unreadable {
                id: LongDate,
                code: DENIED
            })
        );

        let (issue, _, _) = refused(
            &|f| f.fail_get(GroupingSymbol),
            ok.clone(),
            &[change(DecimalSymbol, ".")],
            Break::Nothing,
        );
        assert_eq!(
            issue,
            problem(RfProblem::Unreadable {
                id: GroupingSymbol,
                code: DENIED
            })
        );

        let (issue, _, _) = refused(&|f| f.fail_locale(true), ok.clone(), &date, Break::Nothing);
        assert_eq!(issue, problem(RfProblem::LocaleUnknown(DENIED)));

        let (issue, line, _) = refused(&none, ok.clone(), &date, Break::StoreIsFolder);
        assert!(not_saved(&issue), "{issue:?}");
        assert!(line.starts_with("Nothing applied"), "{line}");

        let (issue, _, _) = refused(&none, ok, &date, Break::RegIsFile);
        assert!(not_saved(&issue), "{issue:?}");
    }

    #[test]
    fn failures_are_reported_and_the_next_id_is_still_written() {
        let mut h = H::new();
        h.fake.fail_set(ShortDate);
        h.fake.fail_readback(LongDate);
        h.fake.keep(LongTime, "HH:mm:ss");

        let r = h.apply(&[
            change(ShortDate, "yyyy-MM-dd"),
            change(LongDate, "d MMMM yyyy"),
            change(LongTime, "H:mm:ss"),
            change(ListSeparator, ","),
        ]);

        assert_eq!(
            r.issues,
            [
                failure(RfFailure::SetFailed {
                    id: ShortDate,
                    code: DENIED
                }),
                failure(RfFailure::Unverified {
                    id: LongDate,
                    code: DENIED
                }),
                failure(RfFailure::Mismatch {
                    id: LongTime,
                    wanted: "H:mm:ss".into(),
                    read: "HH:mm:ss".into()
                }),
            ]
        );
        assert_eq!(r.report.succeeded, ["list_separator"]);
        assert_eq!(h.notified(), 1);
        assert!(
            r.report.errors[2].contains(r#"Windows kept "HH:mm:ss" instead of "H:mm:ss""#),
            "{}",
            r.report.errors[2]
        );
        assert_eq!(
            set_ids(&h.fake.sets()),
            [ShortDate, LongDate, LongTime, ListSeparator]
        );
        // Refused and kept-at-original are forgotten; the unverified one and
        // the changed one keep their snapshots.
        let kept: Vec<&String> = h
            .store
            .own_backups(USER)
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(kept, ["list_separator", "long_date"]);
        assert_eq!(h.on_disk(), h.store);
    }

    #[test]
    fn writes_follow_catalog_order() {
        let mut h = H::new();

        let r = h.apply(&[
            change(CurrencySymbol, "$"),
            change(ListSeparator, ","),
            change(ShortDate, "yyyy-MM-dd"),
        ]);

        assert!(r.issues.is_empty(), "{:?}", r.issues);
        assert_eq!(
            set_ids(&h.fake.sets()),
            [ShortDate, ListSeparator, CurrencySymbol]
        );
    }

    #[test]
    fn progress_names_each_key_then_finishes() {
        let f = fixture();
        let fake = FakeRegion::new();
        let mut store = RfBackupStore::default();
        let seen = RefCell::new(Vec::new());
        let progress = |i: usize, n: usize, label: &str| {
            seen.borrow_mut().push((i, n, label.to_string()));
        };
        let notify = || {};
        let mut o = opts(&f, &same, &notify);
        o.progress = &progress;

        apply_region_formats(
            &fake,
            &mut store,
            &[change(ListSeparator, ","), change(ShortDate, "yyyy-MM-dd")],
            None,
            &o,
        );
        let ids = ["short_date".to_string(), "list_separator".to_string()];
        restore_region_formats(&fake, &mut store, &ids, &o);

        let label = |i, n, s: &str| (i, n, s.to_string());
        assert_eq!(
            seen.into_inner(),
            [
                label(0, 2, "Writing short_date"),
                label(1, 2, "Writing list_separator"),
                label(2, 2, "Apply finished"),
                label(0, 2, "Restoring short_date"),
                label(1, 2, "Restoring list_separator"),
                label(2, 2, "Restore finished"),
            ]
        );
    }

    #[test]
    fn a_refused_set_forgets_the_snapshot_it_took() {
        let mut h = H::new();
        h.fake.fail_set(ListSeparator);

        let r = h.apply(&[change(ListSeparator, ",")]);

        assert_eq!(
            r.issues,
            [failure(RfFailure::SetFailed {
                id: ListSeparator,
                code: DENIED
            })]
        );
        assert!(!h.store.has_backup(USER, "list_separator"));
        assert!(!h.on_disk().has_backup(USER, "list_separator"));
    }

    #[test]
    fn a_refused_set_keeps_an_older_snapshot() {
        let mut h = H::new();
        h.apply(&[change(ListSeparator, ",")]);
        h.fake.fail_set(ListSeparator);

        h.apply(&[change(ListSeparator, "|")]);

        assert_eq!(
            h.store.original(USER, "list_separator"),
            Some(&original(";", "fr-FR"))
        );
        assert_eq!(h.on_disk(), h.store);
    }

    #[test]
    fn a_value_back_at_its_original_is_forgotten() {
        let mut h = H::new();
        h.apply(&[change(ListSeparator, ",")]);
        assert!(h.store.has_backup(USER, "list_separator"));

        let r = h.apply(&[change(ListSeparator, ";")]);

        assert!(r.issues.is_empty(), "{:?}", r.issues);
        assert_eq!(h.store, RfBackupStore::default());
        assert_eq!(h.on_disk(), RfBackupStore::default());
    }

    #[test]
    fn no_broadcast_when_no_set_succeeded() {
        let mut h = H::new();
        h.fake.fail_set(ShortDate);
        h.apply(&[change(ShortDate, "yyyy-MM-dd")]);
        assert_eq!(h.notified(), 0);

        // A SET that returned Ok broadcasts even when its readback failed.
        let mut h = H::new();
        h.fake.fail_readback(ShortDate);
        h.apply(&[change(ShortDate, "yyyy-MM-dd")]);
        assert_eq!(h.notified(), 1);
    }

    #[test]
    fn snapshots_take_the_locale_read_at_apply_time() {
        let mut h = H::new();
        let scan = scan_region_formats(&h.fake, &same);
        assert_eq!(scan.locale_name(), Some("fr-FR"));
        h.fake.set_locale("en-US");

        h.apply(&[change(ShortDate, "yyyy-MM-dd")]);

        assert_eq!(
            h.store.original(USER, "short_date"),
            Some(&original("dd/MM/yyyy", "en-US"))
        );
    }

    #[test]
    fn a_lone_pair_side_reads_its_partner_without_a_snapshot() {
        let mut h = H::new();

        let r = h.apply(&[change(DecimalSymbol, ".")]);

        assert!(r.issues.is_empty(), "{:?}", r.issues);
        assert_eq!(
            h.fake.calls(),
            [
                RfCall::Get(DecimalSymbol),
                RfCall::LocaleName,
                RfCall::Get(GroupingSymbol),
                RfCall::Set(DecimalSymbol, ".".into()),
                RfCall::Get(DecimalSymbol),
            ]
        );
        assert!(!h.store.has_backup(USER, "grouping_symbol"));
    }

    #[test]
    fn swapping_the_decimal_and_grouping_symbols_writes_decimal_first() {
        let mut h = H::new();
        h.fake.put(DecimalSymbol, ",");
        h.fake.put(GroupingSymbol, ".");

        let r = h.apply(&[change(GroupingSymbol, ","), change(DecimalSymbol, ".")]);

        assert!(r.issues.is_empty(), "{:?}", r.issues);
        assert_eq!(set_ids(&h.fake.sets()), [DecimalSymbol, GroupingSymbol]);
        // Both sides are touched: no partner read.
        assert_eq!(
            h.fake.calls()[..3],
            [
                RfCall::Get(DecimalSymbol),
                RfCall::Get(GroupingSymbol),
                RfCall::LocaleName,
            ]
        );
    }

    // ---- restore ----

    #[test]
    fn restore_writes_the_stored_value_exactly_including_a_list() {
        let mut h = H::new();
        h.record("short_time", "h:mm tt;H:mm", "en-US");

        let r = h.restore(&["short_time"]);

        assert!(r.issues.is_empty(), "{:?}", r.issues);
        assert_eq!(h.fake.sets(), [(ShortTime, "h:mm tt;H:mm".to_string())]);
        assert_eq!(r.report.succeeded, ["short_time"]);
        assert_eq!(h.store, RfBackupStore::default());
        assert_eq!(h.on_disk(), RfBackupStore::default());
        assert!(h.f.reg_files().is_empty());
        assert!(r.report.reg_backup_file.is_none());
        assert_eq!(h.notified(), 1);
    }

    #[test]
    fn restore_reports_bad_ids_and_restores_the_rest() {
        let mut h = H::new();
        h.record("short_date", "yyyy-MM-dd", "fr-FR");
        h.record("am_symbol", "a\0", "fr-FR");

        let r = h.restore(&["sdate", "long_date", "short_date", "am_symbol"]);

        assert_eq!(
            r.issues,
            [
                problem(RfProblem::UnknownSetting("sdate".into())),
                problem(RfProblem::NoOriginal("long_date".into())),
                problem(RfProblem::Invalid {
                    id: AmSymbol,
                    rule: RfRule::Nul
                }),
            ]
        );
        assert_eq!(h.fake.sets(), [(ShortDate, "yyyy-MM-dd".to_string())]);
        assert_eq!(r.report.succeeded, ["short_date"]);
        assert!(!h.store.has_backup(USER, "short_date"));
        assert!(h.store.has_backup(USER, "am_symbol"));
        assert_eq!(h.notified(), 1);
    }

    #[test]
    fn restore_writes_in_catalog_order_once_per_id() {
        let mut h = H::new();
        h.record("currency_symbol", "$", "fr-FR");
        h.record("short_date", "yyyy-MM-dd", "fr-FR");

        let r = h.restore(&["currency_symbol", "short_date", "currency_symbol"]);

        assert!(r.issues.is_empty(), "{:?}", r.issues);
        assert_eq!(set_ids(&h.fake.sets()), [ShortDate, CurrencySymbol]);
        assert_eq!(h.notified(), 1);
    }

    #[test]
    fn restore_runs_after_the_locale_changed() {
        let mut h = H::new();
        h.apply(&[change(ShortDate, "yyyy-MM-dd")]);
        h.fake.set_locale("en-US");

        let r = h.restore(&["short_date"]);

        assert!(r.issues.is_empty(), "{:?}", r.issues);
        assert_eq!(h.fake.value(ShortDate), "dd/MM/yyyy");
        assert!(!h.store.has_backup(USER, "short_date"));
        assert_eq!(h.on_disk(), RfBackupStore::default());
    }

    #[test]
    fn restore_runs_when_the_locale_cannot_be_read() {
        // P10: a restore does not read the locale name.
        let mut h = H::new();
        h.record("short_date", "yyyy-MM-dd", "fr-FR");
        h.fake.fail_locale(true);

        let r = h.restore(&["short_date"]);

        assert!(r.issues.is_empty(), "{:?}", r.issues);
        assert_eq!(h.fake.value(ShortDate), "yyyy-MM-dd");
        assert!(!h.store.has_backup(USER, "short_date"));
        assert!(!h.fake.calls().contains(&RfCall::LocaleName));
    }

    #[test]
    fn a_restore_mismatch_keeps_the_snapshot() {
        let mut h = H::new();
        h.record("short_date", "yyyy-MM-dd", "fr-FR");
        h.record("long_date", "d MMMM yyyy", "fr-FR");
        h.fake.keep(ShortDate, "dd.MM.yyyy");
        h.fake.fail_readback(LongDate);

        let r = h.restore(&["short_date", "long_date"]);

        assert_eq!(
            r.issues,
            [
                failure(RfFailure::Mismatch {
                    id: ShortDate,
                    wanted: "yyyy-MM-dd".into(),
                    read: "dd.MM.yyyy".into()
                }),
                failure(RfFailure::Unverified {
                    id: LongDate,
                    code: DENIED
                }),
            ]
        );
        assert!(r.report.succeeded.is_empty());
        assert_eq!(
            h.store.original(USER, "short_date"),
            Some(&original("yyyy-MM-dd", "fr-FR"))
        );
        assert!(h.store.has_backup(USER, "long_date"));
        assert_eq!(h.notified(), 1);
    }

    #[test]
    fn a_refused_restore_keeps_the_snapshot_and_does_not_broadcast() {
        let mut h = H::new();
        h.record("short_date", "yyyy-MM-dd", "fr-FR");
        let before = h.store.clone();
        h.fake.fail_set(ShortDate);

        let r = h.restore(&["short_date"]);

        assert_eq!(
            r.issues,
            [failure(RfFailure::SetFailed {
                id: ShortDate,
                code: DENIED
            })]
        );
        assert_eq!(h.store, before);
        assert_eq!(h.notified(), 0);
    }

    #[test]
    fn a_restore_whose_store_cannot_be_saved_says_so() {
        let f = fixture();
        let fake = FakeRegion::new();
        let mut store = RfBackupStore::default();
        store.record_first(USER, "short_date", "x", original("yyyy-MM-dd", "fr-FR"));
        let dir = f.tmp.join("store-folder");
        std::fs::create_dir_all(&dir).unwrap();
        let notify = || {};
        let mut o = opts(&f, &same, &notify);
        o.store_path = dir;

        let r = restore_region_formats(&fake, &mut store, &["short_date".to_string()], &o);

        assert_errors_match(&r);
        assert!(
            matches!(
                r.issues.as_slice(),
                [RfIssue::Failure(RfFailure::StoreNotSaved(_))]
            ),
            "{:?}",
            r.issues
        );
        assert_eq!(fake.value(ShortDate), "yyyy-MM-dd");
        assert_eq!(r.report.succeeded, ["short_date"]);
    }

    #[test]
    fn restore_as_the_wrong_account_calls_nothing() {
        let f = fixture();
        let fake = FakeRegion::new();
        let mut store = RfBackupStore::default();
        store.record_first(USER, "short_date", "x", original("yyyy-MM-dd", "fr-FR"));
        let before = store.clone();
        let notified = Cell::new(0);
        let notify = || notified.set(notified.get() + 1);
        let account = || AccountCheck::Different {
            process: "PC\\Admin".into(),
            session: "PC\\Ana".into(),
        };

        let r = restore_region_formats(
            &fake,
            &mut store,
            &["short_date".to_string()],
            &opts(&f, &account, &notify),
        );

        assert_errors_match(&r);
        assert_eq!(
            r.issues,
            [problem(RfProblem::WrongAccount {
                process: "PC\\Admin".into(),
                session: "PC\\Ana".into()
            })]
        );
        assert!(fake.calls().is_empty());
        assert_eq!(store, before);
        assert_eq!(notified.get(), 0);
    }

    #[test]
    fn nothing_under_international_is_written() {
        let mut h = H::new();
        let before = international(&h.f);

        let r = h.apply(&[
            change(ShortDate, "yyyy-MM-dd"),
            change(LongTime, "H:mm:ss"),
            change(DecimalSymbol, "."),
            change(ListSeparator, ","),
            change(CurrencySymbol, "$"),
        ]);
        assert!(r.issues.is_empty(), "{:?}", r.issues);
        let keys: Vec<String> = h
            .store
            .own_backups(USER)
            .into_iter()
            .map(|(k, _)| k.clone())
            .collect();
        assert_eq!(keys.len(), 5);
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        let r = h.restore(&keys);
        assert!(r.issues.is_empty(), "{:?}", r.issues);

        assert_eq!(international(&h.f), before);
        assert_eq!(h.store, RfBackupStore::default());
        assert_eq!(h.fake.value(DecimalSymbol), ",");
    }

    #[test]
    fn every_issue_has_a_plain_english_line() {
        let lines = [
            english_issue(&problem(RfProblem::Invalid {
                id: ShortDate,
                rule: RfRule::TooLong { max: 79 },
            })),
            english_issue(&problem(RfProblem::UnknownSetting("sdate".into()))),
            english_issue(&problem(RfProblem::Unreadable {
                id: LongDate,
                code: 5,
            })),
            english_issue(&problem(RfProblem::LocaleUnknown(5))),
            english_issue(&problem(RfProblem::LocaleChanged {
                scanned: "fr-FR".into(),
                now: "en-US".into(),
            })),
            english_issue(&problem(RfProblem::AccountUnknown("why".into()))),
            english_issue(&problem(RfProblem::NotSaved("why".into()))),
            english_issue(&problem(RfProblem::NoOriginal("long_date".into()))),
            english_issue(&failure(RfFailure::SetFailed {
                id: ShortDate,
                code: 5,
            })),
            english_issue(&failure(RfFailure::Unverified {
                id: ShortDate,
                code: 5,
            })),
            english_issue(&failure(RfFailure::StoreNotSaved("why".into()))),
        ];
        assert_eq!(
            lines,
            [
                "short_date: At most 79 characters",
                "sdate is a format this version of WinTune does not know",
                "long_date: Windows could not read this format (error 5)",
                "WinTune could not read your regional format (error 5), so it changes nothing",
                "Your regional format changed from fr-FR to en-US; nothing was applied",
                "WinTune cannot tell which account is signed in (why), \
                 so it does not change region formats",
                "Nothing applied: the originals or the .reg backup could not be saved (why)",
                "long_date: no original value is saved",
                "short_date: Windows refused the change (error 5)",
                "short_date: WinTune could not read the format back (error 5)",
                "The change was made, but the saved originals could not be updated: why",
            ]
        );
        let rules = [
            RfRule::Nul,
            RfRule::Control,
            RfRule::Empty,
            RfRule::Digit,
            RfRule::NotInRange,
            RfRule::UnbalancedQuote,
            RfRule::NoDatePart,
            RfRule::NoHour,
            RfRule::Semicolon,
        ];
        for rule in rules {
            let line = english_issue(&problem(RfProblem::Invalid {
                id: ShortDate,
                rule,
            }));
            assert!(!line.contains(&format!("{rule:?}")), "{line}");
        }
    }
}

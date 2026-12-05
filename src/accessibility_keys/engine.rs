//! Scan, Apply and Restore. Apply follows spec 5.5 (account check, validate,
//! read, snapshot: store then `.reg`, read-modify-write per structure with
//! its readback, forget); Restore follows spec 5.9. Both write a structure
//! through the one read-modify-write of `write_block` (spec 5.3, 5.4).

use super::{
    account_problem, check_shape, check_value, export_accessibility, other_changes, row_value,
    save_ak_store, with_row, AccessKeysApi, AkBackupStore, AkChange, AkFailure, AkId, AkIssue,
    AkProblem, AkRule, AkValue, ApiError, Block, BlockValue, OtherChanges,
};
use crate::associations::OperationReport;
use crate::backups::RegTarget;
use crate::clock;
pub use crate::sysparams::AccountCheck;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// What a scan read: every structure and value (or its read error) and the
/// account check.
#[derive(Debug, Clone, PartialEq)]
pub struct AkScan {
    pub blocks: BTreeMap<Block, Result<BlockValue, ApiError>>,
    pub account: AccountCheck,
}

impl AkScan {
    /// The live value of `id`, `None` when its block could not be read.
    pub fn live(&self, id: AkId) -> Option<AkValue> {
        row_value(self.block(id.block())?, id)
    }

    /// The whole structure or value, as read.
    pub fn block(&self, block: Block) -> Option<&BlockValue> {
        self.blocks.get(&block)?.as_ref().ok()
    }

    /// The read error of the block of `id`.
    pub fn read_error(&self, id: AkId) -> Option<ApiError> {
        self.blocks.get(&id.block())?.as_ref().err().copied()
    }

    pub fn account_ok(&self) -> bool {
        self.account == AccountCheck::Same
    }
}

/// One GET per block in `Block::ALL` order, then the account check. Never a
/// SET.
pub fn scan_accessibility_keys(
    api: &dyn AccessKeysApi,
    account: &dyn Fn() -> AccountCheck,
) -> AkScan {
    let blocks = Block::ALL.into_iter().map(|b| (b, api.get(b))).collect();
    AkScan {
        blocks,
        account: account(),
    }
}

pub struct AkOptions<'a> {
    /// Key of this user's snapshots in the store.
    pub user: String,
    pub store_path: PathBuf,
    pub reg_backup_dir: PathBuf,
    /// Where the `.reg` net reads `Control Panel` (read only).
    pub reg_source: &'a RegTarget,
    pub account: &'a dyn Fn() -> AccountCheck,
    pub progress: &'a dyn Fn(usize, usize, &str),
}

/// `report.errors[i]` is `english_issue(&issues[i])`, one line per issue and
/// nothing else; `report.succeeded` holds `AkId::key` strings.
#[derive(Debug, Default)]
pub struct AkReport {
    pub report: OperationReport,
    pub issues: Vec<AkIssue>,
}

impl AkReport {
    fn push(&mut self, issue: AkIssue) {
        self.report.errors.push(english_issue(&issue));
        self.issues.push(issue);
    }

    fn problem(&mut self, problem: AkProblem) {
        self.push(AkIssue::Problem(problem));
    }

    fn failure(&mut self, failure: AkFailure) {
        self.push(AkIssue::Failure(failure));
    }
}

/// The English name of a structure or value, for History and progress.
pub fn english_block(block: Block) -> &'static str {
    match block {
        Block::StickyKeys => "Sticky Keys",
        Block::FilterKeys => "Filter Keys",
        Block::ToggleKeys => "Toggle Keys",
        Block::MouseKeys => "Mouse Keys",
        Block::KeyboardCues => "Keyboard cues",
        Block::MessageDuration => "Notification time",
    }
}

fn english_value(v: &AkValue) -> String {
    match *v {
        AkValue::Flag(true) => "on".to_string(),
        AkValue::Flag(false) => "off".to_string(),
        AkValue::Number(n) => n.to_string(),
    }
}

fn english_rule(rule: AkRule) -> String {
    match rule {
        AkRule::WrongShape => "not the right kind of value for this setting".to_string(),
        AkRule::OutOfRange { min, max } => format!("must be between {min} and {max}"),
        AkRule::NotAChoice => "not one of the values WinTune offers".to_string(),
    }
}

/// `bits 0x…; fields …; key before -> after, …`, each part only when it has
/// something to say.
fn english_changes(c: &OtherChanges) -> String {
    let mut parts: Vec<String> = Vec::new();
    if c.bits != 0 {
        parts.push(format!("bits 0x{:08X}", c.bits));
    }
    if !c.fields.is_empty() {
        parts.push(format!("fields {}", c.fields.join(", ")));
    }
    if !c.rows.is_empty() {
        let rows: Vec<String> = c
            .rows
            .iter()
            .map(|(id, before, after)| {
                format!(
                    "{} {} -> {}",
                    id.key(),
                    english_value(before),
                    english_value(after)
                )
            })
            .collect();
        parts.push(rows.join(", "));
    }
    parts.join("; ")
}

/// The English line for History and logs; the UI translates the enum.
pub fn english_issue(issue: &AkIssue) -> String {
    match issue {
        AkIssue::Problem(p) => match p {
            AkProblem::Invalid { id, rule } => format!("{}: {}", id.key(), english_rule(*rule)),
            AkProblem::UnknownSetting(key) => {
                format!("{key} is a setting this version of WinTune does not know")
            }
            AkProblem::Unreadable { block, code } => format!(
                "{}: Windows could not read these settings (error {code})",
                english_block(*block)
            ),
            AkProblem::WrongAccount { process, session } => {
                format!("WinTune runs as {process}, but {session} is signed in")
            }
            AkProblem::AccountUnknown(why) => format!(
                "WinTune cannot tell which account is signed in ({why}), \
                 so it does not change accessibility keys"
            ),
            AkProblem::NotSaved(why) => format!(
                "Nothing applied: the originals or the .reg backup could not be saved ({why})"
            ),
            AkProblem::NoOriginal(key) => format!("{key}: no original value is saved"),
        },
        AkIssue::Failure(f) => match f {
            AkFailure::SetFailed { block, code } => format!(
                "{}: Windows refused the change (error {code})",
                english_block(*block)
            ),
            AkFailure::Unreadable { block, code } => format!(
                "{}: not written, because Windows could not read the settings first (error {code})",
                english_block(*block)
            ),
            AkFailure::Unverified { block, code } => format!(
                "{}: WinTune could not read the settings back (error {code})",
                english_block(*block)
            ),
            AkFailure::Mismatch { id, wanted, read } => format!(
                "{}: Windows kept {} instead of {}",
                id.key(),
                english_value(read),
                english_value(wanted)
            ),
            AkFailure::OtherBitsChanged { block, changes } => format!(
                "{}: Windows changed other options ({})",
                english_block(*block),
                english_changes(changes)
            ),
            AkFailure::HeldByUiEffects => format!(
                "{}: Windows may keep this off while UI effects is off",
                AkId::KeyboardCues.key()
            ),
            AkFailure::StoreNotSaved(why) => {
                format!("The change was made, but the saved originals could not be updated: {why}")
            }
        },
    }
}

/// What became of one row of a [`write_block`].
#[derive(Debug, Clone, Copy, PartialEq)]
enum RowEnd {
    /// Read back at the wanted value.
    Matched,
    /// Read back at another value (a `Mismatch` is reported).
    Kept(AkValue),
    /// Nothing was written to the structure (the fresh GET or the SET
    /// failed): the value is still the one read before.
    NotWritten,
    /// Written, but what Windows holds is not known (the readback failed,
    /// or UI effects may hold the keyboard cues off): the snapshot stays.
    Unknown,
}

/// The failures of one read-modify-write and what became of each row, in
/// the order of the rows given.
struct BlockOutcome {
    failures: Vec<AkFailure>,
    rows: Vec<(AkId, RowEnd)>,
}

/// The read-modify-write of spec 5.3 and the readback of spec 5.4, shared by
/// Apply (step 6) and Restore: a fresh GET of `block`, each of `rows` set on
/// it, one SET, one readback GET; each row compared with its wanted value,
/// then every other bit and field with what was written. `rows` are all in
/// `block` and shape-checked by the caller.
fn write_block(api: &dyn AccessKeysApi, block: Block, rows: &[(AkId, AkValue)]) -> BlockOutcome {
    let all =
        |end: RowEnd| -> Vec<(AkId, RowEnd)> { rows.iter().map(|&(id, _)| (id, end)).collect() };
    let fresh = match api.get(block) {
        Ok(v) => v,
        Err(e) => {
            return BlockOutcome {
                failures: vec![AkFailure::Unreadable {
                    block,
                    code: e.code,
                }],
                rows: all(RowEnd::NotWritten),
            };
        }
    };
    let written = rows.iter().fold(fresh, |value, &(id, wanted)| {
        with_row(&value, id, wanted).expect("each row is in this block and has its shape")
    });
    if let Err(e) = api.set(&written) {
        return BlockOutcome {
            failures: vec![AkFailure::SetFailed {
                block,
                code: e.code,
            }],
            rows: all(RowEnd::NotWritten),
        };
    }
    let read = match api.get(block) {
        Ok(v) => v,
        Err(e) => {
            return BlockOutcome {
                failures: vec![AkFailure::Unverified {
                    block,
                    code: e.code,
                }],
                rows: all(RowEnd::Unknown),
            };
        }
    };

    let mut out = BlockOutcome {
        failures: Vec::new(),
        rows: Vec::new(),
    };
    for &(id, wanted) in rows {
        let got = row_value(&read, id).expect("the readback is of this block");
        if got == wanted {
            out.rows.push((id, RowEnd::Matched));
            continue;
        }
        let mismatch = AkFailure::Mismatch {
            id,
            wanted,
            read: got,
        };
        // Spec 5.4 and ruling R2: UI effects off may hold the cues off; when
        // it cannot be read, held cannot be told from mismatch.
        let (failure, end) = if id == AkId::KeyboardCues {
            match api.ui_effects() {
                Ok(false) => (AkFailure::HeldByUiEffects, RowEnd::Unknown),
                Ok(true) => (mismatch, RowEnd::Kept(got)),
                Err(e) => (
                    AkFailure::Unverified {
                        block,
                        code: e.code,
                    },
                    RowEnd::Unknown,
                ),
            }
        } else {
            (mismatch, RowEnd::Kept(got))
        };
        out.failures.push(failure);
        out.rows.push((id, end));
    }
    let touched: Vec<AkId> = rows.iter().map(|&(id, _)| id).collect();
    if let Some(changes) = other_changes(&written, &read, &touched) {
        out.failures
            .push(AkFailure::OtherBitsChanged { block, changes });
    }
    out
}

/// The blocks of `wanted`, in catalog order.
fn blocks_of(wanted: &BTreeMap<AkId, AkValue>) -> BTreeSet<Block> {
    wanted.keys().map(|id| id.block()).collect()
}

/// The rows of `wanted` in `block`, in catalog order.
fn rows_in(wanted: &BTreeMap<AkId, AkValue>, block: Block) -> Vec<(AkId, AkValue)> {
    wanted
        .iter()
        .filter(|(id, _)| id.block() == block)
        .map(|(&id, &value)| (id, value))
        .collect()
}

/// Saves the store after the writes, when they changed it.
fn save_if_changed(
    store: &AkBackupStore,
    saved: &AkBackupStore,
    opts: &AkOptions,
    out: &mut AkReport,
) {
    if store != saved {
        if let Err(e) = save_ak_store(store, &opts.store_path) {
            out.failure(AkFailure::StoreNotSaved(e));
        }
    }
}

/// Applies `changes` in the order of spec 5.5. Every refusal before the
/// first SET leaves the settings, the store (file and memory) and the `.reg`
/// folder as they were. A later change of the same id replaces an earlier
/// one; no change, no call.
pub fn apply_accessibility_keys(
    api: &dyn AccessKeysApi,
    store: &mut AkBackupStore,
    changes: &[AkChange],
    opts: &AkOptions,
) -> AkReport {
    let mut out = AkReport::default();
    let user = opts.user.as_str();

    // 1. The account, before any call.
    if let Some(p) = account_problem(&(opts.account)()) {
        out.problem(p);
        return out;
    }

    // 2. Validate every change.
    for c in changes {
        if let Some(rule) = check_value(c.id, &c.value) {
            out.problem(AkProblem::Invalid { id: c.id, rule });
        }
    }
    if !out.issues.is_empty() || changes.is_empty() {
        return out;
    }
    // Keyed by id: catalog order, and the last change of an id wins.
    let wanted: BTreeMap<AkId, AkValue> = changes.iter().map(|c| (c.id, c.value)).collect();
    let blocks = blocks_of(&wanted);

    // 3. One GET per touched block, in catalog order.
    let mut live: BTreeMap<Block, BlockValue> = BTreeMap::new();
    for &block in &blocks {
        match api.get(block) {
            Ok(v) => {
                live.insert(block, v);
            }
            Err(e) => out.problem(AkProblem::Unreadable {
                block,
                code: e.code,
            }),
        }
    }
    if !out.issues.is_empty() {
        return out;
    }
    let was: BTreeMap<AkId, AkValue> = wanted
        .keys()
        .map(|&id| {
            let value = row_value(&live[&id.block()], id).expect("the read is of this block");
            (id, value)
        })
        .collect();

    // 4. Snapshot on first touch, from the step-3 read (ruling R1 for the
    // keyboard cues).
    let before = store.clone();
    let timestamp = clock::now_local();
    for (&id, &value) in &was {
        store.record_first(user, id.key(), &timestamp, value);
    }

    // 5. Save the store, then write the `.reg`.
    if let Err(e) = save_ak_store(store, &opts.store_path) {
        // Keep the store in memory as the file still is.
        *store = before;
        out.problem(AkProblem::NotSaved(e));
        return out;
    }
    match export_accessibility(opts.reg_source, &opts.reg_backup_dir) {
        Ok(file) => out.report.reg_backup_file = Some(file),
        Err(e) => {
            // Nothing is applied: put the store back, in memory and in its
            // file; a failure of that save is part of the reason.
            *store = before;
            let why = match save_ak_store(store, &opts.store_path) {
                Ok(()) => e,
                Err(back) => {
                    format!("{e}; the saved originals could not be put back either: {back}")
                }
            };
            out.problem(AkProblem::NotSaved(why));
            return out;
        }
    }
    let saved = store.clone();

    // 6. One read-modify-write per touched block, in catalog order; a
    // failure on one block does not stop the next.
    let total = blocks.len();
    let mut after: Vec<(AkId, AkValue)> = Vec::new();
    for (n, &block) in blocks.iter().enumerate() {
        (opts.progress)(n, total, english_block(block));
        let outcome = write_block(api, block, &rows_in(&wanted, block));
        for failure in outcome.failures {
            out.failure(failure);
        }
        for (id, end) in outcome.rows {
            match end {
                RowEnd::Matched => {
                    out.report.succeeded.push(id.key().to_string());
                    after.push((id, wanted[&id]));
                }
                RowEnd::Kept(read) => after.push((id, read)),
                // No readback: the value is still the step-3 one, so a
                // snapshot this Apply took is forgotten.
                RowEnd::NotWritten => after.push((id, was[&id])),
                // Unverified or held by UI effects: the snapshot stays.
                RowEnd::Unknown => {}
            }
        }
    }

    // 7. Forget each snapshot back at its original, then save.
    for (id, value) in after {
        if store.original(user, id.key()) == Some(&value) {
            store.forget(user, id.key());
        }
    }
    save_if_changed(store, &saved, opts, &mut out);
    (opts.progress)(total, total, "Apply finished");
    out
}

/// Sets each id back to its stored original (shape check only, no range),
/// one read-modify-write per block in catalog order, and forgets each
/// snapshot read back at its original (spec 5.9). An unknown id, an id
/// without a snapshot and a stored value of the wrong shape are reported and
/// skipped while the others are restored; an id given twice is written once.
/// No `.reg`.
pub fn restore_accessibility_keys(
    api: &dyn AccessKeysApi,
    store: &mut AkBackupStore,
    ids: &[String],
    opts: &AkOptions,
) -> AkReport {
    let mut out = AkReport::default();
    let user = opts.user.as_str();

    if let Some(p) = account_problem(&(opts.account)()) {
        out.problem(p);
        return out;
    }

    let mut targets: BTreeMap<AkId, AkValue> = BTreeMap::new();
    for key in ids {
        let Some(id) = AkId::from_key(key) else {
            out.problem(AkProblem::UnknownSetting(key.clone()));
            continue;
        };
        let Some(&original) = store.original(user, key) else {
            out.problem(AkProblem::NoOriginal(key.clone()));
            continue;
        };
        if let Some(rule) = check_shape(id, &original) {
            out.problem(AkProblem::Invalid { id, rule });
            continue;
        }
        targets.insert(id, original);
    }

    let saved = store.clone();
    let blocks = blocks_of(&targets);
    let total = blocks.len();
    for (n, &block) in blocks.iter().enumerate() {
        (opts.progress)(n, total, english_block(block));
        let outcome = write_block(api, block, &rows_in(&targets, block));
        for failure in outcome.failures {
            out.failure(failure);
        }
        for (id, end) in outcome.rows {
            if end == RowEnd::Matched {
                store.forget(user, id.key());
                out.report.succeeded.push(id.key().to_string());
            }
        }
    }
    save_if_changed(store, &saved, opts, &mut out);
    (opts.progress)(total, total, "Restore finished");
    out
}

#[cfg(test)]
mod tests {
    use super::super::backend::{AkCall, FakeAccessKeys};
    use super::super::store::test_support::{fixture, store_path, Fixture, USER};
    use super::*;
    use crate::accessibility_keys::AkId::*;
    use crate::accessibility_keys::AkValue::*;
    use crate::accessibility_keys::{
        load_ak_store, save_ak_store, with_row, AkFailure, AkProblem, AkRule, OtherChanges,
    };
    use std::cell::RefCell;

    const MOUSE_SEED: BlockValue = BlockValue::Mouse {
        flags: 0x1000003E,
        max_speed: 80,
        time_to_max: 3000,
        ctrl_speed: 0,
        reserved1: 0,
        reserved2: 0,
    };

    fn same() -> AccountCheck {
        AccountCheck::Same
    }

    fn different() -> AccountCheck {
        AccountCheck::Different {
            process: "PC\\Admin".into(),
            session: "PC\\Ana".into(),
        }
    }

    fn no_progress(_: usize, _: usize, _: &str) {}

    fn opts<'a>(f: &'a Fixture, account: &'a dyn Fn() -> AccountCheck) -> AkOptions<'a> {
        AkOptions {
            user: USER.into(),
            store_path: store_path(f),
            reg_backup_dir: f.reg_dir(),
            reg_source: &f.source,
            account,
            progress: &no_progress,
        }
    }

    fn change(id: AkId, value: AkValue) -> AkChange {
        AkChange { id, value }
    }

    fn apply(
        fake: &FakeAccessKeys,
        store: &mut AkBackupStore,
        f: &Fixture,
        changes: &[AkChange],
    ) -> AkReport {
        apply_accessibility_keys(fake, store, changes, &opts(f, &same))
    }

    fn restore(
        fake: &FakeAccessKeys,
        store: &mut AkBackupStore,
        f: &Fixture,
        ids: &[&str],
    ) -> AkReport {
        let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
        restore_accessibility_keys(fake, store, &ids, &opts(f, &same))
    }

    fn assert_errors_match(r: &AkReport) {
        assert_eq!(r.report.errors.len(), r.issues.len());
        for (line, issue) in r.report.errors.iter().zip(&r.issues) {
            assert_eq!(line, &english_issue(issue));
        }
    }

    fn fail(f: AkFailure) -> AkIssue {
        AkIssue::Failure(f)
    }

    fn prob(p: AkProblem) -> AkIssue {
        AkIssue::Problem(p)
    }

    fn sticky(flags: u32) -> BlockValue {
        BlockValue::Sticky { flags }
    }

    fn mouse_speed(n: u32) -> BlockValue {
        with_row(&MOUSE_SEED, MouseSpeed, Number(n)).unwrap()
    }

    /// The block of each SET, in order.
    fn set_blocks(fake: &FakeAccessKeys) -> Vec<Block> {
        fake.sets().iter().map(|v| v.block()).collect()
    }

    /// An alter that maps `dwFlags` of a structure.
    fn on_flags(
        map: impl Fn(u32) -> u32 + Send + Sync + 'static,
    ) -> impl Fn(&mut BlockValue) + Send + Sync + 'static {
        move |v| {
            let (BlockValue::Sticky { flags }
            | BlockValue::Filter { flags, .. }
            | BlockValue::Toggle { flags }
            | BlockValue::Mouse { flags, .. }) = v
            else {
                panic!("not a structure: {v:?}")
            };
            *flags = map(*flags);
        }
    }

    // ---- scan ----

    #[test]
    fn the_scan_reads_every_block_once() {
        let fake = FakeAccessKeys::new();
        fake.fail_get(Block::ToggleKeys);

        let scan = scan_accessibility_keys(&fake, &same);

        assert_eq!(scan.read_error(ToggleShortcut), Some(ApiError { code: 5 }));
        assert_eq!(scan.read_error(ToggleKeys), Some(ApiError { code: 5 }));
        assert_eq!(scan.live(ToggleShortcut), None);
        assert_eq!(scan.block(Block::ToggleKeys), None);
        assert_eq!(scan.live(MouseSpeed), Some(Number(80)));
        assert_eq!(scan.read_error(MouseSpeed), None);
        assert_eq!(scan.live(StickyShortcut), Some(Flag(true)));
        assert_eq!(scan.live(KeyboardCues), Some(Flag(false)));
        assert_eq!(scan.live(NotificationTime), Some(Number(5)));
        assert_eq!(
            scan.block(Block::FilterKeys),
            Some(&fake.value(Block::FilterKeys))
        );
        assert!(scan.account_ok());
        assert_eq!(fake.calls(), Block::ALL.map(AkCall::Get).to_vec());

        let other = scan_accessibility_keys(&fake, &|| AccountCheck::Unknown("x".into()));
        assert!(!other.account_ok());
    }

    // ---- apply ----

    #[test]
    fn apply_reads_snapshots_writes_and_reads_back() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        let mut store = AkBackupStore::default();

        let r = apply(
            &fake,
            &mut store,
            &f,
            &[change(StickyShortcut, Flag(false))],
        );

        assert_eq!(r.issues, []);
        assert_errors_match(&r);
        assert_eq!(r.report.succeeded, ["sticky_shortcut"]);
        assert_eq!(fake.value(Block::StickyKeys), sticky(0x1FA));
        assert_eq!(store.original(USER, "sticky_shortcut"), Some(&Flag(true)));
        assert_eq!(load_ak_store(&store_path(&f)).unwrap(), store);
        assert_eq!(f.reg_files().len(), 1);
        assert_eq!(r.report.reg_backup_file.as_ref(), Some(&f.reg_files()[0]));
        assert_eq!(
            fake.calls(),
            [
                AkCall::Get(Block::StickyKeys),
                AkCall::Get(Block::StickyKeys),
                AkCall::Set(sticky(0x1FA)),
                AkCall::Get(Block::StickyKeys),
            ]
        );
    }

    #[test]
    fn an_empty_apply_makes_no_call_and_writes_no_file() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        let mut store = AkBackupStore::default();

        let r = apply(&fake, &mut store, &f, &[]);

        assert_eq!(r.issues, []);
        assert_eq!(fake.calls(), []);
        assert!(!store_path(&f).exists());
        assert!(f.reg_files().is_empty());
    }

    #[test]
    fn a_later_change_of_the_same_id_replaces_the_earlier_one() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        let mut store = AkBackupStore::default();

        let r = apply(
            &fake,
            &mut store,
            &f,
            &[
                change(MouseSpeed, Number(200)),
                change(MouseSpeed, Number(120)),
            ],
        );

        assert_eq!(r.issues, []);
        assert_eq!(fake.sets(), [mouse_speed(120)]);
        assert_eq!(r.report.succeeded, ["mouse_speed"]);
    }

    #[test]
    fn two_rows_of_one_structure_give_one_set() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        let mut store = AkBackupStore::default();

        let r = apply(
            &fake,
            &mut store,
            &f,
            &[
                change(StickySound, Flag(false)),
                change(StickyShortcut, Flag(false)),
            ],
        );

        assert_eq!(r.issues, []);
        assert_eq!(fake.sets(), [sticky(0x1FE & !0x4 & !0x40)]);
        assert_eq!(r.report.succeeded, ["sticky_shortcut", "sticky_sound"]);
        assert_eq!(store.original(USER, "sticky_shortcut"), Some(&Flag(true)));
        assert_eq!(store.original(USER, "sticky_sound"), Some(&Flag(true)));
    }

    #[test]
    fn rows_of_two_structures_are_written_in_catalog_order() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        let mut store = AkBackupStore::default();
        let seen = RefCell::new(Vec::new());
        let progress = |n: usize, total: usize, what: &str| {
            seen.borrow_mut().push((n, total, what.to_string()));
        };
        let mut o = opts(&f, &same);
        o.progress = &progress;

        let r = apply_accessibility_keys(
            &fake,
            &mut store,
            &[
                change(MouseSpeed, Number(120)),
                change(StickySound, Flag(false)),
            ],
            &o,
        );

        assert_eq!(r.issues, []);
        assert_eq!(fake.sets(), [sticky(0x1FE & !0x40), mouse_speed(120)]);
        assert_eq!(r.report.succeeded, ["sticky_sound", "mouse_speed"]);
        assert_eq!(
            seen.into_inner(),
            [
                (0, 2, "Sticky Keys".to_string()),
                (1, 2, "Mouse Keys".to_string()),
                (2, 2, "Apply finished".to_string()),
            ]
        );
    }

    #[test]
    fn the_set_carries_preserved_bits_and_fields_as_read() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        fake.put(BlockValue::Filter {
            flags: 0x7E | 0x100,
            wait: 1500,
            delay: 800,
            repeat: 300,
            bounce: 0,
        });
        fake.put(BlockValue::Mouse {
            flags: 0x1000003E,
            max_speed: 80,
            time_to_max: 3000,
            ctrl_speed: 7,
            reserved1: 0,
            reserved2: 0,
        });
        let mut store = AkBackupStore::default();

        let r = apply(
            &fake,
            &mut store,
            &f,
            &[
                change(FilterBeep, Flag(false)),
                change(MouseSpeed, Number(120)),
            ],
        );

        assert_eq!(r.issues, []);
        assert_eq!(
            fake.sets(),
            [
                BlockValue::Filter {
                    flags: 0x13E,
                    wait: 1500,
                    delay: 800,
                    repeat: 300,
                    bounce: 0,
                },
                BlockValue::Mouse {
                    flags: 0x1000003E,
                    max_speed: 120,
                    time_to_max: 3000,
                    ctrl_speed: 7,
                    reserved1: 0,
                    reserved2: 0,
                },
            ]
        );
    }

    #[test]
    fn a_hot_key_between_the_read_and_the_write_is_kept() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        // SKF_STICKYKEYSON goes on right after the step-3 read.
        fake.alter_after_get(Block::StickyKeys, 1, on_flags(|x| x | 0x1));
        let mut store = AkBackupStore::default();

        let r = apply(&fake, &mut store, &f, &[change(StickySound, Flag(false))]);

        assert_eq!(r.issues, []);
        let sets = fake.sets();
        assert_eq!(sets.len(), 1);
        let flags = sets[0].flags().unwrap();
        assert_ne!(flags & 0x1, 0, "the hot key's bit is kept");
        assert_eq!(flags & 0x40, 0);
        assert_eq!(sets[0], sticky((0x1FE | 0x1) & !0x40));
        assert_eq!(r.report.succeeded, ["sticky_sound"]);
    }

    /// Runs an apply that must be refused, from a fresh fake and fixture
    /// with one saved snapshot, and checks it wrote nothing anywhere.
    fn refusal(
        account: &dyn Fn() -> AccountCheck,
        changes: &[AkChange],
        setup: impl FnOnce(&FakeAccessKeys, &Fixture, &mut AkOptions<'_>),
    ) -> (Vec<AkIssue>, Vec<AkCall>) {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        let mut store = AkBackupStore::default();
        store.record_first(USER, "filter_beep", "x", Flag(true));
        save_ak_store(&store, &store_path(&f)).unwrap();
        let bytes = std::fs::read(store_path(&f)).unwrap();
        let before = store.clone();
        let mut o = opts(&f, account);
        setup(&fake, &f, &mut o);

        let r = apply_accessibility_keys(&fake, &mut store, changes, &o);

        assert_errors_match(&r);
        assert_eq!(fake.sets(), []);
        assert_eq!(store, before, "the store in memory");
        assert_eq!(
            std::fs::read(store_path(&f)).unwrap(),
            bytes,
            "the store file"
        );
        assert!(f.reg_files().is_empty());
        assert!(r.report.reg_backup_file.is_none());
        assert!(r.report.succeeded.is_empty());
        (r.issues, fake.calls())
    }

    #[test]
    fn every_refusal_writes_nothing() {
        let speed = [change(MouseSpeed, Number(120))];

        let (issues, calls) = refusal(&different, &speed, |_, _, _| {});
        assert_eq!(
            issues,
            [prob(AkProblem::WrongAccount {
                process: "PC\\Admin".into(),
                session: "PC\\Ana".into(),
            })]
        );
        assert_eq!(calls, []);

        let (issues, calls) = refusal(&same, &[change(MouseSpeed, Number(361))], |_, _, _| {});
        assert_eq!(
            issues,
            [prob(AkProblem::Invalid {
                id: MouseSpeed,
                rule: AkRule::OutOfRange { min: 10, max: 360 },
            })]
        );
        assert_eq!(calls, []);

        let (issues, calls) = refusal(&same, &[change(NotificationTime, Number(6))], |_, _, _| {});
        assert_eq!(
            issues,
            [prob(AkProblem::Invalid {
                id: NotificationTime,
                rule: AkRule::NotAChoice,
            })]
        );
        assert_eq!(calls, []);

        let (issues, calls) = refusal(&same, &[change(StickyKeys, Number(1))], |_, _, _| {});
        assert_eq!(
            issues,
            [prob(AkProblem::Invalid {
                id: StickyKeys,
                rule: AkRule::WrongShape,
            })]
        );
        assert_eq!(calls, []);

        let (issues, _) = refusal(&same, &speed, |fake, _, _| fake.fail_get(Block::MouseKeys));
        assert_eq!(
            issues,
            [prob(AkProblem::Unreadable {
                block: Block::MouseKeys,
                code: 5,
            })]
        );

        let (issues, _) = refusal(&same, &speed, |_, f, o| {
            let dir = f.tmp.join("a-dir");
            std::fs::create_dir_all(&dir).unwrap();
            o.store_path = dir;
        });
        assert!(
            matches!(
                issues.as_slice(),
                [AkIssue::Problem(AkProblem::NotSaved(_))]
            ),
            "{issues:?}"
        );

        let (issues, _) = refusal(&same, &speed, |_, f, o| {
            let file = f.tmp.join("a-file");
            std::fs::write(&file, "x").unwrap();
            o.reg_backup_dir = file;
        });
        assert!(
            matches!(
                issues.as_slice(),
                [AkIssue::Problem(AkProblem::NotSaved(_))]
            ),
            "{issues:?}"
        );
    }

    #[test]
    fn failures_are_reported_and_the_next_block_is_still_written() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        fake.fail_set(Block::StickyKeys);
        fake.fail_readback(Block::FilterKeys);
        // Windows keeps TKF_HOTKEYACTIVE on.
        fake.alter_on_set(Block::ToggleKeys, on_flags(|x| x | 0x4));
        let mut store = AkBackupStore::default();

        let r = apply(
            &fake,
            &mut store,
            &f,
            &[
                change(StickyShortcut, Flag(false)),
                change(FilterBeep, Flag(false)),
                change(ToggleShortcut, Flag(false)),
                change(NotificationTime, Number(30)),
            ],
        );

        assert_eq!(
            r.issues,
            [
                fail(AkFailure::SetFailed {
                    block: Block::StickyKeys,
                    code: 5
                }),
                fail(AkFailure::Unverified {
                    block: Block::FilterKeys,
                    code: 5
                }),
                fail(AkFailure::Mismatch {
                    id: ToggleShortcut,
                    wanted: Flag(false),
                    read: Flag(true),
                }),
            ]
        );
        assert_errors_match(&r);
        assert_eq!(r.report.succeeded, ["notification_time"]);
        assert_eq!(
            set_blocks(&fake),
            [
                Block::StickyKeys,
                Block::FilterKeys,
                Block::ToggleKeys,
                Block::MessageDuration
            ]
        );
        // Step 7: the refused SET and the mismatch read back the original,
        // the unverified write and the success keep theirs.
        assert_eq!(store.original(USER, "sticky_shortcut"), None);
        assert_eq!(store.original(USER, "filter_beep"), Some(&Flag(true)));
        assert_eq!(store.original(USER, "toggle_shortcut"), None);
        assert_eq!(store.original(USER, "notification_time"), Some(&Number(5)));
        assert_eq!(load_ak_store(&store_path(&f)).unwrap(), store);
    }

    #[test]
    fn a_failed_fresh_get_writes_nothing_to_that_structure() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        fake.fail_get_from(Block::MouseKeys, 2);
        let mut store = AkBackupStore::default();

        let r = apply(
            &fake,
            &mut store,
            &f,
            &[
                change(MouseSpeed, Number(120)),
                change(StickySound, Flag(false)),
            ],
        );

        assert_eq!(
            r.issues,
            [fail(AkFailure::Unreadable {
                block: Block::MouseKeys,
                code: 5
            })]
        );
        assert_errors_match(&r);
        assert_eq!(set_blocks(&fake), [Block::StickyKeys]);
        assert_eq!(fake.value(Block::MouseKeys), MOUSE_SEED);
        assert_eq!(r.report.succeeded, ["sticky_sound"]);
        assert_eq!(store.original(USER, "mouse_speed"), None);
        assert_eq!(store.original(USER, "sticky_sound"), Some(&Flag(true)));
        assert_eq!(load_ak_store(&store_path(&f)).unwrap(), store);
    }

    #[test]
    fn other_bits_changed_is_reported_once_and_names_untouched_rows() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        // Clears SKF_HOTKEYSOUND (0x10, set in the seed) and the shortcut.
        fake.alter_on_set(Block::StickyKeys, on_flags(|x| x & !0x14));
        let mut store = AkBackupStore::default();

        let r = apply(&fake, &mut store, &f, &[change(StickySound, Flag(false))]);

        assert_eq!(
            r.issues,
            [fail(AkFailure::OtherBitsChanged {
                block: Block::StickyKeys,
                changes: OtherChanges {
                    bits: 0x14,
                    fields: vec![],
                    rows: vec![(StickyShortcut, Flag(true), Flag(false))],
                },
            })]
        );
        assert_errors_match(&r);
        assert_eq!(r.report.succeeded, ["sticky_sound"]);
        assert_eq!(store.original(USER, "sticky_sound"), Some(&Flag(true)));
        assert!(!store.has_backup(USER, "sticky_shortcut"));
    }

    #[test]
    fn a_state_bit_windows_sets_is_not_a_failure() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        // MKF_LEFTBUTTONSEL flipped, MKF_LEFTBUTTONDOWN set.
        fake.alter_on_set(
            Block::MouseKeys,
            on_flags(|x| (x ^ 0x1000_0000) | 0x0100_0000),
        );
        // SKF_LWINLATCHED.
        fake.alter_on_set(Block::StickyKeys, on_flags(|x| x | 0x0040_0000));
        let mut store = AkBackupStore::default();

        let r = apply(
            &fake,
            &mut store,
            &f,
            &[
                change(MouseSpeed, Number(120)),
                change(StickySound, Flag(false)),
            ],
        );

        assert_eq!(fake.sets().len(), 2);
        assert_eq!(r.issues, []);
        assert_eq!(r.report.succeeded, ["sticky_sound", "mouse_speed"]);
    }

    #[test]
    fn keyboard_cues_held_unverified_or_mismatch() {
        let cases = [
            (Ok(false), fail(AkFailure::HeldByUiEffects), true),
            (
                Ok(true),
                fail(AkFailure::Mismatch {
                    id: KeyboardCues,
                    wanted: Flag(true),
                    read: Flag(false),
                }),
                // Read back at its original: forgotten (spec 5.5 step 7).
                false,
            ),
            (
                Err(ApiError { code: 5 }),
                fail(AkFailure::Unverified {
                    block: Block::KeyboardCues,
                    code: 5,
                }),
                true,
            ),
        ];
        for (ui, issue, kept) in cases {
            let f = fixture();
            let fake = FakeAccessKeys::new();
            fake.alter_on_set(Block::KeyboardCues, |v| *v = BlockValue::Cues(false));
            fake.set_ui_effects(ui);
            let mut store = AkBackupStore::default();

            let r = apply(&fake, &mut store, &f, &[change(KeyboardCues, Flag(true))]);

            assert_eq!(r.issues, [issue], "{ui:?}");
            assert_errors_match(&r);
            assert!(r.report.succeeded.is_empty());
            assert_eq!(
                fake.calls(),
                [
                    AkCall::Get(Block::KeyboardCues),
                    AkCall::Get(Block::KeyboardCues),
                    AkCall::Set(BlockValue::Cues(true)),
                    AkCall::Get(Block::KeyboardCues),
                    AkCall::UiEffects,
                ]
            );
            // Ruling R1: the step-3 read, whatever UI effects reads.
            let want = kept.then_some(&Flag(false));
            assert_eq!(store.original(USER, "keyboard_cues"), want, "{ui:?}");
            assert_eq!(load_ak_store(&store_path(&f)).unwrap(), store);
        }
    }

    #[test]
    fn a_second_apply_keeps_the_first_snapshot() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        let mut store = AkBackupStore::default();

        apply(&fake, &mut store, &f, &[change(MouseSpeed, Number(120))]);
        let first = store.clone();
        let r = apply(&fake, &mut store, &f, &[change(MouseSpeed, Number(200))]);

        assert_eq!(r.issues, []);
        assert_eq!(fake.value(Block::MouseKeys), mouse_speed(200));
        assert_eq!(store.original(USER, "mouse_speed"), Some(&Number(80)));
        assert_eq!(store, first, "the timestamp too");
    }

    #[test]
    fn a_value_back_at_its_original_is_forgotten() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        let mut store = AkBackupStore::default();

        apply(&fake, &mut store, &f, &[change(MouseSpeed, Number(120))]);
        assert!(store.has_backup(USER, "mouse_speed"));
        let r = apply(&fake, &mut store, &f, &[change(MouseSpeed, Number(80))]);

        assert_eq!(r.issues, []);
        assert_eq!(r.report.succeeded, ["mouse_speed"]);
        assert!(store.users.is_empty());
        assert_eq!(load_ak_store(&store_path(&f)).unwrap(), store);
    }

    #[test]
    fn a_refused_set_forgets_the_snapshot_it_took() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        fake.fail_set(Block::MouseKeys);
        let mut store = AkBackupStore::default();
        // An older snapshot whose original differs from the live value stays.
        store.record_first(USER, "mouse_acceleration", "x", Number(2000));

        let r = apply(
            &fake,
            &mut store,
            &f,
            &[
                change(MouseSpeed, Number(120)),
                change(MouseAcceleration, Number(4000)),
            ],
        );

        assert_eq!(
            r.issues,
            [fail(AkFailure::SetFailed {
                block: Block::MouseKeys,
                code: 5
            })]
        );
        assert_errors_match(&r);
        assert_eq!(fake.sets().len(), 1, "the attempt is logged");
        assert_eq!(store.original(USER, "mouse_speed"), None);
        assert_eq!(
            store.original(USER, "mouse_acceleration"),
            Some(&Number(2000))
        );
        assert_eq!(load_ak_store(&store_path(&f)).unwrap(), store);
    }

    #[test]
    fn english_lines_name_the_structure_and_the_values() {
        assert_eq!(
            Block::ALL.map(english_block),
            [
                "Sticky Keys",
                "Filter Keys",
                "Toggle Keys",
                "Mouse Keys",
                "Keyboard cues",
                "Notification time"
            ]
        );
        let line = |i: AkIssue| english_issue(&i);
        assert_eq!(
            line(fail(AkFailure::Mismatch {
                id: ToggleShortcut,
                wanted: Flag(false),
                read: Flag(true),
            })),
            "toggle_shortcut: Windows kept on instead of off"
        );
        assert_eq!(
            line(fail(AkFailure::Mismatch {
                id: MouseSpeed,
                wanted: Number(120),
                read: Number(80),
            })),
            "mouse_speed: Windows kept 80 instead of 120"
        );
        assert_eq!(
            line(fail(AkFailure::OtherBitsChanged {
                block: Block::StickyKeys,
                changes: OtherChanges {
                    bits: 0x14,
                    fields: vec![],
                    rows: vec![(StickyShortcut, Flag(true), Flag(false))],
                },
            })),
            "Sticky Keys: Windows changed other options \
             (bits 0x00000014; sticky_shortcut on -> off)"
        );
        assert_eq!(
            line(fail(AkFailure::OtherBitsChanged {
                block: Block::MouseKeys,
                changes: OtherChanges {
                    bits: 0x8,
                    fields: vec!["iMaxSpeed", "iCtrlSpeed"],
                    rows: vec![(MouseSpeed, Number(80), Number(120))],
                },
            })),
            "Mouse Keys: Windows changed other options \
             (bits 0x00000008; fields iMaxSpeed, iCtrlSpeed; mouse_speed 80 -> 120)"
        );
        assert_eq!(
            line(fail(AkFailure::HeldByUiEffects)),
            "keyboard_cues: Windows may keep this off while UI effects is off"
        );
        assert_eq!(
            line(fail(AkFailure::SetFailed {
                block: Block::StickyKeys,
                code: 5
            })),
            "Sticky Keys: Windows refused the change (error 5)"
        );
        assert_eq!(
            line(fail(AkFailure::Unverified {
                block: Block::FilterKeys,
                code: 5
            })),
            "Filter Keys: WinTune could not read the settings back (error 5)"
        );
        assert_eq!(
            line(fail(AkFailure::Unreadable {
                block: Block::MouseKeys,
                code: 5
            })),
            "Mouse Keys: not written, because Windows could not read the settings first (error 5)"
        );
        assert_eq!(
            line(fail(AkFailure::StoreNotSaved("disk full".into()))),
            "The change was made, but the saved originals could not be updated: disk full"
        );
        assert_eq!(
            line(prob(AkProblem::Unreadable {
                block: Block::MouseKeys,
                code: 5
            })),
            "Mouse Keys: Windows could not read these settings (error 5)"
        );
        assert_eq!(
            line(prob(AkProblem::Invalid {
                id: MouseSpeed,
                rule: AkRule::OutOfRange { min: 10, max: 360 },
            })),
            "mouse_speed: must be between 10 and 360"
        );
        assert_eq!(
            line(prob(AkProblem::Invalid {
                id: NotificationTime,
                rule: AkRule::NotAChoice,
            })),
            "notification_time: not one of the values WinTune offers"
        );
        assert_eq!(
            line(prob(AkProblem::Invalid {
                id: StickyKeys,
                rule: AkRule::WrongShape,
            })),
            "sticky_keys: not the right kind of value for this setting"
        );
        assert_eq!(
            line(prob(AkProblem::UnknownSetting("sticky".into()))),
            "sticky is a setting this version of WinTune does not know"
        );
        assert_eq!(
            line(prob(AkProblem::NoOriginal("filter_keys".into()))),
            "filter_keys: no original value is saved"
        );
        assert_eq!(
            line(prob(AkProblem::WrongAccount {
                process: "PC\\Admin".into(),
                session: "PC\\Ana".into(),
            })),
            "WinTune runs as PC\\Admin, but PC\\Ana is signed in"
        );
        assert_eq!(
            line(prob(AkProblem::AccountUnknown("x".into()))),
            "WinTune cannot tell which account is signed in (x), \
             so it does not change accessibility keys"
        );
        assert_eq!(
            line(prob(AkProblem::NotSaved("disk full".into()))),
            "Nothing applied: the originals or the .reg backup could not be saved (disk full)"
        );
    }

    // ---- restore ----

    #[test]
    fn restore_reports_bad_ids_and_restores_the_rest() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        fake.put(sticky(0x1FA));
        let mut store = AkBackupStore::default();
        store.record_first(USER, "sticky_shortcut", "x", Flag(true));
        store.record_first(USER, "mouse_speed", "x", Flag(true));

        let r = restore(
            &fake,
            &mut store,
            &f,
            &["sticky", "filter_keys", "sticky_shortcut", "mouse_speed"],
        );

        assert_eq!(
            r.issues,
            [
                prob(AkProblem::UnknownSetting("sticky".into())),
                prob(AkProblem::NoOriginal("filter_keys".into())),
                prob(AkProblem::Invalid {
                    id: MouseSpeed,
                    rule: AkRule::WrongShape,
                }),
            ]
        );
        assert_errors_match(&r);
        assert_eq!(fake.sets(), [sticky(0x1FE)]);
        assert_eq!(r.report.succeeded, ["sticky_shortcut"]);
        assert!(!store.has_backup(USER, "sticky_shortcut"));
        assert_eq!(store.original(USER, "mouse_speed"), Some(&Flag(true)));
        assert_eq!(load_ak_store(&store_path(&f)).unwrap(), store);
    }

    #[test]
    fn restore_leaves_the_other_rows_as_they_are_live() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        let mut store = AkBackupStore::default();
        store.record_first(USER, "sticky_sound", "x", Flag(true));
        fake.put(sticky(0x1FE & !0x4 & !0x40));

        let r = restore(&fake, &mut store, &f, &["sticky_sound"]);

        assert_eq!(r.issues, []);
        assert_eq!(fake.sets(), [sticky(0x1FE & !0x4)]);
        assert_eq!(r.report.succeeded, ["sticky_sound"]);
        assert!(store.users.is_empty());
    }

    #[test]
    fn restore_writes_an_out_of_range_original() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        let mut store = AkBackupStore::default();
        store.record_first(USER, "mouse_speed", "x", Number(400));

        let r = restore(&fake, &mut store, &f, &["mouse_speed"]);

        assert_eq!(r.issues, []);
        assert_eq!(fake.sets(), [mouse_speed(400)]);
        assert_eq!(r.report.succeeded, ["mouse_speed"]);
        assert!(store.users.is_empty());
    }

    #[test]
    fn restore_uses_one_set_per_structure_and_no_reg() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        let mut store = AkBackupStore::default();
        store.record_first(USER, "sticky_shortcut", "x", Flag(false));
        store.record_first(USER, "sticky_sound", "x", Flag(false));
        store.record_first(USER, "mouse_speed", "x", Number(120));
        store.record_first(USER, "notification_time", "x", Number(30));

        let r = restore(
            &fake,
            &mut store,
            &f,
            &[
                "notification_time",
                "mouse_speed",
                "sticky_sound",
                "sticky_shortcut",
                "sticky_sound",
            ],
        );

        assert_eq!(r.issues, []);
        assert_eq!(
            fake.calls(),
            [
                AkCall::Get(Block::StickyKeys),
                AkCall::Set(sticky(0x1FE & !0x4 & !0x40)),
                AkCall::Get(Block::StickyKeys),
                AkCall::Get(Block::MouseKeys),
                AkCall::Set(mouse_speed(120)),
                AkCall::Get(Block::MouseKeys),
                AkCall::Get(Block::MessageDuration),
                AkCall::Set(BlockValue::Duration(30)),
                AkCall::Get(Block::MessageDuration),
            ]
        );
        assert_eq!(
            r.report.succeeded,
            [
                "sticky_shortcut",
                "sticky_sound",
                "mouse_speed",
                "notification_time"
            ]
        );
        assert!(f.reg_files().is_empty());
        assert!(r.report.reg_backup_file.is_none());
        assert!(store.users.is_empty());
        assert_eq!(load_ak_store(&store_path(&f)).unwrap(), store);
    }

    #[test]
    fn a_restore_mismatch_keeps_the_snapshot() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        // Windows keeps TKF_HOTKEYACTIVE on.
        fake.alter_on_set(Block::ToggleKeys, on_flags(|x| x | 0x4));
        let mut store = AkBackupStore::default();
        store.record_first(USER, "toggle_shortcut", "x", Flag(false));
        let before = store.clone();

        let r = restore(&fake, &mut store, &f, &["toggle_shortcut"]);

        assert_eq!(
            r.issues,
            [fail(AkFailure::Mismatch {
                id: ToggleShortcut,
                wanted: Flag(false),
                read: Flag(true),
            })]
        );
        assert_errors_match(&r);
        assert_eq!(fake.sets(), [BlockValue::Toggle { flags: 0x3E & !0x4 }]);
        assert!(r.report.succeeded.is_empty());
        assert_eq!(store, before);
    }

    #[test]
    fn restore_as_the_wrong_account_calls_nothing() {
        let f = fixture();
        let fake = FakeAccessKeys::new();
        let mut store = AkBackupStore::default();
        store.record_first(USER, "sticky_shortcut", "x", Flag(false));
        let before = store.clone();
        let ids = vec!["sticky_shortcut".to_string()];

        let r = restore_accessibility_keys(&fake, &mut store, &ids, &opts(&f, &different));

        assert_eq!(
            r.issues,
            [prob(AkProblem::WrongAccount {
                process: "PC\\Admin".into(),
                session: "PC\\Ana".into(),
            })]
        );
        assert_errors_match(&r);
        assert_eq!(fake.calls(), []);
        assert_eq!(store, before);
        assert!(!store_path(&f).exists());
        assert!(f.reg_files().is_empty());
    }
}

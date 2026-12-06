//! Restore (spec 5.8): puts folders back at the originals saved in the
//! store, with Apply's safety order. Pass 1 checks each id on its own
//! (the live path's lock, the stored original), pass 2 checks the survivors
//! against each other and against the folders that stay where they are.
//! No snapshot is taken and no `.reg` is written; a snapshot is dropped
//! only after its readback matched. Reuses the `pub(super)` steps shared
//! with Apply.

use super::steps::{
    forget_and_save, gate, lock_problem, probe_live, read_live, write_and_read_back,
};
use super::{
    check_forms, check_overlap, final_forms, lock_of, normalize_path, PathFacts, PathKind,
    UfBackupStore, UfContext, UfId, UfOptions, UfProblem, UfReport, UfRule,
};
use std::collections::{BTreeMap, BTreeSet};

/// A pass-1 survivor: the string to SET (as saved), its accepted form and
/// the probe of that form.
struct Candidate {
    stored: String,
    accepted: String,
    facts: PathFacts,
}

/// The original of `id` as a candidate, or the reason it is refused.
fn check_original(
    api: &dyn super::FoldersApi,
    id: UfId,
    stored: &str,
) -> Result<Candidate, UfProblem> {
    // A UNC or relative original never reaches `probe`.
    let accepted = normalize_path(stored).map_err(|rule| UfProblem::Invalid { id, rule })?;
    let facts = api.probe(&accepted);
    match facts.kind {
        PathKind::NotProbed => Err(UfProblem::Invalid {
            id,
            rule: UfRule::NotFixedDrive,
        }),
        PathKind::Missing | PathKind::NotDir => Err(UfProblem::OriginalMissing {
            id,
            path: stored.to_string(),
        }),
        PathKind::Unreadable(code) => Err(UfProblem::Invalid {
            id,
            rule: UfRule::Unreadable(code),
        }),
        PathKind::Dir => Ok(Candidate {
            stored: stored.to_string(),
            accepted,
            facts,
        }),
    }
}

/// Sets each id back to its stored original, in catalog order, and forgets
/// the snapshot when the readback matches. An unknown id, an id without a
/// snapshot and an original that no longer qualifies are reported and
/// skipped while the others are restored; an id given twice is restored
/// once. Whole refusals (account, policy, an unreadable folder or places)
/// come before any SET.
pub fn restore_user_folders(
    api: &dyn super::FoldersApi,
    store: &mut UfBackupStore,
    ids: &[String],
    opts: &UfOptions,
) -> UfReport {
    let mut out = UfReport::default();
    let user = opts.user.as_str();

    // Unknown keys first, in the order given; known ones deduplicated.
    let mut wanted = BTreeSet::new();
    let mut unknown = Vec::new();
    for key in ids {
        match UfId::from_key(key) {
            Some(id) => {
                wanted.insert(id);
            }
            None => unknown.push(key.clone()),
        }
    }

    // 1-2. Account, then policy; then the fresh reads.
    let Some(policy) = gate(api, opts, &mut out) else {
        return out;
    };
    let Some((live, places)) = read_live(api, &mut out) else {
        return out;
    };
    for key in unknown {
        out.problem(UfProblem::UnknownSetting(key));
    }

    // Pass 1: the six live paths are probed once (an untouched folder's
    // junction counts for overlap), then each id on its own. Refusals are
    // kept per id and reported in catalog order after pass 2.
    let live_probes = probe_live(api, &live);
    let mut refused: BTreeMap<UfId, UfProblem> = BTreeMap::new();
    let mut survivors: BTreeMap<UfId, Candidate> = BTreeMap::new();
    for &id in &wanted {
        let Some(stored) = store.original(user, id.key()) else {
            refused.insert(id, UfProblem::NoOriginal(id.key().to_string()));
            continue;
        };
        let live_path = live.get(&id).map_or("", String::as_str);
        let lock = lock_of(id, live_path, live_probes.get(&id), &places, &policy);
        if let Some(lock) = lock {
            refused.insert(id, lock_problem(id, lock));
            continue;
        }
        match check_original(api, id, stored) {
            Ok(candidate) => {
                survivors.insert(id, candidate);
            }
            Err(problem) => {
                refused.insert(id, problem);
            }
        }
    }

    // Pass 2: each original is checked against every folder's live path
    // (a refused or failed id stays where it is, and a SET lands while the
    // others are still there, as in Apply) and against the other survivors'
    // originals, and their final forms when probed. An id refused here
    // still counts for the others.
    let pending: BTreeMap<UfId, String> = survivors
        .iter()
        .map(|(&id, c)| (id, c.accepted.clone()))
        .collect();
    let originals = survivors.iter().map(|(&id, c)| (id, &c.facts));
    let finals = final_forms(live_probes.iter().map(|(&id, f)| (id, f)).chain(originals));
    let ctx = UfContext {
        live: &live,
        pending: &pending,
        finals: &finals,
        places: &places,
    };
    for (&id, c) in &survivors {
        let rule = check_forms(&c.accepted, &c.facts)
            .iter()
            .find_map(|form| check_overlap(id, form, &ctx));
        if let Some(rule) = rule {
            refused.insert(id, UfProblem::Invalid { id, rule });
        }
    }
    for problem in refused.values() {
        out.problem(problem.clone());
    }

    // Write in catalog order; the store already holds the snapshots.
    let saved = store.clone();
    let targets: Vec<(UfId, &Candidate)> = survivors
        .iter()
        .filter(|(id, _)| !refused.contains_key(id))
        .map(|(&id, c)| (id, c))
        .collect();
    let total = targets.len();
    let mut after = Vec::new();
    for (n, (id, c)) in targets.into_iter().enumerate() {
        (opts.progress)(n, total, id.english_title());
        let from = live.get(&id).map_or("", String::as_str);
        let written = write_and_read_back(api, id, from, &c.stored, false, &mut out);
        if let Some(path) = written.after(from) {
            after.push((id, path));
        }
    }
    forget_and_save(store, &saved, &after, opts, &mut out);
    (opts.progress)(total, total, "Restore finished");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysparams::AccountCheck;
    use crate::user_folders::fake::{FakeFolders, UfCall, FAKE_ERROR};
    use crate::user_folders::store::test_support::{fixture, store_path, Fixture, USER};
    use crate::user_folders::{
        english_issue, load_uf_store, save_uf_store, FoldersApi, Places, PolicyState, UfFailure,
        UfIssue,
    };
    use std::cell::RefCell;
    use UfId::*;

    const DL: &str = r"C:\Users\Demo\Downloads";

    fn same() -> AccountCheck {
        AccountCheck::Same
    }

    fn invalid(id: UfId, rule: UfRule) -> UfIssue {
        UfIssue::Problem(UfProblem::Invalid { id, rule })
    }

    fn problem(p: UfProblem) -> UfIssue {
        UfIssue::Problem(p)
    }

    fn dir_facts(path: &str, drive: u32, final_path: Option<&str>) -> PathFacts {
        PathFacts {
            kind: PathKind::Dir,
            drive,
            volume_root: Some(format!("{}:\\", &path[..1])),
            final_path: final_path.map(String::from),
        }
    }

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

        /// A saved snapshot; the store is also on disk.
        fn snap(&mut self, key: &str, original: &str) {
            self.store
                .record_first(USER, key, "x", original.to_string());
            save_uf_store(&self.store, &store_path(&self.f)).unwrap();
        }

        fn restore_with(&mut self, ids: &[&str], account: AccountCheck) -> UfReport {
            let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
            let account = move || account.clone();
            let progress = |i: usize, n: usize, title: &str| {
                self.progress.borrow_mut().push((i, n, title.to_string()))
            };
            let opts = UfOptions {
                user: USER.into(),
                store_path: store_path(&self.f),
                reg_backup_dir: self.f.reg_dir(),
                reg_source: &self.f.source,
                account: &account,
                progress: &progress,
            };
            let r = restore_user_folders(&self.fake, &mut self.store, &ids, &opts);
            assert_eq!(r.report.errors.len(), r.issues.len(), "{:?}", r.issues);
            for (line, issue) in r.report.errors.iter().zip(&r.issues) {
                assert_eq!(line, &english_issue(issue));
            }
            r
        }

        fn restore(&mut self, ids: &[&str]) -> UfReport {
            self.restore_with(ids, same())
        }

        fn original(&self, key: &str) -> Option<&str> {
            self.store.original(USER, key).map(String::as_str)
        }

        fn on_disk(&self) -> UfBackupStore {
            load_uf_store(&store_path(&self.f)).unwrap()
        }

        fn sets(&self) -> Vec<(UfId, String)> {
            self.fake.sets()
        }
    }

    fn onedrive_places() -> Places {
        let mut places = FakeFolders::new().places().unwrap();
        places.onedrive = vec![r"C:\Users\Demo\OneDrive".to_string()];
        places
    }

    #[test]
    fn restore_reports_bad_ids_and_restores_the_rest() {
        let mut h = H::new();
        h.fake.put(Downloads, r"D:\Downloads");
        h.snap("downloads", DL);
        h.snap("music", r"E:\Gone");

        let r = h.restore(&["nope", "documents", "music", "downloads", "downloads"]);

        assert_eq!(
            r.issues,
            [
                UfIssue::Problem(UfProblem::UnknownSetting("nope".into())),
                UfIssue::Problem(UfProblem::NoOriginal("documents".into())),
                UfIssue::Problem(UfProblem::OriginalMissing {
                    id: Music,
                    path: r"E:\Gone".into()
                }),
            ]
        );
        assert_eq!(h.sets(), [(Downloads, DL.to_string())]);
        assert_eq!(r.done, [Downloads]);
        assert_eq!(
            r.report.succeeded,
            [r"Downloads: D:\Downloads → C:\Users\Demo\Downloads"]
        );
        assert_eq!(h.original("downloads"), None);
        assert_eq!(h.original("music"), Some(r"E:\Gone"));
        assert_eq!(h.on_disk(), h.store);
        assert_eq!(
            *h.progress.borrow(),
            [
                (0, 1, "Downloads".to_string()),
                (1, 1, "Restore finished".to_string())
            ]
        );
    }

    #[test]
    fn whole_refusals_call_no_set() {
        let case = |setup: &dyn Fn(&FakeFolders), account: AccountCheck| {
            let mut h = H::new();
            h.fake.put(Downloads, r"D:\Downloads");
            h.snap("downloads", DL);
            setup(&h.fake);
            let before = h.store.clone();
            let r = h.restore_with(&["downloads"], account);
            assert!(h.sets().is_empty());
            assert!(r.done.is_empty());
            assert_eq!(h.store, before);
            assert_eq!(h.on_disk(), before);
            (r.issues, h.fake.calls())
        };
        let none = |_: &FakeFolders| {};

        let different = AccountCheck::Different {
            process: "PC\\admin".into(),
            session: "PC\\me".into(),
        };
        let (issues, calls) = case(&none, different);
        assert_eq!(
            issues,
            [problem(UfProblem::WrongAccount {
                process: "PC\\admin".into(),
                session: "PC\\me".into()
            })]
        );
        assert!(calls.is_empty(), "{calls:?}");

        let blocked = |f: &FakeFolders| {
            f.set_policy(Ok(PolicyState {
                personal_dir_change_disabled: true,
                ..PolicyState::default()
            }))
        };
        assert_eq!(
            case(&blocked, same()).0,
            [problem(UfProblem::PolicyBlocked)]
        );

        let unreadable_policy = |f: &FakeFolders| f.set_policy(Err(FAKE_ERROR));
        assert_eq!(
            case(&unreadable_policy, same()).0,
            [problem(UfProblem::PolicyUnknown(FAKE_ERROR.code))]
        );

        let videos = |f: &FakeFolders| f.fail_get(Videos);
        assert_eq!(
            case(&videos, same()).0,
            [problem(UfProblem::Unreadable {
                what: crate::user_folders::UfRead::Folder(Videos),
                code: FAKE_ERROR.code
            })]
        );

        let places = |f: &FakeFolders| f.set_places(Err(FAKE_ERROR));
        assert_eq!(
            case(&places, same()).0,
            [problem(UfProblem::Unreadable {
                what: crate::user_folders::UfRead::Places,
                code: FAKE_ERROR.code
            })]
        );
    }

    #[test]
    fn a_locked_row_is_refused_and_the_others_restored() {
        let mut h = H::new();
        h.fake.set_places(Ok(onedrive_places()));
        h.fake.put(Pictures, r"C:\Users\Demo\OneDrive\Pictures");
        h.fake.put(Downloads, r"D:\Downloads");
        h.fake.add_dir(r"D:\Pics");
        h.snap("pictures", r"D:\Pics");
        h.snap("downloads", DL);

        let r = h.restore(&["pictures", "downloads"]);

        assert_eq!(
            r.issues,
            [problem(UfProblem::ManagedByOneDrive {
                id: Pictures,
                by_policy: false
            })]
        );
        assert_eq!(h.sets(), [(Downloads, DL.to_string())]);
        assert_eq!(h.original("pictures"), Some(r"D:\Pics"));

        // A mapped network drive: only the live probe tells (ruling F11).
        let mut h = H::new();
        h.fake.put(Music, r"Z:\Music");
        h.fake
            .put_facts(r"Z:\Music", dir_facts(r"Z:\Music", 4, None));
        h.snap("music", r"C:\Users\Demo\Music");

        let r = h.restore(&["music"]);

        assert_eq!(r.issues, [problem(UfProblem::ManagedNetwork { id: Music })]);
        assert!(!h.fake.calls().iter().any(|c| matches!(c, UfCall::Set(..))));
        assert_eq!(h.original("music"), Some(r"C:\Users\Demo\Music"));
    }

    #[test]
    fn overlap_is_checked_on_both_forms_and_among_survivors() {
        // The final form of a junction lands inside Documents.
        let mut h = H::new();
        h.fake.put_facts(
            r"D:\Link",
            dir_facts(r"D:\Link", 3, Some(r"\\?\C:\Users\Demo\Documents\M")),
        );
        h.snap("music", r"D:\Link");
        let r = h.restore(&["music"]);
        assert_eq!(
            r.issues,
            [invalid(Music, UfRule::InsideOther { other: Documents })]
        );
        assert!(h.sets().is_empty());

        // Two originals that overlap each other: both refused, whatever the
        // order of the ids.
        for ids in [["downloads", "music"], ["music", "downloads"]] {
            let mut h = H::new();
            h.fake.add_dir(r"D:\A");
            h.fake.add_dir(r"D:\A\M");
            h.snap("downloads", r"D:\A");
            h.snap("music", r"D:\A\M");
            let r = h.restore(&ids);
            assert_eq!(
                r.issues,
                [
                    invalid(Downloads, UfRule::ContainsOther { other: Music }),
                    invalid(Music, UfRule::InsideOther { other: Downloads }),
                ]
            );
            assert!(h.sets().is_empty());
            assert_eq!(h.original("music"), Some(r"D:\A\M"));
        }

        // An id refused in pass 1 does not block the others.
        let mut h = H::new();
        h.fake.add_dir(r"D:\A");
        h.snap("downloads", r"D:\A");
        h.snap("music", r"D:\A\M");
        let r = h.restore(&["downloads", "music"]);
        assert_eq!(
            r.issues,
            [problem(UfProblem::OriginalMissing {
                id: Music,
                path: r"D:\A\M".into()
            })]
        );
        assert_eq!(h.sets(), [(Downloads, r"D:\A".to_string())]);
    }

    #[test]
    fn an_original_behind_another_live_junction_is_refused() {
        let mut h = H::new();
        h.fake.put(Music, r"D:\MLink");
        h.fake.put_facts(
            r"D:\MLink",
            dir_facts(r"D:\MLink", 3, Some(r"\\?\E:\RealMusic")),
        );
        h.fake.put_facts(
            r"E:\RealMusic",
            dir_facts(r"E:\RealMusic", 3, Some(r"\\?\E:\RealMusic")),
        );
        h.snap("music", r"C:\Users\Demo\Music");
        h.snap("downloads", r"E:\RealMusic");

        let r = h.restore(&["downloads", "music"]);

        assert_eq!(
            r.issues,
            [invalid(Downloads, UfRule::SameAsOther { other: Music })]
        );
        assert_eq!(h.sets(), [(Music, r"C:\Users\Demo\Music".to_string())]);
    }

    #[test]
    fn an_untouched_folder_behind_a_junction_blocks_a_restore() {
        // Music, not restored, lives behind a junction to `D:\Data\Music`.
        let mut h = H::new();
        h.fake.put(Music, r"D:\Link");
        h.fake.put_facts(
            r"D:\Link",
            dir_facts(r"D:\Link", 3, Some(r"\\?\D:\Data\Music")),
        );
        h.fake.put(Downloads, r"D:\X");
        h.fake.add_dir(r"D:\Data\Music");
        h.snap("downloads", r"D:\Data\Music");

        let r = h.restore(&["downloads"]);

        assert_eq!(
            r.issues,
            [invalid(Downloads, UfRule::SameAsOther { other: Music })]
        );
        assert!(!h.fake.calls().iter().any(|c| matches!(c, UfCall::Set(..))));
        assert_eq!(h.original("downloads"), Some(r"D:\Data\Music"));
    }

    #[test]
    fn an_id_refused_in_pass_2_still_counts_where_it_is() {
        let mut h = H::new();
        h.fake.put(Music, r"C:\Data\Music");
        h.fake.add_dir(r"C:\Data\Music");
        h.fake.add_dir(r"C:\Data");
        h.fake.add_dir(r"C:\Users\Demo\Documents\M");
        h.snap("music", r"C:\Users\Demo\Documents\M");
        h.snap("downloads", r"C:\Data");

        let r = h.restore(&["downloads", "music"]);

        assert_eq!(
            r.issues,
            [
                invalid(Downloads, UfRule::ContainsOther { other: Music }),
                invalid(Music, UfRule::InsideOther { other: Documents }),
            ]
        );
        assert!(h.sets().is_empty());
    }

    #[test]
    fn an_original_equal_to_another_restored_live_path_is_refused() {
        // A swap goes through a duplicate state, as Apply refuses it.
        let mut h = H::new();
        h.fake.put(Documents, r"D:\Docs");
        h.fake.put(Downloads, r"D:\Dl");
        h.fake.add_dir(r"D:\Docs");
        h.fake.add_dir(r"D:\Dl");
        h.snap("downloads", r"D:\Docs");
        h.snap("documents", r"D:\Dl");

        let r = h.restore(&["downloads", "documents"]);

        assert_eq!(
            r.issues,
            [
                invalid(Documents, UfRule::SameAsOther { other: Downloads }),
                invalid(Downloads, UfRule::SameAsOther { other: Documents }),
            ]
        );
        assert!(h.sets().is_empty());

        // One id restored away does not free its place for the other.
        let mut h = H::new();
        h.fake.put(Documents, r"D:\Docs");
        h.fake.add_dir(r"D:\Docs");
        h.fake.add_dir(r"D:\Elsewhere");
        h.snap("downloads", r"D:\Docs");
        h.snap("documents", r"D:\Elsewhere");

        let r = h.restore(&["downloads", "documents"]);

        assert_eq!(
            r.issues,
            [invalid(Downloads, UfRule::SameAsOther { other: Documents })]
        );
        assert_eq!(h.sets(), [(Documents, r"D:\Elsewhere".to_string())]);
    }

    #[test]
    fn a_nested_original_is_refused() {
        let mut h = H::new();
        h.fake.put(Documents, r"D:\Docs");
        h.fake.add_dir(r"D:\Docs");
        h.fake.add_dir(r"D:\Docs\Music");
        h.snap("music", r"D:\Docs\Music");

        let r = h.restore(&["music"]);

        assert_eq!(
            r.issues,
            [invalid(Music, UfRule::InsideOther { other: Documents })]
        );
        assert!(r.report.errors[0].contains("Documents"), "{:?}", r.report);
        assert!(h.sets().is_empty());
    }

    #[test]
    fn no_new_choice_rules_on_restore() {
        let mut h = H::new();
        h.fake.set_places(Ok(onedrive_places()));
        h.fake.add_dir(r"C:\Users\Demo\OneDrive\Music");
        h.fake.add_dir(r"F:\");
        h.snap("music", r"C:\Users\Demo\OneDrive\Music");
        h.snap("videos", r"F:\");

        let r = h.restore(&["music", "videos"]);

        assert_eq!(r.issues, []);
        assert_eq!(
            h.sets(),
            [
                (Music, r"C:\Users\Demo\OneDrive\Music".to_string()),
                (Videos, r"F:\".to_string())
            ]
        );
        assert_eq!(r.done, [Music, Videos]);
    }

    #[test]
    fn a_removable_original_is_checked_and_restored() {
        let mut h = H::new();
        h.fake.put(Documents, r"D:\Docs");
        h.fake.add_dir(r"D:\Docs");
        h.fake
            .put_facts(r"F:\Docs", dir_facts(r"F:\Docs", 2, Some(r"\\?\F:\Docs")));
        h.snap("documents", r"F:\Docs");

        let r = h.restore(&["documents"]);

        assert_eq!(r.issues, []);
        assert_eq!(h.sets(), [(Documents, r"F:\Docs".to_string())]);
        let calls = h.fake.calls();
        assert_eq!(
            calls[calls.len() - 2..],
            [
                UfCall::Set(Documents, r"F:\Docs".into()),
                UfCall::Get(Documents)
            ]
        );
        assert_eq!(r.done, [Documents]);
        assert_eq!(h.original("documents"), None);
        assert_eq!(h.on_disk(), UfBackupStore::default());

        // Missing on the removable drive: refused like a fixed one.
        let mut h = H::new();
        h.fake.put(Documents, r"D:\Docs");
        h.fake.put_facts(
            r"F:\Docs",
            PathFacts {
                kind: PathKind::Missing,
                final_path: None,
                ..dir_facts(r"F:\Docs", 2, None)
            },
        );
        h.snap("documents", r"F:\Docs");
        let r = h.restore(&["documents"]);
        assert_eq!(
            r.issues,
            [problem(UfProblem::OriginalMissing {
                id: Documents,
                path: r"F:\Docs".into()
            })]
        );
        assert!(h.sets().is_empty());
        assert_eq!(h.original("documents"), Some(r"F:\Docs"));
    }

    #[test]
    fn an_original_on_a_network_drive_is_not_probed_and_refused() {
        let mut h = H::new();
        h.fake.put(Documents, r"D:\Docs");
        h.fake.add_dir(r"D:\Docs");
        h.fake
            .put_facts(r"Z:\Docs", dir_facts(r"Z:\Docs", 4, Some(r"\\?\Z:\Docs")));
        h.snap("documents", r"Z:\Docs");

        let r = h.restore(&["documents"]);

        assert_eq!(r.issues, [invalid(Documents, UfRule::NotFixedDrive)]);
        assert!(h.sets().is_empty());
        assert_eq!(h.original("documents"), Some(r"Z:\Docs"));
    }

    #[test]
    fn a_stored_unc_or_relative_original_is_refused_without_a_probe() {
        let mut h = H::new();
        h.fake.put_facts(
            r"F:\Data",
            PathFacts {
                kind: PathKind::NotProbed,
                ..dir_facts(r"F:\Data", 4, None)
            },
        );
        h.snap("music", r"\\srv\m");
        h.snap("videos", r"rel\v");
        h.snap("downloads", r"F:\Data");

        let r = h.restore(&["videos", "music", "downloads"]);

        assert_eq!(
            r.issues,
            [
                invalid(Downloads, UfRule::NotFixedDrive),
                invalid(Music, UfRule::NetworkPath),
                invalid(Videos, UfRule::NotAbsolute),
            ]
        );
        let calls = h.fake.calls();
        assert!(!calls.contains(&UfCall::Probe(r"\\srv\m".into())));
        assert!(!calls.contains(&UfCall::Probe(r"rel\v".into())));
        assert!(h.sets().is_empty());
    }

    #[test]
    fn restore_never_creates_and_writes_no_reg() {
        let mut h = H::new();
        h.fake.put(Downloads, r"D:\Downloads");
        h.snap("downloads", DL);

        let r = h.restore(&["downloads"]);

        assert_eq!(r.issues, []);
        assert!(!h
            .fake
            .calls()
            .iter()
            .any(|c| matches!(c, UfCall::Create(_))));
        assert!(h.f.reg_files().is_empty());
        assert!(r.report.reg_backup_file.is_none());
        assert_eq!(h.store, UfBackupStore::default());
        assert_eq!(h.on_disk(), UfBackupStore::default());
    }

    #[test]
    fn a_restore_mismatch_keeps_the_snapshot() {
        let mut h = H::new();
        h.fake.put(Downloads, r"D:\Downloads");
        h.fake.keep_on_set(Downloads, r"D:\Other");
        h.snap("downloads", DL);
        let before = h.store.clone();

        let r = h.restore(&["downloads"]);

        assert_eq!(
            r.issues,
            [UfIssue::Failure(UfFailure::Mismatch {
                id: Downloads,
                wanted: DL.into(),
                read: r"D:\Other".into()
            })]
        );
        assert!(r.done.is_empty());
        assert_eq!(h.original("downloads"), Some(DL));
        assert_eq!(h.on_disk(), before);
    }
}

//! The validation rules of an accepted path (spec 5.3) and the row locks
//! (spec 5.9). Pure: the engine gathers the facts.

use std::collections::BTreeMap;

use super::{
    final_form, is_inside, path_key, same_path, FinalForm, PathFacts, PathKind, Places,
    PolicyState, UfId, UfLock, UfRule, DRIVE_FIXED, DRIVE_REMOTE,
};

/// The other folders a choice is compared with.
pub struct UfContext<'a> {
    pub live: &'a BTreeMap<UfId, String>,
    /// The targets of the other changes in this Apply, or the stored paths
    /// of the other pass-1 survivors in a Restore.
    pub pending: &'a BTreeMap<UfId, String>,
    /// The local final forms of the live and pending paths that were
    /// probed (`final_forms`), so two names of one directory (a junction)
    /// meet in the overlap rules.
    pub finals: &'a BTreeMap<UfId, Vec<String>>,
    pub places: &'a Places,
}

/// The local final form of a probe, when its canonical path has one.
fn local_final(facts: &PathFacts) -> Option<String> {
    match facts.final_path.as_deref().map(final_form) {
        Some(FinalForm::Local(f)) => Some(f),
        _ => None,
    }
}

/// `[target]` plus the local final form when the canonical path has one.
pub fn check_forms(target: &str, facts: &PathFacts) -> Vec<String> {
    let mut forms = vec![target.to_string()];
    forms.extend(local_final(facts));
    forms
}

/// The local final form of each probe, gathered by id, for
/// `UfContext::finals`. A probe without one adds nothing.
pub fn final_forms<'f>(
    probes: impl IntoIterator<Item = (UfId, &'f PathFacts)>,
) -> BTreeMap<UfId, Vec<String>> {
    let mut finals: BTreeMap<UfId, Vec<String>> = BTreeMap::new();
    for (id, facts) in probes {
        if let Some(f) = local_final(facts) {
            finals.entry(id).or_default().push(f);
        }
    }
    finals
}

/// The first rule `target` (an accepted form) breaks, in spec 5.3 order.
pub fn check_target(
    id: UfId,
    target: &str,
    facts: &PathFacts,
    is_default: bool,
    ctx: &UfContext,
) -> Option<UfRule> {
    if let PathKind::Unreadable(code) = facts.kind {
        return Some(UfRule::Unreadable(code));
    }
    if facts.drive != DRIVE_FIXED {
        return Some(UfRule::NotFixedDrive);
    }
    match facts.kind {
        PathKind::Missing if !is_default => return Some(UfRule::Missing),
        PathKind::NotDir => return Some(UfRule::NotADirectory),
        PathKind::NotProbed => return Some(UfRule::Unreadable(0)),
        _ => {}
    }
    match facts.final_path.as_deref().map(final_form) {
        Some(FinalForm::Network) => return Some(UfRule::NetworkPath),
        Some(FinalForm::Other) => return Some(UfRule::NotAbsolute),
        _ => {}
    }
    let forms = check_forms(target, facts);
    let is_root = |p: &str| p.len() == 3 && p.ends_with(":\\");
    if is_root(target)
        || forms.iter().any(|f| {
            facts
                .volume_root
                .as_deref()
                .is_some_and(|root| same_path(f, root))
        })
    {
        return Some(UfRule::DriveRoot);
    }
    if let Some(rule) = forms.iter().find_map(|f| check_overlap(id, f, ctx)) {
        return Some(rule);
    }
    let profile = &ctx.places.profile;
    if forms
        .iter()
        .any(|f| same_path(f, profile) || is_inside(profile, f))
    {
        return Some(UfRule::ProfileRoot);
    }
    if forms.iter().any(|f| {
        ctx.places
            .protected
            .iter()
            .any(|p| same_path(f, p) || is_inside(f, p) || is_inside(p, f))
    }) {
        return Some(UfRule::SystemLocation);
    }
    if forms.iter().any(|f| {
        ctx.places
            .onedrive
            .iter()
            .any(|o| same_path(f, o) || is_inside(f, o))
    }) {
        return Some(UfRule::InsideOneDrive);
    }
    None
}

/// Overlap of `form` with every other folder's live and pending path, and
/// with their final forms when known: a hit on either is the same rule.
pub fn check_overlap(id: UfId, form: &str, ctx: &UfContext) -> Option<UfRule> {
    for other in UfId::ALL.into_iter().filter(|g| *g != id) {
        let written = [ctx.live.get(&other), ctx.pending.get(&other)];
        let finals = ctx.finals.get(&other).into_iter().flatten();
        for p in written.into_iter().flatten().chain(finals) {
            if path_key(form) == path_key(p) {
                return Some(UfRule::SameAsOther { other });
            }
            if is_inside(form, p) {
                return Some(UfRule::InsideOther { other });
            }
            if is_inside(p, form) {
                return Some(UfRule::ContainsOther { other });
            }
        }
    }
    None
}

/// Why the row cannot be edited, if it cannot (spec 5.9).
pub fn lock_of(
    id: UfId,
    live: &str,
    live_facts: Option<&PathFacts>,
    places: &Places,
    policy: &PolicyState,
) -> Option<UfLock> {
    if live.starts_with(r"\\") || live_facts.is_some_and(|f| f.drive == DRIVE_REMOTE) {
        return Some(UfLock::Network);
    }
    if places
        .onedrive
        .iter()
        .any(|o| same_path(live, o) || is_inside(live, o))
    {
        return Some(UfLock::OneDrive {
            by_policy: policy.kfm_block_opt_out && id.kfm_folder(),
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::user_folders::{drive_root_of, normalize_path};

    fn dir(path: &str) -> PathFacts {
        PathFacts {
            kind: PathKind::Dir,
            drive: 3,
            volume_root: Some(drive_root_of(path)),
            final_path: Some(format!(r"\\?\{path}")),
        }
    }

    fn places() -> Places {
        Places {
            profile: r"C:\Users\U".into(),
            protected: [
                r"C:\Windows",
                r"C:\Program Files",
                r"C:\Program Files (x86)",
                r"C:\ProgramData",
                r"C:\Users\U\AppData\Roaming",
                r"C:\Users\U\AppData\Local",
            ]
            .map(String::from)
            .into(),
            onedrive: vec![r"C:\Users\U\OneDrive".into()],
        }
    }

    fn live() -> BTreeMap<UfId, String> {
        UfId::ALL
            .into_iter()
            .map(|id| (id, format!(r"C:\Users\U\{}", id.default_leaf())))
            .collect()
    }

    fn check(
        id: UfId,
        target: &str,
        facts: &PathFacts,
        is_default: bool,
        live: &BTreeMap<UfId, String>,
        pending: &BTreeMap<UfId, String>,
    ) -> Option<UfRule> {
        let places = places();
        let ctx = UfContext {
            live,
            pending,
            finals: &BTreeMap::new(),
            places: &places,
        };
        check_target(id, target, facts, is_default, &ctx)
    }

    fn simple(target: &str, facts: &PathFacts) -> Option<UfRule> {
        check(
            UfId::Downloads,
            target,
            facts,
            false,
            &live(),
            &BTreeMap::new(),
        )
    }

    #[test]
    fn existence_and_drive_type() {
        let t = r"D:\Data";
        let with = |kind, drive| PathFacts {
            kind,
            drive,
            ..dir(t)
        };
        assert_eq!(
            simple(t, &with(PathKind::Missing, 3)),
            Some(UfRule::Missing)
        );
        assert_eq!(
            simple(t, &with(PathKind::NotDir, 3)),
            Some(UfRule::NotADirectory)
        );
        for drive in [0, 1, 2, 4, 5, 6] {
            assert_eq!(
                simple(t, &with(PathKind::Dir, drive)),
                Some(UfRule::NotFixedDrive),
                "{drive}"
            );
        }
        assert_eq!(simple(t, &with(PathKind::Dir, 3)), None);
        assert_eq!(
            simple(t, &with(PathKind::NotProbed, 4)),
            Some(UfRule::NotFixedDrive)
        );
        assert_eq!(
            simple(t, &with(PathKind::NotProbed, 3)),
            Some(UfRule::Unreadable(0))
        );
        assert_eq!(
            simple(t, &with(PathKind::Unreadable(5), 3)),
            Some(UfRule::Unreadable(5))
        );
    }

    #[test]
    fn the_windows_default_waives_only_missing() {
        let t = r"D:\Data";
        let missing = PathFacts {
            kind: PathKind::Missing,
            ..dir(t)
        };
        let not_dir = PathFacts {
            kind: PathKind::NotDir,
            ..dir(t)
        };
        let (l, p) = (live(), BTreeMap::new());
        assert_eq!(check(UfId::Downloads, t, &missing, true, &l, &p), None);
        assert_eq!(
            check(UfId::Downloads, t, &not_dir, true, &l, &p),
            Some(UfRule::NotADirectory)
        );
    }

    #[test]
    fn drive_roots() {
        assert_eq!(simple(r"D:\", &dir(r"D:\")), Some(UfRule::DriveRoot));
        let mount = PathFacts {
            volume_root: Some(r"C:\Mnt\Vol\".into()),
            ..dir(r"C:\Mnt\Vol")
        };
        assert_eq!(simple(r"C:\Mnt\Vol", &mount), Some(UfRule::DriveRoot));
        assert_eq!(simple(r"D:\Data", &dir(r"D:\Data")), None);
    }

    #[test]
    fn overlap_with_live_and_pending() {
        let (l, none) = (live(), BTreeMap::new());
        let run = |t: &str| check(UfId::Downloads, t, &dir(t), false, &l, &none);
        assert_eq!(
            run(r"C:\Users\U\Music"),
            Some(UfRule::SameAsOther { other: UfId::Music })
        );
        assert_eq!(
            run(r"C:\Users\U\Music\x"),
            Some(UfRule::InsideOther { other: UfId::Music })
        );
        assert_eq!(run(r"C:\Users\U\Downloads\Sub"), None);

        let pending = BTreeMap::from([(UfId::Music, r"D:\M\Sub".to_string())]);
        assert_eq!(
            check(UfId::Downloads, r"D:\M", &dir(r"D:\M"), false, &l, &pending),
            Some(UfRule::ContainsOther { other: UfId::Music })
        );

        let swap = BTreeMap::from([
            (UfId::Music, r"C:\Users\U\Videos".to_string()),
            (UfId::Videos, r"C:\Users\U\Music".to_string()),
        ]);
        assert_eq!(
            check(
                UfId::Music,
                r"C:\Users\U\Videos",
                &dir(r"C:\Users\U\Videos"),
                false,
                &l,
                &swap
            ),
            Some(UfRule::SameAsOther {
                other: UfId::Videos
            })
        );
        assert_eq!(
            check(
                UfId::Videos,
                r"C:\Users\U\Music",
                &dir(r"C:\Users\U\Music"),
                false,
                &l,
                &swap
            ),
            Some(UfRule::SameAsOther { other: UfId::Music })
        );
    }

    /// `check` with the other folders' final forms as Apply gathers them.
    fn check_with_finals(
        target: &str,
        facts: &PathFacts,
        pending: &BTreeMap<UfId, String>,
        probed: &[(UfId, PathFacts)],
    ) -> Option<UfRule> {
        let (places, live) = (places(), live());
        let finals = final_forms(probed.iter().map(|(id, f)| (*id, f)));
        let ctx = UfContext {
            live: &live,
            pending,
            finals: &finals,
            places: &places,
        };
        check_target(UfId::Downloads, target, facts, false, &ctx)
    }

    fn junction(path: &str, to: &str) -> PathFacts {
        PathFacts {
            final_path: Some(format!(r"\\?\{to}")),
            ..dir(path)
        }
    }

    #[test]
    fn two_junctions_to_one_directory_are_the_same_folder() {
        let pending = BTreeMap::from([(UfId::Music, r"D:\LinkA".to_string())]);
        let probed = [(UfId::Music, junction(r"D:\LinkA", r"E:\Data"))];
        let target = junction(r"D:\LinkB", r"E:\Data");
        assert_eq!(
            check_with_finals(r"D:\LinkB", &target, &pending, &probed),
            Some(UfRule::SameAsOther { other: UfId::Music })
        );
        let inside = junction(r"D:\LinkB", r"E:\Data\Sub");
        assert_eq!(
            check_with_finals(r"D:\LinkB", &inside, &pending, &probed),
            Some(UfRule::InsideOther { other: UfId::Music })
        );
        // Without the other's final form the two names look apart.
        assert_eq!(check_with_finals(r"D:\LinkB", &target, &pending, &[]), None);
    }

    #[test]
    fn a_target_behind_another_folders_live_junction_is_that_folder() {
        let probed = [(UfId::Music, junction(r"C:\Users\U\Music", r"E:\RealMusic"))];
        let none = BTreeMap::new();
        assert_eq!(
            check_with_finals(r"E:\RealMusic", &dir(r"E:\RealMusic"), &none, &probed),
            Some(UfRule::SameAsOther { other: UfId::Music })
        );
        let parent = r"E:\Media";
        let probed = [(UfId::Music, junction(r"C:\Users\U\Music", r"E:\Media\M"))];
        assert_eq!(
            check_with_finals(parent, &dir(parent), &none, &probed),
            Some(UfRule::ContainsOther { other: UfId::Music })
        );
        // A form that is not local (UNC, volume GUID) adds nothing.
        let unc = PathFacts {
            final_path: Some(r"\\?\UNC\srv\m".into()),
            ..dir(r"C:\Users\U\Music")
        };
        assert_eq!(
            final_forms([(UfId::Music, &unc)].into_iter()),
            BTreeMap::new()
        );
    }

    #[test]
    fn a_differently_written_path_is_the_same_folder() {
        let pending = BTreeMap::from([(UfId::Music, r"D:\Downloads".to_string())]);
        for raw in ["d:/downloads/", r"d:\DOWNLOADS"] {
            let t = normalize_path(raw).unwrap();
            assert_eq!(
                check(UfId::Downloads, &t, &dir(&t), false, &live(), &pending),
                Some(UfRule::SameAsOther { other: UfId::Music }),
                "{raw}"
            );
        }
    }

    #[test]
    fn profile_system_and_onedrive() {
        let none = BTreeMap::new();
        for t in [r"C:\Users\U", r"C:\Users"] {
            assert_eq!(
                check(UfId::Downloads, t, &dir(t), false, &none, &none),
                Some(UfRule::ProfileRoot),
                "{t}"
            );
        }
        assert_eq!(simple(r"C:\Users\U\Stuff", &dir(r"C:\Users\U\Stuff")), None);
        for entry in places().protected {
            let inside = format!(r"{entry}\x");
            for t in [entry.as_str(), inside.as_str()] {
                assert_eq!(simple(t, &dir(t)), Some(UfRule::SystemLocation), "{t}");
            }
        }
        let appdata = r"C:\Users\U\AppData";
        assert_eq!(simple(appdata, &dir(appdata)), Some(UfRule::SystemLocation));
        let od = r"C:\Users\U\OneDrive\Music";
        assert_eq!(simple(od, &dir(od)), Some(UfRule::InsideOneDrive));
    }

    #[test]
    fn forms_add_the_local_final_form() {
        let with = |fp: Option<&str>| PathFacts {
            final_path: fp.map(String::from),
            ..dir(r"D:\Link")
        };
        assert_eq!(
            check_forms(r"D:\Link", &with(Some(r"\\?\C:\x"))),
            [r"D:\Link", r"C:\x"]
        );
        for fp in [Some(r"\\?\UNC\s\x"), Some(r"\\?\Volume{0b4c}\x"), None] {
            assert_eq!(check_forms(r"D:\Link", &with(fp)), [r"D:\Link"]);
        }
    }

    #[test]
    fn a_hit_on_the_final_form_only() {
        let with = |fp: &str| PathFacts {
            final_path: Some(fp.to_string()),
            ..dir(r"D:\Link")
        };
        assert_eq!(
            simple(r"D:\Link", &with(r"\\?\C:\Program Files\X")),
            Some(UfRule::SystemLocation)
        );
        assert_eq!(
            simple(r"D:\Link", &with(r"\\?\UNC\srv\s")),
            Some(UfRule::NetworkPath)
        );
        assert_eq!(
            simple(r"D:\Link", &with(r"\\?\Volume{0b4c}\x")),
            Some(UfRule::NotAbsolute)
        );
    }

    #[test]
    fn every_rule_also_runs_on_the_final_form() {
        // The accepted form `D:\Link` alone passes each of these.
        let link = |fp: &str| PathFacts {
            final_path: Some(fp.to_string()),
            ..dir(r"D:\Link")
        };
        let (l, none) = (live(), BTreeMap::new());
        assert_eq!(
            check(
                UfId::Downloads,
                r"D:\Link",
                &link(r"\\?\C:\Users\U\Music"),
                false,
                &l,
                &none
            ),
            Some(UfRule::SameAsOther { other: UfId::Music })
        );
        assert_eq!(
            check(
                UfId::Downloads,
                r"D:\Link",
                &link(r"\\?\C:\Users\U\Music\x"),
                false,
                &l,
                &none
            ),
            Some(UfRule::InsideOther { other: UfId::Music })
        );
        // Empty maps so the overlap rule does not fire first.
        assert_eq!(
            check(
                UfId::Downloads,
                r"D:\Link",
                &link(r"\\?\C:\Users"),
                false,
                &none,
                &none
            ),
            Some(UfRule::ProfileRoot)
        );
        assert_eq!(
            simple(r"D:\Link", &link(r"\\?\C:\Users\U\OneDrive\X")),
            Some(UfRule::InsideOneDrive)
        );
        let vol = PathFacts {
            volume_root: Some(r"C:\Mnt\Vol\".into()),
            ..link(r"\\?\C:\Mnt\Vol")
        };
        assert_eq!(simple(r"D:\Link", &vol), Some(UfRule::DriveRoot));
    }

    #[test]
    fn locks() {
        let (pl, off) = (places(), PolicyState::default());
        let block = PolicyState {
            kfm_block_opt_out: true,
            ..off
        };
        assert_eq!(
            lock_of(UfId::Documents, r"\\srv\home\Docs", None, &pl, &off),
            Some(UfLock::Network)
        );
        let remote = PathFacts {
            drive: 4,
            ..dir(r"Z:\Docs")
        };
        assert_eq!(
            lock_of(UfId::Documents, r"Z:\Docs", Some(&remote), &pl, &off),
            Some(UfLock::Network)
        );
        let pics = r"C:\Users\U\OneDrive\Pictures";
        assert_eq!(
            lock_of(UfId::Pictures, pics, None, &pl, &off),
            Some(UfLock::OneDrive { by_policy: false })
        );
        assert_eq!(
            lock_of(UfId::Pictures, pics, None, &pl, &block),
            Some(UfLock::OneDrive { by_policy: true })
        );
        assert_eq!(
            lock_of(UfId::Music, r"C:\Users\U\OneDrive\Music", None, &pl, &block),
            Some(UfLock::OneDrive { by_policy: false })
        );
        assert_eq!(
            lock_of(UfId::Desktop, r"C:\Users\U\Desktop", None, &pl, &block),
            None
        );
    }
}

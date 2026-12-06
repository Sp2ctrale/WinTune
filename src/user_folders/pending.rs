//! The page's pending folder choices, checked the way the engine will check
//! them (spec 5.3, 5.7, 5.8 step 3). Pure: the caller supplies the probe.
//! The engine stays the authority; this is for display only.

use std::collections::BTreeMap;

use super::{
    check_forms, check_overlap, check_target, final_forms, normalize_path, same_path, PathFacts,
    PathKind, UfChoice, UfContext, UfId, UfRule, UfScan,
};

/// One choice the user made on the page.
#[derive(Debug, Clone, PartialEq)]
pub struct UfPending {
    pub choice: UfChoice,
    /// The accepted form (ruling R1), or the rule that refuses the choice.
    pub target: Result<String, UfRule>,
    /// `None` only when `target` is `Err`.
    pub facts: Option<PathFacts>,
}

/// The pending state of `choice` for `id`, or `None` when it changes
/// nothing. `probe` is called only for a picked folder that is accepted
/// and differs from the live path.
pub fn resolve_pending(
    scan: &UfScan,
    id: UfId,
    choice: UfChoice,
    probe: &dyn Fn(&str) -> PathFacts,
) -> Option<UfPending> {
    let live = scan.live(id);
    let same_as_live = |t: &str| live.is_some_and(|l| same_path(t, l));
    let (target, facts) = match &choice {
        UfChoice::Folder(raw) => match normalize_path(raw) {
            Err(rule) => (Err(rule), None),
            Ok(t) if same_as_live(&t) => return None,
            Ok(t) => {
                let facts = probe(&t);
                (Ok(t), Some(facts))
            }
        },
        UfChoice::WindowsDefault => {
            let Some(default) = scan.default(id) else {
                let code = scan.default_error(id).map_or(0, |e| e.code);
                return Some(UfPending {
                    choice,
                    target: Err(UfRule::Unreadable(code)),
                    facts: None,
                });
            };
            match normalize_path(default) {
                Err(rule) => (Err(rule), None),
                Ok(t) => {
                    // Spec 5.7 vs 5.10: a missing default folder is
                    // rewritten and created, so it stays a change.
                    let live_missing = scan
                        .folders
                        .get(&id)
                        .and_then(|f| f.live_facts.as_ref())
                        .is_some_and(|f| f.kind == PathKind::Missing);
                    if same_as_live(&t) && !live_missing {
                        return None;
                    }
                    let facts = scan
                        .folders
                        .get(&id)
                        .and_then(|f| f.default_facts.clone())
                        .unwrap_or(PathFacts {
                            kind: PathKind::NotProbed,
                            drive: 0,
                            volume_root: None,
                            final_path: None,
                        });
                    (Ok(t), Some(facts))
                }
            }
        }
    };
    Some(UfPending {
        choice,
        target,
        facts,
    })
}

/// Whether the choice is Windows' own default (spec 5.7): the explicit
/// choice, or a picked path equal to the default.
pub fn is_default_choice(scan: &UfScan, id: UfId, p: &UfPending) -> bool {
    match (&p.choice, &p.target) {
        (UfChoice::WindowsDefault, _) => true,
        (UfChoice::Folder(_), Ok(t)) => scan.default(id).is_some_and(|d| same_path(t, d)),
        (UfChoice::Folder(_), Err(_)) => false,
    }
}

/// The live path of every folder the scan could read.
fn live_paths(scan: &UfScan) -> BTreeMap<UfId, String> {
    scan.folders
        .iter()
        .filter_map(|(&id, f)| Some((id, f.live.as_ref().ok()?.clone())))
        .collect()
}

/// The first rule each pending choice breaks, as `Apply` would report it.
pub fn pending_rules(scan: &UfScan, pending: &BTreeMap<UfId, UfPending>) -> BTreeMap<UfId, UfRule> {
    let mut rules = BTreeMap::new();
    let places = match &scan.places {
        Ok(places) => places,
        Err(e) => {
            // Ruling R7: nothing can be checked without the places.
            return pending
                .keys()
                .map(|&id| (id, UfRule::Unreadable(e.code)))
                .collect();
        }
    };
    let live = live_paths(scan);
    let targets: BTreeMap<UfId, String> = pending
        .iter()
        .filter_map(|(&id, p)| Some((id, p.target.as_ref().ok()?.clone())))
        .collect();
    let probes = scan
        .folders
        .iter()
        .filter_map(|(&id, f)| Some((id, f.live_facts.as_ref()?)))
        .chain(
            pending
                .iter()
                .filter_map(|(&id, p)| Some((id, p.facts.as_ref()?))),
        );
    let finals = final_forms(probes);
    let ctx = UfContext {
        live: &live,
        pending: &targets,
        finals: &finals,
        places,
    };
    for (&id, p) in pending {
        let rule = match (&p.target, &p.facts) {
            (Err(rule), _) => Some(*rule),
            (Ok(t), Some(facts)) => {
                check_target(id, t, facts, is_default_choice(scan, id, p), &ctx)
            }
            (Ok(_), None) => Some(UfRule::Unreadable(0)),
        };
        if let Some(rule) = rule {
            rules.insert(id, rule);
        }
    }
    rules
}

/// The overlap rule the engine's Restore would report for `id` alone
/// (spec 5.8 step 3, ruling R11). `None` when `original` is refused (the
/// engine reports that), when places are unreadable, or when nothing is in
/// the way.
pub fn restore_blocker(scan: &UfScan, id: UfId, original: &str) -> Option<UfRule> {
    let accepted = normalize_path(original).ok()?;
    let places = scan.places.as_ref().ok()?;
    let live = live_paths(scan);
    let finals = final_forms(
        scan.folders
            .iter()
            .filter_map(|(&g, f)| Some((g, f.live_facts.as_ref()?))),
    );
    let none = BTreeMap::new();
    let ctx = UfContext {
        live: &live,
        pending: &none,
        finals: &finals,
        places,
    };
    let forms = match scan.folders.get(&id)?.original_facts.as_ref() {
        Some(facts) => check_forms(&accepted, facts),
        None => vec![accepted],
    };
    forms.iter().find_map(|form| check_overlap(id, form, &ctx))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysparams::{AccountCheck, ApiError};
    use crate::user_folders::{drive_root_of, Places, PolicyState, UfFolderScan};
    use std::cell::Cell;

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
            protected: [r"C:\Windows", r"C:\Program Files", r"C:\ProgramData"]
                .map(String::from)
                .into(),
            onedrive: vec![r"C:\Users\U\OneDrive".into()],
        }
    }

    fn scan() -> UfScan {
        let folders = UfId::ALL
            .into_iter()
            .map(|id| {
                let path = format!(r"C:\Users\U\{}", id.default_leaf());
                let folder = UfFolderScan {
                    live: Ok(path.clone()),
                    default: Ok(path.clone()),
                    live_facts: Some(dir(&path)),
                    default_facts: Some(dir(&path)),
                    original_facts: None,
                };
                (id, folder)
            })
            .collect();
        UfScan {
            folders,
            places: Ok(places()),
            policy: Ok(PolicyState::default()),
            account: AccountCheck::Same,
        }
    }

    fn pick(path: &str) -> UfChoice {
        UfChoice::Folder(path.into())
    }

    #[test]
    fn a_pick_equal_to_the_live_folder_is_no_change() {
        let s = scan();
        let calls = Cell::new(0);
        let probe = |p: &str| {
            calls.set(calls.get() + 1);
            dir(p)
        };
        let same = pick(r"c:/users/u/downloads/");
        assert_eq!(resolve_pending(&s, UfId::Downloads, same, &probe), None);
        assert_eq!(calls.get(), 0);
        let got = resolve_pending(&s, UfId::Downloads, pick(r"D:\X"), &probe).unwrap();
        assert_eq!(got.target, Ok(r"D:\X".to_string()));
        assert_eq!(got.facts, Some(dir(r"D:\X")));
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn a_refused_form_stays_pending_with_its_rule() {
        let s = scan();
        let probe = |_: &str| -> PathFacts { panic!("must not probe") };
        let got = resolve_pending(&s, UfId::Music, pick(r"\\srv\s"), &probe).unwrap();
        assert_eq!(got.target, Err(UfRule::NetworkPath));
        assert_eq!(got.facts, None);
        let pending = BTreeMap::from([(UfId::Music, got)]);
        assert_eq!(
            pending_rules(&s, &pending),
            BTreeMap::from([(UfId::Music, UfRule::NetworkPath)])
        );
    }

    #[test]
    fn the_default_stays_a_change_when_its_folder_is_missing() {
        let mut s = scan();
        let probe = |_: &str| -> PathFacts { panic!("must not probe") };
        let missing = PathFacts {
            kind: PathKind::Missing,
            ..dir(r"C:\Users\U\Music")
        };
        let music = s.folders.get_mut(&UfId::Music).unwrap();
        music.live_facts = Some(missing.clone());
        music.default_facts = Some(missing);
        let got = resolve_pending(&s, UfId::Music, UfChoice::WindowsDefault, &probe).unwrap();
        assert_eq!(got.target, Ok(r"C:\Users\U\Music".to_string()));
        let pending = BTreeMap::from([(UfId::Music, got)]);
        assert!(pending_rules(&s, &pending).is_empty());

        let music = s.folders.get_mut(&UfId::Music).unwrap();
        music.live_facts = Some(dir(r"C:\Users\U\Music"));
        music.default_facts = Some(dir(r"C:\Users\U\Music"));
        let got = resolve_pending(&s, UfId::Music, UfChoice::WindowsDefault, &probe);
        assert_eq!(got, None);
    }

    #[test]
    fn a_default_that_cannot_be_read_is_unreadable() {
        let mut s = scan();
        s.folders.get_mut(&UfId::Music).unwrap().default = Err(ApiError { code: 0x8007_0005 });
        let probe = |_: &str| -> PathFacts { panic!("must not probe") };
        let got = resolve_pending(&s, UfId::Music, UfChoice::WindowsDefault, &probe).unwrap();
        assert_eq!(got.target, Err(UfRule::Unreadable(0x8007_0005)));
        assert_eq!(got.facts, None);
    }

    #[test]
    fn pending_rules_see_every_folders_junction() {
        let mut s = scan();
        let music = s.folders.get_mut(&UfId::Music).unwrap();
        music.live = Ok(r"D:\Link".into());
        music.live_facts = Some(PathFacts {
            final_path: Some(r"\\?\D:\Data\Music".into()),
            ..dir(r"D:\Link")
        });
        let probe = |p: &str| dir(p);
        let got = resolve_pending(&s, UfId::Downloads, pick(r"D:\Data\Music"), &probe).unwrap();
        let pending = BTreeMap::from([(UfId::Downloads, got)]);
        assert_eq!(
            pending_rules(&s, &pending),
            BTreeMap::from([(UfId::Downloads, UfRule::SameAsOther { other: UfId::Music })])
        );
    }

    #[test]
    fn pending_targets_meet_each_other() {
        let s = scan();
        let probe = |p: &str| dir(p);
        let mut pending = BTreeMap::new();
        for id in [UfId::Music, UfId::Videos] {
            let p = resolve_pending(&s, id, pick(r"D:\M"), &probe).unwrap();
            pending.insert(id, p);
        }
        let rules = pending_rules(&s, &pending);
        assert_eq!(
            rules,
            BTreeMap::from([
                (
                    UfId::Music,
                    UfRule::SameAsOther {
                        other: UfId::Videos
                    }
                ),
                (UfId::Videos, UfRule::SameAsOther { other: UfId::Music }),
            ])
        );

        let swap = [
            (UfId::Music, r"C:\Users\U\Videos"),
            (UfId::Videos, r"C:\Users\U\Music"),
        ];
        let pending: BTreeMap<_, _> = swap
            .into_iter()
            .map(|(id, t)| (id, resolve_pending(&s, id, pick(t), &probe).unwrap()))
            .collect();
        let rules = pending_rules(&s, &pending);
        assert_eq!(rules.len(), 2, "{rules:?}");
    }

    #[test]
    fn unreadable_places_mark_every_choice() {
        let mut s = scan();
        let probe = |p: &str| dir(p);
        let pending: BTreeMap<_, _> = [UfId::Music, UfId::Videos]
            .into_iter()
            .map(|id| {
                let p = resolve_pending(&s, id, pick(r"D:\X"), &probe).unwrap();
                (id, p)
            })
            .collect();
        s.places = Err(ApiError { code: 5 });
        let rules = pending_rules(&s, &pending);
        assert_eq!(
            rules,
            BTreeMap::from([
                (UfId::Music, UfRule::Unreadable(5)),
                (UfId::Videos, UfRule::Unreadable(5)),
            ])
        );
    }

    #[test]
    fn the_default_choice_is_known_by_its_path_too() {
        let s = scan();
        let probe = |p: &str| dir(p);
        let by_path = UfPending {
            choice: pick(r"C:\Users\U\Music"),
            target: Ok(r"C:\Users\U\Music".into()),
            facts: Some(dir(r"C:\Users\U\Music")),
        };
        assert!(is_default_choice(&s, UfId::Music, &by_path));
        let other = resolve_pending(&s, UfId::Music, pick(r"D:\X"), &probe).unwrap();
        assert!(!is_default_choice(&s, UfId::Music, &other));
    }

    #[test]
    fn restore_blocker_names_the_folder_in_the_way() {
        let mut s = scan();
        s.folders.get_mut(&UfId::Videos).unwrap().live = Ok(r"C:\Users\U\Music2".into());
        s.folders.get_mut(&UfId::Music).unwrap().original_facts = Some(dir(r"C:\Users\U\Music2"));
        assert_eq!(
            restore_blocker(&s, UfId::Music, r"C:\Users\U\Music2"),
            Some(UfRule::SameAsOther {
                other: UfId::Videos
            })
        );
        let elsewhere = r"C:\Users\U\Elsewhere";
        s.folders.get_mut(&UfId::Music).unwrap().original_facts = Some(dir(elsewhere));
        assert_eq!(restore_blocker(&s, UfId::Music, elsewhere), None);
    }
}

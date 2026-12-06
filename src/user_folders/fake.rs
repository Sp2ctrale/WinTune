//! An in-memory `FoldersApi` for the engine and UI tests: seeded like a
//! fresh profile, with a switch for every failure the engine must report.

use super::{
    drive_root_of, path_key, probes_drive, FoldersApi, PathFacts, PathKind, Places, PolicyState,
    UfId,
};
use crate::sysparams::ApiError;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Mutex, MutexGuard};

pub(crate) const FAKE_ERROR: ApiError = ApiError { code: 0x8007_0005 };

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum UfCall {
    Get(UfId),
    GetDefault(UfId),
    Set(UfId, String),
    Create(UfId),
    Places,
    Policy,
    Probe(String),
}

struct State {
    live: BTreeMap<UfId, String>,
    defaults: BTreeMap<UfId, String>,
    places: Result<Places, ApiError>,
    policy: Result<PolicyState, ApiError>,
    facts: HashMap<String, PathFacts>,
    fail_get: HashSet<UfId>,
    fail_default: HashSet<UfId>,
    fail_set: HashSet<UfId>,
    fail_create: HashSet<UfId>,
    fail_readback: HashSet<UfId>,
    /// Folders whose readback now fails (a SET happened).
    readback_broken: HashSet<UfId>,
    keep_on_set: HashMap<UfId, String>,
    calls: Vec<UfCall>,
    sets: Vec<(UfId, String)>,
}

pub(crate) struct FakeFolders {
    state: Mutex<State>,
}

fn dir_facts(path: &str) -> PathFacts {
    PathFacts {
        kind: PathKind::Dir,
        drive: 3,
        volume_root: Some(drive_root_of(path)),
        final_path: Some(format!(r"\\?\{path}")),
    }
}

impl FakeFolders {
    pub(crate) fn new() -> Self {
        let profile = r"C:\Users\Demo";
        let mut live = BTreeMap::new();
        let mut facts = HashMap::new();
        for id in UfId::ALL {
            let path = format!(r"{profile}\{}", id.default_leaf());
            facts.insert(path_key(&path), dir_facts(&path));
            live.insert(id, path);
        }
        let protected = [
            r"C:\Windows",
            r"C:\Program Files",
            r"C:\Program Files (x86)",
            r"C:\ProgramData",
            r"C:\Users\Demo\AppData\Roaming",
            r"C:\Users\Demo\AppData\Local",
        ];
        FakeFolders {
            state: Mutex::new(State {
                defaults: live.clone(),
                live,
                places: Ok(Places {
                    profile: profile.to_string(),
                    protected: protected.iter().map(|p| p.to_string()).collect(),
                    onedrive: Vec::new(),
                }),
                policy: Ok(PolicyState::default()),
                facts,
                fail_get: HashSet::new(),
                fail_default: HashSet::new(),
                fail_set: HashSet::new(),
                fail_create: HashSet::new(),
                fail_readback: HashSet::new(),
                readback_broken: HashSet::new(),
                keep_on_set: HashMap::new(),
                calls: Vec::new(),
                sets: Vec::new(),
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    /// The live path, without logging a call.
    pub(crate) fn value(&self, id: UfId) -> String {
        self.lock().live[&id].clone()
    }

    /// A change made from outside (another tool, a policy).
    pub(crate) fn put(&self, id: UfId, path: &str) {
        self.lock().live.insert(id, path.to_string());
    }

    pub(crate) fn put_default(&self, id: UfId, path: &str) {
        self.lock().defaults.insert(id, path.to_string());
    }

    pub(crate) fn set_places(&self, places: Result<Places, ApiError>) {
        self.lock().places = places;
    }

    pub(crate) fn set_policy(&self, policy: Result<PolicyState, ApiError>) {
        self.lock().policy = policy;
    }

    pub(crate) fn put_facts(&self, path: &str, facts: PathFacts) {
        self.lock().facts.insert(path_key(path), facts);
    }

    pub(crate) fn add_dir(&self, path: &str) {
        self.put_facts(path, dir_facts(path));
    }

    pub(crate) fn fail_get(&self, id: UfId) {
        self.lock().fail_get.insert(id);
    }

    pub(crate) fn fail_default(&self, id: UfId) {
        self.lock().fail_default.insert(id);
    }

    pub(crate) fn fail_set(&self, id: UfId) {
        self.lock().fail_set.insert(id);
    }

    pub(crate) fn fail_create(&self, id: UfId) {
        self.lock().fail_create.insert(id);
    }

    /// Every `get(id)` after a SET of `id` fails.
    pub(crate) fn fail_readback(&self, id: UfId) {
        self.lock().fail_readback.insert(id);
    }

    /// After a SET of `id` the live value becomes `path`, not the request.
    pub(crate) fn keep_on_set(&self, id: UfId, path: &str) {
        self.lock().keep_on_set.insert(id, path.to_string());
    }

    pub(crate) fn calls(&self) -> Vec<UfCall> {
        self.lock().calls.clone()
    }

    /// The successful SETs, in order.
    pub(crate) fn sets(&self) -> Vec<(UfId, String)> {
        self.lock().sets.clone()
    }
}

impl FoldersApi for FakeFolders {
    fn get(&self, id: UfId) -> Result<String, ApiError> {
        let mut s = self.lock();
        s.calls.push(UfCall::Get(id));
        if s.fail_get.contains(&id) || s.readback_broken.contains(&id) {
            return Err(FAKE_ERROR);
        }
        Ok(s.live[&id].clone())
    }

    fn get_default(&self, id: UfId) -> Result<String, ApiError> {
        let mut s = self.lock();
        s.calls.push(UfCall::GetDefault(id));
        if s.fail_default.contains(&id) {
            return Err(FAKE_ERROR);
        }
        Ok(s.defaults[&id].clone())
    }

    fn set(&self, id: UfId, path: &str) -> Result<(), ApiError> {
        let mut s = self.lock();
        s.calls.push(UfCall::Set(id, path.to_string()));
        if s.fail_set.contains(&id) {
            return Err(FAKE_ERROR);
        }
        let stored = s
            .keep_on_set
            .get(&id)
            .cloned()
            .unwrap_or_else(|| path.to_string());
        s.live.insert(id, stored);
        s.sets.push((id, path.to_string()));
        if s.fail_readback.contains(&id) {
            s.readback_broken.insert(id);
        }
        Ok(())
    }

    fn create_current(&self, id: UfId) -> Result<String, ApiError> {
        let mut s = self.lock();
        s.calls.push(UfCall::Create(id));
        if s.fail_create.contains(&id) {
            return Err(FAKE_ERROR);
        }
        let path = s.live[&id].clone();
        let missing = s
            .facts
            .get(&path_key(&path))
            .is_none_or(|f| f.kind == PathKind::Missing);
        if missing {
            s.facts.insert(path_key(&path), dir_facts(&path));
        }
        Ok(path)
    }

    fn places(&self) -> Result<Places, ApiError> {
        let mut s = self.lock();
        s.calls.push(UfCall::Places);
        s.places.clone()
    }

    fn policy(&self) -> Result<PolicyState, ApiError> {
        let mut s = self.lock();
        s.calls.push(UfCall::Policy);
        s.policy
    }

    /// The seeded facts, cut down to the drive type off a drive the real
    /// probe does not look past (`probes_drive`).
    fn probe(&self, path: &str) -> PathFacts {
        let mut s = self.lock();
        s.calls.push(UfCall::Probe(path.to_string()));
        let facts = s
            .facts
            .get(&path_key(path))
            .cloned()
            .unwrap_or_else(|| PathFacts {
                kind: PathKind::Missing,
                drive: 3,
                volume_root: Some(drive_root_of(path)),
                final_path: None,
            });
        if probes_drive(facts.drive) {
            facts
        } else {
            PathFacts {
                kind: PathKind::NotProbed,
                drive: facts.drive,
                volume_root: None,
                final_path: None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: &str = r"E:\Place";

    #[test]
    fn the_fake_starts_seeded_and_logs_calls() {
        let fake = FakeFolders::new();
        assert_eq!(
            fake.get(UfId::Music),
            Ok(r"C:\Users\Demo\Music".to_string())
        );
        assert_eq!(fake.probe(r"C:\Users\Demo\Music").kind, PathKind::Dir);
        assert_eq!(fake.probe(r"E:\Nope").kind, PathKind::Missing);

        fake.keep_on_set(UfId::Videos, "E:\\Other");
        fake.set(UfId::Videos, "E:\\V").unwrap();
        assert_eq!(fake.value(UfId::Videos), "E:\\Other");

        fake.fail_readback(UfId::Music);
        assert!(fake.get(UfId::Music).is_ok());
        fake.set(UfId::Music, "E:\\M").unwrap();
        assert_eq!(fake.get(UfId::Music), Err(FAKE_ERROR));

        assert_eq!(
            fake.calls(),
            [
                UfCall::Get(UfId::Music),
                UfCall::Probe(r"C:\Users\Demo\Music".into()),
                UfCall::Probe(r"E:\Nope".into()),
                UfCall::Set(UfId::Videos, "E:\\V".into()),
                UfCall::Get(UfId::Music),
                UfCall::Set(UfId::Music, "E:\\M".into()),
                UfCall::Get(UfId::Music),
            ]
        );
    }

    #[test]
    fn create_makes_a_missing_default_exist() {
        let fake = FakeFolders::new();
        fake.put(UfId::Downloads, r"D:\Dl");
        assert_eq!(
            fake.create_current(UfId::Downloads),
            Ok(r"D:\Dl".to_string())
        );
        let facts = fake.probe(r"D:\Dl");
        assert_eq!(facts.kind, PathKind::Dir);
        assert_eq!(facts.final_path.as_deref(), Some(r"\\?\D:\Dl"));
        assert_eq!(fake.calls()[0], UfCall::Create(UfId::Downloads));
    }

    #[test]
    fn every_switch_acts_once() {
        let fake = FakeFolders::new();
        fake.put_default(UfId::Music, P);
        assert_eq!(fake.get_default(UfId::Music), Ok(P.to_string()));

        fake.set_places(Err(FAKE_ERROR));
        assert_eq!(fake.places(), Err(FAKE_ERROR));
        let seeded = FakeFolders::new().places().unwrap();
        assert_eq!(seeded.profile, r"C:\Users\Demo");
        assert_eq!(seeded.protected.len(), 6);
        assert!(seeded.onedrive.is_empty());

        let disabled = PolicyState {
            personal_dir_change_disabled: true,
            ..PolicyState::default()
        };
        fake.set_policy(Ok(disabled));
        assert_eq!(fake.policy(), Ok(disabled));
        fake.set_policy(Err(FAKE_ERROR));
        assert_eq!(fake.policy(), Err(FAKE_ERROR));

        let not_dir = PathFacts {
            kind: PathKind::NotDir,
            drive: 3,
            volume_root: Some(r"E:\".into()),
            final_path: None,
        };
        fake.put_facts(P, not_dir.clone());
        assert_eq!(fake.probe(P), not_dir);

        fake.fail_get(UfId::Pictures);
        assert_eq!(fake.get(UfId::Pictures), Err(FAKE_ERROR));
        fake.fail_default(UfId::Videos);
        assert_eq!(fake.get_default(UfId::Videos), Err(FAKE_ERROR));

        fake.fail_set(UfId::Desktop);
        let before = fake.value(UfId::Desktop);
        assert_eq!(fake.set(UfId::Desktop, r"E:\D"), Err(FAKE_ERROR));
        assert_eq!(fake.value(UfId::Desktop), before);
        assert!(fake.sets().is_empty());

        fake.fail_create(UfId::Downloads);
        assert_eq!(fake.create_current(UfId::Downloads), Err(FAKE_ERROR));

        fake.set(UfId::Documents, r"E:\Docs").unwrap();
        assert_eq!(fake.sets(), [(UfId::Documents, r"E:\Docs".to_string())]);
    }

    #[test]
    fn the_probe_splits_drives_as_the_real_one() {
        let fake = FakeFolders::new();
        let on = |path: &str, drive: u32| PathFacts {
            drive,
            ..dir_facts(path)
        };
        let usb = on(r"F:\Docs", 2);
        fake.put_facts(r"F:\Docs", usb.clone());
        assert_eq!(fake.probe(r"F:\Docs"), usb, "a removable path is probed");
        for drive in [0, 1, 4, 5, 6] {
            fake.put_facts(r"Z:\Docs", on(r"Z:\Docs", drive));
            assert_eq!(
                fake.probe(r"Z:\Docs"),
                PathFacts {
                    kind: PathKind::NotProbed,
                    drive,
                    volume_root: None,
                    final_path: None,
                },
                "{drive}"
            );
        }
    }

    #[test]
    fn facts_match_case_insensitively() {
        let fake = FakeFolders::new();
        fake.add_dir(r"D:\Downloads");
        assert_eq!(fake.probe(r"d:\DOWNLOADS").kind, PathKind::Dir);
        assert_eq!(fake.probe(r"D:\Downloads\").kind, PathKind::Dir);

        let link = PathFacts {
            kind: PathKind::NotDir,
            drive: 3,
            volume_root: None,
            final_path: None,
        };
        fake.put_facts(r"D:\Link", link.clone());
        assert_eq!(fake.probe(r"d:\link"), link);
    }
}

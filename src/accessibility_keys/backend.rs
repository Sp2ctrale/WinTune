//! The accessibility backend: `SystemParametersInfoW` behind the
//! `AccessKeysApi` trait, and a fake for tests (spec 5.4).

use super::{Block, BlockValue};
pub use crate::sysparams::ApiError;
use crate::sysparams::{spi_get, spi_get_sized, spi_set, spi_set_sized, SetCall};
use windows_sys::Win32::UI::Accessibility::{FILTERKEYS, MOUSEKEYS, STICKYKEYS, TOGGLEKEYS};
use windows_sys::Win32::UI::WindowsAndMessaging::SPI_GETUIEFFECTS;

pub trait AccessKeysApi: Send + Sync {
    fn get(&self, block: Block) -> Result<BlockValue, ApiError>;
    fn set(&self, value: &BlockValue) -> Result<(), ApiError>;
    /// `SPI_GETUIEFFECTS`: whether UI effects are on (they gate the keyboard
    /// cues).
    fn ui_effects(&self) -> Result<bool, ApiError>;
}

/// The four windows-sys structures, `cbSize` aside.
enum Raw {
    Sticky(STICKYKEYS),
    Filter(FILTERKEYS),
    Toggle(TOGGLEKEYS),
    Mouse(MOUSEKEYS),
}

fn empty(block: Block) -> Option<Raw> {
    Some(match block {
        Block::StickyKeys => Raw::Sticky(STICKYKEYS {
            cbSize: 0,
            dwFlags: 0,
        }),
        Block::FilterKeys => Raw::Filter(FILTERKEYS {
            cbSize: 0,
            dwFlags: 0,
            iWaitMSec: 0,
            iDelayMSec: 0,
            iRepeatMSec: 0,
            iBounceMSec: 0,
        }),
        Block::ToggleKeys => Raw::Toggle(TOGGLEKEYS {
            cbSize: 0,
            dwFlags: 0,
        }),
        Block::MouseKeys => Raw::Mouse(MOUSEKEYS {
            cbSize: 0,
            dwFlags: 0,
            iMaxSpeed: 0,
            iTimeToMaxSpeed: 0,
            iCtrlSpeed: 0,
            dwReserved1: 0,
            dwReserved2: 0,
        }),
        Block::KeyboardCues | Block::MessageDuration => return None,
    })
}

fn to_raw(value: &BlockValue) -> Option<Raw> {
    Some(match *value {
        BlockValue::Sticky { flags } => Raw::Sticky(STICKYKEYS {
            cbSize: 0,
            dwFlags: flags,
        }),
        BlockValue::Filter {
            flags,
            wait,
            delay,
            repeat,
            bounce,
        } => Raw::Filter(FILTERKEYS {
            cbSize: 0,
            dwFlags: flags,
            iWaitMSec: wait,
            iDelayMSec: delay,
            iRepeatMSec: repeat,
            iBounceMSec: bounce,
        }),
        BlockValue::Toggle { flags } => Raw::Toggle(TOGGLEKEYS {
            cbSize: 0,
            dwFlags: flags,
        }),
        BlockValue::Mouse {
            flags,
            max_speed,
            time_to_max,
            ctrl_speed,
            reserved1,
            reserved2,
        } => Raw::Mouse(MOUSEKEYS {
            cbSize: 0,
            dwFlags: flags,
            iMaxSpeed: max_speed,
            iTimeToMaxSpeed: time_to_max,
            iCtrlSpeed: ctrl_speed,
            dwReserved1: reserved1,
            dwReserved2: reserved2,
        }),
        BlockValue::Cues(_) | BlockValue::Duration(_) => return None,
    })
}

fn from_raw(raw: &Raw) -> BlockValue {
    match raw {
        Raw::Sticky(s) => BlockValue::Sticky { flags: s.dwFlags },
        Raw::Filter(f) => BlockValue::Filter {
            flags: f.dwFlags,
            wait: f.iWaitMSec,
            delay: f.iDelayMSec,
            repeat: f.iRepeatMSec,
            bounce: f.iBounceMSec,
        },
        Raw::Toggle(t) => BlockValue::Toggle { flags: t.dwFlags },
        Raw::Mouse(m) => BlockValue::Mouse {
            flags: m.dwFlags,
            max_speed: m.iMaxSpeed,
            time_to_max: m.iTimeToMaxSpeed,
            ctrl_speed: m.iCtrlSpeed,
            reserved1: m.dwReserved1,
            reserved2: m.dwReserved2,
        },
    }
}

/// The real backend: `SystemParametersInfoW`.
pub struct SpiAccessKeys;

impl AccessKeysApi for SpiAccessKeys {
    fn get(&self, block: Block) -> Result<BlockValue, ApiError> {
        let action = block.get_action();
        match empty(block) {
            Some(mut raw) => {
                match &mut raw {
                    Raw::Sticky(s) => spi_get_sized(action, s)?,
                    Raw::Filter(f) => spi_get_sized(action, f)?,
                    Raw::Toggle(t) => spi_get_sized(action, t)?,
                    Raw::Mouse(m) => spi_get_sized(action, m)?,
                }
                Ok(from_raw(&raw))
            }
            None => {
                let mut n: u32 = 0;
                spi_get(action, &mut n)?;
                Ok(match block {
                    Block::KeyboardCues => BlockValue::Cues(n != 0),
                    _ => BlockValue::Duration(n),
                })
            }
        }
    }

    fn set(&self, value: &BlockValue) -> Result<(), ApiError> {
        let action = value.block().set_action();
        match to_raw(value) {
            Some(mut raw) => match &mut raw {
                Raw::Sticky(s) => spi_set_sized(action, s),
                Raw::Filter(f) => spi_set_sized(action, f),
                Raw::Toggle(t) => spi_set_sized(action, t),
                Raw::Mouse(m) => spi_set_sized(action, m),
            },
            None => {
                let pv = match *value {
                    BlockValue::Cues(on) => usize::from(on),
                    BlockValue::Duration(secs) => secs as usize,
                    _ => unreachable!("the four structures have a raw form"),
                };
                spi_set(SetCall::PvValue { action, pv })
            }
        }
    }

    fn ui_effects(&self) -> Result<bool, ApiError> {
        let mut n: u32 = 0;
        spi_get(SPI_GETUIEFFECTS, &mut n)?;
        Ok(n != 0)
    }
}

/// Every call a [`FakeAccessKeys`] received, in order.
#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AkCall {
    Get(Block),
    Set(BlockValue),
    UiEffects,
}

#[cfg(test)]
type Alter = Box<dyn Fn(&mut BlockValue) + Send + Sync>;

#[cfg(test)]
struct FakeState {
    values: std::collections::BTreeMap<Block, BlockValue>,
    ui_effects: Result<bool, ApiError>,
    calls: Vec<AkCall>,
    sets: Vec<BlockValue>,
    gets: std::collections::BTreeMap<Block, usize>,
    fail_get_from: std::collections::BTreeMap<Block, usize>,
    fail_set: std::collections::BTreeSet<Block>,
    fail_readback: std::collections::BTreeSet<Block>,
    readback_broken: std::collections::BTreeSet<Block>,
    alter_on_set: std::collections::BTreeMap<Block, Alter>,
    alter_after_get: std::collections::BTreeMap<Block, (usize, Alter)>,
}

/// A fake backend seeded with the values observed on the owner's PC (spec
/// 3.8). A failed SET is still logged in `calls` and `sets`.
#[cfg(test)]
pub(crate) struct FakeAccessKeys {
    state: std::sync::Mutex<FakeState>,
}

#[cfg(test)]
const FAIL: ApiError = ApiError { code: 5 };

#[cfg(test)]
impl FakeAccessKeys {
    pub(crate) fn new() -> Self {
        let values = [
            BlockValue::Sticky { flags: 0x1FE },
            BlockValue::Filter {
                flags: 0x7E,
                wait: 1000,
                delay: 1000,
                repeat: 500,
                bounce: 0,
            },
            BlockValue::Toggle { flags: 0x3E },
            BlockValue::Mouse {
                flags: 0x1000003E,
                max_speed: 80,
                time_to_max: 3000,
                ctrl_speed: 0,
                reserved1: 0,
                reserved2: 0,
            },
            BlockValue::Cues(false),
            BlockValue::Duration(5),
        ]
        .into_iter()
        .map(|v| (v.block(), v))
        .collect();
        FakeAccessKeys {
            state: std::sync::Mutex::new(FakeState {
                values,
                ui_effects: Ok(true),
                calls: Vec::new(),
                sets: Vec::new(),
                gets: Default::default(),
                fail_get_from: Default::default(),
                fail_set: Default::default(),
                fail_readback: Default::default(),
                readback_broken: Default::default(),
                alter_on_set: Default::default(),
                alter_after_get: Default::default(),
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, FakeState> {
        self.state.lock().unwrap()
    }

    pub(crate) fn value(&self, block: Block) -> BlockValue {
        self.lock().values[&block]
    }

    pub(crate) fn put(&self, value: BlockValue) {
        self.lock().values.insert(value.block(), value);
    }

    /// Every GET of `block` fails.
    #[expect(dead_code, reason = "first used by the engine tests (Task 4)")]
    pub(crate) fn fail_get(&self, block: Block) {
        self.fail_get_from(block, 1);
    }

    /// The `nth` GET of `block` (1-based) and every later one fail.
    pub(crate) fn fail_get_from(&self, block: Block, nth: usize) {
        self.lock().fail_get_from.insert(block, nth);
    }

    pub(crate) fn fail_set(&self, block: Block) {
        self.lock().fail_set.insert(block);
    }

    /// The GETs after a SET of `block` fail.
    pub(crate) fn fail_readback(&self, block: Block) {
        self.lock().fail_readback.insert(block);
    }

    /// Applied to the stored value after each SET of `block`.
    pub(crate) fn alter_on_set(
        &self,
        block: Block,
        alter: impl Fn(&mut BlockValue) + Send + Sync + 'static,
    ) {
        self.lock().alter_on_set.insert(block, Box::new(alter));
    }

    /// Applied once to the stored value, right after the `nth` GET of
    /// `block` (1-based) returns.
    pub(crate) fn alter_after_get(
        &self,
        block: Block,
        nth: usize,
        alter: impl Fn(&mut BlockValue) + Send + Sync + 'static,
    ) {
        self.lock()
            .alter_after_get
            .insert(block, (nth, Box::new(alter)));
    }

    #[expect(dead_code, reason = "first used by the scan tests (Task 4)")]
    pub(crate) fn set_ui_effects(&self, result: Result<bool, ApiError>) {
        self.lock().ui_effects = result;
    }

    pub(crate) fn calls(&self) -> Vec<AkCall> {
        self.lock().calls.clone()
    }

    pub(crate) fn sets(&self) -> Vec<BlockValue> {
        self.lock().sets.clone()
    }
}

#[cfg(test)]
impl AccessKeysApi for FakeAccessKeys {
    fn get(&self, block: Block) -> Result<BlockValue, ApiError> {
        let mut s = self.lock();
        s.calls.push(AkCall::Get(block));
        let n = {
            let n = s.gets.entry(block).or_insert(0);
            *n += 1;
            *n
        };
        if s.fail_get_from.get(&block).is_some_and(|&from| n >= from)
            || s.readback_broken.contains(&block)
        {
            return Err(FAIL);
        }
        let value = s.values[&block];
        if s.alter_after_get
            .get(&block)
            .is_some_and(|(at, _)| *at == n)
        {
            let (_, alter) = s.alter_after_get.remove(&block).unwrap();
            let mut stored = s.values[&block];
            alter(&mut stored);
            s.values.insert(block, stored);
        }
        Ok(value)
    }

    fn set(&self, value: &BlockValue) -> Result<(), ApiError> {
        let mut s = self.lock();
        let block = value.block();
        s.calls.push(AkCall::Set(*value));
        s.sets.push(*value);
        if s.fail_set.contains(&block) {
            return Err(FAIL);
        }
        let mut stored = *value;
        if let Some(alter) = s.alter_on_set.get(&block) {
            alter(&mut stored);
        }
        s.values.insert(block, stored);
        if s.fail_readback.contains(&block) {
            s.readback_broken.insert(block);
        }
        Ok(())
    }

    fn ui_effects(&self) -> Result<bool, ApiError> {
        let mut s = self.lock();
        s.calls.push(AkCall::UiEffects);
        s.ui_effects
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seeds() -> [BlockValue; 4] {
        [
            BlockValue::Sticky { flags: 0x1FE },
            BlockValue::Filter {
                flags: 0x7E,
                wait: 1000,
                delay: 1001,
                repeat: 500,
                bounce: 7,
            },
            BlockValue::Toggle { flags: 0x3E },
            BlockValue::Mouse {
                flags: 0x1000003E,
                max_speed: 80,
                time_to_max: 3000,
                ctrl_speed: 9,
                reserved1: 1,
                reserved2: 2,
            },
        ]
    }

    #[test]
    fn blocks_round_trip_through_the_windows_structs() {
        for v in seeds() {
            let raw = to_raw(&v).unwrap();
            let cb = match &raw {
                Raw::Sticky(s) => s.cbSize,
                Raw::Filter(f) => f.cbSize,
                Raw::Toggle(t) => t.cbSize,
                Raw::Mouse(m) => m.cbSize,
            };
            assert_eq!(cb, 0, "cbSize is not part of the value");
            assert_eq!(from_raw(&raw), v);
        }
        assert!(to_raw(&BlockValue::Cues(true)).is_none());
        assert!(to_raw(&BlockValue::Duration(5)).is_none());
        assert!(empty(Block::KeyboardCues).is_none());
        assert!(empty(Block::MessageDuration).is_none());
        assert!(matches!(empty(Block::StickyKeys), Some(Raw::Sticky(_))));
        assert!(matches!(empty(Block::FilterKeys), Some(Raw::Filter(_))));
        assert!(matches!(empty(Block::ToggleKeys), Some(Raw::Toggle(_))));
        assert!(matches!(empty(Block::MouseKeys), Some(Raw::Mouse(_))));
    }

    #[test]
    fn each_field_lands_in_the_windows_member_of_the_same_meaning() {
        // The seeds' fields are all distinct, so a swap of two fields (in
        // both directions, which a round trip cannot see) fails here.
        let [sticky, filter, toggle, mouse] = seeds();
        let Some(Raw::Sticky(s)) = to_raw(&sticky) else {
            panic!("sticky")
        };
        assert_eq!(s.dwFlags, 0x1FE);
        let Some(Raw::Filter(f)) = to_raw(&filter) else {
            panic!("filter")
        };
        assert_eq!(
            (
                f.dwFlags,
                f.iWaitMSec,
                f.iDelayMSec,
                f.iRepeatMSec,
                f.iBounceMSec
            ),
            (0x7E, 1000, 1001, 500, 7)
        );
        let Some(Raw::Toggle(t)) = to_raw(&toggle) else {
            panic!("toggle")
        };
        assert_eq!(t.dwFlags, 0x3E);
        let Some(Raw::Mouse(m)) = to_raw(&mouse) else {
            panic!("mouse")
        };
        assert_eq!(
            (
                m.dwFlags,
                m.iMaxSpeed,
                m.iTimeToMaxSpeed,
                m.iCtrlSpeed,
                m.dwReserved1,
                m.dwReserved2
            ),
            (0x1000003E, 80, 3000, 9, 1, 2)
        );
    }

    #[test]
    fn the_fake_starts_observed_and_logs_every_call() {
        let fake = FakeAccessKeys::new();
        let mouse_seed = BlockValue::Mouse {
            flags: 0x1000003E,
            max_speed: 80,
            time_to_max: 3000,
            ctrl_speed: 0,
            reserved1: 0,
            reserved2: 0,
        };
        let observed = [
            BlockValue::Sticky { flags: 0x1FE },
            BlockValue::Filter {
                flags: 0x7E,
                wait: 1000,
                delay: 1000,
                repeat: 500,
                bounce: 0,
            },
            BlockValue::Toggle { flags: 0x3E },
            mouse_seed,
            BlockValue::Cues(false),
            BlockValue::Duration(5),
        ];
        for (block, want) in Block::ALL.into_iter().zip(observed) {
            assert_eq!(fake.value(block), want);
        }
        assert_eq!(fake.ui_effects(), Ok(true));

        fake.alter_on_set(Block::StickyKeys, |v| {
            if let BlockValue::Sticky { flags } = v {
                *flags |= 0x8;
            }
        });
        fake.set(&BlockValue::Sticky { flags: 0 }).unwrap();
        assert_eq!(
            fake.value(Block::StickyKeys),
            BlockValue::Sticky { flags: 0x8 }
        );

        fake.fail_get_from(Block::FilterKeys, 2);
        assert!(fake.get(Block::FilterKeys).is_ok());
        assert_eq!(fake.get(Block::FilterKeys), Err(ApiError { code: 5 }));
        assert_eq!(fake.get(Block::FilterKeys), Err(ApiError { code: 5 }));

        fake.alter_after_get(Block::ToggleKeys, 1, |v| {
            if let BlockValue::Toggle { flags } = v {
                *flags = 0;
            }
        });
        assert_eq!(
            fake.get(Block::ToggleKeys),
            Ok(BlockValue::Toggle { flags: 0x3E })
        );
        assert_eq!(
            fake.get(Block::ToggleKeys),
            Ok(BlockValue::Toggle { flags: 0 })
        );
        fake.put(BlockValue::Toggle { flags: 0x3E });
        assert_eq!(
            fake.get(Block::ToggleKeys),
            Ok(BlockValue::Toggle { flags: 0x3E })
        );
        // The alter ran once: the third GET did not reset the stored value.
        assert_eq!(
            fake.value(Block::ToggleKeys),
            BlockValue::Toggle { flags: 0x3E }
        );

        let refused = BlockValue::Mouse {
            flags: 1,
            max_speed: 1,
            time_to_max: 1,
            ctrl_speed: 0,
            reserved1: 0,
            reserved2: 0,
        };
        fake.fail_set(Block::MouseKeys);
        assert_eq!(fake.set(&refused), Err(ApiError { code: 5 }));
        // A refused SET stores nothing.
        assert_eq!(fake.value(Block::MouseKeys), mouse_seed);

        fake.fail_readback(Block::MessageDuration);
        // The readback only fails after a SET.
        assert_eq!(
            fake.get(Block::MessageDuration),
            Ok(BlockValue::Duration(5))
        );
        fake.set(&BlockValue::Duration(7)).unwrap();
        assert_eq!(fake.value(Block::MessageDuration), BlockValue::Duration(7));
        assert_eq!(fake.get(Block::MessageDuration), Err(ApiError { code: 5 }));

        assert_eq!(
            fake.calls(),
            vec![
                AkCall::UiEffects,
                AkCall::Set(BlockValue::Sticky { flags: 0 }),
                AkCall::Get(Block::FilterKeys),
                AkCall::Get(Block::FilterKeys),
                AkCall::Get(Block::FilterKeys),
                AkCall::Get(Block::ToggleKeys),
                AkCall::Get(Block::ToggleKeys),
                AkCall::Get(Block::ToggleKeys),
                AkCall::Set(refused),
                AkCall::Get(Block::MessageDuration),
                AkCall::Set(BlockValue::Duration(7)),
                AkCall::Get(Block::MessageDuration),
            ]
        );
        assert_eq!(
            fake.sets(),
            vec![
                BlockValue::Sticky { flags: 0 },
                refused,
                BlockValue::Duration(7)
            ]
        );
    }

    #[test]
    fn every_real_read_succeeds() {
        // Read only: this test never calls `set`.
        let api = SpiAccessKeys;
        for b in Block::ALL {
            let v = api.get(b).unwrap_or_else(|e| panic!("{b:?}: {e:?}"));
            assert_eq!(v.block(), b);
            match v {
                BlockValue::Mouse {
                    max_speed,
                    time_to_max,
                    ..
                } => {
                    if max_speed != 0 {
                        assert!((10..=360).contains(&max_speed), "max_speed {max_speed}");
                        assert!(
                            (1000..=5000).contains(&time_to_max),
                            "time_to_max {time_to_max}"
                        );
                    }
                }
                BlockValue::Duration(n) => assert!(n >= 1, "duration {n}"),
                _ => {}
            }
        }
        assert!(api.ui_effects().is_ok());
    }
}

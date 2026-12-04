use super::{AkId, AkValue, Block};

/// One structure or value as Windows holds it, without `cbSize`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockValue {
    Sticky {
        flags: u32,
    },
    Filter {
        flags: u32,
        wait: u32,
        delay: u32,
        repeat: u32,
        bounce: u32,
    },
    Toggle {
        flags: u32,
    },
    Mouse {
        flags: u32,
        max_speed: u32,
        time_to_max: u32,
        ctrl_speed: u32,
        reserved1: u32,
        reserved2: u32,
    },
    Cues(bool),
    Duration(u32),
}

impl BlockValue {
    pub fn block(&self) -> Block {
        match self {
            BlockValue::Sticky { .. } => Block::StickyKeys,
            BlockValue::Filter { .. } => Block::FilterKeys,
            BlockValue::Toggle { .. } => Block::ToggleKeys,
            BlockValue::Mouse { .. } => Block::MouseKeys,
            BlockValue::Cues(_) => Block::KeyboardCues,
            BlockValue::Duration(_) => Block::MessageDuration,
        }
    }

    /// `dwFlags`, for the four structures.
    pub fn flags(&self) -> Option<u32> {
        match *self {
            BlockValue::Sticky { flags }
            | BlockValue::Filter { flags, .. }
            | BlockValue::Toggle { flags }
            | BlockValue::Mouse { flags, .. } => Some(flags),
            BlockValue::Cues(_) | BlockValue::Duration(_) => None,
        }
    }

    fn with_flags(&self, new: u32) -> BlockValue {
        let mut out = *self;
        match &mut out {
            BlockValue::Sticky { flags }
            | BlockValue::Filter { flags, .. }
            | BlockValue::Toggle { flags }
            | BlockValue::Mouse { flags, .. } => *flags = new,
            BlockValue::Cues(_) | BlockValue::Duration(_) => {}
        }
        out
    }
}

/// What changed in a block that the job did not ask to change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherChanges {
    pub bits: u32,
    pub fields: Vec<&'static str>,
    /// Untouched rows whose value changed: `(id, before, after)`.
    pub rows: Vec<(AkId, AkValue, AkValue)>,
}

/// The value of `id` in `block`, `None` when `id` is in another block.
pub fn row_value(block: &BlockValue, id: AkId) -> Option<AkValue> {
    if id.block() != block.block() {
        return None;
    }
    if let (Some(bit), Some(flags)) = (id.bit(), block.flags()) {
        return Some(AkValue::Flag(flags & bit != 0));
    }
    match (*block, id) {
        (BlockValue::Mouse { max_speed, .. }, AkId::MouseSpeed) => Some(AkValue::Number(max_speed)),
        (BlockValue::Mouse { time_to_max, .. }, AkId::MouseAcceleration) => {
            Some(AkValue::Number(time_to_max))
        }
        (BlockValue::Cues(on), AkId::KeyboardCues) => Some(AkValue::Flag(on)),
        (BlockValue::Duration(s), AkId::NotificationTime) => Some(AkValue::Number(s)),
        _ => None,
    }
}

/// `block` with only the bit or field of `id` set to `value`; `None` when
/// `id` is not in this block or `value` has the wrong shape.
pub fn with_row(block: &BlockValue, id: AkId, value: AkValue) -> Option<BlockValue> {
    if id.block() != block.block() {
        return None;
    }
    if let (Some(bit), Some(flags)) = (id.bit(), block.flags()) {
        let AkValue::Flag(on) = value else {
            return None;
        };
        let new = if on { flags | bit } else { flags & !bit };
        return Some(block.with_flags(new));
    }
    let mut out = *block;
    match (&mut out, id, value) {
        (BlockValue::Mouse { max_speed, .. }, AkId::MouseSpeed, AkValue::Number(n)) => {
            *max_speed = n;
        }
        (BlockValue::Mouse { time_to_max, .. }, AkId::MouseAcceleration, AkValue::Number(n)) => {
            *time_to_max = n;
        }
        (BlockValue::Cues(on), AkId::KeyboardCues, AkValue::Flag(v)) => *on = v,
        (BlockValue::Duration(s), AkId::NotificationTime, AkValue::Number(n)) => *s = n,
        _ => return None,
    }
    Some(out)
}

/// The preserved bits and fields that differ between what was written and
/// what was read back; `None` when nothing differs. Bits of the ignore mask
/// and of the touched rows, and fields of touched rows, are not compared.
pub fn other_changes(
    written: &BlockValue,
    read: &BlockValue,
    touched: &[AkId],
) -> Option<OtherChanges> {
    let block = written.block();
    if block != read.block() {
        return None;
    }
    let touched_bits = touched
        .iter()
        .filter_map(|id| id.bit())
        .fold(0, |a, b| a | b);
    let bits = match (written.flags(), read.flags()) {
        (Some(w), Some(r)) => (w ^ r) & !block.ignore_mask() & !touched_bits,
        _ => 0,
    };

    let mut fields = Vec::new();
    let mut check = |name: &'static str, w: u32, r: u32, owner: Option<AkId>| {
        if w != r && owner.is_none_or(|id| !touched.contains(&id)) {
            fields.push(name);
        }
    };
    match (*written, *read) {
        (
            BlockValue::Filter {
                wait,
                delay,
                repeat,
                bounce,
                ..
            },
            BlockValue::Filter {
                wait: w2,
                delay: d2,
                repeat: r2,
                bounce: b2,
                ..
            },
        ) => {
            check("iWaitMSec", wait, w2, None);
            check("iDelayMSec", delay, d2, None);
            check("iRepeatMSec", repeat, r2, None);
            check("iBounceMSec", bounce, b2, None);
        }
        (
            BlockValue::Mouse {
                max_speed,
                time_to_max,
                ctrl_speed,
                reserved1,
                reserved2,
                ..
            },
            BlockValue::Mouse {
                max_speed: m2,
                time_to_max: t2,
                ctrl_speed: c2,
                reserved1: x2,
                reserved2: y2,
                ..
            },
        ) => {
            check("iMaxSpeed", max_speed, m2, Some(AkId::MouseSpeed));
            check(
                "iTimeToMaxSpeed",
                time_to_max,
                t2,
                Some(AkId::MouseAcceleration),
            );
            check("iCtrlSpeed", ctrl_speed, c2, None);
            check("dwReserved1", reserved1, x2, None);
            check("dwReserved2", reserved2, y2, None);
        }
        _ => {}
    }

    let rows: Vec<(AkId, AkValue, AkValue)> = block
        .rows()
        .filter(|id| !touched.contains(id))
        .filter_map(|id| {
            let before = row_value(written, id)?;
            let after = row_value(read, id)?;
            (before != after).then_some((id, before, after))
        })
        .collect();

    (bits != 0 || !fields.is_empty() || !rows.is_empty()).then_some(OtherChanges {
        bits,
        fields,
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Accessibility::{
        SKF_AUDIBLEFEEDBACK, SKF_CONFIRMHOTKEY, SKF_HOTKEYACTIVE,
    };

    const STICKY: BlockValue = BlockValue::Sticky { flags: 0x1FE };
    const FILTER: BlockValue = BlockValue::Filter {
        flags: 0x7E,
        wait: 1000,
        delay: 1000,
        repeat: 500,
        bounce: 0,
    };
    const TOGGLE: BlockValue = BlockValue::Toggle { flags: 0x3E };
    const MOUSE: BlockValue = BlockValue::Mouse {
        flags: 0x1000003E,
        max_speed: 80,
        time_to_max: 3000,
        ctrl_speed: 0,
        reserved1: 0,
        reserved2: 0,
    };

    fn with_flags(b: &BlockValue, flags: u32) -> BlockValue {
        match *b {
            BlockValue::Sticky { .. } => BlockValue::Sticky { flags },
            BlockValue::Filter {
                wait,
                delay,
                repeat,
                bounce,
                ..
            } => BlockValue::Filter {
                flags,
                wait,
                delay,
                repeat,
                bounce,
            },
            BlockValue::Toggle { .. } => BlockValue::Toggle { flags },
            BlockValue::Mouse {
                max_speed,
                time_to_max,
                ctrl_speed,
                reserved1,
                reserved2,
                ..
            } => BlockValue::Mouse {
                flags,
                max_speed,
                time_to_max,
                ctrl_speed,
                reserved1,
                reserved2,
            },
            other => other,
        }
    }

    /// The seeds with every numeric field non-zero.
    fn seeds() -> [BlockValue; 4] {
        [
            STICKY,
            BlockValue::Filter {
                flags: 0x7E,
                wait: 1000,
                delay: 1000,
                repeat: 500,
                bounce: 7,
            },
            TOGGLE,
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
    fn row_values_read_the_observed_seed() {
        assert_eq!(
            row_value(&STICKY, AkId::StickyShortcut),
            Some(AkValue::Flag(true))
        );
        assert_eq!(
            row_value(&STICKY, AkId::StickyKeys),
            Some(AkValue::Flag(false))
        );
        assert_eq!(
            row_value(&MOUSE, AkId::MouseSpeed),
            Some(AkValue::Number(80))
        );
        assert_eq!(
            row_value(&MOUSE, AkId::MouseAcceleration),
            Some(AkValue::Number(3000))
        );
        assert_eq!(
            row_value(&MOUSE, AkId::MouseNumlock),
            Some(AkValue::Flag(false))
        );
        assert_eq!(row_value(&STICKY, AkId::FilterKeys), None);
        assert_eq!(
            row_value(&BlockValue::Cues(true), AkId::KeyboardCues),
            Some(AkValue::Flag(true))
        );
        assert_eq!(
            row_value(&BlockValue::Duration(7), AkId::NotificationTime),
            Some(AkValue::Number(7))
        );
        assert_eq!(STICKY.block(), Block::StickyKeys);
        assert_eq!(MOUSE.flags(), Some(0x1000003E));
        assert_eq!(BlockValue::Cues(true).flags(), None);
        assert_eq!(BlockValue::Duration(5).flags(), None);
    }

    #[test]
    fn with_row_changes_only_its_own_bit() {
        for seed in seeds() {
            for id in seed.block().rows() {
                let Some(bit) = id.bit() else { continue };
                for b in 0..32 {
                    for input in [1u32 << b, !(1u32 << b)] {
                        for want in [true, false] {
                            let base = with_flags(&seed, input);
                            let out = with_row(&base, id, AkValue::Flag(want)).unwrap();
                            let flags = if want { input | bit } else { input & !bit };
                            assert_eq!(out, with_flags(&base, flags), "{id:?} bit {b}");
                            assert_eq!(out.flags().unwrap() & bit != 0, want);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn with_row_changes_only_its_own_field() {
        let out = with_row(&MOUSE, AkId::MouseSpeed, AkValue::Number(120)).unwrap();
        assert_eq!(
            out,
            BlockValue::Mouse {
                flags: 0x1000003E,
                max_speed: 120,
                time_to_max: 3000,
                ctrl_speed: 0,
                reserved1: 0,
                reserved2: 0,
            }
        );
        let out = with_row(&MOUSE, AkId::MouseAcceleration, AkValue::Number(2000)).unwrap();
        assert_eq!(
            out,
            BlockValue::Mouse {
                flags: 0x1000003E,
                max_speed: 80,
                time_to_max: 2000,
                ctrl_speed: 0,
                reserved1: 0,
                reserved2: 0,
            }
        );
        assert_eq!(
            with_row(&MOUSE, AkId::FilterKeys, AkValue::Flag(true)),
            None
        );
        assert_eq!(
            with_row(&MOUSE, AkId::MouseSpeed, AkValue::Flag(true)),
            None
        );
        assert_eq!(with_row(&MOUSE, AkId::MouseKeys, AkValue::Number(1)), None);
        assert_eq!(
            with_row(
                &BlockValue::Cues(false),
                AkId::KeyboardCues,
                AkValue::Flag(true)
            ),
            Some(BlockValue::Cues(true))
        );
        assert_eq!(
            with_row(
                &BlockValue::Duration(5),
                AkId::NotificationTime,
                AkValue::Number(30)
            ),
            Some(BlockValue::Duration(30))
        );
    }

    #[test]
    fn ignored_bits_are_not_changes() {
        for seed in seeds() {
            let mask = seed.block().ignore_mask();
            for b in 0..32 {
                let bit = 1u32 << b;
                if mask & bit == 0 {
                    continue;
                }
                let read = with_flags(&seed, seed.flags().unwrap() ^ bit);
                assert_eq!(
                    other_changes(&seed, &read, &[]),
                    None,
                    "{:?} {bit:#x}",
                    seed.block()
                );
            }
        }
        // Spot checks named by the spec.
        let read = with_flags(&MOUSE, 0x1000003E ^ 0x10000000);
        assert_eq!(other_changes(&MOUSE, &read, &[]), None);
        for bit in [0x00C0_0000u32, 0xC000_0000] {
            let read = with_flags(&STICKY, 0x1FE ^ bit);
            assert_eq!(other_changes(&STICKY, &read, &[]), None);
        }
    }

    #[test]
    fn preserved_bits_and_fields_are_changes() {
        let read = with_flags(&STICKY, 0x1FE ^ SKF_CONFIRMHOTKEY);
        let c = other_changes(&STICKY, &read, &[]).unwrap();
        assert_eq!(c.bits, 0x8);
        assert!(c.fields.is_empty());

        let read = BlockValue::Filter {
            flags: 0x7E,
            wait: 0,
            delay: 1000,
            repeat: 500,
            bounce: 0,
        };
        let c = other_changes(&FILTER, &read, &[]).unwrap();
        assert_eq!(c.bits, 0);
        assert_eq!(c.fields, ["iWaitMSec"]);

        let read = BlockValue::Mouse {
            flags: 0x1000003E,
            max_speed: 80,
            time_to_max: 3000,
            ctrl_speed: 5,
            reserved1: 0,
            reserved2: 6,
        };
        let c = other_changes(&MOUSE, &read, &[]).unwrap();
        assert_eq!(c.fields, ["iCtrlSpeed", "dwReserved2"]);

        let read = with_flags(&STICKY, 0x1FE ^ 0x200);
        assert_eq!(other_changes(&STICKY, &read, &[]).unwrap().bits, 0x200);

        assert_eq!(other_changes(&STICKY, &STICKY, &[]), None);
    }

    #[test]
    fn an_untouched_row_that_changed_is_named() {
        let read = with_flags(&STICKY, 0x1FE & !SKF_HOTKEYACTIVE);
        let c = other_changes(&STICKY, &read, &[AkId::StickySound]).unwrap();
        assert_eq!(
            c.rows,
            [(
                AkId::StickyShortcut,
                AkValue::Flag(true),
                AkValue::Flag(false)
            )]
        );
        assert_eq!(c.bits, 0x4);

        // A touched row's own bit differing is not an "other" change.
        let read = with_flags(&STICKY, (0x1FE & !SKF_HOTKEYACTIVE) ^ SKF_AUDIBLEFEEDBACK);
        let c = other_changes(&STICKY, &read, &[AkId::StickySound]).unwrap();
        assert_eq!(c.bits, 0x4);
        assert_eq!(c.rows.len(), 1);

        // Touching it too leaves nothing.
        let touched = [AkId::StickySound, AkId::StickyShortcut];
        assert_eq!(other_changes(&STICKY, &read, &touched), None);

        // A touched field is not compared.
        let read = with_row(&MOUSE, AkId::MouseSpeed, AkValue::Number(120)).unwrap();
        assert_eq!(other_changes(&MOUSE, &read, &[AkId::MouseSpeed]), None);
        let c = other_changes(&MOUSE, &read, &[]).unwrap();
        assert_eq!(c.fields, ["iMaxSpeed"]);
        assert_eq!(
            c.rows,
            [(AkId::MouseSpeed, AkValue::Number(80), AkValue::Number(120))]
        );
    }
}

use super::{AkRule, OtherChanges};
use crate::sysparams::AccountCheck;
use serde::{Deserialize, Serialize};

/// The settings, in catalog order (spec 5.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AkId {
    StickyKeys,
    StickyShortcut,
    StickyLock,
    StickyTwoKeysOff,
    StickySound,
    FilterKeys,
    FilterShortcut,
    FilterBeep,
    ToggleKeys,
    ToggleShortcut,
    MouseKeys,
    MouseShortcut,
    MouseSpeed,
    MouseAcceleration,
    MouseModifiers,
    MouseNumlock,
    KeyboardCues,
    NotificationTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AkSection {
    Sticky,
    Filter,
    Toggle,
    Mouse,
    Keyboard,
}

impl AkSection {
    pub const ALL: [AkSection; 5] = [
        AkSection::Sticky,
        AkSection::Filter,
        AkSection::Toggle,
        AkSection::Mouse,
        AkSection::Keyboard,
    ];
}

/// What one SPI GET / SET pair reads and writes, in write order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Block {
    StickyKeys,
    FilterKeys,
    ToggleKeys,
    MouseKeys,
    KeyboardCues,
    MessageDuration,
}

impl Block {
    pub const ALL: [Block; 6] = [
        Block::StickyKeys,
        Block::FilterKeys,
        Block::ToggleKeys,
        Block::MouseKeys,
        Block::KeyboardCues,
        Block::MessageDuration,
    ];

    pub fn get_action(self) -> u32 {
        match self {
            Block::StickyKeys => 0x003A,
            Block::FilterKeys => 0x0032,
            Block::ToggleKeys => 0x0034,
            Block::MouseKeys => 0x0036,
            Block::KeyboardCues => 0x100A,
            Block::MessageDuration => 0x2016,
        }
    }

    pub fn set_action(self) -> u32 {
        match self {
            Block::StickyKeys => 0x003B,
            Block::FilterKeys => 0x0033,
            Block::ToggleKeys => 0x0035,
            Block::MouseKeys => 0x0037,
            Block::KeyboardCues => 0x100B,
            Block::MessageDuration => 0x2017,
        }
    }

    /// The state bits Windows changes by itself (spec 5.4): never compared.
    pub fn ignore_mask(self) -> u32 {
        match self {
            Block::StickyKeys => 0xFFFF_0002,
            Block::FilterKeys | Block::ToggleKeys => 0x2,
            Block::MouseKeys => 0xB300_0002,
            Block::KeyboardCues | Block::MessageDuration => 0,
        }
    }

    pub fn section(self) -> AkSection {
        match self {
            Block::StickyKeys => AkSection::Sticky,
            Block::FilterKeys => AkSection::Filter,
            Block::ToggleKeys => AkSection::Toggle,
            Block::MouseKeys => AkSection::Mouse,
            Block::KeyboardCues | Block::MessageDuration => AkSection::Keyboard,
        }
    }

    /// The rows of this block, in catalog order.
    pub fn rows(self) -> impl Iterator<Item = AkId> {
        AkId::ALL.into_iter().filter(move |id| id.block() == self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AkControl {
    Toggle,
    NumLock,
    Slider { min: u32, max: u32, step: u32 },
    Duration,
}

/// The notification times the dropdown offers, in seconds.
pub const DURATIONS: [u32; 6] = [5, 7, 15, 30, 60, 300];

impl AkId {
    pub const ALL: [AkId; 18] = [
        AkId::StickyKeys,
        AkId::StickyShortcut,
        AkId::StickyLock,
        AkId::StickyTwoKeysOff,
        AkId::StickySound,
        AkId::FilterKeys,
        AkId::FilterShortcut,
        AkId::FilterBeep,
        AkId::ToggleKeys,
        AkId::ToggleShortcut,
        AkId::MouseKeys,
        AkId::MouseShortcut,
        AkId::MouseSpeed,
        AkId::MouseAcceleration,
        AkId::MouseModifiers,
        AkId::MouseNumlock,
        AkId::KeyboardCues,
        AkId::NotificationTime,
    ];

    /// The stable id of the store, History and the docs.
    pub fn key(self) -> &'static str {
        match self {
            AkId::StickyKeys => "sticky_keys",
            AkId::StickyShortcut => "sticky_shortcut",
            AkId::StickyLock => "sticky_lock",
            AkId::StickyTwoKeysOff => "sticky_two_keys_off",
            AkId::StickySound => "sticky_sound",
            AkId::FilterKeys => "filter_keys",
            AkId::FilterShortcut => "filter_shortcut",
            AkId::FilterBeep => "filter_beep",
            AkId::ToggleKeys => "toggle_keys",
            AkId::ToggleShortcut => "toggle_shortcut",
            AkId::MouseKeys => "mouse_keys",
            AkId::MouseShortcut => "mouse_shortcut",
            AkId::MouseSpeed => "mouse_speed",
            AkId::MouseAcceleration => "mouse_acceleration",
            AkId::MouseModifiers => "mouse_modifiers",
            AkId::MouseNumlock => "mouse_numlock",
            AkId::KeyboardCues => "keyboard_cues",
            AkId::NotificationTime => "notification_time",
        }
    }

    pub fn from_key(key: &str) -> Option<AkId> {
        AkId::ALL.into_iter().find(|id| id.key() == key)
    }

    pub fn section(self) -> AkSection {
        self.block().section()
    }

    pub fn block(self) -> Block {
        match self {
            AkId::StickyKeys
            | AkId::StickyShortcut
            | AkId::StickyLock
            | AkId::StickyTwoKeysOff
            | AkId::StickySound => Block::StickyKeys,
            AkId::FilterKeys | AkId::FilterShortcut | AkId::FilterBeep => Block::FilterKeys,
            AkId::ToggleKeys | AkId::ToggleShortcut => Block::ToggleKeys,
            AkId::MouseKeys
            | AkId::MouseShortcut
            | AkId::MouseSpeed
            | AkId::MouseAcceleration
            | AkId::MouseModifiers
            | AkId::MouseNumlock => Block::MouseKeys,
            AkId::KeyboardCues => Block::KeyboardCues,
            AkId::NotificationTime => Block::MessageDuration,
        }
    }

    /// The bit of `dwFlags` of the 14 flag rows of the four structures.
    pub fn bit(self) -> Option<u32> {
        match self {
            AkId::StickyKeys | AkId::FilterKeys | AkId::ToggleKeys | AkId::MouseKeys => Some(0x1),
            AkId::StickyShortcut
            | AkId::FilterShortcut
            | AkId::ToggleShortcut
            | AkId::MouseShortcut => Some(0x4),
            AkId::StickyLock | AkId::MouseNumlock => Some(0x80),
            AkId::StickyTwoKeysOff => Some(0x100),
            AkId::StickySound | AkId::FilterBeep | AkId::MouseModifiers => Some(0x40),
            AkId::MouseSpeed
            | AkId::MouseAcceleration
            | AkId::KeyboardCues
            | AkId::NotificationTime => None,
        }
    }

    /// The numeric member of `MOUSEKEYS` the row owns.
    pub fn field(self) -> Option<&'static str> {
        match self {
            AkId::MouseSpeed => Some("iMaxSpeed"),
            AkId::MouseAcceleration => Some("iTimeToMaxSpeed"),
            _ => None,
        }
    }

    pub fn is_number(self) -> bool {
        matches!(
            self,
            AkId::MouseSpeed | AkId::MouseAcceleration | AkId::NotificationTime
        )
    }

    pub fn control(self) -> AkControl {
        match self {
            AkId::MouseNumlock => AkControl::NumLock,
            AkId::MouseSpeed => AkControl::Slider {
                min: 10,
                max: 360,
                step: 10,
            },
            AkId::MouseAcceleration => AkControl::Slider {
                min: 1000,
                max: 5000,
                step: 100,
            },
            AkId::NotificationTime => AkControl::Duration,
            _ => AkControl::Toggle,
        }
    }
}

/// One setting's value: `Flag` for toggles, `Number` for the numeric rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "data")]
pub enum AkValue {
    Flag(bool),
    Number(u32),
}

/// One wanted value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AkChange {
    pub id: AkId,
    pub value: AkValue,
}

/// Why an apply or restore is refused before anything is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AkProblem {
    Invalid { id: AkId, rule: AkRule },
    UnknownSetting(String),
    Unreadable { block: Block, code: u32 },
    WrongAccount { process: String, session: String },
    AccountUnknown(String),
    NotSaved(String),
    NoOriginal(String),
}

/// What went wrong after a write started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AkFailure {
    SetFailed {
        block: Block,
        code: u32,
    },
    Unreadable {
        block: Block,
        code: u32,
    },
    Unverified {
        block: Block,
        code: u32,
    },
    Mismatch {
        id: AkId,
        wanted: AkValue,
        read: AkValue,
    },
    OtherBitsChanged {
        block: Block,
        changes: OtherChanges,
    },
    HeldByUiEffects,
    StoreNotSaved(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AkIssue {
    Problem(AkProblem),
    Failure(AkFailure),
}

/// The problem to report when the process does not run as the signed-in
/// user, `None` when it does.
pub fn account_problem(check: &AccountCheck) -> Option<AkProblem> {
    match check {
        AccountCheck::Same => None,
        AccountCheck::Different { process, session } => Some(AkProblem::WrongAccount {
            process: process.clone(),
            session: session.clone(),
        }),
        AccountCheck::Unknown(why) => Some(AkProblem::AccountUnknown(why.clone())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Accessibility::{
        SKF_AUDIBLEFEEDBACK, SKF_AVAILABLE, SKF_HOTKEYACTIVE, SKF_LALTLATCHED, SKF_LALTLOCKED,
        SKF_LCTLLATCHED, SKF_LCTLLOCKED, SKF_LSHIFTLATCHED, SKF_LSHIFTLOCKED, SKF_LWINLATCHED,
        SKF_LWINLOCKED, SKF_RALTLATCHED, SKF_RALTLOCKED, SKF_RCTLLATCHED, SKF_RCTLLOCKED,
        SKF_RSHIFTLATCHED, SKF_RSHIFTLOCKED, SKF_RWINLATCHED, SKF_RWINLOCKED, SKF_STICKYKEYSON,
        SKF_TRISTATE, SKF_TWOKEYSOFF,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FKF_AVAILABLE, FKF_CLICKON, FKF_FILTERKEYSON, FKF_HOTKEYACTIVE, MKF_AVAILABLE,
        MKF_HOTKEYACTIVE, MKF_LEFTBUTTONDOWN, MKF_LEFTBUTTONSEL, MKF_MODIFIERS, MKF_MOUSEKEYSON,
        MKF_MOUSEMODE, MKF_REPLACENUMBERS, MKF_RIGHTBUTTONDOWN, MKF_RIGHTBUTTONSEL,
        SPI_GETFILTERKEYS, SPI_GETKEYBOARDCUES, SPI_GETMESSAGEDURATION, SPI_GETMOUSEKEYS,
        SPI_GETSTICKYKEYS, SPI_GETTOGGLEKEYS, SPI_SETFILTERKEYS, SPI_SETKEYBOARDCUES,
        SPI_SETMESSAGEDURATION, SPI_SETMOUSEKEYS, SPI_SETSTICKYKEYS, SPI_SETTOGGLEKEYS,
        TKF_AVAILABLE, TKF_HOTKEYACTIVE, TKF_TOGGLEKEYSON,
    };

    const KEYS: [&str; 18] = [
        "sticky_keys",
        "sticky_shortcut",
        "sticky_lock",
        "sticky_two_keys_off",
        "sticky_sound",
        "filter_keys",
        "filter_shortcut",
        "filter_beep",
        "toggle_keys",
        "toggle_shortcut",
        "mouse_keys",
        "mouse_shortcut",
        "mouse_speed",
        "mouse_acceleration",
        "mouse_modifiers",
        "mouse_numlock",
        "keyboard_cues",
        "notification_time",
    ];

    #[test]
    fn ids_are_the_spec_table_in_order() {
        assert_eq!(AkId::ALL.map(AkId::key), KEYS);
        let unique: std::collections::HashSet<_> = KEYS.iter().collect();
        assert_eq!(unique.len(), 18);
        for id in AkId::ALL {
            assert_eq!(AkId::from_key(id.key()), Some(id));
        }
        assert_eq!(AkId::from_key("sticky"), None);
        assert!(
            AkId::ALL.windows(2).all(|w| w[0] < w[1]),
            "Ord is catalog order"
        );

        use AkSection::*;
        let sections = [
            vec![Sticky; 5],
            vec![Filter; 3],
            vec![Toggle; 2],
            vec![Mouse; 6],
            vec![Keyboard; 2],
        ]
        .concat();
        assert_eq!(AkId::ALL.map(AkId::section).to_vec(), sections);
        assert_eq!(AkSection::ALL, [Sticky, Filter, Toggle, Mouse, Keyboard]);

        let blocks = [
            vec![Block::StickyKeys; 5],
            vec![Block::FilterKeys; 3],
            vec![Block::ToggleKeys; 2],
            vec![Block::MouseKeys; 6],
            vec![Block::KeyboardCues],
            vec![Block::MessageDuration],
        ]
        .concat();
        assert_eq!(AkId::ALL.map(AkId::block).to_vec(), blocks);
        assert_eq!(Block::StickyKeys.section(), Sticky);
        assert_eq!(Block::KeyboardCues.section(), Keyboard);
        assert_eq!(Block::MessageDuration.section(), Keyboard);
        let rows: Vec<AkId> = Block::MouseKeys.rows().collect();
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[0], AkId::MouseKeys);
        assert_eq!(rows[5], AkId::MouseNumlock);
    }

    #[test]
    fn each_bit_is_its_windows_sys_constant() {
        let table: [(AkId, u32, u32); 14] = [
            (AkId::StickyKeys, SKF_STICKYKEYSON, 0x1),
            (AkId::StickyShortcut, SKF_HOTKEYACTIVE, 0x4),
            (AkId::StickyLock, SKF_TRISTATE, 0x80),
            (AkId::StickyTwoKeysOff, SKF_TWOKEYSOFF, 0x100),
            (AkId::StickySound, SKF_AUDIBLEFEEDBACK, 0x40),
            (AkId::FilterKeys, FKF_FILTERKEYSON, 0x1),
            (AkId::FilterShortcut, FKF_HOTKEYACTIVE, 0x4),
            (AkId::FilterBeep, FKF_CLICKON, 0x40),
            (AkId::ToggleKeys, TKF_TOGGLEKEYSON, 0x1),
            (AkId::ToggleShortcut, TKF_HOTKEYACTIVE, 0x4),
            (AkId::MouseKeys, MKF_MOUSEKEYSON, 0x1),
            (AkId::MouseShortcut, MKF_HOTKEYACTIVE, 0x4),
            (AkId::MouseModifiers, MKF_MODIFIERS, 0x40),
            (AkId::MouseNumlock, MKF_REPLACENUMBERS, 0x80),
        ];
        for (id, constant, hex) in table {
            assert_eq!(id.bit(), Some(constant), "{id:?}");
            assert_eq!(id.bit(), Some(hex), "{id:?}");
        }
        for id in [
            AkId::MouseSpeed,
            AkId::MouseAcceleration,
            AkId::KeyboardCues,
            AkId::NotificationTime,
        ] {
            assert_eq!(id.bit(), None, "{id:?}");
        }
        assert_eq!(AkId::MouseSpeed.field(), Some("iMaxSpeed"));
        assert_eq!(AkId::MouseAcceleration.field(), Some("iTimeToMaxSpeed"));
        assert_eq!(AkId::MouseKeys.field(), None);
        assert_eq!(AkId::NotificationTime.field(), None);
        let numbers: Vec<AkId> = AkId::ALL.into_iter().filter(|i| i.is_number()).collect();
        assert_eq!(
            numbers,
            [
                AkId::MouseSpeed,
                AkId::MouseAcceleration,
                AkId::NotificationTime
            ]
        );
    }

    #[test]
    fn each_action_is_its_windows_sys_constant() {
        let table = [
            (
                Block::StickyKeys,
                SPI_GETSTICKYKEYS,
                SPI_SETSTICKYKEYS,
                0x3A,
                0x3B,
            ),
            (
                Block::FilterKeys,
                SPI_GETFILTERKEYS,
                SPI_SETFILTERKEYS,
                0x32,
                0x33,
            ),
            (
                Block::ToggleKeys,
                SPI_GETTOGGLEKEYS,
                SPI_SETTOGGLEKEYS,
                0x34,
                0x35,
            ),
            (
                Block::MouseKeys,
                SPI_GETMOUSEKEYS,
                SPI_SETMOUSEKEYS,
                0x36,
                0x37,
            ),
            (
                Block::KeyboardCues,
                SPI_GETKEYBOARDCUES,
                SPI_SETKEYBOARDCUES,
                0x100A,
                0x100B,
            ),
            (
                Block::MessageDuration,
                SPI_GETMESSAGEDURATION,
                SPI_SETMESSAGEDURATION,
                0x2016,
                0x2017,
            ),
        ];
        for (block, get, set, get_hex, set_hex) in table {
            assert_eq!(block.get_action(), get, "{block:?}");
            assert_eq!(block.set_action(), set, "{block:?}");
            assert_eq!(block.get_action(), get_hex, "{block:?}");
            assert_eq!(block.set_action(), set_hex, "{block:?}");
        }
        assert_eq!(
            Block::ALL,
            [
                Block::StickyKeys,
                Block::FilterKeys,
                Block::ToggleKeys,
                Block::MouseKeys,
                Block::KeyboardCues,
                Block::MessageDuration
            ]
        );
    }

    #[test]
    fn ignore_masks_are_the_or_of_their_constants() {
        let sticky = SKF_AVAILABLE
            | SKF_LSHIFTLATCHED
            | SKF_RSHIFTLATCHED
            | SKF_LCTLLATCHED
            | SKF_RCTLLATCHED
            | SKF_LALTLATCHED
            | SKF_RALTLATCHED
            | SKF_LSHIFTLOCKED
            | SKF_RSHIFTLOCKED
            | SKF_LCTLLOCKED
            | SKF_RCTLLOCKED
            | SKF_LALTLOCKED
            | SKF_RALTLOCKED
            | SKF_LWINLATCHED
            | SKF_RWINLATCHED
            | SKF_LWINLOCKED
            | SKF_RWINLOCKED;
        assert_eq!(Block::StickyKeys.ignore_mask(), sticky);
        assert_eq!(sticky, 0xFFFF0002);
        assert_eq!(Block::FilterKeys.ignore_mask(), FKF_AVAILABLE);
        assert_eq!(Block::FilterKeys.ignore_mask(), 0x2);
        assert_eq!(Block::ToggleKeys.ignore_mask(), TKF_AVAILABLE);
        assert_eq!(Block::ToggleKeys.ignore_mask(), 0x2);
        let mouse = MKF_AVAILABLE
            | MKF_LEFTBUTTONDOWN
            | MKF_RIGHTBUTTONDOWN
            | MKF_LEFTBUTTONSEL
            | MKF_RIGHTBUTTONSEL
            | MKF_MOUSEMODE;
        assert_eq!(Block::MouseKeys.ignore_mask(), mouse);
        assert_eq!(mouse, 0xB3000002);
        assert_eq!(Block::KeyboardCues.ignore_mask(), 0);
        assert_eq!(Block::MessageDuration.ignore_mask(), 0);
    }

    #[test]
    fn controls_follow_the_spec() {
        assert_eq!(AkId::MouseNumlock.control(), AkControl::NumLock);
        assert_eq!(
            AkId::MouseSpeed.control(),
            AkControl::Slider {
                min: 10,
                max: 360,
                step: 10
            }
        );
        assert_eq!(
            AkId::MouseAcceleration.control(),
            AkControl::Slider {
                min: 1000,
                max: 5000,
                step: 100
            }
        );
        assert_eq!(AkId::NotificationTime.control(), AkControl::Duration);
        assert_eq!(AkId::KeyboardCues.control(), AkControl::Toggle);
        assert_eq!(AkId::StickyKeys.control(), AkControl::Toggle);
        assert_eq!(DURATIONS, [5, 7, 15, 30, 60, 300]);
    }

    #[test]
    fn the_value_serialises_like_setting_value() {
        assert_eq!(
            serde_json::to_string(&AkValue::Flag(true)).unwrap(),
            r#"{"kind":"Flag","data":true}"#
        );
        assert_eq!(
            serde_json::to_string(&AkValue::Number(80)).unwrap(),
            r#"{"kind":"Number","data":80}"#
        );
        let back: AkValue = serde_json::from_str(r#"{"kind":"Number","data":80}"#).unwrap();
        assert_eq!(back, AkValue::Number(80));
    }

    #[test]
    fn account_problem_maps_both_cases() {
        assert_eq!(account_problem(&AccountCheck::Same), None);
        assert_eq!(
            account_problem(&AccountCheck::Different {
                process: "PC\\Admin".into(),
                session: "PC\\Ana".into(),
            }),
            Some(AkProblem::WrongAccount {
                process: "PC\\Admin".into(),
                session: "PC\\Ana".into(),
            })
        );
        assert_eq!(
            account_problem(&AccountCheck::Unknown("x".into())),
            Some(AkProblem::AccountUnknown("x".into()))
        );
    }
}

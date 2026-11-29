//! The pure catalog: the 22 setting ids in write order, their sections,
//! controls, limits, choice lists and fixed pictures (spec 5.1 and 5.2).

use super::validate::RfRule;
use crate::sysparams::AccountCheck;
use windows_sys::Win32::Globalization::{
    LOCALE_ICURRDIGITS, LOCALE_ICURRENCY, LOCALE_IDIGITS, LOCALE_IFIRSTDAYOFWEEK,
    LOCALE_IFIRSTWEEKOFYEAR, LOCALE_ILZERO, LOCALE_IMEASURE, LOCALE_INEGCURR, LOCALE_INEGNUMBER,
    LOCALE_S1159, LOCALE_S2359, LOCALE_SCURRENCY, LOCALE_SDECIMAL, LOCALE_SGROUPING, LOCALE_SLIST,
    LOCALE_SLONGDATE, LOCALE_SMONDECIMALSEP, LOCALE_SMONTHOUSANDSEP, LOCALE_SSHORTDATE,
    LOCALE_SSHORTTIME, LOCALE_STHOUSAND, LOCALE_STIMEFORMAT,
};

/// One of the 22 settings. `Ord` is catalog order, which is write order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RegionId {
    ShortDate,
    LongDate,
    FirstDayOfWeek,
    FirstWeekOfYear,
    LongTime,
    ShortTime,
    AmSymbol,
    PmSymbol,
    DecimalSymbol,
    GroupingSymbol,
    DigitGrouping,
    DecimalDigits,
    LeadingZero,
    NegativeNumberFormat,
    ListSeparator,
    Measurement,
    CurrencySymbol,
    CurrencyPositiveFormat,
    CurrencyNegativeFormat,
    CurrencyDecimalDigits,
    CurrencyDecimalSymbol,
    CurrencyGroupingSymbol,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RfSection {
    Date,
    Time,
    Numbers,
    Currency,
}

impl RfSection {
    pub const ALL: [RfSection; 4] = [
        RfSection::Date,
        RfSection::Time,
        RfSection::Numbers,
        RfSection::Currency,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PictureKind {
    Date,
    Time,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RfControl {
    Picture(PictureKind),
    Symbol,
    Choice,
    Toggle,
    Segmented,
}

pub(crate) struct RfDescriptor {
    pub(crate) id: RegionId,
    pub(crate) lctype: u32,
}

macro_rules! descriptors {
    ($($id:ident => $lctype:ident),* $(,)?) => {
        [$(RfDescriptor { id: RegionId::$id, lctype: $lctype }),*]
    };
}

/// Every setting with its `LCTYPE`, in catalog order.
pub(crate) const RF_DESCRIPTORS: [RfDescriptor; 22] = descriptors! {
    ShortDate => LOCALE_SSHORTDATE,
    LongDate => LOCALE_SLONGDATE,
    FirstDayOfWeek => LOCALE_IFIRSTDAYOFWEEK,
    FirstWeekOfYear => LOCALE_IFIRSTWEEKOFYEAR,
    LongTime => LOCALE_STIMEFORMAT,
    ShortTime => LOCALE_SSHORTTIME,
    AmSymbol => LOCALE_S1159,
    PmSymbol => LOCALE_S2359,
    DecimalSymbol => LOCALE_SDECIMAL,
    GroupingSymbol => LOCALE_STHOUSAND,
    DigitGrouping => LOCALE_SGROUPING,
    DecimalDigits => LOCALE_IDIGITS,
    LeadingZero => LOCALE_ILZERO,
    NegativeNumberFormat => LOCALE_INEGNUMBER,
    ListSeparator => LOCALE_SLIST,
    Measurement => LOCALE_IMEASURE,
    CurrencySymbol => LOCALE_SCURRENCY,
    CurrencyPositiveFormat => LOCALE_ICURRENCY,
    CurrencyNegativeFormat => LOCALE_INEGCURR,
    CurrencyDecimalDigits => LOCALE_ICURRDIGITS,
    CurrencyDecimalSymbol => LOCALE_SMONDECIMALSEP,
    CurrencyGroupingSymbol => LOCALE_SMONTHOUSANDSEP,
};

/// The two decimal / grouping pairs that may not hold the same text.
pub const SYMBOL_PAIRS: [(RegionId, RegionId); 2] = [
    (RegionId::DecimalSymbol, RegionId::GroupingSymbol),
    (
        RegionId::CurrencyDecimalSymbol,
        RegionId::CurrencyGroupingSymbol,
    ),
];

const DIGITS_0_1: &[&str] = &["0", "1"];
const DIGITS_0_2: &[&str] = &["0", "1", "2"];
const DIGITS_0_3: &[&str] = &["0", "1", "2", "3"];
const DIGITS_0_4: &[&str] = &["0", "1", "2", "3", "4"];
const DIGITS_0_6: &[&str] = &["0", "1", "2", "3", "4", "5", "6"];
const DIGITS_0_9: &[&str] = &["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
const NUMBERS_0_15: &[&str] = &[
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15",
];
const GROUPINGS: &[&str] = &["3;0", "3;2;0", "3", "3;2"];

const SHORT_DATES: &[&str] = &[
    "yyyy-MM-dd",
    "dd/MM/yyyy",
    "d/M/yyyy",
    "MM/dd/yyyy",
    "M/d/yyyy",
    "dd.MM.yyyy",
    "dd-MM-yyyy",
    "yyyy/MM/dd",
    "dd/MM/yy",
];
const LONG_DATES: &[&str] = &[
    "dddd d MMMM yyyy",
    "d MMMM yyyy",
    "dddd, d MMMM yyyy",
    "dddd, MMMM d, yyyy",
    "MMMM d, yyyy",
    "dddd yyyy-MM-dd",
];
const LONG_TIMES: &[&str] = &["HH:mm:ss", "H:mm:ss", "hh:mm:ss tt", "h:mm:ss tt"];
const SHORT_TIMES: &[&str] = &["HH:mm", "H:mm", "hh:mm tt", "h:mm tt"];

impl RegionId {
    pub const ALL: [RegionId; 22] = [
        RegionId::ShortDate,
        RegionId::LongDate,
        RegionId::FirstDayOfWeek,
        RegionId::FirstWeekOfYear,
        RegionId::LongTime,
        RegionId::ShortTime,
        RegionId::AmSymbol,
        RegionId::PmSymbol,
        RegionId::DecimalSymbol,
        RegionId::GroupingSymbol,
        RegionId::DigitGrouping,
        RegionId::DecimalDigits,
        RegionId::LeadingZero,
        RegionId::NegativeNumberFormat,
        RegionId::ListSeparator,
        RegionId::Measurement,
        RegionId::CurrencySymbol,
        RegionId::CurrencyPositiveFormat,
        RegionId::CurrencyNegativeFormat,
        RegionId::CurrencyDecimalDigits,
        RegionId::CurrencyDecimalSymbol,
        RegionId::CurrencyGroupingSymbol,
    ];

    pub fn key(self) -> &'static str {
        use RegionId::*;
        match self {
            ShortDate => "short_date",
            LongDate => "long_date",
            FirstDayOfWeek => "first_day_of_week",
            FirstWeekOfYear => "first_week_of_year",
            LongTime => "long_time",
            ShortTime => "short_time",
            AmSymbol => "am_symbol",
            PmSymbol => "pm_symbol",
            DecimalSymbol => "decimal_symbol",
            GroupingSymbol => "grouping_symbol",
            DigitGrouping => "digit_grouping",
            DecimalDigits => "decimal_digits",
            LeadingZero => "leading_zero",
            NegativeNumberFormat => "negative_number_format",
            ListSeparator => "list_separator",
            Measurement => "measurement",
            CurrencySymbol => "currency_symbol",
            CurrencyPositiveFormat => "currency_positive_format",
            CurrencyNegativeFormat => "currency_negative_format",
            CurrencyDecimalDigits => "currency_decimal_digits",
            CurrencyDecimalSymbol => "currency_decimal_symbol",
            CurrencyGroupingSymbol => "currency_grouping_symbol",
        }
    }

    pub fn from_key(key: &str) -> Option<RegionId> {
        RegionId::ALL.into_iter().find(|id| id.key() == key)
    }

    pub fn section(self) -> RfSection {
        use RegionId::*;
        match self {
            ShortDate | LongDate | FirstDayOfWeek | FirstWeekOfYear => RfSection::Date,
            LongTime | ShortTime | AmSymbol | PmSymbol => RfSection::Time,
            DecimalSymbol | GroupingSymbol | DigitGrouping | DecimalDigits | LeadingZero
            | NegativeNumberFormat | ListSeparator | Measurement => RfSection::Numbers,
            CurrencySymbol
            | CurrencyPositiveFormat
            | CurrencyNegativeFormat
            | CurrencyDecimalDigits
            | CurrencyDecimalSymbol
            | CurrencyGroupingSymbol => RfSection::Currency,
        }
    }

    pub fn control(self) -> RfControl {
        use RegionId::*;
        match self {
            ShortDate | LongDate => RfControl::Picture(PictureKind::Date),
            LongTime | ShortTime => RfControl::Picture(PictureKind::Time),
            AmSymbol
            | PmSymbol
            | DecimalSymbol
            | GroupingSymbol
            | ListSeparator
            | CurrencySymbol
            | CurrencyDecimalSymbol
            | CurrencyGroupingSymbol => RfControl::Symbol,
            LeadingZero => RfControl::Toggle,
            Measurement => RfControl::Segmented,
            _ => RfControl::Choice,
        }
    }

    /// The maximum length in UTF-16 units, without the terminating NUL.
    pub fn max_units(self) -> usize {
        use RegionId::*;
        match self {
            ShortDate | LongDate | LongTime | ShortTime => 79,
            AmSymbol | PmSymbol => 14,
            CurrencySymbol => 12,
            DecimalSymbol
            | GroupingSymbol
            | ListSeparator
            | CurrencyDecimalSymbol
            | CurrencyGroupingSymbol => 3,
            _ => 5,
        }
    }

    /// The canonical texts of an enumeration, empty for the other controls.
    pub fn choices(self) -> &'static [&'static str] {
        use RegionId::*;
        match self {
            FirstDayOfWeek => DIGITS_0_6,
            FirstWeekOfYear => DIGITS_0_2,
            DigitGrouping => GROUPINGS,
            DecimalDigits | CurrencyDecimalDigits => DIGITS_0_9,
            NegativeNumberFormat => DIGITS_0_4,
            CurrencyPositiveFormat => DIGITS_0_3,
            CurrencyNegativeFormat => NUMBERS_0_15,
            LeadingZero | Measurement => DIGITS_0_1,
            _ => &[],
        }
    }

    /// The fixed pictures of the dropdown, empty for the other controls.
    pub fn fixed_pictures(self) -> &'static [&'static str] {
        match self {
            RegionId::ShortDate => SHORT_DATES,
            RegionId::LongDate => LONG_DATES,
            RegionId::LongTime => LONG_TIMES,
            RegionId::ShortTime => SHORT_TIMES,
            _ => &[],
        }
    }

    pub fn lctype(self) -> u32 {
        RF_DESCRIPTORS[self as usize].lctype
    }
}

/// One wanted value: Windows' own text form of the setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RfChange {
    pub id: RegionId,
    pub value: String,
}

/// Why an apply or restore is refused before anything is written.
/// `LocaleChanged`: the regional format is not the one the changes were
/// chosen under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RfProblem {
    Invalid { id: RegionId, rule: RfRule },
    UnknownSetting(String),
    Unreadable { id: RegionId, code: u32 },
    LocaleUnknown(u32),
    LocaleChanged { scanned: String, now: String },
    WrongAccount { process: String, session: String },
    AccountUnknown(String),
    NotSaved(String),
    NoOriginal(String),
}

/// What went wrong after a write started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RfFailure {
    SetFailed {
        id: RegionId,
        code: u32,
    },
    Unverified {
        id: RegionId,
        code: u32,
    },
    Mismatch {
        id: RegionId,
        wanted: String,
        read: String,
    },
    StoreNotSaved(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RfIssue {
    Problem(RfProblem),
    Failure(RfFailure),
}

/// The problem to report when the process does not run as the signed-in
/// user, `None` when it does.
pub fn account_problem(check: &AccountCheck) -> Option<RfProblem> {
    match check {
        AccountCheck::Same => None,
        AccountCheck::Different { process, session } => Some(RfProblem::WrongAccount {
            process: process.clone(),
            session: session.clone(),
        }),
        AccountCheck::Unknown(why) => Some(RfProblem::AccountUnknown(why.clone())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Globalization as g;

    const KEYS: [&str; 22] = [
        "short_date",
        "long_date",
        "first_day_of_week",
        "first_week_of_year",
        "long_time",
        "short_time",
        "am_symbol",
        "pm_symbol",
        "decimal_symbol",
        "grouping_symbol",
        "digit_grouping",
        "decimal_digits",
        "leading_zero",
        "negative_number_format",
        "list_separator",
        "measurement",
        "currency_symbol",
        "currency_positive_format",
        "currency_negative_format",
        "currency_decimal_digits",
        "currency_decimal_symbol",
        "currency_grouping_symbol",
    ];

    #[test]
    fn ids_are_the_spec_table_in_order() {
        assert_eq!(RegionId::ALL.map(RegionId::key), KEYS);
        for id in RegionId::ALL {
            assert_eq!(RegionId::from_key(id.key()), Some(id));
        }
        assert_eq!(RegionId::from_key("sdate"), None);
        let sections = RegionId::ALL.map(RegionId::section);
        let mut expected = Vec::new();
        for (section, n) in [
            (RfSection::Date, 4),
            (RfSection::Time, 4),
            (RfSection::Numbers, 8),
            (RfSection::Currency, 6),
        ] {
            expected.extend(std::iter::repeat_n(section, n));
        }
        assert_eq!(sections.to_vec(), expected);
        assert!(RegionId::ALL.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn each_lctype_is_its_windows_sys_constant() {
        assert_eq!(RF_DESCRIPTORS.map(|d| d.id), RegionId::ALL);
        let constants = [
            g::LOCALE_SSHORTDATE,
            g::LOCALE_SLONGDATE,
            g::LOCALE_IFIRSTDAYOFWEEK,
            g::LOCALE_IFIRSTWEEKOFYEAR,
            g::LOCALE_STIMEFORMAT,
            g::LOCALE_SSHORTTIME,
            g::LOCALE_S1159,
            g::LOCALE_S2359,
            g::LOCALE_SDECIMAL,
            g::LOCALE_STHOUSAND,
            g::LOCALE_SGROUPING,
            g::LOCALE_IDIGITS,
            g::LOCALE_ILZERO,
            g::LOCALE_INEGNUMBER,
            g::LOCALE_SLIST,
            g::LOCALE_IMEASURE,
            g::LOCALE_SCURRENCY,
            g::LOCALE_ICURRENCY,
            g::LOCALE_INEGCURR,
            g::LOCALE_ICURRDIGITS,
            g::LOCALE_SMONDECIMALSEP,
            g::LOCALE_SMONTHOUSANDSEP,
        ];
        let hex: [u32; 22] = [
            0x001F, 0x0020, 0x100C, 0x100D, 0x1003, 0x0079, 0x0028, 0x0029, 0x000E, 0x000F, 0x0010,
            0x0011, 0x0012, 0x1010, 0x000C, 0x000D, 0x0014, 0x001B, 0x001C, 0x0019, 0x0016, 0x0017,
        ];
        for (i, id) in RegionId::ALL.into_iter().enumerate() {
            assert_eq!(id.lctype(), constants[i], "{}", id.key());
            assert_eq!(id.lctype(), hex[i], "{}", id.key());
        }
    }

    fn range(n: usize) -> Vec<String> {
        (0..n).map(|i| i.to_string()).collect()
    }

    #[test]
    fn limits_controls_and_choices_follow_spec_5_1() {
        use RegionId::*;
        for id in RegionId::ALL {
            let want = match id {
                ShortDate | LongDate | LongTime | ShortTime => 79,
                AmSymbol | PmSymbol => 14,
                CurrencySymbol => 12,
                DecimalSymbol
                | GroupingSymbol
                | ListSeparator
                | CurrencyDecimalSymbol
                | CurrencyGroupingSymbol => 3,
                _ => 5,
            };
            assert_eq!(id.max_units(), want, "{}", id.key());
        }
        let cases: [(RegionId, Vec<String>); 7] = [
            (FirstDayOfWeek, range(7)),
            (FirstWeekOfYear, range(3)),
            (DecimalDigits, range(10)),
            (CurrencyDecimalDigits, range(10)),
            (NegativeNumberFormat, range(5)),
            (CurrencyPositiveFormat, range(4)),
            (CurrencyNegativeFormat, range(16)),
        ];
        for (id, want) in cases {
            assert_eq!(id.choices(), want.as_slice(), "{}", id.key());
        }
        assert_eq!(DigitGrouping.choices(), ["3;0", "3;2;0", "3", "3;2"]);
        assert_eq!(LeadingZero.choices(), ["0", "1"]);
        assert_eq!(Measurement.choices(), ["0", "1"]);
        assert!(ShortDate.choices().is_empty());
        assert!(DecimalSymbol.choices().is_empty());

        for id in RegionId::ALL {
            let want = match id {
                ShortDate | LongDate => RfControl::Picture(PictureKind::Date),
                LongTime | ShortTime => RfControl::Picture(PictureKind::Time),
                AmSymbol
                | PmSymbol
                | DecimalSymbol
                | GroupingSymbol
                | ListSeparator
                | CurrencySymbol
                | CurrencyDecimalSymbol
                | CurrencyGroupingSymbol => RfControl::Symbol,
                LeadingZero => RfControl::Toggle,
                Measurement => RfControl::Segmented,
                _ => RfControl::Choice,
            };
            assert_eq!(id.control(), want, "{}", id.key());
        }
    }

    #[test]
    fn fixed_pictures_follow_spec_5_2() {
        use RegionId::*;
        assert_eq!(
            ShortDate.fixed_pictures(),
            [
                "yyyy-MM-dd",
                "dd/MM/yyyy",
                "d/M/yyyy",
                "MM/dd/yyyy",
                "M/d/yyyy",
                "dd.MM.yyyy",
                "dd-MM-yyyy",
                "yyyy/MM/dd",
                "dd/MM/yy"
            ]
        );
        assert_eq!(
            LongDate.fixed_pictures(),
            [
                "dddd d MMMM yyyy",
                "d MMMM yyyy",
                "dddd, d MMMM yyyy",
                "dddd, MMMM d, yyyy",
                "MMMM d, yyyy",
                "dddd yyyy-MM-dd"
            ]
        );
        assert_eq!(
            LongTime.fixed_pictures(),
            ["HH:mm:ss", "H:mm:ss", "hh:mm:ss tt", "h:mm:ss tt"]
        );
        assert_eq!(
            ShortTime.fixed_pictures(),
            ["HH:mm", "H:mm", "hh:mm tt", "h:mm tt"]
        );
        assert!(DecimalSymbol.fixed_pictures().is_empty());
    }

    #[test]
    fn symbol_pairs_are_the_two_decimal_grouping_pairs() {
        assert_eq!(
            SYMBOL_PAIRS,
            [
                (RegionId::DecimalSymbol, RegionId::GroupingSymbol),
                (
                    RegionId::CurrencyDecimalSymbol,
                    RegionId::CurrencyGroupingSymbol
                ),
            ]
        );
    }

    #[test]
    fn account_problem_maps_both_cases() {
        assert_eq!(account_problem(&AccountCheck::Same), None);
        assert_eq!(
            account_problem(&AccountCheck::Different {
                process: "A\\a".into(),
                session: "B\\b".into()
            }),
            Some(RfProblem::WrongAccount {
                process: "A\\a".into(),
                session: "B\\b".into()
            })
        );
        assert_eq!(
            account_problem(&AccountCheck::Unknown("x".into())),
            Some(RfProblem::AccountUnknown("x".into()))
        );
    }
}

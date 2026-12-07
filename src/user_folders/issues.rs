//! The issues a scan, a check or an apply can report, and their English
//! texts (the UI translates them from the variants).

use super::{UfId, MAX_PATH_UNITS};
use crate::sysparams::AccountCheck;

/// Why a folder choice is refused (spec 5.2 and 5.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UfRule {
    Empty,
    NotAbsolute,
    NetworkPath,
    RelativeComponent,
    TrailingSpaceOrDot,
    TooLong,
    Missing,
    NotADirectory,
    NotFixedDrive,
    DriveRoot,
    SameAsOther { other: UfId },
    InsideOther { other: UfId },
    ContainsOther { other: UfId },
    ProfileRoot,
    SystemLocation,
    InsideOneDrive,
    Unreadable(u32),
}

/// What Windows could not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UfRead {
    Folder(UfId),
    Default(UfId),
    Places,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UfProblem {
    Invalid { id: UfId, rule: UfRule },
    UnknownSetting(String),
    Unreadable { what: UfRead, code: u32 },
    WrongAccount { process: String, session: String },
    AccountUnknown(String),
    PolicyUnknown(u32),
    PolicyBlocked,
    ManagedByOneDrive { id: UfId, by_policy: bool },
    ManagedNetwork { id: UfId },
    NotSaved(String),
    NoOriginal(String),
    OriginalMissing { id: UfId, path: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UfFailure {
    SetFailed {
        id: UfId,
        code: u32,
    },
    NotCreated {
        id: UfId,
        code: u32,
    },
    Unverified {
        id: UfId,
        code: u32,
    },
    Mismatch {
        id: UfId,
        wanted: String,
        read: String,
    },
    StoreNotSaved(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UfIssue {
    Problem(UfProblem),
    Failure(UfFailure),
}

/// The problem for an account check that is not `Same`.
pub fn account_problem(check: &AccountCheck) -> Option<UfProblem> {
    match check {
        AccountCheck::Same => None,
        AccountCheck::Different { process, session } => Some(UfProblem::WrongAccount {
            process: process.clone(),
            session: session.clone(),
        }),
        AccountCheck::Unknown(why) => Some(UfProblem::AccountUnknown(why.clone())),
    }
}

/// HRESULTs (high bit set) in hex, Win32 codes in decimal.
pub fn code_text(code: u32) -> String {
    if code & 0x8000_0000 != 0 {
        format!("0x{code:08X}")
    } else {
        code.to_string()
    }
}

pub fn english_rule(rule: UfRule) -> String {
    match rule {
        UfRule::Empty => "Choose a folder".into(),
        UfRule::NotAbsolute => "Use a full path that starts with a drive letter".into(),
        UfRule::NetworkPath => "Network paths are not supported".into(),
        UfRule::RelativeComponent => "The path must not contain . or .. parts".into(),
        UfRule::TrailingSpaceOrDot => "A folder name must not end with a space or a dot".into(),
        UfRule::TooLong => {
            format!("The path is too long ({MAX_PATH_UNITS} characters at most)")
        }
        UfRule::Missing => "The folder does not exist".into(),
        UfRule::NotADirectory => "The path is not a folder".into(),
        UfRule::NotFixedDrive => "The folder must be on a fixed local drive".into(),
        UfRule::DriveRoot => "A whole drive cannot be used".into(),
        UfRule::SameAsOther { other } => format!("Same folder as {}", other.english_title()),
        UfRule::InsideOther { other } => {
            format!("Inside the {} folder", other.english_title())
        }
        UfRule::ContainsOther { other } => {
            format!("Contains the {} folder", other.english_title())
        }
        UfRule::ProfileRoot => "The profile folder itself cannot be used".into(),
        UfRule::SystemLocation => "Windows and program folders cannot be used".into(),
        UfRule::InsideOneDrive => "OneDrive manages folders inside it".into(),
        UfRule::Unreadable(code) => {
            format!(
                "Windows could not check the folder (error {})",
                code_text(code)
            )
        }
    }
}

pub fn english_issue(issue: &UfIssue) -> String {
    match issue {
        UfIssue::Problem(p) => match p {
            UfProblem::Invalid { id, rule } => {
                format!("{}: {}", id.english_title(), english_rule(*rule))
            }
            UfProblem::UnknownSetting(key) => {
                format!("{key} is a folder this version of WinTune does not know")
            }
            UfProblem::Unreadable { what, code } => {
                let what = match what {
                    UfRead::Folder(id) => format!("the {} folder", id.english_title()),
                    UfRead::Default(id) => {
                        format!("the default of the {} folder", id.english_title())
                    }
                    UfRead::Places => "the system places".to_string(),
                };
                format!("Windows could not read {what} (error {})", code_text(*code))
            }
            UfProblem::WrongAccount { process, session } => {
                format!("WinTune runs as {process}, but {session} is signed in")
            }
            UfProblem::AccountUnknown(why) => format!(
                "WinTune cannot tell which account is signed in ({why}), \
                 so it does not change user folders"
            ),
            UfProblem::PolicyUnknown(code) => format!(
                "WinTune could not read the policy on folder locations (error {}), \
                 so it changes nothing",
                code_text(*code)
            ),
            UfProblem::PolicyBlocked => {
                "A policy prevents users from changing their folder locations".into()
            }
            UfProblem::ManagedByOneDrive { id, by_policy } => {
                if *by_policy {
                    format!(
                        "{}: OneDrive manages this folder by policy",
                        id.english_title()
                    )
                } else {
                    format!("{}: OneDrive manages this folder", id.english_title())
                }
            }
            UfProblem::ManagedNetwork { id } => format!(
                "{}: This folder is redirected to a network location",
                id.english_title()
            ),
            UfProblem::NotSaved(why) => format!(
                "Nothing applied: the originals or the .reg backup could not be saved ({why})"
            ),
            UfProblem::NoOriginal(key) => format!("{key}: no original location is saved"),
            UfProblem::OriginalMissing { id, path } => format!(
                "{}: The original folder no longer exists: {path}. Choose Windows default instead.",
                id.english_title()
            ),
        },
        UfIssue::Failure(f) => match f {
            UfFailure::SetFailed { id, code } => format!(
                "{}: Windows refused the change (error {})",
                id.english_title(),
                code_text(*code)
            ),
            UfFailure::NotCreated { id, code } => format!(
                "{}: Windows could not create the default folder (error {})",
                id.english_title(),
                code_text(*code)
            ),
            UfFailure::Unverified { id, code } => format!(
                "{}: WinTune could not read the location back (error {})",
                id.english_title(),
                code_text(*code)
            ),
            UfFailure::Mismatch { id, wanted, read } => format!(
                "{}: Windows kept {read} instead of {wanted}",
                id.english_title()
            ),
            UfFailure::StoreNotSaved(why) => {
                format!("The change was made, but the saved originals could not be updated: {why}")
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_text_prints_hresults_in_hex() {
        assert_eq!(code_text(0x8007_0005), "0x80070005");
        assert_eq!(code_text(13), "13");
        assert_eq!(code_text(5), "5");
    }

    #[test]
    fn english_texts_name_the_folder() {
        let inside = UfIssue::Problem(UfProblem::Invalid {
            id: UfId::Music,
            rule: UfRule::InsideOther {
                other: UfId::Documents,
            },
        });
        assert_eq!(english_issue(&inside), "Music: Inside the Documents folder");
        let failed = english_issue(&UfIssue::Failure(UfFailure::SetFailed {
            id: UfId::Downloads,
            code: 0x8007_0005,
        }));
        assert!(
            failed.contains("Downloads") && failed.contains("0x80070005"),
            "{failed}"
        );
        let missing = english_issue(&UfIssue::Problem(UfProblem::OriginalMissing {
            id: UfId::Pictures,
            path: r"D:\Pics".into(),
        }));
        assert_eq!(
            missing,
            r"Pictures: The original folder no longer exists: D:\Pics. Choose Windows default instead."
        );
        let kept = english_issue(&UfIssue::Failure(UfFailure::Mismatch {
            id: UfId::Videos,
            wanted: r"D:\V".into(),
            read: r"C:\V".into(),
        }));
        assert_eq!(kept, r"Videos: Windows kept C:\V instead of D:\V");
        assert_eq!(
            english_rule(UfRule::SameAsOther {
                other: UfId::Desktop
            }),
            "Same folder as Desktop"
        );
        assert_eq!(
            english_rule(UfRule::ContainsOther {
                other: UfId::Desktop
            }),
            "Contains the Desktop folder"
        );
        assert_eq!(account_problem(&AccountCheck::Same), None);
        assert!(matches!(
            account_problem(&AccountCheck::Different {
                process: "a".into(),
                session: "b".into()
            }),
            Some(UfProblem::WrongAccount { .. })
        ));
        assert!(matches!(
            account_problem(&AccountCheck::Unknown("x".into())),
            Some(UfProblem::AccountUnknown(_))
        ));
    }
}

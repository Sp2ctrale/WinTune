//! Accessibility keys: the Sticky Keys, Filter Keys, Toggle Keys and Mouse
//! Keys options, plus keyboard cues and the notification time, that Windows
//! keeps for the signed-in user.
//!
//! Hard rule: WinTune never writes `HKCU\Control Panel\Accessibility`; only
//! `SystemParametersInfoW` changes these settings (the registry is read for
//! the `.reg` backup only).

mod blocks;
mod catalog;
mod validate;

pub use blocks::*;
pub use catalog::*;
pub use validate::*;

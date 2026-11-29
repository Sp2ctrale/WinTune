//! Region formats: the 22 per-user number, date, time and currency formats
//! Windows keeps for the signed-in user (short date, decimal symbol, ...).
//!
//! Hard rule: WinTune never writes `HKCU\Control Panel\International`. The
//! values live there, but only `SetLocaleInfoW` changes these values (and
//! tells running programs); the registry is read for the `.reg` backup only.

mod backend;
mod catalog;
mod engine;
mod samples;
mod store;
mod validate;

pub use backend::*;
pub use catalog::*;
pub use engine::*;
pub use samples::*;
pub use store::*;
pub use validate::*;

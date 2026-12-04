//! Accessibility keys: the Sticky Keys, Filter Keys, Toggle Keys and Mouse
//! Keys options, plus keyboard cues and the notification time, that Windows
//! keeps for the signed-in user.
//!
//! Hard rule: WinTune never writes `HKCU\Control Panel\Accessibility`; only
//! `SystemParametersInfoW` changes these settings (the registry is read for
//! the `.reg` backup only).

mod backend;
mod blocks;
mod catalog;
mod engine;
mod store;
mod validate;

pub use backend::{AccessKeysApi, ApiError, SpiAccessKeys};
#[cfg(test)]
pub(crate) use backend::{AkCall, FakeAccessKeys};
pub use blocks::*;
pub use catalog::*;
pub use engine::*;
pub use store::*;
pub use validate::*;

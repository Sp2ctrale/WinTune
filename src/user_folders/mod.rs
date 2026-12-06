//! User folders: where Windows keeps Desktop, Documents, Downloads, Music,
//! Pictures and Videos for the signed-in user.
//!
//! Hard rule: WinTune never writes `User Shell Folders` or `Shell Folders`;
//! only `SHSetKnownFolderPath` changes these locations, and files are never
//! moved.

mod backend;
mod catalog;
mod engine;
mod facts;
#[cfg(test)]
mod fake;
mod issues;
mod paths;
mod policy;
mod restore;
mod store;
mod validate;

pub use backend::*;
pub use catalog::*;
pub use engine::*;
pub use facts::*;
pub use issues::*;
pub use paths::*;
pub use policy::*;
pub use restore::*;
pub use store::*;
pub use validate::*;

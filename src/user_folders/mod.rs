//! User folders: where Windows keeps Desktop, Documents, Downloads, Music,
//! Pictures and Videos for the signed-in user.
//!
//! Hard rule: WinTune never writes `User Shell Folders` or `Shell Folders`;
//! only `SHSetKnownFolderPath` changes these locations, and files are never
//! moved.

mod catalog;
mod facts;
mod issues;
mod paths;
mod validate;

pub use catalog::*;
pub use facts::*;
pub use issues::*;
pub use paths::*;
pub use validate::*;

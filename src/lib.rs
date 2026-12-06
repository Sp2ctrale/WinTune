//! WinTune core library: everything that touches the registry or the file
//! system lives here so it can be unit-tested without the GUI.

pub mod accessibility_keys;
pub mod associations;
pub mod backups;
pub mod clock;
pub mod context_menu;
pub mod detector;
pub mod environment;
pub mod gallery;
pub mod history;
pub mod i18n;
pub mod models;
pub mod mouse_keyboard;
pub mod persist;
pub mod region_formats;
pub mod regsnap;
pub mod startup;
pub mod sysparams;
pub mod tasks;
pub mod tweaks;
pub mod ui;
pub mod user_folders;
pub mod visual_effects;

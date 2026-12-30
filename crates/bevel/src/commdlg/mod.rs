//! The common dialogs every 2002 app shows: Find, Replace, Open, Save As and Browse for
//! Folder.
//!
//! The Find and Replace dialogs are modeless, like Win32's `FindText`/`ReplaceText`: they
//! stay open and send a typed action with the current field values. The Open/Save and folder
//! picker dialogs are modal forms over the owner and send a typed [`FileDialogResult`] or
//! [`FolderDialogResult`]. Their documents live behind a [`FileSystem`], so the tests and
//! browser examples use [`MemoryFileSystem`] while native apps can use [`StdFileSystem`].
//!
//! Set-up follows bevel's messages-from-user-actions rule: widget handlers send the app
//! messages, the app forwards them to the dialog, and the dialog reads its own controls.
//! Programmatic setters (`set_text`, `set_items`, `select`, …) never send messages.

mod file;
mod find;
mod folder;
pub mod fs;
mod icons;
#[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
pub(crate) mod native;
mod search;

pub use file::{
    FileDialog, FileDialogAction, FileDialogMode, FileDialogOptions, FileDialogResult, FileFilter,
    FileView, PlacesBar,
};
pub use find::{FindAction, FindDialog, FindDialogOptions};
pub use folder::{FolderDialog, FolderDialogAction, FolderDialogOptions, FolderDialogResult};
#[cfg(not(target_arch = "wasm32"))]
pub use fs::StdFileSystem;
pub use fs::{FileEntry, FileSystem, MemoryFileSystem, Place};
pub use search::{FindDirection, FindMatch, FindRequest, find_next, replace_all};

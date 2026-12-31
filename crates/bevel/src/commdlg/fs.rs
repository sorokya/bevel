//! The file system behind the Open and Save As dialogs.
//!
//! The dialogs never touch `std::fs` themselves. Apps pass a [`FileSystem`]: a small,
//! object-safe view of folders and files. Native apps can use [`StdFileSystem`]; the web, the
//! tests and the examples use [`MemoryFileSystem`]. Paths are opaque strings the provider
//! defines; the dialogs only join, split and display them through the trait, so a provider on
//! Windows may use backslashes while the in-memory one uses slashes.

use crate::{Error, ErrorKind};

/// One entry in a folder, as the dialog lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    /// The entry's name, without its folder.
    pub name: String,
    /// Whether the entry is a folder.
    pub is_dir: bool,
    /// Bytes; ignored for folders.
    pub size: u64,
    /// A display date, e.g. `12/13/2026 9:41 AM`.
    pub modified: String,
    /// Whether the entry is read-only.
    pub read_only: bool,
    /// Whether the entry is hidden.
    pub hidden: bool,
}

impl FileEntry {
    /// A folder entry.
    pub fn folder(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            is_dir: true,
            size: 0,
            modified: String::new(),
            read_only: false,
            hidden: false,
        }
    }

    /// A file entry.
    pub fn file(name: impl Into<String>, size: u64) -> Self {
        Self {
            name: name.into(),
            is_dir: false,
            size,
            modified: String::new(),
            read_only: false,
            hidden: false,
        }
    }

    /// Sets the display date the Details view shows.
    pub fn modified(mut self, text: impl Into<String>) -> Self {
        self.modified = text.into();
        self
    }

    /// Marks the entry read-only.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Marks the entry hidden.
    pub fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }

    /// What the Details view's Type column says (the default English text).
    pub fn type_name(&self) -> String {
        self.type_name_with(&crate::Strings::default())
    }

    /// What the Details view's Type column says, using `strings`' file-dialog text.
    pub fn type_name_with(&self, strings: &crate::Strings) -> String {
        let text = &strings.file_dialog;
        if self.is_dir {
            return text.type_folder.as_ref().to_owned();
        }
        let extension = self
            .name
            .rsplit_once('.')
            .map(|(_, extension)| extension.to_ascii_lowercase())
            .unwrap_or_default();
        match extension.as_str() {
            "txt" | "log" | "ini" | "cfg" => text.type_text_document.as_ref(),
            "bmp" | "png" | "jpg" | "gif" => text.type_bitmap_image.as_ref(),
            "exe" | "com" => text.type_application.as_ref(),
            "dll" => text.type_application_extension.as_ref(),
            "hlp" => text.type_help_file.as_ref(),
            "csv" => text.type_csv_file.as_ref(),
            "zip" => text.type_zip_folder.as_ref(),
            _ => text.type_file.as_ref(),
        }
        .to_owned()
    }
}

/// A places-bar shortcut: an original bevel label and a provider path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The original label the places bar shows.
    pub label: String,
    /// The provider path the shortcut goes to.
    pub path: String,
}

impl Place {
    /// A shortcut named `label` that goes to `path`.
    pub fn new(label: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            path: path.into(),
        }
    }
}

/// What the Open and Save As dialogs ask of the app's storage.
///
/// Implement this for `std::fs` (see [`StdFileSystem`]) or for an app's own virtual file
/// system. All methods are synchronous; the web build cannot block, so a browser app supplies
/// an in-memory or prefetched provider rather than calling a network API here.
pub trait FileSystem {
    /// The places bar's shortcuts, in display order.
    fn places(&self) -> Vec<Place>;

    /// The folder's entries, unsorted (the dialog sorts them).
    fn list(&self, dir: &str) -> Result<Vec<FileEntry>, Error>;

    /// Whether `path` exists.
    fn exists(&self, path: &str) -> bool;
    /// Whether `path` is a folder.
    fn is_dir(&self, path: &str) -> bool;

    /// Creates `name` inside `parent` and returns the new path.
    fn create_dir(&mut self, parent: &str, name: &str) -> Result<String, Error>;

    /// Reads a file as text.
    fn read(&self, path: &str) -> Result<String, Error>;
    /// Writes a file's text, creating it if needed.
    fn write(&mut self, path: &str, contents: &str) -> Result<(), Error>;

    /// `dir` + `name`, with this provider's separator.
    fn join(&self, dir: &str, name: &str) -> String {
        let separator = self.separator();
        if dir.ends_with(separator) {
            format!("{dir}{name}")
        } else {
            format!("{dir}{separator}{name}")
        }
    }

    /// The folder above `path`, or `None` at the top.
    fn parent(&self, path: &str) -> Option<String> {
        let separator = self.separator();
        let path = path.trim_end_matches(separator);
        let (parent, _) = path.rsplit_once(separator)?;
        if parent.is_empty() {
            Some(separator.to_owned())
        } else {
            Some(parent.to_owned())
        }
    }

    /// A path's last part, for the Look in box.
    fn display_name(&self, path: &str) -> String {
        let separator = self.separator();
        let trimmed = path.trim_end_matches(separator);
        if trimmed.is_empty() {
            return separator.to_owned();
        }
        trimmed
            .rsplit_once(separator)
            .map(|(_, name)| name)
            .unwrap_or(trimmed)
            .to_owned()
    }

    /// Whether `path` already names a whole location rather than a child of the current folder.
    fn is_absolute(&self, path: &str) -> bool {
        path.starts_with('/') || path.starts_with('\\') || path.get(1..2) == Some(":")
    }

    /// The provider's path separator.
    fn separator(&self) -> &'static str {
        "/"
    }
}

/// A small file system in memory: the demo, test and web provider.
#[derive(Debug, Clone, Default)]
pub struct MemoryFileSystem {
    dirs: std::collections::BTreeMap<String, Vec<FileEntry>>,
    files: std::collections::BTreeMap<String, String>,
    places: Vec<Place>,
    separator: &'static str,
}

impl MemoryFileSystem {
    /// An empty file system rooted at `/`.
    pub fn new() -> Self {
        let mut fs = Self::default();
        fs.dirs.insert("/".to_owned(), Vec::new());
        fs.separator = "/";
        fs
    }

    /// A plausible small tree for the examples, tests and the browser.
    ///
    /// The labels are deliberately generic ("Recent", "Desktop", "Documents", "Computer",
    /// "Network") and every file is made up.
    pub fn demo() -> Self {
        let mut fs = Self::new();
        fs.places = vec![
            Place::new("Recent", "/Recent"),
            Place::new("Desktop", "/Desktop"),
            Place::new("Documents", "/Documents"),
            Place::new("Computer", "/"),
            Place::new("Network", "/Network"),
        ];
        for dir in ["/Recent", "/Desktop", "/Network", "/Documents"] {
            fs.add_dir(dir);
        }
        for (dir, name, size, modified) in [
            ("/Recent", "readme.txt", 3_310, "12/13/2026 8:15 AM"),
            ("/Recent", "schedule.txt", 1_204, "12/12/2026 4:02 PM"),
            ("/Recent", "diagram.bmp", 307_256, "12/11/2026 9:31 AM"),
            ("/Desktop", "notes.txt", 2_154, "12/13/2026 7:20 AM"),
            ("/Desktop", "todo.txt", 311, "12/10/2026 6:45 PM"),
            ("/Desktop", "sketch.bmp", 921_654, "12/09/2026 11:08 AM"),
            ("/Documents", "letter.txt", 2_154, "12/13/2026 9:12 AM"),
            ("/Documents", "budget.csv", 12_877, "12/08/2026 3:44 PM"),
            ("/Documents", "thesis.txt", 88_901, "12/07/2026 5:19 PM"),
            ("/Documents", "holiday.bmp", 921_654, "12/05/2026 1:02 PM"),
            ("/Network", "readme.txt", 1_024, "12/01/2026 10:00 AM"),
        ] {
            fs.add_file(dir, name, size, modified, "");
        }
        for folder in ["Projects", "Letters", "Archive"] {
            let path = format!("/Documents/{folder}");
            fs.add_dir(&path);
            fs.add_file(&path, "notes.txt", 1_500, "12/06/2026 2:30 PM", "");
        }
        fs.add_file(
            "/Documents/Projects",
            "plan.txt",
            4_096,
            "12/13/2026 10:04 AM",
            "Project plan\r\n\r\n1. Common dialogs\r\n2. Tests\r\n3. Documentation\r\n",
        );
        fs.add_file(
            "/Documents/Letters",
            "welcome.txt",
            620,
            "12/04/2026 12:12 PM",
            "Welcome to bevel.\r\n",
        );
        let setup = FileEntry::file("setup.exe", 284_672).modified("11/30/2026 9:00 AM");
        let program = FileEntry::file("editor.exe", 196_608).modified("11/30/2026 9:00 AM");
        fs.dirs.get_mut("/").expect("root").extend([setup, program]);
        fs
    }

    /// Adds an empty folder and its parents.
    pub fn add_dir(&mut self, path: &str) -> &mut Self {
        let mut current = String::new();
        for part in path.trim_matches('/').split('/') {
            if part.is_empty() {
                continue;
            }
            let parent = if current.is_empty() {
                "/".to_owned()
            } else {
                current.clone()
            };
            current = if parent == "/" {
                format!("/{part}")
            } else {
                format!("{parent}/{part}")
            };
            self.dirs.entry(parent.clone()).or_default();
            if !self.dirs.contains_key(&current) {
                self.dirs.insert(current.clone(), Vec::new());
                let entries = self.dirs.get_mut(&parent).expect("parent");
                if !entries.iter().any(|entry| entry.name == part) {
                    entries.push(FileEntry::folder(part));
                }
            }
        }
        self
    }

    /// Adds a file with optional contents.
    pub fn add_file(
        &mut self,
        dir: &str,
        name: &str,
        size: u64,
        modified: &str,
        contents: &str,
    ) -> &mut Self {
        self.add_dir(dir);
        self.files.insert(self.join(dir, name), contents.to_owned());
        let entries = self.dirs.get_mut(dir).expect("folder");
        if let Some(entry) = entries.iter_mut().find(|entry| entry.name == name) {
            *entry = FileEntry::file(name, size).modified(modified);
        } else {
            entries.push(FileEntry::file(name, size).modified(modified));
        }
        self
    }

    /// Uses `separator` between path segments (useful to mimic Windows backslashes).
    pub fn set_separator(&mut self, separator: &'static str) {
        self.separator = separator;
    }
}

impl FileSystem for MemoryFileSystem {
    fn places(&self) -> Vec<Place> {
        self.places.clone()
    }

    fn list(&self, dir: &str) -> Result<Vec<FileEntry>, Error> {
        self.dirs
            .get(dir)
            .cloned()
            .ok_or_else(|| Error::new(ErrorKind::Io, format!("Cannot find {dir}")))
    }

    fn exists(&self, path: &str) -> bool {
        self.dirs.contains_key(path) || self.files.contains_key(path)
    }

    fn is_dir(&self, path: &str) -> bool {
        self.dirs.contains_key(path)
    }

    fn create_dir(&mut self, parent: &str, name: &str) -> Result<String, Error> {
        if !self.dirs.contains_key(parent) {
            return Err(Error::new(ErrorKind::Io, format!("Cannot find {parent}")));
        }
        if name.trim().is_empty() {
            return Err(Error::new(ErrorKind::Io, "The folder name is empty"));
        }
        let path = self.join(parent, name);
        if self.exists(&path) {
            return Err(Error::new(ErrorKind::Io, format!("{name} already exists")));
        }
        self.dirs.insert(path.clone(), Vec::new());
        self.dirs
            .get_mut(parent)
            .expect("parent")
            .push(FileEntry::folder(name));
        Ok(path)
    }

    fn read(&self, path: &str) -> Result<String, Error> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| Error::new(ErrorKind::Io, format!("Cannot find {path}")))
    }

    fn write(&mut self, path: &str, contents: &str) -> Result<(), Error> {
        if self.dirs.contains_key(path) {
            return Err(Error::new(ErrorKind::Io, format!("{path} is a folder")));
        }
        self.files.insert(path.to_owned(), contents.to_owned());
        if let Some((parent, name)) = path.rsplit_once('/') {
            let parent = if parent.is_empty() { "/" } else { parent };
            self.dirs.entry(parent.to_owned()).or_default();
            let entries = self.dirs.get_mut(parent).expect("folder");
            if !entries.iter().any(|entry| entry.name == name) {
                entries.push(FileEntry::file(name, contents.len() as u64));
            }
        }
        Ok(())
    }

    fn separator(&self) -> &'static str {
        self.separator
    }
}

/// The real file system, for native apps.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone)]
pub struct StdFileSystem {
    root: std::path::PathBuf,
    places: Vec<Place>,
}

#[cfg(not(target_arch = "wasm32"))]
impl StdFileSystem {
    /// The user's home folder as the starting place, with the usual desktop and documents
    /// shortcuts when they exist.
    pub fn new() -> Self {
        let root = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let mut places = Vec::new();
        for (label, name) in [
            ("Documents", "Documents"),
            ("Desktop", "Desktop"),
            ("Recent", "Recent"),
            ("Computer", ""),
            ("Network", ""),
        ] {
            let path = if name.is_empty() {
                root.clone()
            } else {
                root.join(name)
            };
            if path.exists() {
                places.push(Place::new(label, path.to_string_lossy().into_owned()));
            }
        }
        places.push(Place::new("Computer", root.to_string_lossy().into_owned()));
        Self { root, places }
    }

    /// The folder the places are relative to (the user's home directory).
    pub fn root(&self) -> &std::path::Path {
        &self.root
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for StdFileSystem {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl FileSystem for StdFileSystem {
    fn places(&self) -> Vec<Place> {
        self.places.clone()
    }

    fn list(&self, dir: &str) -> Result<Vec<FileEntry>, Error> {
        let read = std::fs::read_dir(dir).map_err(|error| {
            Error::with_source(ErrorKind::Io, "couldn't read the folder", error)
        })?;
        let mut entries = Vec::new();
        for entry in read.flatten() {
            let metadata = entry.metadata().ok();
            let is_dir = metadata.as_ref().is_some_and(|m| m.is_dir());
            let size = metadata.as_ref().map(|m| m.len()).unwrap_or(0);
            let hidden = entry.file_name().to_string_lossy().starts_with('.');
            let read_only = metadata
                .as_ref()
                .is_some_and(|m| m.permissions().readonly());
            let modified = metadata
                .and_then(|m| m.modified().ok())
                .map(format_time)
                .unwrap_or_default();
            entries.push(FileEntry {
                name: entry.file_name().to_string_lossy().into_owned(),
                is_dir,
                size,
                modified,
                read_only,
                hidden,
            });
        }
        Ok(entries)
    }

    fn exists(&self, path: &str) -> bool {
        std::path::Path::new(path).exists()
    }

    fn is_dir(&self, path: &str) -> bool {
        std::path::Path::new(path).is_dir()
    }

    fn create_dir(&mut self, parent: &str, name: &str) -> Result<String, Error> {
        let path = std::path::Path::new(parent).join(name);
        std::fs::create_dir(&path).map_err(|error| {
            Error::with_source(ErrorKind::Io, "couldn't create the folder", error)
        })?;
        Ok(path.to_string_lossy().into_owned())
    }

    fn read(&self, path: &str) -> Result<String, Error> {
        std::fs::read_to_string(path)
            .map_err(|error| Error::with_source(ErrorKind::Io, "couldn't read the file", error))
    }

    fn write(&mut self, path: &str, contents: &str) -> Result<(), Error> {
        std::fs::write(path, contents)
            .map_err(|error| Error::with_source(ErrorKind::Io, "couldn't write the file", error))
    }

    fn join(&self, dir: &str, name: &str) -> String {
        std::path::Path::new(dir)
            .join(name)
            .to_string_lossy()
            .into_owned()
    }

    fn parent(&self, path: &str) -> Option<String> {
        std::path::Path::new(path)
            .parent()
            .map(|parent| parent.to_string_lossy().into_owned())
    }

    fn display_name(&self, path: &str) -> String {
        std::path::Path::new(path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_owned())
    }

    fn is_absolute(&self, path: &str) -> bool {
        std::path::Path::new(path).is_absolute()
    }

    fn separator(&self) -> &'static str {
        if cfg!(windows) { "\\" } else { "/" }
    }
}

/// `M/D/YYYY h:mm AM` from a modification time, without a date crate.
#[cfg(not(target_arch = "wasm32"))]
fn format_time(time: std::time::SystemTime) -> String {
    let seconds = time
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0) as i64;
    let days = seconds.div_euclid(86_400);
    let day_seconds = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour24 = day_seconds / 3_600;
    let minute = day_seconds % 3_600 / 60;
    let hour = match hour24 % 12 {
        0 => 12,
        other => other,
    };
    let meridiem = if hour24 < 12 {
        crate::strings::AM
    } else {
        crate::strings::PM
    };
    format!("{month}/{day}/{year} {hour}:{minute:02} {meridiem}")
}

/// Howard Hinnant's civil-from-days algorithm.
#[cfg(not(target_arch = "wasm32"))]
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

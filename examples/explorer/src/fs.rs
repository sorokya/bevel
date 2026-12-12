//! A small file system in memory, the same on every platform and in the browser.

/// An entry's index in the [`Fs`].
pub type Id = usize;

/// What an entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Computer,
    Drive,
    Folder,
    File,
    /// A folder of `n` generated log files, listed as virtual rows.
    Generated(usize),
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub kind: Kind,
    pub size: u64,
    /// Minutes since 1 Jan 1999.
    pub modified: u32,
    pub read_only: bool,
    pub hidden: bool,
    pub parent: Option<Id>,
    pub children: Vec<Id>,
    pub deleted: bool,
}

impl Entry {
    pub fn is_container(&self) -> bool {
        !matches!(self.kind, Kind::File)
    }
}

#[derive(Debug, Clone)]
pub struct Fs {
    entries: Vec<Entry>,
}

impl Fs {
    pub const ROOT: Id = 0;

    /// The demo file system.
    pub fn demo() -> Self {
        let mut fs = Self {
            entries: Vec::new(),
        };
        let root = fs.add(None, "My Computer", Kind::Computer, 0);
        fs.add(Some(root), "3\u{bd} Floppy (A:)", Kind::Drive, 0);
        let c = fs.add(Some(root), "Local Disk (C:)", Kind::Drive, 0);
        let d = fs.add(Some(root), "Data (D:)", Kind::Drive, 0);

        let programs = fs.folder(c, "Program Files");
        for (name, files) in [
            (
                "Sketchpad",
                &[
                    ("sketch.exe", 284_672),
                    ("brushes.dat", 18_204),
                    ("readme.txt", 3_310),
                ][..],
            ),
            ("Tally", &[("tally.exe", 96_256), ("tally.hlp", 41_812)]),
            (
                "Pinball Deluxe",
                &[
                    ("pinball.exe", 351_744),
                    ("table.bmp", 307_256),
                    ("sounds.dat", 1_220_608),
                ],
            ),
        ] {
            let folder = fs.folder(programs, name);
            for (file, size) in files {
                fs.file(folder, file, *size);
            }
        }
        let docs = fs.folder(c, "My Documents");
        for (name, size) in [
            ("budget 1999.csv", 12_877),
            ("letter to grandma.txt", 2_154),
            ("holiday.bmp", 921_654),
            ("shopping list.txt", 311),
            ("thesis draft.txt", 88_901),
        ] {
            fs.file(docs, name, size);
        }
        let recipes = fs.folder(docs, "Recipes");
        for (name, size) in [
            ("pancakes.txt", 1_024),
            ("lasagne.txt", 2_870),
            ("soup.txt", 760),
        ] {
            fs.file(recipes, name, size);
        }
        let system = fs.folder(c, "System");
        for (name, size) in [
            ("config.ini", 4_210),
            ("drivers.cab", 2_437_120),
            ("fonts.dat", 640_512),
        ] {
            fs.file(system, name, size);
        }
        let swap = fs.file(c, "pagefile.sys", 67_108_864);
        fs.entries[swap].hidden = true;
        fs.entries[swap].read_only = true;
        fs.file(c, "autoexec.bat", 418);

        let projects = fs.folder(d, "Projects");
        for name in ["Website", "Game", "Newsletter"] {
            let folder = fs.folder(projects, name);
            fs.file(folder, "notes.txt", 1_500 + name.len() as u64 * 117);
        }
        let logs = fs.add(Some(d), "Logs", Kind::Generated(100_000), 0);
        fs.entries[logs].modified = 512_000;
        fs
    }

    fn add(&mut self, parent: Option<Id>, name: &str, kind: Kind, size: u64) -> Id {
        let id = self.entries.len();
        // Deterministic dates spread over 1999 and 2000.
        let modified = (id as u32 * 7_919 + 104_729) % 1_050_000;
        self.entries.push(Entry {
            name: name.into(),
            kind,
            size,
            modified,
            read_only: false,
            hidden: false,
            parent,
            children: Vec::new(),
            deleted: false,
        });
        if let Some(parent) = parent {
            self.entries[parent].children.push(id);
        }
        id
    }

    fn folder(&mut self, parent: Id, name: &str) -> Id {
        self.add(Some(parent), name, Kind::Folder, 0)
    }

    fn file(&mut self, parent: Id, name: &str, size: u64) -> Id {
        self.add(Some(parent), name, Kind::File, size)
    }

    pub fn get(&self, id: Id) -> &Entry {
        &self.entries[id]
    }

    pub fn get_mut(&mut self, id: Id) -> &mut Entry {
        &mut self.entries[id]
    }

    /// The live children: folders first, then files, each by name.
    pub fn children(&self, id: Id, hidden: bool) -> Vec<Id> {
        let mut out: Vec<Id> = self.entries[id]
            .children
            .iter()
            .copied()
            .filter(|c| !self.entries[*c].deleted && (hidden || !self.entries[*c].hidden))
            .collect();
        out.sort_by_key(|c| {
            let e = &self.entries[*c];
            (!e.is_container(), e.name.to_lowercase())
        });
        out
    }

    /// The drive whose name ends with `(letter:)`.
    pub fn drive(&self, letter: char) -> Option<Id> {
        let tag = format!("({letter}:)");
        self.children(Self::ROOT, true)
            .into_iter()
            .find(|id| self.entries[*id].name.ends_with(&tag))
    }

    /// The entry's folders and drives, for the tree.
    pub fn subfolders(&self, id: Id, hidden: bool) -> Vec<Id> {
        self.children(id, hidden)
            .into_iter()
            .filter(|c| self.entries[*c].is_container())
            .collect()
    }

    /// `C:\My Documents\Recipes`, or the name for the computer and drives.
    pub fn path(&self, id: Id) -> String {
        let e = &self.entries[id];
        match e.kind {
            Kind::Computer => e.name.clone(),
            Kind::Drive => drive_letter(&e.name).map_or(e.name.clone(), |l| format!("{l}:\\")),
            _ => {
                let parent = e.parent.map(|p| self.path(p)).unwrap_or_default();
                if parent.ends_with('\\') {
                    format!("{parent}{}", e.name)
                } else {
                    format!("{parent}\\{}", e.name)
                }
            }
        }
    }

    /// Removes an entry (and what is in it).
    pub fn delete(&mut self, id: Id) {
        self.entries[id].deleted = true;
    }

    /// A new, empty folder named "New Folder", "New Folder (2)", ...
    pub fn new_folder(&mut self, parent: Id) -> Id {
        let taken = |fs: &Self, name: &str| {
            fs.children(parent, true)
                .iter()
                .any(|c| fs.entries[*c].name.eq_ignore_ascii_case(name))
        };
        let mut name = "New Folder".to_string();
        let mut n = 2;
        while taken(self, &name) {
            name = format!("New Folder ({n})");
            n += 1;
        }
        self.folder(parent, &name)
    }

    /// Copies `id` (with what is in it) into `parent`; a name already there gets
    /// "Copy of " in front.
    pub fn copy(&mut self, id: Id, parent: Id) -> Id {
        let mut entry = self.entries[id].clone();
        let exists = self
            .children(parent, true)
            .iter()
            .any(|c| self.entries[*c].name.eq_ignore_ascii_case(&entry.name));
        if exists {
            entry.name = format!("Copy of {}", entry.name);
        }
        let new = self.add(Some(parent), &entry.name, entry.kind, entry.size);
        self.entries[new].read_only = entry.read_only;
        self.entries[new].hidden = entry.hidden;
        for child in entry.children {
            if !self.entries[child].deleted {
                self.copy(child, new);
            }
        }
        new
    }

    /// Moves `id` into `parent`, unless that is inside it.
    pub fn move_to(&mut self, id: Id, parent: Id) -> bool {
        let mut p = Some(parent);
        while let Some(at) = p {
            if at == id {
                return false;
            }
            p = self.entries[at].parent;
        }
        if let Some(old) = self.entries[id].parent {
            self.entries[old].children.retain(|c| *c != id);
        }
        self.entries[id].parent = Some(parent);
        self.entries[parent].children.push(id);
        true
    }

    /// The total size of an entry's files.
    pub fn total_size(&self, id: Id) -> u64 {
        let e = &self.entries[id];
        match e.kind {
            Kind::File => e.size,
            Kind::Generated(n) => n as u64 * 2_048,
            _ => e
                .children
                .iter()
                .filter(|c| !self.entries[**c].deleted)
                .map(|c| self.total_size(*c))
                .sum(),
        }
    }
}

fn drive_letter(name: &str) -> Option<char> {
    let open = name.find('(')?;
    name[open + 1..].chars().next()
}

/// The type column's text.
pub fn type_name(entry: &Entry) -> String {
    match entry.kind {
        Kind::Computer => "System Folder".into(),
        Kind::Drive if entry.name.contains("Floppy") => "3\u{bd} Inch Floppy Disk".into(),
        Kind::Drive => "Local Disk".into(),
        Kind::Folder | Kind::Generated(_) => "File Folder".into(),
        Kind::File => match entry
            .name
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_lowercase())
        {
            Some(ext) => match ext.as_str() {
                "txt" => "Text Document".into(),
                "exe" => "Application".into(),
                "bmp" => "Bitmap Image".into(),
                "csv" => "Comma Separated Values".into(),
                "ini" => "Configuration Settings".into(),
                "bat" => "MS-DOS Batch File".into(),
                "hlp" => "Help File".into(),
                "sys" => "System File".into(),
                _ => format!("{} File", ext.to_uppercase()),
            },
            None => "File".into(),
        },
    }
}

/// Sizes as Explorer shows them: whole kilobytes, rounded up, with thousands separators.
pub fn size_text(bytes: u64) -> String {
    let kb = bytes.div_ceil(1024).max(u64::from(bytes > 0));
    format!("{}KB", thousands(kb))
}

/// Sizes in the status bar: bytes, KB or MB with two decimals.
pub fn status_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} bytes")
    } else if bytes < 1024 * 1024 {
        format!("{:.2}KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2}MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `12/31/99 11:59 PM`, as Windows 98 showed dates.
pub fn date_text(minutes: u32) -> String {
    const DAYS: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let (mut day, minute) = (minutes / 1_440, minutes % 1_440);
    let mut year: u32 = 1999;
    loop {
        let leap = year.is_multiple_of(4);
        let len = if leap { 366 } else { 365 };
        if day < len {
            break;
        }
        day -= len;
        year += 1;
    }
    let mut month = 0;
    while month < 12 {
        let len = DAYS[month] + u32::from(month == 1 && year.is_multiple_of(4));
        if day < len {
            break;
        }
        day -= len;
        month += 1;
    }
    let (hour, min) = (minute / 60, minute % 60);
    let (h12, ampm) = match hour {
        0 => (12, "AM"),
        1..=11 => (hour, "AM"),
        12 => (12, "PM"),
        _ => (hour - 12, "PM"),
    };
    format!(
        "{}/{}/{:02} {}:{:02} {}",
        month + 1,
        day + 1,
        year % 100,
        h12,
        min,
        ampm
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_and_listing() {
        let fs = Fs::demo();
        let c = fs.drive('C').unwrap();
        assert_eq!(fs.path(c), "C:\\");
        let first = fs.children(c, false)[0];
        assert_eq!(fs.path(first), "C:\\My Documents");
        // pagefile.sys is hidden.
        assert!(fs.children(c, true).len() > fs.children(c, false).len());
    }

    #[test]
    fn formats() {
        assert_eq!(size_text(1), "1KB");
        assert_eq!(size_text(2_437_120), "2,380KB");
        assert_eq!(date_text(0), "1/1/99 12:00 AM");
        assert_eq!(date_text(365 * 1_440 + 13 * 60 + 5), "1/1/00 1:05 PM");
        assert_eq!(status_size(921_654), "900.05KB");
    }

    #[test]
    fn new_folders_get_numbers_and_copies_get_prefixes() {
        let mut fs = Fs::demo();
        let a = fs.new_folder(Fs::ROOT);
        let b = fs.new_folder(Fs::ROOT);
        assert_eq!(fs.get(b).name, "New Folder (2)");
        let copy = fs.copy(a, Fs::ROOT);
        assert_eq!(fs.get(copy).name, "Copy of New Folder");
        assert!(!fs.move_to(Fs::ROOT, a), "not into itself");
    }
}

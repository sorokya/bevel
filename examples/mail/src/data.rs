//! Original sample data for Bevel Mail: folders, messages about the fictional bevel project
//! and a small address book. Every name, address and message is invented for this demo.

use bevel::Date;

/// The folders of the Local Folders account and the two news groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Folder {
    Inbox,
    Outbox,
    Sent,
    Deleted,
    Drafts,
    NewsGeneral,
    NewsAnnouncements,
}

impl Folder {
    pub const ALL: [Folder; 7] = [
        Folder::Inbox,
        Folder::Outbox,
        Folder::Sent,
        Folder::Deleted,
        Folder::Drafts,
        Folder::NewsGeneral,
        Folder::NewsAnnouncements,
    ];

    /// The tree node key.
    pub fn key(self) -> &'static str {
        match self {
            Folder::Inbox => "inbox",
            Folder::Outbox => "outbox",
            Folder::Sent => "sent",
            Folder::Deleted => "deleted",
            Folder::Drafts => "drafts",
            Folder::NewsGeneral => "news-general",
            Folder::NewsAnnouncements => "news-announcements",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|folder| folder.key() == key)
    }

    pub fn title(self) -> &'static str {
        match self {
            Folder::Inbox => "Inbox",
            Folder::Outbox => "Outbox",
            Folder::Sent => "Sent Items",
            Folder::Deleted => "Deleted Items",
            Folder::Drafts => "Drafts",
            Folder::NewsGeneral => "bevel.public.general",
            Folder::NewsAnnouncements => "bevel.public.announcements",
        }
    }

    pub fn is_news(self) -> bool {
        matches!(self, Folder::NewsGeneral | Folder::NewsAnnouncements)
    }
}

/// The priority indicator of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Low,
    Normal,
    High,
}

/// A fixed date and time in local time (24-hour clock).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct When {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

impl When {
    pub const fn new(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> Self {
        Self {
            year,
            month,
            day,
            hour,
            minute,
        }
    }

    /// The demo's fixed clock: 14 December 2026, 09:30.
    pub const NOW: When = When::new(2026, 12, 14, 9, 30);

    pub fn date(self) -> Date {
        Date::new(self.year, self.month as i32, self.day as i32)
    }

    pub fn label(self) -> String {
        format!(
            "{:02}/{:02}/{} {:02}:{:02}",
            self.day, self.month, self.year, self.hour, self.minute
        )
    }
}

/// One mail or news message.
#[derive(Debug, Clone)]
pub struct Message {
    pub folder: Folder,
    pub from_name: &'static str,
    pub from_addr: &'static str,
    pub to: String,
    pub subject: String,
    pub body: String,
    pub when: When,
    pub unread: bool,
    pub flagged: bool,
    pub priority: Priority,
    pub attachment: Option<&'static str>,
    /// For a news reply, the index of the thread's root message.
    pub thread_root: Option<usize>,
}

/// One row of the address book.
#[derive(Debug, Clone, Copy)]
pub struct Contact {
    pub name: &'static str,
    pub email: &'static str,
    pub phone: &'static str,
}

pub const ME_NAME: &str = "Alex Doe";
pub const ME_ADDR: &str = "alex@bevel.example";

pub const CONTACTS: [Contact; 6] = [
    Contact {
        name: "Priya Raman",
        email: "priya@bevel.example",
        phone: "555-0142",
    },
    Contact {
        name: "Marcus Feld",
        email: "marcus@bevel.example",
        phone: "555-0187",
    },
    Contact {
        name: "Dana Whitfield",
        email: "dana@bevel.example",
        phone: "555-0129",
    },
    Contact {
        name: "Tomás Alvarez",
        email: "tomas@bevel.example",
        phone: "555-0163",
    },
    Contact {
        name: "Lena Ortiz",
        email: "lena@bevel.example",
        phone: "555-0194",
    },
    Contact {
        name: "Sam Carter",
        email: "sam@bevel.example",
        phone: "555-0155",
    },
];

#[allow(clippy::too_many_arguments)] // a compact sample-data constructor
fn message(
    folder: Folder,
    from_name: &'static str,
    from_addr: &'static str,
    to: &str,
    subject: &str,
    body: &str,
    when: When,
    unread: bool,
) -> Message {
    Message {
        folder,
        from_name,
        from_addr,
        to: to.to_owned(),
        subject: subject.to_owned(),
        body: body.to_owned(),
        when,
        unread,
        flagged: false,
        priority: Priority::Normal,
        attachment: None,
        thread_root: None,
    }
}

impl Message {
    fn flagged(mut self) -> Message {
        self.flagged = true;
        self
    }

    fn high(mut self) -> Message {
        self.priority = Priority::High;
        self
    }

    fn attached(mut self, name: &'static str) -> Message {
        self.attachment = Some(name);
        self
    }

    fn reply_to(mut self, root: usize) -> Message {
        self.thread_root = Some(root);
        self
    }

    fn low(mut self) -> Message {
        self.priority = Priority::Low;
        self
    }
}

/// The 26 sample messages: 12 in the Inbox, 6 in Sent Items, 2 in Deleted Items, 2 drafts
/// and 4 news posts across two groups.
pub fn sample_messages() -> Vec<Message> {
    let inbox = Folder::Inbox;
    let sent = Folder::Sent;
    let deleted = Folder::Deleted;
    let drafts = Folder::Drafts;
    let general = Folder::NewsGeneral;
    let announce = Folder::NewsAnnouncements;
    let me = "Alex Doe <alex@bevel.example>";
    vec![
        // --- Inbox: 7 unread of 12. ---
        message(
            inbox,
            "Priya Raman",
            "priya@bevel.example",
            me,
            "Welcome to the bevel project",
            "Hi Alex,\n\nWelcome aboard! I have put the M6 planning notes in the shared folder and the\ncurrent prototype builds on Windows, macOS and Linux.\n\nHave a look at the theme atlas first; the Classic scheme is still the reference\nfor every measurement we take.\n\nThanks,\nPriya",
            When::new(2026, 12, 14, 9, 12),
            true,
        )
        .high()
        .attached("welcome.txt"),
        message(
            inbox,
            "Marcus Feld",
            "marcus@bevel.example",
            me,
            "Theme atlas review notes",
            "Alex,\n\nI went through the XP and Vista atlas recipes this morning. The toolbar recipes\nmatch the measurements, but the Vista status bar still needs a second look.\n\nI marked two entries in the notes and attached nothing yet; the diff is in the\nreview branch.\n\nMarcus",
            When::new(2026, 12, 14, 8, 40),
            true,
        )
        .flagged(),
        message(
            inbox,
            "Dana Whitfield",
            "dana@bevel.example",
            me,
            "Re: Docking snapshots for M5",
            "The snapshots from Friday look good. I checked the floating tool windows on\nLinux Wayland and the in-client drag fallback behaves as documented.\n\nLet's keep the dock tests in the matrix and move on to M6.\n\nDana",
            When::new(2026, 12, 13, 17, 22),
            true,
        ),
        message(
            inbox,
            "Priya Raman",
            "priya@bevel.example",
            me,
            "Build is green on all four targets",
            "Quick status: the workspace tests, the all-features suite and the wasm\nclippy run are all green. The size report did not move.\n\nPriya",
            When::new(2026, 12, 13, 16, 5),
            true,
        ),
        message(
            inbox,
            "Tomás Alvarez",
            "tomas@bevel.example",
            me,
            "Grid column widths",
            "Here are my notes on the data grid widths. The indicator column should stay\nfixed at 18 px and the last column should fill the remaining space.\n\nI also wrote down how the header divider drag behaves when a column is zero\npixels wide.\n\nTomás",
            When::new(2026, 12, 13, 14, 48),
            true,
        )
        .high()
        .attached("grid-notes.txt"),
        message(
            inbox,
            "Marcus Feld",
            "marcus@bevel.example",
            me,
            "Re: Classic scheme colours",
            "I checked the button highlight and shadow colours against the scheme files.\nThey match on Windows 2000 and the Wine face looks right at 8 point.\n\nMarcus",
            When::new(2026, 12, 13, 11, 30),
            true,
        ),
        message(
            inbox,
            "Dana Whitfield",
            "dana@bevel.example",
            me,
            "Font strike coverage for WGL4",
            "Attached is the coverage table for the bundled strikes. Every face covers\nthe WGL4 subset and the caption face has the bold weight we need.\n\nDana",
            When::new(2026, 12, 12, 18, 10),
            false,
        )
        .attached("coverage.csv"),
        message(
            inbox,
            "Priya Raman",
            "priya@bevel.example",
            me,
            "Release checklist draft",
            "I started a release checklist for the next milestone. It is short:\n\n  - run the workspace suite on every platform\n  - check the atlas recipes with --check\n  - review the browser snapshots\n  - update measurements\n\nFeel free to add items.\n\nPriya",
            When::new(2026, 12, 12, 15, 45),
            false,
        ),
        message(
            inbox,
            "Tomás Alvarez",
            "tomas@bevel.example",
            me,
            "Property grid sorting",
            "Sorting by property name should keep categories together. I will write a\nsmall test once the group rows are in place.\n\nTomás",
            When::new(2026, 12, 12, 10, 20),
            false,
        )
        .flagged(),
        message(
            inbox,
            "Marcus Feld",
            "marcus@bevel.example",
            me,
            "Atlas recipe guard for gradients",
            "The eight-stop guard rejects one of my experimental recipes. That is\nprobably the right call; I will rework the gradient into two smaller parts.\n\nMarcus",
            When::new(2026, 12, 11, 16, 55),
            true,
        )
        .flagged(),
        message(
            inbox,
            "Dana Whitfield",
            "dana@bevel.example",
            me,
            "Linux UI smoke test result",
            "The X11 and Wayland smoke runs both passed in the container. The Wayland\nvirtual pointer tool drove the popup menu without trouble.\n\nDana",
            When::new(2026, 12, 11, 9, 5),
            false,
        ),
        message(
            inbox,
            "Priya Raman",
            "priya@bevel.example",
            me,
            "Holiday schedule",
            "The office will be closed for the last week of December. Please make sure\nnothing important is waiting on a build during that week.\n\nPriya",
            When::new(2026, 12, 10, 13, 15),
            false,
        )
        .low(),        // --- Sent Items. ---
        message(
            sent,
            ME_NAME,
            ME_ADDR,
            "Priya Raman <priya@bevel.example>",
            "Re: Welcome to the bevel project",
            "Hi Priya,\n\nThanks! I have pulled the branch and read the M6 notes. I will start with the\nlarge-button toolbar measurements.\n\nAlex",
            When::new(2026, 12, 14, 9, 20),
            false,
        ),
        message(
            sent,
            ME_NAME,
            ME_ADDR,
            "Marcus Feld <marcus@bevel.example>",
            "Re: Theme atlas review notes",
            "Marcus,\n\nThanks for the review. I will take a look at the Vista status bar recipe\ntomorrow morning.\n\nAlex",
            When::new(2026, 12, 13, 18, 2),
            false,
        ),
        message(
            sent,
            ME_NAME,
            ME_ADDR,
            "Dana Whitfield <dana@bevel.example>",
            "Docking plan for the week",
            "Dana,\n\nCan you own the dock matrix this week? I will finish the M6 toolbar and\nthen move on to the mail client example.\n\nAlex",
            When::new(2026, 12, 13, 9, 30),
            false,
        ),
        message(
            sent,
            ME_NAME,
            ME_ADDR,
            "bevel team <team@bevel.example>",
            "M5 candidate build",
            "Everyone,\n\nThe M5 candidate is ready for a last look. Please run the desktop tests on\nyour machines and report anything that looks off.\n\nAlex",
            When::new(2026, 12, 12, 17, 40),
            false,
        ),
        message(
            sent,
            ME_NAME,
            ME_ADDR,
            "Tomás Alvarez <tomas@bevel.example>",
            "Re: Grid column widths",
            "Tomás,\n\nI agree on the fixed indicator column. Let's keep the last column\nstretching and match the header drag details you wrote down.\n\nAlex",
            When::new(2026, 12, 12, 11, 10),
            false,
        ),
        message(
            sent,
            ME_NAME,
            ME_ADDR,
            "Priya Raman <priya@bevel.example>",
            "Notes from the API review",
            "Priya,\n\nHere are my notes from the API review:\n\n  - messages only from user actions\n  - setters stay silent\n  - keep the widget tree retained\n\nAlex",
            When::new(2026, 12, 10, 16, 20),
            false,
        ),
        // --- Deleted Items. ---
        message(
            deleted,
            "Bevel Announce",
            "announce@bevel.example",
            me,
            "December newsletter",
            "The December newsletter is now available. This message was moved to\nDeleted Items.\n\nBevel Announce",
            When::new(2026, 12, 5, 8, 0),
            false,
        ),
        message(
            deleted,
            "Bevel Announce",
            "announce@bevel.example",
            me,
            "Subscription confirmation",
            "Your subscription preferences were updated. This message was moved to\nDeleted Items.\n\nBevel Announce",
            When::new(2026, 12, 4, 19, 45),
            false,
        ),
        // --- Drafts. ---
        message(
            drafts,
            ME_NAME,
            ME_ADDR,
            "Priya Raman <priya@bevel.example>",
            "Draft: M6 plan",
            "Priya,\n\nHere is a first outline for the M6 polish list. I will fill in the dates\nbefore sending.\n\nAlex",
            When::new(2026, 12, 14, 9, 5),
            false,
        ),
        message(
            drafts,
            ME_NAME,
            ME_ADDR,
            "Marcus Feld <marcus@bevel.example>",
            "Draft: toolbar measurements",
            "Marcus,\n\nI measured the large toolbar buttons from the mail client screenshots:\nthe image sits 3 px from the top, the caption 1 px below it.\n\nAlex",
            When::new(2026, 12, 13, 20, 15),
            false,
        ),
        // --- News. ---
        message(
            general,
            "Priya Raman",
            "priya@bevel.example",
            "bevel.public.general",
            "Welcome to bevel.public.general",
            "This is the general discussion group for the bevel project. Please keep\nposts short and testable.\n\nPriya",
            When::new(2026, 12, 12, 10, 0),
            false,
        ),
        message(
            general,
            "Marcus Feld",
            "marcus@bevel.example",
            "bevel.public.general",
            "Re: Welcome to bevel.public.general",
            "Glad to see the group up. I will post the atlas review notes here as well.\n\nMarcus",
            When::new(2026, 12, 12, 11, 15),
            true,
        )
        .reply_to(22),
        message(
            announce,
            "Priya Raman",
            "priya@bevel.example",
            "bevel.public.announcements",
            "Milestone summary",
            "M5 is complete: docking, floating tool windows and the dock snapshots are\ndocumented. M6 polish is next.\n\nPriya",
            When::new(2026, 12, 11, 12, 0),
            false,
        ),
        message(
            announce,
            "Dana Whitfield",
            "dana@bevel.example",
            "bevel.public.announcements",
            "Re: Milestone summary",
            "Thanks Priya. The Linux and browser runs are green from my side too.\n\nDana",
            When::new(2026, 12, 11, 13, 30),
            false,
        )
        .reply_to(24),
    ]
}

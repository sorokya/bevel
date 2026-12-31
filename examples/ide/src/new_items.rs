//! Bevel Studio's File → New Items dialog: the C++Builder 5 object repository shape with
//! original category names, 32×32 item glyphs and an icon-view list view.
//!
//! The dialog is example code, not a bevel common dialog: it builds a modal form from the
//! public widget API, keeps its state in [`NewItemsDialog`], and reports the chosen item to
//! the app. Measurements and derived details are in `README.md` and `docs/milestones/M6.md`.

use bevel::{
    Align, Button, FormId, Handle, ListItem, ListView, ListViewStyle, ModalResult, PageControl,
    Point, RadioButton, TabSheet, Ui,
};

use crate::{Msg, glyphs::item};

/// What an item creates when it is run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Application,
    Component,
    Console,
    DataModule,
    Dll,
    Form,
    Frame,
    Package,
    ProjectGroup,
    Report,
    Resource,
    Service,
    Thread,
    Unit,
}

impl ItemKind {
    /// The status line or document caption the item produces.
    pub fn description(self) -> &'static str {
        match self {
            Self::Application => "Application",
            Self::Component => "Component",
            Self::Console => "Console Wizard",
            Self::DataModule => "Data Module",
            Self::Dll => "DLL Wizard",
            Self::Form => "Form",
            Self::Frame => "Frame",
            Self::Package => "Package",
            Self::ProjectGroup => "Project Group",
            Self::Report => "Report",
            Self::Resource => "Resource DLL Wizard",
            Self::Service => "Service",
            Self::Thread => "Thread Object",
            Self::Unit => "Unit",
        }
    }
}

/// One repository item.
#[derive(Debug, Clone, Copy)]
pub struct Item {
    pub name: &'static str,
    pub description: &'static str,
    pub kind: ItemKind,
    pub image: usize,
}

/// Which repository choices a page allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Access {
    /// The New page: all three are greyed and Copy is applied automatically.
    None,
    /// The current project's page: only Inherit can reuse its own objects.
    Inherit,
    /// Project templates: only Copy.
    Copy,
    /// Repository pages: Copy, Inherit and Use.
    All,
}

pub struct Page {
    pub name: &'static str,
    access: Access,
    pub items: &'static [Item],
}

const fn item(name: &'static str, description: &'static str, kind: ItemKind, image: usize) -> Item {
    Item {
        name,
        description,
        kind,
        image,
    }
}

/// The repository pages. The names and object kinds are original stand-ins for the classic
/// IDE's; no Borland page or item art is used.
pub const PAGES: &[Page] = &[
    Page {
        name: "New",
        access: Access::None,
        items: &[
            item(
                "Application",
                "Creates a new application",
                ItemKind::Application,
                item::APPLICATION,
            ),
            item(
                "Component",
                "Creates a new component",
                ItemKind::Component,
                item::COMPONENT,
            ),
            item(
                "Console Wizard",
                "Creates a console application",
                ItemKind::Console,
                item::CONSOLE,
            ),
            item(
                "Data Module",
                "Creates a data module",
                ItemKind::DataModule,
                item::DATA_MODULE,
            ),
            item(
                "DLL Wizard",
                "Creates a dynamic library",
                ItemKind::Dll,
                item::DLL,
            ),
            item("Form", "Creates a new form", ItemKind::Form, item::FORM),
            item("Frame", "Creates a new frame", ItemKind::Frame, item::FRAME),
            item(
                "Package",
                "Creates a component package",
                ItemKind::Package,
                item::PACKAGE,
            ),
            item(
                "Project Group",
                "Creates a project group",
                ItemKind::ProjectGroup,
                item::GROUP,
            ),
            item("Report", "Creates a report", ItemKind::Report, item::REPORT),
            item(
                "Resource DLL Wizard",
                "Creates a resource DLL",
                ItemKind::Resource,
                item::RESOURCE,
            ),
            item(
                "Service",
                "Creates a service",
                ItemKind::Service,
                item::SERVICE,
            ),
            item(
                "Thread Object",
                "Creates a thread object",
                ItemKind::Thread,
                item::THREAD,
            ),
            item("Unit", "Creates a new unit", ItemKind::Unit, item::UNIT),
        ],
    },
    Page {
        name: "Project1",
        access: Access::Inherit,
        items: &[
            item(
                "Form1",
                "The project's main form",
                ItemKind::Form,
                item::FORM,
            ),
            item("Unit1", "A unit in the project", ItemKind::Unit, item::UNIT),
        ],
    },
    Page {
        name: "Forms",
        access: Access::All,
        items: &[
            item("Form", "A blank form", ItemKind::Form, item::FORM),
            item("Frame", "A reusable frame", ItemKind::Frame, item::FRAME),
            item("Dialog", "A blank dialog", ItemKind::Form, item::FORM),
            item("About Box", "An about box form", ItemKind::Form, item::FORM),
            item(
                "Database Form",
                "A form with data controls",
                ItemKind::Form,
                item::DATA_MODULE,
            ),
            item(
                "Report Form",
                "A form for a report",
                ItemKind::Report,
                item::REPORT,
            ),
        ],
    },
    Page {
        name: "Dialogs",
        access: Access::All,
        items: &[
            item("Dialog", "A blank dialog", ItemKind::Form, item::FORM),
            item(
                "Dialog Wizard",
                "Creates a dialog from a template",
                ItemKind::Form,
                item::FORM,
            ),
            item(
                "About Box",
                "An about box dialog",
                ItemKind::Form,
                item::FORM,
            ),
            item(
                "Password Dialog",
                "A password prompt",
                ItemKind::Form,
                item::FORM,
            ),
            item(
                "Progress Dialog",
                "A progress dialog",
                ItemKind::Form,
                item::FORM,
            ),
        ],
    },
    Page {
        name: "Projects",
        access: Access::Copy,
        items: &[
            item(
                "Application Wizard",
                "Creates a new application",
                ItemKind::Application,
                item::APPLICATION,
            ),
            item(
                "Console Application",
                "Creates a console application",
                ItemKind::Console,
                item::CONSOLE,
            ),
            item("DLL Wizard", "Creates a DLL", ItemKind::Dll, item::DLL),
            item(
                "Package",
                "Creates a component package",
                ItemKind::Package,
                item::PACKAGE,
            ),
            item(
                "Project Group",
                "Creates a project group",
                ItemKind::ProjectGroup,
                item::GROUP,
            ),
            item(
                "MDI Application",
                "Creates an MDI application",
                ItemKind::Application,
                item::APPLICATION,
            ),
            item(
                "SDI Application",
                "Creates an SDI application",
                ItemKind::Application,
                item::APPLICATION,
            ),
        ],
    },
    Page {
        name: "Data Modules",
        access: Access::All,
        items: &[
            item(
                "Data Module",
                "A data module",
                ItemKind::DataModule,
                item::DATA_MODULE,
            ),
            item(
                "Remote Data Module",
                "A remote data module",
                ItemKind::DataModule,
                item::DATA_MODULE,
            ),
            item(
                "Web Module",
                "A web module",
                ItemKind::DataModule,
                item::DATA_MODULE,
            ),
            item(
                "Data Form",
                "A form with data controls",
                ItemKind::Form,
                item::FORM,
            ),
        ],
    },
    Page {
        name: "Business",
        access: Access::All,
        items: &[
            item(
                "Business Form",
                "A business form",
                ItemKind::Form,
                item::FORM,
            ),
            item(
                "Business Data Module",
                "A business data module",
                ItemKind::DataModule,
                item::DATA_MODULE,
            ),
            item(
                "Report",
                "A business report",
                ItemKind::Report,
                item::REPORT,
            ),
            item(
                "Component",
                "A business component",
                ItemKind::Component,
                item::COMPONENT,
            ),
        ],
    },
    Page {
        name: "Web",
        access: Access::All,
        items: &[
            item(
                "Web Application",
                "A web application",
                ItemKind::Application,
                item::APPLICATION,
            ),
            item(
                "Web Module",
                "A web module",
                ItemKind::DataModule,
                item::DATA_MODULE,
            ),
            item(
                "Web Service",
                "A web service",
                ItemKind::Service,
                item::SERVICE,
            ),
            item("Web Page", "A web page", ItemKind::Unit, item::UNIT),
        ],
    },
];

/// The dialog's user actions, forwarded by the app from widget messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewItemsAction {
    Page(usize),
    Style(ListViewStyle),
    Select(usize, Option<usize>),
    Activate(usize, usize),
    Context(Point),
}

pub struct NewItemsDialog {
    form: FormId,
    pages: Handle<PageControl<Msg>>,
    views: Vec<Handle<ListView<Msg>>>,
    copy: Handle<RadioButton<Msg>>,
    inherit: Handle<RadioButton<Msg>>,
    uses: Handle<RadioButton<Msg>>,
    page: usize,
    view: ListViewStyle,
    selections: Vec<Option<usize>>,
}

impl NewItemsDialog {
    pub fn show(ui: &mut Ui<Msg>, owner: FormId) -> Self {
        let (large, small) = crate::glyphs::item_images();
        let mut form = ui
            .form()
            .caption("New Items")
            .size(426, 366)
            .border(bevel::BorderStyle::Dialog)
            .modal(owner)
            .centered()
            .help(true)
            .on_result(Msg::NewItemsResult);
        let form_id = form.id();

        let pages = form.add(
            PageControl::new()
                .bounds(6, 6, 408, 280)
                .on_change(|page| Msg::NewItems(NewItemsAction::Page(page))),
        );
        let mut views = Vec::new();
        for (index, page) in PAGES.iter().enumerate() {
            let sheet = form.add_to(pages, TabSheet::new(page.name));
            let items: Vec<ListItem> = page
                .items
                .iter()
                .map(|entry| {
                    ListItem::new(entry.name)
                        .subitem(entry.description)
                        .image(entry.image)
                })
                .collect();
            let view = form.add_to(
                sheet,
                ListView::new()
                    .with_style(ListViewStyle::LargeIcon)
                    .with_images(large.clone())
                    .small_images(small.clone())
                    .column(bevel::Column::new("Name").with_width(140))
                    .column(bevel::Column::new("Description").with_width(250))
                    .items(items)
                    .bounds(0, 0, 0, 0)
                    .align(Align::Client)
                    .hide_selection(false)
                    .on_change(move |row| Msg::NewItems(NewItemsAction::Select(index, row)))
                    .on_activate(move |row| Msg::NewItems(NewItemsAction::Activate(index, row))),
            );
            views.push(view);
        }

        let [copy_caption, inherit_caption, use_caption] = radio_captions();
        let copy = form.add(
            RadioButton::new(copy_caption)
                .checked(true)
                .bounds(10, 292, 62, 17),
        );
        let inherit = form.add(RadioButton::new(inherit_caption).bounds(78, 292, 62, 17));
        let uses = form.add(RadioButton::new(use_caption).bounds(146, 292, 52, 17));

        let (ok, cancel, help) = (177, 258, 339);
        form.add(
            Button::new("OK")
                .default(true)
                .modal_result(ModalResult::Ok)
                .bounds(ok, 311, 75, 23),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .modal_result(ModalResult::Cancel)
                .bounds(cancel, 311, 75, 23),
        );
        form.add(
            Button::new("&Help")
                .bounds(help, 311, 75, 23)
                .on_click(Msg::Status("New Items Help")),
        );

        let mut dialog = Self {
            form: form_id,
            pages,
            views,
            copy,
            inherit,
            uses,
            page: 0,
            view: ListViewStyle::LargeIcon,
            selections: vec![None; PAGES.len()],
        };
        dialog.sync_access(ui);
        ui.focus(dialog.views[0]);
        dialog
    }

    pub fn form(&self) -> FormId {
        self.form
    }

    pub fn view(&self) -> ListViewStyle {
        self.view
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn views(&self) -> &[Handle<ListView<Msg>>] {
        &self.views
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn radios(&self) -> [Handle<RadioButton<Msg>>; 3] {
        [self.copy, self.inherit, self.uses]
    }

    pub fn set_page(&mut self, page: usize, ui: &mut Ui<Msg>) {
        if page >= PAGES.len() {
            return;
        }
        self.page = page;
        if let Some(control) = ui.get(self.pages) {
            control.set_selected_index(page);
        }
        self.sync_access(ui);
    }

    pub fn set_style(&mut self, style: ListViewStyle, ui: &mut Ui<Msg>) {
        self.view = style;
        for view in &self.views {
            ui[*view].set_style(style);
        }
        ui.focus(self.views[self.page]);
    }

    pub fn select(&mut self, page: usize, row: Option<usize>) {
        if let Some(slot) = self.selections.get_mut(page) {
            *slot = row;
        }
    }

    /// The item on `page` at `row`, if the row exists.
    pub fn item(&self, page: usize, row: usize) -> Option<Item> {
        PAGES.get(page)?.items.get(row).copied()
    }

    /// The active page's selected item.
    pub fn selected(&self) -> Option<Item> {
        let row = self.selections.get(self.page).copied().flatten()?;
        self.item(self.page, row)
    }

    /// Enables Copy/Inherit/Use for the active page's repository access.
    fn sync_access(&mut self, ui: &mut Ui<Msg>) {
        let access = PAGES[self.page].access;
        let (copy, inherit, uses) = (
            matches!(access, Access::All | Access::Copy),
            matches!(access, Access::All | Access::Inherit),
            matches!(access, Access::All),
        );
        for (handle, enabled) in [
            (self.copy, copy),
            (self.inherit, inherit),
            (self.uses, uses),
        ] {
            if let Some(radio) = ui.get(handle) {
                radio.set_enabled(enabled);
            }
        }
        // The page's default access: Copy, Inherit for the project page, or none for New.
        let check_inherit = matches!(access, Access::Inherit);
        if let Some(radio) = ui.get(self.copy) {
            radio.set_checked(!check_inherit);
        }
        if let Some(radio) = ui.get(self.inherit) {
            radio.set_checked(check_inherit);
        }
        if let Some(radio) = ui.get(self.uses) {
            radio.set_checked(false);
        }
    }
}

/// The dialog's radio captions, in VCL order.
pub fn radio_captions() -> [&'static str; 3] {
    ["&Copy", "&Inherit", "&Use"]
}

/// A small helper for the dialog's context menu labels.
pub fn view_label(style: ListViewStyle) -> &'static str {
    match style {
        ListViewStyle::LargeIcon => "Lar&ge Icons",
        ListViewStyle::SmallIcon => "S&mall Icons",
        ListViewStyle::List => "&List",
        ListViewStyle::Report => "&Details",
    }
}

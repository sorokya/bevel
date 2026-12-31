//! The VS.NET 2002 Solution Explorer's model: the solution, the startup project, its
//! references and files, Show All Files' hidden folders, and the Add Reference catalog.
//!
//! The tree is rebuilt from this model after every user action, so the context menus, the
//! in-place rename and the Properties window always describe the same state. Files hidden by
//! default (`Form1.resx`, `bin`, `obj`) appear only with Show All Files and wear a dimmed
//! glyph, as VS2002 draws them.

use bevel::{DockPanel, Handle, ListItem, TreeNode, TreeView, Ui};

use crate::Msg;
use crate::glyphs::icon;

/// One file of the startup project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolutionFile {
    pub key: String,
    pub name: String,
    pub path: String,
    /// `.cs`, `.resx` or `.config`; picks the glyph.
    pub extension: String,
    /// Only listed with Show All Files (Form1.resx under the form node).
    pub hidden: bool,
    pub excluded: bool,
    pub build_action: String,
    pub custom_tool: String,
    pub doc: Option<Handle<DockPanel>>,
    /// The form and designer files open the designer for View Designer.
    pub designer: bool,
}

impl SolutionFile {
    pub fn code(key: &str, name: &str, path: &str) -> Self {
        Self {
            key: key.to_owned(),
            name: name.to_owned(),
            path: path.to_owned(),
            extension: name.rsplit_once('.').map_or("", |(_, e)| e).to_owned(),
            hidden: false,
            excluded: false,
            build_action: "Compile".to_owned(),
            custom_tool: String::new(),
            doc: None,
            designer: false,
        }
    }

    pub fn resx(key: &str, name: &str, path: &str) -> Self {
        Self {
            build_action: "Embedded Resource".to_owned(),
            custom_tool: "ResXFileCodeGenerator".to_owned(),
            hidden: true,
            ..Self::code(key, name, path)
        }
    }

    pub fn config(key: &str, name: &str, path: &str) -> Self {
        Self {
            build_action: "None".to_owned(),
            ..Self::code(key, name, path)
        }
    }

    pub fn image(&self) -> usize {
        match self.extension.as_str() {
            "cs" => icon::CS,
            "resx" => icon::FORM,
            _ => icon::PROJECT,
        }
    }

    pub fn dimmed(&self) -> bool {
        self.hidden
    }
}

/// A folder the project's Add → New Folder created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolutionFolder {
    pub key: String,
    pub name: String,
}

/// An assembly reference, as the References node lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub key: String,
    pub name: String,
    pub version: String,
    pub path: String,
    /// The Selected Components list's Type column (".NET Assembly", "COM Component").
    pub type_name: String,
    /// Its Source column ("Framework", "COM", "Project", "File").
    pub source: String,
}

impl Reference {
    pub fn new(
        name: impl Into<String>,
        version: impl Into<String>,
        path: impl Into<String>,
    ) -> Self {
        Self::detailed(name, version, path, ".NET Assembly", "Framework")
    }

    pub fn detailed(
        name: impl Into<String>,
        version: impl Into<String>,
        path: impl Into<String>,
        type_name: impl Into<String>,
        source: impl Into<String>,
    ) -> Self {
        let name = name.into();
        Self {
            key: format!("ref-{name}"),
            name,
            version: version.into(),
            path: path.into(),
            type_name: type_name.into(),
            source: source.into(),
        }
    }
}

/// A project another Add → New Project created beside the startup project.
#[derive(Debug, Clone)]
pub struct ExtraProject {
    pub key: String,
    pub name: String,
    pub files: Vec<(String, String)>,
}

/// The Solution Explorer's whole state.
#[derive(Debug, Clone)]
pub struct SolutionModel {
    pub solution: String,
    pub project: String,
    pub startup: String,
    pub files: Vec<SolutionFile>,
    pub folders: Vec<SolutionFolder>,
    pub references: Vec<Reference>,
    pub projects: Vec<ExtraProject>,
    /// Show All Files.
    pub show_all: bool,
    /// The key the tree selected before a rebuild.
    pub selected: Option<String>,
}

impl Default for SolutionModel {
    fn default() -> Self {
        let files = vec![
            {
                let mut form =
                    SolutionFile::code("form1", "Form1.cs", "C:\\Projects\\BevelApp1\\Form1.cs");
                form.doc = None;
                form.designer = true;
                form
            },
            {
                let mut designer = SolutionFile::code(
                    "designer",
                    "Form1.Designer.cs",
                    "C:\\Projects\\BevelApp1\\Form1.Designer.cs",
                );
                designer.designer = true;
                designer
            },
            SolutionFile::resx("resx", "Form1.resx", "C:\\Projects\\BevelApp1\\Form1.resx"),
            SolutionFile::code(
                "assembly",
                "AssemblyInfo.cs",
                "C:\\Projects\\BevelApp1\\AssemblyInfo.cs",
            ),
            SolutionFile::config(
                "config",
                "app.config",
                "C:\\Projects\\BevelApp1\\app.config",
            ),
        ];
        let references = vec![
            Reference::new(
                "System",
                "1.0.3300.0",
                "C:\\Windows\\Microsoft.NET\\Framework\\v1.0.3705\\System.dll",
            ),
            Reference::new(
                "System.Windows.Forms",
                "1.0.3300.0",
                "C:\\Windows\\Microsoft.NET\\Framework\\v1.0.3705\\System.Windows.Forms.dll",
            ),
            Reference::new(
                "System.Drawing",
                "1.0.3300.0",
                "C:\\Windows\\Microsoft.NET\\Framework\\v1.0.3705\\System.Drawing.dll",
            ),
            Reference::new(
                "System.Data",
                "1.0.3300.0",
                "C:\\Windows\\Microsoft.NET\\Framework\\v1.0.3705\\System.Data.dll",
            ),
        ];
        Self {
            solution: "BevelApp1".to_owned(),
            project: "BevelApp1".to_owned(),
            startup: "BevelApp1".to_owned(),
            files,
            folders: Vec::new(),
            references,
            projects: Vec::new(),
            show_all: false,
            selected: None,
        }
    }
}

/// What a Solution Explorer key names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Solution,
    Project,
    Folder,
    References,
    Reference,
    File,
}

impl SolutionModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn file(&self, key: &str) -> Option<&SolutionFile> {
        self.files
            .iter()
            .find(|file| file.key == key && !file.excluded)
    }

    pub fn file_mut(&mut self, key: &str) -> Option<&mut SolutionFile> {
        self.files.iter_mut().find(|file| file.key == key)
    }

    pub fn folder(&self, key: &str) -> Option<&SolutionFolder> {
        self.folders.iter().find(|folder| folder.key == key)
    }

    pub fn reference(&self, key: &str) -> Option<&Reference> {
        self.references
            .iter()
            .find(|reference| reference.key == key)
    }

    pub fn kind(&self, key: &str) -> Option<NodeKind> {
        match key {
            "solution" => Some(NodeKind::Solution),
            "project" => Some(NodeKind::Project),
            "references" => Some(NodeKind::References),
            "bin" | "obj" | "bin:debug" | "bin:release" | "obj:debug" | "obj:release" => {
                Some(NodeKind::Folder)
            }
            _ if key.starts_with("ref-") => Some(NodeKind::Reference),
            _ if self.folder(key).is_some() => Some(NodeKind::Folder),
            _ if self.file(key).is_some() => Some(NodeKind::File),
            _ if key.starts_with("project") && key.ends_with(":file0") => Some(NodeKind::File),
            _ if key.starts_with("project") => Some(NodeKind::Project),
            _ => None,
        }
    }

    /// Adds a project created by Add → New Project.
    pub fn add_project(&mut self, name: &str, files: &[(String, String)]) -> String {
        let number = self.projects.len() + 2;
        let key = format!("project{number}");
        self.projects.push(ExtraProject {
            key: key.clone(),
            name: name.to_owned(),
            files: files.to_vec(),
        });
        self.selected = Some(key.clone());
        key
    }

    /// Adds a file to the startup project and selects it.
    pub fn add_file(&mut self, file: SolutionFile) -> String {
        let key = file.key.clone();
        self.selected = Some(key.clone());
        self.files.push(file);
        key
    }

    /// Adds a folder to the startup project.
    pub fn add_folder(&mut self, name: &str) -> String {
        let key = format!("folder{}", self.folders.len() + 1);
        self.folders.push(SolutionFolder {
            key: key.clone(),
            name: name.to_owned(),
        });
        self.selected = Some(key.clone());
        key
    }

    /// Excludes a file: it leaves the project but stays in `files` so its properties remain.
    pub fn exclude(&mut self, key: &str) -> Option<String> {
        let name = {
            let file = self.file_mut(key)?;
            file.excluded = true;
            file.name.clone()
        };
        self.selected = Some("project".to_owned());
        Some(name)
    }

    /// Deletes a file from the project.
    pub fn remove(&mut self, key: &str) -> Option<String> {
        let index = self.files.iter().position(|file| file.key == key)?;
        let file = self.files.remove(index);
        self.selected = Some("project".to_owned());
        Some(file.name)
    }

    /// Adds the dialog's chosen references, skipping names already present.
    pub fn add_references(&mut self, components: &[Reference]) {
        for component in components {
            if !self
                .references
                .iter()
                .any(|reference| reference.name == component.name)
            {
                self.references.push(component.clone());
            }
        }
    }

    /// Renames a file, folder or project; returns the old and new names.
    pub fn rename(&mut self, key: &str, new: &str) -> Option<(String, String)> {
        let new = new.trim();
        if new.is_empty() {
            return None;
        }
        if key == "solution" {
            let old = std::mem::replace(&mut self.solution, new.to_owned());
            return Some((old, new.to_owned()));
        }
        if key == "project" {
            let old = std::mem::replace(&mut self.project, new.to_owned());
            return Some((old, new.to_owned()));
        }
        if let Some(file) = self.file_mut(key) {
            let old = std::mem::replace(&mut file.name, new.to_owned());
            file.path = file
                .path
                .rsplit_once('\\')
                .map(|(dir, _)| format!("{dir}\\{new}"))
                .unwrap_or_else(|| new.to_owned());
            file.extension = new.rsplit_once('.').map_or("", |(_, e)| e).to_owned();
            return Some((old, new.to_owned()));
        }
        if let Some(folder) = self.folders.iter_mut().find(|folder| folder.key == key) {
            let old = std::mem::replace(&mut folder.name, new.to_owned());
            return Some((old, new.to_owned()));
        }
        None
    }

    /// The tree rows, rebuilt from the model. `show_all` reveals the hidden resx and the
    /// bin/obj folders with dimmed glyphs.
    pub fn refresh(&self, tree: &mut TreeView<Msg>) {
        tree.clear();
        let solution = tree.add_root(
            TreeNode::new(self.solution.clone())
                .key("solution")
                .image(icon::SOLUTION),
        );
        let project = tree.add_child(
            solution,
            TreeNode::new(self.project.clone())
                .key("project")
                .image(icon::PROJECT)
                .bold(self.startup == self.project),
        );
        if let Some(project) = project {
            let references = tree.add_child(
                project,
                TreeNode::new("References")
                    .key("references")
                    .image(icon::FOLDER),
            );
            if let Some(references) = references {
                for reference in &self.references {
                    tree.add_child(
                        references,
                        TreeNode::new(reference.name.clone())
                            .key(reference.key.clone())
                            .image(icon::REFERENCE),
                    );
                }
                tree.expand(references);
            }
            for folder in &self.folders {
                tree.add_child(
                    project,
                    TreeNode::new(folder.name.clone())
                        .key(folder.key.clone())
                        .image(icon::FOLDER),
                );
            }
            for file in &self.files {
                if file.excluded || (file.hidden && !self.show_all) {
                    continue;
                }
                tree.add_child(
                    project,
                    TreeNode::new(file.name.clone())
                        .key(file.key.clone())
                        .image(file.image())
                        .selected_image(icon::DESIGN)
                        .dimmed(file.dimmed()),
                );
            }
            if self.show_all {
                for (key, name) in [("bin", "bin"), ("obj", "obj")] {
                    let node = tree.add_child(
                        project,
                        TreeNode::new(name)
                            .key(key)
                            .image(icon::FOLDER)
                            .dimmed(true),
                    );
                    if let Some(node) = node {
                        tree.add_child(
                            node,
                            TreeNode::new("Debug")
                                .key(format!("{key}:debug"))
                                .image(icon::FOLDER)
                                .dimmed(true),
                        );
                        tree.expand(node);
                    }
                }
            }
            tree.expand(project);
        }
        for extra in &self.projects {
            if let Some(node) = tree.add_child(
                solution,
                TreeNode::new(extra.name.clone())
                    .key(extra.key.clone())
                    .image(icon::PROJECT),
            ) {
                for (key, name) in &extra.files {
                    tree.add_child(
                        node,
                        TreeNode::new(name.clone()).key(key.clone()).image(
                            if name.ends_with(".cs") {
                                icon::CS
                            } else {
                                icon::FORM
                            },
                        ),
                    );
                }
                tree.expand(node);
            }
        }
        tree.expand(solution);
        let selected = self
            .selected
            .as_deref()
            .and_then(|key| tree.find(key))
            .or_else(|| tree.find("form1"));
        tree.set_selected(selected);
    }

    /// The properties the Properties window shows for a file.
    pub fn file_properties(&self, key: &str) -> Option<[(&'static str, String); 4]> {
        let file = self.file(key)?;
        Some([
            ("Build Action", file.build_action.clone()),
            ("Custom Tool", file.custom_tool.clone()),
            ("File Name", file.name.clone()),
            ("Full Path", file.path.clone()),
        ])
    }
}

/// A Solution Explorer context-menu command. The `u8` payload selects a submenu entry for
/// the Add menus: 0 New Project/New Item, 1 Existing Project/Existing Item, 2 New Folder,
/// 3 Add Class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectCommand {
    BuildSolution,
    Build,
    Add(u8),
    AddReference,
    SetStartup,
    Remove,
    Rename,
    Properties,
    Open,
    OpenWith,
    ViewCode,
    ViewDesigner,
    Exclude,
    Delete,
    Refresh,
}

impl ProjectCommand {
    pub fn label(self) -> &'static str {
        match self {
            Self::BuildSolution => "Build Solution",
            Self::Build => "Build",
            Self::Add(0) => "New Project...",
            Self::Add(1) => "Existing Project...",
            Self::Add(_) => "Add",
            Self::AddReference => "Add Reference...",
            Self::SetStartup => "Set as StartUp Project",
            Self::Remove => "Remove",
            Self::Rename => "Rename",
            Self::Properties => "Properties",
            Self::Open => "Open",
            Self::OpenWith => "Open With...",
            Self::ViewCode => "View Code",
            Self::ViewDesigner => "View Designer",
            Self::Exclude => "Exclude From Project",
            Self::Delete => "Delete",
            Self::Refresh => "Refresh",
        }
    }
}

/// The Add Reference dialog's tabs and their catalog (original, product-neutral entries).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferenceTab {
    Net,
    Com,
    Projects,
}

impl ReferenceTab {
    pub const ALL: [Self; 3] = [Self::Net, Self::Com, Self::Projects];

    pub fn caption(self) -> &'static str {
        match self {
            Self::Net => ".NET",
            Self::Com => "COM",
            Self::Projects => "Projects",
        }
    }

    pub fn catalog(self) -> &'static [(&'static str, &'static str, &'static str)] {
        match self {
            Self::Net => &[
                ("System", "1.0.3300.0", "System.dll"),
                ("System.Data", "1.0.3300.0", "System.Data.dll"),
                ("System.Drawing", "1.0.3300.0", "System.Drawing.dll"),
                (
                    "System.Windows.Forms",
                    "1.0.3300.0",
                    "System.Windows.Forms.dll",
                ),
                ("System.Xml", "1.0.3300.0", "System.Xml.dll"),
            ],
            Self::Com => &[
                ("Bevel ActiveX Data Objects", "2.5", "msado25.tlb"),
                ("Bevel Shell Controls", "1.0", "shell32.dll"),
                ("Bevel Scripting Host", "5.6", "scrrun.dll"),
            ],
            Self::Projects => &[
                ("BevelApp1", "1.0.0.0", "BevelApp1.dll"),
                ("BevelControls", "1.0.0.0", "BevelControls.dll"),
            ],
        }
    }
}

/// Opens the Add Reference dialog in `ui`. The app reads the chosen components when the
/// dialog closes with OK.
/// The Add Reference dialog's client layout, measured from the VS.NET 2002 dialog shape:
/// a 430 px tab area with the Browse/Select column beside it, the Selected Components list
/// with Remove, and the OK/Cancel/Help row 7 px from the bottom-right.
const MARGIN: i32 = 7;
const TAB_WIDTH: i32 = 430;
const TAB_HEIGHT: i32 = 236;
const SIDE_WIDTH: i32 = 76;
const BUTTON_HEIGHT: i32 = 23;
const BUTTON_GAP: i32 = 6;
const SELECTED_TOP: i32 = 267;
const SELECTED_HEIGHT: i32 = 91;
const CLIENT_WIDTH: i32 = MARGIN + TAB_WIDTH + MARGIN + SIDE_WIDTH + MARGIN;
const CLIENT_HEIGHT: i32 = SELECTED_TOP + SELECTED_HEIGHT + MARGIN + BUTTON_HEIGHT + MARGIN;

pub struct AddReferenceDialog {
    form: bevel::FormId,
    pages: Handle<bevel::PageControl<Msg>>,
    lists: [Handle<bevel::ListView<Msg>>; 3],
    selected: Handle<bevel::ListView<Msg>>,
    /// Every direct child, so the harness can prove the client encloses them.
    controls: Vec<Handle<bevel::Button<Msg>>>,
    #[allow(dead_code)]
    label: Handle<bevel::Label>,
    chosen: Vec<Reference>,
}

impl AddReferenceDialog {
    pub fn show(ui: &mut Ui<Msg>, owner: bevel::FormId) -> Self {
        use bevel::{
            Align, Button, Column, Label, ListItem, ListView, ModalResult, PageControl, TabSheet,
        };
        let (border, top) = crate::find_files::fixed_frame(ui.theme());
        let mut form = ui
            .form()
            .caption("Add Reference")
            .size(CLIENT_WIDTH + 2 * border, CLIENT_HEIGHT + top + border)
            .border(bevel::BorderStyle::Dialog)
            .modal(owner)
            .centered()
            .help(true)
            .on_result(Msg::ReferenceResult);
        let pages = form.add(
            PageControl::new()
                .bounds(MARGIN, MARGIN, TAB_WIDTH, TAB_HEIGHT)
                .on_change(|page| Msg::Reference(ReferenceAction::Tab(page))),
        );
        let mut lists = Vec::new();
        for tab in ReferenceTab::ALL {
            let sheet = form.add_to(pages, TabSheet::new(tab.caption()));
            let items: Vec<ListItem> = tab
                .catalog()
                .iter()
                .map(|(name, version, path)| ListItem::new(*name).subitem(*version).subitem(*path))
                .collect();
            let list = form.add_to(
                sheet,
                ListView::new()
                    .row_select(true)
                    .multi_select(true)
                    .column(Column::new("Component Name").with_width(160))
                    .column(Column::new("Version").with_width(70))
                    .column(Column::new("Path").with_width(180))
                    .items(items)
                    .align(Align::Client)
                    .on_change(|_| Msg::Reference(ReferenceAction::Highlight)),
            );
            lists.push(list);
        }
        let lists: [Handle<ListView<Msg>>; 3] = lists.try_into().expect("three tabs");
        let side_x = MARGIN + TAB_WIDTH + MARGIN;
        let mut controls = Vec::new();
        controls.push(
            form.add(
                Button::new("Browse...")
                    .bounds(side_x, 190, SIDE_WIDTH, BUTTON_HEIGHT)
                    .on_click(Msg::Reference(ReferenceAction::Browse)),
            ),
        );
        controls.push(
            form.add(
                Button::new("Select")
                    .bounds(
                        side_x,
                        190 + BUTTON_HEIGHT + BUTTON_GAP,
                        SIDE_WIDTH,
                        BUTTON_HEIGHT,
                    )
                    .on_click(Msg::Reference(ReferenceAction::Select)),
            ),
        );
        let label = form.add(Label::new("Selected Components:").bounds(
            MARGIN,
            SELECTED_TOP - 16,
            TAB_WIDTH,
            15,
        ));
        let selected = form.add(
            ListView::new()
                .row_select(true)
                .multi_select(true)
                .column(Column::new("Component Name").with_width(210))
                .column(Column::new("Type").with_width(105))
                .column(Column::new("Source").with_width(95))
                .bounds(MARGIN, SELECTED_TOP, TAB_WIDTH, SELECTED_HEIGHT)
                .on_change(|_| Msg::Reference(ReferenceAction::Highlight)),
        );
        controls.push(
            form.add(
                Button::new("Remove")
                    .bounds(
                        side_x,
                        SELECTED_TOP + SELECTED_HEIGHT - BUTTON_HEIGHT,
                        SIDE_WIDTH,
                        BUTTON_HEIGHT,
                    )
                    .on_click(Msg::Reference(ReferenceAction::Remove)),
            ),
        );
        let bottom = SELECTED_TOP + SELECTED_HEIGHT + MARGIN;
        let ok_x = CLIENT_WIDTH - MARGIN - 3 * SIDE_WIDTH - 2 * BUTTON_GAP;
        controls.push(
            form.add(
                Button::new("OK")
                    .default(true)
                    .modal_result(ModalResult::Ok)
                    .bounds(ok_x, bottom, SIDE_WIDTH, BUTTON_HEIGHT),
            ),
        );
        controls.push(
            form.add(
                Button::new("Cancel")
                    .cancel(true)
                    .modal_result(ModalResult::Cancel)
                    .bounds(
                        ok_x + SIDE_WIDTH + BUTTON_GAP,
                        bottom,
                        SIDE_WIDTH,
                        BUTTON_HEIGHT,
                    ),
            ),
        );
        controls.push(
            form.add(
                Button::new("Help")
                    .bounds(
                        ok_x + 2 * (SIDE_WIDTH + BUTTON_GAP),
                        bottom,
                        SIDE_WIDTH,
                        BUTTON_HEIGHT,
                    )
                    .on_click(Msg::Reference(ReferenceAction::Help)),
            ),
        );
        let form = form.id();
        ui.focus(lists[0]);
        Self {
            form,
            pages,
            lists,
            selected,
            controls,
            label,
            chosen: Vec::new(),
        }
    }

    pub fn form(&self) -> bevel::FormId {
        self.form
    }

    #[allow(dead_code)]
    pub fn pages(&self) -> Handle<bevel::PageControl<Msg>> {
        self.pages
    }

    #[allow(dead_code)]
    pub fn list(&self, tab: usize) -> Handle<bevel::ListView<Msg>> {
        self.lists[tab.min(2)]
    }

    #[allow(dead_code)]
    pub fn selected_list(&self) -> Handle<bevel::ListView<Msg>> {
        self.selected
    }

    #[allow(dead_code)]
    pub fn controls(&self) -> &[Handle<bevel::Button<Msg>>] {
        &self.controls
    }

    #[allow(dead_code)]
    pub fn label(&self) -> Handle<bevel::Label> {
        self.label
    }

    pub fn chosen(&self) -> &[Reference] {
        &self.chosen
    }

    fn rebuild_selected(&mut self, ui: &mut Ui<Msg>) {
        let items: Vec<ListItem> = self
            .chosen
            .iter()
            .map(|reference| {
                ListItem::new(reference.name.clone())
                    .subitem(reference.type_name.clone())
                    .subitem(reference.source.clone())
            })
            .collect();
        ui[self.selected].set_items(items);
        if self.chosen.is_empty() {
            ui[self.selected].set_selected(None);
        } else {
            ui[self.selected].set_selected(Some(self.chosen.len() - 1));
        }
    }

    /// Adds every highlighted component on the active tab to Selected Components.
    pub fn select_highlighted(&mut self, ui: &mut Ui<Msg>) {
        let tab = ui[self.pages].selected_index();
        let tab_kind = ReferenceTab::ALL[tab.min(2)];
        let rows = ui[self.lists[tab.min(2)]].selected_rows();
        let (type_name, source) = match tab_kind {
            ReferenceTab::Net => (".NET Assembly", "Framework"),
            ReferenceTab::Com => ("COM Component", "COM"),
            ReferenceTab::Projects => ("Project", "Project"),
        };
        for row in rows {
            let Some((name, version, path)) = tab_kind.catalog().get(row).copied() else {
                continue;
            };
            if self.chosen.iter().any(|reference| reference.name == name) {
                continue;
            }
            self.chosen
                .push(Reference::detailed(name, version, path, type_name, source));
        }
        self.rebuild_selected(ui);
    }

    /// Removes the highlighted rows from Selected Components.
    pub fn remove_selected(&mut self, ui: &mut Ui<Msg>) {
        let mut rows = ui[self.selected].selected_rows();
        rows.sort_unstable();
        for row in rows.into_iter().rev() {
            if row < self.chosen.len() {
                self.chosen.remove(row);
            }
        }
        self.rebuild_selected(ui);
    }

    /// Adds a browsed assembly path as a custom component.
    pub fn add_path(&mut self, path: &str, ui: &mut Ui<Msg>) {
        let name = path
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(path)
            .trim_end_matches(".dll")
            .to_owned();
        if self.chosen.iter().any(|reference| reference.name == name) {
            return;
        }
        self.chosen.push(Reference::detailed(
            name, "1.0.0.0", path, "Assembly", "File",
        ));
        self.rebuild_selected(ui);
    }
}

/// The Add Reference dialog's user actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferenceAction {
    Tab(usize),
    Highlight,
    Select,
    Remove,
    Browse,
    Help,
}

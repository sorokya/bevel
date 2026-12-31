//! Bevel Studio's Project Manager model, its tree rebuild and the Remove From Project
//! dialog.
//!
//! The tree shape follows C++Builder 5: a project group holds the executable, the executable
//! holds its units, and a unit's header and form hang under its .cpp (measured from archived
//! CB5 Project Manager captures; the layout is original). Renaming edits the model and the
//! tree in one place, so the Project Manager, the editor tabs and the Code Explorer never
//! disagree.

use bevel::{
    Button, Column, DockPanel, FormId, Handle, Label, ListItem, ListView, ModalResult, TreeNode,
    TreeView, Ui,
};

use crate::Msg;
use crate::glyphs::icon;

/// One unit of the project: the .cpp, its .h and (for a form unit) the form.
#[derive(Debug, Clone)]
pub struct ProjectUnit {
    pub number: u32,
    pub cpp: String,
    pub header: String,
    pub form: String,
    pub cpp_key: String,
    pub header_key: String,
    pub form_key: String,
    pub cpp_doc: Handle<DockPanel>,
    pub header_doc: Handle<DockPanel>,
    pub form_doc: Option<Handle<DockPanel>>,
    pub path: String,
    /// The .cpp or .h differs from its saved text (drawn bold, Derived from a changed file).
    pub modified: bool,
}

/// A loose file in the project (a unit the New Items dialog created, or an Add... file).
#[derive(Debug, Clone)]
pub struct ProjectFile {
    pub name: String,
    pub key: String,
    pub path: String,
    pub doc: Option<Handle<DockPanel>>,
    pub modified: bool,
    pub form: bool,
}

/// The Project Manager's contents.
#[derive(Debug, Clone)]
pub struct ProjectModel {
    pub group: String,
    pub project: String,
    pub units: Vec<ProjectUnit>,
    pub files: Vec<ProjectFile>,
    /// The key the tree selected before a rebuild.
    pub selected: Option<String>,
}

impl Default for ProjectModel {
    fn default() -> Self {
        Self {
            group: "ProjectGroup1".to_owned(),
            project: "Project1.exe".to_owned(),
            units: Vec::new(),
            files: Vec::new(),
            selected: None,
        }
    }
}

/// What a tree key names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Group,
    Project,
    Unit,
    Header,
    Form,
    File,
}

impl ProjectModel {
    pub fn new() -> Self {
        Self::default()
    }

    /// Rebuilds the whole tree from the model. Expansion is kept for the group, the project
    /// and every unit; the selection follows `selected`.
    pub fn refresh(&self, tree: &mut TreeView<Msg>) {
        tree.clear();
        let group = tree.add_root(
            TreeNode::new(self.group.clone())
                .key("group")
                .image(icon::FOLDER),
        );
        let project = tree.add_child(
            group,
            TreeNode::new(self.project.clone())
                .key("project")
                .image(icon::UNIT),
        );
        if let Some(project) = project {
            for unit in &self.units {
                let cpp = tree.add_child(
                    project,
                    TreeNode::new(unit.cpp.clone())
                        .key(unit.cpp_key.clone())
                        .image(icon::CPP)
                        .bold(unit.modified),
                );
                if let Some(cpp) = cpp {
                    tree.add_child(
                        cpp,
                        TreeNode::new(unit.header.clone())
                            .key(unit.header_key.clone())
                            .image(icon::HEADER)
                            .bold(unit.modified),
                    );
                    if !unit.form.is_empty() {
                        tree.add_child(
                            cpp,
                            TreeNode::new(unit.form.clone())
                                .key(unit.form_key.clone())
                                .image(icon::FORM)
                                .selected_image(icon::OBJECT),
                        );
                    }
                    tree.expand(cpp);
                }
            }
            for file in &self.files {
                tree.add_child(
                    project,
                    TreeNode::new(file.name.clone())
                        .key(file.key.clone())
                        .image(if file.form {
                            icon::FORM
                        } else if file.name.ends_with(".h") {
                            icon::HEADER
                        } else {
                            icon::CPP
                        })
                        .bold(file.modified),
                );
            }
        }
        tree.expand(group);
        if let Some(project) = project {
            tree.expand(project);
        }
        let selected = self
            .selected
            .as_deref()
            .and_then(|key| tree.find(key))
            .or_else(|| tree.find("project"));
        tree.set_selected(selected);
    }

    pub fn unit(&self, key: &str) -> Option<&ProjectUnit> {
        self.units
            .iter()
            .find(|unit| unit.cpp_key == key || unit.header_key == key || unit.form_key == key)
    }

    pub fn unit_mut(&mut self, key: &str) -> Option<&mut ProjectUnit> {
        self.units
            .iter_mut()
            .find(|unit| unit.cpp_key == key || unit.header_key == key || unit.form_key == key)
    }

    pub fn file(&self, key: &str) -> Option<&ProjectFile> {
        self.files.iter().find(|file| file.key == key)
    }

    pub fn file_mut(&mut self, key: &str) -> Option<&mut ProjectFile> {
        self.files.iter_mut().find(|file| file.key == key)
    }

    pub fn kind(&self, key: &str) -> Option<EntryKind> {
        match key {
            "group" => Some(EntryKind::Group),
            "project" => Some(EntryKind::Project),
            _ => {
                if let Some(unit) = self.unit(key) {
                    return Some(if unit.cpp_key == key {
                        EntryKind::Unit
                    } else if unit.header_key == key {
                        EntryKind::Header
                    } else {
                        EntryKind::Form
                    });
                }
                self.file(key).map(|_| EntryKind::File)
            }
        }
    }

    /// Adds a unit created by New Items.
    pub fn add_unit(&mut self, unit: ProjectUnit) {
        self.selected = Some(unit.cpp_key.clone());
        self.units.push(unit);
    }

    /// Adds a loose file and selects it.
    pub fn add_file(&mut self, file: ProjectFile) -> String {
        self.selected = Some(file.key.clone());
        let key = file.key.clone();
        self.files.push(file);
        key
    }

    /// Removes a unit or file by any of its keys. Returns the removed unit or file name.
    pub fn remove(&mut self, key: &str) -> Option<String> {
        if let Some(unit) = self
            .units
            .iter()
            .position(|unit| unit.cpp_key == key || unit.header_key == key || unit.form_key == key)
        {
            let unit = self.units.remove(unit);
            self.selected = Some("project".to_owned());
            return Some(unit.cpp);
        }
        if let Some(file) = self.files.iter().position(|file| file.key == key) {
            let file = self.files.remove(file);
            self.selected = Some("project".to_owned());
            return Some(file.name);
        }
        None
    }

    /// Renames a unit's .cpp, .h or form (or a loose file) and keeps its path in step.
    /// Returns the replaced and new names, for the .cpp's `#include` edit.
    pub fn rename(&mut self, key: &str, new: &str) -> Option<(String, String)> {
        if let Some(unit) = self.unit_mut(key) {
            let old = if unit.cpp_key == key {
                std::mem::replace(&mut unit.cpp, new.to_owned())
            } else if unit.header_key == key {
                std::mem::replace(&mut unit.header, new.to_owned())
            } else {
                std::mem::replace(&mut unit.form, new.to_owned())
            };
            let dir = unit
                .path
                .rsplit_once('/')
                .map(|(dir, _)| dir)
                .unwrap_or("/Documents/Projects");
            unit.path = format!("{dir}/{}", unit.cpp);
            return Some((old, new.to_owned()));
        }
        if let Some(file) = self.file_mut(key) {
            let old = std::mem::replace(&mut file.name, new.to_owned());
            file.path = file
                .path
                .rsplit_once('/')
                .map(|(dir, _)| format!("{dir}/{new}"))
                .unwrap_or_else(|| new.to_owned());
            return Some((old, new.to_owned()));
        }
        None
    }

    /// Every removable entry, for the Remove From Project dialog.
    pub fn removable(&self) -> Vec<RemoveRow> {
        let mut rows: Vec<RemoveRow> = self
            .units
            .iter()
            .map(|unit| RemoveRow {
                key: unit.cpp_key.clone(),
                unit: unit.cpp.clone(),
                form: unit.form.clone(),
                path: unit.path.clone(),
            })
            .collect();
        rows.extend(self.files.iter().map(|file| RemoveRow {
            key: file.key.clone(),
            unit: file.name.clone(),
            form: if file.form {
                file.name.clone()
            } else {
                String::new()
            },
            path: file.path.clone(),
        }));
        rows
    }
}

/// A row of the Remove From Project dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoveRow {
    pub key: String,
    pub unit: String,
    pub form: String,
    pub path: String,
}

/// The CB5-style Remove From Project dialog: Unit/Form/Path columns and multi-select.
pub struct RemoveDialog {
    form: FormId,
    list: Handle<ListView<Msg>>,
    rows: Vec<RemoveRow>,
}

impl RemoveDialog {
    pub fn show(ui: &mut Ui<Msg>, owner: FormId, model: &ProjectModel) -> Self {
        let rows = model.removable();
        let mut form = ui
            .form()
            .caption("Remove From Project")
            .size(470, 260)
            .border(bevel::BorderStyle::Dialog)
            .modal(owner)
            .centered()
            .on_result(Msg::RemoveResult);
        form.add(Label::new("Select the files to remove from the project:").bounds(10, 8, 300, 15));
        let items: Vec<ListItem> = rows
            .iter()
            .map(|row| {
                ListItem::new(row.unit.clone())
                    .subitem(row.form.clone())
                    .subitem(row.path.clone())
            })
            .collect();
        let list = form.add(
            ListView::new()
                .multi_select(true)
                .row_select(true)
                .column(Column::new("Unit").with_width(140))
                .column(Column::new("Form").with_width(110))
                .column(Column::new("Path").with_width(280))
                .items(items)
                .bounds(10, 28, 450, 184)
                .on_change(|_| Msg::Status("Remove From Project")),
        );
        form.add(
            Button::new("OK")
                .default(true)
                .modal_result(ModalResult::Ok)
                .bounds(286, 222, 80, 25),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .modal_result(ModalResult::Cancel)
                .bounds(374, 222, 80, 25),
        );
        let form = form.id();
        if !rows.is_empty() {
            ui[list].set_selected(Some(0));
        }
        ui.focus(list);
        Self { form, list, rows }
    }

    pub fn form(&self) -> FormId {
        self.form
    }

    #[allow(dead_code)]
    pub fn rows(&self) -> &[RemoveRow] {
        &self.rows
    }

    #[allow(dead_code)]
    pub fn list(&self) -> Handle<ListView<Msg>> {
        self.list
    }

    /// The model keys of the selected rows.
    pub fn selected_keys(&self, ui: &Ui<Msg>) -> Vec<String> {
        ui[self.list]
            .selected_rows()
            .into_iter()
            .filter_map(|row| self.rows.get(row).map(|row| row.key.clone()))
            .collect()
    }
}

/// What a Project Manager context-menu command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectCommand {
    Add,
    RemoveDialog,
    Save,
    Options,
    Compile,
    Make,
    Build,
    Open,
    Remove,
    SaveAs,
    Rename,
}

impl ProjectCommand {
    pub fn label(self) -> &'static str {
        match self {
            Self::Add => "Add...",
            Self::RemoveDialog => "Remove File...",
            Self::Save => "Save",
            Self::Options => "Options...",
            Self::Compile => "Compile",
            Self::Make => "Make",
            Self::Build => "Build",
            Self::Open => "Open",
            Self::Remove => "Remove From Project",
            Self::SaveAs => "Save As...",
            Self::Rename => "Rename",
        }
    }
}

//! Bevel Workbench's Macro Explorer: the Macros → MyMacros → Module1 tree, its context menu,
//! and the demo macros that write to the Output window when run.
//!
//! The macros are sample data, not a scripting engine. A run announces itself in Output; the
//! tree's New Module, New Macro Project, Rename and Delete commands change only the model.

use bevel::{
    DockHost, DockPanel, DockSide, FormBuilder, FormId, Handle, ImageList, Menu, MenuItem, NodeId,
    Point, TreeNode, TreeView, Ui,
};

use crate::Msg;

/// A user action in the Macro Explorer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Select(Option<NodeId>),
    Activate,
    Renamed(NodeId, String),
    Command(Command, String),
}

/// A Macro Explorer context-menu command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Run,
    Edit,
    Rename,
    Delete,
    NewModule,
    NewMacroProject,
}

/// One runnable demo macro.
struct MacroDef {
    key: &'static str,
    name: &'static str,
    lines: &'static [&'static str],
}

const MACROS: &[MacroDef] = &[
    MacroDef {
        key: "macro:RecordingModule",
        name: "RecordingModule",
        lines: &[
            "Macro RecordingModule: recorder started.",
            "Macro RecordingModule: 4 commands recorded.",
        ],
    },
    MacroDef {
        key: "macro:VSDebugger.ToggleBreakpoint",
        name: "VSDebugger.ToggleBreakpoint",
        lines: &["Macro VSDebugger.ToggleBreakpoint: breakpoint toggled at Form1.cs line 28."],
    },
    MacroDef {
        key: "macro:VSDebugger.PrintCallStack",
        name: "VSDebugger.PrintCallStack",
        lines: &[
            "Macro VSDebugger.PrintCallStack: Form1.InitializeComponent line 28",
            "Macro VSDebugger.PrintCallStack: Form1.Form1 line 17",
        ],
    },
    MacroDef {
        key: "macro:Utilities.InsertDate",
        name: "Utilities.InsertDate",
        lines: &["Macro Utilities.InsertDate: inserted 14 December 2002."],
    },
    MacroDef {
        key: "macro:Utilities.CleanUp",
        name: "Utilities.CleanUp",
        lines: &["Macro Utilities.CleanUp: whitespace removed from 3 lines."],
    },
];

/// The Macro Explorer tree.
pub struct MacroExplorer {
    pub panel: Handle<DockPanel>,
    pub tree: Handle<TreeView<Msg>>,
    next_module: usize,
    next_project: usize,
}

impl MacroExplorer {
    /// Adds the Macro Explorer as a right-zone tool tab.
    pub fn build(
        form: &mut FormBuilder<'_, Msg>,
        outer: Handle<DockHost<Msg>>,
        images: ImageList,
    ) -> Self {
        let tree = form.ui().dock_tool(
            outer,
            DockPanel::new("Macro Explorer").id("macros"),
            DockSide::Right,
            TreeView::new()
                .with_images(images)
                .editable_labels(true)
                .on_change(|node| Msg::Macro(Event::Select(node)))
                .on_activate(|_| Msg::Macro(Event::Activate))
                .on_label_edit(|node, text| Msg::Macro(Event::Renamed(node, text))),
        );
        let mut explorer = Self {
            panel: tree.0,
            tree: tree.1,
            next_module: 2,
            next_project: 2,
        };
        explorer.populate(form.ui());
        explorer
    }

    /// Rebuilds the default tree.
    fn populate(&mut self, ui: &mut Ui<Msg>) {
        ui[self.tree].clear();
        let macros = ui[self.tree].add_root(
            TreeNode::new("Macros")
                .key("macros")
                .image(crate::icon::MENU),
        );
        let project = ui[self.tree]
            .add_child(
                macros,
                TreeNode::new("MyMacros")
                    .key("project:MyMacros")
                    .image(crate::icon::PROJECT),
            )
            .expect("the Macros root accepts a child");
        let module = ui[self.tree]
            .add_child(
                project,
                TreeNode::new("Module1")
                    .key("module:Module1")
                    .image(crate::icon::CS),
            )
            .expect("the project accepts a module");
        ui[self.tree].add_child(
            module,
            TreeNode::new("RecordingModule")
                .key("macro:RecordingModule")
                .image(crate::icon::CODE),
        );
        let samples = ui[self.tree]
            .add_child(
                module,
                TreeNode::new("Samples")
                    .key("folder:Samples")
                    .image(crate::icon::FOLDER),
            )
            .expect("the module accepts a folder");
        for (folder, image, entries) in [
            (
                "VSDebugger",
                crate::icon::START,
                ["VSDebugger.ToggleBreakpoint", "VSDebugger.PrintCallStack"],
            ),
            (
                "Utilities",
                crate::icon::PROPERTIES,
                ["Utilities.InsertDate", "Utilities.CleanUp"],
            ),
        ] {
            let node = ui[self.tree]
                .add_child(
                    samples,
                    TreeNode::new(folder)
                        .key(format!("folder:{folder}"))
                        .image(image),
                )
                .expect("the samples folder accepts a child");
            for name in entries {
                ui[self.tree].add_child(
                    node,
                    TreeNode::new(name.rsplit('.').next().unwrap_or(name))
                        .key(format!("macro:{name}"))
                        .image(crate::icon::CODE),
                );
            }
        }
        ui[self.tree].expand(macros);
        ui[self.tree].expand(project);
        ui[self.tree].expand(module);
    }

    /// The macro key at a node, if it is a macro leaf.
    pub fn macro_key<'a>(&self, ui: &'a Ui<Msg>, node: NodeId) -> Option<&'a str> {
        ui[self.tree]
            .key(node)
            .filter(|key| key.starts_with("macro:"))
    }

    /// Runs the macro under `node` and returns the lines for the Output window.
    pub fn run(&self, ui: &Ui<Msg>, node: NodeId) -> Option<Vec<String>> {
        let key = self.macro_key(ui, node)?;
        MACROS.iter().find(|item| item.key == key).map(|item| {
            let mut lines: Vec<String> = item.lines.iter().map(|line| (*line).to_owned()).collect();
            lines.push(format!("Macro {} completed.", item.name));
            lines
        })
    }

    /// Runs the macro with `key`, for the context-menu command.
    pub fn run_key(&self, ui: &Ui<Msg>, key: &str) -> Option<Vec<String>> {
        let node = ui[self.tree].find(key)?;
        self.run(ui, node)
    }

    /// Shows the Macro Explorer's context menu at a form-client point, if it is over the tree.
    pub fn context_menu(&mut self, ui: &mut Ui<Msg>, form: FormId, point: Point) -> bool {
        let (Some(rect), Some(origin)) = (ui.widget_rect(self.tree), ui.form_client_origin(form))
        else {
            return false;
        };
        let rect = rect.translate(Point::new(-origin.x, -origin.y));
        if !rect.contains(point) {
            return false;
        }
        let local = Point::new(point.x - rect.x, point.y - rect.y);
        let font = ui.font().cloned();
        let metrics = ui.theme_metrics();
        let node = ui[self.tree].hit_test(local, font.as_ref(), &metrics);
        if let Some(node) = node {
            ui[self.tree].set_selected(Some(node));
        }
        let key = node
            .and_then(|node| ui[self.tree].key(node).map(str::to_owned))
            .unwrap_or_default();
        let is_macro = key.starts_with("macro:");
        let item = |caption: &str, command: Command, enabled: bool| {
            let mut item =
                MenuItem::new(caption).on_click(Msg::Macro(Event::Command(command, key.clone())));
            if !enabled {
                item = item.enabled(false);
            }
            item
        };
        let menu = Menu::new()
            .item(item("&Run", Command::Run, is_macro))
            .item(item("&Edit", Command::Edit, is_macro))
            .item(item("&Rename", Command::Rename, !key.is_empty()))
            .item(item("&Delete", Command::Delete, !key.is_empty()))
            .separator()
            .item(item("New &Module...", Command::NewModule, true))
            .item(item(
                "New Macro &Project...",
                Command::NewMacroProject,
                true,
            ));
        ui.popup_menu(form, menu, point);
        true
    }

    /// Applies a context-menu command and returns a status line.
    pub fn command(&mut self, ui: &mut Ui<Msg>, command: Command, key: &str) -> Option<String> {
        match command {
            Command::Run => None,
            Command::Edit => Some(format!("Macro {key}: the editor is not modelled")),
            Command::Rename => {
                let node = ui[self.tree].find(key)?;
                if ui[self.tree].begin_edit(node) {
                    Some(format!("Renaming {key}"))
                } else {
                    None
                }
            }
            Command::Delete => {
                let node = ui[self.tree].find(key)?;
                let parent = ui[self.tree].parent(node);
                ui[self.tree].remove(node);
                if let Some(parent) = parent {
                    ui[self.tree].set_selected(Some(parent));
                }
                Some(format!("Deleted {key}"))
            }
            Command::NewModule => {
                let project = ui[self.tree].find("project:MyMacros")?;
                let name = format!("Module{}", self.next_module);
                self.next_module += 1;
                let node = ui[self.tree].add_child(
                    project,
                    TreeNode::new(name.clone())
                        .key(format!("module:{name}"))
                        .image(crate::icon::CS),
                )?;
                ui[self.tree].expand(project);
                ui[self.tree].set_selected(Some(node));
                Some(format!("New module {name}"))
            }
            Command::NewMacroProject => {
                let name = format!("MacroProject{}", self.next_project);
                self.next_project += 1;
                let root = ui[self.tree]
                    .find("macros")
                    .or_else(|| ui[self.tree].roots().first().copied())?;
                let node = ui[self.tree].add_child(
                    root,
                    TreeNode::new(name.clone())
                        .key(format!("project:{name}"))
                        .image(crate::icon::PROJECT),
                )?;
                ui[self.tree].expand(root);
                ui[self.tree].set_selected(Some(node));
                Some(format!("New macro project {name}"))
            }
        }
    }

    /// Renames the node's caption from an in-place edit.
    pub fn renamed(&mut self, ui: &mut Ui<Msg>, node: NodeId, text: &str) {
        let text = text.trim();
        if !text.is_empty() {
            ui[self.tree].set_caption(node, text);
        }
    }
}

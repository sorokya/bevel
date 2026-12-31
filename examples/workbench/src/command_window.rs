//! Bevel Workbench's Command Window: a Memo-based console with a `>` prompt, command
//! completion, aliases, an Immediate mode and history recall.
//!
//! The window owns only its text and mode; a command that should act on the IDE is returned
//! to the app as an [`Action`], and the app runs it against the real menu handlers. Immediate
//! expressions use the same shared evaluator as QuickWatch and the Watch window.

use bevel::{
    Align, CompletionContext, CompletionItem, CompletionKind, CompletionStyle, DockHost, DockPanel,
    DockSide, Font, FormBuilder, Handle, Memo, ScrollBars, Ui,
};

use crate::{Msg, debug, eval};

/// A user action in the Command Window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The user edited the memo.
    Changed(String),
    /// Enter: run the line after the prompt.
    Submit,
    /// Up (back) or Down (forward) in the command history.
    Recall(bool),
}

/// A command that runs an existing Workbench action.
#[derive(Debug, Clone)]
pub enum Action {
    /// Show a dock pane without toggling it.
    ShowPane(&'static str),
    /// Deliver an existing app message, exactly as a menu item would.
    Run(Msg),
}

/// Command or Immediate mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Command,
    Immediate,
}

impl Mode {
    /// The pane caption VS.NET gives the window.
    pub fn caption(self) -> &'static str {
        match self {
            Self::Command => "Command Window",
            Self::Immediate => "Command Window - Immediate",
        }
    }
}

/// The command names VS.NET 2002 offers. The demo runs the ones it can map to real
/// Workbench actions and reports the rest as unavailable.
const COMMANDS: &[&str] = &[
    "File.AddExistingItem",
    "File.AddExistingProject",
    "File.AddNewItem",
    "File.AddNewProject",
    "File.Close",
    "File.CloseSolution",
    "File.Exit",
    "File.NewFile",
    "File.NewProject",
    "File.OpenFile",
    "File.OpenProject",
    "File.Print",
    "File.SaveAll",
    "File.SaveSelectedItems",
    "File.SaveSelectedItemsAs",
    "Edit.Delete",
    "Edit.Find",
    "Edit.FindInFiles",
    "Edit.FindSymbol",
    "Edit.GoTo",
    "Edit.Redo",
    "Edit.Replace",
    "Edit.SelectAll",
    "Edit.Undo",
    "View.ClassView",
    "View.CommandWindow",
    "View.FindResults",
    "View.MacroExplorer",
    "View.ObjectBrowser",
    "View.Output",
    "View.PropertiesWindow",
    "View.ServerExplorer",
    "View.SolutionExplorer",
    "View.TaskList",
    "View.Toolbox",
    "Project.AddClass",
    "Project.AddNewItem",
    "Project.AddReference",
    "Project.AddWebReference",
    "Project.Properties",
    "Project.SetAsStartupProject",
    "Project.ShowAllFiles",
    "Build.BuildSelection",
    "Build.BuildSolution",
    "Build.CancelBuild",
    "Build.CleanSolution",
    "Build.ConfigurationManager",
    "Build.RebuildSolution",
    "Debug.BreakAll",
    "Debug.QuickWatch",
    "Debug.Restart",
    "Debug.Start",
    "Debug.StartWithoutDebugging",
    "Debug.StepInto",
    "Debug.StepOut",
    "Debug.StepOver",
    "Debug.StopDebugging",
    "Debug.ToggleBreakpoint",
    "Debug.Windows.Disassembly",
    "Debug.Windows.Memory",
    "Debug.Windows.Registers",
    "Tools.CustomizeToolbox",
    "Tools.DebugProcesses",
    "Tools.ExternalTools",
    "Tools.IntroduceErrors",
    "Tools.Options",
    "Window.CloseAllDocuments",
    "Window.NextDocumentWindow",
    "Window.PreviousDocumentWindow",
    "Window.ResetLayout",
    "Help.About",
    "Help.Contents",
    "Help.Index",
    "Help.Search",
];

/// Typed shortcuts that are not commands of their own.
const ALIASES: &[&str] = &["bld", "of", "immed", ">cmd", "?"];

/// What the Command Window shows and its command history.
pub struct CommandWindow {
    pub panel: Handle<DockPanel>,
    pub memo: Handle<Memo<Msg>>,
    pub mode: Mode,
    pub history: Vec<String>,
    /// Every finished display line; the prompt is the editable line after them.
    pub lines: Vec<String>,
    history_at: Option<usize>,
    draft: String,
    /// The last accepted memo text, restored when an edit reaches beyond the prompt line.
    last_text: String,
}

impl CommandWindow {
    /// Adds the Command Window as a bottom tool tab, beside Output and the debug panes.
    pub fn build(
        form: &mut FormBuilder<'_, Msg>,
        outer: Handle<DockHost<Msg>>,
        mono: Option<&Font>,
    ) -> Self {
        let mut memo = Memo::new("> ")
            .align(Align::Client)
            .word_wrap(false)
            .with_scroll_bars(ScrollBars::Vertical)
            .want_tab(false)
            .completion_style(CompletionStyle::IntelliSense)
            .completion_rows(8)
            .completion_source(complete)
            .auto_completion(true)
            .completion_enter(false)
            .on_key(|event| {
                if event.modifiers.ctrl || event.modifiers.alt || event.modifiers.logo {
                    return None;
                }
                match event.key {
                    bevel::Key::Enter => Some(Msg::Command(Event::Submit)),
                    bevel::Key::Up => Some(Msg::Command(Event::Recall(false))),
                    bevel::Key::Down => Some(Msg::Command(Event::Recall(true))),
                    _ => None,
                }
            })
            .on_change(|text| Msg::Command(Event::Changed(text)));
        if let Some(font) = mono {
            memo = memo.font(font.clone()).font_size(10);
        }
        let (panel, memo) = form.ui().dock_tool(
            outer,
            DockPanel::new("Command Window").id("command"),
            DockSide::Bottom,
            memo,
        );
        form.ui()[memo].set_caret(2);
        Self {
            panel,
            memo,
            mode: Mode::Command,
            history: Vec::new(),
            lines: Vec::new(),
            history_at: None,
            draft: String::new(),
            last_text: "> ".to_owned(),
        }
    }

    /// The immutable prefix of the memo text: every finished line and its break.
    fn frozen(&self) -> String {
        if self.lines.is_empty() {
            String::new()
        } else {
            format!("{}\n", self.lines.join("\n"))
        }
    }

    fn prompt(&self) -> &'static str {
        "> "
    }

    /// The current text the prompt owns, read from the memo.
    pub fn input(&self, ui: &Ui<Msg>) -> String {
        let text = ui[self.memo].text();
        text.strip_prefix(&self.frozen())
            .and_then(|rest| rest.strip_prefix(self.prompt()))
            .unwrap_or("")
            .to_owned()
    }

    /// Replaces the memo text with the finished lines and a fresh prompt, caret at the end.
    fn refresh(&mut self, ui: &mut Ui<Msg>) {
        let text = format!("{}{}", self.frozen(), self.prompt());
        ui[self.memo].set_text(text.clone());
        ui[self.memo].set_caret(text.len());
        self.last_text = text;
        self.history_at = None;
        self.draft.clear();
    }

    /// Enforces that only the last line is editable: any edit that changes a finished line,
    /// the prompt or adds a line break is undone.
    pub fn changed(&mut self, ui: &mut Ui<Msg>, text: String) {
        let frozen = self.frozen();
        let rest = text.strip_prefix(&frozen);
        let valid = rest.is_some_and(|rest| {
            rest.starts_with(self.prompt()) && !rest[self.prompt().len()..].contains('\n')
        });
        if valid {
            self.last_text = text;
        } else {
            ui[self.memo].set_text(self.last_text.clone());
            ui[self.memo].set_caret(self.last_text.len());
        }
    }

    /// Up/Down recall from the submitted history, keeping the unfinished line as a draft.
    pub fn recall(&mut self, ui: &mut Ui<Msg>, forward: bool) {
        if self.history.is_empty() {
            return;
        }
        let at = match (self.history_at, forward) {
            (None, true) => return,
            (None, false) => {
                self.draft = self.input(ui);
                self.history.len() - 1
            }
            (Some(0), false) => 0,
            (Some(index), false) => index - 1,
            (Some(index), true) if index + 1 < self.history.len() => index + 1,
            (Some(_), true) => {
                self.history_at = None;
                let text = format!("{}{}{}", self.frozen(), self.prompt(), self.draft);
                ui[self.memo].set_text(text.clone());
                ui[self.memo].set_caret(text.len());
                self.last_text = text;
                return;
            }
        };
        self.history_at = Some(at);
        let input = self.history[at].clone();
        let text = format!("{}{}{}", self.frozen(), self.prompt(), input);
        ui[self.memo].set_text(text.clone());
        ui[self.memo].set_caret(text.len());
        self.last_text = text;
    }

    /// Enter: keep the typed line, run it, print any result and start a new prompt.
    pub fn submit(&mut self, ui: &mut Ui<Msg>, debugger: &debug::Debugger) -> Option<Action> {
        let input = self.input(ui).trim_end().to_owned();
        if input.is_empty() {
            self.lines.push(self.prompt().to_owned());
            self.refresh(ui);
            return None;
        }
        self.lines
            .push(format!("{}{}", self.prompt(), input.trim_end()));
        if self.history.last() != Some(&input) {
            self.history.push(input.clone());
        }
        let action = self.run(&input, debugger);
        self.refresh(ui);
        ui.focus(self.memo);
        ui[self.panel].set_caption(self.mode.caption());
        action
    }

    /// Runs one input line. Mode switches and Immediate evaluation finish here; IDE commands
    /// return an [`Action`] for the app.
    fn run(&mut self, input: &str, debugger: &debug::Debugger) -> Option<Action> {
        let trimmed = input.trim();
        if trimmed.eq_ignore_ascii_case("immed") {
            self.mode = Mode::Immediate;
            return None;
        }
        if trimmed.eq_ignore_ascii_case(">cmd") {
            self.mode = Mode::Command;
            return None;
        }
        if let Some(expression) = trimmed.strip_prefix('?') {
            let expression = expression.trim();
            if expression.is_empty() {
                self.lines
                    .push("? <expression> evaluates an expression.".to_owned());
            } else if debugger.is_stopped() {
                match debugger.eval_context().evaluate(expression) {
                    Ok(value) => self.lines.push(value.display(eval::Dialect::CSharp)),
                    Err(error) => self.lines.push(error.to_string()),
                }
            } else {
                self.lines
                    .push("The program is not being debugged.".to_owned());
            }
            return None;
        }
        let (name, _arguments) = match trimmed.find(char::is_whitespace) {
            Some(index) => (&trimmed[..index], trimmed[index..].trim()),
            None => (trimmed, ""),
        };
        let canonical = if name.eq_ignore_ascii_case("bld") {
            "Build.BuildSolution"
        } else if name.eq_ignore_ascii_case("of") {
            "File.OpenFile"
        } else {
            name
        };
        if !COMMANDS
            .iter()
            .any(|command| command.eq_ignore_ascii_case(canonical))
        {
            self.lines.push(format!("Command \"{name}\" is not valid."));
            return None;
        }
        let action = command_action(canonical);
        if action.is_none() {
            self.lines
                .push(format!("Command \"{name}\" is not available."));
        }
        action
    }
}

/// The Command Window's completion candidates. The list shows command names only, in the
/// order VS.NET groups them; after a dot it shows the members that follow the receiver.
pub fn complete(context: &CompletionContext<'_>) -> Vec<CompletionItem> {
    let prefix = context.prefix.to_ascii_lowercase();
    let mut items = Vec::new();
    for name in COMMANDS.iter().chain(ALIASES) {
        let text = match context.receiver {
            Some(receiver) => {
                let head = format!("{receiver}.");
                if !name
                    .to_ascii_lowercase()
                    .starts_with(&head.to_ascii_lowercase())
                {
                    continue;
                }
                &name[head.len()..]
            }
            None => *name,
        };
        if text.to_ascii_lowercase().starts_with(&prefix) {
            items.push(CompletionItem::new(text, CompletionKind::Method));
        }
    }
    items
}

/// The app action behind a command name, or `None` when the demo does not implement it.
fn command_action(name: &str) -> Option<Action> {
    let message = match name {
        "File.Close" => Msg::Status("Close"),
        "File.CloseSolution" => Msg::CloseAllDocuments,
        "File.Exit" => Msg::Exit,
        "File.NewFile" => Msg::NewFile,
        "File.NewProject" => Msg::NewProject,
        "File.OpenFile" => Msg::ShowOpen,
        "File.OpenProject" => Msg::OpenProject,
        "File.SaveAll" => Msg::SaveAll,
        "File.SaveSelectedItems" => Msg::Save,
        "File.SaveSelectedItemsAs" => Msg::ShowSaveAs,
        "Edit.Delete" => Msg::DeleteSelection,
        "Edit.Find" => Msg::ShowFind,
        "Edit.FindInFiles" => Msg::ShowFindInFiles,
        "Edit.FindSymbol" => Msg::ShowFindSymbol,
        "Edit.GoTo" => Msg::Status("Go To"),
        "Edit.Redo" => Msg::Redo,
        "Edit.Replace" => Msg::ShowReplace,
        "Edit.SelectAll" => Msg::Status("Select All"),
        "Edit.Undo" => Msg::Undo,
        "View.ClassView" => return Some(Action::ShowPane("class")),
        "View.CommandWindow" => Msg::ShowCommandWindow,
        "View.FindResults" => return Some(Action::ShowPane("find")),
        "View.MacroExplorer" => Msg::ShowMacroExplorer,
        "View.ObjectBrowser" => Msg::ShowObjectBrowser,
        "View.Output" => return Some(Action::ShowPane("output")),
        "View.PropertiesWindow" => return Some(Action::ShowPane("properties")),
        "View.ServerExplorer" => return Some(Action::ShowPane("server")),
        "View.SolutionExplorer" => return Some(Action::ShowPane("solution")),
        "View.TaskList" => return Some(Action::ShowPane("task")),
        "View.Toolbox" => return Some(Action::ShowPane("toolbox")),
        "Project.AddClass" => Msg::Status("Add Class"),
        "Project.AddNewItem" => Msg::Status("Add New Item"),
        "Project.AddReference" => Msg::Status("Add Reference"),
        "Project.AddWebReference" => Msg::Status("Add Web Reference"),
        "Project.Properties" => Msg::Status("Project Properties"),
        "Project.SetAsStartupProject" => Msg::Status("Set as StartUp Project"),
        "Project.ShowAllFiles" => Msg::ShowAllFiles,
        "Build.BuildSelection" => Msg::BuildSolution,
        "Build.BuildSolution" => Msg::BuildSolution,
        "Build.CancelBuild" => Msg::Status("Cancel Build"),
        "Build.CleanSolution" => Msg::Status("Clean Solution"),
        "Build.ConfigurationManager" => Msg::Status("Configuration Manager"),
        "Build.RebuildSolution" => Msg::BuildSolution,
        "Debug.BreakAll" => Msg::BreakAll,
        "Debug.QuickWatch" => Msg::ShowQuickWatch,
        "Debug.Restart" => Msg::RestartDebugging,
        "Debug.Start" => Msg::StartDebugging,
        "Debug.StartWithoutDebugging" => Msg::Status("Start Without Debugging"),
        "Debug.StepInto" => Msg::StepInto,
        "Debug.StepOut" => Msg::StepOut,
        "Debug.StepOver" => Msg::StepOver,
        "Debug.StopDebugging" => Msg::StopDebugging,
        "Debug.ToggleBreakpoint" => Msg::ToggleBreakpoint,
        "Debug.Windows.Disassembly" => Msg::ShowDisassembly,
        "Debug.Windows.Memory" => Msg::ShowMemory,
        "Debug.Windows.Registers" => Msg::ShowRegisters,
        "Tools.CustomizeToolbox" => Msg::Status("Customize Toolbox"),
        "Tools.DebugProcesses" => Msg::Status("Debug Processes"),
        "Tools.ExternalTools" => Msg::Status("External Tools"),
        "Tools.IntroduceErrors" => Msg::IntroduceErrors,
        "Tools.Options" => Msg::ShowOptions,
        "Window.CloseAllDocuments" => Msg::CloseAllDocuments,
        "Window.NextDocumentWindow" => Msg::NextDocument,
        "Window.PreviousDocumentWindow" => Msg::PreviousDocument,
        "Window.ResetLayout" => Msg::ResetLayout,
        "Help.About" => Msg::About,
        "Help.Contents" => Msg::Status("Help Contents"),
        "Help.Index" => Msg::Status("Help Index"),
        "Help.Search" => Msg::Status("Help Search"),
        _ => return None,
    };
    Some(Action::Run(message))
}

impl CommandWindow {
    /// Uses the active theme's UI face for the command list while the console keeps its
    /// fixed-pitch text.
    pub fn apply_ui_font(&mut self, ui: &mut Ui<Msg>) {
        let font = ui.font_for(bevel::TextRole::Ui).cloned();
        let size = ui
            .theme()
            .map(|theme| theme.fonts().ui.point_size.max(1) as u16)
            .unwrap_or(8);
        ui[self.memo].set_completion_font(font.map(|font| (font, size)));
    }
}

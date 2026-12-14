//! The program Bevel Workbench pretends to debug: a fixed script of source lines, each with
//! the locals and call stack a 2002 IDE's debug windows would show, plus breakpoints and the
//! run state.
//!
//! This is a simulation, not an interpreter. It exists so the debug windows, the gutter marks,
//! the line colours, the keys, the debug toolbar and the caption are driven by a real model
//! and update as the user steps. Script lines are zero-based indices into `CODE_SOURCE`.

use bevel::{Color, Image, MarkId};

use crate::eval;

/// One stopped point in the simulated run.
#[derive(Debug, Clone, Copy)]
pub struct Step {
    /// Zero-based line in `Form1.cs`.
    pub line: usize,
    /// `(name, value)` pairs, as Locals and Autos show them.
    pub locals: &'static [(&'static str, &'static str)],
    /// `(function, zero-based line)` frames, innermost first.
    pub stack: &'static [(&'static str, usize)],
}

/// The whole script, in the order the VS.NET keys step through it.
pub const STEPS: &[Step] = &[
    Step {
        line: 17,
        locals: &[("this", "{Form1}")],
        stack: &[("Form1.Form1", 17)],
    },
    Step {
        line: 22,
        locals: &[("this", "{Form1}"), ("button1", "null")],
        stack: &[("Form1.InitializeComponent", 22), ("Form1.Form1", 22)],
    },
    Step {
        line: 23,
        locals: &[("this", "{Form1}"), ("label1", "null")],
        stack: &[("Form1.InitializeComponent", 23), ("Form1.Form1", 23)],
    },
    Step {
        line: 24,
        locals: &[("this", "{Form1}"), ("textBox1", "null")],
        stack: &[("Form1.InitializeComponent", 24), ("Form1.Form1", 24)],
    },
    Step {
        line: 25,
        locals: &[("this", "{Form1}"), ("checkBox1", "null")],
        stack: &[("Form1.InitializeComponent", 25), ("Form1.Form1", 25)],
    },
    Step {
        line: 26,
        locals: &[("this", "{Form1}"), ("components", "{Container}")],
        stack: &[("Form1.InitializeComponent", 26), ("Form1.Form1", 26)],
    },
    Step {
        line: 28,
        locals: &[
            ("this.button1", "{Button}"),
            ("this.button1.Location", "{X=24,Y=24}"),
        ],
        stack: &[("Form1.InitializeComponent", 28), ("Form1.Form1", 28)],
    },
    Step {
        line: 29,
        locals: &[
            ("this.button1.Name", "\"button1\""),
            ("this.button1.Text", "\"\""),
        ],
        stack: &[("Form1.InitializeComponent", 29), ("Form1.Form1", 29)],
    },
    Step {
        line: 30,
        locals: &[
            ("this.button1.Size", "{Width=120, Height=27}"),
            ("this.button1.Text", "\"\""),
        ],
        stack: &[("Form1.InitializeComponent", 30), ("Form1.Form1", 30)],
    },
    Step {
        line: 31,
        locals: &[
            ("this.button1.Text", "\"button1\""),
            ("this.button1.Name", "\"button1\""),
        ],
        stack: &[("Form1.InitializeComponent", 31), ("Form1.Form1", 31)],
    },
    Step {
        line: 32,
        locals: &[
            ("this.button1.Click", "{System.EventHandler}"),
            ("this.button1.Text", "\"button1\""),
        ],
        stack: &[("Form1.InitializeComponent", 32), ("Form1.Form1", 32)],
    },
    Step {
        line: 39,
        locals: &[
            ("this.ClientSize", "{Width=460, Height=300}"),
            ("this.Text", "\"\""),
        ],
        stack: &[("Form1.InitializeComponent", 39), ("Form1.Form1", 39)],
    },
    Step {
        line: 43,
        locals: &[
            ("this.Controls", "{ControlCollection}"),
            ("this.Text", "\"\""),
        ],
        stack: &[("Form1.InitializeComponent", 43), ("Form1.Form1", 43)],
    },
    Step {
        line: 44,
        locals: &[("this.Text", "\"Form1\""), ("this.Name", "\"Form1\"")],
        stack: &[("Form1.InitializeComponent", 44), ("Form1.Form1", 44)],
    },
    Step {
        line: 49,
        locals: &[
            ("sender", "{Button}"),
            ("e", "{EventArgs}"),
            ("message", "\"Hello from Bevel Workbench.\""),
        ],
        stack: &[("Form1.button1_Click", 49), ("Control.OnClick", 49)],
    },
    Step {
        line: 54,
        locals: &[
            ("checkBox1.Checked", "false"),
            ("label1.Text", "\"Unchecked\""),
        ],
        stack: &[
            ("Form1.checkBox1_CheckedChanged", 54),
            ("Control.OnCheckedChanged", 54),
        ],
    },
];

/// Where the debugger stopped the simulated program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Idle,
    Stopped,
    Finished,
}

/// One row of the Breakpoints window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breakpoint {
    pub line: usize,
    pub enabled: bool,
    pub condition: String,
    pub pass: u32,
}

impl Breakpoint {
    pub fn display_line(&self) -> usize {
        self.line + 1
    }
}

/// The simulated run, breakpoints and the Watch 1 expressions.
#[derive(Debug, Clone)]
pub struct Debugger {
    pub state: State,
    pub pc: Option<usize>,
    pub breakpoints: Vec<Breakpoint>,
    pub watches: Vec<String>,
    /// Values a QuickWatch or Watch 1 edit changed, by path.
    pub overrides: Vec<(String, String)>,
    pub events: Vec<String>,
}

impl Default for Debugger {
    fn default() -> Self {
        Self {
            state: State::Idle,
            pc: None,
            breakpoints: Vec::new(),
            watches: vec!["this.Text".to_owned(), String::new(), String::new()],
            overrides: Vec::new(),
            events: vec!["'BevelApp1.exe': Loaded 'BevelApp1.exe'.".to_owned()],
        }
    }
}

impl Debugger {
    pub fn current(&self) -> Option<&'static Step> {
        self.pc.and_then(|pc| STEPS.get(pc))
    }

    pub fn current_line(&self) -> Option<usize> {
        self.current().map(|step| step.line)
    }

    pub fn is_debugging(&self) -> bool {
        self.state != State::Idle
    }

    pub fn is_stopped(&self) -> bool {
        self.state == State::Stopped
    }

    /// The caption suffix VS2002 shows: `[run]`, `[break]`, or nothing.
    pub fn caption_suffix(&self) -> &'static str {
        match self.state {
            State::Idle | State::Finished => "",
            State::Stopped => " [break]",
        }
    }

    pub fn breakpoint(&self, line: usize) -> Option<&Breakpoint> {
        self.breakpoints.iter().find(|bp| bp.line == line)
    }

    fn breakpoint_mut(&mut self, line: usize) -> Option<&mut Breakpoint> {
        self.breakpoints.iter_mut().find(|bp| bp.line == line)
    }

    pub fn toggle_breakpoint(&mut self, line: usize) -> bool {
        if self.breakpoint(line).is_some() {
            self.breakpoints.retain(|bp| bp.line != line);
            self.events.push(format!(
                "'BevelApp1.exe': Breakpoint removed at Form1.cs line {}.",
                line + 1
            ));
            false
        } else {
            self.breakpoints.push(Breakpoint {
                line,
                enabled: true,
                condition: String::new(),
                pass: 0,
            });
            self.events.push(format!(
                "'BevelApp1.exe': Breakpoint added at Form1.cs line {}.",
                line + 1
            ));
            true
        }
    }

    pub fn remove_breakpoint(&mut self, index: usize) -> Option<Breakpoint> {
        if index >= self.breakpoints.len() {
            return None;
        }
        let removed = self.breakpoints.remove(index);
        self.events.push(format!(
            "'BevelApp1.exe': Breakpoint removed at Form1.cs line {}.",
            removed.display_line()
        ));
        Some(removed)
    }

    pub fn set_enabled(&mut self, index: usize, enabled: bool) {
        if let Some(bp) = self.breakpoints.get_mut(index) {
            bp.enabled = enabled;
        }
    }

    /// Starts or continues, stopping at the first enabled breakpoint after the current point.
    pub fn run(&mut self) -> bool {
        let start = if self.state == State::Stopped {
            self.pc.map_or(0, |pc| pc + 1)
        } else {
            0
        };
        let found = (start..STEPS.len()).find(|pc| {
            self.breakpoints
                .iter()
                .any(|bp| bp.enabled && bp.line == STEPS[*pc].line)
        });
        match found {
            Some(pc) => {
                self.pc = Some(pc);
                self.state = State::Stopped;
                let line = STEPS[pc].line;
                if let Some(bp) = self.breakpoint_mut(line) {
                    bp.pass += 1;
                }
                self.events.push(format!(
                    "'BevelApp1.exe': Breakpoint hit at Form1.cs line {}.",
                    line + 1
                ));
                true
            }
            None => {
                self.pc = Some(STEPS.len().saturating_sub(1));
                self.state = State::Finished;
                self.events
                    .push("Thread 'BevelApp1.exe' exited with code 0 (0x0).".to_owned());
                false
            }
        }
    }

    /// F11: one step, entering a called method.
    pub fn step_into(&mut self) {
        let next = self.pc.map_or(0, |pc| pc + 1);
        self.goto(next);
    }

    /// F10: the next step at the same or a shallower call depth.
    pub fn step_over(&mut self) {
        let Some(pc) = self.pc else {
            self.goto(0);
            return;
        };
        let depth = STEPS[pc].stack.len();
        let next = ((pc + 1)..STEPS.len())
            .find(|index| STEPS[*index].stack.len() <= depth)
            .unwrap_or(STEPS.len().saturating_sub(1));
        self.goto(next);
    }

    /// Shift+F11: the next step with a shallower stack than the current frame.
    pub fn step_out(&mut self) {
        let Some(pc) = self.pc else {
            self.goto(0);
            return;
        };
        let depth = STEPS[pc].stack.len();
        let next = ((pc + 1)..STEPS.len())
            .find(|index| STEPS[*index].stack.len() < depth)
            .unwrap_or(STEPS.len().saturating_sub(1));
        self.goto(next);
    }

    fn goto(&mut self, index: usize) {
        if index >= STEPS.len() {
            self.state = State::Finished;
            self.events
                .push("Thread 'BevelApp1.exe' exited with code 0 (0x0).".to_owned());
            return;
        }
        self.pc = Some(index);
        self.state = State::Stopped;
        self.events.push(format!(
            "'BevelApp1.exe': Stepped to Form1.cs line {}.",
            STEPS[index].line + 1
        ));
    }

    /// Debug → Break All: stop at the current script point, or the first one when idle.
    pub fn break_all(&mut self) {
        if self.pc.is_none() {
            self.pc = Some(0);
        }
        self.state = State::Stopped;
        self.events.push("'BevelApp1.exe': Break all.".to_owned());
    }

    /// Shift+F5: stop debugging. Breakpoints and watches stay.
    pub fn reset(&mut self) {
        self.state = State::Idle;
        self.pc = None;
        self.events
            .push("'BevelApp1.exe': Debugging stopped.".to_owned());
    }

    pub fn locals(&self) -> &'static [(&'static str, &'static str)] {
        self.current().map_or(&[], |step| step.locals)
    }

    pub fn stack(&self) -> &'static [(&'static str, usize)] {
        self.current().map_or(&[], |step| step.stack)
    }

    /// The Locals/Autos rows with QuickWatch's modifications applied.
    pub fn local_rows(&self) -> Vec<(String, String)> {
        let mut rows: Vec<(String, String)> = self
            .locals()
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        for (path, value) in &self.overrides {
            if let Some(row) = rows
                .iter_mut()
                .find(|(name, _)| canonical(name) == canonical(path))
            {
                row.1 = value.clone();
            } else {
                rows.push((path.clone(), value.clone()));
            }
        }
        rows
    }

    pub fn value(&self, expression: &str) -> String {
        let expression = expression.trim();
        if expression.is_empty() {
            return String::new();
        }
        let rows = self.local_rows();
        if let Some((_, value)) = rows
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(expression))
        {
            return value.clone();
        }
        if let Some((_, value)) = rows.iter().find(|(name, _)| name.ends_with(expression)) {
            return value.clone();
        }
        if let Ok(value) = self.eval_context().evaluate(expression) {
            return value.display(eval::Dialect::CSharp);
        }
        "<undefined>".to_owned()
    }

    /// The symbols and demo objects one QuickWatch call sees.
    pub fn eval_context(&self) -> eval::EvalContext {
        eval::EvalContext::new(eval::Dialect::CSharp, self.local_rows(), objects())
    }

    /// Applies a QuickWatch or Watch 1 assignment.
    pub fn modify(&mut self, target: &str, rhs: &str) -> Result<(String, String), String> {
        let context = self.eval_context();
        let (path, value) = context
            .assign_text(target, rhs)
            .map_err(|error| error.message)?;
        let display = value.display(eval::Dialect::CSharp);
        self.set_value(&path, &display);
        Ok((path, display))
    }

    pub fn set_value(&mut self, path: &str, display: &str) {
        let path = path.trim();
        if path.is_empty() {
            return;
        }
        if let Some(row) = self
            .overrides
            .iter_mut()
            .find(|(name, _)| canonical(name) == canonical(path))
        {
            row.0 = path.to_owned();
            row.1 = display.to_owned();
        } else {
            self.overrides.push((path.to_owned(), display.to_owned()));
        }
    }

    /// The object QuickWatch can expand, when the broken program has it in scope.
    pub fn inspect(&self, path: &str) -> Option<eval::ObjectInfo> {
        self.eval_context().object(path).cloned()
    }

    /// The Watch 1 grid's rows: the expressions plus a blank row to type the next one into.
    pub fn watch_rows(&self) -> usize {
        self.watches.len().max(3) + 1
    }

    pub fn set_watch(&mut self, row: usize, expression: String) {
        if self.watches.len() <= row {
            self.watches.resize(row + 1, String::new());
        }
        self.watches[row] = expression;
    }

    /// Adds an expression to Watch 1, using the first blank row the grid shows.
    pub fn add_watch(&mut self, expression: String) {
        let expression = expression.trim().to_owned();
        if expression.is_empty() || self.watches.contains(&expression) {
            return;
        }
        if let Some(row) = self.watches.iter_mut().find(|watch| watch.is_empty()) {
            *row = expression;
        } else {
            self.watches.push(expression);
        }
    }
}

fn canonical(name: &str) -> String {
    name.replace("->", ".")
}

/// The demo's managed objects and their Data, Methods and Properties. The workbench's script
/// shows the same objects as locals once `InitializeComponent` has created them; a local with
/// the matching path replaces the catalogue's default value.
fn objects() -> Vec<eval::ObjectInfo> {
    use eval::{Member, ObjectInfo, Value};

    fn point(path: &str) -> ObjectInfo {
        ObjectInfo::new(
            path,
            "System.Drawing.Point",
            vec![
                Member::data("X", Value::int(24)),
                Member::data("Y", Value::int(24)),
            ],
        )
    }

    fn size(path: &str) -> ObjectInfo {
        ObjectInfo::new(
            path,
            "System.Drawing.Size",
            vec![
                Member::data("Width", Value::int(120)),
                Member::data("Height", Value::int(27)),
            ],
        )
    }

    fn button(path: &str) -> ObjectInfo {
        ObjectInfo::new(
            path,
            "Button",
            vec![
                Member::data(
                    "components",
                    Value::object("System.ComponentModel.Container", "null"),
                ),
                Member::data("Site", Value::object("System.ComponentModel.ISite", "null")),
                Member::method("Focus", Value::ident("void")),
                Member::method("PerformClick", Value::ident("void")),
                Member::method("Refresh", Value::ident("void")),
                Member::property("Text", Value::text("button1")),
                Member::property("Name", Value::text("button1")),
                Member::property(
                    "Location",
                    Value::object("System.Drawing.Point", "{X=24,Y=24}"),
                ),
                Member::property(
                    "Size",
                    Value::object("System.Drawing.Size", "{Width=120, Height=27}"),
                ),
                Member::property(
                    "Click",
                    Value::object("System.EventHandler", "{System.EventHandler}"),
                ),
                Member::property("Enabled", Value::Bool(true)),
                Member::property("Visible", Value::Bool(true)),
                Member::property("TabIndex", Value::int(0)),
            ],
        )
    }

    fn label(path: &str) -> ObjectInfo {
        ObjectInfo::new(
            path,
            "Label",
            vec![
                Member::data(
                    "components",
                    Value::object("System.ComponentModel.Container", "null"),
                ),
                Member::method("Refresh", Value::ident("void")),
                Member::property("Text", Value::text("label1")),
                Member::property("Name", Value::text("label1")),
                Member::property(
                    "Location",
                    Value::object("System.Drawing.Point", "{X=24,Y=66}"),
                ),
                Member::property(
                    "Size",
                    Value::object("System.Drawing.Size", "{Width=120, Height=14}"),
                ),
                Member::property("Enabled", Value::Bool(true)),
                Member::property("Visible", Value::Bool(true)),
            ],
        )
    }

    fn text_box(path: &str) -> ObjectInfo {
        ObjectInfo::new(
            path,
            "TextBox",
            vec![
                Member::data(
                    "components",
                    Value::object("System.ComponentModel.Container", "null"),
                ),
                Member::method("Clear", Value::ident("void")),
                Member::method("Focus", Value::ident("void")),
                Member::property("Text", Value::text("textBox1")),
                Member::property("Name", Value::text("textBox1")),
                Member::property(
                    "Location",
                    Value::object("System.Drawing.Point", "{X=24,Y=90}"),
                ),
                Member::property(
                    "Size",
                    Value::object("System.Drawing.Size", "{Width=160, Height=21}"),
                ),
                Member::property("Enabled", Value::Bool(true)),
                Member::property("Visible", Value::Bool(true)),
            ],
        )
    }

    fn check_box(path: &str) -> ObjectInfo {
        ObjectInfo::new(
            path,
            "CheckBox",
            vec![
                Member::data(
                    "components",
                    Value::object("System.ComponentModel.Container", "null"),
                ),
                Member::method("Focus", Value::ident("void")),
                Member::property("Text", Value::text("checkBox1")),
                Member::property("Name", Value::text("checkBox1")),
                Member::property("Checked", Value::Bool(false)),
                Member::property(
                    "Location",
                    Value::object("System.Drawing.Point", "{X=24,Y=122}"),
                ),
                Member::property(
                    "Size",
                    Value::object("System.Drawing.Size", "{Width=160, Height=17}"),
                ),
                Member::property("Enabled", Value::Bool(true)),
                Member::property("Visible", Value::Bool(true)),
            ],
        )
    }

    vec![
        ObjectInfo::new(
            "this",
            "Form1",
            vec![
                Member::data(
                    "components",
                    Value::object("System.ComponentModel.Container", "{Container}"),
                ),
                Member::data("button1", Value::object("Button", "{Button}")),
                Member::data("label1", Value::object("Label", "{Label}")),
                Member::data("textBox1", Value::object("TextBox", "{TextBox}")),
                Member::data("checkBox1", Value::object("CheckBox", "{CheckBox}")),
                Member::method("Show", Value::ident("void")),
                Member::method("Close", Value::ident("void")),
                Member::method("Activate", Value::ident("void")),
                Member::method("Refresh", Value::ident("void")),
                Member::property("Text", Value::text("Form1")),
                Member::property("Name", Value::text("Form1")),
                Member::property(
                    "ClientSize",
                    Value::object("System.Drawing.Size", "{Width=460, Height=300}"),
                ),
                Member::property(
                    "Controls",
                    Value::object(
                        "System.Windows.Forms.Control.ControlCollection",
                        "{ControlCollection}",
                    ),
                ),
                Member::property("BackColor", Value::ident("Control")),
                Member::property("Font", Value::object("System.Drawing.Font", "{Font}")),
            ],
        ),
        button("this.button1"),
        label("this.label1"),
        text_box("this.textBox1"),
        check_box("this.checkBox1"),
        point("this.button1.Location"),
        size("this.button1.Size"),
        point("this.label1.Location"),
        size("this.label1.Size"),
        point("this.textBox1.Location"),
        size("this.textBox1.Size"),
        point("this.checkBox1.Location"),
        size("this.checkBox1.Size"),
        button("button1"),
        label("label1"),
        text_box("textBox1"),
        check_box("checkBox1"),
    ]
}

/// The VS2002 breakpoint row: a dark maroon band with white text. The values are original
/// colours chosen to read like the 2002 editor, not sampled from a screenshot.
pub const BREAK_BG: Color = Color::rgb(0x80_00_00);
pub const BREAK_FG: Color = Color::rgb(0xff_ff_ff);
pub const EXEC_BG: Color = Color::rgb(0xff_ff_80);
pub const EXEC_FG: Color = Color::rgb(0x00_00_00);

pub const BREAK_MARK: MarkId = MarkId::new(1);
pub const EXEC_MARK: MarkId = MarkId::new(2);
pub const DISABLED_MARK: MarkId = MarkId::new(3);

pub fn breakpoint_image() -> Image {
    dot(Color::rgb(0x80_00_00), true)
}

pub fn disabled_image() -> Image {
    dot(Color::rgb(0x40_00_00), false)
}

pub fn execution_image() -> Image {
    arrow()
}

fn dot(color: Color, filled: bool) -> Image {
    const SIZE: u32 = 13;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let edge = Color::rgb(0x20_00_00);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as i32 - 6;
            let dy = y as i32 - 6;
            let d2 = dx * dx + dy * dy;
            let pixel = if d2 <= 30 {
                if filled || d2 >= 16 {
                    Some(color)
                } else {
                    None
                }
            } else if d2 <= 36 {
                Some(edge)
            } else {
                None
            };
            if let Some(pixel) = pixel {
                let i = ((y * SIZE + x) * 4) as usize;
                rgba[i] = pixel.r;
                rgba[i + 1] = pixel.g;
                rgba[i + 2] = pixel.b;
                rgba[i + 3] = 0xff;
            }
        }
    }
    Image::from_rgba(SIZE, SIZE, rgba).expect("a 9×9 RGBA image")
}

fn arrow() -> Image {
    const SIZE: u32 = 13;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let body = Color::rgb(0xff_ff_00);
    let edge = Color::rgb(0x80_80_00);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as i32 - 2;
            let dy = (y as i32 - 6).abs();
            if dx >= dy && dx <= 8 {
                let color = if dx == dy || dx == 8 { edge } else { body };
                let i = ((y * SIZE + x) * 4) as usize;
                rgba[i] = color.r;
                rgba[i + 1] = color.g;
                rgba[i + 2] = color.b;
                rgba[i + 3] = 0xff;
            }
        }
    }
    Image::from_rgba(SIZE, SIZE, rgba).expect("a 9×9 RGBA image")
}

/// A 16×16 current-frame arrow for the Call Stack's image list.
pub fn current_frame_image() -> Image {
    const SIZE: u32 = 16;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let body = Color::rgb(0xff_ff_00);
    let edge = Color::rgb(0x80_80_00);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as i32 - 2;
            let dy = (y as i32 - 8).abs();
            if dx >= dy && dx <= 11 {
                let color = if dx == dy || dx == 11 { edge } else { body };
                let i = ((y * SIZE + x) * 4) as usize;
                rgba[i] = color.r;
                rgba[i + 1] = color.g;
                rgba[i + 2] = color.b;
                rgba[i + 3] = 0xff;
            }
        }
    }
    Image::from_rgba(SIZE, SIZE, rgba).expect("a 16×16 RGBA image")
}

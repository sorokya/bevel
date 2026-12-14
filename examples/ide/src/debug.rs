//! The program Bevel Studio pretends to debug: a fixed script of source lines, each with the
//! locals and call stack a 2002 debugger would show, plus the breakpoint list and run state.
//!
//! This is a simulation, not an interpreter. It exists so the debug windows, the gutter marks,
//! the line colours, the keys and the toolbar states are driven by a real, shared model and
//! update as the user steps. The script lines are zero-based indices into `CPP_SOURCE`.

use bevel::{Color, Image, MarkId};

use crate::eval;

/// One stopped point in the simulated run.
#[derive(Debug, Clone, Copy)]
pub struct Step {
    /// Zero-based line in the `.cpp` source.
    pub line: usize,
    /// `(name, value)` pairs, as the Locals window shows them.
    pub locals: &'static [(&'static str, &'static str)],
    /// `(function, zero-based line)` frames, innermost first.
    pub stack: &'static [(&'static str, usize)],
}

/// The whole script. Every IDE key advances through these in order.
pub const STEPS: &[Step] = &[
    Step {
        line: 3,
        locals: &[("this", "0x0012FF50"), ("owner", "0x0012FF68")],
        stack: &[("Form1::Form1", 3)],
    },
    Step {
        line: 4,
        locals: &[("this", "0x0012FF50"), ("Caption", "\"\"")],
        stack: &[("Form1::Form1", 4)],
    },
    Step {
        line: 5,
        locals: &[("this", "0x0012FF50"), ("OnCreate", "(nil)")],
        stack: &[("Form1::Form1", 5)],
    },
    Step {
        line: 6,
        locals: &[("this", "0x0012FF50"), ("Button1", "(nil)")],
        stack: &[("Form1::Form1", 6)],
    },
    Step {
        line: 7,
        locals: &[
            ("this", "0x0012FF50"),
            ("Button1", "0x00A41B30"),
            ("Button1->Caption", "\"OK\""),
        ],
        stack: &[("Form1::Form1", 7)],
    },
    Step {
        line: 8,
        locals: &[
            ("this", "0x0012FF50"),
            ("Button1", "0x00A41B30"),
            ("Button1->OnClick", "Button1Click"),
        ],
        stack: &[("Form1::Form1", 8)],
    },
    Step {
        line: 15,
        locals: &[
            ("this", "0x0012FF50"),
            ("Edit1", "0x00A41C80"),
            ("CheckBox1", "0x00A41D10"),
        ],
        stack: &[("Form1::FormCreate", 15), ("Form1::Form1", 15)],
    },
    Step {
        line: 16,
        locals: &[
            ("Edit1->Text", "\"\""),
            ("CheckBox1->Caption", "\"Show grid\""),
        ],
        stack: &[("Form1::FormCreate", 16), ("Form1::Form1", 16)],
    },
    Step {
        line: 17,
        locals: &[
            ("Edit1->Text", "\"Design me\""),
            ("CheckBox1->Caption", "\"Show grid\""),
        ],
        stack: &[("Form1::FormCreate", 17), ("Form1::Form1", 17)],
    },
    Step {
        line: 11,
        locals: &[("sender", "0x00A41B30"), ("e", "0x0012FF20")],
        stack: &[("Form1::Button1Click", 11), ("WinMain", 11)],
    },
    Step {
        line: 12,
        locals: &[
            ("sender", "0x00A41B30"),
            ("Caption", "\"Form1\""),
            ("message", "\"Hello from Bevel Studio.\""),
        ],
        stack: &[("Form1::Button1Click", 12), ("WinMain", 12)],
    },
    Step {
        line: 13,
        locals: &[("sender", "0x00A41B30"), ("result", "0")],
        stack: &[("Form1::Button1Click", 13), ("WinMain", 13)],
    },
    Step {
        line: 21,
        locals: &[("Edit1->Text", "\"Design me\""), ("Caption", "\"Form1\"")],
        stack: &[("Form1::Edit1Change", 21), ("WinMain", 21)],
    },
    Step {
        line: 22,
        locals: &[
            ("Edit1->Text", "\"Design me\""),
            ("Button1->Enabled", "true"),
        ],
        stack: &[("Form1::Edit1Change", 22), ("WinMain", 22)],
    },
    Step {
        line: 26,
        locals: &[("CheckBox1->Checked", "false"), ("Repaint", "Form1")],
        stack: &[("Form1::CheckBox1Click", 26), ("WinMain", 26)],
    },
];

/// Where the debugger stopped the simulated program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Not debugging.
    Idle,
    /// Stopped at a script step (a breakpoint, a step command or a pause).
    Stopped,
    /// The script ran to its end.
    Finished,
}

/// One row of the Breakpoint List.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breakpoint {
    /// 0 for `Unit1.cpp`, 1 for `Unit1.h`.
    pub source: u8,
    /// Zero-based line in that file.
    pub line: usize,
    pub enabled: bool,
    pub condition: String,
    /// How many times the program stopped here.
    pub pass: u32,
}

impl Breakpoint {
    pub fn file(&self) -> &'static str {
        if self.source == 1 {
            "Unit1.h"
        } else {
            "Unit1.cpp"
        }
    }

    pub fn display_line(&self) -> usize {
        self.line + 1
    }
}

/// The simulated run, the breakpoints and the app's added watches.
#[derive(Debug, Clone)]
pub struct Debugger {
    pub state: State,
    /// Index into [`STEPS`] while stopped.
    pub pc: Option<usize>,
    pub breakpoints: Vec<Breakpoint>,
    pub watches: Vec<String>,
    /// Values the Evaluate/Modify or QuickWatch windows changed, by path, in the same order
    /// they were added.
    pub overrides: Vec<(String, String)>,
    /// The Event Log's lines, oldest first.
    pub events: Vec<String>,
}

impl Default for Debugger {
    fn default() -> Self {
        Self {
            state: State::Idle,
            pc: None,
            breakpoints: Vec::new(),
            watches: Vec::new(),
            overrides: Vec::new(),
            events: vec!["Bevel Studio debugger ready.".to_owned()],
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

    /// The caption suffix the IDE shows: `[Running]`, `[Stopped]`, or nothing.
    pub fn caption_suffix(&self) -> &'static str {
        match self.state {
            State::Idle | State::Finished => "",
            State::Stopped => " [Stopped]",
        }
    }

    pub fn breakpoint(&self, source: u8, line: usize) -> Option<&Breakpoint> {
        self.breakpoints
            .iter()
            .find(|bp| bp.source == source && bp.line == line)
    }

    fn breakpoint_mut(&mut self, source: u8, line: usize) -> Option<&mut Breakpoint> {
        self.breakpoints
            .iter_mut()
            .find(|bp| bp.source == source && bp.line == line)
    }

    /// Adds an enabled breakpoint on the line, or removes the existing one. Returns true when
    /// the line now has a breakpoint.
    pub fn toggle_breakpoint(&mut self, source: u8, line: usize) -> bool {
        if self.breakpoint(source, line).is_some() {
            self.breakpoints
                .retain(|bp| !(bp.source == source && bp.line == line));
            self.events.push(format!(
                "Breakpoint removed at {} line {}.",
                file_name(source),
                line + 1
            ));
            false
        } else {
            self.breakpoints.push(Breakpoint {
                source,
                line,
                enabled: true,
                condition: String::new(),
                pass: 0,
            });
            self.events.push(format!(
                "Breakpoint added at {} line {}.",
                file_name(source),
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
            "Breakpoint removed at {} line {}.",
            removed.file(),
            removed.display_line()
        ));
        Some(removed)
    }

    pub fn set_enabled(&mut self, index: usize, enabled: bool) {
        if let Some(bp) = self.breakpoints.get_mut(index) {
            bp.enabled = enabled;
        }
    }

    /// Starts or continues the run, stopping at the first enabled breakpoint after the
    /// current point. Returns true when it stopped at a breakpoint.
    pub fn run(&mut self) -> bool {
        let start = if self.state == State::Stopped {
            self.pc.map_or(0, |pc| pc + 1)
        } else {
            0
        };
        let found = (start..STEPS.len()).find(|pc| {
            self.breakpoints
                .iter()
                .any(|bp| bp.source == 0 && bp.enabled && bp.line == STEPS[*pc].line)
        });
        match found {
            Some(pc) => {
                self.pc = Some(pc);
                self.state = State::Stopped;
                let line = STEPS[pc].line;
                if let Some(bp) = self.breakpoint_mut(0, line) {
                    bp.pass += 1;
                }
                self.events
                    .push(format!("Breakpoint hit at Unit1.cpp line {}.", line + 1));
                true
            }
            None => {
                self.pc = Some(STEPS.len().saturating_sub(1));
                self.state = State::Finished;
                self.events
                    .push("Program complete. Exit code 0.".to_owned());
                false
            }
        }
    }

    /// F7: advance one script step, entering called functions.
    pub fn step_into(&mut self) {
        let next = self.pc.map_or(0, |pc| pc + 1);
        self.goto(next);
    }

    /// F8: advance to the next step at the same or a shallower call depth, stepping over a
    /// call the current line makes.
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

    /// F7/F8 from idle starts the run without a breakpoint, at the first line.
    fn goto(&mut self, index: usize) {
        if index >= STEPS.len() {
            self.state = State::Finished;
            self.events
                .push("Program complete. Exit code 0.".to_owned());
            return;
        }
        self.pc = Some(index);
        self.state = State::Stopped;
        self.events.push(format!(
            "Stepped to Unit1.cpp line {}.",
            STEPS[index].line + 1
        ));
    }

    /// Ctrl+F2 / Shift+F5: reset the program; breakpoints and watches stay.
    pub fn reset(&mut self) {
        self.state = State::Idle;
        self.pc = None;
        self.events.push("Program reset.".to_owned());
    }

    /// The current step's locals, or an empty list when not stopped.
    pub fn locals(&self) -> &'static [(&'static str, &'static str)] {
        self.current().map_or(&[], |step| step.locals)
    }

    pub fn stack(&self) -> &'static [(&'static str, usize)] {
        self.current().map_or(&[], |step| step.stack)
    }

    /// The locals the Local Variables window shows: the script's rows with the debug windows'
    /// modifications applied, then any symbol a Modify added.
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

    /// A value for an expression, from the current locals (exact, then by suffix), or
    /// `<not available>`.
    pub fn value(&self, expression: &str) -> String {
        let expression = expression.trim();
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
            return value.display(eval::Dialect::Cpp);
        }
        "<not available>".to_owned()
    }

    /// The symbols and demo objects one Evaluate/Modify call sees.
    pub fn eval_context(&self) -> eval::EvalContext {
        eval::EvalContext::new(eval::Dialect::Cpp, self.local_rows(), objects())
    }

    /// Evaluates an expression, returning the Result memo's text: the value or the error.
    pub fn evaluate(&self, expression: &str) -> String {
        match self.eval_context().evaluate(expression) {
            Ok(value) => value.display(eval::Dialect::Cpp),
            Err(error) => error.message,
        }
    }

    /// Applies an Evaluate/Modify assignment and returns the target's display name and the
    /// new value, or the evaluator's error.
    pub fn modify(&mut self, target: &str, rhs: &str) -> Result<(String, String), String> {
        let context = self.eval_context();
        let (path, value) = context
            .assign_text(target, rhs)
            .map_err(|error| error.message)?;
        let display = value.display(eval::Dialect::Cpp);
        self.set_value(&path, &display);
        Ok((path, display))
    }

    /// Records a value the user assigned, so Locals, Watches, the editor tips and later
    /// evaluations all see it.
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

    /// The object the Debug Inspector shows, when the stopped program has it in scope.
    pub fn inspect(&self, path: &str) -> Option<eval::ObjectInfo> {
        self.eval_context().object(path).cloned()
    }

    pub fn add_watch(&mut self, expression: String) {
        let expression = expression.trim().to_owned();
        if expression.is_empty() || self.watches.contains(&expression) {
            return;
        }
        self.events.push(format!("Watch added: {expression}"));
        self.watches.push(expression);
    }
}

fn canonical(name: &str) -> String {
    name.replace("->", ".")
}

/// The demo's objects, with the Data, Methods and Properties the Debug Inspector shows.
/// Types and member values follow the sample program's VCL controls; a stopped local with the
/// same path replaces a property's default value (see `EvalContext::new`).
fn objects() -> Vec<eval::ObjectInfo> {
    use eval::{Member, ObjectInfo, Value};

    vec![
        ObjectInfo::new(
            "this",
            "TForm1 *",
            vec![
                Member::data("owner", Value::Address(0x0012_FF68)),
                Member::data("Button1", Value::object("TButton *", "0x00A41B30")),
                Member::data("Edit1", Value::object("TEdit *", "0x00A41C80")),
                Member::data("CheckBox1", Value::object("TCheckBox *", "0x00A41D10")),
                Member::data("MainMenu1", Value::object("TMainMenu *", "0x00A41E40")),
                Member::method("Show", Value::ident("void")),
                Member::method("Close", Value::ident("void")),
                Member::method("Update", Value::ident("void")),
                Member::property("Caption", Value::text("Form1")),
                Member::property("Name", Value::text("Form1")),
                Member::property("ClientWidth", Value::int(420)),
                Member::property("ClientHeight", Value::int(220)),
                Member::property("Visible", Value::Bool(true)),
                Member::property("Enabled", Value::Bool(true)),
                Member::property("Color", Value::ident("clBtnFace")),
                Member::property("Font", Value::ident("{Font}")),
            ],
        ),
        ObjectInfo::new(
            "Button1",
            "TButton *",
            vec![
                Member::data("Left", Value::int(16)),
                Member::data("Top", Value::int(18)),
                Member::data("Width", Value::int(104)),
                Member::data("Height", Value::int(27)),
                Member::data("OnClick", Value::ident("Button1Click")),
                Member::data("ModalResult", Value::int(0)),
                Member::method("Click", Value::ident("void")),
                Member::method("SetFocus", Value::ident("void")),
                Member::method("Repaint", Value::ident("void")),
                Member::property("Caption", Value::text("OK")),
                Member::property("Name", Value::text("Button1")),
                Member::property("Enabled", Value::Bool(true)),
                Member::property("Visible", Value::Bool(true)),
                Member::property("Hint", Value::text("OK")),
            ],
        ),
        ObjectInfo::new(
            "Edit1",
            "TEdit *",
            vec![
                Member::data("FText", Value::text("Design me")),
                Member::data("FMaxLength", Value::int(0)),
                Member::data("FModified", Value::Bool(false)),
                Member::data("FReadOnly", Value::Bool(false)),
                Member::data("FAutoSelect", Value::Bool(true)),
                Member::data("FOnChange", Value::ident("Edit1Change")),
                Member::method("Clear", Value::ident("$00A3D120")),
                Member::method("SelectAll", Value::ident("$00A3D180")),
                Member::method("SetFocus", Value::ident("$00A3D240")),
                Member::method("GetTextLen", Value::ident("$00A3D2C0")),
                Member::property("Text", Value::text("Design me")),
                Member::property("MaxLength", Value::int(0)),
                Member::property("ReadOnly", Value::Bool(false)),
                Member::property("Enabled", Value::Bool(true)),
                Member::property("Visible", Value::Bool(true)),
                Member::property("Left", Value::int(16)),
                Member::property("Top", Value::int(56)),
                Member::property("Width", Value::int(160)),
                Member::property("Height", Value::int(21)),
                Member::property("Font", Value::object("TFont", "$00A3F5A0")),
                Member::property("Color", Value::ident("clWindow")),
            ],
        ),
        ObjectInfo::new(
            "Edit1.Font",
            "TFont",
            vec![
                Member::data("FName", Value::text("MS Sans Serif")),
                Member::data("FSize", Value::int(8)),
                Member::data("FStyle", Value::ident("[]")),
                Member::property("Name", Value::text("MS Sans Serif")),
                Member::property("Size", Value::int(8)),
                Member::property("Style", Value::ident("[]")),
                Member::property("Color", Value::ident("clWindowText")),
            ],
        ),
        ObjectInfo::new(
            "CheckBox1",
            "TCheckBox *",
            vec![
                Member::data("State", Value::ident("cbUnchecked")),
                Member::method("Click", Value::ident("void")),
                Member::method("SetFocus", Value::ident("void")),
                Member::property("Caption", Value::text("Show grid")),
                Member::property("Checked", Value::Bool(false)),
                Member::property("Name", Value::text("CheckBox1")),
                Member::property("Enabled", Value::Bool(true)),
                Member::property("Visible", Value::Bool(true)),
            ],
        ),
        ObjectInfo::new(
            "Label1",
            "TLabel *",
            vec![
                Member::method("Update", Value::ident("void")),
                Member::property("Caption", Value::text("Name:")),
                Member::property("Name", Value::text("Label1")),
                Member::property("Enabled", Value::Bool(true)),
                Member::property("Visible", Value::Bool(true)),
            ],
        ),
        ObjectInfo::new(
            "Timer1",
            "TTimer *",
            vec![
                Member::method("Timer", Value::ident("void")),
                Member::property("Enabled", Value::Bool(false)),
                Member::property("Interval", Value::int(1000)),
                Member::property("Name", Value::text("Timer1")),
            ],
        ),
        ObjectInfo::new(
            "MainMenu1",
            "TMainMenu *",
            vec![
                Member::data("Items", Value::ident("{TMenuItem}")),
                Member::method("Update", Value::ident("void")),
                Member::property("Name", Value::text("MainMenu1")),
                Member::property("Enabled", Value::Bool(true)),
                Member::property("Visible", Value::Bool(true)),
            ],
        ),
    ]
}

pub fn file_name(source: u8) -> &'static str {
    if source == 1 { "Unit1.h" } else { "Unit1.cpp" }
}

/// The C++Builder-style breakpoint row: red behind white text. The colours are original
/// values chosen to read like the 2002 editor, not sampled from a screenshot.
pub const BREAK_BG: Color = Color::rgb(0x99_00_00);
pub const BREAK_FG: Color = Color::rgb(0xff_ff_ff);
/// The execution row: yellow behind black text.
pub const EXEC_BG: Color = Color::rgb(0x00_00_80);
pub const EXEC_FG: Color = Color::rgb(0xff_ff_ff);

/// Mark ids the studio registers with its code memos.
pub const BREAK_MARK: MarkId = MarkId::new(1);
pub const EXEC_MARK: MarkId = MarkId::new(2);
pub const DISABLED_MARK: MarkId = MarkId::new(3);

/// An original 9×9 filled dot, in C++Builder's red.
pub fn breakpoint_image() -> Image {
    dot(Color::rgb(0xc0_00_00), true)
}

/// An original 9×9 hollow dot, for a disabled breakpoint.
pub fn disabled_image() -> Image {
    dot(Color::rgb(0x80_00_00), false)
}

/// An original 9×9 right-pointing yellow execution arrow.
pub fn execution_image() -> Image {
    arrow()
}

fn dot(color: Color, filled: bool) -> Image {
    const SIZE: u32 = 13;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let edge = Color::rgb(0x40_00_00);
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
    let body = Color::rgb(0x00_a0_00);
    let edge = Color::rgb(0x00_50_00);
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

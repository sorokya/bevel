//! The program Bevel Workbench pretends to debug: a fixed script of source lines, each with
//! the locals and call stack a 2002 IDE's debug windows would show, plus breakpoints and the
//! run state.
//!
//! This is a simulation, not an interpreter. It exists so the debug windows, the gutter marks,
//! the line colours, the keys, the debug toolbar and the caption are driven by a real model
//! and update as the user steps. Script lines are zero-based indices into `CODE_SOURCE`.

use bevel::{Color, Image, MarkId};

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
    pub events: Vec<String>,
}

impl Default for Debugger {
    fn default() -> Self {
        Self {
            state: State::Idle,
            pc: None,
            breakpoints: Vec::new(),
            watches: vec!["this.Text".to_owned(), String::new(), String::new()],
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

    pub fn value(&self, expression: &str) -> String {
        let expression = expression.trim();
        if expression.is_empty() {
            return String::new();
        }
        if let Some((_, value)) = self
            .locals()
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(expression))
        {
            return (*value).to_owned();
        }
        if let Some((_, value)) = self
            .locals()
            .iter()
            .find(|(name, _)| name.ends_with(expression))
        {
            return (*value).to_owned();
        }
        "<undefined>".to_owned()
    }

    /// The Watch 1 grid's rows: the expressions plus the two blank rows VS always shows.
    pub fn watch_rows(&self) -> usize {
        self.watches.len().max(3)
    }

    pub fn set_watch(&mut self, row: usize, expression: String) {
        if self.watches.len() <= row {
            self.watches.resize(row + 1, String::new());
        }
        self.watches[row] = expression;
    }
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

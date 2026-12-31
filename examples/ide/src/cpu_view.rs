//! Bevel Studio's View → Debug Windows → CPU window: C++Builder 5's five-pane CPU view.
//!
//! Disassembly (with the program's source lines interleaved), Registers, Flags, Memory and
//! the Machine Stack each live in a read-only fixed-pitch `Memo`, separated by real
//! `Splitter`s, so the window resizes like the 2002 tool. The register and flag panes colour
//! the values that changed since the last step red through `Memo::highlighter`; the
//! disassembly pane uses the same mark margin and row highlights as the code editor.
//!
//! The machine state itself is the shared `cpu.rs` model; the debug script is `debug.rs`.
//! Messages only leave the window when the user acts: choosing a context-menu command,
//! closing the window, or committing one of its small modal dialogs.

use std::sync::{Arc, Mutex};

use bevel::{
    Align, Bevel, Button, Color, Edit, Font, FormId, Handle, Key, Label, Memo, Menu, MenuItem,
    ModalResult, Modifiers, Panel, Point, ScrollBars, Span, Splitter, Ui,
};

use crate::Msg;
use crate::{CPP_SOURCE, cpu, debug};

/// The five panes, used to choose a context menu and a Go to Address target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Disassembly,
    Registers,
    Flags,
    Memory,
    Stack,
}

/// How the memory pane groups its bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryMode {
    Bytes,
    Words,
    DWords,
}

impl MemoryMode {
    fn units(self) -> usize {
        match self {
            MemoryMode::Bytes => 8,
            MemoryMode::Words => 4,
            MemoryMode::DWords => 2,
        }
    }

    fn width(self) -> usize {
        match self {
            MemoryMode::Bytes => 1,
            MemoryMode::Words => 2,
            MemoryMode::DWords => 4,
        }
    }

    fn title(self) -> &'static str {
        match self {
            MemoryMode::Bytes => "Bytes",
            MemoryMode::Words => "Words",
            MemoryMode::DWords => "DWords",
        }
    }
}

/// A command from a pane's context menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    RunToCurrent,
    GoTo(Pane),
    ToggleBreakpoint,
    Follow,
    Increment,
    Decrement,
    Zero,
    Change,
    Display(MemoryMode),
}

/// The value colour for a register or flag that changed since the last step. An original
/// value chosen to read like C++Builder's red, not sampled from a screenshot.
const CHANGED: Color = Color::rgb(0xB0_00_00);

/// What the register and flag highlighters read. It is shared with the two panes so the
/// changed sets can change without rebuilding the memo callbacks.
#[derive(Default)]
struct Paint {
    registers: Vec<&'static str>,
    flags: Vec<char>,
}

/// The live CPU tool window.
pub struct CpuWindow {
    pub form: FormId,
    pub disassembly: Handle<Memo<Msg>>,
    pub registers: Handle<Memo<Msg>>,
    pub flags: Handle<Memo<Msg>>,
    pub memory: Handle<Memo<Msg>>,
    pub stack: Handle<Memo<Msg>>,
    /// The live register snapshot; context-menu commands edit it until the next step.
    pub regs: cpu::Registers,
    /// The script step the snapshot came from.
    step: Option<usize>,
    pub changed_registers: Vec<&'static str>,
    pub changed_flags: Vec<char>,
    pub memory_base: u32,
    pub memory_mode: MemoryMode,
    image: Vec<u8>,
    paint: Arc<Mutex<Paint>>,
    /// The source line behind each disassembly display row.
    line_source: Vec<Option<usize>>,
    /// The first instruction display row of each script step.
    step_rows: Vec<usize>,
    goto_form: Option<FormId>,
    goto_edit: Option<Handle<Edit<Msg>>>,
    goto_target: Pane,
    change_form: Option<FormId>,
    change_edit: Option<Handle<Edit<Msg>>>,
    change_register: Option<&'static str>,
}

impl CpuWindow {
    /// Builds and shows the tool window, placed over the owner's upper-left area.
    pub fn show(ui: &mut Ui<Msg>, owner: FormId, mono: Option<&Font>) -> Self {
        let position = ui
            .form_rect(owner)
            .map(|rect| (rect.x + 80, rect.y + 60))
            .unwrap_or((120, 80));
        let title = format!("CPU - Thread #0x{:04X}", cpu::THREAD_ID);
        let paint = Arc::new(Mutex::new(Paint::default()));
        let mut form = ui
            .form()
            .caption(title)
            .position(position.0, position.1)
            .size(800, 520)
            .border(bevel::BorderStyle::ToolWindow)
            .on_close(Msg::CpuClosed)
            .on_context_menu(Msg::CpuContext)
            .on_key(|event| {
                if !event.pressed || event.modifiers != Modifiers::NONE {
                    return None;
                }
                match event.key {
                    Key::F(7) => Some(Msg::StepInto),
                    Key::F(8) => Some(Msg::Step),
                    _ => None,
                }
            });

        let top = form.add(
            Panel::new()
                .align(Align::Top)
                .bounds(0, 0, 0, 228)
                .bevel_outer(Bevel::None),
        );
        form.add(
            Splitter::new()
                .align(Align::Top)
                .bounds(0, 0, 0, 4)
                .min_size(60),
        );
        let bottom = form.add(Panel::new().align(Align::Client).bevel_outer(Bevel::None));

        let disassembly = Memo::new("")
            .align(Align::Left)
            .bounds(0, 0, 360, 0)
            .read_only(true)
            .window_background(true)
            .word_wrap(false)
            .mark_margin(18)
            .with_scroll_bars(ScrollBars::Both)
            .with_tab_stops(8);
        let registers = Memo::new("")
            .align(Align::Left)
            .bounds(0, 0, 200, 0)
            .read_only(true)
            .window_background(true)
            .word_wrap(false)
            .with_scroll_bars(ScrollBars::Vertical);
        let flags = Memo::new("")
            .align(Align::Client)
            .read_only(true)
            .window_background(true)
            .word_wrap(false)
            .with_scroll_bars(ScrollBars::Vertical);
        let memory = Memo::new("")
            .align(Align::Left)
            .bounds(0, 0, 540, 0)
            .read_only(true)
            .window_background(true)
            .word_wrap(false)
            .with_scroll_bars(ScrollBars::Both);
        let stack = Memo::new("")
            .align(Align::Client)
            .read_only(true)
            .window_background(true)
            .word_wrap(false)
            .with_scroll_bars(ScrollBars::Both);

        let register_paint = paint.clone();
        let registers = registers.highlighter(move |line, spans| {
            let Some(equals) = line.find('=') else {
                return;
            };
            let name = line[..equals].trim();
            let Ok(paint) = register_paint.lock() else {
                return;
            };
            if paint
                .registers
                .iter()
                .any(|changed| changed.eq_ignore_ascii_case(name))
            {
                spans.push(Span::new(equals + 1, line.len(), CHANGED));
            }
        });
        let flag_paint = paint.clone();
        let flags = flags.highlighter(move |line, spans| {
            let Some(letter) = line.chars().next() else {
                return;
            };
            let Ok(paint) = flag_paint.lock() else {
                return;
            };
            if paint.flags.contains(&letter)
                && let Some(space) = line.find(' ')
            {
                spans.push(Span::new(space + 1, line.len(), CHANGED));
            }
        });

        let disassembly = form.add_to(top, disassembly);
        form.add_to(top, Splitter::new().align(Align::Left).min_size(80));
        let registers = form.add_to(top, registers);
        form.add_to(top, Splitter::new().align(Align::Left).min_size(60));
        let flags = form.add_to(top, flags);
        let memory = form.add_to(bottom, memory);
        form.add_to(bottom, Splitter::new().align(Align::Left).min_size(120));
        let stack = form.add_to(bottom, stack);
        let form = form.id();

        if let Some(font) = mono {
            for handle in [disassembly, registers, flags, memory, stack] {
                ui[handle].set_font(font.clone());
                ui[handle].set_font_size(10);
            }
        }

        {
            let memo = &mut ui[disassembly];
            memo.set_mark_image(debug::BREAK_MARK, Some(debug::breakpoint_image()));
            memo.set_mark_image(debug::EXEC_MARK, Some(debug::execution_image()));
            memo.set_mark_image(debug::DISABLED_MARK, Some(debug::disabled_image()));
        }

        let mut window = Self {
            form,
            disassembly,
            registers,
            flags,
            memory,
            stack,
            regs: cpu::registers(0),
            step: None,
            changed_registers: Vec::new(),
            changed_flags: Vec::new(),
            memory_base: cpu::MEMORY_BASE,
            memory_mode: MemoryMode::Bytes,
            image: cpu::image(),
            paint,
            line_source: Vec::new(),
            step_rows: Vec::new(),
            goto_form: None,
            goto_edit: None,
            goto_target: Pane::Disassembly,
            change_form: None,
            change_edit: None,
            change_register: None,
        };
        window.refresh(ui, &debug::Debugger::default());
        window
    }

    /// Rebuilds every pane from the debugger's stopped step. Programmatic (silent).
    pub fn refresh(&mut self, ui: &mut Ui<Msg>, debugger: &debug::Debugger) {
        let step = debugger.pc.unwrap_or(0).min(cpu::STEP_COUNT - 1);
        if self.step != Some(step) {
            let previous = self.step.map(cpu::registers);
            self.regs = cpu::registers(step);
            if let Some(previous) = previous {
                self.changed_registers = cpu::changed_registers(&previous, &self.regs);
                self.changed_flags = cpu::changed_flags(&previous, &self.regs)
                    .into_iter()
                    .map(cpu::Flag::letter)
                    .collect();
            } else {
                self.changed_registers.clear();
                self.changed_flags.clear();
            }
            self.step = Some(step);
            if let Ok(mut paint) = self.paint.lock() {
                paint.registers.clone_from(&self.changed_registers);
                paint.flags.clone_from(&self.changed_flags);
            }
            ui[self.registers].invalidate_highlighting();
            ui[self.flags].invalidate_highlighting();
        }
        self.refresh_disassembly(ui, debugger);
        self.refresh_registers(ui);
        self.refresh_flags(ui);
        self.refresh_memory(ui);
        self.refresh_stack(ui);
    }

    fn refresh_disassembly(&mut self, ui: &mut Ui<Msg>, debugger: &debug::Debugger) {
        let mut text = String::new();
        let mut line_source = Vec::new();
        let mut step_rows = Vec::new();
        for (step, instructions) in cpu::LISTINGS.iter().enumerate() {
            let line = debug::STEPS[step].line;
            let snippet = CPP_SOURCE.get(line).copied().unwrap_or("").trim();
            let header = format!("Unit1.cpp.{}: {snippet}\n", line + 1);
            for _ in 0..header.matches('\n').count() {
                line_source.push(Some(line));
            }
            text.push_str(&header);
            step_rows.push(line_source.len());
            for instruction in *instructions {
                line_source.push(Some(line));
                text.push_str(&format!(
                    "{:08X} {:<14} {}\n",
                    instruction.address, instruction.bytes, instruction.text
                ));
            }
        }
        if ui[self.disassembly].text() != text {
            ui[self.disassembly].set_text(text.clone());
        }
        self.line_source = line_source;
        self.step_rows = step_rows;
        let step = self.step.unwrap_or(0);
        let current = self.step_rows.get(step).copied().unwrap_or(0);
        let memo = &mut ui[self.disassembly];
        memo.clear_line_marks();
        memo.clear_line_highlights();
        for (row, source) in self.line_source.iter().enumerate() {
            let Some(source) = source else {
                continue;
            };
            if let Some(breakpoint) = debugger.breakpoint(0, *source) {
                let first = self.step_rows.iter().copied().find(|first| *first == row);
                if first.is_some() {
                    memo.set_line_mark(
                        row,
                        Some(if breakpoint.enabled {
                            debug::BREAK_MARK
                        } else {
                            debug::DISABLED_MARK
                        }),
                    );
                    if breakpoint.enabled {
                        memo.set_line_highlight(row, Some((debug::BREAK_BG, debug::BREAK_FG)));
                    }
                }
            }
        }
        memo.add_line_mark(current, debug::EXEC_MARK);
        let text = ui[self.disassembly].text().to_owned();
        let start = line_start(&text, current);
        let end = line_end(&text, current);
        let breakpoint = self
            .line_source
            .get(current)
            .copied()
            .flatten()
            .is_some_and(|line| {
                debugger
                    .breakpoint(0, line)
                    .is_some_and(|breakpoint| breakpoint.enabled)
            });
        if breakpoint {
            // A stopped breakpoint keeps its red band; the green arrow sits over its dot,
            // and the selection would hide the band, so only the caret marks the row.
            if ui[self.disassembly].caret() != start {
                ui[self.disassembly].set_caret(start);
            }
        } else if ui[self.disassembly].selection() != (start, end) {
            // CB5 draws a non-breakpoint current instruction as a selected row: navy with
            // white text, plus the green arrow in the gutter.
            ui[self.disassembly].set_selection(start, end);
        }
    }

    fn refresh_registers(&mut self, ui: &mut Ui<Msg>) {
        let mut text = String::new();
        for (name, value) in self.regs.values() {
            text.push_str(&format!("{name}={value:08X}\n"));
        }
        if ui[self.registers].text() != text {
            ui[self.registers].set_text(text);
        }
    }

    fn refresh_flags(&mut self, ui: &mut Ui<Msg>) {
        let mut text = String::new();
        for flag in cpu::FLAGS {
            let value = u8::from(self.regs.flag(flag));
            text.push_str(&format!("{} {value}\n", flag.letter()));
        }
        if ui[self.flags].text() != text {
            ui[self.flags].set_text(text);
        }
    }

    fn refresh_memory(&mut self, ui: &mut Ui<Msg>) {
        let rows = cpu::dump(
            &self.image,
            self.memory_base,
            24,
            self.memory_mode.units(),
            match self.memory_mode {
                MemoryMode::Bytes => cpu::DumpMode::Bytes,
                MemoryMode::Words => cpu::DumpMode::Words,
                MemoryMode::DWords => cpu::DumpMode::DWords,
            },
        );
        let hex_width = self.memory_mode.units() * self.memory_mode.width() * 3 - 1;
        let mut text = String::new();
        for row in rows {
            text.push_str(&format!(
                "{:08X}  {:<width$}  {}\n",
                row.address,
                row.hex,
                row.ascii,
                width = hex_width
            ));
        }
        if ui[self.memory].text() != text {
            ui[self.memory].set_text(text);
        }
    }

    fn refresh_stack(&mut self, ui: &mut Ui<Msg>) {
        let mut text = String::new();
        for row in cpu::stack() {
            text.push_str(&format!("{:08X}  {:08X}\n", row.address, row.value));
        }
        if ui[self.stack].text() != text {
            ui[self.stack].set_text(text);
        }
    }

    /// The pane under a client-area point, using the disassembly's corner as the client
    /// origin (the form's panes start there).
    pub fn pane_at(&self, ui: &Ui<Msg>, point: Point) -> Option<Pane> {
        let origin = ui.widget_rect(self.disassembly)?.origin();
        let offset = Point::new(-origin.x, -origin.y);
        let inside = |handle| {
            ui.widget_rect(handle)
                .is_some_and(|rect| rect.translate(offset).contains(point))
        };
        if inside(self.disassembly) {
            Some(Pane::Disassembly)
        } else if inside(self.registers) {
            Some(Pane::Registers)
        } else if inside(self.flags) {
            Some(Pane::Flags)
        } else if inside(self.memory) {
            Some(Pane::Memory)
        } else if inside(self.stack) {
            Some(Pane::Stack)
        } else {
            None
        }
    }

    /// The context menu for a pane. The stack pane has none, as in C++Builder.
    pub fn menu(pane: Pane) -> Option<Menu<Msg>> {
        let item = |caption: &str, command: Command| {
            MenuItem::new(caption).on_click(Msg::CpuCommand(command))
        };
        Some(match pane {
            Pane::Disassembly => Menu::new()
                .item(item("Run to &Current", Command::RunToCurrent))
                .item(item("&Go to Address...", Command::GoTo(Pane::Disassembly)))
                .separator()
                .item(item("&Toggle Breakpoint", Command::ToggleBreakpoint))
                .item(item("&Follow", Command::Follow)),
            Pane::Registers => Menu::new()
                .item(item("&Increment", Command::Increment))
                .item(item("&Decrement", Command::Decrement))
                .item(item("&Zero", Command::Zero))
                .separator()
                .item(item("&Change...", Command::Change)),
            Pane::Memory => Menu::new()
                .item(item("&Go to Address...", Command::GoTo(Pane::Memory)))
                .separator()
                .submenu(
                    "Display &As",
                    Menu::new()
                        .item(
                            MenuItem::new("&Bytes")
                                .on_click(Msg::CpuCommand(Command::Display(MemoryMode::Bytes))),
                        )
                        .item(
                            MenuItem::new("&Words")
                                .on_click(Msg::CpuCommand(Command::Display(MemoryMode::Words))),
                        )
                        .item(
                            MenuItem::new("&DWords")
                                .on_click(Msg::CpuCommand(Command::Display(MemoryMode::DWords))),
                        ),
                ),
            Pane::Flags | Pane::Stack => return None,
        })
    }

    /// The source line under the disassembly caret, for Run to Current, Toggle Breakpoint
    /// and Follow.
    pub fn selected_source_line(&self, ui: &Ui<Msg>) -> Option<usize> {
        let line = line_index(ui[self.disassembly].text(), ui[self.disassembly].caret());
        self.line_source.get(line).copied().flatten()
    }

    /// The register named by the registers pane's caret line.
    pub fn selected_register(&self, ui: &Ui<Msg>) -> Option<&'static str> {
        let line = line_index(ui[self.registers].text(), ui[self.registers].caret());
        cpu::REGISTER_NAMES.get(line).copied()
    }

    /// The live value of a register, as the registers pane shows it.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub fn register_value(&self, name: &str) -> Option<u32> {
        self.regs.get(name)
    }

    /// Increments, decrements or zeroes the selected register.
    pub fn adjust_register(&mut self, ui: &mut Ui<Msg>, delta: i64, debugger: &debug::Debugger) {
        let Some(name) = self.selected_register(ui) else {
            return;
        };
        let value = self.regs.get(name).unwrap_or(0);
        let value = match delta {
            0 => 0,
            delta => value.wrapping_add_signed(delta as i32),
        };
        self.regs.set(name, value);
        self.refresh(ui, debugger);
    }

    /// Opens the small Go to Address dialog for a pane.
    pub fn open_goto(&mut self, ui: &mut Ui<Msg>, target: Pane) {
        if self
            .goto_form
            .is_some_and(|form| ui.form_rect(form).is_some())
        {
            return;
        }
        let initial = match target {
            Pane::Memory => format!("{:08X}", self.memory_base),
            _ => format!("{:08X}", self.regs.eip),
        };
        let mut form = ui
            .form()
            .caption("Go to Address")
            .size(304, 128)
            .border(bevel::BorderStyle::Dialog)
            .modal(self.form)
            .centered()
            .on_result(Msg::CpuGotoResult);
        form.add(Label::new("&Address:").bounds(12, 12, 60, 14));
        let edit = form.add(Edit::new(initial).bounds(12, 30, 268, 21));
        form.add(
            Button::new("OK")
                .default(true)
                .modal_result(ModalResult::Ok)
                .bounds(122, 66, 75, 25),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .modal_result(ModalResult::Cancel)
                .bounds(205, 66, 75, 25),
        );
        let id = form.id();
        ui.focus(edit);
        self.goto_form = Some(id);
        self.goto_edit = Some(edit);
        self.goto_target = target;
    }

    /// Applies the Go to Address dialog's result.
    pub fn goto_result(
        &mut self,
        ui: &mut Ui<Msg>,
        result: ModalResult,
        debugger: &debug::Debugger,
    ) {
        let edit = self.goto_edit.take();
        self.goto_form = None;
        if result != ModalResult::Ok {
            return;
        }
        let Some(edit) = edit else {
            return;
        };
        let text = ui[edit].text().to_owned();
        let Some(address) = cpu::parse_address(&text) else {
            return;
        };
        match self.goto_target {
            Pane::Memory => {
                self.memory_base = address;
                self.refresh(ui, debugger);
            }
            _ => {
                let (step, row) = cpu::step_for_address(address);
                self.refresh(ui, debugger);
                self.select_row(ui, step, row);
            }
        }
    }

    /// Opens the Change Register dialog for the selected register.
    pub fn open_change(&mut self, ui: &mut Ui<Msg>) {
        let Some(name) = self.selected_register(ui) else {
            return;
        };
        if self
            .change_form
            .is_some_and(|form| ui.form_rect(form).is_some())
        {
            return;
        }
        let value = self.regs.get(name).unwrap_or(0);
        let mut form = ui
            .form()
            .caption("Change Register")
            .size(304, 128)
            .border(bevel::BorderStyle::Dialog)
            .modal(self.form)
            .centered()
            .on_result(Msg::CpuChangeResult);
        form.add(Label::new(format!("&{name}:").as_str()).bounds(12, 12, 80, 14));
        let edit = form.add(Edit::new(format!("{value:08X}")).bounds(12, 30, 268, 21));
        form.add(
            Button::new("OK")
                .default(true)
                .modal_result(ModalResult::Ok)
                .bounds(122, 66, 75, 25),
        );
        form.add(
            Button::new("Cancel")
                .cancel(true)
                .modal_result(ModalResult::Cancel)
                .bounds(205, 66, 75, 25),
        );
        let id = form.id();
        ui.focus(edit);
        self.change_form = Some(id);
        self.change_edit = Some(edit);
        self.change_register = Some(name);
    }

    /// Applies the Change Register dialog's result.
    pub fn change_result(
        &mut self,
        ui: &mut Ui<Msg>,
        result: ModalResult,
        debugger: &debug::Debugger,
    ) {
        let edit = self.change_edit.take();
        let name = self.change_register.take();
        self.change_form = None;
        if result != ModalResult::Ok {
            return;
        }
        let (Some(edit), Some(name)) = (edit, name) else {
            return;
        };
        let text = ui[edit].text().to_owned();
        let Some(value) = cpu::parse_address(&text) else {
            return;
        };
        self.regs.set(name, value);
        self.refresh(ui, debugger);
    }

    /// Moves the disassembly caret to a script step's instruction row.
    fn select_row(&self, ui: &mut Ui<Msg>, step: usize, row: usize) {
        let Some(first) = self.step_rows.get(step).copied() else {
            return;
        };
        let line = first + row;
        let text = ui[self.disassembly].text().to_owned();
        let start = line_start(&text, line);
        let end = line_end(&text, line);
        ui[self.disassembly].set_selection(start, end);
    }
}

/// Opens (or raises) the CPU window and refreshes it from the stopped step. Programmatic.
pub fn open(
    ui: &mut Ui<Msg>,
    slot: &mut Option<CpuWindow>,
    owner: FormId,
    mono: Option<&Font>,
    debugger: &debug::Debugger,
) {
    let is_open = slot
        .as_ref()
        .is_some_and(|window| ui.form_rect(window.form).is_some());
    if !is_open {
        *slot = Some(CpuWindow::show(ui, owner, mono));
    }
    if let Some(window) = slot {
        window.refresh(ui, debugger);
    }
}

/// Runs a CPU pane's context-menu command. Returns whether the debugger changed (so the
/// caller syncs the code editor, breakpoints and other debug views) and a status line.
pub fn apply(
    ui: &mut Ui<Msg>,
    window: &mut CpuWindow,
    debugger: &mut debug::Debugger,
    command: Command,
) -> (bool, Option<String>) {
    match command {
        Command::GoTo(target) => {
            window.open_goto(ui, target);
            (false, None)
        }
        Command::Change => {
            window.open_change(ui);
            (false, None)
        }
        Command::Increment => {
            window.adjust_register(ui, 1, debugger);
            (false, None)
        }
        Command::Decrement => {
            window.adjust_register(ui, -1, debugger);
            (false, None)
        }
        Command::Zero => {
            window.adjust_register(ui, 0, debugger);
            (false, None)
        }
        Command::Display(mode) => {
            window.memory_mode = mode;
            window.refresh(ui, debugger);
            (false, Some(format!("Memory display: {}", mode.title())))
        }
        Command::Follow => {
            let address = window.regs.esp;
            window.memory_base = address;
            window.refresh(ui, debugger);
            (false, Some(format!("Following ESP = {address:08X}")))
        }
        Command::RunToCurrent => {
            let Some(line) = window.selected_source_line(ui) else {
                return (false, None);
            };
            let Some(step) = debug::STEPS.iter().position(|step| step.line == line) else {
                return (false, None);
            };
            debugger.pc = Some(step);
            debugger.state = debug::State::Stopped;
            debugger
                .events
                .push(format!("Run to Unit1.cpp line {}.", line + 1));
            (true, Some(format!("Ran to Unit1.cpp({})", line + 1)))
        }
        Command::ToggleBreakpoint => {
            let Some(line) = window.selected_source_line(ui) else {
                return (false, None);
            };
            debugger.toggle_breakpoint(0, line);
            let set = debugger.breakpoint(0, line).is_some();
            (
                true,
                Some(format!(
                    "Breakpoint {} at Unit1.cpp line {}",
                    if set { "set" } else { "removed" },
                    line + 1
                )),
            )
        }
    }
}

fn line_index(text: &str, index: usize) -> usize {
    let index = index.min(text.len());
    text[..index].bytes().filter(|byte| *byte == b'\n').count()
}

fn line_start(text: &str, line: usize) -> usize {
    if line == 0 {
        return 0;
    }
    let mut current = 0;
    for (index, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            current += 1;
            if current == line {
                return index + 1;
            }
        }
    }
    text.len()
}

fn line_end(text: &str, line: usize) -> usize {
    let start = line_start(text, line);
    text[start..]
        .find('\n')
        .map_or(text.len(), |offset| start + offset)
}

//! Bevel Workbench's Debug → Windows views: Disassembly, Registers and Memory 1.
//!
//! The Disassembly is a central document whose toolbar row carries an Address combo; the
//! instructions are painted in a read-only fixed-pitch `Memo` with a yellow current-statement
//! arrow and maroon breakpoint dots in the mark margin. Registers is a wrapped-text bottom
//! tool tab whose changed values are red, and Memory 1 is a bottom tool tab with an Address
//! combo and a context menu for 8, 16 or 32 columns.
//!
//! The machine state is the shared `cpu.rs` model. Every mutation here comes from a user
//! action (a menu command, a combo selection or a dialog result); stepping is announced by
//! the main app after it calls [`CpuWindows::refresh`].

use std::sync::{Arc, Mutex};

use bevel::DockHost;
use bevel::{
    Align, Bevel, Button, Color, ComboBox, ComboStyle, Edit, Font, FormBuilder, FormId, Handle,
    Label, Memo, Menu, MenuItem, ModalResult, Panel, Point, ScrollBars, Span, Ui,
};

use crate::Msg;
use crate::{CODE_SOURCE, cpu, debug};

/// The three windows, for context menus and Go to Address targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Disassembly,
    Registers,
    Memory,
}

/// A command from a window's context menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    ToggleBreakpoint,
    GoTo(Pane),
    Follow,
    MemoryColumns(usize),
}

/// Values that changed since the last step, in VS.NET's red. An original colour chosen to
/// read like the 2002 IDE, not sampled from a screenshot.
const CHANGED: Color = Color::rgb(0xC0_00_00);

/// The addresses the Memory 1 Address combo offers.
const MEMORY_ADDRESSES: [u32; 5] = [
    0x0012_F5A0,
    0x0012_F5C0,
    0x0012_F5E0,
    0x0012_F600,
    0x0012_FF60,
];

/// The three VS.NET debug windows and their live state.
pub struct CpuWindows {
    pub doc: Handle<bevel::DockPanel>,
    pub disassembly: Handle<Memo<Msg>>,
    pub address: Handle<ComboBox<Msg>>,
    pub registers_panel: Handle<bevel::DockPanel>,
    pub registers: Handle<Memo<Msg>>,
    pub memory_panel: Handle<bevel::DockPanel>,
    pub memory: Handle<Memo<Msg>>,
    pub memory_address: Handle<ComboBox<Msg>>,
    pub memory_base: u32,
    pub columns: usize,
    /// The registers that changed since the previous step.
    pub changed: Vec<&'static str>,
    step: Option<usize>,
    image: Vec<u8>,
    line_source: Vec<Option<usize>>,
    step_rows: Vec<usize>,
    paint: Arc<Mutex<Vec<&'static str>>>,
    goto_form: Option<FormId>,
    goto_edit: Option<Handle<Edit<Msg>>>,
    goto_target: Pane,
}

impl CpuWindows {
    /// Adds the Disassembly document and the two bottom tool tabs to the dock host.
    pub fn build(
        form: &mut FormBuilder<'_, Msg>,
        outer: Handle<DockHost<Msg>>,
        mono: Option<&Font>,
    ) -> Self {
        let paint = Arc::new(Mutex::new(Vec::new()));
        let addresses: Vec<String> = (0..cpu::STEP_COUNT)
            .map(|step| format!("{:08X}", cpu::step_address(step)))
            .collect();

        let (doc, body) = form.ui().dock_document(
            outer,
            bevel::DockPanel::new("Disassembly").id("disasm"),
            Panel::new().bevel_outer(Bevel::None),
        );
        let address_row = form.add_to(
            body,
            Panel::new()
                .align(Align::Top)
                .bounds(0, 0, 0, 25)
                .bevel_outer(Bevel::None),
        );
        form.add_to(address_row, Label::new("Address:").bounds(4, 5, 50, 14));
        let address = form.add_to(
            address_row,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(addresses)
                .with_selected(0)
                .bounds(58, 2, 140, 21)
                .on_change(|row| Msg::DisasmAddress(row.unwrap_or(0))),
        );
        let disassembly = form.add_to(
            body,
            Memo::new("")
                .align(Align::Client)
                .read_only(true)
                .window_background(true)
                .word_wrap(false)
                .mark_margin(20)
                .with_scroll_bars(ScrollBars::Both)
                .with_tab_stops(8),
        );

        let register_paint = paint.clone();
        let registers = form.ui().dock_tool(
            outer,
            bevel::DockPanel::new("Registers").id("registers"),
            bevel::DockSide::Bottom,
            Memo::new("")
                .read_only(true)
                .window_background(true)
                .word_wrap(true)
                .with_scroll_bars(ScrollBars::Vertical)
                .highlighter(move |line, spans| {
                    let Ok(changed) = register_paint.lock() else {
                        return;
                    };
                    for name in changed.iter() {
                        let prefix = format!("{name} = ");
                        if let Some(start) = line.find(&prefix) {
                            let value = start + prefix.len();
                            spans.push(Span::new(value, value + 8, CHANGED));
                        }
                    }
                }),
        );

        let (memory_panel, memory_body) = form.ui().dock_tool(
            outer,
            bevel::DockPanel::new("Memory 1").id("memory"),
            bevel::DockSide::Bottom,
            Panel::new().bevel_outer(Bevel::None),
        );
        let memory_row = form.add_to(
            memory_body,
            Panel::new()
                .align(Align::Top)
                .bounds(0, 0, 0, 25)
                .bevel_outer(Bevel::None),
        );
        form.add_to(memory_row, Label::new("Address:").bounds(4, 5, 50, 14));
        let memory_address = form.add_to(
            memory_row,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(
                    MEMORY_ADDRESSES
                        .iter()
                        .map(|address| format!("0x{address:08X}")),
                )
                .with_selected(0)
                .bounds(58, 2, 140, 21)
                .on_change(|row| Msg::MemoryAddress(row.unwrap_or(0))),
        );
        let memory = form.add_to(
            memory_body,
            Memo::new("")
                .align(Align::Client)
                .read_only(true)
                .window_background(true)
                .word_wrap(false)
                .with_scroll_bars(ScrollBars::Both),
        );

        if let Some(font) = mono {
            for handle in [disassembly, registers.1, memory] {
                form.ui()[handle].set_font(font.clone());
                form.ui()[handle].set_font_size(10);
            }
        }
        {
            let ui = form.ui();
            let memo = &mut ui[disassembly];
            memo.set_mark_image(debug::BREAK_MARK, Some(debug::breakpoint_image()));
            memo.set_mark_image(debug::EXEC_MARK, Some(debug::execution_image()));
            memo.set_mark_image(debug::DISABLED_MARK, Some(debug::disabled_image()));
        }

        let mut windows = Self {
            doc,
            disassembly,
            address,
            registers_panel: registers.0,
            registers: registers.1,
            memory_panel,
            memory,
            memory_address,
            memory_base: MEMORY_ADDRESSES[0],
            columns: 16,
            changed: Vec::new(),
            step: None,
            image: cpu::image(),
            line_source: Vec::new(),
            step_rows: Vec::new(),
            paint,
            goto_form: None,
            goto_edit: None,
            goto_target: Pane::Disassembly,
        };
        windows.refresh(form.ui(), &debug::Debugger::default());
        // VS.NET opens these windows from Debug → Windows, not at start-up: keep them as
        // closed tabs until the user asks for one.
        form.ui().close_panel(windows.doc);
        form.ui().close_panel(windows.registers_panel);
        form.ui().close_panel(windows.memory_panel);
        windows
    }

    /// Rebuilds the three windows from the debugger's stopped step. Programmatic (silent).
    pub fn refresh(&mut self, ui: &mut Ui<Msg>, debugger: &debug::Debugger) {
        let step = debugger.pc.unwrap_or(0).min(cpu::STEP_COUNT - 1);
        if self.step != Some(step) {
            let previous = self.step.map(cpu::registers);
            let current = cpu::registers(step);
            self.changed = previous
                .map(|previous| cpu::changed_registers(&previous, &current))
                .unwrap_or_default();
            self.step = Some(step);
            if let Ok(mut paint) = self.paint.lock() {
                paint.clone_from(&self.changed);
            }
            ui[self.registers].invalidate_highlighting();
        }
        self.refresh_disassembly(ui, debugger);
        self.refresh_registers(ui);
        self.refresh_memory(ui);
        if ui[self.address].selected() != Some(step) {
            ui[self.address].set_selected(Some(step));
        }
    }

    fn refresh_disassembly(&mut self, ui: &mut Ui<Msg>, debugger: &debug::Debugger) {
        let mut text = String::new();
        let mut line_source = Vec::new();
        let mut step_rows = Vec::new();
        for (step, instructions) in cpu::LISTINGS.iter().enumerate() {
            let line = debug::STEPS[step].line;
            let snippet = CODE_SOURCE.get(line).copied().unwrap_or("").trim();
            let header = format!("Form1.cs.{}: {snippet}\n", line + 1);
            line_source.push(Some(line));
            text.push_str(&header);
            step_rows.push(line_source.len());
            for instruction in *instructions {
                line_source.push(Some(line));
                text.push_str(&format!(
                    "{:08X}  {}\n",
                    instruction.address, instruction.text
                ));
            }
        }
        if ui[self.disassembly].text() != text {
            ui[self.disassembly].set_text(text);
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
            if self.step_rows.contains(&row)
                && debugger.breakpoint(*source).is_some_and(|bp| bp.enabled)
            {
                memo.set_line_mark(row, Some(debug::BREAK_MARK));
            }
        }
        memo.add_line_mark(current, debug::EXEC_MARK);
        let text = ui[self.disassembly].text().to_owned();
        let start = line_start(&text, current);
        if ui[self.disassembly].caret() != start {
            ui[self.disassembly].set_caret(start);
        }
    }

    fn refresh_registers(&mut self, ui: &mut Ui<Msg>) {
        let registers = cpu::registers(self.step.unwrap_or(0));
        let mut text = String::new();
        for (name, value) in registers.values() {
            text.push_str(&format!("{name} = {value:08X}  "));
        }
        if ui[self.registers].text() != text {
            ui[self.registers].set_text(text);
        }
    }

    fn refresh_memory(&mut self, ui: &mut Ui<Msg>) {
        let columns = self.columns;
        let rows = cpu::dump(
            &self.image,
            self.memory_base,
            24,
            columns,
            cpu::DumpMode::Bytes,
        );
        let hex_width = columns * 3 - 1;
        let mut text = String::new();
        for row in rows {
            text.push_str(&format!(
                "0x{:08X}  {:<width$}  {}\n",
                row.address,
                row.hex.to_lowercase(),
                row.ascii,
                width = hex_width
            ));
        }
        if ui[self.memory].text() != text {
            ui[self.memory].set_text(text);
        }
    }

    /// The source line under the disassembly caret.
    pub fn selected_source_line(&self, ui: &Ui<Msg>) -> Option<usize> {
        let line = line_index(ui[self.disassembly].text(), ui[self.disassembly].caret());
        self.line_source.get(line).copied().flatten()
    }

    /// Moves the disassembly caret to a script step's first instruction row.
    pub fn select_step(&self, ui: &mut Ui<Msg>, step: usize) {
        let Some(first) = self.step_rows.get(step).copied() else {
            return;
        };
        let text = ui[self.disassembly].text().to_owned();
        let start = line_start(&text, first);
        let end = line_end(&text, first);
        ui[self.disassembly].set_selection(start, end);
    }

    /// A user choice in the Disassembly Address combo.
    pub fn disasm_address(&self, ui: &mut Ui<Msg>, step: usize) {
        self.select_step(ui, step);
    }

    /// A user choice in the Memory Address combo.
    pub fn memory_address(&mut self, ui: &mut Ui<Msg>, row: usize, debugger: &debug::Debugger) {
        if let Some(address) = MEMORY_ADDRESSES.get(row) {
            self.memory_base = *address;
        }
        self.refresh(ui, debugger);
        if ui[self.memory_address].selected() != Some(row) {
            ui[self.memory_address].set_selected(Some(row));
        }
    }

    /// The pane under a client-area point. `origin` is the main form's client origin.
    pub fn pane_at(&self, ui: &Ui<Msg>, point: Point, origin: Point) -> Option<Pane> {
        let offset = Point::new(-origin.x, -origin.y);
        let inside = |handle| {
            ui.widget_rect(handle)
                .is_some_and(|rect| rect.translate(offset).contains(point))
        };
        if inside(self.disassembly) {
            Some(Pane::Disassembly)
        } else if inside(self.registers) {
            Some(Pane::Registers)
        } else if inside(self.memory) {
            Some(Pane::Memory)
        } else {
            None
        }
    }

    /// The context menu for a pane. Registers keeps the app-wide QuickWatch menu.
    pub fn menu(pane: Pane) -> Option<Menu<Msg>> {
        let item = |caption: &str, command: Command| {
            MenuItem::new(caption).on_click(Msg::CpuCommand(command))
        };
        Some(match pane {
            Pane::Disassembly => Menu::new()
                .item(item("&Toggle Breakpoint", Command::ToggleBreakpoint))
                .item(item("&Go to Address...", Command::GoTo(Pane::Disassembly)))
                .separator()
                .item(item("&Follow", Command::Follow)),
            Pane::Memory => Menu::new()
                .item(item("&Go to Address...", Command::GoTo(Pane::Memory)))
                .separator()
                .submenu(
                    "&Columns",
                    Menu::new()
                        .item(
                            MenuItem::new("&8")
                                .on_click(Msg::CpuCommand(Command::MemoryColumns(8))),
                        )
                        .item(
                            MenuItem::new("&16")
                                .on_click(Msg::CpuCommand(Command::MemoryColumns(16))),
                        )
                        .item(
                            MenuItem::new("&32")
                                .on_click(Msg::CpuCommand(Command::MemoryColumns(32))),
                        ),
                ),
            Pane::Registers => return None,
        })
    }

    /// Opens the small Go to Address dialog for a pane.
    pub fn open_goto(&mut self, ui: &mut Ui<Msg>, owner: FormId, target: Pane) {
        if self
            .goto_form
            .is_some_and(|form| ui.form_rect(form).is_some())
        {
            return;
        }
        let initial = match target {
            Pane::Memory => format!("{:08X}", self.memory_base),
            _ => format!("{:08X}", cpu::registers(self.step.unwrap_or(0)).eip),
        };
        let mut form = ui
            .form()
            .caption("Go to Address")
            .size(304, 128)
            .border(bevel::BorderStyle::Dialog)
            .modal(owner)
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
                let (step, _) = cpu::step_for_address(address);
                self.refresh(ui, debugger);
                self.select_step(ui, step);
            }
        }
    }
}

/// Runs a Disassembly or Memory context-menu command. Returns whether the debugger changed
/// (the caller then syncs the editors and other debug views) and a status line.
pub fn apply(
    ui: &mut Ui<Msg>,
    windows: &mut CpuWindows,
    debugger: &mut debug::Debugger,
    owner: FormId,
    command: Command,
) -> (bool, Option<String>) {
    match command {
        Command::GoTo(target) => {
            windows.open_goto(ui, owner, target);
            (false, None)
        }
        Command::MemoryColumns(columns) => {
            windows.columns = columns;
            windows.refresh(ui, debugger);
            (false, Some(format!("Memory 1: {columns} columns")))
        }
        Command::Follow => {
            let registers = cpu::registers(debugger.pc.unwrap_or(0));
            windows.memory_base = registers.esp;
            windows.refresh(ui, debugger);
            (
                false,
                Some(format!("Following ESP = {:08X}", registers.esp)),
            )
        }
        Command::ToggleBreakpoint => {
            let Some(line) = windows.selected_source_line(ui) else {
                return (false, None);
            };
            debugger.toggle_breakpoint(line);
            let set = debugger.breakpoint(line).is_some();
            (
                true,
                Some(format!(
                    "Breakpoint {} at Form1.cs line {}",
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

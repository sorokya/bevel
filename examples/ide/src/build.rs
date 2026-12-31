//! Bevel Studio's compile progress dialog: the C++Builder 5 "Compiling" box with the
//! project line, status, current/total lines, hint/warning/error counts and a progress bar.
//!
//! The dialog is example code built from bevel labels, a progress bar and a button. The
//! compile itself is simulated by the app timer in `main.rs`; this file never blocks the
//! update loop and only reports what the tick says.

use bevel::{Button, FormId, Handle, Label, ModalResult, ProgressBar, Ui};

use crate::Msg;

/// The open progress box.
pub struct BuildProgress {
    pub form: FormId,
    pub status: Handle<Label>,
    pub current: Handle<Label>,
    pub total: Handle<Label>,
    pub counts: Handle<Label>,
    pub bar: Handle<ProgressBar>,
    pub ok: Handle<Button<Msg>>,
    pub total_lines: usize,
    pub progress_line: usize,
    pub finished: bool,
    pub errors: usize,
}

impl BuildProgress {
    /// Opens the modal box. `OK` starts disabled; the caller enables it when the compile
    /// finishes with errors.
    pub fn show(ui: &mut Ui<Msg>, owner: FormId, project: &str, total_lines: usize) -> Self {
        let mut form = ui
            .form()
            .caption("Compiling")
            .size(368, 176)
            .border(bevel::BorderStyle::Dialog)
            .modal(owner)
            .centered()
            .on_result(Msg::BuildProgressResult);
        let form_id = form.id();
        form.add(
            Label::new(format!("Project: {project}"))
                .bounds(12, 12, 344, 15)
                .show_accel_char(false),
        );
        let status = form.add(
            Label::new("Status: Compiling...")
                .bounds(12, 32, 344, 15)
                .show_accel_char(false),
        );
        let current = form.add(
            Label::new("Current line: 0")
                .bounds(12, 52, 180, 15)
                .show_accel_char(false),
        );
        let total = form.add(
            Label::new(format!("Total lines: {total_lines}"))
                .bounds(196, 52, 160, 15)
                .show_accel_char(false),
        );
        let counts = form.add(
            Label::new("Hints: 0    Warnings: 0    Errors: 0")
                .bounds(12, 72, 344, 15)
                .show_accel_char(false),
        );
        let bar = form.add(
            ProgressBar::horizontal()
                .with_range(0, total_lines.max(1) as i32)
                .with_position(0)
                .bounds(12, 96, 344, 14),
        );
        let ok = form.add(
            Button::new("OK")
                .enabled(false)
                .default(true)
                .modal_result(ModalResult::Ok)
                .bounds(280, 126, 75, 25),
        );
        Self {
            form: form_id,
            status,
            current,
            total,
            counts,
            bar,
            ok,
            total_lines,
            progress_line: 0,
            finished: false,
            errors: 0,
        }
    }

    /// One timer step: moves the line counter and progress bar, and shows the counts found
    /// so far.
    pub fn advance(
        &mut self,
        ui: &mut Ui<Msg>,
        line: usize,
        hints: usize,
        warnings: usize,
        errors: usize,
    ) {
        let line = line.min(self.total_lines);
        ui[self.current].set_caption(format!("Current line: {line}"));
        ui[self.total].set_caption(format!("Total lines: {}", self.total_lines));
        ui[self.bar].set_position(line as i32);
        ui[self.counts].set_caption(format!(
            "Hints: {hints}    Warnings: {warnings}    Errors: {errors}"
        ));
    }

    /// The compile finished: `Status: Done`, all lines counted, the counts final and OK
    /// enabled when there is at least one error.
    pub fn finish(&mut self, ui: &mut Ui<Msg>, hints: usize, warnings: usize, errors: usize) {
        self.finished = true;
        self.errors = errors;
        ui[self.status].set_caption("Status: Done");
        ui[self.current].set_caption(format!("Current line: {}", self.total_lines));
        ui[self.bar].set_position(self.total_lines as i32);
        ui[self.counts].set_caption(format!(
            "Hints: {hints}    Warnings: {warnings}    Errors: {errors}"
        ));
        ui[self.ok].set_enabled(errors > 0);
    }
}

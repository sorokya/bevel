//! Dialog keyboard handling (DESIGN.md §10), modeled on Win32's `IsDialogMessage` and VCL's
//! `CM_DIALOGKEY`: Tab order, arrow keys among siblings, accelerators, Enter and Esc.

use crate::{
    app::{FocusReason, FormId, Ui},
    geometry::Point,
    input::{Key, KeyEvent, types_text},
    widget::{Mnemonic, Role, WidgetId},
};

impl<M: Send + 'static> Ui<M> {
    /// Handles a key going down or up in `form`.
    pub(crate) fn key_event(&mut self, form: FormId, event: &KeyEvent) {
        // A form waiting for a system picker is not a dead end: Esc abandons the picker
        // (its late answer is ignored) and returns the form to normal input; Alt+F4 still
        // closes the form. Other keys wait for the picker.
        #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
        if self.native_picker_blocks(form) {
            let m = event.modifiers;
            if event.pressed && event.key == Key::Escape && !m.ctrl && !m.alt && !m.logo {
                self.cancel_native_picker(form);
                return;
            }
            if !(event.pressed && m.alt && !m.ctrl && event.key == Key::F(4)) {
                return;
            }
        }
        // Esc cancels an in-app drag.
        if event.pressed && event.key == Key::Escape && self.cancel_drag() {
            return;
        }
        // Esc cancels a splitter drag.
        if event.pressed && event.key == Key::Escape && self.drag_bar.is_some() {
            self.drag_bar = None;
            self.drag_cancelled = true;
            self.request_redraw(form);
            return;
        }
        // An open menu takes the keyboard.
        if self.menu.is_some() && self.menu_key(event) {
            if let Some(f) = self.forms.get_mut(form) {
                f.alt_alone = false;
            }
            return;
        }
        // Alt+Space opens the window system menu; Alt+F4 closes the window.
        if event.pressed && event.modifiers.alt && !event.modifiers.ctrl {
            if event.key == Key::Space && self.forms.get(form).is_some_and(|f| f.has_system_menu())
            {
                self.open_system_menu_at_icon(form);
                return;
            }
            if event.key == Key::F(4) {
                self.request_close(form);
                return;
            }
        }
        let Some(f) = self.forms.get_mut(form) else {
            return;
        };
        let m = event.modifiers;
        if event.pressed && event.key == Key::Alt && !f.cues.accel {
            f.cues.accel = true;
            self.request_redraw(form);
        }
        // Alt pressed and released alone highlights the menu bar, as does F10.
        let f = &mut self.forms[form];
        if event.pressed {
            f.alt_alone = event.key == Key::Alt && (f.alt_alone || !event.repeat);
        } else if event.key == Key::Alt && std::mem::take(&mut f.alt_alone) {
            self.toggle_menu_bar(form);
            return;
        }
        if event.pressed && event.key == Key::F(10) && m == crate::input::Modifiers::NONE {
            // An explicit F10 menu shortcut (a debugger's Step Over, as in VS) wins over
            // the Windows menu-bar convention.
            if self.menu_shortcut(form, event) {
                return;
            }
            self.toggle_menu_bar(form);
            return;
        }
        // The context-menu key and Shift+F10 ask for the focused widget's context menu.
        if event.pressed
            && (event.key == Key::ContextMenu
                || (event.key == Key::F(10) && m == crate::input::Modifiers::SHIFT))
        {
            let focus = self.forms[form].focus.filter(|id| self.can_focus(*id));
            let font = self.ui_font().cloned();
            let style = self.ui_text_style();
            let metrics = self.metrics();
            let widget_point = focus.and_then(|id| {
                let entry = self.widgets.get(id)?;
                let local = entry
                    .widget
                    .context_menu_point(font.as_ref(), style, &metrics)
                    .or_else(|| {
                        entry
                            .widget
                            .caret()
                            .map(|caret| Point::new(caret.x, caret.bottom()))
                    })
                    .unwrap_or_else(|| Point::new(entry.rect.width / 2, entry.rect.height / 2));
                Some((id, local, entry.rect.origin() + local))
            });
            let client_point = widget_point.map_or(Point::new(0, 0), |(_, _, client)| client);
            // An app-set form handler keeps precedence (existing apps use it for every
            // right click); otherwise the widget's own or built-in menu opens.
            if self.context_menu_request(form, client_point) {
                return;
            }
            if let Some((id, local, _)) = widget_point
                && self.show_widget_context_menu(form, id, local)
            {
                return;
            }
            return;
        }
        let focus = self.forms[form].focus.filter(|id| self.can_focus(*id));
        let wants = focus
            .and_then(|id| self.widgets.get(id))
            .map(|entry| entry.widget.wants())
            .unwrap_or_default();
        // A text box: it types characters, not just picks items by letter (a list's
        // type-ahead).
        let typing = focus
            .and_then(|id| self.widgets.get(id))
            .is_some_and(|entry| entry.widget.has_caret());
        let plain = !m.ctrl && !m.alt && !m.logo;
        let accelerators_first = self
            .forms
            .get(form)
            .is_some_and(|form| form.accelerators_first);

        // Containers of the focused widget see some keys first: Ctrl+Tab for page controls,
        // and key releases so a dock can end a held-modifier sequence.
        if let Some(focus) = focus {
            let ancestry: Vec<WidgetId> = std::iter::successors(Some(focus), |id| {
                self.widgets.get(*id).and_then(|e| e.parent)
            })
            .collect();
            for id in ancestry {
                if self.is_usable(id)
                    && self
                        .with_widget(id, |widget, cx| widget.dialog_key(event, cx))
                        .unwrap_or(false)
                {
                    if event.pressed {
                        self.show_focus_cues(form);
                    }
                    return;
                }
            }
        }

        if event.pressed && self.form_key_first(form, event) {
            return;
        }

        if event.pressed {
            match event.key {
                Key::Tab
                    if plain
                        && !focus
                            .and_then(|id| self.widgets.get(id))
                            .is_some_and(|entry| entry.widget.takes_tab(m.shift)) =>
                {
                    let next = self.next_tab_stop(form, focus, m.shift);
                    self.show_focus_cues(form);
                    if next.is_some() {
                        self.set_focus(form, next, FocusReason::Keyboard);
                    }
                    return;
                }
                Key::Left | Key::Right | Key::Up | Key::Down if plain && !m.shift => {
                    if !wants.arrows {
                        let back = matches!(event.key, Key::Left | Key::Up);
                        self.show_focus_cues(form);
                        if let Some(next) = focus.and_then(|id| self.next_sibling(id, back)) {
                            self.set_focus(form, Some(next), FocusReason::Keyboard);
                            if self.role(next) == Some(Role::RadioButton) {
                                self.with_widget(next, |widget, cx| widget.activate(cx));
                            }
                        }
                        return;
                    }
                }
                Key::Enter if !m.command() && !m.alt && !wants.all_keys && !wants.enter => {
                    // Without a default button (a main window, not a dialog), Enter goes to
                    // the focused widget: a list view opens its item.
                    if let Some(button) = self.default_button(form) {
                        self.with_widget(button, |widget, cx| widget.activate(cx));
                        return;
                    }
                }
                _ => {}
            }
        }

        // A form with accelerators_first offers its menu shortcuts and on_key handler to a
        // focused text control first, like Win32's TranslateAccelerator. Plain typing and
        // the text controls' clipboard/select-all keys always stay with the control, and
        // Esc still goes to the control first.
        let mut shortcut_checked = false;
        let mut on_key_checked = false;
        if event.pressed
            && typing
            && accelerators_first
            && event.key != Key::Escape
            && !is_text_local_key(event)
        {
            shortcut_checked = true;
            if self.menu_shortcut(form, event) {
                return;
            }
            on_key_checked = true;
            if self.form_key(form, event) {
                return;
            }
        }
        // A Canvas or Viewport with an on_key handler (a map editor's view) gets keys
        // before matching menu shortcuts, as text boxes keep their editing keys: tool keys
        // (B/E/G/I/S) and Ctrl+C/X/V/Ctrl+Z reach the focused view, and a key its handler
        // declines still falls through to the menu and the form's on_key.
        let keys_first = !typing && wants.keys_first;
        let mut widget_checked = false;
        if keys_first {
            widget_checked = true;
            let handled = focus
                .and_then(|id| self.with_widget(id, |widget, cx| widget.key(event, cx)))
                .unwrap_or(false);
            if handled && event.pressed && is_focus_cue_key(event.key) {
                self.show_focus_cues(form);
            }
            if handled || !event.pressed {
                return;
            }
        }
        // Menu shortcuts (Ctrl+S) come before the focused widget's keys, except in text
        // boxes, which keep their editing keys (Ctrl+C, Del).
        if event.pressed && !typing && event.key != Key::Escape && self.menu_shortcut(form, event) {
            return;
        }
        let handled = if widget_checked {
            false
        } else {
            focus
                .and_then(|id| self.with_widget(id, |widget, cx| widget.key(event, cx)))
                .unwrap_or(false)
        };
        // Moving through a list from the keyboard reveals the focus rectangle, as Win2000's
        // lists do (`WM_CHANGEUISTATE`).
        if handled && event.pressed && is_focus_cue_key(event.key) {
            self.show_focus_cues(form);
        }
        if handled || !event.pressed {
            return;
        }
        if typing
            && !shortcut_checked
            && event.key != Key::Escape
            && self.menu_shortcut(form, event)
        {
            return;
        }
        // A form-level accelerator (a tool window's F7/F8) runs after the focused control
        // and the menu shortcuts decline the key (unless accelerators_first offered it
        // first).
        if !on_key_checked && self.form_key(form, event) {
            return;
        }
        // Esc reaches the focused widget and the form's on_key handler first; only when
        // neither handled it does it click the dialog's cancel button. Widgets with
        // all_keys (an open drop-down, picker or grid editor) own Esc themselves.
        if event.key == Key::Escape && plain && !wants.all_keys {
            if let Some(button) = self.cancel_button(form) {
                self.with_widget(button, |widget, cx| widget.activate(cx));
            }
            return;
        }

        if let Key::Char(c) = event.key {
            // On macOS Option+letter types characters (é, ñ, ©), so in a text box it types
            // and is no accelerator; elsewhere (lists included) it works as Alt+letter does
            // on Windows.
            let alt_only = m.alt && !m.ctrl && !m.logo && !(crate::is_macos() && typing);
            // Tab captions first (VCL's CM_DIALOGCHAR goes to every control).
            if alt_only || (plain && !wants.chars) {
                for id in self.tab_sequence(form) {
                    if self.is_usable(id)
                        && self
                            .with_widget(id, |widget, cx| widget.dialog_char(c, cx))
                            .unwrap_or(false)
                    {
                        if alt_only && let Some(f) = self.forms.get_mut(form) {
                            f.cues.accel = true;
                        }
                        return;
                    }
                }
            }
            if alt_only || (plain && !wants.chars) {
                let matches = self.mnemonic_matches(form, c, focus);
                if let Some(target) = matches.first().copied() {
                    if alt_only && let Some(f) = self.forms.get_mut(form) {
                        f.cues.accel = true;
                    }
                    if matches.len() > 1 {
                        // Duplicate controls sharing a letter cycle the focus without
                        // activating anything; proxy mnemonics (labels, group boxes) keep
                        // their first match's FocusNext action.
                        let clicks = matches
                            .iter()
                            .filter(|id| {
                                self.widgets[**id]
                                    .widget
                                    .mnemonic()
                                    .is_some_and(|(_, action)| action == Mnemonic::Click)
                            })
                            .count();
                        if clicks > 1 {
                            if let Some(next) = matches.into_iter().find(|id| self.can_focus(*id)) {
                                self.set_focus(form, Some(next), FocusReason::Keyboard);
                            }
                        } else {
                            self.mnemonic(form, target);
                        }
                    } else {
                        self.mnemonic(form, target);
                    }
                    return;
                }
            }
            // No control has the letter: the menu bar might (VCL asks controls first).
            if alt_only && self.menu_bar_accelerator(form, c) {
                return;
            }
        }

        if wants.chars
            && types_text(m)
            && let (Some(id), Some(text)) = (focus, &event.text)
        {
            self.with_widget(id, |widget, cx| widget.text(text, cx));
        }
    }

    /// Offers `event` to the form's pre-widget `on_key_first` handler.
    fn form_key_first(&mut self, form: FormId, event: &KeyEvent) -> bool {
        let Some(message) = self
            .forms
            .get(form)
            .and_then(|form| form.on_key_first.as_ref())
            .and_then(|handler| handler(event))
        else {
            return false;
        };
        self.queue.push_back(message);
        true
    }

    /// Offers `event` to the form's `on_key` handler, queueing a message when it handles
    /// the key. Returns whether it did.
    fn form_key(&mut self, form: FormId, event: &KeyEvent) -> bool {
        let Some(message) = self
            .forms
            .get(form)
            .and_then(|form| form.on_key.as_ref())
            .and_then(|handler| handler(event))
        else {
            return false;
        };
        self.queue.push_back(message);
        true
    }

    /// The first widget inside `container` that Tab stops at.
    pub(crate) fn first_tab_stop(&self, form: FormId, container: WidgetId) -> Option<WidgetId> {
        let mut stack = self.siblings_in_tab_order(form, Some(container));
        stack.reverse();
        while let Some(id) = stack.pop() {
            if self.is_tab_stop(id) {
                return Some(id);
            }
            let mut children = self.siblings_in_tab_order(form, Some(id));
            children.reverse();
            stack.extend(children);
        }
        None
    }

    fn show_focus_cues(&mut self, form: FormId) {
        if let Some(f) = self.forms.get_mut(form)
            && !f.cues.focus
        {
            f.cues.focus = true;
            self.request_redraw(form);
        }
    }

    pub(crate) fn role(&self, id: WidgetId) -> Option<Role> {
        self.widgets
            .get(id)
            .map(|entry| entry.widget.accessible_info().role)
    }

    /// Whether `parent` lies inside a visual-tab-order scope.
    fn visual_tab_order_in(&self, parent: WidgetId) -> bool {
        let mut current = Some(parent);
        while let Some(id) = current {
            let Some(entry) = self.widgets.get(id) else {
                return false;
            };
            if entry.widget.base().visual_tab_order {
                return true;
            }
            current = entry.parent;
        }
        false
    }

    /// The children of a widget's parent (or the form's top-level widgets) in tab order.
    fn siblings_in_tab_order(&self, form: FormId, parent: Option<WidgetId>) -> Vec<WidgetId> {
        let children = match parent {
            Some(parent) => self.widgets.get(parent).map(|e| e.children.clone()),
            None => self.forms.get(form).map(|f| f.children.clone()),
        }
        .unwrap_or_default();
        if parent.is_some_and(|parent| self.visual_tab_order_in(parent)) {
            let mut ordered: Vec<(i32, i32, usize, WidgetId)> = children
                .into_iter()
                .enumerate()
                .map(|(index, id)| {
                    let rect = self
                        .widgets
                        .get(id)
                        .map_or(Default::default(), |entry| entry.rect);
                    (rect.y, rect.x, index, id)
                })
                .collect();
            ordered.sort_unstable();
            return ordered.into_iter().map(|(_, _, _, id)| id).collect();
        }
        let mut ordered: Vec<(i64, usize, WidgetId)> = children
            .into_iter()
            .enumerate()
            .map(|(index, id)| {
                let order = self.widgets[id].widget.base().tab_order;
                (order.map_or(index as i64, i64::from), index, id)
            })
            .collect();
        ordered.sort();
        ordered.into_iter().map(|(_, _, id)| id).collect()
    }

    /// Every widget under `container` (or `form` when `None`), depth first in tab order.
    fn tab_sequence_from(&self, form: FormId, container: Option<WidgetId>) -> Vec<WidgetId> {
        let mut out = Vec::new();
        let mut stack: Vec<WidgetId> = self.siblings_in_tab_order(form, container);
        stack.reverse();
        while let Some(id) = stack.pop() {
            out.push(id);
            let mut children = self.siblings_in_tab_order(form, Some(id));
            children.reverse();
            stack.extend(children);
        }
        out
    }

    /// Every widget of `form`, depth first in tab order.
    fn tab_sequence(&self, form: FormId) -> Vec<WidgetId> {
        self.tab_sequence_from(form, None)
    }

    /// The innermost focus scope containing `id`, including `id` itself.
    fn focus_scope_of(&self, id: WidgetId) -> Option<WidgetId> {
        let mut current = Some(id);
        while let Some(id) = current {
            let entry = self.widgets.get(id)?;
            if entry.widget.base().focus_scope {
                return Some(id);
            }
            current = entry.parent;
        }
        None
    }

    /// Whether Tab stops at the widget. Among radio buttons with the same parent only the
    /// checked one does (or the first, if none is checked), as in VCL.
    fn is_tab_stop(&self, id: WidgetId) -> bool {
        let Some(entry) = self.widgets.get(id) else {
            return false;
        };
        if !self.can_focus(id) {
            return false;
        }
        let widget = &entry.widget;
        if let Some(explicit) = widget.base().tab_stop {
            return explicit;
        }
        match widget.radio_checked() {
            Some(true) => true,
            Some(false) => {
                let radios: Vec<WidgetId> = self
                    .sibling_group(entry.form, entry.parent, id)
                    .into_iter()
                    .filter(|s| {
                        self.widgets[*s].widget.radio_checked().is_some() && self.can_focus(*s)
                    })
                    .collect();
                let any_checked = radios
                    .iter()
                    .any(|s| self.widgets[*s].widget.radio_checked() == Some(true));
                !any_checked && radios.first() == Some(&id)
            }
            None => widget.default_tab_stop(),
        }
    }

    /// The next (or previous) tab stop after `from`, wrapping around.
    pub(crate) fn next_tab_stop(
        &self,
        form: FormId,
        from: Option<WidgetId>,
        back: bool,
    ) -> Option<WidgetId> {
        let scope = from.and_then(|from| self.focus_scope_of(from));
        let mut sequence = self.tab_sequence_from(form, scope);
        if back {
            sequence.reverse();
        }
        let start = from
            .and_then(|from| sequence.iter().position(|id| *id == from))
            .map_or(0, |i| i + 1);
        let n = sequence.len();
        (0..n)
            .map(|i| sequence[(start + i) % n])
            .find(|id| self.is_tab_stop(*id))
    }

    /// The next (or previous) focusable sibling of `id` within its arrow-key group, wrapping
    /// around inside the group only (Win32's `GetNextDlgGroupItem` and `WS_GROUP`).
    fn next_sibling(&self, id: WidgetId, back: bool) -> Option<WidgetId> {
        let entry = self.widgets.get(id)?;
        let mut siblings = self.sibling_group(entry.form, entry.parent, id);
        siblings.retain(|s| *s == id || self.can_focus(*s));
        if back {
            siblings.reverse();
        }
        let i = siblings.iter().position(|s| *s == id)?;
        let next = siblings[(i + 1) % siblings.len()];
        (next != id).then_some(next)
    }

    /// The siblings of `id` in tab order from its group's first control (the previous
    /// `WS_GROUP` control, or the container's first) to the next group's start.
    fn sibling_group(&self, form: FormId, parent: Option<WidgetId>, id: WidgetId) -> Vec<WidgetId> {
        let siblings = self.siblings_in_tab_order(form, parent);
        let Some(i) = siblings.iter().position(|s| *s == id) else {
            return Vec::new();
        };
        let start = siblings[..=i]
            .iter()
            .rposition(|s| self.widgets[*s].widget.base().group)
            .unwrap_or(0);
        let end = siblings[i + 1..]
            .iter()
            .position(|s| self.widgets[*s].widget.base().group)
            .map_or(siblings.len(), |offset| i + 1 + offset);
        siblings[start..end].to_vec()
    }

    /// The widgets whose `&` letter is `c`, in tab order after `from` and wrapping, so
    /// repeated presses cycle through widgets that share a letter.
    fn mnemonic_matches(&self, form: FormId, c: char, from: Option<WidgetId>) -> Vec<WidgetId> {
        let sequence = self.tab_sequence(form);
        let start = from
            .and_then(|from| sequence.iter().position(|id| *id == from))
            .map_or(0, |i| i + 1);
        let n = sequence.len();
        let c = c.to_lowercase().next().unwrap_or(c);
        (0..n)
            .map(|i| sequence[(start + i) % n])
            .filter(|id| {
                self.is_usable(*id)
                    && self
                        .widgets
                        .get(*id)
                        .and_then(|entry| entry.widget.mnemonic())
                        .is_some_and(|(letter, _)| letter == c)
            })
            .collect()
    }

    /// Carries out a widget's accelerator.
    fn mnemonic(&mut self, form: FormId, target: WidgetId) {
        let Some((_, action)) = self.widgets.get(target).and_then(|e| e.widget.mnemonic()) else {
            return;
        };
        match action {
            Mnemonic::Click => {
                if self.can_focus(target) {
                    self.set_focus(form, Some(target), FocusReason::Keyboard);
                }
                self.with_widget(target, |widget, cx| widget.activate(cx));
            }
            Mnemonic::FocusNext => {
                // The next widget after the label (or group box) that can take the focus.
                let sequence = self.tab_sequence(form);
                let start = sequence
                    .iter()
                    .position(|id| *id == target)
                    .map_or(0, |i| i + 1);
                let next = sequence[start.min(sequence.len())..]
                    .iter()
                    .copied()
                    .find(|id| self.can_focus(*id));
                if let Some(next) = next {
                    self.set_focus(form, Some(next), FocusReason::Keyboard);
                    if self.role(next) == Some(Role::RadioButton) {
                        self.with_widget(next, |widget, cx| widget.activate(cx));
                    }
                }
            }
        }
    }

    /// The button Enter clicks: the focused push button, or else the form's default button.
    pub(crate) fn default_button(&self, form: FormId) -> Option<WidgetId> {
        let focus = self.forms.get(form)?.focus;
        if let Some(focus) = focus
            && self.can_focus(focus)
            && self.widgets[focus].widget.is_push_button()
        {
            return Some(focus);
        }
        self.tab_sequence(form)
            .into_iter()
            .find(|id| self.widgets[*id].widget.is_default() && self.is_usable(*id))
    }

    /// The button Esc clicks.
    fn cancel_button(&self, form: FormId) -> Option<WidgetId> {
        self.tab_sequence(form)
            .into_iter()
            .find(|id| self.widgets[*id].widget.is_cancel() && self.is_usable(*id))
    }
}

/// Whether a key handled by a widget reveals the focus rectangle (navigation keys).
fn is_focus_cue_key(key: Key) -> bool {
    matches!(
        key,
        Key::Tab
            | Key::Up
            | Key::Down
            | Key::Left
            | Key::Right
            | Key::Home
            | Key::End
            | Key::PageUp
            | Key::PageDown
    )
}

/// Whether `event` belongs to a focused text control even when [`FormBuilder::accelerators_first`](crate::FormBuilder::accelerators_first)
/// is on: plain typing and the clipboard/select-all shortcuts stay local.
fn is_text_local_key(event: &KeyEvent) -> bool {
    let m = event.modifiers;
    if types_text(m) && matches!(event.key, Key::Char(_) | Key::Space) {
        return true;
    }
    match event.key {
        Key::Char('a' | 'c' | 'x' | 'v') if m.command() => true,
        Key::Insert if m.command() || m.shift => true,
        Key::Delete if m.shift => true,
        Key::Backspace | Key::Delete | Key::Home | Key::End if !m.alt => true,
        _ => false,
    }
}

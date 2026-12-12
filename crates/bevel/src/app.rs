//! The application model (DESIGN.md §3): a retained set of forms changed through `Ui`, with
//! events delivered to the app as messages.

use std::{
    collections::VecDeque,
    ops::{Index, IndexMut},
    sync::{Arc, Mutex},
};

use slotmap::SlotMap;
use winit::event_loop::EventLoopProxy;

use crate::{
    frame::{FrameLayout, WindowState},
    geometry::{Point, Rect, Size},
    text::Font,
    theme::classic::Scheme,
    widget::{Handle, Widget, WidgetId, downcast_mut, downcast_ref},
};

/// A bevel application.
///
/// `init` builds the initial forms; `update` reacts to each message.
pub trait Application: Sized + 'static {
    /// The app's message type: everything that can happen, as values.
    type Message: Send + 'static;

    fn init(ui: &mut Ui<Self::Message>) -> Self;

    fn update(&mut self, message: Self::Message, ui: &mut Ui<Self::Message>);
}

slotmap::new_key_type! {
    /// Identifies a form (a top-level window).
    pub struct FormId;
}

/// Gives access to the user interface from `init` and `update`.
pub struct Ui<M> {
    pub(crate) forms: SlotMap<FormId, Form<M>>,
    /// Forms in creation order (slotmap iteration order is not creation order).
    pub(crate) order: Vec<FormId>,
    /// Messages produced by the UI itself (for example close requests).
    pub(crate) queue: VecDeque<M>,
    pub(crate) inbox: Arc<Mutex<VecDeque<M>>>,
    /// Wakes the event loop; `None` in tests, where there is no event loop.
    pub(crate) proxy: Option<EventLoopProxy>,
    pub(crate) widgets: SlotMap<WidgetId, WidgetEntry<M>>,
    pub(crate) scheme: Scheme,
    pub(crate) font: Option<Font>,
    /// Set by `set_font`; the platform layer drops its cached glyphs and clears it.
    pub(crate) font_changed: bool,
    /// Set whenever something visible in every window changed; the platform layer repaints
    /// and clears it.
    pub(crate) dirty: bool,
    /// Forms with a changed widget, to repaint.
    pub(crate) redraw: Vec<FormId>,
}

pub(crate) struct WidgetEntry<M> {
    pub form: FormId,
    pub widget: Box<dyn Widget<M>>,
}

pub(crate) struct Form<M> {
    pub caption: String,
    /// Outer bounds. The position is only used for virtual windows and as a placement hint for
    /// native ones.
    pub bounds: Rect,
    pub positioned: bool,
    pub state: WindowState,
    pub on_close: Option<Box<dyn Fn() -> M>>,
    pub closed: bool,
    /// Widgets, bottom to top.
    pub children: Vec<WidgetId>,
    /// The widget with the keyboard focus.
    pub focus: Option<WidgetId>,
}

impl<M> Form<M> {
    /// The client size for the form's current outer size, ignoring its window state.
    pub fn normal_client_size(&self) -> Size {
        FrameLayout::new(
            Rect::from_origin_size(Point::default(), self.bounds.size()),
            WindowState::Normal,
        )
        .client
        .size()
    }
}

impl<M: Send + 'static> Ui<M> {
    pub(crate) fn new(proxy: Option<EventLoopProxy>) -> Self {
        Self {
            forms: SlotMap::with_key(),
            order: Vec::new(),
            queue: VecDeque::new(),
            inbox: Arc::default(),
            proxy,
            widgets: SlotMap::with_key(),
            scheme: Scheme::default(),
            font: None,
            font_changed: false,
            dirty: true,
            redraw: Vec::new(),
        }
    }

    /// Creates a new form. Configure it with the returned builder.
    pub fn form(&mut self) -> FormBuilder<'_, M> {
        let id = self.forms.insert(Form {
            caption: String::new(),
            bounds: Rect::new(0, 0, 400, 300),
            positioned: false,
            state: WindowState::Normal,
            on_close: None,
            closed: false,
            children: Vec::new(),
            focus: None,
        });
        self.order.push(id);
        self.dirty = true;
        FormBuilder { ui: self, id }
    }

    /// Closes a form. When the last form closes, the app exits.
    pub fn close(&mut self, form: FormId) {
        if let Some(form) = self.forms.get_mut(form) {
            form.closed = true;
            self.dirty = true;
        }
    }

    /// Sets a form's caption.
    pub fn set_caption(&mut self, form: FormId, caption: impl Into<String>) {
        if let Some(form) = self.forms.get_mut(form) {
            form.caption = caption.into();
            self.dirty = true;
        }
    }

    /// Switches the color scheme for the whole app.
    pub fn set_scheme(&mut self, scheme: Scheme) {
        self.scheme = scheme;
        self.dirty = true;
    }

    pub fn scheme(&self) -> &Scheme {
        &self.scheme
    }

    /// Sets the font all text is drawn with. bevel ships without fonts (DESIGN.md §9.2): until
    /// one is set, no text is drawn.
    pub fn set_font(&mut self, font: Font) {
        self.font = Some(font);
        self.font_changed = true;
        self.dirty = true;
    }

    pub fn font(&self) -> Option<&Font> {
        self.font.as_ref()
    }

    /// The widget behind `handle`, or `None` if it was removed. Like `ui[handle]`, this
    /// repaints the widget's window.
    pub fn get<W: Widget<M>>(&mut self, handle: Handle<W>) -> Option<&mut W> {
        let entry = self.widgets.get_mut(handle.id)?;
        if !self.redraw.contains(&entry.form) {
            self.redraw.push(entry.form);
        }
        downcast_mut(&mut *entry.widget)
    }

    /// Removes a widget from its form. Its handle becomes stale.
    pub fn remove<W: Widget<M>>(&mut self, handle: Handle<W>) {
        if let Some(entry) = self.widgets.remove(handle.id)
            && let Some(form) = self.forms.get_mut(entry.form)
        {
            form.children.retain(|id| *id != handle.id);
            if form.focus == Some(handle.id) {
                form.focus = None;
            }
            self.redraw.push(entry.form);
        }
    }

    /// Returns a sender that other threads can use to deliver messages to `update`.
    pub fn sender(&self) -> Sender<M> {
        Sender {
            inbox: self.inbox.clone(),
            proxy: self.proxy.clone(),
        }
    }

    /// Asks to close `form`: sends its close message if it has one, otherwise closes it.
    pub(crate) fn request_close(&mut self, id: FormId) {
        let Some(form) = self.forms.get(id) else {
            return;
        };
        match &form.on_close {
            Some(message) => {
                let message = message();
                self.queue.push_back(message);
            }
            None => self.close(id),
        }
    }

    /// Takes the next pending message, UI messages first.
    pub(crate) fn next_message(&mut self) -> Option<M> {
        self.queue.pop_front().or_else(|| {
            self.inbox
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .pop_front()
        })
    }

    /// Forms that are open, in creation order.
    pub(crate) fn open_forms(&self) -> impl Iterator<Item = FormId> + '_ {
        self.order
            .iter()
            .copied()
            .filter(|id| self.forms.get(*id).is_some_and(|form| !form.closed))
    }

    /// Removes closed forms and returns their ids.
    pub(crate) fn remove_closed(&mut self) -> Vec<FormId> {
        let closed: Vec<_> = self
            .order
            .iter()
            .copied()
            .filter(|id| self.forms.get(*id).is_some_and(|form| form.closed))
            .collect();
        for id in &closed {
            if let Some(form) = self.forms.remove(*id) {
                for child in form.children {
                    self.widgets.remove(child);
                }
            }
        }
        self.order.retain(|id| self.forms.contains_key(*id));
        closed
    }
}

/// Configures a form created by [`Ui::form`].
pub struct FormBuilder<'a, M> {
    ui: &'a mut Ui<M>,
    id: FormId,
}

impl<M: 'static> FormBuilder<'_, M> {
    fn form(&mut self) -> &mut Form<M> {
        &mut self.ui.forms[self.id]
    }

    /// The text in the form's caption bar.
    pub fn caption(mut self, caption: impl Into<String>) -> Self {
        self.form().caption = caption.into();
        self
    }

    /// The form's outer size in logical pixels, including its frame (like VCL's
    /// `Width`/`Height`). Widgets' anchors keep their distances from the edges of this size.
    pub fn size(mut self, width: i32, height: i32) -> Self {
        let size = Size::new(width, height);
        self.form().bounds = Rect::from_origin_size(self.form().bounds.origin(), size);
        let client = self.form().normal_client_size();
        let ui = &mut *self.ui;
        for id in &ui.forms[self.id].children {
            if let Some(entry) = ui.widgets.get_mut(*id) {
                entry.widget.base_mut().design_parent = Some(client);
            }
        }
        self
    }

    /// Adds a widget to the form. Its bounds are relative to the form's client area.
    pub fn add<W: Widget<M>>(&mut self, mut widget: W) -> Handle<W> {
        widget.base_mut().design_parent = Some(self.form().normal_client_size());
        let id = self.ui.widgets.insert(WidgetEntry {
            form: self.id,
            widget: Box::new(widget),
        });
        self.form().children.push(id);
        self.ui.dirty = true;
        Handle::new(id)
    }

    /// The form's position in logical pixels. Without one, the platform places it.
    pub fn position(mut self, x: i32, y: i32) -> Self {
        let form = self.form();
        form.bounds = Rect::from_origin_size(Point::new(x, y), form.bounds.size());
        form.positioned = true;
        self
    }

    /// Sends `message` when the user asks to close the form (close button, Alt+F4, ...), instead
    /// of closing it. Call [`Ui::close`] from `update` to actually close it.
    pub fn on_close(mut self, message: M) -> Self
    where
        M: Clone + 'static,
    {
        self.form().on_close = Some(Box::new(move || message.clone()));
        self
    }

    /// The new form's id.
    pub fn id(&self) -> FormId {
        self.id
    }
}

impl<M: Send + 'static, W: Widget<M>> Index<Handle<W>> for Ui<M> {
    type Output = W;

    /// # Panics
    ///
    /// If the widget was removed; use [`Ui::get`] for handles that may be stale.
    fn index(&self, handle: Handle<W>) -> &W {
        self.widgets
            .get(handle.id)
            .and_then(|entry| downcast_ref(&*entry.widget))
            .expect("the widget was removed")
    }
}

impl<M: Send + 'static, W: Widget<M>> IndexMut<Handle<W>> for Ui<M> {
    /// Gives mutable access to a widget and repaints its window.
    ///
    /// # Panics
    ///
    /// If the widget was removed; use [`Ui::get`] for handles that may be stale.
    fn index_mut(&mut self, handle: Handle<W>) -> &mut W {
        self.get(handle).expect("the widget was removed")
    }
}

/// Delivers messages to the app's `update` from any thread. Created by [`Ui::sender`].
pub struct Sender<M> {
    inbox: Arc<Mutex<VecDeque<M>>>,
    proxy: Option<EventLoopProxy>,
}

impl<M> Clone for Sender<M> {
    fn clone(&self) -> Self {
        Self {
            inbox: self.inbox.clone(),
            proxy: self.proxy.clone(),
        }
    }
}

impl<M> Sender<M> {
    /// Queues `message` and wakes the UI thread.
    pub fn send(&self, message: M) {
        self.inbox
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push_back(message);
        if let Some(proxy) = &self.proxy {
            proxy.wake_up();
        }
    }
}

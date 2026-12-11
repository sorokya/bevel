//! The application model (DESIGN.md §3): a retained set of forms changed through `Ui`, with
//! events delivered to the app as messages.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

use slotmap::SlotMap;
use winit::event_loop::EventLoopProxy;

use crate::{
    frame::WindowState,
    geometry::{Point, Rect, Size},
    theme::classic::Scheme,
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
    pub(crate) proxy: EventLoopProxy,
    pub(crate) scheme: Scheme,
    /// Set whenever something visible changed; the platform layer repaints and clears it.
    pub(crate) dirty: bool,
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
}

impl<M: Send + 'static> Ui<M> {
    pub(crate) fn new(proxy: EventLoopProxy) -> Self {
        Self {
            forms: SlotMap::with_key(),
            order: Vec::new(),
            queue: VecDeque::new(),
            inbox: Arc::default(),
            proxy,
            scheme: Scheme::default(),
            dirty: true,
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
            self.forms.remove(*id);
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

impl<M> FormBuilder<'_, M> {
    fn form(&mut self) -> &mut Form<M> {
        &mut self.ui.forms[self.id]
    }

    /// The text in the form's caption bar.
    pub fn caption(mut self, caption: impl Into<String>) -> Self {
        self.form().caption = caption.into();
        self
    }

    /// The form's outer size in logical pixels, including its frame (like VCL's
    /// `Width`/`Height`).
    pub fn size(mut self, width: i32, height: i32) -> Self {
        let size = Size::new(width, height);
        self.form().bounds = Rect::from_origin_size(self.form().bounds.origin(), size);
        self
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

/// Delivers messages to the app's `update` from any thread. Created by [`Ui::sender`].
pub struct Sender<M> {
    inbox: Arc<Mutex<VecDeque<M>>>,
    proxy: EventLoopProxy,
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
        self.proxy.wake_up();
    }
}

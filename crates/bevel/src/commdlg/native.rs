//! Native system file and folder pickers behind the `native-dialogs` feature.
//!
//! Uses `rfd`'s asynchronous dialogs: Windows common item dialogs, macOS
//! `NSOpenPanel`/`NSSavePanel`, and the XDG desktop portal on Linux (never GTK).
//! The rfd future is created on the main thread (macOS requires the panel to be made
//! there) and then awaited by a bevel task thread, so the UI keeps painting.

use std::{
    cell::RefCell,
    collections::VecDeque,
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
    rc::Rc,
    sync::{Arc, Mutex},
    task::{Context, Poll, Waker},
    time::Duration,
};

use crate::{
    app::{FormId, Ui},
    dialog::{MessageButtons, MessageIcon, ModalResult},
    task::Task,
};

use super::{
    FileDialogAction, FileDialogMode, FileDialogOptions, FileDialogResult, FileFilter,
    FolderDialogAction, FolderDialogOptions, FolderDialogResult, file::BevelFileDialog,
    folder::BevelFolderDialog,
};

/// How long a waiting form must keep the focus before the watchdog offers a way out of a
/// system picker that stayed behind it.
const PICKER_WATCH_DELAY: Duration = Duration::from_millis(400);

/// The parent window a system picker belongs to.
///
/// Bevel passes the raw window and display handles of the form's window to the picker. The
/// Linux XDG portal uses them for xdg-foreign on Wayland and for the X11 window id otherwise;
/// Windows parents the common item dialog to the HWND and macOS sheets the panel over the
/// NSWindow.
#[derive(Clone, Copy, Debug)]
pub struct PickerParent {
    window: winit::raw_window_handle::RawWindowHandle,
    display: Option<winit::raw_window_handle::RawDisplayHandle>,
}

impl PickerParent {
    pub(crate) fn from_window(window: &dyn winit::window::Window) -> Option<Self> {
        use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
        let raw_window = window.window_handle().ok()?.as_raw();
        let display = window.display_handle().ok().map(|handle| handle.as_raw());
        Some(Self {
            window: raw_window,
            display,
        })
    }
}

#[allow(unsafe_code)]
impl winit::raw_window_handle::HasWindowHandle for PickerParent {
    fn window_handle(
        &self,
    ) -> Result<winit::raw_window_handle::WindowHandle<'_>, winit::raw_window_handle::HandleError>
    {
        // SAFETY: the raw handle was copied from the live form window while it was current;
        // the picker is created immediately on the main thread before the window can change.
        Ok(unsafe { winit::raw_window_handle::WindowHandle::borrow_raw(self.window) })
    }
}

#[allow(unsafe_code)]
impl winit::raw_window_handle::HasDisplayHandle for PickerParent {
    fn display_handle(
        &self,
    ) -> Result<winit::raw_window_handle::DisplayHandle<'_>, winit::raw_window_handle::HandleError>
    {
        let display = self
            .display
            .ok_or(winit::raw_window_handle::HandleError::Unavailable)?;
        // SAFETY: the display handle was copied from the live form window while it was current.
        Ok(unsafe { winit::raw_window_handle::DisplayHandle::borrow_raw(display) })
    }
}

/// What a picker was asked to choose. The app's options are carried through unchanged.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum PickerRequest {
    /// Choose a file to open.
    Open(FileDialogOptions),
    /// Choose a path to save to.
    Save(FileDialogOptions),
    /// Choose a folder.
    Folder(FolderDialogOptions),
}

impl PickerRequest {
    /// The file dialog options for an Open or Save request.
    pub fn file_options(&self) -> Option<&FileDialogOptions> {
        match self {
            Self::Open(options) | Self::Save(options) => Some(options),
            Self::Folder(_) => None,
        }
    }

    /// The folder dialog options for a Folder request.
    pub fn folder_options(&self) -> Option<&FolderDialogOptions> {
        match self {
            Self::Folder(options) => Some(options),
            Self::Open(_) | Self::Save(_) => None,
        }
    }
}

/// What a picker returned.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PickerOutcome {
    /// The user chose a path.
    Picked(PathBuf),
    /// The user cancelled or closed the picker.
    Cancelled,
    /// The picker could not give a usable answer.
    Failed(String),
}

/// The future a picker returns; polled by a bevel task off the UI thread.
pub type PickerFuture = Pin<Box<dyn Future<Output = PickerOutcome> + Send>>;

/// A replaceable native picker backend. The default uses the system; tests install a
/// [`FakePicker`](crate::testing::FakePicker).
pub trait PickerBackend: 'static {
    /// Whether the system picker can open in this environment. When false, bevel falls back
    /// to its own dialog.
    fn available(&self) -> bool {
        true
    }

    /// Starts a picker. Called on the UI thread; the returned future is awaited on a bevel
    /// task thread.
    fn pick(&self, request: PickerRequest, parent: Option<PickerParent>) -> PickerFuture;
}

/// A picker that records each request and waits for the test to answer it.
#[derive(Clone)]
pub struct FakePicker {
    state: Arc<Mutex<FakeState>>,
}

impl Default for FakePicker {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Default)]
struct FakeState {
    available: bool,
    requests: Vec<PickerRequest>,
    pending: VecDeque<Arc<PickSlot>>,
}

#[derive(Default)]
struct PickSlot {
    state: Mutex<PickSlotState>,
}

#[derive(Default)]
struct PickSlotState {
    outcome: Option<PickerOutcome>,
    waker: Option<Waker>,
}

struct SlotFuture {
    slot: Arc<PickSlot>,
}

impl Future for SlotFuture {
    type Output = PickerOutcome;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut state = self
            .slot
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(outcome) = state.outcome.take() {
            Poll::Ready(outcome)
        } else {
            state.waker = Some(cx.waker().clone());
            Poll::Pending
        }
    }
}

impl FakePicker {
    /// A fake picker that is available and answers nothing until [`answer`](Self::answer) is
    /// called.
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(FakeState {
                available: true,
                ..FakeState::default()
            })),
        }
    }

    /// Sets whether the fake is available; an unavailable fake makes the dialogs fall back
    /// to bevel's own dialogs.
    pub fn set_available(&self, available: bool) {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .available = available;
    }

    /// The requests recorded so far, in order.
    pub fn requests(&self) -> Vec<PickerRequest> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .requests
            .clone()
    }

    /// The number of requests waiting for an answer.
    pub fn pending(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .pending
            .len()
    }

    /// Answers the oldest pending request. Returns false when nothing is pending.
    pub fn answer(&self, outcome: PickerOutcome) -> bool {
        let slot = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.pending.pop_front()
        };
        let Some(slot) = slot else {
            return false;
        };
        let waker = {
            let mut state = slot
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.outcome = Some(outcome);
            state.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
        true
    }
}

impl PickerBackend for FakePicker {
    fn available(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .available
    }

    fn pick(&self, request: PickerRequest, _parent: Option<PickerParent>) -> PickerFuture {
        let slot = Arc::new(PickSlot::default());
        {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.requests.push(request);
            state.pending.push_back(slot.clone());
        }
        Box::pin(SlotFuture { slot })
    }
}

/// The system picker built on rfd.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemPicker;

impl SystemPicker {
    fn dialog_for(request: &PickerRequest) -> rfd::AsyncFileDialog {
        let mut dialog = rfd::AsyncFileDialog::new();
        match request {
            PickerRequest::Open(options) | PickerRequest::Save(options) => {
                if !options.caption.is_empty() {
                    dialog = dialog.set_title(&options.caption);
                }
                if let Some(dir) = options.initial_dir.as_ref().filter(|dir| !dir.is_empty()) {
                    dialog = dialog.set_directory(dir);
                }
                if !options.initial_name.is_empty() {
                    dialog = dialog.set_file_name(&options.initial_name);
                }
                for filter in &options.filters {
                    let extensions = filter_extensions(filter);
                    if !extensions.is_empty() {
                        dialog = dialog.add_filter(&filter.label, &extensions);
                    }
                }
            }
            PickerRequest::Folder(options) => {
                if !options.caption.is_empty() {
                    dialog = dialog.set_title(&options.caption);
                }
                if let Some(dir) = options.initial_dir.as_ref().filter(|dir| !dir.is_empty()) {
                    dialog = dialog.set_directory(dir);
                }
                dialog = dialog.set_can_create_directories(true);
            }
        }
        dialog
    }
}

impl PickerBackend for SystemPicker {
    fn available(&self) -> bool {
        true
    }

    fn pick(&self, request: PickerRequest, parent: Option<PickerParent>) -> PickerFuture {
        let mut dialog = Self::dialog_for(&request);
        if let Some(parent) = parent.as_ref() {
            dialog = dialog.set_parent(parent);
        }
        // Calling the async method here (on the UI thread) is important on macOS: it creates
        // the NSOpenPanel/NSSavePanel on the main thread and schedules the sheet. The future
        // is then awaited by the bevel task thread, so the event loop keeps running.
        match request {
            PickerRequest::Open(_) => {
                let future = dialog.pick_file();
                Box::pin(async move {
                    match future.await {
                        Some(file) => PickerOutcome::Picked(file.path().to_path_buf()),
                        None => PickerOutcome::Cancelled,
                    }
                })
            }
            PickerRequest::Save(_) => {
                let future = dialog.save_file();
                Box::pin(async move {
                    match future.await {
                        Some(file) => PickerOutcome::Picked(file.path().to_path_buf()),
                        None => PickerOutcome::Cancelled,
                    }
                })
            }
            PickerRequest::Folder(_) => {
                let future = dialog.pick_folder();
                Box::pin(async move {
                    match future.await {
                        Some(folder) => PickerOutcome::Picked(folder.path().to_path_buf()),
                        None => PickerOutcome::Cancelled,
                    }
                })
            }
        }
    }
}

/// Translates bevel's `*.ext` patterns into the bare extensions rfd expects. `*.*` and `*`
/// become `*` (all files).
pub(crate) fn filter_extensions(filter: &FileFilter) -> Vec<String> {
    let mut extensions = Vec::new();
    for pattern in &filter.patterns {
        for part in pattern.split(';') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            let extension = if part == "*" || part == "*.*" || part == ".*" {
                "*".to_owned()
            } else if let Some(rest) = part.strip_prefix("*.") {
                if rest.is_empty() || rest == "*" {
                    "*".to_owned()
                } else {
                    rest.to_owned()
                }
            } else if let Some(rest) = part.strip_prefix('.') {
                rest.to_owned()
            } else {
                part.trim_start_matches("*.").to_owned()
            };
            if !extensions.contains(&extension) {
                extensions.push(extension);
            }
        }
    }
    extensions
}

/// Whether the system backend can open a picker for this parent window.
pub(crate) fn system_available(parent: Option<&PickerParent>) -> bool {
    parent.is_some() && system_picker_present()
}

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "dragonfly",
    target_os = "netbsd",
    target_os = "openbsd"
))]
fn system_picker_present() -> bool {
    portal_available()
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "dragonfly",
    target_os = "netbsd",
    target_os = "openbsd"
)))]
fn system_picker_present() -> bool {
    true
}

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "dragonfly",
    target_os = "netbsd",
    target_os = "openbsd"
))]
fn portal_available() -> bool {
    let has_bus = std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some()
        || std::env::var_os("XDG_RUNTIME_DIR")
            .map(|dir| Path::new(&dir).join("bus").exists())
            .unwrap_or(false);
    if !has_bus {
        return false;
    }
    let mut candidates = Vec::new();
    if let Some(dir) = std::env::var_os("XDG_DESKTOP_PORTAL_DIR") {
        candidates.push(PathBuf::from(dir));
    }
    if let Some(home) = std::env::var_os("XDG_DATA_HOME") {
        candidates.push(Path::new(&home).join("xdg-desktop-portal/portals"));
    }
    let data_dirs = std::env::var_os("XDG_DATA_DIRS")
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".to_owned());
    for dir in data_dirs.split(':').filter(|dir| !dir.is_empty()) {
        candidates.push(Path::new(dir).join("xdg-desktop-portal/portals"));
    }
    portal_available_in_dirs(&candidates)
}

/// Whether any of `dirs` holds a `.portal` file whose `[portal]` section lists the
/// `org.freedesktop.impl.portal.FileChooser` interface. Kept free of environment lookups so
/// it can be tested with temporary folders.
#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "dragonfly",
    target_os = "netbsd",
    target_os = "openbsd"
))]
fn portal_available_in_dirs(dirs: &[PathBuf]) -> bool {
    dirs.iter().any(|dir| portal_dir_has_file_chooser(dir))
}

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "dragonfly",
    target_os = "netbsd",
    target_os = "openbsd"
))]
fn portal_dir_has_file_chooser(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.filter_map(Result::ok).any(|entry| {
        let path = entry.path();
        path.extension().is_some_and(|ext| ext == "portal") && portal_file_has_file_chooser(&path)
    })
}

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "dragonfly",
    target_os = "netbsd",
    target_os = "openbsd"
))]
fn portal_file_has_file_chooser(path: &Path) -> bool {
    use std::io::Read;
    const MAX_PORTAL_BYTES: u64 = 64 * 1024;
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    let mut bytes = Vec::new();
    if file.take(MAX_PORTAL_BYTES).read_to_end(&mut bytes).is_err() {
        return false;
    }
    let text = String::from_utf8_lossy(&bytes);
    let mut in_portal = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_portal = line == "[portal]";
            continue;
        }
        if in_portal
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == "Interfaces"
        {
            return value
                .split(';')
                .any(|interface| interface.trim() == "org.freedesktop.impl.portal.FileChooser");
        }
    }
    false
}

pub(crate) type FileFallbackFactory<M> = Box<dyn FnOnce(&mut Ui<M>) -> BevelFileDialog<M>>;
pub(crate) type FolderFallbackFactory<M> = Box<dyn FnOnce(&mut Ui<M>) -> BevelFolderDialog<M>>;

pub(crate) struct NativeFileState<M> {
    pub(crate) token: u64,
    pub(crate) mode: FileDialogMode,
    pub(crate) options: FileDialogOptions,
    pub(crate) pending: Option<FileDialogResult>,
    pub(crate) finished: bool,
    pub(crate) started: web_time::Instant,
    pub(crate) fallback_factory: Option<FileFallbackFactory<M>>,
    pub(crate) fallback: Option<BevelFileDialog<M>>,
    pub(crate) message: Rc<dyn Fn(FileDialogAction) -> M>,
    pub(crate) result: Rc<dyn Fn(FileDialogResult) -> M>,
}

pub(crate) struct NativeFolderState<M> {
    pub(crate) token: u64,
    pub(crate) owner: FormId,
    pub(crate) finished: bool,
    pub(crate) started: web_time::Instant,
    pub(crate) fallback_factory: Option<FolderFallbackFactory<M>>,
    pub(crate) fallback: Option<BevelFolderDialog<M>>,
    pub(crate) message: Rc<dyn Fn(FolderDialogAction) -> M>,
    pub(crate) result: Rc<dyn Fn(FolderDialogResult) -> M>,
}

pub(crate) enum NativePickerState<M> {
    File(Rc<RefCell<NativeFileState<M>>>),
    Folder(Rc<RefCell<NativeFolderState<M>>>),
}

impl<M> Clone for NativePickerState<M> {
    fn clone(&self) -> Self {
        match self {
            Self::File(state) => Self::File(state.clone()),
            Self::Folder(state) => Self::Folder(state.clone()),
        }
    }
}

struct ActivePicker<M> {
    token: u64,
    owner: FormId,
    /// The picker window's title, used as the watchdog message box's caption.
    title: String,
    /// Whether this is a folder picker (its message says "folder window" rather than "file
    /// window").
    folder: bool,
    state: NativePickerState<M>,
    #[allow(dead_code)]
    task: Task,
}

/// The watchdog for a system picker whose window did not share its form's focus.
///
/// KDE's portal (xdg-desktop-portal-kde 6.8.4 started with a session-like environment) does
/// import `parent_window`: it binds `zxdg_importer_v2`, calls `import_toplevel` and
/// `set_parent_of` for file pickers. Folder pickers (`directory=true`) still ignore the
/// parent and can open behind the waiting form. Rather than guessing the backend, the
/// watchdog only starts when the waiting form really regains the keyboard focus, so a
/// picker that stays in front never shows the box.
struct PickerWatch {
    owner: FormId,
    deadline: web_time::Instant,
    title: String,
    folder: bool,
    /// The one message box this watch has shown, if the deadline passed.
    box_form: Option<FormId>,
}

pub(crate) struct NativePickerRegistry<M> {
    next_token: u64,
    active: Option<ActivePicker<M>>,
    watch: Option<PickerWatch>,
    completions: Arc<Mutex<Vec<(u64, PickerOutcome)>>>,
    pub(crate) backend: Option<Box<dyn PickerBackend>>,
    /// Linux: a picker returned cancelled almost immediately, so the portal is unusable.
    /// Later requests go straight to bevel's own dialog for the rest of the session.
    #[cfg(target_os = "linux")]
    pub(crate) linux_picker_broken: bool,
}

impl<M> Default for NativePickerRegistry<M> {
    fn default() -> Self {
        Self {
            next_token: 0,
            active: None,
            watch: None,
            completions: Arc::new(Mutex::new(Vec::new())),
            backend: None,
            #[cfg(target_os = "linux")]
            linux_picker_broken: false,
        }
    }
}

impl<M> NativePickerRegistry<M> {
    fn token(&mut self) -> u64 {
        self.next_token += 1;
        self.next_token
    }
}

/// A native file dialog handle kept by [`FileDialog`](super::FileDialog).
pub(crate) struct NativeFileDialog<M> {
    pub(crate) state: Rc<RefCell<NativeFileState<M>>>,
    pub(crate) directory: String,
    pub(crate) filter_index: usize,
    pub(crate) view: crate::FileView,
}

impl<M> Clone for NativeFileDialog<M> {
    fn clone(&self) -> Self {
        Self {
            state: self.state.clone(),
            directory: self.directory.clone(),
            filter_index: self.filter_index,
            view: self.view,
        }
    }
}

/// A native folder dialog handle kept by [`FolderDialog`](super::FolderDialog).
pub(crate) struct NativeFolderDialog<M> {
    pub(crate) state: Rc<RefCell<NativeFolderState<M>>>,
    pub(crate) directory: String,
    pub(crate) view: crate::FileView,
}

impl<M: Send + 'static> Ui<M> {
    fn native_parent(&self, owner: FormId) -> Option<PickerParent> {
        self.parent_windows.get(&owner).copied()
    }

    pub(crate) fn native_picker_available(&self, owner: FormId) -> bool {
        #[cfg(target_os = "linux")]
        if self.native_pickers.linux_picker_broken {
            return false;
        }
        let parent = self.native_parent(owner);
        match &self.native_pickers.backend {
            Some(backend) => backend.available(),
            None => system_available(parent.as_ref()),
        }
    }

    fn spawn_picker(&mut self, owner: FormId, request: PickerRequest, state: NativePickerState<M>) {
        let token = self.native_pickers.token();
        match &state {
            NativePickerState::File(file) => file.borrow_mut().token = token,
            NativePickerState::Folder(folder) => folder.borrow_mut().token = token,
        }
        let (title, folder) = match &request {
            PickerRequest::Folder(options) => (options.caption.clone(), true),
            PickerRequest::Open(options) | PickerRequest::Save(options) => {
                (options.caption.clone(), false)
            }
        };
        let parent = self.native_parent(owner);
        let future = match self.native_pickers.backend.as_deref() {
            Some(backend) => backend.pick(request, parent),
            None => SystemPicker.pick(request, parent),
        };
        let completions = self.native_pickers.completions.clone();
        let proxy = self.proxy.clone();
        let task = crate::task::spawn_detached(async move {
            let outcome = future.await;
            completions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push((token, outcome));
            if let Some(proxy) = proxy {
                proxy.wake_up();
            }
        });
        self.native_pickers.watch = None;
        self.native_pickers.active = Some(ActivePicker {
            token,
            owner,
            title,
            folder,
            state,
            task,
        });
    }

    /// Whether a system picker is waiting on `form`.
    pub(crate) fn native_picker_blocks(&self, form: FormId) -> bool {
        self.native_pickers
            .active
            .as_ref()
            .is_some_and(|active| active.owner == form && self.form_is_open(form))
    }

    /// Whether `form` is the waiting picker's form or an owner blocked by it.
    fn form_is_picker_owner_or_blocked(&self, form: FormId, owner: FormId) -> bool {
        let mut current = form;
        for _ in 0..self.order.len() {
            if current == owner {
                return true;
            }
            match self.modal_for(current) {
                Some(next) if next != current => current = next,
                _ => return false,
            }
        }
        false
    }

    /// Called when a native form gains the keyboard focus. If it belongs to the form waiting
    /// for a system picker (or is blocked by that form), start the watchdog: when the picker
    /// is in front the form does not get the focus, so no box appears then.
    pub(crate) fn native_picker_focus_returned(&mut self, form: FormId) {
        let Some(active) = self.native_pickers.active.as_ref() else {
            return;
        };
        let owner = active.owner;
        if !self.form_is_open(owner) || !self.form_is_picker_owner_or_blocked(form, owner) {
            return;
        }
        if self.native_pickers.watch.is_some() {
            return;
        }
        let title = active.title.clone();
        let folder = active.folder;
        self.native_pickers.watch = Some(PickerWatch {
            owner,
            deadline: self.now() + PICKER_WATCH_DELAY,
            title,
            folder,
            box_form: None,
        });
    }

    /// Called when a native form loses the focus. A box that is already shown stays; a
    /// pending watchdog is dropped if the focus went away before the delay passed.
    pub(crate) fn native_picker_focus_lost(&mut self, form: FormId) {
        let Some(watch) = self.native_pickers.watch.as_ref() else {
            return;
        };
        if watch.box_form.is_none() && self.form_is_picker_owner_or_blocked(form, watch.owner) {
            self.native_pickers.watch = None;
        }
    }

    /// When the picker watchdog will fire, if it is waiting.
    pub(crate) fn native_picker_watch_next(&self) -> Option<web_time::Instant> {
        self.native_pickers
            .watch
            .as_ref()
            .filter(|watch| watch.box_form.is_none())
            .map(|watch| watch.deadline)
    }

    /// Shows the picker watchdog box when its delay has passed. Never shows more than one.
    pub(crate) fn fire_native_picker_watch(&mut self, now: web_time::Instant) {
        let Some(watch) = self.native_pickers.watch.as_ref() else {
            return;
        };
        if watch.box_form.is_some() || now < watch.deadline {
            return;
        }
        let owner = watch.owner;
        let title = watch.title.clone();
        let folder = watch.folder;
        if !self.form_is_open(owner) {
            self.native_pickers.watch = None;
            return;
        }
        let text = if folder {
            self.strings
                .file_dialog
                .picker_still_open_folder
                .to_string()
        } else {
            self.strings.file_dialog.picker_still_open_file.to_string()
        };
        let button = self.strings.file_dialog.picker_stop_waiting.to_string();
        let box_form = self.picker_watch_box(owner, &title, &text, &button);
        if let Some(watch) = self.native_pickers.watch.as_mut() {
            watch.box_form = Some(box_form);
        }
    }

    /// Removes the watchdog without canceling the picker, closing its box if it was shown.
    fn dismiss_picker_watch(&mut self) {
        let Some(watch) = self.native_pickers.watch.take() else {
            return;
        };
        if let Some(box_form) = watch.box_form
            && self.forms.get(box_form).is_some_and(|form| !form.closed)
        {
            self.close(box_form);
        }
    }

    /// Called from [`Ui::close`]: closing the watchdog box abandons the waiting picker like
    /// Esc does.
    pub(crate) fn picker_watch_closing(&mut self, form: FormId) {
        if self
            .native_pickers
            .watch
            .as_ref()
            .is_some_and(|watch| watch.box_form == Some(form))
            && let Some(watch) = self.native_pickers.watch.take()
            && self
                .native_pickers
                .active
                .as_ref()
                .is_some_and(|active| active.owner == watch.owner)
        {
            self.cancel_native_picker(watch.owner);
        }
    }

    /// Abandons the system picker waiting on `form`, delivering `Cancelled` to its result
    /// callback and ignoring the picker's late answer. Returns whether one was waiting.
    pub(crate) fn cancel_native_picker(&mut self, form: FormId) -> bool {
        let Some(active) = self.native_pickers.active.take() else {
            return false;
        };
        if active.owner != form {
            self.native_pickers.active = Some(active);
            return false;
        }
        self.dismiss_picker_watch();
        let token = active.token;
        match active.state {
            NativePickerState::File(state) => {
                self.finish_native_file(token, &state, FileDialogResult::Cancelled);
            }
            NativePickerState::Folder(state) => {
                self.finish_native_folder(token, &state, FolderDialogResult::Cancelled);
            }
        }
        true
    }

    fn form_is_open(&self, form: FormId) -> bool {
        self.forms
            .get(form)
            .is_some_and(|form_state| !form_state.closed)
    }

    /// Drops the active native picker when `form` closes, ignoring its answer when it comes.
    pub(crate) fn close_native_picker_for(&mut self, form: FormId) {
        if self
            .native_pickers
            .active
            .as_ref()
            .is_some_and(|active| active.owner == form)
            && let Some(active) = self.native_pickers.active.take()
        {
            match active.state {
                NativePickerState::File(state) => state.borrow_mut().finished = true,
                NativePickerState::Folder(state) => state.borrow_mut().finished = true,
            }
            self.dismiss_picker_watch();
        }
    }

    #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
    pub(crate) fn has_pending_native_completion(&self) -> bool {
        !self
            .native_pickers
            .completions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .is_empty()
    }

    /// Feeds native picker answers back into the UI on the main thread.
    #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
    pub(crate) fn process_native_completions(&mut self) {
        let pending: Vec<(u64, PickerOutcome)> = {
            let queue = self.native_pickers.completions.lock();
            match queue {
                Ok(mut queue) => queue.drain(..).collect(),
                Err(poisoned) => poisoned.into_inner().drain(..).collect(),
            }
        };
        for (token, outcome) in pending {
            self.handle_native_outcome(token, outcome);
        }
    }

    fn handle_native_outcome(&mut self, token: u64, outcome: PickerOutcome) {
        let Some(active) = self.native_pickers.active.as_ref() else {
            return;
        };
        if active.token != token {
            return;
        }
        let owner = active.owner;
        let state = active.state.clone();
        self.dismiss_picker_watch();
        if !self.form_is_open(owner) {
            self.close_native_picker_for(owner);
            return;
        }
        match state {
            NativePickerState::File(state) => {
                self.handle_native_file_outcome(token, owner, state, outcome)
            }
            NativePickerState::Folder(state) => {
                self.handle_native_folder_outcome(token, state, outcome)
            }
        }
    }

    fn quick_cancel_needs_fallback(&self, started: web_time::Instant) -> bool {
        const QUICK_CANCEL: Duration = Duration::from_millis(300);
        self.now().saturating_duration_since(started) < QUICK_CANCEL
    }

    fn handle_native_file_outcome(
        &mut self,
        token: u64,
        owner: FormId,
        state: Rc<RefCell<NativeFileState<M>>>,
        outcome: PickerOutcome,
    ) {
        match outcome {
            PickerOutcome::Cancelled => {
                if self.quick_cancel_needs_fallback(state.borrow().started) {
                    #[cfg(target_os = "linux")]
                    {
                        self.native_pickers.linux_picker_broken = true;
                    }
                    let factory = {
                        let mut file_state = state.borrow_mut();
                        file_state.finished = true;
                        file_state.fallback_factory.take()
                    };
                    if self
                        .native_pickers
                        .active
                        .as_ref()
                        .is_some_and(|active| active.token == token)
                    {
                        self.native_pickers.active = None;
                    }
                    if let Some(factory) = factory {
                        let bevel = factory(self);
                        state.borrow_mut().fallback = Some(bevel);
                    }
                    return;
                }
                self.finish_native_file(token, &state, FileDialogResult::Cancelled);
            }
            PickerOutcome::Failed(message) => {
                let file_state = state.borrow();
                let title = match file_state.mode {
                    FileDialogMode::Open => self.strings.file_dialog.open.as_ref().to_owned(),
                    FileDialogMode::Save => self.strings.file_dialog.save_as.as_ref().to_owned(),
                };
                let callback = file_state.message.clone();
                drop(file_state);
                self.finish_native_file(
                    token,
                    &state,
                    FileDialogResult::Failed {
                        message: message.clone(),
                    },
                );
                self.show_native_error(owner, &title, &message, callback);
            }
            PickerOutcome::Picked(path) => {
                let Ok(path) = path.into_os_string().into_string() else {
                    let message =
                        "The chosen path contains characters that cannot be used. Choose another path."
                            .to_owned();
                    let file_state = state.borrow();
                    let title = match file_state.mode {
                        FileDialogMode::Open => self.strings.file_dialog.open.as_ref().to_owned(),
                        FileDialogMode::Save => {
                            self.strings.file_dialog.save_as.as_ref().to_owned()
                        }
                    };
                    let callback = file_state.message.clone();
                    drop(file_state);
                    self.finish_native_file(
                        token,
                        &state,
                        FileDialogResult::Failed {
                            message: message.clone(),
                        },
                    );
                    self.show_native_error(owner, &title, &message, callback);
                    return;
                };
                let (mode, options) = {
                    let file_state = state.borrow();
                    (file_state.mode, file_state.options.clone())
                };
                match mode {
                    FileDialogMode::Open => {
                        let filter = infer_filter_index(&path, &options);
                        self.finish_native_file(
                            token,
                            &state,
                            FileDialogResult::Open {
                                path,
                                filter,
                                read_only: false,
                            },
                        );
                    }
                    FileDialogMode::Save => {
                        let (path, appended) = with_extension(&path, &options);
                        let filter = infer_filter_index(&path, &options);
                        let result = FileDialogResult::Save {
                            path: path.clone(),
                            filter,
                        };
                        if appended && Path::new(&path).exists() {
                            let (file_name, replace_prompt, caption, callback) = {
                                let mut file_state = state.borrow_mut();
                                file_state.pending = Some(result);
                                let file_name = Path::new(&path)
                                    .file_name()
                                    .map(|name| name.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| path.clone());
                                (
                                    file_name,
                                    self.strings.file_dialog.replace_prompt.clone(),
                                    self.strings.file_dialog.confirm_save_as.as_ref().to_owned(),
                                    file_state.message.clone(),
                                )
                            };
                            let text = crate::strings::fill_template(&replace_prompt, &file_name);
                            self.message_dialog(
                                owner,
                                &text,
                                &caption,
                                MessageIcon::Warning,
                                MessageButtons::YesNo,
                                move |result| {
                                    callback(FileDialogAction::Overwrite(
                                        result == ModalResult::Yes,
                                    ))
                                },
                            );
                        } else {
                            self.finish_native_file(token, &state, result);
                        }
                    }
                }
            }
        }
    }

    fn handle_native_folder_outcome(
        &mut self,
        token: u64,
        state: Rc<RefCell<NativeFolderState<M>>>,
        outcome: PickerOutcome,
    ) {
        let owner = state.borrow().owner;
        match outcome {
            PickerOutcome::Cancelled => {
                if self.quick_cancel_needs_fallback(state.borrow().started) {
                    #[cfg(target_os = "linux")]
                    {
                        self.native_pickers.linux_picker_broken = true;
                    }
                    let factory = {
                        let mut folder_state = state.borrow_mut();
                        folder_state.finished = true;
                        folder_state.fallback_factory.take()
                    };
                    if self
                        .native_pickers
                        .active
                        .as_ref()
                        .is_some_and(|active| active.token == token)
                    {
                        self.native_pickers.active = None;
                    }
                    if let Some(factory) = factory {
                        let bevel = factory(self);
                        state.borrow_mut().fallback = Some(bevel);
                    }
                    return;
                }
                self.finish_native_folder(token, &state, FolderDialogResult::Cancelled);
            }
            PickerOutcome::Failed(message) => {
                let title = self.strings.file_dialog.browse_folder.as_ref().to_owned();
                let callback = state.borrow().message.clone();
                self.finish_native_folder(
                    token,
                    &state,
                    FolderDialogResult::Failed {
                        message: message.clone(),
                    },
                );
                self.show_native_folder_error(owner, &title, &message, callback);
            }
            PickerOutcome::Picked(path) => {
                let Ok(path) = path.into_os_string().into_string() else {
                    let message =
                        "The chosen path contains characters that cannot be used. Choose another path."
                            .to_owned();
                    let callback = state.borrow().message.clone();
                    self.finish_native_folder(
                        token,
                        &state,
                        FolderDialogResult::Failed {
                            message: message.clone(),
                        },
                    );
                    let title = self.strings.file_dialog.browse_folder.as_ref().to_owned();
                    self.show_native_folder_error(owner, &title, &message, callback);
                    return;
                };
                self.finish_native_folder(token, &state, FolderDialogResult::Folder { path });
            }
        }
    }

    pub(crate) fn resolve_native_overwrite(
        &mut self,
        state: &Rc<RefCell<NativeFileState<M>>>,
        yes: bool,
    ) {
        let (token, pending) = {
            let mut file_state = state.borrow_mut();
            if file_state.finished {
                return;
            }
            let token = file_state.token;
            let pending = if yes {
                file_state.pending.take()
            } else {
                file_state.pending = None;
                Some(FileDialogResult::Cancelled)
            };
            (token, pending)
        };
        if let Some(result) = pending {
            self.finish_native_file(token, state, result);
        }
    }

    fn finish_native_file(
        &mut self,
        token: u64,
        state: &Rc<RefCell<NativeFileState<M>>>,
        result: FileDialogResult,
    ) {
        let result_cb = {
            let mut file_state = state.borrow_mut();
            if file_state.finished {
                return;
            }
            file_state.finished = true;
            file_state.result.clone()
        };
        if self
            .native_pickers
            .active
            .as_ref()
            .is_some_and(|active| active.token == token)
        {
            self.native_pickers.active = None;
        }
        let message = result_cb(result);
        self.queue.push_back(message);
    }

    fn finish_native_folder(
        &mut self,
        token: u64,
        state: &Rc<RefCell<NativeFolderState<M>>>,
        result: FolderDialogResult,
    ) {
        let result_cb = {
            let mut folder_state = state.borrow_mut();
            if folder_state.finished {
                return;
            }
            folder_state.finished = true;
            folder_state.result.clone()
        };
        if self
            .native_pickers
            .active
            .as_ref()
            .is_some_and(|active| active.token == token)
        {
            self.native_pickers.active = None;
        }
        let message = result_cb(result);
        self.queue.push_back(message);
    }

    fn show_native_error(
        &mut self,
        owner: FormId,
        caption: &str,
        message: &str,
        callback: Rc<dyn Fn(FileDialogAction) -> M>,
    ) {
        self.message_dialog(
            owner,
            message,
            caption,
            MessageIcon::Error,
            MessageButtons::Ok,
            move |_| callback(FileDialogAction::Noop),
        );
    }

    fn show_native_folder_error(
        &mut self,
        owner: FormId,
        caption: &str,
        message: &str,
        callback: Rc<dyn Fn(FolderDialogAction) -> M>,
    ) {
        self.message_dialog(
            owner,
            message,
            caption,
            MessageIcon::Error,
            MessageButtons::Ok,
            move |_| callback(FolderDialogAction::Noop),
        );
    }

    /// Starts a system file picker, or returns `None` when the caller should fall back to
    /// bevel's own dialog.
    pub(crate) fn start_native_file_picker(
        &mut self,
        owner: FormId,
        mode: FileDialogMode,
        options: FileDialogOptions,
        result: Rc<dyn Fn(FileDialogResult) -> M>,
        fallback_factory: FileFallbackFactory<M>,
        message: Rc<dyn Fn(FileDialogAction) -> M>,
    ) -> Option<NativeFileDialog<M>> {
        if !self.native_picker_available(owner) {
            return None;
        }
        let directory = options.initial_dir.clone().unwrap_or_default();
        let filter_index = options.filter_index;
        let view = options.view;
        let state = Rc::new(RefCell::new(NativeFileState {
            token: 0,
            mode,
            options: options.clone(),
            pending: None,
            finished: false,
            started: self.now(),
            fallback_factory: Some(fallback_factory),
            fallback: None,
            message,
            result,
        }));
        if self.native_pickers.active.is_some() {
            // Only one system picker at a time. The active one stays; this inert handle
            // never answers.
            state.borrow_mut().finished = true;
            return Some(NativeFileDialog {
                state,
                directory,
                filter_index,
                view,
            });
        }
        let request = match mode {
            FileDialogMode::Open => PickerRequest::Open(options),
            FileDialogMode::Save => PickerRequest::Save(options),
        };
        self.spawn_picker(owner, request, NativePickerState::File(state.clone()));
        Some(NativeFileDialog {
            state,
            directory,
            filter_index,
            view,
        })
    }

    pub(crate) fn start_native_folder_picker(
        &mut self,
        owner: FormId,
        options: FolderDialogOptions,
        result: Rc<dyn Fn(FolderDialogResult) -> M>,
        fallback_factory: FolderFallbackFactory<M>,
        message: Rc<dyn Fn(FolderDialogAction) -> M>,
    ) -> Option<NativeFolderDialog<M>> {
        if !self.native_picker_available(owner) {
            return None;
        }
        let directory = options.initial_dir.clone().unwrap_or_default();
        let view = options.view;
        let state = Rc::new(RefCell::new(NativeFolderState {
            token: 0,
            owner,
            finished: false,
            started: self.now(),
            fallback_factory: Some(fallback_factory),
            fallback: None,
            message,
            result,
        }));
        if self.native_pickers.active.is_some() {
            state.borrow_mut().finished = true;
            return Some(NativeFolderDialog {
                state,
                directory,
                view,
            });
        }
        self.spawn_picker(
            owner,
            PickerRequest::Folder(options),
            NativePickerState::Folder(state.clone()),
        );
        Some(NativeFolderDialog {
            state,
            directory,
            view,
        })
    }
}

fn with_extension(path: &str, options: &FileDialogOptions) -> (String, bool) {
    let name = Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    if name.contains('.') {
        return (path.to_owned(), false);
    }
    let Some(extension) = options
        .filters
        .get(options.filter_index)
        .and_then(FileFilter::extension)
    else {
        return (path.to_owned(), false);
    };
    (format!("{path}.{extension}"), true)
}

fn infer_filter_index(path: &str, options: &FileDialogOptions) -> usize {
    if options.filters.len() <= 1 {
        return options
            .filter_index
            .min(options.filters.len().saturating_sub(1));
    }
    let name = Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    let Some(extension) = name.rsplit_once('.').map(|(_, extension)| extension) else {
        return options.filter_index.min(options.filters.len() - 1);
    };
    let extension = extension.to_ascii_lowercase();
    let matches = |filter: &FileFilter| {
        filter_extensions(filter)
            .iter()
            .any(|candidate| candidate != "*" && candidate.eq_ignore_ascii_case(&extension))
    };
    for (index, filter) in options.filters.iter().enumerate() {
        if matches(filter) {
            return index;
        }
    }
    options.filter_index.min(options.filters.len() - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(any(
        target_os = "linux",
        target_os = "freebsd",
        target_os = "dragonfly",
        target_os = "netbsd",
        target_os = "openbsd"
    ))]
    fn portal_test_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("bevel-portal-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp portal folder");
        dir
    }

    #[cfg(any(
        target_os = "linux",
        target_os = "freebsd",
        target_os = "dragonfly",
        target_os = "netbsd",
        target_os = "openbsd"
    ))]
    #[test]
    fn portal_files_must_implement_file_chooser() {
        let root = portal_test_dir("parse");
        let only_kwallet = root.join("kwallet");
        std::fs::create_dir_all(&only_kwallet).expect("kwallet dir");
        std::fs::write(
            only_kwallet.join("kwallet.portal"),
            "[portal]\nDBusName=org.freedesktop.impl.portal.desktop.kwallet\nInterfaces=org.freedesktop.impl.portal.Secret;\n",
        )
        .expect("write kwallet portal");
        assert!(!portal_available_in_dirs(std::slice::from_ref(
            &only_kwallet
        )));

        let with_chooser = root.join("chooser");
        std::fs::create_dir_all(&with_chooser).expect("chooser dir");
        std::fs::write(
            with_chooser.join("kde.portal"),
            "[portal]\nDBusName=org.freedesktop.impl.portal.desktop.kde\nInterfaces=org.freedesktop.impl.portal.Access;org.freedesktop.impl.portal.FileChooser;org.freedesktop.impl.portal.Settings\n",
        )
        .expect("write kde portal");
        assert!(portal_available_in_dirs(&[
            root.join("missing"),
            only_kwallet,
            with_chooser
        ]));

        let wrong_section = root.join("wrong-section");
        std::fs::create_dir_all(&wrong_section).expect("wrong section dir");
        std::fs::write(
            wrong_section.join("fake.portal"),
            "[other]\nInterfaces=org.freedesktop.impl.portal.FileChooser\n",
        )
        .expect("write wrong section portal");
        assert!(!portal_available_in_dirs(&[wrong_section]));

        let unreadable = root.join("unreadable");
        std::fs::create_dir_all(unreadable.join("broken.portal")).expect("broken portal dir");
        assert!(!portal_available_in_dirs(&[unreadable]));

        let too_long = root.join("too-long");
        std::fs::create_dir_all(&too_long).expect("too long dir");
        let mut long = "#".repeat(65 * 1024);
        long.push_str("\n[portal]\nInterfaces=org.freedesktop.impl.portal.FileChooser\n");
        std::fs::write(too_long.join("long.portal"), long).expect("write long portal");
        assert!(
            !portal_available_in_dirs(&[too_long]),
            "only the first 64 KiB are read"
        );

        let long_match = root.join("long-match");
        std::fs::create_dir_all(&long_match).expect("long match dir");
        let mut long =
            String::from("[portal]\nInterfaces=org.freedesktop.impl.portal.FileChooser\n");
        long.push_str(&"#".repeat(70 * 1024));
        std::fs::write(long_match.join("long.portal"), long).expect("write long match portal");
        assert!(portal_available_in_dirs(&[long_match]));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn filters_become_bare_extensions_including_all_files() {
        assert_eq!(
            filter_extensions(&FileFilter::new("Project (*.toml)", ["*.toml"])),
            vec!["toml".to_owned()]
        );
        assert_eq!(
            filter_extensions(&FileFilter::new("Images", ["*.png", "*.bmp"])),
            vec!["png".to_owned(), "bmp".to_owned()]
        );
        assert_eq!(
            filter_extensions(&FileFilter::new("All files (*.*)", ["*.*"])),
            vec!["*".to_owned()]
        );
        assert_eq!(
            filter_extensions(&FileFilter::new("Anything (*)", ["*"])),
            vec!["*".to_owned()]
        );
        assert_eq!(
            filter_extensions(&FileFilter::new("Text", ["*.json;*.txt"])),
            vec!["json".to_owned(), "txt".to_owned()]
        );
    }

    #[test]
    fn save_extension_is_added_only_when_missing() {
        let options =
            FileDialogOptions::new().filters([FileFilter::new("JSON report (*.json)", ["*.json"])]);
        assert_eq!(
            with_extension("/tmp/report", &options),
            ("/tmp/report.json".to_owned(), true)
        );
        assert_eq!(
            with_extension("/tmp/report.json", &options),
            ("/tmp/report.json".to_owned(), false)
        );
        assert_eq!(
            with_extension("/tmp/report.bin", &options),
            ("/tmp/report.bin".to_owned(), false)
        );
        let all = FileDialogOptions::new().filters([FileFilter::new("All files (*.*)", ["*.*"])]);
        assert_eq!(
            with_extension("/tmp/report", &all),
            ("/tmp/report".to_owned(), false)
        );
    }

    #[test]
    fn result_filter_follows_the_extension() {
        let options = FileDialogOptions::new().filters([
            FileFilter::new("PNG image (*.png)", ["*.png"]),
            FileFilter::new("BMP image (*.bmp)", ["*.bmp"]),
        ]);
        assert_eq!(infer_filter_index("/tmp/icon.png", &options), 0);
        assert_eq!(infer_filter_index("/tmp/icon.BMP", &options), 1);
    }
}

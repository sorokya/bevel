//! Drag and drop (DESIGN.md §10): OLE-style drags between widgets inside the app, and files
//! dropped onto a widget by the operating system (or by the browser).
//!
//! An in-app drag starts at a [`WidgetImpl::drag_source`](crate::widget::sealed::WidgetImpl::drag_source)
//! once the pointer has moved past Win32's drag threshold (`SM_CXDRAG`/`SM_CYDRAG`, 4 px).
//! Drop targets say whether they take the payload with
//! [`can_drop`](crate::widget::sealed::WidgetImpl::can_drop) and receive it with
//! [`drop_data`](crate::widget::sealed::WidgetImpl::drop_data). Holding Ctrl copies; otherwise
//! the drag moves. Esc cancels.
//!
//! Files dragged from another program arrive through
//! [`files_dropped`](crate::widget::sealed::WidgetImpl::files_dropped): desktop platforms give
//! paths, the browser gives names and bytes.

use std::{any::Any, path::PathBuf};

/// Win32's drag threshold (`SM_CXDRAG` and `SM_CYDRAG`): the pointer must move this far in
/// either axis before a press turns into a drag.
pub const DRAG_THRESHOLD: i32 = 4;

/// A file dropped onto a widget.
///
/// # Examples
///
/// ```rust
/// use std::path::PathBuf;
/// use bevel::DroppedFile;
///
/// let file = DroppedFile::from_path(PathBuf::from("report.txt"));
/// assert_eq!(file.name, "report.txt");
/// assert_eq!(file.text(), None); // desktop drops carry a path, not bytes
///
/// let browser = DroppedFile::from_bytes("notes.txt", b"hello".to_vec());
/// assert_eq!(browser.text().as_deref(), Some("hello"));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DroppedFile {
    /// The file name, including its extension.
    pub name: String,
    /// The file's path on desktop platforms. The browser has none: it never shows paths.
    pub path: Option<PathBuf>,
    /// The file's bytes, when the platform supplies them (the browser does; desktop
    /// platforms read them from [`path`](Self::path)).
    pub bytes: Option<Vec<u8>>,
}

impl DroppedFile {
    /// A file dropped from the OS, known by its path.
    pub fn from_path(path: PathBuf) -> Self {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        Self {
            name,
            path: Some(path),
            bytes: None,
        }
    }

    /// A file from the browser: a name and its bytes.
    pub fn from_bytes(name: impl Into<String>, bytes: Vec<u8>) -> Self {
        Self {
            name: name.into(),
            path: None,
            bytes: Some(bytes),
        }
    }

    /// The file's text, when it has bytes that are UTF-8 (the browser supplies bytes; a
    /// desktop app reads the file at [`path`](Self::path) itself).
    pub fn text(&self) -> Option<String> {
        let bytes = self.bytes.as_deref()?;
        String::from_utf8(bytes.to_vec()).ok()
    }
}

/// The payload of an in-app drag (OLE's `IDataObject`).
///
/// Widgets that drag text and files set [`text`](Self::text); an app puts anything else in
/// [`custom`](Self::custom), which a drop target downcasts to its own type.
///
/// # Examples
///
/// ```rust
/// use bevel::DragData;
///
/// #[derive(Debug, PartialEq)]
/// struct Row(usize);
///
/// let data = DragData::text("row 2").custom(Row(2));
/// assert_eq!(data.text.as_deref(), Some("row 2"));
/// assert_eq!(data.downcast_ref::<Row>(), Some(&Row(2)));
/// ```
pub struct DragData {
    /// Plain text, for drop targets that take text.
    pub text: Option<String>,
    /// The app's own payload.
    pub custom: Box<dyn Any>,
}

impl DragData {
    /// An empty payload, to build on with [`text`](Self::text) and
    /// [`custom`](Self::custom).
    pub fn new() -> Self {
        Self {
            text: None,
            custom: Box::new(()),
        }
    }

    /// A drag that carries `text`.
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: Some(text.into()),
            custom: Box::new(()),
        }
    }

    /// Adds the app's own payload, replacing any earlier one.
    pub fn custom<T: Any>(mut self, value: T) -> Self {
        self.custom = Box::new(value);
        self
    }

    /// The app's payload, when it is a `T`.
    pub fn downcast_ref<T: Any>(&self) -> Option<&T> {
        self.custom.downcast_ref()
    }
}

impl Default for DragData {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for DragData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DragData")
            .field("text", &self.text)
            .finish_non_exhaustive()
    }
}

/// What dropping the payload at the pointer would do.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum DropEffect {
    /// The widget under the pointer refuses the payload, or nothing accepts it.
    #[default]
    None,
    /// Move the payload (the default).
    Move,
    /// Copy the payload (Ctrl is held).
    Copy,
}

impl DropEffect {
    /// Whether a drop would do anything.
    pub fn is_allowed(self) -> bool {
        self != DropEffect::None
    }
}

/// A list view's dragged rows, the default payload of [`ListView`](crate::widgets::ListView).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListViewDrag {
    /// The selected rows, in row order.
    pub rows: Vec<usize>,
    /// The rows' captions, with `\n` between them.
    pub text: String,
}

/// A text editor's dragged selection (the default payload of a drag from a
/// [`Memo`](crate::widgets::Memo) or an [`Edit`](crate::widgets::Edit) that allows dragging).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextDrag {
    /// The dragged text, with `\n` line breaks.
    pub text: String,
    /// The source selection as an ordered char range; a drop into the same control moves the
    /// text, so this range is removed first.
    pub range: (usize, usize),
}

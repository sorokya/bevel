//! Tree views (comctl32's `SysTreeView32`, VCL's `TTreeView`).
//!
//! Measured on Windows 2000 Computer Management: 16 px rows, 19 px indent, 9×9 +/- boxes
//! with a shadow-colored border, dotted lines in the shadow color, the label 3 px after the
//! image, and in a focused tree the selected label highlighted inside a focus rectangle
//! whose dots alternate black and the highlight's inverse.
//!
//! Children load on demand: a node can say it has children without having them, and the
//! tree sends the app a message when it expands, so the app can supply them with
//! [`set_children`](TreeView::set_children).

use slotmap::SlotMap;
use web_time::Instant;

use crate::{
    geometry::{Point, Rect},
    image::ImageList,
    input::{Key, KeyEvent},
    paint::PaintCx,
    scroll::{Orientation, Scroll},
    text::{Font, TextStyle, measure},
    theme::{Edge, ThemeMetrics},
    tooltip::Tooltip,
    widget::{
        AccessibilityCx, Accessible, AccessibleChild, Base, EventCx, PointerEvent, PointerKind,
        Role, Wants, Widget, common_widget_methods, sealed::WidgetImpl,
    },
    widgets::{Edit, list::TYPE_AHEAD_TIMEOUT, list::row_height},
};

slotmap::new_key_type! {
    /// A node of a [`TreeView`]. It stays valid until the node is removed.
    pub struct NodeId;
}

/// Where a payload dropped on a tree node goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DropPosition {
    /// Above the node: insert it as a sibling before it.
    Before,
    /// On the node: move it into the node (a folder).
    On,
    /// Below the node: insert it as a sibling after it.
    After,
}

/// A tree view's dragged node, the default payload of a drag from a
/// [`TreeView`] that allows dragging.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TreeNodeDrag {
    /// The node the drag started in.
    pub node: NodeId,
}

type DropHandler<M> = Box<dyn Fn(&crate::DragData, NodeId, DropPosition) -> Option<M>>;

/// How far each level is indented (`TVM_GETINDENT` on Windows 2000).
const INDENT: i32 = 19;
/// The label starts this far after the image's left edge.
const IMAGE_STEP: i32 = 19;
const LABEL_TEXT: i32 = 2;
/// Space between a node's caption and its gray detail text.
const DETAIL_GAP: i32 = 4;

/// Cuts a row's gray detail off with an ellipsis when it crosses the tree's
/// right edge, as Win32 tree labels do.
fn ellipsize_detail<'t>(
    font: Option<&Font>,
    text: &'t str,
    width: i32,
    style: TextStyle,
) -> std::borrow::Cow<'t, str> {
    if measure(font, text, style).width <= width {
        return std::borrow::Cow::Borrowed(text);
    }
    let dots = measure(font, "\u{2026}", style).width;
    if width < dots {
        return std::borrow::Cow::Borrowed("");
    }
    let mut fitted = String::new();
    let mut used = 0;
    for ch in text.chars() {
        let w = measure(font, ch.encode_utf8(&mut [0; 4]), style).width;
        if used + w + dots > width {
            break;
        }
        used += w;
        fitted.push(ch);
    }
    fitted.push('\u{2026}');
    std::borrow::Cow::Owned(fitted)
}
const H_LINE: i32 = 8;
/// Levels deeper than this draw no ancestor lines.
const MAX_LINE_LEVELS: usize = 64;

/// What the app tells a tree about one node.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TreeNode {
    caption: String,
    detail: String,
    key: String,
    image: Option<usize>,
    selected_image: Option<usize>,
    has_children: bool,
    bold: bool,
    dimmed: bool,
    hint: String,
    tooltip: Option<Tooltip>,
    /// Whether F2 may rename this node's label (default true when the tree allows edits).
    renameable: Option<bool>,
}

impl TreeNode {
    /// A node whose caption reads `caption`.
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            caption: caption.into(),
            ..Self::default()
        }
    }

    /// A gray secondary caption drawn after the main caption, for example "Gold" + `"#1"`.
    /// It is part of the row's label for selection, hit testing and horizontal scrolling.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    /// The app's own name for the node (a path, a database key), found again with
    /// [`TreeView::key`] and [`TreeView::find`].
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    /// The index of its image in the tree's image list.
    pub fn image(mut self, index: usize) -> Self {
        self.image = Some(index);
        self
    }

    /// The image shown while the node is selected (VCL's `SelectedIndex`).
    pub fn selected_image(mut self, index: usize) -> Self {
        self.selected_image = Some(index);
        self
    }

    /// Shows a + button before the children are supplied (`cChildren = 1`): expanding the
    /// node asks the app for them.
    pub fn has_children(mut self, has: bool) -> Self {
        self.has_children = has;
        self
    }

    /// Draws the caption bold (a changed project file, a startup project).
    pub fn bold(mut self, bold: bool) -> Self {
        self.bold = bold;
        self
    }

    /// Draws the image grayed out, as an excluded or hidden item's glyph.
    pub fn dimmed(mut self, dimmed: bool) -> Self {
        self.dimmed = dimmed;
        self
    }

    /// The plain tooltip text shown while the pointer rests on the node. A richer
    /// [`tooltip`](Self::tooltip) or [`TreeView::tooltip_for`] takes precedence.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// Rich tooltip content (text lines and an optional picture) for the node.
    /// [`TreeView::tooltip_for`] is asked first when both are set.
    pub fn tooltip(mut self, tooltip: Tooltip) -> Self {
        self.tooltip = Some(tooltip);
        self
    }

    /// Whether F2 may rename this node in place when the tree has editable labels.
    pub fn renameable(mut self, renameable: bool) -> Self {
        self.renameable = Some(renameable);
        self
    }

    fn is_renameable(&self) -> bool {
        self.renameable.unwrap_or(true)
    }
}

#[derive(Debug)]
struct Node {
    data: TreeNode,
    parent: Option<NodeId>,
    /// `None` until supplied.
    children: Option<Vec<NodeId>>,
    expanded: bool,
}

impl Node {
    fn has_children(&self) -> bool {
        match &self.children {
            Some(children) => !children.is_empty(),
            None => self.data.has_children,
        }
    }
}

/// An in-place label edit (Win32's `TVM_EDITLABEL`), with the original caption.
#[derive(Debug)]
struct Editing {
    node: NodeId,
    original: String,
    /// The first key gives the internal editor the focus.
    focused: bool,
}

/// A visible row: a node whose ancestors are all expanded.
#[derive(Debug, Clone, Copy)]
struct Row {
    id: NodeId,
    level: usize,
    /// Whether the node has a sibling after it.
    more: bool,
    /// Bit `n`: the ancestor at level `n` has a sibling after it (its line continues).
    continues: u64,
}

/// A hierarchy of captions with images, expanded and collapsed with +/- buttons (VCL's
/// `TTreeView`).
pub struct TreeView<M> {
    base: Base,
    nodes: SlotMap<NodeId, Node>,
    roots: Vec<NodeId>,
    rows: Vec<Row>,
    selected: Option<NodeId>,
    /// Every selected node, including `selected`; Ctrl/Shift multi-select.
    selected_all: Vec<NodeId>,
    /// The anchor a Shift-click range starts from.
    anchor: Option<NodeId>,
    /// The node under the pointer (hot tracking; no hover painting in Classic).
    hovered: Option<NodeId>,
    vscroll: Scroll,
    hscroll: Scroll,
    images: Option<ImageList>,
    show_lines: bool,
    show_buttons: bool,
    show_root: bool,
    hide_selection: bool,
    focused: bool,
    /// Whether F2 (and the app's `begin_edit`) may rename a label (VCL's `ReadOnly =
    /// false`).
    editable_labels: bool,
    editing: Option<Editing>,
    editor: Edit<M>,
    on_change: Option<Box<dyn Fn(Option<NodeId>) -> M>>,
    on_click: Option<Box<dyn Fn(NodeId) -> M>>,
    on_activate: Option<Box<dyn Fn(NodeId) -> M>>,
    on_expand: Option<Box<dyn Fn(NodeId) -> M>>,
    on_collapse: Option<Box<dyn Fn(NodeId) -> M>>,
    on_label_edit: Option<Box<dyn Fn(NodeId, String) -> M>>,
    on_hover: Option<Box<dyn Fn(Option<NodeId>) -> M>>,
    on_context_menu: Option<Box<dyn Fn(NodeId, Point) -> M>>,
    /// Evaluates a node's tooltip on hover, so the app can build rich content lazily or
    /// supply it dynamically.
    tooltip_for: Option<Box<dyn Fn(NodeId) -> Option<Tooltip>>>,
    /// The node under a dragged payload, highlighted in the selection color.
    drop_target: Option<NodeId>,
    /// Where a drop on that node would go.
    drop_position: DropPosition,
    /// Whether a payload dropped on a node is sent to [`on_drop`](Self::on_drop).
    on_drop: Option<DropHandler<M>>,
    /// Whether the selected node can start an in-app drag.
    draggable: bool,
    /// The letters typed in the current incremental search.
    search: String,
    /// When the last letter came; a pause starts a new search.
    search_at: Option<Instant>,
    /// The row the current search starts at.
    search_start: usize,
}

impl<M> std::fmt::Debug for TreeView<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TreeView")
            .field("base", &self.base)
            .field("nodes", &self.nodes.len())
            .field("rows", &self.rows.len())
            .field("selected", &self.selected)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> TreeView<M> {
    /// An empty 121×97 tree with lines, buttons and lines at the root (VCL's defaults).
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{TreeNode, TreeView, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// let tree = ui.form().add(TreeView::new());
    /// let root = ui[tree].add_root(TreeNode::new("Workspace"));
    /// ui[tree].add_child(root, TreeNode::new("src"));
    /// # }
    /// ```
    pub fn new() -> Self {
        Self {
            base: Base::with_size(121, 97),
            nodes: SlotMap::with_key(),
            roots: Vec::new(),
            rows: Vec::new(),
            selected: None,
            selected_all: Vec::new(),
            anchor: None,
            hovered: None,
            vscroll: Scroll::new(Orientation::Vertical),
            hscroll: Scroll::new(Orientation::Horizontal),
            images: None,
            show_lines: true,
            show_buttons: true,
            show_root: true,
            hide_selection: true,
            focused: false,
            editable_labels: false,
            editing: None,
            editor: Edit::new(""),
            on_change: None,
            on_click: None,
            on_activate: None,
            on_expand: None,
            on_collapse: None,
            on_label_edit: None,
            on_hover: None,
            on_context_menu: None,
            tooltip_for: None,
            drop_target: None,
            drop_position: DropPosition::On,
            on_drop: None,
            draggable: false,
            search: String::new(),
            search_at: None,
            search_start: 0,
        }
    }

    common_widget_methods!();

    /// Adds a top-level node.
    pub fn root(mut self, node: TreeNode) -> Self {
        self.add_root(node);
        self
    }

    /// Sets the image list the nodes' image indices address.
    pub fn with_images(mut self, images: ImageList) -> Self {
        self.images = Some(images);
        self
    }

    /// Replaces the image list without rebuilding the nodes or changing expansion or
    /// selection. Images added to an existing list with
    /// [`ImageList::push`](crate::ImageList::push) can be shown with
    /// [`set_node_image`](Self::set_node_image).
    pub fn set_images(&mut self, images: ImageList) {
        self.images = Some(images);
    }

    /// The tree's image list, if one is set.
    pub fn images(&self) -> Option<&ImageList> {
        self.images.as_ref()
    }

    /// Shows or hides the lines linking parents and children.
    pub fn show_lines(mut self, show: bool) -> Self {
        self.show_lines = show;
        self
    }

    /// Shows or hides the `+`/`−` expand buttons.
    pub fn show_buttons(mut self, show: bool) -> Self {
        self.show_buttons = show;
        self
    }

    /// Lines and buttons for the top-level nodes too (VCL's `ShowRoot`, on by default).
    pub fn show_root(mut self, show: bool) -> Self {
        self.show_root = show;
        self
    }

    /// Hides the selection while the tree doesn't have the focus (VCL's `HideSelection`,
    /// on by default). Off, it shows in the face color.
    pub fn hide_selection(mut self, hide: bool) -> Self {
        self.hide_selection = hide;
        self
    }

    /// Sends `message(node)` when the user single-clicks a node's label (including the
    /// first press of a double-click, before [`on_activate`](Self::on_activate)).
    #[doc(alias = "OnClick")]
    pub fn on_click(mut self, message: impl Fn(NodeId) -> M + 'static) -> Self {
        self.on_click = Some(Box::new(message));
        self
    }

    /// Sends `message(node)` when the user opens a node: a double-click on its label or
    /// Enter while it is selected. A tree without this message keeps the common-control
    /// double-click toggle.
    pub fn on_activate(mut self, message: impl Fn(NodeId) -> M + 'static) -> Self {
        self.on_activate = Some(Box::new(message));
        self
    }

    /// Sends `message(node)` when the selection changes.
    pub fn on_change(mut self, message: impl Fn(Option<NodeId>) -> M + 'static) -> Self {
        self.on_change = Some(Box::new(message));
        self
    }

    /// Sends `message(node)` when the pointer enters a node or moves to another one, and
    /// `message(None)` when it leaves the nodes (or the tree). It runs on the same pointer
    /// event that moves the hover, so the app can update a status line or lazily prepare
    /// content. For the node's tooltip itself, [`tooltip_for`](Self::tooltip_for) is
    /// evaluated synchronously when the tooltip is read.
    pub fn on_hover(mut self, message: impl Fn(Option<NodeId>) -> M + 'static) -> Self {
        self.on_hover = Some(Box::new(message));
        self
    }

    /// Sends `message(node, point)` when a node is right-clicked (the point is relative to
    /// the tree). A right-click on empty space opens nothing.
    pub fn on_context_menu(mut self, message: impl Fn(NodeId, Point) -> M + 'static) -> Self {
        self.on_context_menu = Some(Box::new(message));
        self
    }

    /// Supplies a node's tooltip when the pointer rests on it. The callback is evaluated on
    /// hover (not stored per node), so an app can build rich content lazily or from its
    /// model without sending a message; `None` falls back to the node's
    /// [`TreeNode::tooltip`] / [`TreeNode::hint`], then the tree's own hint. Text lines are
    /// word-wrapped by [`TooltipOptions::max_width`](crate::TooltipOptions::max_width).
    pub fn tooltip_for(mut self, tooltip: impl Fn(NodeId) -> Option<Tooltip> + 'static) -> Self {
        self.tooltip_for = Some(Box::new(tooltip));
        self
    }

    /// Sends `message(node)` when a node expands. If its children haven't been supplied
    /// ([`children`](Self::children) is `None`), the app supplies them with
    /// [`set_children`](Self::set_children).
    pub fn on_expand(mut self, message: impl Fn(NodeId) -> M + 'static) -> Self {
        self.on_expand = Some(Box::new(message));
        self
    }

    /// Sends `message(node)` when the user collapses a node.
    pub fn on_collapse(mut self, message: impl Fn(NodeId) -> M + 'static) -> Self {
        self.on_collapse = Some(Box::new(message));
        self
    }

    /// Allows the user to rename a label in place: F2 starts, Enter commits, Esc cancels,
    /// and losing the focus commits. [`on_label_edit`](Self::on_label_edit) receives the
    /// committed text; this is off by default, as VCL's `ReadOnly` is.
    pub fn editable_labels(mut self, editable: bool) -> Self {
        self.editable_labels = editable;
        self
    }

    /// Sends `message(node, text)` when an in-place label edit commits with changed text.
    pub fn on_label_edit(mut self, message: impl Fn(NodeId, String) -> M + 'static) -> Self {
        self.on_label_edit = Some(Box::new(message));
        self.editable_labels = true;
        self
    }

    /// Accepts in-app drops on nodes. The handler builds the message to deliver, or `None`
    /// to ignore the drop; the payload's own type is downcast from
    /// [`DragData::custom`](crate::DragData::custom) when the app put one there.
    ///
    /// While the pointer is over a node the node is highlighted in the selection color; the
    /// position is [`DropPosition::Before`] or [`DropPosition::After`] in a row's top or
    /// bottom quarter (reordering) and [`DropPosition::On`] in the middle (moving into a folder).
    pub fn on_drop(
        mut self,
        handler: impl Fn(&crate::DragData, NodeId, DropPosition) -> Option<M> + 'static,
    ) -> Self {
        self.on_drop = Some(Box::new(handler));
        self
    }

    /// Lets the selected node start an in-app drag, with [`TreeNodeDrag`] as its payload.
    /// Off by default: a tree that reorders uses this with [`on_drop`](Self::on_drop).
    pub fn draggable(mut self, draggable: bool) -> Self {
        self.draggable = draggable;
        self
    }

    /// Starts editing `id`'s label, as the context menu's Rename does. Returns whether the
    /// edit began.
    pub fn begin_edit(&mut self, id: NodeId) -> bool {
        let Some(node) = self.nodes.get(id) else {
            return false;
        };
        if !self.editable_labels || !node.data.is_renameable() {
            return false;
        }
        let original = node.data.caption.clone();
        self.selected = Some(id);
        self.editor.set_text(&original);
        self.editor.select_all();
        self.editing = Some(Editing {
            node: id,
            original,
            focused: false,
        });
        self.rebuild();
        true
    }

    /// The node whose label is being edited.
    pub fn editing(&self) -> Option<NodeId> {
        self.editing.as_ref().map(|editing| editing.node)
    }

    /// Cancels an in-place edit without reporting it.
    pub fn cancel_edit(&mut self) {
        self.editing = None;
        self.editor.select_all();
    }

    /// Whether a node's caption is drawn bold.
    pub fn is_bold(&self, id: NodeId) -> bool {
        self.nodes.get(id).is_some_and(|node| node.data.bold)
    }

    /// Draws the node's caption bold or not, silently.
    pub fn set_bold(&mut self, id: NodeId, bold: bool) {
        if let Some(node) = self.nodes.get_mut(id) {
            node.data.bold = bold;
        }
    }

    /// Draws the node's image grayed out or not, silently.
    pub fn set_dimmed(&mut self, id: NodeId, dimmed: bool) {
        if let Some(node) = self.nodes.get_mut(id) {
            node.data.dimmed = dimmed;
        }
    }

    /// Whether a node's image is drawn grayed out.
    pub fn is_dimmed(&self, id: NodeId) -> bool {
        self.nodes.get(id).is_some_and(|node| node.data.dimmed)
    }

    /// The node under a widget-relative point, for a context menu. `font` and `metrics` are
    /// the form's ([`Ui::font`](crate::Ui::font),
    /// [`Ui::theme_metrics`](crate::Ui::theme_metrics)).
    pub fn hit_test(
        &self,
        point: Point,
        font: Option<&Font>,
        metrics: &ThemeMetrics,
    ) -> Option<NodeId> {
        let (area, _, _) = self.layout(font, metrics);
        if !area.contains(point) {
            return None;
        }
        let height = self.row_height(font, metrics);
        let index = self.top_row() + ((point.y - area.y) / height).max(0) as usize;
        self.rows.get(index).map(|row| row.id)
    }

    fn insert(&mut self, node: TreeNode, parent: Option<NodeId>) -> NodeId {
        self.nodes.insert(Node {
            data: node,
            parent,
            children: None,
            expanded: false,
        })
    }

    /// Adds a top-level node and returns its id.
    pub fn add_root(&mut self, node: TreeNode) -> NodeId {
        let id = self.insert(node, None);
        self.roots.push(id);
        self.rebuild();
        id
    }

    /// Adds a child at the end of `parent`'s children.
    pub fn add_child(&mut self, parent: NodeId, node: TreeNode) -> Option<NodeId> {
        self.nodes.get(parent)?;
        let id = self.insert(node, Some(parent));
        self.nodes[parent]
            .children
            .get_or_insert_with(Vec::new)
            .push(id);
        self.rebuild();
        Some(id)
    }

    /// Replaces `parent`'s children. With none, its + button goes away.
    pub fn set_children(
        &mut self,
        parent: NodeId,
        children: impl IntoIterator<Item = TreeNode>,
    ) -> Vec<NodeId> {
        if !self.nodes.contains_key(parent) {
            return Vec::new();
        }
        for child in self.nodes[parent].children.take().unwrap_or_default() {
            self.free(child);
        }
        let ids: Vec<NodeId> = children
            .into_iter()
            .map(|node| self.insert(node, Some(parent)))
            .collect();
        self.nodes[parent].children = Some(ids.clone());
        self.rebuild();
        ids
    }

    /// Removes a node and everything under it.
    pub fn remove(&mut self, id: NodeId) {
        let Some(node) = self.nodes.get(id) else {
            return;
        };
        match node.parent {
            Some(parent) => {
                if let Some(children) = &mut self.nodes[parent].children {
                    children.retain(|c| *c != id);
                }
            }
            None => self.roots.retain(|r| *r != id),
        }
        self.free(id);
        self.rebuild();
    }

    /// Removes every node.
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.roots.clear();
        self.selected = None;
        self.selected_all.clear();
        self.anchor = None;
        self.hovered = None;
        self.rebuild();
    }

    fn free(&mut self, id: NodeId) {
        if self.hovered == Some(id) {
            self.hovered = None;
        }
        if self
            .editing
            .as_ref()
            .is_some_and(|editing| editing.node == id)
        {
            self.editing = None;
        }
        if let Some(node) = self.nodes.remove(id) {
            if self.selected == Some(id) {
                self.selected = node.parent;
            }
            if self.anchor == Some(id) {
                self.anchor = self.selected;
            }
            self.selected_all.retain(|other| *other != id);
            for child in node.children.unwrap_or_default() {
                self.free(child);
            }
        }
    }

    /// The top-level nodes, in creation order.
    pub fn roots(&self) -> &[NodeId] {
        &self.roots
    }

    /// A node's children, or `None` if they haven't been supplied.
    pub fn children(&self, id: NodeId) -> Option<&[NodeId]> {
        self.nodes.get(id)?.children.as_deref()
    }

    /// The node's parent, or `None` for a root.
    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.nodes.get(id)?.parent
    }

    /// The node's caption.
    pub fn caption(&self, id: NodeId) -> Option<&str> {
        Some(&self.nodes.get(id)?.data.caption)
    }

    /// Sets a node's caption, silently.
    pub fn set_caption(&mut self, id: NodeId, caption: impl Into<String>) {
        if let Some(node) = self.nodes.get_mut(id) {
            node.data.caption = caption.into();
        }
    }

    /// A node's gray detail text, if it has one.
    pub fn detail(&self, id: NodeId) -> Option<&str> {
        self.nodes.get(id).map(|node| node.data.detail.as_str())
    }

    /// Sets or clears a node's gray detail text, silently.
    pub fn set_detail(&mut self, id: NodeId, detail: impl Into<String>) {
        if let Some(node) = self.nodes.get_mut(id) {
            node.data.detail = detail.into();
        }
    }

    /// The app's key for the node, if it set one.
    pub fn key(&self, id: NodeId) -> Option<&str> {
        Some(&self.nodes.get(id)?.data.key)
    }

    /// Replaces a node's image (VCL's `ImageIndex`). Silent; the app changes it from an
    /// expand/collapse message to show open and closed folders.
    pub fn set_image(&mut self, id: NodeId, image: Option<usize>) {
        self.set_node_image(id, image);
    }

    /// Replaces one node's image index without rebuilding the tree or changing expansion or
    /// selection. Pass `Some(index)`, a bare `index`, or `None` to clear it.
    pub fn set_node_image(&mut self, id: NodeId, image: impl Into<Option<usize>>) {
        if let Some(node) = self.nodes.get_mut(id) {
            node.data.image = image.into();
        }
    }

    /// The image index configured on a node, if any.
    pub fn node_image(&self, id: NodeId) -> Option<usize> {
        self.nodes.get(id).and_then(|node| node.data.image)
    }

    /// Replaces a node's selected image (VCL's `SelectedIndex`). Silent.
    pub fn set_selected_image(&mut self, id: NodeId, image: Option<usize>) {
        if let Some(node) = self.nodes.get_mut(id) {
            node.data.selected_image = image;
        }
    }

    /// The first node with `key`.
    pub fn find(&self, key: &str) -> Option<NodeId> {
        self.nodes
            .iter()
            .find(|(_, node)| node.data.key == key)
            .map(|(id, _)| id)
    }

    /// Whether the node's children show.
    pub fn is_expanded(&self, id: NodeId) -> bool {
        self.nodes.get(id).is_some_and(|n| n.expanded)
    }

    /// Expands a node without sending a message.
    pub fn expand(&mut self, id: NodeId) {
        if let Some(node) = self.nodes.get_mut(id) {
            node.expanded = true;
            self.rebuild();
        }
    }

    /// Collapses a node without sending a message.
    pub fn collapse(&mut self, id: NodeId) {
        if let Some(node) = self.nodes.get_mut(id) {
            node.expanded = false;
            self.after_collapse(id);
            self.rebuild();
        }
    }

    /// The selected node.
    pub fn selected(&self) -> Option<NodeId> {
        self.selected
    }

    /// Every selected node in visible row order (the primary selection included).
    pub fn selected_rows(&self) -> Vec<NodeId> {
        let mut nodes: Vec<(usize, NodeId)> = self
            .selected_all
            .iter()
            .copied()
            .filter_map(|id| self.row_of(id).map(|row| (row, id)))
            .collect();
        nodes.sort_by_key(|(row, _)| *row);
        nodes.into_iter().map(|(_, id)| id).collect()
    }

    /// Whether `id` is part of the current selection.
    pub fn is_selected(&self, id: NodeId) -> bool {
        self.selected_all.contains(&id)
    }

    /// Selects several nodes (expanding their ancestors and scrolling to the first),
    /// without sending a message. Returns the primary node.
    pub fn set_selected_rows(&mut self, ids: impl IntoIterator<Item = NodeId>) -> Option<NodeId> {
        let mut nodes: Vec<NodeId> = Vec::new();
        for id in ids {
            if self.nodes.contains_key(id) && !nodes.contains(&id) {
                nodes.push(id);
            }
        }
        for id in &nodes {
            let mut parent = self.nodes[*id].parent;
            while let Some(p) = parent {
                self.nodes[p].expanded = true;
                parent = self.nodes[p].parent;
            }
        }
        if !nodes.is_empty() {
            self.rebuild();
        }
        let primary = nodes.first().copied();
        self.selected = primary;
        self.selected_all = nodes;
        self.anchor = primary;
        self.scroll_to_selection();
        primary
    }

    /// Selects a node (expanding its ancestors and scrolling to it), without sending a
    /// message.
    pub fn set_selected(&mut self, id: Option<NodeId>) {
        let id = id.filter(|id| self.nodes.contains_key(*id));
        if let Some(id) = id {
            let mut parent = self.nodes[id].parent;
            while let Some(p) = parent {
                self.nodes[p].expanded = true;
                parent = self.nodes[p].parent;
            }
            self.rebuild();
        }
        self.selected = id;
        self.selected_all = id.into_iter().collect();
        self.anchor = id;
        self.scroll_to_selection();
    }

    /// The rows shown, top to bottom: nodes whose ancestors are all expanded.
    pub fn visible_nodes(&self) -> Vec<NodeId> {
        self.rows.iter().map(|r| r.id).collect()
    }

    /// The first visible display row.
    pub fn top_row(&self) -> usize {
        self.vscroll.pos() as usize
    }

    /// The node under the pointer, if any.
    pub fn hovered_node(&self) -> Option<NodeId> {
        self.hovered
    }

    /// Sets a node's plain tooltip text silently. Changes show on the next hover.
    pub fn set_node_hint(&mut self, id: NodeId, hint: impl Into<String>) {
        if let Some(node) = self.nodes.get_mut(id) {
            node.data.hint = hint.into();
        }
    }

    /// Sets or clears a node's rich tooltip silently. Changes show on the next hover;
    /// [`tooltip_for`](Self::tooltip_for) still takes precedence when it returns `Some`.
    pub fn set_node_tooltip(&mut self, id: NodeId, tooltip: Option<Tooltip>) {
        if let Some(node) = self.nodes.get_mut(id) {
            node.data.tooltip = tooltip;
        }
    }

    /// Recomputes the visible rows after the tree changed.
    fn rebuild(&mut self) {
        fn walk(
            nodes: &SlotMap<NodeId, Node>,
            ids: &[NodeId],
            level: usize,
            continues: u64,
            rows: &mut Vec<Row>,
        ) {
            for (i, id) in ids.iter().enumerate() {
                let more = i + 1 < ids.len();
                rows.push(Row {
                    id: *id,
                    level,
                    more,
                    continues,
                });
                let node = &nodes[*id];
                if node.expanded
                    && let Some(children) = &node.children
                {
                    let bit = if more && level < MAX_LINE_LEVELS {
                        1 << level
                    } else {
                        0
                    };
                    walk(nodes, children, level + 1, continues | bit, rows);
                }
            }
        }
        let mut rows = Vec::with_capacity(self.rows.len());
        walk(&self.nodes, &self.roots, 0, 0, &mut rows);
        self.rows = rows;
        if self.selected.is_some_and(|id| !self.nodes.contains_key(id)) {
            self.selected = None;
        }
        self.selected_all.retain(|id| self.nodes.contains_key(*id));
        if self.selected.is_none() && !self.selected_all.is_empty() {
            self.selected = self.selected_all.first().copied();
        }
        if let Some(selected) = self.selected
            && !self.selected_all.contains(&selected)
        {
            self.selected_all.push(selected);
        }
        if self.anchor.is_some_and(|id| !self.nodes.contains_key(id)) {
            self.anchor = self.selected;
        }
    }

    fn is_descendant_of(&self, mut node: NodeId, ancestor: NodeId) -> bool {
        while let Some(n) = self.nodes.get(node) {
            if let Some(parent) = n.parent {
                if parent == ancestor {
                    return true;
                }
                node = parent;
            } else {
                break;
            }
        }
        false
    }

    /// After collapsing `id`, a selection hidden under it moves to it, as in Win32.
    fn after_collapse(&mut self, id: NodeId) -> bool {
        let hidden: Vec<NodeId> = self
            .selected_all
            .iter()
            .copied()
            .filter(|node| self.is_descendant_of(*node, id))
            .collect();
        let primary_hidden = self
            .selected
            .is_some_and(|node| hidden.contains(&node) || self.is_descendant_of(node, id));
        if hidden.is_empty() && !primary_hidden {
            return false;
        }
        self.selected_all.retain(|node| !hidden.contains(node));
        if !self.selected_all.contains(&id) {
            self.selected_all.push(id);
        }
        if primary_hidden {
            self.selected = Some(id);
        }
        if self.anchor.is_some_and(|node| {
            hidden.contains(&node) || node == id || self.is_descendant_of(node, id)
        }) {
            self.anchor = Some(id);
        }
        true
    }

    fn row_of(&self, id: NodeId) -> Option<usize> {
        self.rows.iter().position(|r| r.id == id)
    }

    fn row_height(&self, font: Option<&Font>, metrics: &ThemeMetrics) -> i32 {
        let image = self
            .images
            .as_ref()
            .map_or(0, |list| list.image_size().height);
        let text = if metrics.tree_row_height > 0 {
            metrics.tree_row_height
        } else {
            row_height(font) + 3
        };
        text.max(image)
    }

    /// The left edge of a row's image (or label, without images), before scrolling.
    fn content_x(&self, level: usize) -> i32 {
        let root = i32::from(self.show_root && (self.show_lines || self.show_buttons));
        INDENT * (level as i32 + root)
    }

    /// A row's image and label rectangles relative to the rows' area, before scrolling.
    fn parts(&self, row: &Row, y: i32, height: i32, font: Option<&Font>) -> (Option<Rect>, Rect) {
        let x = self.content_x(row.level);
        let image = self.images.as_ref().map(|list| {
            let size = list.image_size();
            Rect::new(x, y + (height - size.height) / 2, size.width, size.height)
        });
        let label_x = if image.is_some() { x + IMAGE_STEP } else { x };
        let node = &self.nodes[row.id].data;
        let style = TextStyle {
            bold: node.bold,
            ..TextStyle::default()
        };
        let caption_width = crate::text::measure(font, &node.caption, style).width;
        let detail_width = if node.detail.is_empty() {
            0
        } else {
            DETAIL_GAP + crate::text::measure(font, &node.detail, style).width
        };
        let width = caption_width + detail_width + 2 * LABEL_TEXT;
        (image, Rect::new(label_x, y, width, height))
    }

    /// The widest caption row, for the sideways scroll range. Details are cut
    /// off with an ellipsis at the right edge instead of widening the tree.
    fn content_width(&self, font: Option<&Font>) -> i32 {
        self.rows
            .iter()
            .map(|r| {
                let x = self.content_x(r.level);
                let image = self.images.as_ref().map(|list| list.image_size().width);
                let label_x = if image.is_some() { x + IMAGE_STEP } else { x };
                let node = &self.nodes[r.id].data;
                let style = TextStyle {
                    bold: node.bold,
                    ..TextStyle::default()
                };
                let caption = measure(font, &node.caption, style).width;
                label_x + caption + 2 * LABEL_TEXT + 2
            })
            .max()
            .unwrap_or(0)
    }

    /// The rows' area and the scroll bars, widget-relative.
    fn layout(
        &self,
        font: Option<&Font>,
        metrics: &ThemeMetrics,
    ) -> (Rect, Option<Rect>, Option<Rect>) {
        let size = self.base.size();
        let bar = metrics.scrollbar_size;
        let inner =
            Rect::from_origin_size(Point::default(), size).inset(metrics.field_border.max(0));
        let row = self.row_height(font, metrics);
        let content = self.rows.len() as i64 * i64::from(row);
        let width = self.content_width(font);
        let (mut vbar, mut hbar) = (false, false);
        for _ in 0..2 {
            let w = inner.width - if vbar { bar } else { 0 };
            let h = inner.height - if hbar { bar } else { 0 };
            hbar = width > w;
            vbar = content > i64::from(h);
        }
        let w = inner.width - if vbar { bar } else { 0 };
        let h = inner.height - if hbar { bar } else { 0 };
        (
            Rect::new(inner.x, inner.y, w, h),
            vbar.then(|| Rect::new(inner.x + w, inner.y, bar, h)),
            hbar.then(|| Rect::new(inner.x, inner.y + h, w, bar)),
        )
    }

    /// The row under a dragged payload and where a drop there would go.
    fn drop_at(
        &self,
        point: Point,
        font: Option<&Font>,
        metrics: &ThemeMetrics,
    ) -> Option<(NodeId, DropPosition)> {
        let (area, _, _) = self.layout(font, metrics);
        if !area.contains(point) {
            return None;
        }
        let height = self.row_height(font, metrics).max(1);
        let index = self.top_row() + ((point.y - area.y) / height) as usize;
        let row = self.rows.get(index)?;
        let y = (point.y - area.y).rem_euclid(height);
        let position = if y < height / 4 {
            DropPosition::Before
        } else if y >= height * 3 / 4 {
            DropPosition::After
        } else {
            DropPosition::On
        };
        Some((row.id, position))
    }

    fn sync(
        &mut self,
        font: Option<&Font>,
        metrics: &ThemeMetrics,
    ) -> (Rect, Option<Rect>, Option<Rect>) {
        let layout = self.layout(font, metrics);
        let row = self.row_height(font, metrics);
        let total = i32::try_from(self.rows.len()).unwrap_or(i32::MAX);
        self.vscroll
            .set_range(total, (layout.0.height / row).max(1));
        self.hscroll
            .set_range(self.content_width(font), layout.0.width);
        self.hscroll.line = H_LINE;
        layout
    }

    fn scroll_to_selection(&mut self) {
        let Some(index) = self.selected.and_then(|id| self.row_of(id)) else {
            return;
        };
        let page = self.vscroll.page().max(1) as usize;
        let top = self.top_row();
        if index < top {
            self.vscroll.set_pos(index as i32);
        } else if index >= top + page {
            self.vscroll.set_pos((index + 1 - page) as i32);
        }
    }

    /// Gives the internal editor the focus on the first key after a programmatic
    /// `begin_edit`, where no event context was available.
    fn ensure_editing_focus(&mut self, cx: &mut EventCx<'_, M>) {
        if self
            .editing
            .as_ref()
            .is_some_and(|editing| !editing.focused)
        {
            <Edit<M> as WidgetImpl<M>>::focus(&mut self.editor, true, false, cx);
            if let Some(editing) = &mut self.editing {
                editing.focused = true;
            }
        }
    }

    /// Commits the in-place edit, reporting a changed caption.
    fn commit_edit(&mut self, cx: &mut EventCx<'_, M>) {
        let Some(editing) = self.editing.take() else {
            return;
        };
        <Edit<M> as WidgetImpl<M>>::focus(&mut self.editor, false, false, cx);
        let text = self.editor.text().to_owned();
        if text != editing.original && !text.is_empty() {
            if let Some(node) = self.nodes.get_mut(editing.node) {
                node.data.caption = text.clone();
            }
            if let Some(message) = &self.on_label_edit {
                cx.emit(message(editing.node, text));
            }
        }
        cx.request_redraw();
    }

    /// Selects `id` as the user did: reports it and scrolls to it.
    fn choose(&mut self, id: Option<NodeId>, cx: &mut EventCx<'_, M>) {
        let id = id.filter(|id| self.nodes.contains_key(*id));
        let all: Vec<NodeId> = id.into_iter().collect();
        self.anchor = id;
        if id == self.selected && self.selected_all == all {
            return;
        }
        self.selected = id;
        self.selected_all = all;
        self.scroll_to_selection();
        if let Some(message) = &self.on_change {
            cx.emit(message(id));
        }
        cx.request_redraw();
    }

    /// Toggles `id` in the selection (Ctrl+click).
    fn toggle_selection(&mut self, id: NodeId, cx: &mut EventCx<'_, M>) {
        if !self.nodes.contains_key(id) {
            return;
        }
        let before = (self.selected, self.selected_all.clone());
        if let Some(position) = self.selected_all.iter().position(|other| *other == id) {
            self.selected_all.remove(position);
            if self.selected == Some(id) {
                self.selected = self.selected_all.last().copied();
            }
            if self.anchor == Some(id) {
                self.anchor = self.selected;
            }
        } else {
            self.selected_all.push(id);
            self.selected = Some(id);
            self.anchor = Some(id);
        }
        if before != (self.selected, self.selected_all.clone()) {
            self.scroll_to_selection();
            if let Some(message) = &self.on_change {
                cx.emit(message(self.selected));
            }
            cx.request_redraw();
        }
    }

    /// Selects the visible rows from the anchor to `id` (Shift+click or Shift+arrow).
    fn select_range(&mut self, id: NodeId, cx: &mut EventCx<'_, M>) {
        let anchor = self.anchor.or(self.selected).unwrap_or(id);
        let (Some(_), Some(target)) = (self.row_of(anchor), self.row_of(id)) else {
            self.choose(Some(id), cx);
            return;
        };
        let start = self.row_of(anchor).unwrap_or(target).min(target);
        let end = self.row_of(anchor).unwrap_or(target).max(target);
        let all: Vec<NodeId> = self.rows[start..=end].iter().map(|row| row.id).collect();
        self.anchor = Some(anchor);
        if self.selected == Some(id) && self.selected_all == all {
            return;
        }
        self.selected = Some(id);
        self.selected_all = all;
        self.scroll_to_selection();
        if let Some(message) = &self.on_change {
            cx.emit(message(self.selected));
        }
        cx.request_redraw();
    }

    /// Expands or collapses `id` as the user did.
    fn set_expanded(&mut self, id: NodeId, expand: bool, cx: &mut EventCx<'_, M>) {
        let Some(node) = self.nodes.get_mut(id) else {
            return;
        };
        if node.expanded == expand || (expand && !node.has_children()) {
            return;
        }
        node.expanded = expand;
        if expand {
            if let Some(message) = &self.on_expand {
                cx.emit(message(id));
            }
        } else {
            if self.after_collapse(id)
                && let Some(message) = &self.on_change
            {
                cx.emit(message(Some(id)));
            }
            if let Some(message) = &self.on_collapse {
                cx.emit(message(id));
            }
        }
        self.rebuild();
        cx.request_redraw();
    }

    /// Expands `id` and everything under it that is loaded (the `*` key).
    fn expand_all(&mut self, id: NodeId, cx: &mut EventCx<'_, M>) {
        self.set_expanded(id, true, cx);
        for child in self
            .children(id)
            .map(<[NodeId]>::to_vec)
            .unwrap_or_default()
        {
            self.expand_all(child, cx);
        }
    }

    fn paint_box(cx: &mut PaintCx<'_>, center: Point, expanded: bool) {
        let s = cx.scheme;
        let size = cx.metrics().tree_box.max(1);
        let rect = Rect::new(center.x - size / 2, center.y - size / 2, size, size);
        let name = if expanded {
            "TreeView.Glyph.Open"
        } else {
            "TreeView.Glyph.Closed"
        };
        if !cx.nine_slice_named(name, rect) {
            cx.list().fill_rect(rect, s.window);
            cx.frame_rect(rect, s.button_shadow);
            cx.list()
                .fill_rect(Rect::new(center.x - 2, center.y, 5, 1), s.window_text);
            if !expanded {
                cx.list()
                    .fill_rect(Rect::new(center.x, center.y - 2, 1, 5), s.window_text);
            }
        }
    }

    /// A dotted line in the shadow color: pixels where x + y is even, counted from the
    /// content's origin (measured on Windows 2000).
    fn dots(cx: &mut PaintCx<'_>, rect: Rect, origin: Point) {
        let color = cx.scheme.button_shadow;
        let list = cx.list();
        for y in rect.y..rect.bottom() {
            for x in rect.x..rect.right() {
                if (x - origin.x + y - origin.y).rem_euclid(2) == 0 {
                    list.fill_rect(Rect::new(x, y, 1, 1), color);
                }
            }
        }
    }

    fn paint_rows(&self, cx: &mut PaintCx<'_>, area: Rect, height: i32) {
        let s = cx.scheme;
        let font = cx.text.font;
        let show = self.focused || !self.hide_selection;
        let (sel_back, sel_text) = if self.focused {
            (s.highlight, s.highlight_text)
        } else {
            (s.button_face, s.button_text)
        };
        let sel_text = cx.text_color_named("TreeView.Item.Selected", sel_text);
        let top = self.top_row();
        let visible = (area.height + height - 1) / height;
        let x0 = area.x - self.hscroll.pos();
        let root_lines = self.show_root;
        let origin = Point::new(x0, area.y);
        cx.list().push_clip(area);
        for (i, row) in self
            .rows
            .iter()
            .skip(top)
            .take(visible.max(0) as usize)
            .enumerate()
        {
            let y = area.y + i as i32 * height;
            let node = &self.nodes[row.id];
            let mid = y + height / 2;
            // The button column of a level: 8 px into the indent before its content.
            let column = |level: usize| x0 + self.content_x(level) - INDENT + 8;
            if self.show_lines && (row.level > 0 || root_lines) {
                let bx = column(row.level);
                // Ancestors whose lines pass through this row.
                for level in 0..row.level.min(MAX_LINE_LEVELS) {
                    if row.continues & (1 << level) != 0 && (level > 0 || root_lines) {
                        Self::dots(cx, Rect::new(column(level), y, 1, height), origin);
                    }
                }
                // This node's own line: from above (unless it is the very first row), down
                // to the middle, on down if a sibling follows, and across to the content.
                let first = top + i == 0 && row.level == 0;
                let from = if first { mid } else { y };
                let to = if row.more { y + height } else { mid + 1 };
                Self::dots(cx, Rect::new(bx, from, 1, to - from), origin);
                let content = x0 + self.content_x(row.level);
                Self::dots(cx, Rect::new(bx + 1, mid, content - bx - 1, 1), origin);
            }
            if self.show_buttons && node.has_children() && (row.level > 0 || root_lines) {
                Self::paint_box(cx, Point::new(column(row.level), mid), node.expanded);
            }
            let selected = show && self.is_selected(row.id);
            let drop_here = show && self.drop_target == Some(row.id);
            let has_hot = cx.part_named("TreeView.Item.Hot").is_some();
            let hovered = has_hot && !selected && !drop_here && self.hovered == Some(row.id);
            let hot_text = cx.text_color_named("TreeView.Item.Hot", s.window_text);
            // XP Explorer's tree hot state is a link (navy and underlined); Vista's is
            // a pale blue rounded box with the normal text color.
            let hot_link = hot_text != s.window_text;
            let (image, label) = self.parts(row, y, height, font);
            let label = label.translate(Point::new(x0, 0));
            let image = image.map(|r| r.translate(Point::new(x0, 0)));
            let left = image.map_or(label.x, |r| r.x);
            let sel_rect = Rect::new(left, label.y, label.right() - left, label.height);
            // Win32 draws the item image unobscured; the selection highlight covers the
            // caption text box (plus any detail), never the image column.
            let selection_rect = label;
            let fallback = if selected || drop_here {
                !cx.nine_slice_named("TreeView.Item.Selected", selection_rect)
            } else if hovered && !hot_link {
                !cx.nine_slice_named("TreeView.Item.Hot", sel_rect)
            } else {
                false
            };
            if fallback {
                cx.list().fill_rect(selection_rect, sel_back);
            }
            if let (Some(image), Some(list)) = (image, &self.images) {
                let index = if self.is_selected(row.id) {
                    node.data.selected_image.or(node.data.image)
                } else {
                    node.data.image
                };
                if let Some(picture) = index.and_then(|i| list.get(i)) {
                    if node.data.dimmed {
                        cx.disabled_image(image.origin(), picture);
                    } else {
                        cx.image(image, picture);
                    }
                }
            }
            let color = if selected || drop_here {
                sel_text
            } else if hovered {
                hot_text
            } else if self.base.enabled {
                s.window_text
            } else {
                s.gray_text
            };
            let text_y = y + (height - row_height(font)) / 2;
            if self
                .editing
                .as_ref()
                .is_some_and(|editing| editing.node == row.id)
            {
                // The in-place editor covers the caption, as SysTreeView32's child edit does.
                let saved = cx.rect;
                cx.list().fill_rect(label, s.window);
                cx.rect = label;
                <Edit<M> as WidgetImpl<M>>::paint(&self.editor, cx);
                cx.rect = saved;
            } else {
                let mut style = cx.ui_style();
                style.bold = node.data.bold;
                let text_x = label.x + LABEL_TEXT;
                let text_width = cx.measure(&node.data.caption, style).width;
                cx.text(
                    Point::new(text_x, text_y),
                    &node.data.caption,
                    color,
                    style,
                    None,
                );
                if !node.data.detail.is_empty() {
                    let detail_color = if selected || drop_here {
                        sel_text
                    } else {
                        s.gray_text
                    };
                    let detail_x = text_x + text_width + DETAIL_GAP;
                    let room = area.right() - detail_x;
                    if room > 0 {
                        let detail = ellipsize_detail(font, &node.data.detail, room, style);
                        cx.text(
                            Point::new(detail_x, text_y),
                            &detail,
                            detail_color,
                            style,
                            None,
                        );
                    }
                }
                if hovered && hot_link {
                    let underline_y = text_y + row_height(font) - 3;
                    cx.list()
                        .fill_rect(Rect::new(text_x, underline_y, text_width, 1), hot_text);
                }
            }
            if self.focused
                && self.selected == Some(row.id)
                && self.editing.is_none()
                && cx.show_focus
            {
                // Every pixel of the ring: black and the highlight's inverse, alternating
                // (measured on Windows 2000).
                let (odd, even) = (sel_back.inverted(), s.window.inverted());
                let list = cx.list();
                let mut dot = |x: i32, y: i32| {
                    let color = if (x + y).rem_euclid(2) == 1 {
                        odd
                    } else {
                        even
                    };
                    list.fill_rect(Rect::new(x, y, 1, 1), color);
                };
                for x in label.x..label.right() {
                    dot(x, label.y);
                    dot(x, label.bottom() - 1);
                }
                for y in label.y + 1..label.bottom() - 1 {
                    dot(label.x, y);
                    dot(label.right() - 1, y);
                }
            }
        }
        cx.list().pop_clip();
    }
}

impl<M: 'static> Default for TreeView<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: 'static> WidgetImpl<M> for TreeView<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Tree,
            name: String::new(),
            value: self
                .selected
                .and_then(|id| self.caption(id))
                .map(str::to_owned),
            checked: None,
            description: None,
        }
    }

    fn accessible_children(&self, cx: &AccessibilityCx<'_>) -> Vec<AccessibleChild> {
        let (area, _, _) = self.layout(cx.font, cx.metrics);
        let row_h = self.row_height(cx.font, cx.metrics);
        let top = self.top_row();
        let visible = ((area.height + row_h - 1) / row_h).max(0) as usize;
        let mut out = Vec::new();
        for index in top..(top + visible).min(self.rows.len()) {
            let row = self.rows[index];
            let node = &self.nodes[row.id];
            out.push(AccessibleChild {
                role: Role::TreeItem,
                name: node.data.caption.clone(),
                value: None,
                checked: None,
                selected: Some(self.is_selected(row.id)),
                expanded: node.has_children().then_some(node.expanded),
                disabled: false,
                bounds: Rect::new(
                    area.x,
                    area.y + (index - top) as i32 * row_h,
                    area.width,
                    row_h,
                ),
                id: slotmap::Key::data(&row.id).as_ffi(),
            });
        }
        out
    }

    fn a11y_click(&mut self, id: u64, cx: &mut EventCx<'_, M>) -> bool {
        let node: NodeId = slotmap::KeyData::from_ffi(id).into();
        if !self.nodes.contains_key(node) {
            return false;
        }
        self.choose(Some(node), cx);
        true
    }

    fn a11y_expand(&mut self, id: u64, expand: bool, cx: &mut EventCx<'_, M>) -> bool {
        let node: NodeId = slotmap::KeyData::from_ffi(id).into();
        let Some(data) = self.nodes.get(node) else {
            return false;
        };
        if expand && !data.has_children() {
            return false;
        }
        self.set_expanded(node, expand, cx);
        true
    }

    fn a11y_scroll_into_view(&mut self, id: u64) -> bool {
        let node: NodeId = slotmap::KeyData::from_ffi(id).into();
        let Some(index) = self.row_of(node) else {
            return false;
        };
        let page = self.vscroll.page().max(1) as usize;
        let top = self.top_row();
        if index < top {
            self.vscroll.set_pos(index as i32);
        } else if index >= top + page {
            self.vscroll.set_pos((index + 1 - page) as i32);
        }
        true
    }

    fn focusable(&self) -> bool {
        true
    }

    fn tooltip_at(
        &self,
        point: Point,
        font: Option<&Font>,
        _style: TextStyle,
        metrics: &ThemeMetrics,
        _command_bar: crate::command_bar::CommandBarStyle,
    ) -> Option<Tooltip> {
        if let Some(id) = self.hit_test(point, font, metrics) {
            if let Some(lookup) = &self.tooltip_for
                && let Some(tooltip) = lookup(id).filter(|tooltip| !tooltip.is_empty())
            {
                return Some(tooltip);
            }
            if let Some(node) = self.nodes.get(id) {
                if let Some(tooltip) = &node.data.tooltip
                    && !tooltip.is_empty()
                {
                    return Some(tooltip.clone());
                }
                if !node.data.hint.is_empty() {
                    return Some(Tooltip::new(node.data.hint.clone()));
                }
            }
        }
        if let Some(tooltip) = &self.base.tooltip
            && !tooltip.is_empty()
        {
            return Some(tooltip.clone());
        }
        (!self.base.hint.is_empty()).then(|| Tooltip::new(self.base.hint.clone()))
    }

    fn tooltip_part_at(
        &self,
        point: Point,
        font: Option<&Font>,
        _style: TextStyle,
        metrics: &ThemeMetrics,
        _command_bar: crate::command_bar::CommandBarStyle,
    ) -> Option<Rect> {
        self.hit_test(point, font, metrics)?;
        let (area, _, _) = self.layout(font, metrics);
        if !area.contains(point) {
            return None;
        }
        let height = self.row_height(font, metrics).max(1);
        let offset = ((point.y - area.y) / height).max(0);
        Some(Rect::new(
            area.x,
            area.y + offset * height,
            area.width,
            height,
        ))
    }

    fn context_menu(&mut self, at: Point, cx: &mut EventCx<'_, M>) -> bool {
        let font = cx.font().cloned();
        let metrics = cx.metrics;
        let Some(id) = self.hit_test(at, font.as_ref(), &metrics) else {
            return false;
        };
        let Some(handler) = &self.on_context_menu else {
            return false;
        };
        let message = handler(id, at);
        cx.emit(message);
        true
    }

    fn wants(&self) -> Wants {
        Wants {
            keys_first: false,
            arrows: true,
            chars: true,
            all_keys: self.editing.is_some(),
            enter: self.on_activate.is_some(),
            tabs: false,
        }
    }

    fn has_caret(&self) -> bool {
        self.editing.is_some()
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let s = cx.scheme;
        let metrics = *cx.metrics();
        let rect = cx.rect;
        let font = cx.text.font;
        if !cx.nine_slice_named("TreeView.Field.Normal", rect) {
            cx.list().fill_rect(rect, s.window);
            cx.edge(rect, Edge::Sunken);
        }
        let (area, vbar, hbar) = self.layout(font, &metrics);
        let origin = rect.origin();
        let height = self.row_height(font, &metrics);
        self.paint_rows(cx, area.translate(origin), height);
        if let Some(bar) = vbar {
            let mut scroll = self.vscroll;
            let total = i32::try_from(self.rows.len()).unwrap_or(i32::MAX);
            scroll.set_range(total, (area.height / height).max(1));
            scroll.enabled = self.base.enabled;
            scroll.paint(cx, bar.translate(origin));
        }
        if let Some(bar) = hbar {
            let mut scroll = self.hscroll;
            scroll.set_range(self.content_width(font), area.width);
            scroll.enabled = self.base.enabled;
            scroll.paint(cx, bar.translate(origin));
        }
        if let (Some(v), Some(h)) = (vbar, hbar) {
            let bar = metrics.scrollbar_size;
            let corner = Rect::new(v.x, h.y, bar, bar).translate(origin);
            cx.list().fill_rect(corner, s.button_face);
            crate::frame::paint_scroll_corner_grip(cx, corner);
        }
    }

    fn drag_source(&self, _point: Point) -> Option<crate::DragData> {
        if !self.draggable || !self.base.enabled {
            return None;
        }
        let node = self.selected?;
        let caption = self.caption(node)?.to_owned();
        Some(crate::DragData::text(caption).custom(TreeNodeDrag { node }))
    }

    fn can_drop(&self, _data: &crate::DragData, point: Point) -> bool {
        self.on_drop.is_some()
            && self.base.enabled
            && self
                .drop_at(point, None, &ThemeMetrics::default())
                .is_some()
    }

    fn drag_move(
        &mut self,
        _data: &crate::DragData,
        point: Point,
        _effect: crate::DropEffect,
        cx: &mut EventCx<'_, M>,
    ) {
        let metrics = cx.metrics;
        let Some((node, position)) = self.drop_at(point, cx.font(), &metrics) else {
            if self.drop_target.take().is_some() {
                cx.request_redraw();
            }
            return;
        };
        if self.drop_target != Some(node) || self.drop_position != position {
            self.drop_target = Some(node);
            self.drop_position = position;
            cx.request_redraw();
        }
    }

    fn accepts_files(&self) -> bool {
        self.on_drop.is_some()
    }

    fn drag_leave(&mut self, cx: &mut EventCx<'_, M>) {
        if self.drop_target.take().is_some() {
            cx.request_redraw();
        }
    }

    fn drop_data(
        &mut self,
        data: &crate::DragData,
        point: Point,
        effect: crate::DropEffect,
        _from: Option<crate::widget::WidgetId>,
        cx: &mut EventCx<'_, M>,
    ) {
        if !effect.is_allowed() {
            return;
        }
        let metrics = cx.metrics;
        let target = self
            .drop_at(point, cx.font(), &metrics)
            .or_else(|| self.drop_target.map(|node| (node, self.drop_position)));
        self.drop_target = None;
        let Some((node, position)) = target else {
            return;
        };
        if let Some(handler) = &self.on_drop
            && let Some(message) = handler(data, node, position)
        {
            cx.emit(message);
        }
        cx.request_redraw();
    }

    fn files_dropped(
        &mut self,
        files: &[crate::DroppedFile],
        point: Point,
        cx: &mut EventCx<'_, M>,
    ) {
        if self.on_drop.is_none() {
            return;
        }
        let metrics = cx.metrics;
        if let Some((node, position)) = self.drop_at(point, cx.font(), &metrics) {
            self.drop_target = None;
            if let Some(handler) = &self.on_drop {
                let data = crate::DragData::text(
                    files
                        .iter()
                        .map(|file| file.name.as_str())
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
                if let Some(message) = handler(&data, node, position) {
                    cx.emit(message);
                }
                cx.request_redraw();
            }
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let font = cx.font();
        let metrics = cx.metrics;
        let (area, vbar, hbar) = self.sync(font, &metrics);
        let down = event.kind == PointerKind::Down;
        if matches!(
            event.kind,
            PointerKind::Enter | PointerKind::Move | PointerKind::Leave
        ) {
            let hovered = if event.kind != PointerKind::Leave
                && event.inside
                && area.contains(event.position)
            {
                let height = self.row_height(font, &metrics);
                let index = self.top_row() + ((event.position.y - area.y) / height) as usize;
                self.rows.get(index).map(|row| row.id)
            } else {
                None
            };
            if hovered != self.hovered {
                self.hovered = hovered;
                cx.request_redraw();
                if let Some(message) = &self.on_hover {
                    cx.emit(message(hovered));
                }
            }
        }
        if down && self.editing.is_some() {
            self.commit_edit(cx);
        }
        for (bar, vertical) in [(vbar, true), (hbar, false)] {
            let Some(bar) = bar else { continue };
            let scroll = if vertical {
                &mut self.vscroll
            } else {
                &mut self.hscroll
            };
            if scroll.is_pressed() || (down && bar.contains(event.position)) {
                if scroll.pointer(bar, event, cx) {
                    cx.request_redraw();
                }
                return;
            }
        }
        if !down || !area.contains(event.position) {
            return;
        }
        let height = self.row_height(font, &metrics);
        let index = self.top_row() + ((event.position.y - area.y) / height) as usize;
        let Some(row) = self.rows.get(index).copied() else {
            return;
        };
        let x = event.position.x - area.x + self.hscroll.pos();
        let node = &self.nodes[row.id];
        // The +/- box (and a little around it) toggles.
        let bx = self.content_x(row.level) - INDENT + 8;
        let on_box = self.show_buttons
            && node.has_children()
            && (row.level > 0 || self.show_root)
            && (x - bx).abs() <= 5;
        if on_box {
            let expand = !node.expanded;
            self.set_expanded(row.id, expand, cx);
            return;
        }
        let y = area.y + (index - self.top_row()) as i32 * height;
        let (image, label) = self.parts(&row, y, height, font);
        let left = image.map_or(label.x, |r| r.x);
        if x >= left && x < label.right() {
            if event.command() && !event.shift {
                self.toggle_selection(row.id, cx);
                return;
            }
            if event.shift && !event.command() {
                self.select_range(row.id, cx);
                return;
            }
            self.choose(Some(row.id), cx);
            if event.clicks == 1
                && let Some(message) = &self.on_click
            {
                cx.emit(message(row.id));
            }
            if event.clicks == 2 {
                if let Some(message) = &self.on_activate {
                    cx.emit(message(row.id));
                } else {
                    let expand = !self.nodes[row.id].expanded;
                    self.set_expanded(row.id, expand, cx);
                }
            }
        }
    }

    fn timer(&mut self, cx: &mut EventCx<'_, M>) {
        let (_, vbar, hbar) = self.sync(cx.font(), &cx.metrics);
        for (bar, vertical) in [(vbar, true), (hbar, false)] {
            let Some(bar) = bar else { continue };
            let scroll = if vertical {
                &mut self.vscroll
            } else {
                &mut self.hscroll
            };
            if scroll.is_pressed() && scroll.timer(bar, cx) {
                cx.request_redraw();
            }
        }
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed || self.rows.is_empty() || event.modifiers.alt {
            return false;
        }
        self.sync(cx.font(), &cx.metrics);
        if self.editing.is_some() {
            self.ensure_editing_focus(cx);
            match event.key {
                Key::Enter => {
                    self.commit_edit(cx);
                    return true;
                }
                Key::Escape => {
                    self.cancel_edit();
                    cx.request_redraw();
                    return true;
                }
                Key::Up | Key::Down | Key::PageUp | Key::PageDown | Key::Home | Key::End => {
                    self.commit_edit(cx);
                    return true;
                }
                _ => {}
            }
            if <Edit<M> as WidgetImpl<M>>::key(&mut self.editor, event, cx) {
                cx.request_redraw();
                return true;
            }
            return false;
        }
        if event.key == Key::Char('a')
            && event.modifiers.command()
            && !event.modifiers.shift
            && !event.modifiers.alt
        {
            let all: Vec<NodeId> = self.rows.iter().map(|row| row.id).collect();
            if let Some(&first) = all.first() {
                let primary = self.selected.or(Some(first));
                let changed = self.selected != primary || self.selected_all != all;
                self.selected = primary;
                self.selected_all = all;
                if self.anchor.is_none() {
                    self.anchor = primary;
                }
                if changed {
                    if let Some(message) = &self.on_change {
                        cx.emit(message(self.selected));
                    }
                    cx.request_redraw();
                }
            }
            return true;
        }
        if event.key == Key::F(2)
            && self.editable_labels
            && let Some(id) = self.selected
            && self
                .nodes
                .get(id)
                .is_some_and(|node| node.data.is_renameable())
        {
            self.begin_edit(id);
            self.ensure_editing_focus(cx);
            cx.request_redraw();
            return true;
        }
        if event.key == Key::Enter
            && let Some(message) = &self.on_activate
            && let Some(id) = self.selected
        {
            cx.emit(message(id));
            return true;
        }
        let index = self.selected.and_then(|id| self.row_of(id));
        let last = self.rows.len() - 1;
        let page = self.vscroll.page().max(1) as usize;
        let target = match event.key {
            Key::Up => index.map_or(0, |i| i.saturating_sub(1)),
            Key::Down => index.map_or(0, |i| (i + 1).min(last)),
            Key::Home => 0,
            Key::End => last,
            Key::PageUp => index.map_or(0, |i| i.saturating_sub(page - 1)),
            Key::PageDown => index.map_or(0, |i| (i + page - 1).min(last)),
            Key::Left => {
                let Some(id) = self.selected else { return true };
                if self.nodes[id].expanded && self.nodes[id].has_children() {
                    self.set_expanded(id, false, cx);
                } else if let Some(parent) = self.nodes[id].parent {
                    self.choose(Some(parent), cx);
                }
                return true;
            }
            Key::Right => {
                let Some(id) = self.selected else { return true };
                if !self.nodes[id].expanded {
                    self.set_expanded(id, true, cx);
                } else if let Some(first) = self.children(id).and_then(|c| c.first().copied()) {
                    self.choose(Some(first), cx);
                }
                return true;
            }
            _ => return false,
        };
        let id = self.rows[target].id;
        if event.modifiers.shift {
            self.select_range(id, cx);
        } else {
            self.choose(Some(id), cx);
        }
        true
    }

    fn text(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        let Some(c) = text.chars().next() else {
            return;
        };
        self.sync(cx.font(), &cx.metrics);
        if self.editing.is_some() {
            self.ensure_editing_focus(cx);
            <Edit<M> as WidgetImpl<M>>::text(&mut self.editor, text, cx);
            cx.request_redraw();
            return;
        }
        match (c, self.selected) {
            ('+', Some(id)) => return self.set_expanded(id, true, cx),
            ('-', Some(id)) => return self.set_expanded(id, false, cx),
            ('*', Some(id)) => return self.expand_all(id, cx),
            _ => {}
        }
        if c.is_control() || self.rows.is_empty() {
            return;
        }
        // Letters typed within the timeout build one prefix; a pause starts a new search
        // after the selected row, as Win32's tree views do.
        let now = Instant::now();
        let continuing = self
            .search_at
            .is_some_and(|at| now.duration_since(at) <= TYPE_AHEAD_TIMEOUT);
        if continuing {
            self.search.extend(c.to_lowercase());
        } else {
            self.search = c.to_lowercase().collect();
            self.search_start = self
                .selected
                .and_then(|id| self.row_of(id))
                .map_or(0, |i| (i + 1) % self.rows.len());
        }
        self.search_at = Some(now);
        let needle = self.search.to_lowercase();
        let len = self.rows.len();
        let found = (0..len).map(|i| (self.search_start + i) % len).find(|i| {
            self.nodes[self.rows[*i].id]
                .data
                .caption
                .to_lowercase()
                .starts_with(&needle)
        });
        if let Some(i) = found {
            let id = self.rows[i].id;
            self.choose(Some(id), cx);
        }
    }

    fn wheel(&mut self, event: crate::widget::WheelEvent, cx: &mut EventCx<'_, M>) -> bool {
        // No sideways scrolling: the parent gets the horizontal wheel.
        if event.horizontal {
            return false;
        }
        let lines = event.lines;
        self.sync(cx.font(), &cx.metrics);
        let pos = self.vscroll.pos();
        let scrolled = self.vscroll.set_pos(pos - lines);
        if scrolled {
            cx.request_redraw();
        }
        scrolled
    }

    fn preedit(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if self.editing.is_some() {
            self.ensure_editing_focus(cx);
            <Edit<M> as WidgetImpl<M>>::preedit(&mut self.editor, text, cx);
            cx.request_redraw();
        }
    }

    fn paste(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if self.editing.is_some() {
            self.ensure_editing_focus(cx);
            <Edit<M> as WidgetImpl<M>>::paste(&mut self.editor, text, cx);
            cx.request_redraw();
        }
    }

    fn focus(&mut self, focused: bool, _select: bool, cx: &mut EventCx<'_, M>) {
        self.focused = focused;
        if !focused {
            self.commit_edit(cx);
        }
        cx.request_redraw();
    }
}

impl<M: 'static> Widget<M> for TreeView<M> {}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> (TreeView<u8>, NodeId, NodeId) {
        let mut tree = TreeView::new();
        let a = tree.add_root(TreeNode::new("a").has_children(true));
        let b = tree.add_root(TreeNode::new("b"));
        (tree, a, b)
    }

    #[test]
    fn children_load_and_rows_follow() {
        let (mut tree, a, b) = tree();
        assert_eq!(tree.visible_nodes(), [a, b]);
        tree.expand(a);
        assert_eq!(tree.visible_nodes(), [a, b], "nothing supplied yet");
        let kids = tree.set_children(a, [TreeNode::new("a1"), TreeNode::new("a2")]);
        assert_eq!(tree.visible_nodes(), [a, kids[0], kids[1], b]);
        assert!(tree.rows[1].continues & 1 != 0, "a's line goes on to b");
        assert!(tree.rows[1].more && !tree.rows[2].more);
        tree.set_selected(Some(kids[1]));
        tree.collapse(a);
        assert_eq!(tree.selected(), Some(a), "the selection moves up");
        assert!(tree.set_children(a, []).is_empty());
        assert!(!tree.nodes[a].has_children(), "no children, no button");
        tree.remove(a);
        assert_eq!(tree.visible_nodes(), [b]);
        assert_eq!(tree.find("b"), None);
        assert_eq!(tree.caption(b), Some("b"));
    }

    #[cfg(bevel_repo_tests)]
    #[test]
    fn a_bold_caption_gets_a_selection_rect_for_the_bold_face() {
        const CLASSIC: &[u8] = include_bytes!("../../../../assets/fonts/wine-ms-sans-serif.bvf");
        let font = crate::Font::from_bytes(CLASSIC).expect("the Classic strike");
        let mut tree = TreeView::<u8>::new();
        let node = tree.add_root(TreeNode::new("Inbox (7)").bold(true));
        assert_eq!(tree.visible_nodes(), [node]);
        let (_, label) = tree.parts(&tree.rows[0], 0, 16, Some(&font));

        let bold = TextStyle {
            bold: true,
            ..TextStyle::default()
        };
        let bold_text = crate::text::measure(Some(&font), "Inbox (7)", bold).width;
        let regular_text =
            crate::text::measure(Some(&font), "Inbox (7)", TextStyle::default()).width;
        assert!(bold_text > regular_text, "the bold face is wider");
        assert_eq!(
            label.width,
            bold_text + 2 * LABEL_TEXT,
            "the selection covers the full bold caption"
        );
    }

    #[cfg(bevel_repo_tests)]
    #[test]
    fn details_do_not_widen_the_tree_and_are_ellipsized_with_unicode_ellipsis() {
        const CLASSIC: &[u8] = include_bytes!("../../../../assets/fonts/wine-ms-sans-serif.bvf");
        let font = crate::Font::from_bytes(CLASSIC).expect("the Classic strike");
        let mut tree = TreeView::<u8>::new();
        let plain = tree.add_root(TreeNode::new("Item"));
        let with_detail = tree
            .add_root(TreeNode::new("Item").detail("A very long detail that would widen the tree"));
        let caption_width = tree.content_width(Some(&font));
        tree.set_detail(plain, "");
        tree.set_detail(with_detail, "");
        assert_eq!(
            caption_width,
            tree.content_width(Some(&font)),
            "details never widen the horizontal scroll range"
        );
        let style = TextStyle::default();
        let cut = ellipsize_detail(Some(&font), "A very long detail", 60, style);
        assert!(
            cut.ends_with('\u{2026}'),
            "cut detail ends with an ellipsis: {cut:?}"
        );
        assert!(measure(Some(&font), &cut, style).width <= 60);
        assert_eq!(
            ellipsize_detail(Some(&font), "short", 200, style),
            "short",
            "a detail that fits is untouched"
        );
    }

    #[test]
    fn geometry_follows_the_measurements() {
        let (tree, _, _) = tree();
        assert_eq!(tree.content_x(0), 19, "lines at the root");
        assert_eq!(tree.content_x(1), 38);
        let xp = ThemeMetrics {
            tree_row_height: 18,
            ..ThemeMetrics::default()
        };
        assert_eq!(
            tree.row_height(None, &xp),
            18,
            "the XP/Vista row metric wins"
        );
        assert_eq!(tree.row_height(None, &ThemeMetrics::default()), 16);
        assert_eq!(TreeView::<u8>::new().show_root(false).content_x(0), 0);
    }
}

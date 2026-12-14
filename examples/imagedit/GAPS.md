# Gaps in Bevel Image Editor

The example is complete enough to exercise the widgets it was written for. These are the
places where it deliberately stops, or where bevel's current API shaped the demo.

## The document and file formats

- **One document, no MDI children.** The window is MDI-*ish*: one canvas with a document
  caption in the title. Multiple documents, child-window tabs and drag-to-arrange would need a
  document-tab widget or several canvases; the M6 document tabs are a separate item.
- **BMP only, 24-bit write.** `src/bmp.rs` writes uncompressed bottom-up 24-bit `BI_RGB` and
  reads 24- or 32-bit; RLE, palettes, 1/4/8-bit files, top-down 24-bit output, alpha in saved
  files and formats such as ICO, PNG or GIF are not implemented. The BMP writer drops alpha.
- **Binary files travel as strings.** `bevel::FileSystem::read`/`write` move `String`
  contents, so the example encodes BMP bytes one Latin-1 character per byte and decodes them
  again (every byte 0..=255 is a valid scalar value). A byte-oriented provider (`read_bytes` /
  `write_bytes`) would remove the round trip and the doubled size in memory.
- **The file system is the in-memory demo on the desktop too.** That keeps the browser and the
  tests identical and avoids platform file pickers; a desktop app would pass bevel's
  `StdFileSystem`. There is no recent-files list, no drag-and-drop and no unsaved-changes
  prompt.
- **Colour depth is metadata.** The New dialog's 1/4/8/24-bit radios are recorded and shown in
  the message, and 32-bit started images are transparent (the radios stop at 24), but the
  document is always 8-bit RGBA; there is no palette-indexed mode, quantization or colour
  table.

## Tools

- **The Text tool stamps one glyph.** It places an original 5×7 `A` at the click point; a real
  text tool would take a string, a caret, a font and a size, and would need a rasterizer or a
  bitmap font table. That is a larger widget/feature than the example needs.
- **The brush is square and single-size-stream.** `[`/`]` cycle 1–16 px square brushes; there
  are no round or angled brushes, no per-brush opacity, and no anti-aliasing.
- **The selection rectangle is axis-aligned.** Move works by lifting and re-stamping pixels;
  there is no lasso, magic wand, feathering, transform handles or resize of the selection
  content. Pasting always lands at the selection's corner (or 0,0), not under the pointer.
- **Rubber bands preview outline pixels**, not the final filled shape with alpha; that is
  enough to see the bounds and keeps the preview cheap.
- **Undo is snapshot-based** and holds at most 64 whole documents. It is one entry per stroke
  or command; there is no redo branch history beyond the one stack, and tool changes/zoom are
  not undoable.

## The surface

- **Zooming reallocates the canvas.** The canvas is the zoomed document size (`width × zoom`),
  so at 16× a large document means a proportionally larger Canvas draw list; there is no
  tiled rendering or viewport window into the image. The demo documents are small.
- **The pixel grid is one grey line per boundary** and only from 4×, as the requirement says;
  the preview pane has no grid and is not zoomable.
- **The palette is fixed.** The 28 colours are an original fixed palette; there is no
  right-click "edit palette", no custom-colour slots beyond bevel's Color dialog, and no
  dithering/palette cycling.
- **The actual-size preview is clipped, not scaled down.** Documents larger than the 128 px
  pane show only their top-left corner.

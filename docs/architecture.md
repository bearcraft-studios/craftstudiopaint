# Architecture

Craft Studio Paint is one Rust core with thin native shells.

```
 android/  (Kotlin / Jetpack Compose)        desktop/  (egui)
        \   UniFFI Kotlin bindings              /  direct calls
         \                                     /
          +-------- crates/core --------------+    state, commands, pen and touch handling
                 |                 |
          crates/engine       crates/gpu           the model (no GPU)  /  the renderer (wgpu)

 ios/  (Swift / UIKit): UniFFI Swift bindings to the same crates/core
```

- **`crates/core`** is the app: everything that decides what happens. Both interfaces call the same
  functions, so the two apps behave alike by construction.
- **`android/`** and **`desktop/`** draw the interface and pass on what the system gives them:
  windows and surfaces, touches and pen events, keys, files and pickers, sharing.
- **The interface's shapes** come laid out from the core (`Session::ui_frame`). Android paints them
  with Compose in a window over the canvas; the desktop with egui (`crates/core/src/paint.rs`, the
  core's feature `paint`), over the canvas in its window. **`ios/`** has no painting of its own: the
  core's render thread paints the shapes with that same painter into the canvas's Metal layer
  (`paint/over.rs`, `Session::show_interface`), so the iPad shows what the desktop does, checked
  without a Mac. What the iPad's touches, Pencil, keys and file names mean is in `ios.rs`, tested on
  every platform; its layer, memory and model in `apple.rs`.
- When an interface needs a number or a decision, it goes in `crates/core` first, with a test.

## Painting

- The engine keeps each raster layer as premultiplied RGBA8 in 64-pixel tiles, shared between
  copies and copied on the first change (`raster.rs`), so an undo step is a cheap copy of the
  document (`history.rs`, each step named: the History palette lists them and goes back to any).
  Showing or hiding a layer is no step: it stays as it is whichever step is gone to.
- **Large files.** A tile is open (its 16 KB of pixels) or packed (`raster/px.rs`): one flat colour takes no
  pixels at all, the rest about a tenth. Files are read a tile at a time into packed ones, so a page opens
  that wouldn't fit unpacked. Borrowing a tile's pixels opens it for good, `Px::read` looks at them in
  passing: use it wherever a loop goes over whole layers (`Px::look` where a tile is laid on the canvas). Once a quarter of what may be open is, tiles nobody
  works on are packed on a thread of their own and put in place between two strokes (`crates/core`'s
  `resting.rs`). `memory.rs` says what a file may take on the device and refuses a larger one in words.
- **The layers** (`document.rs`) are a tree: folders hold layers, bottom to top. A layer is a
  raster layer, a vector layer (its strokes kept as paths with their settings, its pixels drawn
  from them: `vector.rs`, with the vector eraser), a fill or gradient layer (`fills.rs`), a text
  layer (`text.rs`: lines across, lined up left, centred or right, or columns down the page; set
  in the built-in open font or any of the system's fonts, listed by `fonts.rs` from the files'
  name tables, read whole only when drawn) or a folder. Each has a blending mode (a folder
  may pass through), an opacity, flags (hidden, clipped to the layer under it, locked,
  transparency locked, reference, draft), maybe a mask, which keeps what it hides, a layer colour,
  a tone (screentone) effect, a border round its drawing and an expression colour (in colour, in
  grey or in black and white) (`fills.rs`). Text may be bold, italic (the family's faces, else
  thickened or slanted), underlined and struck through, and set in its own size, colour and face,
  the whole text or each character on its own (the typing field tells the core which characters
  are selected); a line's characters share one baseline at its biggest characters' ascent.
- **The whole canvas** (`canvas.rs`): its size changed about a reference point (the paper growing
  with it), its resolution changed (every picture resampled, every shape scaled), turned by quarter
  turns or mirrored; every layer's pictures, masks and shapes (vector lines, gradients, text,
  rulers, frames) go with it. Copies of layers (`Document::duplicate`, pasting) are named after the
  layer they came from ("Layer 1 Copy", "Layer 1 Copy 2"); `crates/core/src/editor/clipboard.rs`
  runs cut, copy, paste and these canvas changes as undo steps.
- **Frame borders** (`frames.rs`): a frame folder holds frames (outlines); what is in it shows only
  inside them (its mask) and their border line is drawn over it, centred on the outline; a line
  dragged across frames divides each with the gutter between, or a frame is cut into equal parts
  of its box (`crates/core/src/editor/frames.rs` runs the frame tools and the object tool's frame
  handles: a corner or a side dragged, a side sent out past the canvas's edge).
- **The tools** (`tools.rs`): tools, their groups and sub tools, each sub tool's settings now and
  its defaults; our default set is `defaults.rs` (generated: our own names, pictures and papers).
- **A sub tool's settings** (`subtool.rs`) follow the sub tool files' model category by category
  (brush size, ink, colour jitter, anti-aliasing, brush tip, spraying effect, stroke, texture,
  watercolour edge, starting and ending, correction, erase, the second brush), each enumeration
  keeping its stored number. Settings with dynamics carry an effector (`dynamics.rs`: pressure,
  tilt, velocity and random, each with a minimum and a curve; the inputs' factors multiply). A
  curve (`curve.rs`) is a quadratic B-spline steered by its stored points; velocity is the speed
  read through a power law (`velocity_input`).
- **A stroke** (`stroke.rs`) turns the pen's samples into dabs: stabilization (its tail tapering to
  the pen, shown while the pen is held; a mouse isn't stabilized), the gap between dabs, every
  per-dab setting from its dynamics and from starting and ending, the spray, the second brush's
  own dabs, continuous spraying, and at the end the taper, the post correction and the ending
  (which work the stroke out again whole). Random values come from a seeded generator
  (`random.rs`), so redoing a stroke lays the same dabs.
- **A dab's shape** (`tip.rs`): a circle with its hardness and anti-aliased rim, or one of our tip
  pictures (`materials.rs`, drawn procedurally), squashed by the thickness and turned.
- **Painting** (`paint.rs`): dabs build up in the stroke's own buffers (coverage, colours, the
  strongest opacity, the second brush's mask), and the layer is worked out again from its picture
  before the stroke wherever they changed, through the paper texture and the watercolour edge, by
  the blending mode (`blend.rs`): a stroke never passes its opacity. The watercolour edge is a
  band of its width inside the stroke's outline (exact distances to the outside), laid whole and
  darkened. Colour-mixing brushes (blend, running colour) paint each dab straight onto a working
  copy of the layer instead: blending's paint follows a mix of what lay under the dab (the layer
  before the stroke) and the brush's colour over a length the colour stretch sets. A layer with
  its transparency locked keeps each pixel's opacity (erasing still erases).
- **Selections** (`selection.rs`): how much of each canvas pixel is chosen, made by rectangles,
  ellipses and outlines (smoothed or hard), combined with the last (new, add, remove, overlap),
  grown, shrunk and inverted (exact distance transforms), with its border worked out as segments.
  Strokes, fills, gradients and the clear and fill commands keep inside it. The editor keeps it
  in its undo steps (`crates/core/src/editor/ops.rs`).
- **The tools that lay no strokes** (`optools.rs`): the selection, fill, gradient and text sub
  tools' settings and our defaults (set from the measured ones), and laying a gradient. The fill's
  area (`flood.rs`): the pixels within the tolerance of the one pressed, joined to it or not, gaps
  in the lines up to a width closed, grown or shrunk (square, round, or onto the lines' darkest
  pixels), its edge smoothed; it looks at the editing layer or at the layers worked out together.
  The closed areas inside a lasso or under a stroke (Enclose and fill, the Leftover pen, Shrink
  selection) are the areas between the lines that lie wholly inside the shape.
- **Colour corrections and filters**: `adjust.rs` works a correction pixel by pixel (brightness
  and contrast, hue / saturation / luminosity, posterization, reverse, level correction, a tone
  curve through control points, colour balance, binarization, the gradient map of `gradmap.rs`:
  a pixel's brightness picking a colour along a gradient; Color Match of `colormatch.rs`: each
  pixel's a, b carried onto a source picture's by the map between their spreads, its lightness
  kept, or the source's colour at the pixel's rank of lightness), `filters.rs` the ones that look at
  neighbours (blurs, sharpens, the unsharp mask, line width); both keep inside the selection. The editor shows a
  correction set in its dialog on the layer as it was and keeps it as one undo step
  (`crates/core/src/editor/adjusting.rs`).
- **Transforms** (`transform.rs`): the drawn or selected part taken off, scaled, turned and moved
  about its box, or its four corners placed one by one (a projective map), resampled four ways and
  laid back over what stayed; the editor runs the box, its handles and the modes (free transform,
  distort, skew, perspective; `crates/core/src/editor/transforming.rs`).
- **Rulers** (`rulers.rs`): a layer's straight, curve (a smooth curve through its points, straight
  pieces, or quadratic or cubic Bézier pieces), figure (an ellipse, a rectangle or a polygon),
  perspective and symmetry rulers; strokes started near a straight, curve or figure ruler follow
  it, every stroke on a perspective ruler's layer runs toward the vanishing point (or across or
  down) its first heading is nearest, and a symmetry ruler lays each dab again in each of its
  copies (`crates/core/src/editor/rulers.rs`, which also runs a perspective ruler's handles and
  processes). The figure tool makes the same shapes and lays each as one stroke with its own brush
  (`crates/core/src/editor/figures.rs`).
- **Vector lines' control points** (`vector.rs`): a line's points are places along its kept path
  (its ends, its turns, one every few pixels and any added by hand), each smooth or a corner; a
  smooth point moved bends the path through it along cubic pieces, a corner's runs straight to it,
  one taken away straightens the line between its neighbours, a line is widened or faded at a point
  (the path's own size and dab density shares) or cut in two there
  (`crates/core/src/editor/object.rs`, `correct.rs`).
- **Correction layers**: a layer holding a colour correction, worked on what is under it in its
  folder as the layers are composited, by its opacity and mask; its settings changed again in its
  dialog.
- **Foil layers** (`foil.rs`): a fill layer whose mask is where metal foil would be stamped, flat colour on
  the canvas and in exports. Its window (`crates/core/src/ui/foil.rs`) shows the picture as a card tilting
  in a room of soft lights, the foil's edges raised or pressed in: worked out by the processor at the
  window's size, no more often than the machine keeps up with, and still where the system asks for less
  motion. Only the topmost layer works as one (`crates/core/src/editor/foil.rs`).
- **Merging and the paper**: layers merged, transferred into the one below or flattened as they
  show (`document.rs`); merging the paper in takes it away (a document may have none, as an opened
  picture). A mask moves with its layer unless unlinked.
- **Compositing** (`compose.rs`): the paper and the layers are worked out into one picture tile by
  tile (folders on their own or through, clipping groups, masks, fills and gradients, tones,
  borders (read across the tiles round each tile), expression and layer colours, every layer mode
  in `blend.rs`), again only where a layer's tiles or the layers' properties changed.
- The renderer sends only the tiles whose version changed to the GPU, into a canvas texture with
  smaller copies for zooming out, and draws it through the view (`crates/gpu`). Painting and
  compositing stay on the CPU (testable bit for bit).
- **Graphics backends** (`crates/core/src/gpu_start.rs`): Vulkan first, then Direct3D 12 (Windows),
  then OpenGL (Windows, Linux and Android). One that crashed the start before gives way to the next,
  and on a PC so does one that offers only a software GPU: that is drawn on when nothing else draws,
  and each start after it looks again. The log says which was taken and why.
- On Android the core draws into the `SurfaceView`'s window on a render thread of its own
  (`crates/core/src/render.rs`, `window.rs`), which also keeps a continuously spraying stroke
  going while the pen is held still; on the desktop the egui app draws the canvas with its own
  device, then the interface over it.
- **Pens on the desktop** (`desktop/src/pen.rs`, `pen/`): winit gives a pen's place, and on Windows its
  pressure; the rest (on Wayland all of it) is read beside winit, from Windows Ink, WinTab, X11's
  XInput 2, Wayland's tablet protocol or a Mac's tablet events, and goes to the core with the event it
  belongs to. The log names the pens and tablets found, how each is read and what the first strokes had.
- **The interface** (`crates/core/src/ui/`) is laid out and run by the core, for both apps:
  - `layout.rs`: the window's rows and the docks (columns of booths of tabbed palettes; columns
    collapse to a header or an icon strip, widen and their booths resize); the desktop's and the
    tablet's default workspaces.
  - `layouts.rs`: which layout shows: the one chosen in Preferences, or (Automatic) the one the
    device's class calls for, found at the first start from what the app says of the device
    (`Session::set_device`: the screen's size in pixels and dots an inch, ChromeOS, the model).
    Each layout's palettes are kept as they were left while another shows.
  - `build.rs`, `palettes.rs`, `dialog.rs`: a frame as a list of plain shapes (rectangles,
    lines, discs, text, icons, pictures, clips) with the rectangles that take the pointer; menus,
    the command bar, every palette, the dialogs; `adjust.rs` the colour correction and filter
    dialogs (their settings, drawn as measured, moved by their title bars).
  - `mod.rs`: the interface's state and what presses, drags, the wheel, keys and typed text do; a
    press on the interface is the interface's, the rest goes to the canvas (`touch.rs`).
  - `icons.rs` + `icon_data.rs`: the icons as shapes on a 24-unit grid (drawn by
    `tools/icons/draw_icons.py`, `docs/icons/STYLE_GUIDE.md`), made into alpha masks at any size.
  - `images.rs`: the pictures the core makes (the colour wheel, the navigator's preview, layer
    thumbnails, sub tools' stroke previews), each named by an id and a version.
  - `theme.rs`: the dark and light colours.
  The apps paint the shapes in order (egui's painter; Compose's `DrawScope`), show a text field
  where the core asks for one (their own, for the system's keyboard), and run the system's file
  dialogs when it asks (`UiRequest`).
- **Files** (`crates/core/src/files.rs`): the app's own project file, `.craft` (every layer and
  setting, pictures as compressed tiles; files of the earlier `.craftpaint` extension still open,
  and saving one asks where, as `.craft`), PNG, JPEG, BMP, TIFF, Targa and layered PSD exports;
  `imports.rs` opens PNG, JPEG and PSD files as documents (a picture's layers, names, modes,
  opacity and folders, no paper). `clip/` reads and writes `.clip` documents, a document format of
  their own beside `.craft` (Open, Save, Save as, Save Duplicate): a chunked container of
  compressed 256-pixel blocks and a SQLite database of the canvas and layer tree (`clip/sqlite.rs`
  and `clip/sqlitewrite.rs`, our own reader and writer). Folders, raster layers, masks and the
  paper are kept; vector and text layers go in as their pictures, and a file holding kinds this
  reader doesn't take whole is saved elsewhere rather than over itself.
- **Several documents** (`crates/core/src/ui/mod.rs`): each open document has its own `Editor`
  (pictures, view, history, selection); the interface keeps them in the tab bar's order and moves
  the tools, colours, clipboard and the rulers' and frames' settings to the one shown
  (`Editor::take_shared_from`). The core keeps each document's file place and format and hands
  them back with each save request; File › Recent lists the last ten files. Pictures copied in
  other apps come in through the apps (`UiRequest::PasteClipboard`) as a new layer
  (`Editor::paste_picture`) or a new document.
- **Works of many pages** (`crates/core/src/story.rs`, `crates/core/src/ui/story.rs`): a work is a
  folder of page files (`.clip`, a two-page spread one file twice as wide) and a management file
  (`.cmc`, a SQLite database of the work's settings and its pages' list). The core keeps every
  page's file in memory as last saved and opens a page into a tab of its own when asked (its
  `Editor` made from the file); saving a page writes its file and the management file back. The
  pages pair into spreads by the binding and the first page's side. The page manager is the work's
  own tab, or a strip beside an open page. The apps only write, read and remove the files the core
  names in the folder the user picked (`UiRequest::WriteInFolder`, `ReadInFolder`,
  `RemoveInFolder`); Batch export and the PDF export go over the pages the same way.
- **Settings** (`crates/core/src/settings.rs`): what is kept between launches (the preferences, the
  palettes' layout, the colours, the New dialog's values, the tool in hand and every changed sub
  tool's rows) as JSON in a folder the app names, written whole whenever it changes, read leniently.
- `panels.rs` and `layers.rs` decide the tool settings' rows (label, control, range) and the layer
  panel's rows and buttons, which the palettes draw; `detail.rs` lays out every setting of a
  drawing sub tool by category for the advanced tool settings, with which rows the tool settings
  show.

# Icon style guide

The rules for the interface's icons. Each is our own drawing or an icon from an openly licensed
set, redrawn in our line.

## Where an icon comes from

- **Never from another app's icon.** Don't trace, redraw or adapt another app's glyph, and don't
  feed one to a tool.
- **What we match is the slot and its picture's idea.** Each icon's place, its size in the
  interface, its colour and its states are measured facts; they live in the core's layout
  (`crates/core/src/ui/`). What the slot's picture shows (a hand, a lasso, a set square) is taken
  as an idea, and the icon is whichever of these looks closest to it at its shown size: an icon of
  that idea from an openly licensed set, one adapted from such a set, or our own drawing of it.
- **Open sets, permissive licences only** (ISC, MIT, Apache-2.0; never GPL, non-commercial or
  personal-use licences). Used so far: Lucide (ISC) and Tabler (MIT). Only the SVGs
  used are kept, in `assets/icons/third_party/<set>/` beside the set's licence; `draw_icons.py`
  reads them (`vendored()`) and redraws every stroke in this guide's line weights, so the whole
  set reads as one family; the tables below name each one's source.
- **Every drawing is recorded.** It is made by `tools/icons/draw_icons.py`, which writes its SVG
  master to `assets/icons/craftstudiopaint/` and its shapes to `crates/core/src/ui/icon_data.rs`
  (both apps draw that table through the core), and it is listed in `ATTRIBUTION.md`, as original
  work or with its set.
- **Undo and Redo** use the user's own arrow (a line back, a half circle up, a line on to an
  arrowhead) in the command bar's line; Redo is it mirrored.

## Grid and shapes

- A 24-unit square; the drawing stays inside the live area 2 to 22, its ink about 16 to 18 units
  across. The core scales the square to the icon's slot.
- One colour (the interface tints it: light grey on the dark theme, dark grey on the light one,
  dimmer when the control can't be used). No shadows or text, and no gradients but a **ramp**: a
  shape whose ink fades along a line (the Gradient tool's square), or one laid at a share of its
  ink to show a part dimmed (the layer under a clipped one, a mask's area shown); its master's SVG
  fills it with a linear gradient of the icon's colour. A picture that needs more colours (the
  expression colours) is drawn as layers, each its own one-colour drawing, laid over one another by
  the core in their measured colours.
- Built from plain geometry: lines with round ends, discs, rings, arcs, polygons with rounded
  corners. **Line icons**: outlines and strokes 1.6 units thick, with small solid parts where a
  part is the point of the idea (a bristle tuft, a nib, a lead). **The tool palette's and the
  command bar's icons** are thinner, as measured there: outlines 1 unit thick (1.5 px at 150 %), each
  drawing about 17.8 units square (27 px), solid where the measured picture is (the eraser's block,
  the hand, the set square, the letter's heavy strokes), and where a part is shown dimmed (a box's
  hidden edges, the colour in the dropper, a checker's clear squares) a ramp at a share of the ink; so are
  the layer palette's flag and action buttons, the rows' eye and the colour settings dialog's ways of
  picking (measured: 1.5 px lines there too).
- Details are knockouts 1.2 units wide (a cut takes away from everything drawn before it).
- Long tools (pen, pencil, brush, dropper) lie on the diagonal from lower left to upper right,
  working end down.

## The tool palette

| Tool | Idea |
|---|---|
| Pen | a nib's outline, straight sides out from its solid point to its shoulders and in a little to the holder, a slit up its middle ending in a longer slot, a solid holder |
| Pencil | a pencil sharpened along its whole length: two straight sides from a solid lead to a solid end, the end's foot cut in two round lobes either side of a rounded tooth, like a heart's top |
| Brush | a round brush: a solid point of paint, its top edge in two teeth, the bristles' outline an oval leaning a little off the handle's line, a solid end of the handle |
| Eraser | an eraser block on the slant, solid but for its working end's outline, its lowest corner on a line |
| Airbrush | a spray bottle: a solid domed top over a body's outline, a solid nozzle, the mist a staggered grid of dots |
| Decoration | two solid four-point sparkles with long thin points, a big one at the upper left, a small one at the lower right |
| Blend | two drops run together, the dip between their points high: one outline round both, colour fading inside from the left one into the right (a ramp) |
| Liquify | a rounded frame round a grid: a line down its left third and two across straight, the line down its middle bowed out to the right |
| Selection area | a lasso: a loop leaning back, its lower right three short dashes, a small loop of rope at its lower left and the rope's end along the bottom; its Rectangle sub tool a dashed rectangle |
| Auto select | a solid star of thin rays, a wand from its middle to the lower left in place of one ray |
| Fill | a bucket tipped over, a box a little longer than wide stood on its corner: its upper half an outline with a round top corner, solid paint lying level across its lower half and running out over its left corner and down |
| Gradient | a rounded square smaller than the other tools' pictures, its inside a smooth fade (a ramp) from nearly solid at its lower left to clear past its middle |
| Operation | a box seen from above a corner, its hidden edges dimmed, a solid pointer over its lower right with a gap round it |
| Figure | a straight line |
| Text | a capital A in heavy strokes, its top flat |
| Comic (balloon) | an oval speech balloon, its tail an outline at its lower left: out to a point and back in along a curve |
| Ruler | a set square: a solid right-angled triangle, its right angle at the upper left, a triangle cut out of its middle |
| Correct line | a control point: a solid square, its two lines running off from its middle along the top and down the left, a pointer's solid head at its lower right aimed at it, its two back points drawn out long |
| Move | a solid open hand, its fingers a little apart, its thumb out to the upper left |
| Eyedropper | a dropper: a glass tube's outline tapering to a fine tip with a little colour dimmed in it, its top level, a solid collar wider than the tube, a solid round bulb |
| Downloads (the palette's first slot) | a ring round a solid arrow pointing down |

## The command bar

Every command's picture is drawn on a 24-unit square whose unit is the interface's (1.5 px at 150 %), where it
was measured on that square, then scaled to the grid (`pic()` in the script). What they share:

- **Lines a unit thick**, square at their ends, round at their joints; frames 15 units across, to the middle of
  their line, their corners rounded by 1.5.
- **A lighter part** (a page's inside, a layer under another, a colour) is a ramp at its measured share of the ink.
- **The badge** for new things: a disc at the lower right at 0.77 of the ink with a plus cut out of it. A layer
  that keeps its settings (a gradient, a fill, a foil layer, a frame folder) has a small box seen from a corner there instead.
- **A command without a picture of its own shows its menu's**, with a small solid triangle at its lower right.

| Menu's own picture | Idea | Commands that show it |
|---|---|---|
| File | a folder with a page in it | Revert |
| Edit | a pencil over a line | Convert to drawing color, Outline selection, the layer's and the canvas's flips and turns, Canvas properties |
| Layer | three sheets over one another | Ungroup, the merges, Flatten, Show layer, Layer name, palette colour in folder and on canvas, the layer order |
| Select | a dashed frame | Reselect, Blur border, the selections from a layer, the vector selections |
| View | rulers along a grid | Text launcher |
| Filter | a wand and four stars | every filter but Mosaic |
| Settings | a thin ring with twelve teeth and three spokes | Preferences, Modifier keys, Shortcuts, Pen pressure |

| Control | Idea |
|---|---|
| Menu | three bars |
| Hide all palettes | a rounded square with a two-way arrow across it from corner to corner |
| Touch gestures | a finger drawing on a screen: a rounded screen's outline at the lower left, a solid hand come in from the upper right over its corner, its finger pointing down to the screen's middle and the next knuckle beside it with a gap round it, a curl drawn from the fingertip round to the left and up |
| New / Open / Close | a page, its lower left corner folded up, with the badge / an open folder, an arrow bending out of it / a chevron to the left |
| Save / Save as | a tray seen from its front, an arrow down into it / the tray with a page before it, an arrow across onto the page |
| Undo / Redo | the user's arrow / it mirrored |
| Clear / Delete outside | twelve short rays round an empty middle / a light dashed square, rays round its lower right |
| Fill | the Fill tool's bucket |
| Flip horizontal | a triangle's outline and the same solid, their points at a thin solid line between them |
| Open the companion app | a rounded window with an arrow leaving its corner |
| Connect to a phone | a handset with a grid of keys over a solid foot |
| More (the buttons that didn't fit) | a chevron down |
| Support | a round speech balloon open at its upper right, a lighter arrow leaving there, a heavy question mark in it |
| Command bar settings | a window with a solid title bar, a wrench's outline over its lower right corner |
| The mode switch (the round button) / Simple mode | a card, half of it solid, between two arrows turning round it |
| Cut / Copy / Paste | solid scissors / a page's outline behind a solid page with three lines / a clipboard behind such a page |
| Select all / Deselect / Invert | a dashed frame round a solid square and disc / it struck through / its lower half solid, the other half's edges dashed |
| Expand / Shrink / Crop | a dashed square, arrows out of two corners / into two corners / a dashed square between a page's thin edge lines |
| Select color gamut / Quick mask / Selection layer both ways | a dashed frame round a lighter square / a hatched square with a round hole, two arrows either way / a dashed frame turning into a folder, a folder turning into a dashed frame |
| Scale, Rotate / Free transform, Distort, Skew, Perspective / Mesh / Puppet warp | a frame with eight handles and one on a stalk / an uneven four-sided frame with handles / a net with nine handles / a pin in a wire net |
| Transform OK / Cancel | a ring round a tick / a cross |
| Change image resolution / canvas size | a page's thin edge lines round a tall frame, two corners solid / round a wide frame, two triangles point at each other |
| Convert brightness to opacity | a disc, half lighter, half a checker |
| The corrections (and their new layers) | in a round-cornered frame: a sun half solid / three bars of shades, a mark on each / nine squares of shades / a disc over a diagonal, each half the other's / a histogram / a curve and its handles / three lines, a mark on each / steps / a fade over two marks / a lens over two pictures |
| Mosaic | a frame of shaded tiles, a small wand over its corner |
| Export (each format) | two pages one behind the other, the front one's right side open where the kind's letters run out over it (ours: a brush's stroke, `.clip`: three dots) |
| New layers: gradient, fill, foil, tone, frame folder, text | a fade in a frame / a disc / the disc, a wide and a narrow gleam lying across it on the slant / dots, staggered / a page cut into panels, with the box or the badge / a T with the badge |
| Group / Delete empty, hidden layers / Duplicate | a folder with the badge / a bin / two boxes, a plus in the front one |
| Rasterize / Convert layer / Hide draft layers | a disc cut slantwise, its lower half in steps / a sheet with two arrows turning round each other / the Draft layer's nib and scribble, an eye struck through |
| Mask outside, Mask selection, Link / Enable mask / Show mask area / Edit mask | a solid square with a round hole / it with a tick in a disc / with an eye / with a pencil |
| Layer above / Layer below | the three sheets, the top one solid / the lowest one solid |
| Perspective ruler / Divide frame border equally | a set square over crossing lines with the badge / the frame folder's picture |
| 200 % / Fit / Reset display / Print size | a lens over a solid square / a frame with a two-headed arrow / four arrows from a dot and a dial turned back / a printer between four corners |
| Rotate 90 / 180 / 270 | a clock's hand, an arrow a quarter, half and three quarters round, the rest of the ring dots |
| Grid, Grid settings / Ruler bar / Selection border / Launchers | three lines each way / two solid rulers, their marks cut in / a dashed frame in a frame / a dashed frame over a bar of buttons, a cog at its lower right |
| Snap: guides / rulers / special rulers / grid / canvas edge | a guide's lines with an eye / a pencil drawing along a set square / along a half circle / along a grid / two edges with a magnet |
| About | a ring round a heavy i |
| Not measured, drawn to the same rules | Export as PDF, Batch export, Quit, Share log, Text layer, Edit mask, Lines and tones, the layouts (a monitor, a tablet), Reset layout, Command bar, Hide title bar, Always show tab, Tool sliders, Scroll bar; Advanced tool settings (Lucide: `wrench`, mirrored); Pick screen color (a screen, Tabler: `droplet-plus`'s drop in it); Record timelapse (a clock, a recorder's round dot at its lower right), Export timelapse (the same clock, an arrow out of it) |

## Expression colours (the New dialog, in layers)

| Picture | Idea |
|---|---|
| Color | three discs in a triangle, red, green and blue, chained: each cut a knockout round the next |
| Gray | a thin light ring round a disc split down its middle by a knockout, its left half dark, its right light |
| Monochrome | a thin light square frame round a solid half, cut on the diagonal from lower left to upper right |

## The right icon strip

| Control | Idea |
|---|---|
| Sub View | a picture in a double frame: lighter hills |
| A pattern material palette | a folder, its tab solid, nine dots of shades in it |
| A body material palette | the folder with a solid figure and an outlined one |
| A head material palette | the folder with a head from the side |
| A pose material palette | the folder with a figure, its arms out |
| Timeline | a frame of upright lines, the current frame's dark, two keys as diamonds |

## Palettes

The palettes' tabs draw the palettes' pictures whole, at a little over three quarters of their size elsewhere
(measured: 21 to 23 px on the front tab at 150 %).

| Control | Idea |
|---|---|
| Tool Group tab | the Tool palette's pencil, a branching line with three dots at its lower right |
| Tool Settings tab | two sliders, their knobs solid discs |
| Tool Sliders tab | two sliders standing side by side, one narrowing downward with its knob low, the other fading downward with its knob high |
| Brush Size tab | two rings run together, a small and a big one, an arrow both ways across them |
| Color Wheel tab | a ring round a square, the square fading from its lower left |
| Color Slider tab | three colour bars, each a line over a colour fading in to the right with a small solid mark under its left |
| Color Set tab | nine swatches in a solid square, in shades, the middle one marked |
| Color History tab | a strip of film upright, its holes cut out, its three frames in shades |
| Navigator tab | a frame over another, its inside lighter |
| Layer tab | three sheets over one another |
| Layer Properties tab | the three sheets, a ring, a dot, a tone and a square at their lower right |
| History tab | a line turning back and forth from an arrow at the upper left to one at the lower right |
| Palette menu, collapse / expand, grip | three bars; double chevrons; three thin upright lines |
| Zoom out / in / 100 % | a ring in the navigator's line (1.25 units) with a thin minus / a thin plus / a solid square |
| Fit | a rounded frame with a two-headed arrow from its upper left to its lower right, the heads solid right angles |
| Rotate left / right | a ring open at its lower left / right, turning anticlockwise / clockwise to a solid head at its side pointing down |
| Reset rotation | a dial back at its start: a ring, its upper left quarter only three dots, a needle up from a solid hub |
| Flip vertical | a solid triangle pointing down over a line, its outline pointing up under it |
| New raster layer / vector layer / folder | a sheet, its lower left corner folded / it with a box seen from a corner / a solid folder, each with the badge |
| Clip to layer below | the layer under dimmed (a ramp at half its ink) at the lower left, the clipped layer's square at the upper right solid where it lies over it, a gap between, the rest of its edge dashed |
| Reference layer | a lighthouse: a solid tower, a lamp room's posts between a roof and a gallery, two beams out from each side |
| Draft layer | a nib pointing down, its top solid down to a heart's top (a big round lobe, a small one, a tooth between), its point solid, a scribble from its point |
| Lock | a solid padlock |
| Lock mark (the tablet's layer rows) | the padlock taller, its shackle standing high, a keyhole with its slot |
| A field's list arrow (the tablet's colour set field) | a thin V, its arms at 45 degrees with round ends, meeting in a sharp point |
| Lock transparency | a checker's dimmed squares (ramps), a solid padlock over its lower left with a gap round it |
| Mask | a solid square, its corners barely round, with a round hole |
| Layer colour | a lighter square with an outline before another's outline |
| Delete | a bin with its lid, three lines down it |
| Visible | an eye: its upper lid, bent in at both ends, over a solid pupil |
| Editing target | a solid pencil, its point a little apart, over a line |
| Folder / Paper | a solid folder under its tab / a page, its lower left corner folded |
| Duplicate | two sheets, a plus in the front one |
| Transfer to lower layer | two boxes corner over corner, an arrow bending out of the upper one into the lower |
| Merge with layer below | two round-cornered squares, the back one up to the right, their meeting corners open, an arrow down into the front one |
| Apply mask to layer | a solid mask over a box, an arrow out of it to the left |
| Fit to navigator | two round-cornered squares overlapping at their corners as one outline, a two-headed arrow across both, its heads solid right angles |
| Set ruler range | the Ruler tool's ruler |
| Tone (effect) | thirteen dots, staggered |
| Border (effect) | a ring |
| Check / Close / Swap | a tick / a cross / two arcs chasing each other |
| Selection mode: new / add / remove / overlap | a solid square / one behind a solid square with a plus / behind an outlined one with a minus / two outlines, their overlap solid |
| Anti-aliasing: none / weak / middle / strong | a stepped cross / a disc / a disc with a thin ring / a smaller disc with two rings |
| Lasso: one stroke / several | a loop, its last side dots / a loop going on by dots from point to point |
| Aspect: ratio / length | a lighter disc marked at two sides, a percent sign / the same with px |
| Refer: all / reference / selected / folder | three sheets / the lighthouse / a ticked sheet / a folder |
| Scaling: rectangle / round / darkest | an arrow from a solid square to a square corner / a round one / a cut one over a lighter area |
| Gradient shape: line / circle / ellipse | a square cut across by a line from a cross to a dot / a ring, the line from its middle out / an ellipse the same |
| Edge: no repeat / repeat / reverse / not drawn | four bars, two light and two dark / light and dark in turn / light, two dark, light / two bars between checkers |
| Style: bold / italic / underline / strike | our own letter strokes |
| Alignment: left / centre / right | five lines ragged right / centred / ragged left |
| Direction: across / down | an A with lines and an arrow across / down |
| Corners: square / round | Scaling's square and round pictures |
| Text colour: main / sub / own | a solid square before an outlined one / behind it / a solid square |
| Unlocked | the padlock with its shackle open |
| Ways of picking a colour: square / wheel / disc / tiles / strip | a lighter square with a small ring in it / a ring round such a square, a small ring on it / a lighter disc with a small ring / nine tiles in shades / a strip of film |
| Cut and paste / Copy and paste | scissors / two pages, before an open clipboard |
| Launcher settings | a dashed frame over a bar of buttons, a cog at its lower right |
| Wrench (a list's settings beside its field) | an open-ended wrench's outline, its head at the upper left |
| Add a colour (the colour set's foot) | a drop's outline with the badge |
| Replace a colour (the colour set's foot) | an arrow in from the upper left, turning down into a box open at its top |
| Add from downloads (the tool group's foot, the colour set's field) | an arrow with an open head down into a round-cornered box through a gap in its top, in a 1.27-unit line (measured on the desktop: the box about 16.3 units wide and 15 tall) |

## The phone layout

| Control | Idea |
|---|---|
| Quick Access (the palette bar, the menus' quick access marks) | a ring round a pointer's arrow aimed at its upper left |
| Work only (the canvas window's corner) | a line from the lower left to the upper right, an open arrowhead at each end |
| Tool switch (the edit bar) | two arrows round a circle, down at the upper right and up at the lower left, the tool and the eraser in the other corners |
| Save (the phone layout's command bar) | a picture's frame with hills in it, an arrow coming down into it through its top |
| The layer list in two panes (the phone layout's layer palette) | a round-cornered box cut across its middle, two short lines at the left of each half |
| App Settings (the phone layout's main menu) | the app logo's bear alone, without its frame |
| Create new from photo library | a page with a photo's hills and sun on it, a plus at its lower right |
| Import › Image | a picture, an arrow coming into it from the left |
| Import › Pattern from Image | a picture of tiles, every other one inked, the same arrow |
| Import › From photo library | a print with a broad foot over another one, the same arrow |
| Import › Camera | a camera from its front: its body, the hump over the lens, the lens, a small light |
| Quick Share | one round joined to two others |
| Pin (a popped up palette's strip) | a push pin on the slant: a solid head, a collar's outline, a needle down to the lower left |

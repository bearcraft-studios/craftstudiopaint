# Icon style guide

The rules for the interface's icons. Every one is our own drawing.

## Where an icon comes from

- **Draw from the idea, never from another app's icon.** Start from what the control does ("a
  padlock", "two stacked sheets") and build it from this guide's shapes. Don't trace, redraw or
  adapt another app's glyph, and don't feed one to a tool.
- **What we match is the slot, not the drawing.** Each icon's place, its size in the interface, its
  colour and its states are measured facts; they live in the core's layout
  (`crates/core/src/ui/`). An icon fills its slot; nothing else about another app's glyph is used.
- **A distinctive mark gets our own idea.** Where a control's usual picture is one app's own
  invention rather than a common metaphor, pick a different, plain idea.
- **Every drawing is recorded.** It is made by `tools/icons/draw_icons.py`, which writes its SVG
  master to `assets/icons/craftstudiopaint/` and its shapes to `crates/core/src/ui/icon_data.rs`
  (both apps draw that table through the core), and it is listed in `ATTRIBUTION.md` as original
  work.
- **Undo and Redo** use the user's own arrow (a line back, a half circle up, a line on to an
  arrowhead); Redo is it mirrored.

## Grid and shapes

- A 24-unit square; the drawing stays inside the live area 2 to 22, its ink about 16 to 18 units
  across. The core scales the square to the icon's slot.
- One colour (the interface tints it: light grey on the dark theme, dark grey on the light one,
  dimmer when the control can't be used). No gradients, shadows or text.
- Built from plain geometry: lines with round ends, discs, rings, arcs, polygons with rounded
  corners. **Line icons**: outlines and strokes 1.6 units thick, with small solid parts where a
  part is the point of the idea (a bristle tuft, a nib, a lead).
- Details are knockouts 1.2 units wide (a cut takes away from everything drawn before it).
- Long tools (pen, pencil, brush, dropper) lie on the diagonal from lower left to upper right,
  working end down.

## The tool palette

| Tool | Idea |
|---|---|
| Pen | a fountain nib with its slit and breather hole, on a short barrel |
| Pencil | a pencil's outline, its sharpened cone solid, the lead cut out, a band near its end |
| Brush | a round brush: a solid bristle tuft, a ferrule, a handle |
| Eraser | an eraser block on the slant, its worn end solid, on a line |
| Airbrush | a spray can with its cap and nozzle and a few dots of mist |
| Decoration | a four-point sparkle and a small one |
| Blend | two drops, one solid, the other its outline overlapping it |
| Liquify | a spiral |
| Selection area | a dashed rectangle |
| Auto select | a wand with a sparkle at its tip |
| Fill | a tipped bucket and a drop |
| Gradient | a frame of upright bars, each narrower than the last |
| Operation | a pointer over a box's corner |
| Figure | a straight line between two handles |
| Text | a capital T with small serifs |
| Comic (balloon) | a speech balloon with its tail |
| Ruler | a ruler on the slant, its marks long and short |
| Correct line | a curve with a square handle on it |
| Move | four arrows out from a cross |
| Eyedropper | a dropper: tube, collar, bulb |

## The command bar

| Control | Idea |
|---|---|
| Menu | three bars |
| Touch gestures | a fingertip's dot with two ripples over it |
| New | a page with a folded corner and a plus |
| Open | an open folder |
| Save | a tray with an arrow down into it |
| Undo / Redo | the user's arrow / it mirrored |
| Clear | a page with a cross on it |
| Fill | the Fill tool's bucket |
| Flip horizontal | a solid triangle and its outline mirrored across a dashed line |

## Palettes

| Control | Idea |
|---|---|
| Tool Group tab | a list: three dots with lines |
| Tool Settings tab | two sliders, their knobs rings |
| Brush Size tab | three dots growing |
| Color Wheel tab | a ring round a dot |
| Color Slider tab | three sliders with square knobs |
| Color Set tab | nine swatches in a grid |
| Color History tab | a clock face |
| Navigator tab | a frame with a smaller solid frame inside |
| Layer tab | three stacked sheets, the top one solid |
| Layer Properties tab | two stacked sheets over three dots |
| History tab | a clock with an arrow turning back round it |
| Palette menu, collapse / expand, grip | three bars; double chevrons; three thin upright lines |
| Zoom out / in / 100 % | a ring with a minus / a plus / a solid dot |
| Fit | four corner marks round a small square |
| Rotate left / right | an arc with an arrowhead / it mirrored |
| Reset rotation | a dial: a ring with a needle up |
| Flip vertical | Flip horizontal turned a quarter |
| New raster layer / vector layer / folder | a page / a curve between two nodes / a folder, each with a plus |
| Clip to layer below | a page with a hooked arrow down from it |
| Reference layer | a target: two rings and a dot |
| Draft layer | a frame hatched across its corner |
| Lock | a padlock, its keyhole cut out |
| Lock transparency | a frame with a checker |
| Mask | a frame with a solid disc |
| Layer colour | a solid square behind an outlined one |
| Delete | a bin with its lid and two slots |
| Visible | an eye: two arcs and a pupil |
| Editing target | the pencil, smaller |
| Folder / Paper | a folder / a page |
| Duplicate | two sheets, a plus in the front one |
| Transfer to lower layer | a page with an arrow down out of it to a line |
| Merge with layer below | an outlined sheet over a solid one, an arrow turning down between them |
| Apply mask to layer | a frame with a disc, an arrow out of it, a line under |
| Fit to navigator | a frame with a smaller frame inside it |
| Set ruler range | the Ruler tool's ruler |
| Tone (effect) | a grid of dots growing across it |
| Border (effect) | a disc inside a ring |
| Check / Close / Swap | a tick / a cross / two arcs chasing each other |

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

| Control | Idea |
|---|---|
| Menu | three bars |
| Hide all palettes | a rounded square with a two-way arrow across it from corner to corner |
| Touch gestures | a finger drawing on a screen: a rounded screen's outline at the lower left, a solid hand come in from the upper right over its corner, its finger pointing down to the screen's middle and the next knuckle beside it with a gap round it, a curl drawn from the fingertip round to the left and up |
| New | a page with a folded corner and a plus |
| Open | an open folder |
| Save | a tray with an arrow down into it |
| Undo / Redo | the user's arrow / it mirrored |
| Clear | a burst of dashes flying out from the middle |
| Fill | the Fill tool's bucket |
| Flip horizontal | a triangle's outline and the same solid, their points at a thin solid line between them |
| Open the companion app | a rounded window with an arrow leaving its corner |
| Scale/Rotate | a square frame with handles at its corners and sides |
| Connect to a phone | a handset's outline, a speaker line and a grid of keys |
| More (the buttons that didn't fit) | a wide, shallow chevron down |
| Support | a round speech balloon's outline with a question mark in it |
| Command bar settings | a window with a wrench over its lower right corner |
| The mode switch (the round button) | a card, its lower right half solid, between two arrows turning round it |
| Cut / Copy / Paste (put on the bar in Command Bar Settings) | scissors / two pages, the front one's corner folded / a clipboard with two lines on it |
| Select all / Reselect | a dashed square, its inside solid / a small dashed square with an arrow turning round at its lower right |
| Merge visible layers / Flatten image | an open eye over an arrow down into one solid layer / two stacked page outlines, an arrow down clear of them, one solid page |
| Save as / Close / Revert | Save's tray and arrow with a pen writing at the top right / a page with a cross over its lower right corner / a page with an arrow turning back inside it |
| Change canvas size / Change image resolution | a square outline with a two-headed arrow corner to corner / a square of pixels, every other one solid |
| Grid / Ruler bar / Quick mask | a square cut in thirds each way / two rulers along the top and the left, their marks reaching in / a solid sheet with a round hole |
| Select color gamut / Preferences | a dashed ring round a solid drop / a gear: a thin ring, eight square solid teeth, a small ring in its middle |
| Tone curve / Brightness and contrast / Hue and saturation | a frame with an S-shaped curve rising across it / a disc, its left half solid / three rings overlapping |
| Gaussian blur / Level correction | a solid dot in rings of smaller dots / a histogram's bars over a line with three small triangles under it |
| Free transform / Flip layer horizontal / Flip layer vertical | a frame pulled out of square, a dot on each corner / a layer (a flat diamond) over a two-headed arrow across / a layer beside a two-headed arrow up and down |
| Rotate 90 / 180 / 270 | a right angle with its corner marked and an arrow a quarter round / a line with an arrow half round over it / a right angle with an arrow three quarters round its corner |
| Snap to rulers / special rulers / grid | a magnet (a bow, its poles solid) over a ruler / over two curved guides / over a strip of grid |
| Layer above / Layer below | two layers, the upper solid, an arrow up beside them / the lower solid, an arrow down |
| Rasterize / Convert layer / Paste to shown position | a curve between two square points beside a stair of pixels / an open layer, an arrow turning down to a solid one / a dashed frame with an arrow down onto a solid piece |
| Posterization / Reverse gradient / Color balance | a frame with a solid stair in it / a card, its left half solid with a half hole, its right half open with a solid half disc / a beam on a point with an open and a solid weight |
| Binarization / Gradient map / Color match | a square cut corner to corner, its lower half solid / a strip fading from solid to empty over three stops / a solid square, an arrow turning to an open one |
| Blur / Blur (strong) / Motion blur / Radial blur | a solid edge breaking into smaller dots / the same with more, denser columns / a disc with three lines trailing / a dot with long and short lines bursting out |
| Adjust line width / Panorama / Curved surface / Fish-eye | three lines, each heavier / a strip bent round / a frame with upright lines crowding to its sides / a circle with its cross and bowed lines |
| Geometric distortion / Pinch / Polar coordinates / Ripple | a square with its sides bowed out and a cross / a square with its sides drawn in to a dot / two rings with four spokes round a dot / a dot in two rings |
| Twirl / Wave / ZigZag / Mosaic / Perlin noise | a spiral / three wavy lines / two zigzags / a square of tiles, some solid / dots of many sizes scattered |
| Sharpen / Sharpen more / Unsharp mask | a solid sharp peak / two peaks with a gap between them / a solid peak inside a larger outline of itself |
| Scale / Rotate / Distort | a small frame in a big one's corner marks, an arrow out to them / a square turned a little under a turning arrow / an uneven four-sided shape, one corner held and pulled out by an arrow |
| Skew / Perspective / Mesh transformation | a slanted frame under an arrow along its top / a floor narrow at its top, its middle lines meeting far off, its far corners held / a frame with a net of bent lines |
| New correction layer (each of the nine) | its correction's own picture smaller at the upper left, a plus at the lower right with a gap round it (as New raster layer's) |
| Create new from clipboard / Batch export / Quit | a clipboard with a plus / pages one behind another, an arrow leaving them / an open door frame, an arrow going out |
| Export (each format) | a page with the format's mark, an arrow leaving it through the page's lower right corner, cut away round it: a swept stroke (ours), a paper clip, four pixels, hills under a sun, a checker, two pages, a square with a round hole, a globe, two solid layers, three open layers, lines of print |
| About / Share log / Simple mode | a ring round a small i / a list on a page, an arrow leaving up to the right / a screen with one big round button |
| Reset to default / Desktop layout / Tablet layout | a window with an arrow turning back inside it / a monitor on its stand / a tablet held upright |
| Command bar / Advanced tool settings / Hide title bar | a window with a band of buttons on top / three sliders with knobs / a window, its top band dashed away above it, an arrow up |
| Always show tab / Tool / Tool sliders | a window with two tabs on top, the first solid / four buttons, one solid / three bars filled part way (the other palettes' lines show their tabs' pictures) |
| Brush size (the palette's line) | three dots growing up the diagonal |
| 200% / Reset display / Print size / Scroll bar | a lens over a square, a solid one half its size in its corner / a lens with an arrow turning back inside it / a page over a ruler / a window with a bar down its right side, its thumb solid |
| Selection border / Selection launcher / Text launcher / Grid and ruler bar settings | an open eye in a dashed circle / a dashed frame over a bar of three buttons / a small T over the same bar / a grid with a slider along its foot and one up its side |
| Convert to drawing color / Convert brightness to opacity / Pick screen color | a ring, an arrow round to a disc / a square half solid, its other half a few small squares / a screen on its stand with a crosshair |
| Transform OK / Cancel | a box's four corners with a tick / with a cross |
| New gradient, fill, tone and text layer / Frame border folder | the kind's mark smaller at the upper left (the Gradient tool's square, a solid square, a frame of dots, a T, a folder with a cross of lines), a plus at the lower right with a gap round it |
| Create perspective ruler / Create folder and insert / Ungroup | a point on a horizon, three lines running down from it, one across them / a folder holding a layer / a layer rising out of a folder |
| Delete empty / hidden layers / Hide draft layers | an empty layer's outline, crossed out / a shut eye, crossed out / a shut eye over the Draft layer's mark |
| Mask outside selection / Mask selection / Edit mask | a solid square with a dashed round hole / a frame with a solid disc in a dashed ring / a framed disc with a pen on it |
| Change layer name / Convert to lines and tones / Merge visible to new layer | a layer and a typing cursor / a drawn line beside a tone's dots / Merge visible layers' eye, arrow and solid layer, a plus at the upper right |
| Selection from layer: create / add / delete | a solid layer in a frame of long dashes / the same smaller with a plus / with a minus |
| Layer order: top / up / down / bottom | a layer beside an arrow up to a bar / up / down / down to a bar |
| Outline selection | a pen tracing a dashed square's edge with a solid line |
| Canvas: rotate 90 clockwise / 180 / 90 counterclockwise | a page, its corner folded, under an arrow a quarter round to the right / half round / a quarter round to the left |
| Canvas: flip horizontal / vertical | the page cut by a dashed fold under a two-headed arrow across / beside one up and down |
| Divide frame border equally | three panels of one width over a line of evenly spaced marks |
| Enable mask / Show mask area / Link mask to layer | a framed disc over a switch, its knob on / a frame dimmed (a ramp at half its ink) round a clear disc / a framed disc and two chain links |
| Show layer / Palette color in folder / on canvas | an open eye over a layer / a folder with a solid swatch / a canvas on an easel with a solid swatch |
| Selection from layer: overlap / Merge selected layers | the solid layer in a dashed frame with an arch on two legs / two layers, an arrow down to a solid one, a tick at the upper right |
| Blur border / Puppet warp | a dashed square, a band round it fading out from it (ramps) / a bent strip held by three pins along its middle |

## Expression colours (the New dialog, in layers)

| Picture | Idea |
|---|---|
| Color | three discs in a triangle, red, green and blue, chained: each cut a knockout round the next |
| Gray | a thin light ring round a disc split down its middle by a knockout, its left half dark, its right light |
| Monochrome | a thin light square frame round a solid half, cut on the diagonal from lower left to upper right |

## The right icon strip

| Control | Idea |
|---|---|
| Sub View | a framed picture: a sun and a hill |
| A pattern material palette | a folder's outline holding four small diamonds |
| A body material palette | a folder's outline holding a standing figure |
| A head material palette | a folder's outline holding a head and shoulders |
| A pose material palette | a folder's outline holding a figure with an arm raised |
| Timeline | a frame of upright lines (the current frame's thicker) with two keys as diamonds |

## Palettes

The palettes' tab icons stop where a tab behind the front one ends (unit 19.25 of the grid; measured:
those tabs' icons 16 to 17 px tall at 150 %, their foot on the tab's), so none runs past it.

| Control | Idea |
|---|---|
| Tool Group tab | a list: three dots with lines |
| Tool Settings tab | two sliders, their knobs rings |
| Brush Size tab | three dots growing |
| Color Wheel tab | a ring round a solid square (the wheel itself) |
| Color Slider tab | colour bars stacked, each a top line and a left edge over a colour fading in to the right (a ramp) with a small solid mark pointing up, the third's top only |
| Color Set tab | nine swatches in a grid |
| Color History tab | a solid strip of film on its side, wider than tall, its sprocket holes cut out, its middle frames in shades (ramps): half, whole, a quarter |
| Navigator tab | a frame with a smaller solid frame inside |
| Layer tab | three stacked sheets, the top one's outline |
| Layer Properties tab | a layer (a wide diamond's outline) over the next one's lower edges, a ring and a solid dot at their lower right, ending on the tab's foot |
| History tab | a line back to a solid head at the upper left, turning round at the right and back along the bottom, a line across the middle bending down at the left |
| Palette menu, collapse / expand, grip | three bars; double chevrons; three thin upright lines |
| Zoom out / in / 100 % | a ring in the navigator's line (1.25 units) with a thin minus / a thin plus / a solid square |
| Fit | a rounded frame with a two-headed arrow from its upper left to its lower right, the heads solid right angles |
| Rotate left / right | a ring open at its lower left / right, turning anticlockwise / clockwise to a solid head at its side pointing down |
| Reset rotation | a dial back at its start: a ring, its upper left quarter only three dots, a needle up from a solid hub |
| Flip vertical | the solid triangle over a shorter solid line, its outline under it |
| New raster layer / vector layer / folder | a page / a curve between two nodes / a folder, each with a plus |
| Clip to layer below | the layer under dimmed (a ramp at half its ink) at the lower left, the clipped layer's square at the upper right solid where it lies over it, a gap between, the rest of its edge dashed |
| Reference layer | a lighthouse: a solid tower, a lamp room's posts between a roof and a gallery, two beams out from each side |
| Draft layer | a nib pointing down, its top solid down to a heart's top (a big round lobe, a small one, a tooth between), its point solid, a scribble from its point |
| Lock | a padlock, its keyhole cut out |
| Lock mark (the tablet's layer rows) | the padlock taller, its shackle standing high, a keyhole with its slot |
| A field's list arrow (the tablet's colour set field) | a thin V, its arms at 45 degrees with round ends, meeting in a sharp point |
| Lock transparency | a checker's dimmed squares (ramps), a solid padlock over its lower left with a gap round it |
| Mask | a solid square, its corners barely round, with a round hole |
| Layer colour | a solid square behind an outlined one |
| Delete | a bin with its lid and two slots |
| Visible | an eye: two arcs and a pupil |
| Editing target | a solid pencil, its point a little apart, over a line |
| Folder / Paper | a folder / a page |
| Duplicate | two sheets, a plus in the front one |
| Transfer to lower layer | a page with an arrow down out of it to a line |
| Merge with layer below | two round-cornered squares, the back one up to the right, their meeting corners open, an arrow down into the front one |
| Apply mask to layer | a frame with a disc, an arrow out of it, a line under |
| Fit to navigator | two round-cornered squares overlapping at their corners as one outline, a two-headed arrow across both, its heads solid right angles |
| Set ruler range | the Ruler tool's ruler |
| Tone (effect) | a grid of dots growing across it |
| Border (effect) | a disc inside a ring |
| Check / Close / Swap | a tick / a cross / two arcs chasing each other |
| Selection mode: new / add / remove / overlap | a solid square / an outlined square under a solid one with a plus / with a minus / two outlined squares, their overlap solid |
| Anti-aliasing: none / weak / middle / strong | a stepped cross / a disc / a disc with a thin ring / a smaller disc with two rings |
| Lasso: one stroke / several | a closed loop / an open loop and a small square |
| Aspect: ratio / length | a frame with a slash between two dots / a frame with a two-headed arrow |
| Refer: all / reference / selected / folder | three layers stacked, each in front of the one under it / a balance / a ticked box / a folder |
| Scaling: rectangle / round / darkest | an arrow out of a square corner / out of a rounded one / out of a square with two more beside it |
| Gradient shape: line / circle / ellipse | a frame with an arrow / a ring with a radius / an ellipse with its middle |
| Edge: no repeat / repeat / reverse / not drawn | four bands narrowing / alternating / mirrored / two bands and a slash |
| Style: bold / italic / underline / strike | our own letter strokes |
| Alignment: left / centre / right | four lines of lengths ragged right / centred / ragged left |
| Direction: across / down | a small T with an arrow across / down |
| Corners: square / round | an arrow out of a square / a quarter disc |
| Text colour: main / sub / own | a solid square before an outlined one / behind it / a solid square |
| Unlocked | the padlock with its shackle open |
| Ways of picking a colour: square / wheel / disc / tiles / strip | a square with a small ring in its corner / a ring round a square / a ring with a small ring inside / a grid of nine with its middle solid / a strip of three tiles, its outer two marked |
| Deselect / Invert | a dashed square struck through / with its lower half solid |
| Crop | two corner brackets crossing |
| Expand / Shrink | a small dashed square with arrows out / a big one with arrows in |
| Delete outside | a dashed square with rays round it |
| Cut and paste / Copy and paste | scissors and a page / two frames and a page |
| Scale/Rotate | a frame with eight handles |
| Launcher settings | a dashed frame and a cog |
| Wrench (a list's settings beside its field) | an open-ended wrench, its head at the upper left (Lucide: `wrench`, mirrored) |
| Add a colour (the colour set's foot) | a drop (Tabler: `droplet-plus`'s, a little wider), a disc at its lower right dimmed (a ramp at the measured share of the ink) with a plus cut out |
| Replace a colour (the colour set's foot) | an arrow in from the upper left, turning down into a box open at its top |
| Add from downloads (the tool group's foot, the colour set's field) | an arrow with an open head down into a round-cornered box through a gap in its top, in a 1.27-unit line (measured on the desktop: the box about 16.3 units wide and 15 tall) |

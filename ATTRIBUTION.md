# Attribution

Every non-code asset in Craft Studio Paint, with its author, source and licence. The app's own code
and original assets are MIT OR Apache-2.0 (see [`LICENSE-MIT`](LICENSE-MIT),
[`LICENSE-APACHE`](LICENSE-APACHE) and [`NOTICE`](NOTICE)). When you add an asset, add a row here
in the same change; third-party assets must be openly licensed and keep their licence file next to
them.

## Bundled in the app

| Path | Title | Author | Source | Licence |
|---|---|---|---|---|
| `assets/icons/app/craftstudiopaint.svg` (the master, kept as drawn), the small drawing (`craftstudiopaint-small.svg`) and flat mark (`craftstudiopaint-mark.svg`) made from it, and the `craftstudiopaint-128.png`, `.ico` and `.icns`; `android/app/src/main/res/mipmap-anydpi/ic_launcher.xml`, `android/app/src/main/res/mipmap-*/ic_launcher_foreground.png`, `android/app/src/main/res/drawable/ic_launcher_monochrome.xml`; the interface's logo (`assets/icons/craftstudiopaint/app_logo.svg`, `AppLogo` in `crates/core/src/ui/icon_data.rs`) | App icon and mark: a bear's head in a rainbow line, on black | The project's maintainer (the app's own logo) | Original drawing by the maintainer; the small drawing, the mark, the tiles and the Android layers made from it by `tools/icons/app_icon.py` | MIT OR Apache-2.0 |
| `assets/fonts/Inter-Regular.ttf` | Inter 4.1 (built into `crates/engine`: the font text layers are drawn in and the interface's text is measured in; the desktop and Android apps draw their interface text in it) | The Inter Project Authors | <https://github.com/rsms/inter/releases/tag/v4.1> (`Inter-4.1.zip`, `extras/ttf/`; `SOURCE.md` beside it) | SIL OFL 1.1, [`Inter-OFL.txt`](assets/fonts/Inter-OFL.txt) |
| `assets/icons/craftstudiopaint/*.svg` (368 masters), `crates/core/src/ui/icon_data.rs` (the same shapes, drawn by the core) | Interface icons (tools, bars, palettes, layers) | Craft Studio Paint contributors | Original work, drawn by `tools/icons/draw_icons.py` from plain geometry (`docs/icons/STYLE_GUIDE.md`); Undo and Redo from the user's own arrow; the icons listed under *Icons from open sets* below redrawn from those sets | MIT OR Apache-2.0 (those from open sets also under their set's licence) |
| `assets/icons/third_party/lucide/*.svg` (13), `assets/icons/third_party/tabler/*.svg` (2), `assets/icons/third_party/iconoir/*.svg` (1): only the icons used, as published | Interface icons from open sets: Lucide (`lucide-static` 1.92.0), Tabler Icons (`@tabler/icons` 3.59.0, outline), Iconoir (`iconoir` 7.12.2, regular) | Lucide Icons and Contributors (those derived from Feather: Cole Bemis); Paweł Kuna; Luca Burgio | <https://github.com/lucide-icons/lucide>, <https://github.com/tabler/tabler-icons>, <https://github.com/iconoir-icons/iconoir>; read by `tools/icons/draw_icons.py`, every stroke redrawn in our line weight and fitted to its slot; each set's licence also built into the app (`crates/core/src/licences.rs`, shown under About › Licenses), copied into the desktop bundles as `LICENSE-<set>.txt` and into the Android app's assets | ISC (Feather-derived also MIT), MIT, MIT: [`lucide/LICENSE`](assets/icons/third_party/lucide/LICENSE), [`tabler/LICENSE`](assets/icons/third_party/tabler/LICENSE), [`iconoir/LICENSE`](assets/icons/third_party/iconoir/LICENSE) |
| `crates/core/src/ui/palettes.rs` (`SWATCHES`) | The default colour set (48 colours) | Craft Studio Paint contributors | Original work | MIT OR Apache-2.0 |
| `crates/engine/src/materials.rs` (drawn in code at run time; no picture files) | Brush tip pictures (64) and paper textures (10) | Craft Studio Paint contributors | Original work: procedural noise and geometry | MIT OR Apache-2.0 |

### Icons from open sets

Each interface icon (`Icon` in `crates/core/src/ui/icon_data.rs`) drawn from an open set's icon:

- Lucide: `ToolSelection` (`lasso`), `ToolAutoSelect` (`wand`), `ToolOperation` (`box` and
  `mouse-pointer-2`), `ToolRuler` (`triangle-right`, a triangle cut out of its middle),
  `FitNavigator` (`scaling`), `RotateLeft` (`rotate-ccw`), `RotateRight` (`rotate-cw`),
  `Reference` (`lighthouse`), `Draft` and `HideDrafts` (`signature`), `PenEdit` (`pencil-line`), `Wrench`
  (`wrench`), `TabColourHistory` (`film`)
- Tabler Icons: `ToolMove` (`hand-stop`), `ColourAdd` (`droplet-plus`)
- Iconoir: `ToolPen` (`design-nib`)

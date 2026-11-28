# Architecture

Craft Studio Paint is one Rust core with two thin native interfaces.

```
 android/  (Kotlin / Jetpack Compose)        desktop/  (egui)
        \   UniFFI Kotlin bindings              /  direct calls
         \                                     /
          +-------- crates/core --------------+    state, commands, pen and touch handling
                 |                 |
          crates/engine       crates/gpu           the model (no GPU)  /  the renderer (wgpu)
```

- **`crates/core`** is the app: everything that decides what happens. Both interfaces call the same
  functions, so the two apps behave alike by construction.
- **`android/`** and **`desktop/`** draw the interface and pass on what the system gives them:
  windows and surfaces, touches and pen events, keys, files and pickers, sharing.
- When an interface needs a number or a decision, it goes in `crates/core` first, with a test.

## Painting

- The engine keeps each raster layer as premultiplied RGBA8 in 64-pixel tiles, shared between
  copies and copied on the first change (`raster.rs`), so an undo step is a cheap copy of the
  document (`history.rs`).
- A stroke lays round stamps along the stabilized pen (`brush.rs`), gathers their coverage in a
  mask of its own, and works its layer out again from the picture before the stroke wherever the
  mask changed (`paint.rs`): a stroke never passes its opacity, however often it crosses itself.
- The renderer sends only the tiles whose version changed to the GPU, composites the layers over
  the paper into a canvas texture with smaller copies for zooming out, and draws it through the
  view (`crates/gpu`).
- On Android the core draws into the `SurfaceView`'s window on a render thread of its own
  (`crates/core/src/render.rs`, `window.rs`); on the desktop the egui app draws the canvas with its
  own device, then the interface over it.

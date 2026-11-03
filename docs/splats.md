# Gaussian splat scenes

Splinx can turn a 3D Gaussian Splatting scene (a radiance field trained as millions of
anisotropic 3D Gaussians) into 2D art: vector ellipses with Gaussian gradient fills, a soft raster
render, or both. The work happens in the `splinx-splat` crate (no UI or workspace dependencies,
wasm-safe) and the `splats.import` / `splats.info` commands, so the app, the control channel, MCP
and `splinx-cli` all reach it.

```sh
splinx-cli run --cmd file.new --params '{"width":1024,"height":768}' \
  --cmd splats.import --params '{"path":"scene.ply","style":"hybrid","colour":"pca"}' \
  --export scene.svg --export scene.png
```

## File formats

- **PLY**, the layout 3DGS training code writes: `ascii 1.0`, `binary_little_endian 1.0` and
  `binary_big_endian 1.0`, any PLY scalar type, other elements before or after `vertex` skipped.
  Vertex properties:
  - `x y z`: the centre (required);
  - `f_dc_0..2`: degree-0 spherical harmonics, shown as `0.5 + C0 · f_dc` with
    `C0 = 0.28209479177387814` (3DGS composites these values directly, so they are used as display
    colours); otherwise `red green blue` (0–255 for integer types, 0–1 for floats); otherwise grey;
  - `opacity`: a logit, shown as `sigmoid(opacity)` (otherwise `alpha`, otherwise opaque);
  - `scale_0..2`: log standard deviations (otherwise a small isotropic size from the scene's extent,
    so plain point clouds work too);
  - `rot_0..3`: the rotation quaternion `w x y z` (otherwise the identity);
  - `nx ny nz` and the view-dependent `f_rest_*` (higher-degree SH) are skipped;
  - **every other scalar property is kept as a named per-splat attribute**: language feature
    channels (`f_lang_*`, `language_feature_*`), semantic scores, confidences, custom channels.
- **`.splat`**, the compact 32-byte record layout used by web viewers: position `f32 × 3`, linear
  scale `f32 × 3`, RGBA `u8 × 4`, rotation `u8 × 4` (`(b − 128) / 128`, `w x y z`).
- **Compressed PLY** (PlayCanvas, SuperSplat's `.compressed.ply`): splats in chunks of 256, each chunk with its
  position, log-scale and (optionally) colour bounds; each splat four `u32` (position and log scale as 11-10-11-bit
  fractions of its chunk's bounds, the rotation as "smallest three", RGBA 8 bits each). About 4× smaller than PLY.
- **`.sog`** (PlayCanvas's SOG, what SuperSplat serves and exports): a zip of `meta.json` and lossless WebP images,
  one texel per splat: the position as 16 bits per axis of `sign(x) · ln(|x| + 1)`, the rotation as "smallest
  three", the log scale and the SH DC colour as indices into 256-entry codebooks (format version 2; version 1's
  per-channel ranges are read too), the opacity after the sigmoid. About 10–20× smaller than PLY.
- **`.spz`** (Niantic's, Scaniverse's): each attribute for all splats in turn, gzipped (versions 2 and 3) or each
  stream in zstd behind a table of contents (version 4): positions as 24-bit fixed point, scales, colours, opacities
  and rotations as bytes ("smallest three" from version 3). SPZ stores right-up-back coordinates: y and z are
  negated (and the rotations with them) to the PLY convention. About 10× smaller than PLY.

Higher SH bands in the compressed formats are skipped, as in PLY: the DC colour is what is drawn. Live scenes keep
the file as it came (a 10 MB `.sog` stays 10 MB in the document).

Files are untrusted input: counts (20 M splats, 256 attributes, 4096 properties) and sizes are
capped, truncated or malformed files are clear errors, and NaN/∞ values are tamed. The readers are
fuzzed (`crates/splat/tests/reader_props.rs`, `crates/engine/tests/import_fuzz.rs`).

`splats.info {path}` reports the format, the splat count, the bounds and the robust bounds, the
attribute names and the numbered attribute families (e.g. `{prefix: "f_lang_", channels: 18}`).

## Camera

An orbit camera around a target, perspective (vertical `fov`, default 50°) or orthographic. Camera
space follows the 3DGS/COLMAP (OpenCV) convention, x right, y down, z forward, so screen y grows
downwards like document y. The orbit is defined relative to the scene's `up` (default `[0,-1,0]`,
COLMAP's): azimuth 0 / elevation 0 look along the horizontal direction nearest `+z` — for a COLMAP
scene, roughly the first training camera's view. Positive elevation raises the eye.

By default the scene is cropped to its **robust bounds** (the 1st–99th percentile box of the centres
of splats at least 10% opaque, padded by 10% on each side), which drops floaters near the training
cameras and the far background shell; `crop: "none"` keeps everything, `crop: {min, max}` sets the
box. The camera then targets the middle of the cropped splats as seen from the chosen angle and
backs off until 98% of them are in view. `target` and `distance` override that; the result reports
the camera it used, ready to adjust and pass back.

## Live scenes

`splats.import {style: "live"}` (Python: `sx.splat_scene(path, x, y, w, h, camera=…, crop=…)`) keeps the scene in
the document (its file as a blob, saved with it) and places a frame that draws it through an orbit camera: the
effect `threeD.splats`. It is re-rendered at the output's resolution whenever the camera or the clean-up changes (on
the GPU on the canvas, at half resolution while it keeps changing; exports bake it to an image on the CPU).

- **Orbit:** `rotateX` is the camera's elevation, `rotateY` its azimuth about the scene's up, so the canvas's orbit
  puck and the 3D panel turn it; `distance`, `target` and `fov` place it. The 3D panel has an orbit pad, the
  numbers, and **Reset to Captured View** (`captureView`, the view it was placed with): a capture only looks right
  near where its photos were taken, and breaks up into streaks far from them.
- **Clean up:** `minOpacity` (%) drops faint splats; `dropLargest` (%) drops that share of the splats, the
  biggest — the soft blobs a capture leaves in its sky and round its edges (2–5 % is a good start; a share rather
  than a size, so it means the same whatever the capture's scale); `crop` keeps the splats inside a box, and the
  panel's **Crop Size** scales it about the box it was placed with (`captureCrop`).
- **Animate:** set the params every frame from a script (`s.set(turn=(elevation, azimuth), distance=…)`); placing
  the scene again in each frame passes its `key`, so the file isn't read again.
  `examples/three/splat_flyaround.py` flies round a capture and cleans it up on the way.

## Styles

- `"vector"`: the `maxVector` (default 2000) splats that contribute most to the picture, as
  ellipse paths named `Splat N`, back to front. Each is the splat's 3σ ellipse, filled with an
  elliptical, rotated radial gradient whose 7 stops follow `exp(−r²/2)` from the centre to 3σ in the
  splat's colour, scaled by its opacity; no stroke. Contribution is measured by rendering: the sum of
  `α · T` over the pixels a splat covers, i.e. what it adds to the picture after occlusion by the
  splats in front of it, so hidden splats are never picked over visible detail.
  With `match` (default for this style), when only some splats are kept their colours and opacities
  are then fitted so that on their own they look like the full render: each starts with the colour
  the render shows under it, and three rounds render the kept splats alone and move each one's colour
  by the difference from the full render under it and scale its opacity by the ratio of the full
  render's coverage to theirs (footprint averages weighted by its own `α · T`). The few splats take
  on the colour and coverage of the many left out — without it, 2000 of 200 000 splats leave large,
  pale gaps where thousands of small ones made up a texture.
- `"soft"`: a raster render of every splat, embedded as an image (`resolution` ppi, default 144).
- `"hybrid"` (default): the soft render under the vector splats (unfitted: `match` is off, as
  fitted splats would blur the render's detail). The vector splats are the visible, dominant ones,
  so drawing them over their own render barely changes it, while the file gains editable,
  resolution-independent shapes for the most important parts of the scene.

The art lands as one group (a clip group framed to the picture; `clip: false` lets splats spill
past the frame), `width` × `height` pt (default: the artboard), centred on `at` (default: the
artboard's centre). One undo step.

Since vector splats are gradients, they survive every export: SVG writes each extent as a
`radialGradient` with a `gradientTransform` matrix in user space, PDF as a radial shading under a
pattern matrix.

## Colour by attribute

- `colour: "rgb"` (default): the scene's own colours.
- `colour: {attribute: "relevancy", map?: ["#2c7bb6", "#ffffbf", "#d7191c"], range?: [0, 1]}`: a
  scalar channel through a colour map (evenly spaced stops; default viridis) over a range (default
  the channel's 1st–99th percentile), e.g. a language-query similarity written as an extra PLY
  property.
- `colour: "pca"` (or `{pca: "f_lang_"}`): the first three principal components of a channel family
  (`f_lang_*`, else `language_feature_*`, or any prefix) as red, green and blue, each stretched over
  its 1st–99th percentile. Splats with similar features get similar colours: the usual way to show a
  language or semantic feature field, and it separates objects at a glance. The components come from
  power iteration with deflation over (a sample of) the splats at least 10% opaque; each axis's sign
  makes its largest loading positive, so colours are deterministic.

## The maths in brief

Each splat is a 3D Gaussian with mean `μ` and covariance `Σ = R S Sᵀ Rᵀ`, `S = diag(exp(scale))`,
`R` from the normalized quaternion (Kerbl et al. 2023). With `W` the world → camera rotation and `J`
the Jacobian of the perspective projection at the splat's centre (evaluated with the view direction
clamped to 1.3× the field of view), the screen covariance is `Σ' = J W Σ Wᵀ Jᵀ` (Zwicker et al.,
EWA splatting), plus `0.3 px²` on the diagonal as a low-pass filter. Splats behind the near plane,
with a degenerate footprint, or whose 3σ box misses the image are culled.

The CPU renderer sorts the projected splats by depth once and bins them into 16 × 16 px tiles by
their 3σ boxes, so each tile's list is front to back. A pixel composites
`C += c · α · T`, `T ← T · (1 − α)` with `α = min(0.99, o · exp(−½ dᵀ Σ'⁻¹ d))`, skipping
`½ dᵀ Σ'⁻¹ d > 4.5` (beyond 3σ) and `α < 1/255`, and stops once `T < 10⁻⁴`. Tiles render in
parallel on native targets (std threads) and sequentially on wasm.

A vector splat's ellipse comes from the eigen-decomposition of `Σ'`: radii `3√λ₁`, `3√λ₂`, the
major axis along the first eigenvector. Drawn back to front with "over" compositing, ellipses
reproduce the front-to-back render.

## Performance

On a recent laptop (release build): 1 M synthetic splats render at 1024 × 768 in about
0.25–0.4 s (projection alone ~20 ms). A 200 k-splat scene (64 MB PLY) imports onto a 1600 × 1200 pt
artboard in about 0.35 s as a soft render, 0.45 s as a hybrid (render, contribution pass, 2000 vector
splats) and 0.4 s as fitted vector art (2000 splats; 0.75 s for 20 000), reading included. SVG export
of 30 000 vector splats takes about 1 s. `cargo test -p splinx-splat --release --test perf -- --ignored
--nocapture` measures the renderer.

In the app the soft render is composited on the GPU (`crates/gpu/src/splat.rs`, registered with
`splinx_splat::set_accelerator`): the splats sorted by depth on the CPU, then each one a quad over its 3σ box drawn
front to back with the "under" blend (C += (1 − A) α c, A += (1 − A) α) into a half-float target, the same falloff
and cut-offs as the tile renderer; its pixels differ from the CPU's by under 0.2 of 255 on average. A million splats
at 2000 × 1200 px: about 120 ms against 240 ms (`cargo run --release -p splinx-gpu --example splat_bench`). The
contribution pass (`render_with_weights`) and the headless CLI stay on the CPU.

## Limitations

- View-dependent colour (`f_rest_*`, SH degree ≥ 1) is ignored: colours are the degree-0 term.
- Time-dependent (4D) scenes need their deformation applied beforehand; the canonical Gaussians
  are read as they are.
- A few thousand vector splats approximate a scene of hundreds of thousands: fine detail (thin
  weaves, text) needs `maxVector` in the tens of thousands, or the hybrid style.
- No anti-aliasing beyond the 0.3 px low-pass, as in 3DGS.

# Ray-traced 3D rendering: design and plan

Status: in progress (branch `three/raytrace`). This page is the plan; it is updated as each part lands.

## Goal

A second way to draw every live 3D solid and scene: **ray traced**. It gives real shadows (soft, from area lights,
cast between solids and onto the floor or wall), real reflections (metal), real refraction (glass, water and
jelly bend and tint what is behind them, with Fresnel and absorption), soft light bouncing between surfaces, and
textures (`maps`) sampled on the surface. It is as close as we can get to a photograph of the solid.

The vector mode stays the default and stays as it is: it is editable, exact at any zoom and tiny in a PDF. Ray
tracing is chosen per solid or scene (`render: "raytraced"`) and gives pixels.

Principles, as everywhere in Splinx:

- **Never lag.** The canvas shows a first, noisy frame at once and refines it over the next frames while the
  view is still. Turning a solid restarts the refinement from a cheap preview. Rendering runs on every core.
- **Deterministic.** The same document gives the same pixels on every machine and every run: a seeded
  low-discrepancy sampler, no time or thread-order dependence. Exports are reproducible.
- **Same look.** The ray tracer reads the same camera, lights, materials and colours as the vector mode. Switching
  modes changes the realism, not the composition.
- **Pure and portable.** The core is plain Rust maths with no I/O and no platform code, so the desktop app, the
  web build, the CLI, the exporters and Python all render alike on macOS, Windows and Linux. Threads are
  `std::thread::scope` (a single thread on wasm32).

## Where the code goes

| Part | Crate and file | What it does |
|---|---|---|
| Ray tracer core | `crates/three/src/trace/` (module of `splinx-three`) | everything that is maths: BVH, rays, materials as BSDFs, lights, sampler, integrator, film |
| ↳ `bvh.rs` | | triangles to a binned-SAH bounding volume hierarchy; closest hit and any hit |
| ↳ `sampler.rs` | | deterministic per pixel, sample and dimension (hashed, Owen-scrambled R2) |
| ↳ `scene.rs` | | `TraceScene`: the solids' triangles in a shared space, each with shading normals, UVs, a material and a colour; built from `Mesh`es |
| ↳ `view.rs` | | the camera as rays: the exact inverse of `Projector` (orthographic or perspective), so a pixel's ray lands where the vector mode draws the face |
| ↳ `light.rs` | | the `Lighting` presets as lights with a size (soft shadows) and an environment (the sky and floor the vector mode's `environment` already sketches) |
| ↳ `bsdf.rs` | | plastic (diffuse + GGX coat), matte, metal (GGX conductor tinted by the colour), glass and water (smooth dielectrics, IOR 1.5 / 1.33, Beer absorption from the colour), jelly (rough dielectric with strong absorption and scattering) |
| ↳ `integrator.rs` | | a path tracer: next-event estimation with multiple importance sampling, Russian roulette, a bounce limit |
| ↳ `film.rs` | | progressive accumulation (linear, premultiplied f32), tone mapping matched to the vector colours, sRGB, alpha (transparent background) |
| ↳ `texture.rs` | | `maps` art rasterised once per island into textures (even-odd, anti-aliased) and sampled at a hit's UV |
| 3D effect → ray scene | `crates/effects/src/three/trace.rs` (`three.rs` becomes `three/mod.rs` with the existing code; it is already long) | `trace_scene(node)`: the solid or scene's meshes, camera, lights and materials, from the same `build` / `scene_members` / `view` the vector mode uses; the BVH cached per mesh signature like the solids are |
| Canvas drawing | `crates/render/src/trace.rs` | a ray-traced object drawn at device resolution: only its visible pixels, refined frame by frame within a time budget; the accumulation kept per (scene signature, view); `FrameStats::refining` tells the canvas to draw again |
| Canvas loop | `crates/ui-egui/src/canvas.rs` | while the last frame was refining, repaint (a `refine` count in the canvas key) |
| Export | `crates/effects/src/bake.rs` | a ray-traced object becomes an image in the exported copy (PDF, SVG, EPS, clipboard), rendered to convergence at the document's raster effects resolution (Effect › Document Raster Effects Settings, at least 150 ppi) |
| Options and UI | effect catalog (`crates/effects/src/lib.rs`), 3D panel (`crates/ui-egui/src/panels/three_d.rs`) | `render: "vector"\|"raytraced"`, `quality: "draft"\|"good"\|"best"`, `bounces`; a Render toggle, a Quality menu and progress in the panel |
| Script and agent | `clients/python/splinx/three/live.py`, `crates/engine/src/agent/skills/splinx-3d.md` | the new options on `sx.extrude` and friends; the skill says when ray tracing is worth its pixels |

## Parts, one PR each

1. **Core: geometry and light.** `trace/` with the BVH, sampler, camera rays, lights with soft shadows, plastic and
   matte, film and threads. Tests check the BVH against brute force, determinism, that the camera matches
   `Projector` exactly, and energy conservation (a white furnace). A bench shows the bunny at 800×800 px.
2. **Materials.** Metal, glass, water and jelly as physical BSDFs, and the environment.
3. **In the app.** The effect option, the canvas's progressive drawing, the refinement loop and export as an
   image.
4. **Scenes and textures.** Shared scenes (solids shadowing one another, the floor and wall planes) and `maps`
   sampled as textures.
5. **UI, script and agent.** The 3D panel controls, Python options and agent docs.
6. **Speed and polish.** An edge-aware denoiser, adaptive sampling and a wider BVH where profiling says so.

## Numbers to hold

- First frame of a turning solid on the canvas: within the frame budget (about 16 ms at preview resolution).
- The bunny (8000 triangles) at 800×800 px: 1 sample per pixel well under 50 ms on 4 threads.
- Export at 300 ppi: converged and deterministic.

# Roadmap

Splinx is a vector app for maths figures and explainer videos. This page says what works today and what comes
next. The detailed tracking of the vector editor, area by area, is in [docs/parity.md](docs/parity.md).

_Last updated: 2026-12-20._

## What works

| Area | State |
|---|---|
| Vector editing | Pen, shapes, Pathfinder and Shape Builder, brushes, symbols, gradients and meshes, appearance, live effects, type with OpenType, Image Trace. Close to complete; small tool behaviours still get polished. |
| Files | Native `.splinx` (documented JSON), SVG, PDF and PDF/X, EPS, DXF, EMF/WMF, raster formats, TikZ import and export, glTF and OBJ for 3D. |
| Maths | Live LaTeX equations, equation steps, complex functions, linear maps, constructions and proofs, flows, plots, the `splinx.math` Python pack. |
| Animation | Keyframes on any property, graph editor, expressions, parenting, motion paths, shape keys, text animators, particles, a render queue, video export. |
| Explainer video | Narration lines with a local voice or your recording, sound and music tracks, loudness, captions, a long timeline. |
| 3D | Extruded, revolved and combined solids, materials and lights, a ray tracer on the CPU and the GPU, Gaussian splats, Blender and glTF import. |
| Decks | Slides from a script, a Beamer theme, the Deck view and presenter mode. |
| Automation | Two Python tabs keep separate recordings and comparisons. Commands are available through the Python package, the JSON control channel, the headless `splinx-cli` and an MCP server all reach it. |
| Platforms | macOS, Windows, Linux and the browser (WebGPU or WebGL2). macOS gets the most testing. |

## Next

1. **Bugs and rough edges** from daily use, and small docs and UI clean-ups.
2. **glTF import, the rest:** normal and occlusion maps, per-texel materials, skeletal and shape-key animation.
3. **Equation steps polish:** more matching cases and better defaults for long derivations.
4. **3D modelling:** sweeps and lofts, subdivision, fillets.
5. **Physics beyond fluids:** rigid bodies, waves and heat on grids, optics.
6. **Narration quality:** better pronunciation tools and voice options.

## Before 1.0

- Signed and notarized installers for every platform, built by the release workflow.
- Windows, Linux and browser testing as thorough as on macOS.
- A corpus of real-world SVG, PDF and EPS files in the tests.
- Accessibility in the interface.
- The performance budgets (`splinx-cli perf`) re-checked on an idle machine.

## How to help

Pick something from the list above or from the issues, and read [CONTRIBUTING.md](CONTRIBUTING.md) first. When a
change lands, update the table here if it moves an area forward, and the matching row in
[docs/parity.md](docs/parity.md) if it touches the vector editor.

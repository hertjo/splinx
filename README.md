<p align="center">
  <img src="docs/images/readme-banner.png" width="860" alt="Splinx: Hopf fibers, a cobordism with a heat field, an Enneper surface and the trefoil knot, with their formulas">
</p>

I make a lot of maths figures and short explainer videos for talks and lectures. For years that meant TikZ
for the paper, a Python animation library for the video and a vector editor to fix the last details by hand,
and none of them could open what the others made. So I wrote one app for all of it.

Splinx is a vector app for maths figures and explainer videos. It's written in Rust. You can draw by hand,
script it from Python, or let an agent drive it over MCP, and all three edit the same document. Out come
vector PDFs, SVGs, slides and videos.

<p align="center">
  <img src="docs/images/readme-hero-split.webp" width="100%" alt="Left: the Splinx window, sped up: a grid drawn with the grid tool, the axes, î, ĵ, the unit circle and the right singular vectors drawn as lines, the Splinx mark placed, all grouped under a Linear Map with the matrix [[1, 0], [1, 1.5]] typed in, T keyed on the Timeline so the circle becomes the ellipse, A = UΣVᵀ and the σ labels typed as equations, the figure rendered, then the SVD script pasted into the Script panel, run, and its animation played. Right: that animation, a grid turned by Vᵀ, stretched by Σ and turned by U, with the ellipse and σ₁u₁, σ₂u₂">
</p>

<p align="center"><sub>Left: the SVD figure built by hand in Splinx, then its animation script run in the app, sped up. Right: the rendered animation.</sub></p>

There are no prebuilt downloads yet. To try it, [build it](#-build-it): with Rust installed it's one
`cargo run` on macOS, Linux or Windows.

## ▶ What it does

```text
 EQUATIONS   A derivation plays as steps. Terms slide to where they go next,
             signs stay with their terms, cancelled parts fade out.

 COMPLEX     Type f(z) and get its domain colouring, with zeros and poles
             found and marked. Riemann sphere, conformal grids, Möbius flows.

 LINEAR      A matrix pushes the whole plane through: basis vectors, the
             determinant as area, eigenlines, the SVD ellipse.

 PROOFS      Constructions stay live. Drag a point and every intersection,
             circle, angle and label follows.

 FLOWS       Vector fields typed as text, integrated with RK4, drawn as
             streamlines, particles and phase portraits.

 MOTION      Keyframes on anything, a graph editor, expressions, parenting,
             motion paths, text animators and a render queue.

 3D          Extrude, revolve and combine solids, then ray trace them with
             glass, water, caustics and fog. Blender scenes import.

 VOICE       Narration lines read by a voice on your machine or recorded by
             you, timed to the animation, with captions.

 PYTHON      All of the above from a script, headless or live in the app.

 MCP         Every command is an MCP tool, so an agent can build the figure.
```

## ▶ Gallery

<table>
<tr>
<td width="33%"><a href="https://splinx-docs.vercel.app/docs/python/three/three-scene#camera_path"><img src="docs/images/readme/alexander-horned-sphere.webp" width="100%" alt="The Alexander horned sphere growing its clasps while the camera zooms in"></a><br><sub>The Alexander horned sphere growing its clasps.</sub></td>
<td width="33%"><a href="https://splinx-docs.vercel.app/docs/guide/decks/building-a-deck#add-frames"><img src="docs/images/readme/calabi-yau-quintic.webp" width="100%" alt="A slice of the Calabi–Yau quintic z₁⁵ + z₂⁵ = 1 turning in 3D, one sheet at a time highlighted beside its branch points"></a><br><sub>A slice of the Calabi–Yau quintic z₁⁵ + z₂⁵ = 1.</sub></td>
<td width="33%"><a href="https://splinx-docs.vercel.app/docs/guide/decks/building-a-deck#add-frames"><img src="docs/images/readme/torus-fibration.webp" width="100%" alt="A torus fibration over a circle"></a><br><sub>A torus fibration over a circle.</sub></td>
</tr>
<tr>
<td><a href="https://splinx-docs.vercel.app/docs/python/transport/math-prob-bridge#schrodingerbridge-c"><img src="docs/images/readme/schrodinger-bridge.webp" width="100%" alt="Free diffusion and a Schrödinger bridge from two peaks"></a><br><sub>Free diffusion against a Schrödinger bridge.</sub></td>
<td><a href="https://splinx-docs.vercel.app/docs/python/transport/math-prob-sde"><img src="docs/images/readme/ode-vs-sde-3d.webp" width="100%" alt="ODE and SDE paths from noise to data in 3D"></a><br><sub>Probability-flow ODE and SDE paths from noise to data.</sub></td>
<td><a href="https://splinx-docs.vercel.app/docs/guide/decks/building-a-deck#add-frames"><img src="docs/images/readme/relu-regions.webp" width="100%" alt="Linear regions of ReLU networks of growing depth"></a><br><sub>Linear regions of ReLU networks of growing depth.</sub></td>
</tr>
<tr>
<td><a href="https://splinx-docs.vercel.app/docs/guide/3d/splats"><img src="docs/images/readme/splat-fly.webp" width="100%" alt="A cluster fly, a 3D Gaussian Splatting capture of 624,180 splats, turning once round"></a><br><sub>A Gaussian splat capture of a cluster fly by Dany Bittel (CC BY 4.0).</sub></td>
<td><a href="https://splinx-docs.vercel.app/docs/python/proteins/chem-folding#fold"><img src="docs/images/readme/protein-folding.webp" width="100%" alt="Protein G B1 folding from a random coil, with contact map, Q and RMSD plots"></a><br><sub>Protein G B1 folding from a random coil.</sub></td>
<td><a href="https://splinx-docs.vercel.app/docs/guide/3d/ray-tracing"><img src="docs/images/readme/raytracing-materials.webp" width="100%" alt="Six ray-traced materials and lens effects: frosted glass, subsurface scattering, glow, dispersion, depth of field and fog"></a><br><sub>Frosted glass, wax and jade, glow, dispersion, depth of field and fog, ray traced.</sub></td>
</tr>
<tr>
<td><a href="https://splinx-docs.vercel.app/docs/guide/3d/ray-tracing#glass-and-water-together"><img src="docs/images/readme/raytraced-still-life.webp" width="100%" alt="A ray-traced still life: a glass carafe and a tumbler of water, a gold sphere and a ceramic bunny on a stone table"></a><br><sub>A ray-traced still life with water in glass.</sub></td>
<td><a href="https://splinx-docs.vercel.app/docs/python/three/three-video#turntable"><img src="docs/images/readme/raytraced-turntable.webp" width="100%" alt="A turntable of five ray-traced balls on a sandstone slab: stone, wood, hammered copper, clear glass and chrome"></a><br><sub>Five materials on a ray-traced turntable.</sub></td>
<td><a href="https://splinx-docs.vercel.app/docs/guide/3d/desk-scene"><img src="docs/images/readme/desk-hologram.webp" width="100%" alt="A desk by a window at night: points leave the screen of a laptop running Splinx and form the Riemann zeta function above the desk"></a><br><sub>Modelled and rendered in Blender. The screen and the points come from Splinx.</sub></td>
</tr>
</table>

## ▶ Build it

You need Rust 1.95 or newer from [rustup](https://rustup.rs), CMake (the offline speech-to-text library builds
with it), and a C/C++ toolchain:

```text
 MACOS     xcode-select --install
           brew install cmake

 LINUX     sudo apt-get install build-essential pkg-config cmake libclang-dev \
             libxkbcommon-dev libwayland-dev libx11-dev libxrandr-dev libxi-dev \
             libgl1-mesa-dev libasound2-dev

 WINDOWS   Visual Studio Build Tools with "Desktop development with C++"
           winget install Kitware.CMake
           winget install LLVM.LLVM
```

```sh
git clone https://github.com/hertjo/splinx && cd splinx
cargo run --release -p splinx                # the app
cargo build --release -p splinx-cli          # the headless engine; Python renders with it
```

The first build compiles everything and takes a while. Check the engine works by exporting an example:

```sh
target/release/splinx-cli run --in examples/dusk-poster.splinx --export dusk.pdf
```

The Python package lives in `clients/python`. It isn't on PyPI, so install it from the repo:

```sh
pip install -e "clients/python"              # Python 3.10 or newer
```

The `[voice]` extra adds the offline narration voice and needs Python 3.10 to 3.13 for now.

```text
 ⌘⇧/           search every command
 ⌘↩            run the script in the Script panel
 ⌘E            open the Agent panel
 F5            present the deck or the animation
 DOUBLE-CLICK  edit an equation in place
```

On Linux and Windows it's Ctrl instead of ⌘. [SETUP.md](SETUP.md) has the optional tools (uv, tectonic for
LaTeX, ffmpeg for video, node for the Agent panel), Fedora packages and the tests.

## ▶ A figure from Python

```python
import numpy as np
from splinx import draw as sx

def rose():
    th = np.radians(np.arange(361) * 71)     # walk r = sin 6θ in steps of 71°
    r = 150 * np.sin(6 * th)
    sx.poly(np.c_[180 + r * np.cos(th), 200 - r * np.sin(th)], stroke="#0500B5", width=0.8)
    sx.tex(r"$r = \sin 6\theta,\quad \theta_k = 71^\circ k$", 180, 380, 13, anchor="center")

sx.single("rose", 360, 400, rose)            # writes figs/rose.pdf
```

That's `clients/python/examples/readme_rose.py`. It finds `splinx-cli` in `target/` by itself. Run the same
script in the app's Script panel and the figure shows up on the canvas, where you can keep editing it by hand.

<p align="center">
  <img src="docs/images/readme-python-rose.png" width="300" alt="A Maurer rose: the rose r = sin 6θ walked in steps of 71 degrees, with its formula typeset underneath">
</p>

The package comes in packs, and each one loads only when you first use it:

<p align="center">
  <img src="docs/images/readme-packs.webp" width="100%" alt="One animated tile per pack: Core, Animation, Plots, Geometry, 3D and Materials (four ray-traced Klein bottles in chrome, hammered copper, oak and lavender, water poured over the oak one as the tray turns), Computer science, Physics, Chemistry and Protein structures">
</p>

## ▶ Drive it from outside

```text
 PYTHON     from splinx import draw as sx       figures, animations, slides
 SCRIPT     the Script panel runs that Python against the open canvas
 CONTROL    splinx --control 7979               JSON lines on 127.0.0.1
 HEADLESS   splinx-cli serve --stdio            the engine without a window
 MCP        splinx-cli mcp                      every command as an MCP tool
 BATCH      splinx-cli run --in fig.splinx --cmd ... --export fig.pdf
```

## ▶ Read more

- [Documentation](https://splinx-docs.vercel.app/docs): the guide, the Python reference and every command
  with an example.
- [Tutorials](https://splinx-docs.vercel.app/docs/tutorials): a paper figure, a lecture deck and a full
  explainer video, start to finish.
- [Showcase](docs/showcase.md): animations from my talks, the maths pack, 3D and ray tracing, slides and decks,
  and the automation interfaces.
- [docs/control-protocol.md](docs/control-protocol.md) and [docs/mcp.md](docs/mcp.md): the JSON control protocol
  and the MCP tools.
- [ROADMAP.md](ROADMAP.md): what works and what's next.
- [CONTRIBUTING.md](CONTRIBUTING.md): how to build, test and send a PR. Small PRs are best.

## ▶ Licence

MIT, see [LICENSE-MIT](LICENSE-MIT). Bundled fonts, icons and models keep their own open licences, listed in
[ASSETS.md](ASSETS.md) and [NOTICE](NOTICE).

Splinx began as a fork of [VectorCraft](https://github.com/storytold/vectorcraft) (MIT) and adapts some features
from it.

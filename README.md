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
  <img src="docs/images/readme-hero-svd.webp" width="760" alt="A singular value decomposition, animated: a matrix A = UΣVᵀ on a tilted grid, a shape is turned by Vᵀ, stretched along the axes by Σ and turned again by U, with the ellipse and σ₁u₁, σ₂u₂ drawn on top">
</p>

<p align="center"><sub>The SVD of a 2×2 matrix, step by step. Drawn and animated in Splinx.</sub></p>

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

Each clip links to its page in the docs.

<table>
<tr>
<td width="33%"><a href="https://splinx-docs.vercel.app/docs/guide/animation/equation-steps"><img src="docs/images/readme/equation-steps.webp" width="100%" alt="An equation step: the series 1 + 1/4 + 1/9 + … slides out of the expansion of sin πx / πx and lines up under π²/6"></a><br><sub><b>Equation steps.</b> One step of the derivation of ζ(2) = π²/6.</sub></td>
<td width="33%"><a href="https://splinx-docs.vercel.app/docs/guide/mathematics/complex-functions"><img src="docs/images/readme/zeta-domain.webp" width="100%" alt="Domain colouring of the Riemann zeta function with the pole and the zeros marked; the view zooms onto the first zero on the critical line, where every colour meets, and back out"></a><br><sub><b>Complex functions.</b> ζ(s) coloured by phase, zooming onto its first zero.</sub></td>
<td width="33%"><a href="https://splinx-docs.vercel.app/docs/guide/mathematics/flows-and-dynamical-systems"><img src="docs/images/readme/lorenz.webp" width="100%" alt="The Lorenz attractor drawing itself as one thin curve while the view turns round it"></a><br><sub><b>Flows.</b> The Lorenz attractor drawing itself.</sub></td>
</tr>
<tr>
<td><a href="https://splinx-docs.vercel.app/docs/guide/mathematics/linear-maps"><img src="docs/images/readme/eigen.webp" width="100%" alt="The grid leans and stretches under the matrix [[2, 1], [1, 2]]; the two eigenlines stay fixed and the arrows on them only grow, with det and the eigenvalues counted live"></a><br><sub><b>Linear maps.</b> The eigenlines stay put while the grid moves.</sub></td>
<td><a href="https://splinx-docs.vercel.app/docs/guide/mathematics/constructions-and-proofs"><img src="docs/images/readme/euler-line.webp" width="100%" alt="A triangle with its circumcircle, nine-point circle and the Euler line through H, G and O; a vertex is dragged and everything follows"></a><br><sub><b>Constructions.</b> Drag a vertex and the Euler line follows.</sub></td>
<td><a href="https://splinx-docs.vercel.app/docs/python/three/three-video#turntable"><img src="docs/images/readme/raytraced-turntable.webp" width="100%" alt="A turntable of five ray-traced balls on a sandstone slab: stone, wood, hammered copper, clear glass and chrome"></a><br><sub><b>Ray tracing.</b> Five materials on a turntable, ray traced on the GPU.</sub></td>
</tr>
<tr>
<td><a href="https://splinx-docs.vercel.app/docs/guide/3d/import-from-blender"><img src="docs/images/readme/still-life-slider.webp" width="100%" alt="A divider sweeps across a still life with an orrery, a nautilus and a glass Klein bottle: the Blender Cycles render on the left, the same file imported and ray traced in Splinx on the right"></a><br><sub><b>Blender import.</b> Cycles on the left, the same file ray traced in Splinx on the right.</sub></td>
<td><a href="https://splinx-docs.vercel.app/docs/guide/3d/import-from-blender"><img src="docs/images/readme/orrery-gears.webp" width="100%" alt="The imported orrery: one keyed crank turns the gear train and every arm and planet follows, with the gear ratios typeset beside it"></a><br><sub><b>Driven by its gears.</b> One keyed number turns the imported orrery.</sub></td>
<td><a href="https://splinx-docs.vercel.app/docs/guide/3d/desk-scene"><img src="docs/images/readme/desk-hologram.webp" width="100%" alt="A desk by a window at night: points leave the screen of a laptop running Splinx and form the Riemann zeta function above the desk"></a><br><sub><b>Desk scene.</b> Modelled and rendered in Blender; the screen and the points are ζ from Splinx.</sub></td>
</tr>
</table>

More pictures and the longer feature notes are in [docs/showcase.md](docs/showcase.md).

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

Then:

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
LaTeX, ffmpeg for video, node for the Agent panel), Fedora packages and the tests. The
[documentation](https://splinx-docs.vercel.app/docs) has the guide, the Python reference and every command.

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

## ▶ Drive it from outside

Every menu item, tool and panel action is a command with an id and parameters. The same commands are
reachable from all of these:

```text
 PYTHON     from splinx import draw as sx       figures, animations, slides
 SCRIPT     the Script panel runs that Python against the open canvas
 CONTROL    splinx --control 7979               JSON lines on 127.0.0.1
 HEADLESS   splinx-cli serve --stdio            the engine without a window
 MCP        splinx-cli mcp                      every command as an MCP tool
 BATCH      splinx-cli run --in fig.splinx --cmd ... --export fig.pdf
```

The details are in [docs/control-protocol.md](docs/control-protocol.md) and [docs/mcp.md](docs/mcp.md).

## ▶ Read more

- [Documentation](https://splinx-docs.vercel.app/docs): the guide, the Python reference and every command
  with an example.
- [Tutorials](https://splinx-docs.vercel.app/docs/tutorials): a paper figure, a lecture deck and a full
  explainer video, start to finish.
- [Showcase](docs/showcase.md): animations from my talks, the maths pack, 3D and ray tracing, slides and decks,
  and the automation interfaces.
- [ROADMAP.md](ROADMAP.md): what works and what's next.
- [CONTRIBUTING.md](CONTRIBUTING.md): how to build, test and send a PR. Small PRs are best.

## ▶ Licence

MIT, see [LICENSE-MIT](LICENSE-MIT). Bundled fonts, icons and models keep their own open licences, listed in
[ASSETS.md](ASSETS.md) and [NOTICE](NOTICE).

Splinx began as a fork of [VectorCraft](https://github.com/storytold/vectorcraft) (MIT) and adapts some features
from it.

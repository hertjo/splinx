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

The docs have a page for each:
[equation steps](https://splinx-docs.vercel.app/docs/guide/animation/equation-steps),
[complex functions](https://splinx-docs.vercel.app/docs/guide/mathematics/complex-functions),
[linear maps](https://splinx-docs.vercel.app/docs/guide/mathematics/linear-maps),
[constructions and proofs](https://splinx-docs.vercel.app/docs/guide/mathematics/constructions-and-proofs),
[flows](https://splinx-docs.vercel.app/docs/guide/mathematics/flows-and-dynamical-systems),
[keyframes](https://splinx-docs.vercel.app/docs/guide/animation/timeline) and
[expressions](https://splinx-docs.vercel.app/docs/guide/animation/expressions),
[ray tracing](https://splinx-docs.vercel.app/docs/guide/3d/ray-tracing),
[Blender import](https://splinx-docs.vercel.app/docs/guide/3d/import-from-blender),
[narration](https://splinx-docs.vercel.app/docs/guide/explainer-video/narration) and
[captions](https://splinx-docs.vercel.app/docs/guide/explainer-video/captions),
[Python](https://splinx-docs.vercel.app/docs/python),
[MCP](https://splinx-docs.vercel.app/docs/automate/mcp).

<p align="center">
  <img src="docs-site/public/media/automate-script-panel.webp" width="270" alt="The Script panel: a Python script with sliders for its parameters, and the Lissajous curve it draws">
  <img src="docs-site/public/media/guide-explainer-video-narration-panel.webp" width="270" alt="The Narration panel: three narration lines pinned to segments of the timeline, with their audio tracks">
  <img src="docs-site/public/media/get-started-tour.webp" width="270" alt="A results plot with confidence bands open in Splinx">
</p>

## ▶ Press start

Download the app for macOS, Windows or Linux from
[Releases](https://github.com/hertjo/splinx/releases). The macOS build isn't notarized yet, so the first
start needs **System Settings › Privacy & Security › Open Anyway**. [SETUP.md](SETUP.md) has the details
and the optional tools (uv for Python, tectonic for LaTeX, ffmpeg for video).

Or build it. You need [Rust](https://rustup.rs):

```sh
cargo run --release -p splinx            # the app
cargo build --release -p splinx-cli      # the headless engine Python uses
```

```text
 ⌘⇧/           search every command
 ⌘↩            run the script in the Script panel
 ⌘E            open the Agent panel
 F5            present the deck or the animation
 DOUBLE-CLICK  edit an equation in place
```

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

Run it from the repo with `cd clients/python && uv run --no-project --with numpy --with pillow python
examples/readme_rose.py`. It finds `splinx-cli` in `target/` by itself. Run the same script in the app's
Script panel and the figure shows up on the canvas, where you can keep editing it by hand.

<p align="center">
  <img src="docs/images/readme-python-rose.png" width="300" alt="A Maurer rose: the rose r = sin 6θ walked in steps of 71 degrees, with its formula typeset underneath">
</p>

## ▶ Drive it from outside

Every menu item, tool and panel action is a command with an id and parameters. That makes the same commands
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
It runs on macOS, Windows, Linux and in the browser.

## ▶ Read more

- [Documentation](https://splinx-docs.vercel.app/docs): the guide, the Python reference and every command
  with an example.
- [Tutorials](https://splinx-docs.vercel.app/docs/tutorials): a paper figure, a lecture deck and a full
  explainer video, start to finish.
- [More pictures and feature notes](docs/showcase.md): animations from my talks, the maths pack, 3D and
  ray tracing, slides and decks, and the automation interfaces.
- [ROADMAP.md](ROADMAP.md): what works and what's next.
- [CONTRIBUTING.md](CONTRIBUTING.md): how to build, test and send a PR. Small PRs are best.

## ▶ Licence

MIT, see [LICENSE-MIT](LICENSE-MIT). Bundled fonts, icons and models keep their own open licences, listed in
[ASSETS.md](ASSETS.md) and [NOTICE](NOTICE).

Splinx began as a fork of [VectorCraft](https://github.com/storytold/vectorcraft) (MIT) and adapts some features
from it.

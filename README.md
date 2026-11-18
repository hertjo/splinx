<p><a href="docs/images/readme-banner.svg"><img src="docs/images/readme-banner.png" alt="Splinx banner: Hopf fibers, a cobordism with a heat field, an Enneper surface and the trefoil T(2,3), with their formulas" width="100%"></a></p>

<p align="center"><b>A vector illustration app for mathematical figures, written in Rust.</b><br>
Draw by hand, script it from Python, or drive it from an agent: one engine, vector PDFs out.</p>

<p align="center">
<a href="https://splinx-docs.vercel.app/docs"><img src="docs/images/readme-docs-button.png" alt="Read the documentation at splinx-docs.vercel.app" width="384"></a>
</p>

<p align="center">
<a href="https://splinx-docs.vercel.app/docs"><b>Documentation</b></a> &nbsp; / &nbsp;
<a href="https://splinx-docs.vercel.app/docs/tutorials">Tutorials</a> &nbsp; / &nbsp;
<a href="SETUP.md">Setup</a> &nbsp; / &nbsp;
<a href="#quick-start">Build from source</a> &nbsp; / &nbsp;
<a href="#figures-from-python">Python</a> &nbsp; / &nbsp;
<a href="#the-math-pack">Math</a> &nbsp; / &nbsp;
<a href="#from-my-talks">Talks</a> &nbsp; / &nbsp;
<a href="#status">Status</a>
</p>

<p><img src="docs/images/splinx-build.webp" alt="The Splinx logo being drawn" width="100%"></p>

<table>
<tr>
<td width="33%" valign="top"><h3>Draw by hand</h3><p>Pen, Direct Selection, Pathfinder, Appearance, Layers and live effects.</p><a href="#in-the-app">In the app</a></td>
<td width="34%" valign="top"><h3>Figures from Python</h3><p>Plots, charts, 3D surfaces and LaTeX labels, exported as vector PDFs.</p><a href="#figures-from-python">Drawing API and examples</a></td>
<td width="33%" valign="top"><h3>Automate</h3><p>Every tool and menu item is a command. Run it through JSON, MCP or a headless engine.</p><a href="#automation">Control channels</a></td>
</tr>
</table>

<details>
<summary>About the engine and supported platforms</summary>

- Desktop vector editor (Pen, Direct Selection, Pathfinder, Appearance, Layers, live effects).
- Every menu item and tool is a command; every command can be sent over the JSON control channel.
- A headless engine (`splinx-cli serve`) renders without a window.
- [`clients/python`](clients/python): the figure package (`from splinx import draw as sx`) for papers, slides and
  animations.
- Runs on macOS, Windows and Linux.

</details>

## Packs

<p align="center"><img src="docs/images/readme-packs.webp" alt="One animated tile per pack: Core, Animation, Plots, Geometry, 3D and Materials (four ray-traced Klein bottles in chrome, hammered copper, oak and lavender, water poured over the oak one as the tray turns), Computer science, Physics, Chemistry and Protein structures" width="100%"></p>

## From my talks

Animations from my lecture and seminar slides, and a few other figures, each rendered with Splinx from a Python script.

<table>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/alexander-horned-sphere.webp" alt="The Alexander horned sphere growing its clasps while the camera zooms in" width="100%">
  <p><b>The Alexander horned sphere</b><br><sub>recursive clasps under a key-framed camera (<code>sx.Scene3D</code>, <code>sx.camera_path</code>, <code>S.surface</code>; <a href="clients/python/examples/alexander.py">alexander.py</a>)</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/network-forward-pass.webp" alt="A 784–128–10 network classifying three handwritten digits" width="100%">
  <p><b>A neural network at work</b><br><sub>a trained 784–128–10 network classifies three handwritten digits</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/fig-fourier-portrait.webp" alt="A profile portrait drawn by 1,601 rotating Fourier vectors" width="100%">
  <p><b>A Fourier portrait</b><br><sub>a profile drawn by 1,601 rotating vectors (<code>sx.TracedPath</code>, <code>sx.Transform</code>, <code>sx.CameraMove</code>; <a href="clients/python/examples/fourier_portrait.py">fourier_portrait.py</a>)</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/splat-fly.webp" alt="A cluster fly, a 3D Gaussian Splatting capture of 624,180 splats, turning once round with its hairs, wing veins and compound eyes sharp" width="100%">
  <p><b>A fly in 3D Gaussian splats</b><br><sub>a live splat scene, orbited and re-rendered every frame (<code>sx.splat_scene</code>; <a href="clients/python/examples/three/splat_fly.py">splat_fly.py</a>); cluster fly by <a href="https://danybittel.ch">Dany Bittel</a>, <a href="https://creativecommons.org/licenses/by/4.0/">CC BY 4.0</a></sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/talk-ode-vs-sde-3d.webp" alt="ODE and SDE paths from noise to data in 3D" width="100%">
  <p><b>ODE vs SDE in 3D</b><br><sub>probability-flow paths and SDE paths from the same noise</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/talk-torus-fibration.webp" alt="A torus fibration over a circle" width="100%">
  <p><b>A torus fibration</b><br><sub>the fibre over b sweeps the torus as b goes around the base circle</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/talk-calabi-yau-quintic.webp" alt="A slice of the Calabi–Yau quintic z₁⁵ + z₂⁵ = 1" width="100%">
  <p><b>A Calabi–Yau slice</b><br><sub>z₁⁵ + z₂⁵ = 1, one sheet highlighted</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/talk-flow-matching-field.webp" alt="A flow-matching vector field moving points to three targets" width="100%">
  <p><b>Flow matching</b><br><sub>a vector field carries a point cloud to three targets as t → 1</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/talk-relu-regions.webp" alt="Linear regions of ReLU networks of growing depth" width="100%">
  <p><b>ReLU networks cut the plane</b><br><sub>linear regions of deeper networks, up to 881</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/talk-network-to-blocks.webp" alt="A computation graph of ReLU blocks collapsing into a block diagram" width="100%">
  <p><b>A network of networks</b><br><sub>a graph of ReLU blocks with identity paths collapses into a block diagram</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/talk-bridge-density-3d.webp" alt="A diffusion bridge density in 3D" width="100%">
  <p><b>Diffusion bridge density</b><br><sub>from degraded peaks to the clean data distribution</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/talk-bridge-paths-3d.webp" alt="Bridge paths in space-time" width="100%">
  <p><b>Bridge paths in space-time</b><br><sub>random paths from degraded samples at t = 1 to restored ones at t = 0</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/talk-schrodinger-bridge.webp" alt="Free diffusion and a Schrödinger bridge from two peaks" width="100%">
  <p><b>Schrödinger bridge</b><br><sub>free diffusion vs the most likely paths to an observed distribution</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/talk-langevin.webp" alt="Langevin particles spreading over a density" width="100%">
  <p><b>Langevin dynamics</b><br><sub>particles sample the peaks of a density</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/talk-torus-degeneration.webp" alt="A torus fibre pinching into a node" width="100%">
  <p><b>A degenerating torus</b><br><sub>a vanishing cycle shrinks until the fibre pinches into a node</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/talk-torus-vanishing-paths.webp" alt="Vanishing paths lifting to loops on a punctured torus" width="100%">
  <p><b>Vanishing paths</b><br><sub>three paths to the critical values lift to three loops on a punctured torus</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/talk-duoprism-flow.webp" alt="Streamlines in a projected triangle × triangle duoprism" width="100%">
  <p><b>Flow in a duoprism</b><br><sub>streamlines in a 3D projection of the 4D duoprism triangle × triangle</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/talk-flow-grid.webp" alt="A square grid deformed by the flow of an ODE" width="100%">
  <p><b>The flow of an ODE</b><br><sub>a square grid carried by a swirling vector field</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/talk-eddy-field.webp" alt="Particles in a divergence-free field beside its curl" width="100%">
  <p><b>An eddy field</b><br><sub>particles in a divergence-free field, with its curl</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/talk-burgers-shock.webp" alt="Burgers' equation forming a shock, with characteristics" width="100%">
  <p><b>Burgers' equation</b><br><sub>a smooth bump steepens into a shock, with its characteristics</sub></p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/chem-protein-folding.webp" alt="Protein G B1 folding from a random coil, with contact map, Q and RMSD plots" width="100%">
  <p><b>Protein folding</b><br><sub>protein G B1 (1PGA) folds from a random coil in a Gō model (<code>chem.protein</code>, <code>chem.fold</code>, <code>chem.FoldClock</code>, <code>chem.contact_map</code>; <a href="clients/python/examples/chem/protein_folding.py">protein_folding.py</a>)</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/chem-diels-alder-world.webp" alt="The Diels–Alder scheme unfolding into 3D, with the reaction firing across a field of molecules" width="100%">
  <p><b>Diels–Alder in 3D</b><br><sub>the 2D scheme unfolds into a 3D scene where the reaction repeats (<code>chem.reaction3d</code>, <code>chem.World</code>, <code>World.add_reaction</code>; <a href="clients/python/examples/chem/diels_alder_world_reactions.py">diels_alder_world_reactions.py</a>)</sub></p>
</td>
</tr>
</table>

## The math pack

<p align="center"><img src="docs/images/readme-math.webp" alt="Five math pack panels: a Riemann sphere with a Möbius flow, a conformal grid, a torus coloured by Gaussian curvature, a pullback grid of a fold map, and flow matching to eight Gaussians" width="100%"></p>

`import splinx.math as sm` (also `sx.math`):

- **Functions and calculus:** `sm.fplot`, `sm.Tangent`, `sm.TaylorSeries`, `sm.EpsilonDelta`, `sm.Accumulation`.
- **Linear algebra:** `sm.Matrix`, `sm.LinearMap`, `sm.LinearSpace3D`, `sm.MatMul`, `sm.Determinant`,
  `sm.EigenDecomposition`, `sm.SVD`.
- **Complex analysis:** `sm.ConformalGrid`, `sm.domain_color`, `sm.RiemannSphere`, `sm.LiftToSphere`,
  `sm.MobiusFlow`, `sm.ContourIntegral`.
- **Dynamics, chaos, fractals:** `sm.fractal` (the Mandelbrot set and Julia sets, deep zooms with `sm.zoom_width`),
  `sm.bifurcation`, `sm.Cobweb`, `sm.trajectories` with `sm.attractor_trails` (Lorenz, Rössler, Thomas, Aizawa),
  `sm.ifs`.
- **Dynamic geometry:** `sm.Construction`: free points (numbers, `sx.Value`s, functions) and everything built from
  them (intersections, feet, bisectors, circumcircles, angles with live readouts) follow as they move.
- **Groups and symmetry:** `sm.Dihedral` (elements, Cayley table, motions), `sm.cayley_graph`, the five
  `sm.PLATONIC` solids with `sm.rotation_axes` and `sm.draw_polyhedron`, `sm.wallpaper` patterns.
- **Curves:** `sm.SpaceCurve` (Frenet frame, curvature, torsion; `sm.frenet_arrows`), `sm.osculating_circle`,
  `sm.evolute`, `sm.involute`, `sm.geodesic` on any parametrised surface.
- **Meshes:** `sm.load_mesh` (OBJ, PLY) and `sm.stanford_bunny`; discrete Gaussian and mean curvature, principal
  directions, `sm.gauss_bonnet`, `sm.developability` with `sm.developable_flow`, and `sm.papercraft`: cut a mesh
  along its creases into pieces that flatten with little stretch, packed on a cutting sheet; `sm.draw_mesh`, and
  `sx.model((V, F, colors), …, render="raytraced")` to ray trace a mesh coloured per vertex (a curvature map in
  marble).
- **Number theory:** `sm.primes`, prime spirals (`sm.ulam`, `sm.sacks`, `sm.polar_spiral`), `sm.times_table`,
  `sm.zeta` and `sm.zeta_zeros`, `sm.gaussian_primes`, `sm.euclid_squares`.
- **`splinx.math.manifold`:** `PullbackGrid`, `Chart` / `Atlas`, `ParamSurface`, `gauss_curvature`,
  `total_curvature`, `FormTransport`, `line_integral`, `Planimeter`.
- **`splinx.math.prob`:** `GMM`, `density`, `ot_exact`, `sinkhorn`, `Diffusion`, `ReverseSDE`, `SchrodingerBridge`,
  `FlowMatching`, `FlowPaths`.

The panels above: [`examples/readme_math.py`](clients/python/examples/readme_math.py); more in
[`examples/math`](clients/python/examples/math).

## Figures from Python

<p><a href="docs/images/splinx-scripting.mp4"><img src="docs/images/splinx-scripting.webp" alt="The Script panel: a script is typed, Run records it on the timeline, and the animation plays on the canvas" width="100%"></a></p>

<details>
<summary><b>The script from the video</b></summary>

```python
from splinx import draw as sx
import splinx.math as sm

W, H = 480, 300
t = sm.math_theme()
f = lambda z: (z**2 - 1) / (z**2 + 1)

# the plane, coloured by the phase of f
R = sm.RiemannSphere(0, 0, W, H, f=f,
        az=-90, el=90, lift=0.0, unit=105,
        plane_extent=1.35, modulus="lines")
flow = sm.MobiusFlow(R, a=-1, b=1, n=140)

sx.background(t.bg)
sx.add(R)
sx.wait(0.4)
sx.play(R.turn(az=-60, el=24), duration=1.6)
# every point rises along its ray from N
sx.play(sm.LiftToSphere(R), duration=2.6)
sx.add(flow)
sx.play(flow.run(3), R.turn(az=30, el=18),
        duration=5.0, ease="linear")
sx.Anim("riemann", W, H, fps=24).preview()
```

</details>

- `.preview()` records into the Script panel's timeline when run from the app; `.mp4()`, `.frames()` (vector PDF
  frames) and `.web()` (web player) write files from plain Python.
- `sx.frames(..., workers=N)` renders frames in parallel on the headless engine, one batched request per frame.
- `sx.tex` typesets real LaTeX (tectonic, cached) as outlines, so the PDFs need no fonts.
- `sx.finish("film" | "glow" | "dream" | "noir" | …)` adds a finish pass to every frame: grading, a filmic tone curve,
  bloom, lens fringing, vignette and film grain, drawn by the app so the canvas and the video look the same
  ([`finish_looks.py`](clients/python/examples/anim/finish_looks.py)). `S.depth_of_field(focus=…)` blurs a 3D scene by
  depth (rack focus), and `sx.Anim(..., motion_blur=0.5)` smears fast moves in exports as a film shutter does
  ([`lens_effects.py`](clients/python/examples/anim/lens_effects.py)).
- `@sx.cached` keeps a slow setup (a simulation, a flow) between runs; `sx.Scene3D` rasterises natively, with
  materials lit by lights that follow the camera (ceramic, metal, glass, paper, glow…), soft floor shadows and
  ambient occlusion ([`scene_lighting.py`](clients/python/examples/three/scene_lighting.py)).
- Geometry processing, computed on real meshes (`sm.gp`): the cotan Laplacian, gradient and divergence, sparse
  solves and eigenmodes (native sparse Cholesky and Lanczos in `splinx-cli`, numpy otherwise), and geodesic
  distance by the heat method on the Stanford bunny in a fraction of a second
  ([`heat_geodesics.py`](clients/python/examples/gp/heat_geodesics.py)); conformalized mean curvature flow relaxes the
  bunny into a sphere and carries a checkerboard back conformally
  ([`curvature_flow.py`](clients/python/examples/gp/curvature_flow.py)); 400 manifold harmonics rebuild it from low
  frequencies up ([`manifold_harmonics.py`](clients/python/examples/gp/manifold_harmonics.py)), the whole bunny
  flattens onto the plane with its angles kept
  ([`conformal_flatten.py`](clients/python/examples/gp/conformal_flatten.py)), and the smoothest vector and cross
  fields flow over it as streamlines, their singularities adding up to its Euler characteristic
  ([`direction_fields.py`](clients/python/examples/gp/direction_fields.py)). All of it at once: a cross field and
  geodesic bands ride the bunny into a sphere and onto the plane and back, the crosses square all the way
  ([`grand_tour.py`](clients/python/examples/gp/grand_tour.py)).
- Declarative diagrams in the manner of Penrose: `sx.Penrose` takes shapes with free parameters, the relations
  that must hold (`contains`, `disjoint`, `touching`…) and what to aim for (`near`, `centerArrow`…); an optimiser
  with exact gradients finds the layout, other seeds give other valid ones, and the settling and the glides between
  layouts keep every constraint ([`penrose_basics.py`](clients/python/examples/diagram/penrose_basics.py)).
  `sx.penrose(domain, substance, style)` runs Penrose's own three languages
  ([`penrose_trio.py`](clients/python/examples/diagram/penrose_trio.py)), and bundled domains (sets, graphs, linear
  algebra, geometry) need only the Substance: `sx.penrose("graphs", "Node a, b\nEdge(a, b)")`
  ([`penrose_domains.py`](clients/python/examples/diagram/penrose_domains.py)). Paths on other shapes' points
  (a face on its vertices), Penrose's arcs, splines, angle and right-angle marks and triangle centres draw a
  discrete differential geometry figure such as the cotan formula
  ([`penrose_cotan.py`](clients/python/examples/diagram/penrose_cotan.py)); indexed Substances and collections draw a
  simplicial complex's star and link ([`penrose_star_link.py`](clients/python/examples/diagram/penrose_star_link.py)),
  and Penrose's camera puts points in space, as a tetrahedron the view turns around
  ([`penrose_tetrahedron.py`](clients/python/examples/diagram/penrose_tetrahedron.py)); curve functions give a point's
  tangent, normal and osculating circle gliding along a curve, and a polygon's turning angles
  ([`penrose_curvature.py`](clients/python/examples/diagram/penrose_curvature.py)); geometric queries (signed
  distance, closest points, rays) draw walk on spheres
  ([`penrose_walk_on_spheres.py`](clients/python/examples/diagram/penrose_walk_on_spheres.py)); groups clip a grid to
  a region ([`penrose_stokes.py`](clients/python/examples/diagram/penrose_stokes.py)). Bundled domains for discrete
  differential geometry (simplicial complexes, triangle meshes, exterior algebra) need only a Substance
  ([`penrose_ddg_domains.py`](clients/python/examples/diagram/penrose_ddg_domains.py)), and ten figures of a DDG
  course are redrawn and animated in [`examples/diagram/crane/`](clients/python/examples/diagram/crane/).
- Labels that live in 3D: `S.callout(text, at=(x, y, z))` stays pinned to its point as the camera turns, fades as
  it goes behind the surface and keeps clear of the others; `sx.link(eq, "K", target)` lights a term of an
  equation together with what it means ([`bunny_callouts.py`](clients/python/examples/math/bunny_callouts.py)).
- Morphs across dimensions: `sx.lift` tips a flat diagram up into 3D, `sm.unfold` folds a mesh out hinge by hinge
  (a polyhedron's net, a papercraft piece), `sm.smoothing_flow` and `sm.match_shape` morph one shape into another,
  and `sx.dissolve` blends pictures ([`morphs_3d.py`](clients/python/examples/anim/morphs_3d.py)).
- Simulations, run once and scrubbed freely: `sx.Gas` (settles into Maxwell–Boltzmann), `sx.Particles`, `sx.Cloth`,
  `sx.NBody`, `sx.DoublePendulum`, `sx.Boids` and `sx.Liquid2D` (native Position Based Fluids with mixing dyes)
  ([`simulations.py`](clients/python/examples/physics/simulations.py)). `sm.unroll` rolls a surface piece flat onto
  its pattern without tearing ([`bunny_unfold.py`](clients/python/examples/math/bunny_unfold.py)).
- Also in the package: `sx.Plot`, charts, `sx.Scene3D` (3D surfaces with hidden lines), `sx.splats`, and SVGs that
  follow a page's light or dark theme.

### Slides

`sx.slide()` marks where a slide begins. One script then gives:

- `a.web(slides=True)`: an offline HTML presentation (arrow keys, presenter remotes, `?slide=3`).
- `a.keyframes()`: a PDF with one page per slide.
- `a.beamer("figs")`: frames and `\janim` calls for a Beamer deck.
- View › Present (F5) in the app.
- Without the app: `python -m splinx slides talk.py --html --pdf --beamer figs`.

`sx.slide(loop=True)` repeats a slide while it is shown. Example:
[`examples/anim/slides.py`](clients/python/examples/anim/slides.py); details in the
[package README](clients/python/README.md#slides-and-presentations).

### Decks

`sx.deck` builds the Beamer deck around those figures:

- `python -m splinx deck new talk --title … --presenter … --logo lab.svg --palette infer`: a Beamer project with
  the `beamerthemesplinx.sty` theme and a sample animation.
- `python -m splinx deck build talk`: the PDF, a handout, a web deck and a single offline HTML file.
- `python -m splinx deck palette --brand … --colors …`: a palette from brand colours, logos, one colour or a name,
  checked for WCAG contrast.
- `sx.deck.use(...)` applies the palette to figures; `a.web(slides=True, deck="talk")` to HTML presentations.

Details: [package README](clients/python/README.md#decks-palettes).

In the app, File › Open Deck… opens a deck in the Deck view: thumbnails, → / Space to step through, F5 to
present, E to edit the slide's script or LaTeX. Saving rebuilds only the changed slides.

<p align="center"><img src="docs/images/deck-view.png" alt="The Deck view: a thumbnail strip and the slide &quot;Two charts on the sphere&quot;" width="100%"></p>

### Checking a layout without looking at it

`check=True` reports layout problems as text, each with the script line that drew the items:

```
check legend_bug: 3 issues
  overlap: text 'I$^2$SB' and 'conditional diffusion (Pale…' overlap by 4.5 pt (figs.py:42; figs.py:42)
  crossed: text '$f(x)$' is crossed by a line (figs.py:57; line figs.py:51)
  tiny: 7 labels are below 4.5 pt as shown, smallest 3.4 pt: 'I$^2$SB' (figs.py:42)
```

- `sx.check()`: the same report on demand.
- `INCREMENTAL`: skip unchanged animation frames.
- `sx.sheet()`: first, middle and last frame on one PNG.
- `sx.help()`: the whole API on one screen.

Package docs: [`clients/python/README.md`](clients/python/README.md); the scripts behind this README's figures:
[`clients/python/examples`](clients/python/examples).

## In the app

Every tool, panel and menu item is also a command, so scripts and agents reach all of it.

- **Drawing:** Pen, Curvature, Pencil, shapes, Shape Builder, Width tool, brushes, symbols, Perspective Grid.
- **Paint:** swatches, gradients (linear, radial, freeform), Gradient Mesh, Appearance with several fills and
  strokes, transparency and blend modes, live effects (shadows, glows, warps, Roughen, Pathfinder effects).
- **Type:** point, area and path type, character and paragraph styles, threading, OpenType features.
- **Files:** the native `.splinx` format (JSON), SVG, PDF (with PDF/X) and PDF-compatible `.ai`, EPS, DXF,
  EMF/WMF, PSD, PNG/JPEG/WebP/TIFF, Export for Screens, Print and Package.
- **Robustness:** unlimited undo, every entry point rolls back on a bug, fuzzed importers, property-tested file
  round trips.
- **Speed:** multithreaded SIMD rendering off the UI thread; 20,000 shapes in about 27 ms at retina resolution.

### Live equations

LaTeX labels are edited in place (double-click), with errors shown inline, an Edit Equation window with a live
preview, and macros in Equation Settings.

Existing TikZ figures (diagrams, pgfplots, tikz-cd, circuitikz) are imported with File > Import TikZ…: lines and
fills become editable paths, labels become type or live equations, and the code stays with the figure for later edits.

<p align="center"><img src="docs/images/live-equations.webp" alt="Editing LaTeX labels on a Klein bottle figure in Splinx" width="100%"></p>

<details>
<summary><b>Agent panel</b></summary>

Chat with a coding agent beside the canvas (⌘E or Window › Agent): Claude Code or Codex through their Agent Client
Protocol adapters, or any ACP command, with their own logins. The agent reads the document and, after you approve
each change, edits it live through Splinx's own MCP tools. Answers render as Markdown with typeset math and
coloured code, tool calls show as cards with diffs, `!command` runs a shell command in a terminal block, and past
chats are kept. Details: [docs/development.md › Agent panel](docs/development.md#agent-panel).

Talk instead of typing: hold ⌥ Space (or the mic button) and what you say goes in as a message, transcribed on your
own computer by Whisper (a model downloaded once, on the GPU on a Mac), by Wispr Flow (its Voice API, or the Wispr
Flow app typing into the box), OpenAI or ElevenLabs. With Speak Replies on, answers are read aloud sentence by
sentence as they stream in, in the computer's voice or OpenAI's or ElevenLabs', without the code, tables or maths;
talking again stops it. Voice Settings sets the engines, voice, speed and keys (`agent.voice.*` for scripts and MCP).

The recording (sped up where nothing happens) opens on a phase portrait drawn by a script: the agent explains it with
typeset formulas, `!ls` runs beside the chat, then it tags the moving zeros in the script and, after a question card,
writes and runs a new animation of the argument principle.

<p align="center"><a href="docs/images/agent-panel.mp4"><img src="docs/images/agent-panel.webp" alt="The Agent panel beside an animated phase portrait, sped up where nothing happens: asked with an @script chip why the colours swirl, the agent answers in three bullets with typeset formulas; a !ls command runs in a terminal block; asked to tag the zeros and the pole and slow the swirl, it edits the script with approval cards, fixes its own failed attempts, reruns it and checks the animation; asked for a new animation of the argument principle, it asks three questions in a card, the recommended answers are picked, and it writes and runs a script whose contour swallows the zeros one by one while the counter of the winding number climbs to 4 and drops to 3 at the pole" width="100%"></a></p>

</details>

<details>
<summary><b>Click to source</b></summary>

Clicking a shape on the canvas highlights the script lines that drew it; moving the cursor through the code outlines
the shapes each line drew.

<p align="center"><img src="docs/images/click-to-source.webp" alt="Clicking shapes of a Maurer rose highlights the script lines that drew them" width="100%"></p>

</details>

<details>
<summary><b>Image Trace</b></summary>

Image Trace turns photos and flat artwork into vector paths. Shown: the `Whiteboard and Scan` and `16 Colors`
presets.

<p align="center"><img src="docs/images/trace-whiteboard.png" alt="A whiteboard photo and its Image Trace result, with a zoomed detail" width="100%"></p>

<p align="center"><img src="docs/images/trace-landscape.png" alt="A flat-colour landscape and its Image Trace result, with a zoomed detail" width="100%"></p>

</details>

<details>
<summary><b>3D and Materials</b></summary>

<p><a href="docs/images/splinx-3d-materials.mp4"><img src="docs/images/splinx-3d-materials.webp" alt="A 3D scene in Splinx: the word Splinx over a rounded panel, turned and relit with the mouse, then glass, a wobbling jelly and water that melts and splashes into the panel" width="100%"></a></p>

- Effect › 3D and Materials: `threeD.extrude` (bevels), `threeD.revolve`, `threeD.inflate`, `threeD.rotate`, and `threeD.scene` on a group (one camera and lights for all its solids, soft cast shadows).
- Window › 3D and Materials, and on the canvas: an orbit puck and a light bulb to drag; light presets (`lights`: standard, studio, soft, dramatic).
- Materials: plastic, matte, metal, glass, jelly (`dropHeight`: a mass-spring wobble) and water (`material: "water"`, a particle simulation kept inside a `box` outline). Everything stays vector.
<p><img src="docs/images/material-presets.webp" alt="The 21 material presets as ray-traced spheres: chrome, polished gold, brushed steel, hammered copper, aged bronze, clear glass, frosted glass, crystal, water, glossy and satin plastic, rubber, glazed ceramic, oak, walnut, marble, jade, wax, stone, neon and a warm lamp" width="100%"></p>

- Material presets: chrome, gold, brushed steel, hammered copper, clear and frosted glass, crystal, water, plastics, rubber, ceramic, oak, walnut, marble, jade, wax, stone, neon (3D panel › Preset, `threeD.applyMaterial`, `preset="hammered-copper"` in Python).
- Booleans on solids, live: union, subtract (holes, slots, notches) and intersect. Select two or more solids and pick Union, Subtract or Intersect in the 3D panel, or switch a scene's Combine tabs (`threeD.boolean`, `sx.three.union`, `sx.three.subtract`, `sx.three.intersect`). The solids stay editable and the result follows them, drawn as vector art, ray traced and exported.
- File › Export › Export 3D… (or the panel's Export 3D…, `threeD.export`, `sx.export_3d`): solids and scenes as glTF (`.glb`, `.gltf`) or OBJ with materials, for Blender, game engines and the web.
- Line drawings of solids: Render › Wireframe draws a solid or scene as the edges of its faces, live (all edges, or the outline: silhouettes and creases), with hidden edges shown, dashed or left out; Object › Expand as Wireframes (`threeD.expandWireframes`, `sx.expand_wireframes`) turns it into plain paths with the hidden parts found exactly, for vector figures of polyhedra, cylinders and cones.
- Map Art: a symbol or flat art printed onto a solid's faces (3D panel › Map Art, `threeD.mapArt`, `Solid.map_art`): on the front or back cap, an extrusion's walls, or wrapped round a revolve's side, foreshortened, lit and hidden with the faces.
- Shadows behind the solid or on the floor below it (`shadowPosition`), with Distance, Bounds and the light's Softness.

</details>

<details>
<summary><b>Ray tracing</b></summary>

<p><a href="docs/images/splinx-raytracing.mp4"><img src="docs/images/splinx-raytracing.webp" alt="An animated explainer: a still life is built in Splinx from flat shapes (a rectangle, the profiles of a carafe and a tumbler, a half circle), revolved and extruded into solids, given glass, water and gold, and ray traced from a noisy first sample to the finished picture; then, in 3D views with zoom-ins, rays leave the eye through a pixel grid, one meets the gold ball and its normal appears, nested boxes narrow the search, a light's disc casts a soft shadow, scattering lobes rise over the hit point as the rendering equation turns into its Monte Carlo estimate, a ray bends from glass straight into water, photons through a glass ball gather into a caustic, the render sharpens as the noise falls with the square root of the samples, the denoiser's taps spread over a zoomed patch and stop at an edge, and water particles poured into a cup become a smooth surface that is ray traced into the carafe; every equation has a key saying what each symbol means" width="100%"></a></p>

<p><img src="docs/images/raytraced-still-life.webp" alt="A ray-traced still life: a hollow glass carafe of water, a tumbler of water, a gold sphere and a white ceramic bunny on a stone table against a pale wall, the glasses casting soft shadows with bright caustics inside them" width="100%"></p>

<p><img src="docs/images/raytracing-environments.webp" alt="Four balls (chrome, glass, white and gold) on a table, lit by each environment: a photo studio's softboxes, a low sunset sun in an orange sky, a clear day's high sun and blue sky, an even overcast sky, and a moonlit night with a city glow, each reflected in the chrome and gold; and five balls with surface detail: polished steel, brushed steel, hammered copper, wood with growth rings and grainy stone" width="100%"></p>

<p><img src="docs/images/raytracing-materials.webp" alt="Six ray-traced materials and lens effects: glass balls frosted from clear to 85 % rough in front of coloured stripes; wax, jade and a marble bunny scattering light under the surface; a glowing lamp and a neon tube lighting a dark room with a glass and a gold ball and a bunny; a prism and a cut gem splitting light into a rainbow caustic; a row of balls with only the middle one sharp, the rest blurred by depth of field; and fog with beams of light falling between pillars" width="100%"></p>

<p><a href="docs/images/raytracing-turntable.mp4"><img src="docs/images/raytracing-turntable.webp" alt="A turntable video: five balls on a sandstone slab, grainy stone, wood with growth rings, hammered copper, clear glass and chrome, turning once round under a studio surrounding, the glass bending the slab and its neighbours, the chrome and copper reflecting them" width="100%"></a></p>

<p><img src="docs/images/raytracing-smoke-fog.webp" alt="Smoke and fog in two glass cases on a glossy black floor in a dark studio, lit by one hard light from the side: on the left a plume of smoke rises from a black vent in the case's floor, billowing and tearing as it climbs; on the right fog fills its case, rolling, thicker in places; both glow faintly and reflect in the floor" width="100%"></p>

- Any 3D solid or scene renders ray traced (`render: "raytraced"`, or 3D and Materials › Render), with soft shadows, reflections, `maps` as textures, and shadows on the page.
- Glass and water as they are. Water in a glass meets the glass (nested dielectrics). Light focused through glass, water and metal shows as caustics (a photon map). Water can be poured into a scene and simulated in 3D (`pour`, position-based fluids), then traced with the rest.
- Lit by a whole surrounding (`environment`: studio, sunset, day, overcast, night or a 360° `.hdr` photo, importance sampled), and with fine surface detail that catches the light (`detail`: brushed, hammered, wood, stone). Materials can be rough (frosted glass, brushed metal), translucent (wax, jade, skin), glowing (neon, lamps) and dispersive (prisms, a gem's fire).
- Fog and smoke in the air (`fog`): an even haze with light shafts, or smoke whose density varies through space (wisps, a rising plume, low mist) and drifts as `smokeTime` runs; it rises round the solids standing on the floor, or stays inside them (`inside`: smoke in a glass case). Ray marched, the same on the GPU ([`smoke_and_fog.py`](clients/python/examples/three/smoke_and_fog.py)).
- On the canvas it answers a turn at once (adaptive resolution) and sharpens while the view is still, with an edge-aware denoiser. Renders are deterministic, and exports carry them as images at the document's raster effects resolution (on the CPU, the same pixels everywhere; with `SPLINX_GPU_EXPORT=1` headless exports and videos render on the GPU, many times faster).
- Videos: File › Render 3D Video… renders the page with its 3D scenes turning round or their smoke drifting, every frame ray traced on the GPU at up to 4K, into the Timeline and an MP4, with the time left in the status bar. From Python, `splinx.three.turntable(build, W, H)` or `render_video(frame, W, H, seconds)` trace every frame in parallel engines to an MP4, and in the app's Script panel the finished frames fill the Timeline to play and scrub ([`turntable.py`](clients/python/examples/three/turntable.py)).
- From Python: `sx.solids(..., render="raytraced", quality="best", pour={...}, time=t)`. The still life is [`raytracing_still_life.py`](clients/python/examples/three/raytracing_still_life.py), the video [`raytracing_explainer.py`](clients/python/examples/three/raytracing_explainer.py), and the maths, written out, [`docs/3d-raytracing.md`](docs/3d-raytracing.md).

</details>

## Quick start

Installing the app, the tools it uses (which are optional and what for) and building from source:
[**SETUP.md**](SETUP.md).

```sh
cargo run --release -p splinx                     # desktop app
cargo run --release -p splinx -- --control 7979        # with the JSON control channel
cargo build --release -p splinx-cli               # headless server, MCP, batch tools
cargo xtask bundle                               # dist/Splinx.app (macOS)
cargo xtask ci                                   # fmt, clippy, tests, layering, wasm
```

Run the Python figure examples:

```sh
cd clients/python
uv run --no-project --with numpy --with pillow python examples/readme_figures.py
```

The Python package finds `splinx-cli` through `$SPLINX_CLI`, the PATH, or this repository's `target/` folder.
LaTeX labels need `tectonic` and `pdftocairo`; MP4 export needs `ffmpeg`. Build options (fonts, graphics
processor) are in [`docs/development.md`](docs/development.md).

**Storage:** Splinx keeps what it can make again (LaTeX labels, molecules, proteins) in the platform's cache folder
(`~/Library/Caches/Splinx`, `%LOCALAPPDATA%\Splinx\cache`, `~/.cache/splinx`; `$SPLINX_CACHE_DIR` moves it).
What it stores where: [`docs/storage.md`](docs/storage.md).

## Automation

| Interface | Usage |
|---|---|
| control channel | `splinx --control 7979`: JSON lines on `127.0.0.1:7979` reach every command, plus screenshots and renders ([`docs/control-protocol.md`](docs/control-protocol.md)) |
| batch | `{"method": "batch", "params": {"calls": [...]}}` runs up to 100,000 calls in one request, each rolled back on its own if it fails |
| appearance on create | shapes take `appearance: {fill, stroke, width, dash, opacity}` in the same call: no selection, no paint state |
| headless server | `splinx-cli serve --stdio` or `--port N`: the engine without a window (0.03 ms per request), one isolated session per connection |
| MCP | `splinx-cli mcp`: the same commands as MCP tools ([`docs/mcp.md`](docs/mcp.md)) |
| batch CLI | `splinx-cli run --in file.splinx --cmd ... --export out.pdf`, `convert`, `info`, `bench`, `perf` |

## Status

In active development. [`ROADMAP.md`](ROADMAP.md) tracks what works, what's missing and what's next. Everyday
vector illustration is close to complete (drawing and path tools, Pathfinder and Shape Builder, paint, gradients,
appearance and transparency, type, files); missing are 3D and Materials in the editor, the raster effect gallery,
Variables, and a pass over every tool's small behaviours.

**Workspace:** `crates/{geom, color, doc, pathops, text, effects, trace, brush, render, svg, pdf, eps, cad,
metafile, format, tools, engine, ui-egui, mcp, testkit}`, `apps/{splinx, splinx-cli, splinx-web}` and
`clients/python`. Contributor rules (clean-room, assets, no panics, quality gates) are in
[`AGENTS.md`](AGENTS.md); every bundled asset is listed with its licence in [`ASSETS.md`](ASSETS.md).

## License

MIT ([LICENSE-MIT](LICENSE-MIT)). Copyright (c) 2026 Johannes Herter. Bundled assets keep their own open licences,
listed in [ASSETS.md](ASSETS.md) and [NOTICE](NOTICE).

Some of Splinx's features are forked and rewritten from [VectorCraft](https://github.com/storytold/vectorcraft) (MIT).

<sub>Adobe and Illustrator are trademarks or registered trademarks of Adobe Inc. Splinx is an independent
project, not affiliated with or endorsed by Adobe Inc.; the names describe the workflow it follows.</sub>

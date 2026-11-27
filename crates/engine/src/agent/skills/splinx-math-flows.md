---
name: splinx-math-flows
description: Native flows in Splinx documents: vector fields typed as text drawn as live phase portraits (even-spaced stream lines coloured by speed, arrows, streaks, nullclines, fixed points classified by the Jacobian, separatrices, trajectories), particles carried by a field, the Lorenz and Rössler attractors in a 3D scene, and nearby trajectories separating on a log scale. Use for ODEs, dynamical systems, chaos, vector fields; numpy-drawn portraits: splinx-math.
---

# Flows

Fields are text: `[u, v]` in x, y, t (plane) or `[u, v, w]` in x, y, z, t (space), `name = …` lines, any other name
a parameter (`damping`). Or `preset`: `pendulum`, `dipole`, `vortex`, `saddle`, `vanDerPol`, `duffing`,
`predatorPrey`; `lorenz` (sigma, rho, beta), `rossler` (a, b, c). RK4 with fixed steps: frames reproduce exactly.

## Phase portrait

`math.field {preset | f, params, x, y, width, height, span?, streaks?, quiver?, eigen?, trajectories: [[x, y]]}` →
`{id, parts, points}`: a clip group with the Vector Field effect; each member draws one piece every frame:
stream lines per speed band (slow violet → fast sky), arrows, dashed nullclines, separatrices, fixed points
(filled stable, open unstable, crossed saddle, dotted centre). Keys: `effect:math.field:/damping` (any
parameter), `/time` (t in f), `/phase` (streaks run: expression `t * 60`), `/draw` (lines grow from seeds);
`effect:math.fieldPart:/draw` on a trajectory member.

## Particles

`math.flow {over: fieldId | preset | f, count: 3000, life: 3, trail: 0.4, seeds: region|grid|ball|points,
size, width, colors, blend: add}`: comets on a rectangle (the field group's window with `over`). `/time` gets the
expression `t`; `rate` scales it. GPU on the canvas, CPU in exports, same frames every time.

## Space

`math.flow3d {preset: lorenz, mode: trajectory|cloud, pair: 1e-5, orbit: 20, rho, count, trail}` → a
`threeD.scene` whose members draw the trajectory up to `/time` (fading tail, depth-sorted pieces) or a cloud of
comets from a small ball. `pair` adds a second trajectory offset by delta; `orbit` turns the camera (deg/s).
Keys: `effect:math.flow3d:/rho`, `/time`; `effect:threeD.scene:/rotateZ`.

`math.separationPlot {preset: lorenz, delta, t1: 30}`: log10 distance between two nearby trajectories against
time, drawn up to `/time`, with the dashed slope e^{λt}.

## Queries

- `math.integrate {f, start, t1, method: rk4|rk45, tol}` → points.
- `math.fixedPoints {f, window, nullclines, separatrices}` → kind, stable, trace, det, `jacobian` (pass it to
  `math.linearPlane {matrix}` to show the linearisation), eigenvalues.
- `math.streamlines {f, window, spacing}` → the evenly spaced lines as polylines.
- `math.separation {preset, delta, t1}` → distances, Lyapunov exponent, doubling time.

## Good pictures

- `spacing` 14–20 pt, 5 bands; `arrowGap` 90–140.
- Show fixed points and nullclines first, then grow trajectories with `draw` over 2–3 s.
- Lorenz: `orbit` 10–20, `trail: 0` for the whole path, a cloud of 1000–2000 with `trail: 0.3`.
- Render a few frames (`anim.renderFrames {from, to}`) and look at them.

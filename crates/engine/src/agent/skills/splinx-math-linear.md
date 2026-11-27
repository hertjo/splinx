---
name: splinx-math-linear
description: Native linear maps in Splinx documents: a plane under a 2×2 matrix (bent grid, basis vectors, unit cell signed by det, eigenlines, SVD ellipse, row view, a probe vector), a 3×3 map in a 3D scene, and any art pushed through a matrix, moving along matrix paths that are Timeline tracks. Use for shears, rotations, eigenvectors, determinants, SVD, composition and inverses; numpy-drawn matrices and factorisations: splinx-math.
---

# Linear maps

Native and keyable: the Linear Map effect (Effect › Mathematics) redraws every frame, in the app and in exports.

## A plane

`math.linearPlane {x, y, width, height, span: 10, matrix: [[a, b], [c, d]], …}` → `{id, parts, matrix}`: a clip
group with the map on it; each piece is a member drawn from the matrix every frame. Default: grid (no holes, thins
where it crowds), faint grid before (`ghost`), î sky and ĵ violet (`basis`, `labels`), unit cell sky while det > 0,
violet below (`cell`), `det` readout. On request: `eigen` (eigenlines, λ labels, the target's eigenvectors),
`svd` (unit circle → ellipse, σ₁u₁, σ₂u₂, v₁, v₂), `rows` (row view: r₁, r₂, lines r · x = k), `probe: [x, y]`
(x, Mx, the column walk), `circle`, `orientation` (an arc that turns the other way once det < 0),
`theme: light`. `parts` maps member names to ids.

## Art and space

- `math.linearMap {ids, matrix, t, …}`: any art through the matrix about its box's centre, curves exact.
- `math.linearSpace {scene?, matrix: 3×3, lattice, cube, eigen}`: lattice, basis arrows, the unit cube's
  parallelepiped and a det readout as lines of a `threeD.scene`, sharing its camera (key `rotateZ` to orbit).

## Motion

- `t` 0…1 runs from the identity along `path`: `auto` (a rotation turns rigidly; shears and stretches go straight;
  polar when straight would pass det 0 or shrink), `linear`, `polar` (rotation by angle, stretch blended), `exp`
  (a flow e^{tL}). Opposite orientations pass det 0 whatever the path.
- Sequences (composition, inverses): `math.linearSequence {id, apply: [A, B], inverse: true, duration, hold,
  equation: true}` sets `matrices` and keys `step` 0 → 1 → 2; `equation` adds a live equation whose steps show
  each matrix in sync. `matrices` gives the sequence directly.
- Keys: `anim.setKey {ids, prop: "effect:math.linearMap:/step", t, value}`; entries `effect:math.linearMap:/a` …
  `/d` for dragging or expressions (`anim.setExpression`).

## Queries

`math.eigen {matrix}` → kind (`distinct`, `defective` = shear, `scalar`, `complex` = rotation-scaling), values,
lines, det, svd, polar, log. `math.matrixPath {to, from, path, t}` → the mode auto chose and why, matrices, det.

## Good pictures

- `span` 8–12 with `grid: 1`; entries ≤ 3 stay readable.
- One idea per step: 1–2 s, `ease: smooth`, hold 0.5 s.
- A linear path from I keeps eigenvectors on their lines: show `eigen` on a shear or symmetric matrix.
- Render a few frames (`anim.renderFrames {from, to}`) and look at them.

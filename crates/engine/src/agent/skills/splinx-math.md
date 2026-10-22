---
name: splinx-math
description: Mathematics figures and animations in Splinx (linear algebra, matrices, row operations, eigenvectors, SVD and other factorisations, warps of the plane, linear maps of 3D space; complex analysis coming). Use when the user mentions matrices, vectors, linear maps, determinants, eigenvalues, bases or a lecture-style math scene.
---

# Mathematics in Splinx

`import splinx.math as sm` (also `sx.math`; never `from splinx import math`). `python_help("math")` prints the
full sheet; call `find_examples(pack="math")` with the request first and adapt the closest example; run with
`script_run`.

## Setup

`t = sm.math_theme()` (dark palette; roles `t.bg`, `t.ink`, `t.sky`, `t.violet`, `t.lilac`;
`sm.math_theme(sky=…)` overrides), `sx.background(t.bg)`, `P = sx.Plot(0, 0, W, H, (-4.8, 4.8), (-2.7, 2.7))`: the
plane's window in data units. End with `sx.Anim(name, W, H, fps=25).preview()`.

## Linear maps of the plane

- `L = sm.LinearMap(P)`, `sx.add(L)`: bent grid (no holes), î sky, ĵ violet, unit cell filled by the sign of det,
  det readout. `sx.play(L.to([[2, 1], [1, 1]]), duration=2.5)`, `L.apply(A)` (composes), `L.reset()`.
- Paths (`mode=`, `sm.MatrixPath`): `"auto"` turns rotations rigidly, stays linear for shears and stretches, and
  goes `"polar"` when the straight path would shrink or pass through det = 0; `"linear"`, `"exp"` force one.
  `sm.LinearPlane(P, M)`: grid alone.
- Eigen: `sm.LinearMap(P, eigen=True)` or `L.show_eigen()` / `L.hide_eigen()` (eigenlines with λ);
  `sm.eigen2(M)` (`.kind`, `.values`, `.vectors`); `sx.add(sm.EigenProbe(L, n=24))`: vectors staying on their line glow.
- `mv = sm.MatVec(L, v, eq=(x, y))`: A v as v₁a₁ + v₂a₂ tip to tail; `for s in mv.steps(): sx.play(s)`.
- `cb = sm.ChangeOfBasis(L, A, B, eq=(x, y))`: `cb.show()`, `cb.steps()` (B, A, B⁻¹), `cb.matrix` = B⁻¹AB.

## 3D

`S = sm.LinearSpace3D(x, y, w, h, M=None, az=-55, el=22)`: lattice, unit cube → parallelepiped, î ĵ k̂;
`S.to(A)`, `S.apply(A)`, `S.reset()`, `S.turn(az=…, el=…)`, `S.show_eigen()`.

## Matrices

- `M = sm.Matrix([[1, 2], [3, 4]], x, y, size=14, brackets="[", aug=None)`, `sx.add(M)`: exact (ints and
  Fractions stay exact; floats show as small fractions). Every change returns its animation; play them in order.
- `M.to(entries)` (ticks), `M.to(entries, path="polar")` (a driven plane never flattens), `M.morph(entries)`
  (glyphs fly), `M.set(i, j, v)`, `M.highlight(i, j)` (None: a whole row or column), `M.unhighlight()`, `M.dim(…)`.
- Row operations, arithmetic shown: `M.swap_rows(i, j)`, `M.scale_row(i, k)`, `M.add_row(dst, src, k)`;
  `for s in M.rref(): sx.play(s)`; `M.inverse()` ([A | I] to A⁻¹), `M.transpose()`.
- `sm.LinearMap(P, M)` follows the Matrix live (a lit column glows its basis vector).
- `AB = sm.MatMul(A, B, x, y)`: row · column, each entry pops in (`AB.steps()`).
- `D = sm.Determinant(A, x, y, method="auto")`: `D.steps()`, `D.value`.

## Factorisations

`F = sm.EigenDecomposition(L, A, x, y)` (A = P D P⁻¹) or `sm.SVD(L, A, x, y, signed=True)` (A = U Σ Vᵀ, circle to
ellipse; `signed=True` keeps U a rotation so no step flattens the plane); `for s in F.steps(): sx.play(s)`.
`sm.Factorization(L, A, [(name, F), …], x, y)` for any product.

complex analysis: see python_help('math')

## Conventions

- Sky = positive (det > 0, λ > 0, orientation kept), violet = negative; î sky, ĵ violet, k̂ lilac.
- Dark palette: `t.bg` background, `t.ink` text, equations through `sx.tex`; never orange.
- One idea per play, `sx.wait` after each; matrices and equations clear of the grid.
- Review: `timeline_contact_sheet` and `check_animation`, then fix.

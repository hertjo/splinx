---
name: splinx-math
description: Mathematics figures and animations in Splinx (linear algebra, matrices, row operations, eigenvectors, SVD and other factorisations, linear maps of plane and space; complex analysis: conformal maps, domain colouring, the Riemann sphere, contour integrals). Use for matrices, vectors, linear maps, determinants, eigenvalues, complex functions, residues or a lecture-style math scene.
---

# Mathematics in Splinx

`import splinx.math as sm` (also `sx.math`; never `from splinx import math`). `python_help("math")` prints the
full sheet; call `find_examples(pack="math")` first and adapt the closest example; run with `script_run`.

## Setup

`t = sm.math_theme()` (roles `t.bg`, `t.ink`, `t.sky`, `t.violet`, `t.lilac`), `sx.background(t.bg)`,
`P = sx.Plot(0, 0, W, H, (-4.8, 4.8), (-2.7, 2.7))`: the plane's window in data units. End with
`sx.Anim(name, W, H, fps=25).preview()`.

## Linear maps

- `L = sm.LinearMap(P)`, `sx.add(L)`: bent grid, î sky, ĵ violet, unit cell filled by the sign of det, det readout.
  `sx.play(L.to([[2, 1], [1, 1]]), duration=2.5)`, `L.apply(A)` (composes), `L.reset()`.
- Paths (`mode=`, `sm.MatrixPath`): `"auto"` turns rotations rigidly, stays linear for shears, and goes `"polar"` rather than pass through
  det = 0; `"linear"`, `"exp"` force one.
- Eigen: `L.show_eigen()` (eigenlines with λ); `sm.eigen2(M)` (`.kind`, `.values`, `.vectors`); `sx.add(sm.EigenProbe(L, n=24))`.
- `sm.MatVec(L, v, eq=(x, y))`: A v tip to tail; `sm.ChangeOfBasis(L, A, B, eq=(x, y))`: B⁻¹AB.
- 3D: `S = sm.LinearSpace3D(x, y, w, h, az=-55, el=22)`: `S.to(A)`, `S.turn(az=…, el=…)`, `S.show_eigen()`.

## Matrices

- `M = sm.Matrix([[1, 2], [3, 4]], x, y, size=14, aug=None)`, `sx.add(M)`: exact (Fractions stay exact). Every
  change returns its animation; play them in order.
- `M.to(entries)`, `M.to(entries, path="polar")` (a driven plane never flattens), `M.morph(entries)`,
  `M.highlight(i, j)` (None: a row or column), `M.unhighlight()`.
- Row operations: `M.swap_rows(i, j)`, `M.scale_row(i, k)`, `M.add_row(dst, src, k)`;
  `for s in M.rref(): sx.play(s)`; `M.inverse()`, `M.transpose()`. `sm.LinearMap(P, M)` follows M live.
- `sm.MatMul(A, B, x, y)` (row · column), `sm.Determinant(A, x, y, method="auto")`: `.steps()`, `D.value`.

## Factorisations

`F = sm.EigenDecomposition(L, A, x, y)` or `sm.SVD(L, A, x, y, signed=True)` (U stays a rotation);
`for s in F.steps(): sx.play(s)`. `sm.Factorization(L, A, [(name, F), …], x, y)` for any product.

## Complex analysis

f takes numpy complex arrays.
- `G = sm.ConformalGrid(P, marks=[0, 1j])`, `sx.play(G.to(lambda z: z**2, path=sm.power_path(2)))`: right-angle
  marks stay square except at critical points; `G.apply(g)`, `sm.ApplyConformal(drawing, f, P)`.
- `sx.add(lambda: sm.domain_color(P, f))`: phase loop sky → lilac → violet → deep with arg 0 = sky, modulus as
  |f| = 2^k lines. Raster for animation; `mode="vector"` or `sm.phase_net(P, f)` for stills.
- `R = sm.RiemannSphere(x, y, w, h, f)`: stereographic from N onto the equatorial plane (0 = S, ∞ = N);
  `sx.play(sm.LiftToSphere(R))`, `R.turn(…)`, `sm.SphereMap`, `sm.stereo`;
  `fl = sm.MobiusFlow(R, kind="loxodromic")`, `sx.add(fl)`, `sx.play(fl.run(3))`.
- `sm.contour_integral(f, γ)`, `sm.residue(f, z0)`, `sm.winding_number(γ, z0)`, `sm.circle_contour(c, r)`;
  `C = sm.ContourIntegral(P, f, γ, panel=Q, poles=[…])`: `C.trace()` ends at 2πi Σ Res.

## Conventions

- Sky = positive (det > 0, λ > 0), violet = negative; î sky, ĵ violet, k̂ lilac. Never orange; equations through `sx.tex`.
- One idea per play, `sx.wait` after each; matrices and equations clear of the grid.
- Review: `timeline_contact_sheet` and `check_animation`, then fix.

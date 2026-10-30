---
name: splinx-math
description: Mathematics figures and animations in Splinx (linear algebra, matrices, row operations, eigenvectors, SVD and other factorisations, linear maps of plane and space; complex analysis: conformal maps, domain colouring, the Riemann sphere, contour integrals; calculus: derivatives, limits, Taylor series, integrals, series, gradients). Use for matrices, linear maps, eigenvalues, complex functions, residues, calculus or a lecture-style math scene; probability, transport and diffusion: splinx-math-prob.
---

# Mathematics in Splinx

`import splinx.math as sm` (also `sx.math`; never `from splinx import math`). `python_help("math")` prints the
full sheet; call `find_examples(pack="math")` first and adapt the closest example; run with `script_run`.

## Setup

`t = sm.math_theme()` (roles `t.bg`, `t.ink`, `t.sky`, `t.violet`, `t.lilac`), `sx.background(t.bg)`,
`P = sx.Plot(0, 0, W, H, (-4.8, 4.8), (-2.7, 2.7))`, the window in data units. End with
`sx.Anim(name, W, H, fps=25).preview()`.

## Linear maps

- `L = sm.LinearMap(P)`, `sx.add(L)`: bent grid, î sky, ĵ violet, unit cell signed by det.
  `sx.play(L.to([[2, 1], [1, 1]]), duration=2.5)`, `L.apply(A)` (composes), `L.reset()`.
- Paths (`mode=`, `sm.MatrixPath`): `"auto"` turns rotations rigidly, keeps shears linear and goes
  `"polar"` rather than pass det = 0.
- Eigen: `L.show_eigen()`; `sm.eigen2(M)`; `sx.add(sm.EigenProbe(L, n=24))`.
- `sm.MatVec(L, v, eq=(x, y))`: A v tip to tail; `sm.ChangeOfBasis(L, A, B, eq=(x, y))`: B⁻¹AB.
- 3D: `S = sm.LinearSpace3D(x, y, w, h, az=-55, el=22)`: `S.to(A)`, `S.turn(az=…)`, `S.show_eigen()`.

## Matrices

- `M = sm.Matrix([[1, 2], [3, 4]], x, y, size=14)`, `sx.add(M)`: exact (Fractions stay exact); every change returns
  its animation. `M.to(entries, path="polar")`, `M.morph(…)`, `M.highlight(i, j)`.
- Rows: `M.swap_rows(i, j)`, `M.scale_row(i, k)`, `M.add_row(dst, src, k)`; `for s in M.rref(): sx.play(s)`;
  `M.inverse()`. `sm.LinearMap(P, M)` follows M live.
- `sm.MatMul(A, B, x, y)`, `sm.Determinant(A, x, y)`: `.steps()`, `D.value`.
- `sm.EigenDecomposition(L, A, x, y)`, `sm.SVD(L, A, x, y, signed=True)`, `sm.Factorization`: `for s in F.steps()`.

## Complex analysis

f takes numpy complex arrays.
- `G = sm.ConformalGrid(P, marks=[0, 1j])`, `sx.play(G.to(lambda z: z**2, path=sm.power_path(2)))`: right-angle
  marks stay square except at critical points.
- `sx.add(lambda: sm.domain_color(P, f))`: arg 0 = sky, |f| = 2^k lines; `mode="vector"` for stills.
- `R = sm.RiemannSphere(x, y, w, h, f)`: stereographic from N onto the equatorial plane (0 = S, ∞ = N);
  `sx.play(sm.LiftToSphere(R))`, `sm.MobiusFlow(R, kind="loxodromic")`.
- `sm.contour_integral(f, γ)`, `sm.residue(f, z0)`, `sm.winding_number(γ, z0)`, `sm.circle_contour(c, r)`;
  `C = sm.ContourIntegral(P, f, γ, poles=[…])`: `C.trace()` ends at 2πi Σ Res.

## Calculus

`python_help("math-calculus")`; f takes numpy arrays.
- `sm.derivative(f, x)`; `tg = sm.Tangent(P, f, x=0, h=1)`: secant to tangent, `tg.approach(h=0)`.
- `ed = sm.EpsilonDelta(P, f, a, eps=0.5)`: `ed.shrink(eps)`; `sx.add(ed, ed.lens((x, y, w, h)))` zooms in.
- `ts = sm.TaylorSeries(P, f, a=0)`, `ts.to(n)`; `sm.PowerSeriesDisc(Q, f, poles=[…], series=ts)`.
- `sm.Accumulation(P, f, panel=Q)`: `.sweep(x)`; `sm.Darboux(P, f, a, b)`: `.refine()`;
  `sm.PartialSums(L, terms)` on a `sx.NumberLine`.
- `sm.level_sets(P, f)`; `sm.GradientFlow(P, f, starts)`, `field=gmm, noise=1` is Langevin on ∇log p;
  `sm.surface_with_levels(S, f)`.

## Dynamics, number theory

`python_help("math-dynamics")`: `sm.fractal(P, "mandelbrot" | "julia")`, `sm.zoom_width`, `sm.bifurcation`,
`sm.Cobweb`, `sm.trajectories` + `sm.attractor_trails`, `sm.ifs`. `python_help("math-number")`: `sm.primes`,
`sm.ulam`, `sm.polar_spiral`, `sm.times_table`, `sm.zeta`, `sm.zeta_zeros`. Constructions and proofs:
`sm.Construction` (`python_help("math-geometry")`). Symmetry: `sm.Dihedral`, `sm.PLATONIC`, `sm.wallpaper`.

## Conventions

- Sky = positive, violet = negative; î sky, ĵ violet, k̂ lilac. Never orange; equations through `sx.tex`.
- One idea per play, `sx.wait` after each; matrices and equations clear of the grid.
- Review: `timeline_contact_sheet` and `check_animation`, then fix.

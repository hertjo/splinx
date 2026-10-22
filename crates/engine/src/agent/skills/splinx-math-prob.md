---
name: splinx-math-prob
description: Probability, optimal transport and diffusion figures and animations in Splinx (Gaussian mixtures, point clouds, densities; exact and entropic transport plans, McCann interpolation, Sinkhorn, Beckmann flows on graphs; simplices, Dirichlet, Fisher–Rao, coarse-to-fine transport; diffusion models, score fields, flow matching, Schrödinger bridges). Use for distributions, couplings, Wasserstein distances, probability simplices or generative-model scenes.
---

# Probability, transport and diffusion in Splinx

`import splinx.math.prob as sp` with `import splinx.math as sm` (theme, setup and conventions: `splinx-math`).
`python_help("math-prob")` and `python_help("math-diffusion")` print the full sheets; call
`find_examples("optimal transport", pack="math")` (or "diffusion", "simplex", "bridge") first and adapt the
closest example in `examples/math/prob/`.

## Measures and densities

- `g = sp.GMM(weights, means, covs)`, `sp.GMM.ring(8, radius=2, std=0.25)`: `g.pdf(X)`, `g.score(X)` (exact),
  `g.sample(n, seed)`. `sp.Cloud(points)`, `sp.Cloud.moons(n, noise, seed)` / `.ring` / `.crescent`.
- `sp.density(P, g, levels=8)`: vector iso-bands (fix `vmax` so colours stay steady); `sp.particles(P, X)`.

## Optimal transport

- `plan = sp.ot_exact(mu, nu)` (exact, `.cost` = W₂², duals `.u .v`), `sp.sinkhorn(mu, nu, eps)`.
- Drawn: `sp.CouplingLines(P, plan)` (`L.grow()`), `sp.McCann(P, plan)` (`mc.to(1)`: displacement interpolation),
  `sp.CouplingMatrix(plan, x, y, w, h)`, `A = sp.SinkhornAnneal(mu, nu)` (`A.to(1)` anneals ε),
  `sp.GaussianBrenier(P, m1, S1, m2, S2)`, `sp.QuantileView(P, x, y)` (1D, area = W₁).
- Graphs: `res = sp.beckmann(G, mu, nu)` on `sp.grid_graph(nx, ny)` (= W₁); `sp.BeckmannFlow(P, res)` (`flow.grow()`),
  `sp.MassPackets(P, res)` (`pk.run(loops)`).

## Simplices

- `T = sp.Ternary(cx, cy, side)`, `sx.add(T)`: `T.bands(f)`, `T.points(p)`; `geometry="fisher_rao"` curves the grid
  along Fisher–Rao geodesics. `sp.Dirichlet(α)`: `.pdf`, `.sample`.
- `sp.Tetrahedron(cx, cy, size, slice=c)` (`tet.sweep(c)`), `sp.ProductSimplex((3, 3), cx, cy, scale)` (square,
  prism, duoprism).
- Coarse-to-fine Beckmann transport: `F = sp.DBTMField((3, 3), a=(5, 1), sigma=0.55)`,
  `sp.CoarseToFine(X, F, n=60)` (`view.run(s)`), `sp.CommitmentPlot(P, F)` (commitment times per level). State only
  what the paper proves.

## Diffusion

Each class keeps its own time convention.
- `sp.Diffusion(gmm, sp.Schedule.vp_linear())` (t = 0 data, t = 1 noise; exact for GMM data):
  `sp.ForwardNoising(P, D)` (`fw.to(1)`), `sp.ReverseSDE(P, D)` and `sp.ProbabilityFlow(P, D)` (same draws of the
  prior; `.run()`), `sp.ScoreField(P, D, t)`.
- `sp.FlowMatching(gmm)` (t = 0 noise, t = 1 data; closed-form velocity), `x0, x1 = sp.ot_pairs(x0, x1)`,
  `sp.RectifiedFlow(x0, x1)` (kernel velocity, approximate; `rf.reflow()`), `sp.FlowPaths(P, paths)` (`view.run()`).
- `sp.SchrodingerBridge(mu, nu)` (entropic OT and Brownian bridges; `sb.to(1)` lowers σ), `sp.I2SBToy(clean_gmm)`
  (clean at 0, degraded at 1; exact posteriors).

## Conventions

- Source / t = 0 sky, target violet; densities on the bg → deep → violet → sky → lilac ramp. Never orange.
- Seeded draws (`seed=`) so frames agree; one idea per play, `sx.wait` after each.
- Review: `timeline_contact_sheet` and `check_animation`, then fix.

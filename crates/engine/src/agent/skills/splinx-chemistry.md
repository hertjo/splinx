---
name: splinx-chemistry
description: Chemistry figures and animations in Splinx (molecules by name, 2D skeletal formulas, 3D ball and stick, 2D to 3D unfolding, reactions, curly-arrow mechanisms, protein cartoons, protein folding). Use when the user mentions molecules, compounds, reactions, mechanisms, proteins, folding or chemical structures.
---

# Chemistry in Splinx

`from splinx import chem`. Molecules in Å, drawings in points. Call `find_examples`
first (e.g. "SN2 mechanism", "protein folding") and adapt the closest example; run with `script_run`.

## Molecules

- `m = chem.molecule("caffeine")`, `chem.molecule(cid=2244)`, `chem.molecule(smiles="CCO")`: bundled, cached,
  else PubChem.
- `chem.draw(m, x, y, size, style="ball-and-stick" | "spacefill" | "sticks" | "wireframe" | "skeletal" |
  "structural", camera=sx.Camera(az, el), highlight=m.select("N"), labels="heavy")`.
- Turning: `sx.play(sx.Camera3D(lambda cam: chem.draw(m, 20, 20, 260, camera=cam), lambda u: sx.orbit(u)),
  duration=6, ease="linear")`.

## 2D → 3D

`U = chem.Unfold(m, x, y, size, ink="#ECE9FF", camera=sx.Camera(-90, 55))`: `sx.add(U.flat)`, `sx.play(U, duration=2.8)`,
then `sx.play(U.orbit(turns=1), duration=4, ease="linear")`; end with `sx.Anim(name, w, h, fps=30).preview()`.

## Reactions and mechanisms

- `rxn = chem.reaction("butadiene + ethylene -> cyclohexene", above="Δ")`; `rxn.draw(x, y, width)` a scheme;
  `sx.add(rxn.before); sx.play(rxn.animate(), duration=5)`: bonds break and form (`ts=True` holds the transition state).
- Curly arrows: `chem.curly(src, dst)` with `r = rxn.reactant(i)`: `r.lone_pair(j)`, `r.bond(i, j)`, `r.atom(j)`;
  `sx.play(c.animate())` draws one in.
- Textbook mechanisms: `chem.textbook("sn2" | "diels-alder" | "acid-base" | "esterification")
  .place(x, y, width, ink="#ECE9FF")`, then `.play(arrows=0.8, hold=1.4, react=5.5, end=1.0)`.
- Into 3D from a scheme: `rxn.unfold()` / `mech.unfold()` / `rxn.product(i).unfold()`.

## In 3D: reactions, worlds, trajectories

- `r = chem.reaction3d(rxn)`: the reaction atom for atom in 3D (`r.positions(u)`, `r.molecule_at(u)`).
- `w = chem.World(background="#08072A")`, `w.add(m, at=(x, y, z))`, `w.draw(0, 0, W, H, eye, t=t)` with
  `chem.Eye` / `chem.eye_path`. `w.add_reaction(r, at=…, period=6, every=…)` repeats a reaction;
  `w.add_trajectory(tr, period=8, bounce=True)` plays a trajectory.
- `tr = chem.trajectory("md.xyz", align=[0, 1, 2])`: `tr.place(x, y, size, camera=…)`, `sx.play(tr, duration=8)`.
- Surfaces and orbitals: `chem.surface(m, "vdw" | "sas" | "density")`, `chem.cube(path).isosurface(level)`,
  `chem.orbital("3d_xy").surface()`, `chem.huckel(m).homo.surface()` (± lobes, energies α + xβ); show with
  `w.add_surface(s, follow=item)` or `s.draw(x, y, size, camera=…)`.
- Proteins: `p = chem.protein("1HSG")` (`p.ligands`, `p.pocket()`, `p.residue("A", 25)`); `p.draw(…)`,
  `sx.play(p.grow(…))`, or `it = w.add(p, color="chain", sticks=p.pocket(), atom_color="palette", highlight=[k],
  highlight_sticks=True, labels=[k], label_atom="tip")` (`it.upto`, `it.positions(q)`).
- Labels in 3D: `w.label(xyz | item, text, residue=k)`; `eye.project(xyz, 0, 0, W, H)`.
- Folding (`sx.help("protein")` has the details): `f = chem.fold(p, frames=600)` (Cα Gō model from a random
  coil, cached; `f.q`, `f.rmsd`, `f.hbonds()`, `f.burial()`, `f.contacts_held()`, `f.contact_flash()`,
  `f.settled()`); `it = w.add(f, color="ss" | "hydropathy", ghost=0.9, hbonds=True, contacts=True, glow=True,
  water=True, lockin=True)` forms as it plays (`it.show(g)`, `it.ghost`, `it.overlay`, `it.tint`;
  `w.add_marks`). Timing: `chem.fold_transition`, `chem.FoldClock`; `chem.FoldFunnel` (3D energy surface);
  `chem.nucleus_colors` / `nucleus_reveal` / `nucleus_strip`. Panels at frame k: `chem.fold_series(f, "q", x, y, w,
  h, k, spans=…)`, `chem.contact_map(f, x, y, size, k, flash=True)`, `chem.fold_landscape`.
- Examples: `protein_pocket.py`, `protein_folding.py`, `folding_funnel.py`, `protein_cartoon.py`.

## Conventions

- Skeletal formulas: carbons as corners, heteroatoms as letters with their H, wedges and hashes for stereo.
- Curly arrows go from electrons (a lone pair or a bond) to where they go; one per electron pair.
- Transition states in brackets with ‡, partial bonds dashed.
- Colours: palette ink on dark backgrounds, 3D atoms `color="palette"`, palette highlights and arrows; never orange.
- Review: `screenshot` for a still; for an animation `timeline_contact_sheet` and `check_animation`, then fix.

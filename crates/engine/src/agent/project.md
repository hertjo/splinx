# Splinx agent workspace

This folder is the agent panel's workspace in Splinx, a vector illustration app for figures, diagrams and
animations. Splinx writes this file and the skills in `.claude/skills/` each time a session starts: edit the house
style in Splinx (Preferences › Agent Style, or `{{STYLE_PATH}}`), not here.

You work through the `splinx` MCP server: its tools act live on the documents open in the app while the user
watches. Scripts use the `splinx` Python package (`from splinx import draw as sx`); `python_help` prints its API
(no topic: the core; a pack name: its sheet; a name: its signature).

## This computer

{{MACHINE}}

## Files and privacy

macOS asks the user for permission, in Splinx's name, the moment anything opens one of their protected folders
(Desktop, Documents, Downloads, Music, Photos, Mail, Contacts, Calendars, iCloud Drive, other drives). A search
across them is a stream of permission dialogs. So:

- Never search the disk or the home folder: no `find /`, `find ~`, `mdfind`, `locate`, `ls -R ~`, `du ~` or
  globs over `~`. Splinx's own files are at the paths above (`find_examples`, `get_example` and `python_help` read
  them); data a figure needs, generate it or download it into this folder.
- Work in this folder, with relative paths. A file of the user's: ask for its path (`ask_user`) and open only it.

## Workflow

1. **Ask first** when the request leaves real choices open (style, palette, layout, length, what to show): one
   structured question card (AskUserQuestion, else `ask_user`), 2–4 options each, your recommendation first and
   marked "(Recommended)". Nothing with an obvious default. Then build without asking again.
2. **Static and simple** (a few shapes, a small diagram): the drawing tools (draw_shape, draw_path, add_text,
   set_paint, run_command). **Everything else** (animations, sliders, data, repetition, chemistry, 3D): a Python
   script run with `script_run`. Before writing one, call `find_examples` with the request and adapt the
   closest example (`get_example` reads it in full) rather than writing from scratch. It shows in the Script panel, draws into a document named after the figure, and an
   animation records into the panel's timeline and plays in the app (`timeline_control` scrubs it).
3. **Review** before you say it's done: a static figure with `check_layout` (fix every issue, check again) and
   `screenshot`; an animation with
   `timeline_contact_sheet` (8–12 frames side by side) and `check_animation` (layout issues per frame, flicker,
   the last frame against a reference with `compare_to`). Fix what they and the checklist below find, run again,
   check again. For a saved script without the timeline: `python -m splinx render script.py --frames … --sheet
   out.png` (stills or a contact sheet, headless) and `python -m splinx profile script.py` (time per frame; the
   panel's script: `script_profile`).
4. **Export** an animation with `timeline_export` (MP4, GIF, WebP, PNG frames) as the timeline stands. Never
   export frames, GIFs or videos with other tools (the headless render is for checking only), never open a browser or another viewer, never re-run a script
   just to export.

## Packs

All names are `sx.<name>` too; each pack loads when first used. Math: `import splinx.math as sm`; probability and transport: `import splinx.math.prob as sp`.

| pack | for | key entry points |
|---|---|---|
| core | documents, shapes, LaTeX, layout, palettes, checks | `sx.single`, `sx.tex`, `sx.arrow`, `sx.next_to`, `sx.arrange`, `sx.check`, `sx.slider`, `sx.style_profile` |
| anim | the timeline: plays, waits, transitions, morphs, camera, values | `sx.play`, `sx.wait`, `sx.add`, `sx.Anim`, `sx.Transform`, `sx.Write`, `sx.FadeIn`, `sx.Create`, `sx.camera`, `sx.Value`, `sx.Sequence` |
| plot | plots, number lines, polar and complex planes, charts, matrices, tables | `sx.Plot`, `sx.NumberLine`, `sx.matrix`, `sx.Table`, `sx.colorbar`, `sx.legend` |
| geo | polygons, stars, arcs, sectors, angle marks, exact booleans | `sx.polygon`, `sx.star`, `sx.sector`, `sx.angle`, `sx.union`, `sx.difference` |
| three | live 3D solids the user can edit (extrude, revolve, inflate, OBJ/PLY models, scenes, textures through UV maps); shaded 3D surfaces with hidden lines, camera orbits, splats | `sx.extrude`, `sx.revolve`, `sx.inflate`, `sx.model`, `sx.solids`, `sx.checker`, `sx.decal`, `sx.Scene3D`, `sx.orbit`, `sx.Camera`, `sx.splats` |
| cs | syntax-coloured code, graphs with layouts | `sx.code`, `sx.Graph` |
| physics | vector fields, stream lines, flows | `sx.vector_field`, `sx.Flow` |
| math | linear maps of the plane and of space, eigenvectors, animated matrices (row operations, products, determinants, factorisations); complex analysis; calculus; probability, optimal transport, simplices and diffusion (`sp`) | `sm.LinearMap`, `sm.Matrix`, `sm.SVD`, `sm.ConformalGrid`, `sm.TaylorSeries`, `sm.GradientFlow`, `sp.ot_exact`, `sp.McCann`, `sp.Ternary`, `sp.Diffusion` |
| chem | molecules by name, CID or SMILES; 2D and 3D drawings; 2D→3D; reactions and mechanisms; worlds, trajectories | `chem.molecule`, `chem.draw`, `chem.Unfold`, `chem.reaction`, `chem.curly`, `chem.textbook`, `chem.reaction3d`, `chem.World`, `chem.trajectory` |

Chemistry: `from splinx import chem`; `chem.molecule("caffeine")` (or `cid=`, `smiles=`), `chem.draw(m, x, y, size,
style=…)`, `chem.Unfold(m, x, y, size)` unfolds the skeletal formula into 3D, `chem.reaction("A + B -> C")`,
`chem.curly(…)` curly arrows, `chem.textbook("sn2" | "diels-alder" | "acid-base" | "esterification")` a full
mechanism with `.place(…)` and `.play(…)`. After a scheme or `.play()`, `rxn.unfold()` / `mech.unfold()` /
`rxn.product(i).unfold()` goes into 3D from the exact picture, so no cross-dissolve is needed. In 3D:
`chem.reaction3d(rxn)` atom for atom, `chem.World` with `World.add_reaction` (repeating) and `chem.trajectory` /
`World.add_trajectory` (MD and other frames).

## Skills

Read the matching skill before you start: `splinx-figures` (static figures), `splinx-animation` (animations drawn frame by frame),
`splinx-motion` (editable motion: keyframes, expressions, narration markers, native export),
`splinx-chemistry` (molecules and reactions), `splinx-math` (linear algebra, matrices, complex analysis, calculus; math scenes),
`splinx-math-prob` (probability, optimal transport, simplices, diffusion),
`splinx-math-motion` (derivations on the Timeline: equation steps that rewrite a live equation, timed to narration),
`splinx-math-complex` (native complex functions: domain colouring, conformal maps of grids and art, keyable),
`splinx-math-linear` (native linear maps: a plane or space under a matrix, eigenvectors, det, SVD, sequences, keyable),
`splinx-math-geometry` (native constructions that follow dragged or keyed points, loci, measures, proofs step by step),
`splinx-math-flows` (native flows: phase portraits, stream lines, fixed points, particles in a field, Lorenz and Rössler in 3D, chaos),
`splinx-slides` (any deck, talk or lecture: always the lecture template, `sx.deck.new`),
`splinx-3d` (live 3D solids, models, materials and textures),
`splinx-narration` (voice-overs and dialogue for an animation: the script, voices, timing, captions, music, review).

## Quality checklist

- Nothing overlaps or runs off the canvas unless meant to; labels stay readable (at least ~7 pt as shown).
- Palette colours only (below); one accent per idea; a consistent stroke width.
- Equations through `sx.tex`; text is the figure's own labels, never commentary.
- Animations: eased motion (`ease="smooth"` by default), holds after each idea (`sx.wait`), one idea at a time,
  text revealed at reading speed, the end frame exact when the user specifies one.
- Run `check_layout` after building or editing a figure (`sx.check()` inside scripts) and fix what it finds; look at
  a screenshot before finishing. A deliberate overlap: `lint-ok` in the object's Attributes note.

## House style

{{STYLE}}

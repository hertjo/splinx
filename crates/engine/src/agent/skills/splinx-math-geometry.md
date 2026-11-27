---
name: splinx-math-geometry
description: Native dynamic geometry in Splinx documents: constructions (free points, midpoints, feet, intersections, perpendiculars, bisectors, tangents, circles, reflections, loci, measures bound to labels) that follow their points when dragged or keyed, and proofs played step by step (reveals, equal marks, highlights, a statement line per step, timed by keys or narration words). Use for Euclid, Thales, angle sums, Pythagoras, inscribed angles, loci; numpy-drawn constructions: splinx-math.
---

# Constructions and proofs

Native and keyable: the Construction effect (Effect › Mathematics) works the figure out every frame, in the app and
in exports.

## A construction

`math.construction.create {x, y, width, height, span: 10, objects: {name: {kind, of: [names], …, style?}}}` →
`{id, parts: {name: {shape, label, sector}}}`. Kinds: `point {x, y}`, `on {of: [circle|arc|line], t}`, `midpoint`,
`foot`, `intersect {which: 0|1}`, `circumcenter`, `incenter`, `line`, `segment`, `ray`, `perpendicular`,
`parallel {of: [line, P]}`, `bisector`, `angleBisector`, `tangent {of: [circle, P], which}`, `circle {of: [O, A]}`
or `{of: [O], r}`, `circumcircle`, `arc`, `polygon`, `reflect`, `rotate {angle}`, `translate {of: [obj, A, B], t}`,
`angle`, `length`, `area`, `calc {expr: "a + b"}`, `locus {of: [point, driver], param, from, to, trace}`,
`ticks`, `parallelMarks {n}`. `style`: `stroke`, `fill`, `width`, `dash`, `label` (text; `{name}` is a measure's
value), `show: false`, angle `radius`, `arcs`.

- `math.construction.add {id, objects}`, `math.construction.remove {id, names}` (dependents go too),
  `math.construction.list {id}` (values, free numbers), `math.construction.expand` (plain paths),
  `math.construction.eval {objects}` (no document).
- Intersections keep their branch while points move; parallel lines or circles apart are simply not drawn.

## Moving

- `math.construction.move {id, name, x, y | t | to: [page x, y], at?}`: `to` slides a point on a circle or line;
  `at` keys instead. Keys: `effect:math.construction:/objects/A/x`, `/objects/P/t`, `/objects/r/angle`.
- A traced locus (`trace: true`) grows behind its point as the driver is keyed.

## Proofs

`math.proof {id, steps: [{kind: given|construct|step|claim|qed, statement: LaTeX text, show: [names],
mark: [names], highlight: [names], hide, move: {name: {t: 1}}, t | word | say + at, duration}]}` → `{steps, equation,
end}`. Shown objects are drawn on (segments from their first point, circles like a compass) and hidden before;
statements become lines of one live equation (equation steps, `mode: below`). `word` ties a step to a narration word
or marker; `say` adds the line and starts on its word `at`.

`math.proof.template {name: thales|angleSum|pythagoras|inscribedAngle, narrate}` builds a whole proof.

Reveal by hand: `anim.setKey {ids: [member], prop: "effect:math.constructionPart:/draw", t, value: 0…1}`.

## Good pictures

- `span` 6–8 for a figure filling 500 pt; points named in capitals, measures in lower case.
- Equal segments share a tick count, equal angles an arc count.
- One idea per step, 0.9 s reveals, about 1 s of hold.
- Render a few frames (`anim.renderFrames {from, to}`) and look at them.

---
name: splinx-math-complex
description: Native complex functions in Splinx documents: domain colouring of f(z) (phase as colour, modulus as rings, zeros and poles marked) and conformal maps that push a grid or any art through f, morphing from the identity, every parameter keyable on the Timeline. Use for complex analysis scenes, the zeta or Gamma landscape, Möbius maps, z^2 or exp(z) bending a grid, or zeros moving as a parameter changes; numpy-drawn complex figures: splinx-math.
---

# Complex functions

Native and keyable: live effects (Effect › Mathematics) recolour or reshape every frame in the app and in exports.
f is text: `z`, `i`, `pi`, `e`, numbers, `+ - * /`, `^` (or `**`), `2z`, `exp log sqrt sin cos tan sinh cosh tanh
asin acos atan gamma zeta mobius(z, a, b, c, d) conj re im abs arg`, locals (`w = z - 1; w^3 - 2w`). Branches are
principal (`log`, `sqrt` cut on the negative reals). Any other name is a complex parameter: `a` reads the numbers
`a` and `aIm`.

## Domain colouring

`math.domainColor {f, x, y, width, height, cx, cy, span, a: 1, …}` → `{ids, params}`: a rectangle whose box shows
f over the window centred on (`cx`, `cy`), `span` wide (height from the box). Settings: `palette` (`splinx`,
`perceptual`, `classic`), `modulus` (`lines`, `shade`, `none`), `base`, `phaseLines`, `lineWidth`, `strength`,
`marks: true` (rings on zeros, crosses on poles). `ids: [id]` puts it on existing objects or changes it (settings
merge). `functions: [g, h]` with `step` 0…2 blends f into g into h.

## Conformal maps

- `math.grid {f, x, y, width, height, cx, cy, span, step: 0.5, minor: 2, t}` → `{id}`: grid lines (sky x = c,
  violet y = c, axes) grouped, with the map on the group.
- `math.conformalMap {ids, f, t, …}`: any art (shapes, type, groups) through f; fills and strokes stay.
- `t` 0…1 morphs from the identity: `homotopy: linear` ((1 − t) z + t f), `power` (z^(1+(k−1)t), angles at 0 open
  evenly), `custom` (f uses `t` itself). `clip` (true) cuts to the art's box; `tolerance` pt.

## Motion

Key any number: `anim.setKey {ids, prop: "effect:math.domainColor:/a", t, value}`, or `effect:math.conformalMap:/t`;
`anim.setExpression` drives it from time (`"sin(tau * t / 4)"`). Zoom by keying `span` (use `easeExpo` for an even
zoom).

## Queries

`math.eval {f, z}` checks values; `math.zeros {f, window}` lists zeros and poles with orders. Use them to place
labels and to choose a window that shows the interesting points.

## Good pictures

- Keep pixels square: pick `span` and the box together; centre on what matters.
- Rings crowd near zeros and poles and fade there; `phaseLines: 6` adds spokes that meet at zeros.
- For ζ use a tall window over the critical strip (`cx: 0.5`); its cost grows with |Im z|.
- Render a few frames (`anim.renderFrames {from, to}`) and look at them.

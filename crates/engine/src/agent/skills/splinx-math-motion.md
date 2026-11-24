---
name: splinx-math-motion
description: Native mathematics in motion in Splinx documents (no script): equation steps, a derivation that rewrites a live equation glyph by glyph on the Timeline (solve, cancel, fold a fraction, complete the square), timed to narration words. Use for derivations, algebra on screen, cancelling, moving a term across the equals sign, or equation morphs an explainer video shows; scripted maths figures: splinx-math.
---

# Mathematics in motion

Native and keyable: the document keeps one live equation, the Timeline holds its steps, exports and the app play
them. No script runs per frame.

## Equation steps

1. `equation.create {latex, x, y, size, anchor: "center"}` → `{id}`: the first line.
2. `equation.steps {id, steps: [{latex, t}, …]}`: each step is shown from `t` on; its transition (default 1 s) ends
   at `t`. With narration, `word: "subtract"` (after `anim.marker.fromNarration`) starts the step on that word and
   follows it when re-voiced. One undo step; replaces the equation's steps (`keep: true` adds).
3. Review before committing a step that looks risky: `equation.match {a, b}` lists which glyph becomes which
   (`motion`), `carry` and `collisions` (keep it 0); `sheet: "/path.png"` writes the in-betweens at 0, ¼, ½, ¾,
   1. Look at it.
4. Render a few frames (`anim.renderFrames {from, to}`) and look at them.

Per step: `duration` (s, 0 = cut), `ease` (any engine ease), `stagger` (0–0.9, 0.2), `arc` (scale, 1),
`hints: [{a, b}]` (text of the step before → text of this one), `cancel: [text]`, `strikeColor`, `mode`
(`rewrite`; `below`: next line, the line above stays; `replace`), `align` (true: the first relation stays put),
`copies`, `force`. Change one later: `equation.stepOptions {id, t, …}`; without options it reports the step.
`anim.setKey {id, prop: "latex", t, value}` sets one step too.

## What the matcher does

- Terms pair by their text, first on the same side, then across a relation: a term that changes side flips its
  sign (`+3` becomes `−3`, the sign cross-fades) and arcs over the others.
- Inside terms and for the rest, glyphs pair by symbol in order, then the same symbol anywhere; a slash folds into a
  fraction bar; the rest fades (`copies: true`: leftovers copy from or merge into the same symbol).
- `\cancel{…}` in a step's source marks what is struck out on the way to the next step (shown without the
  strike). `\morphid{name}{…}` around parts of two steps pairs
  them: use it when a side collapses (`x^2 + 6x + 9` into `(x + 3)^2`).
- A number worked out (`20 - 5` into `15`) cross-fades.
- Coloured terms (`{\color[HTML]{E8590C} x^2}`) keep their colour and pair as if plain.
- Two different statements (`carry` under 0.5, no marks) replace each other: the old one lifts away. Pair parts
  with `hints` or `\morphid`, or `force: true`.

## Good derivations

- One idea per step: move one term, divide both sides, cancel one factor. Big jumps read as replacements.
- Give each step 0.8–1.2 s and leave 1–2 s of hold before the next, so the viewer reads it.
- Bare maths is fine (`2x + 3 = 7`); environments need `$…$`.

---
name: splinx-math-motion
description: Native mathematics in motion in Splinx documents (no script): equation steps, a derivation that rewrites a live equation glyph by glyph on the Timeline (solve, cancel, fold a fraction, complete the square), timed to narration words. Use for derivations, algebra on screen, cancelling, moving a term across the equals sign, or equation morphs an explainer video shows; scripted maths figures: splinx-math.
---

# Mathematics in motion

Native and keyable: one live equation, its steps on the Timeline; exports and the app play them.

## Equation steps

1. `equation.create {latex, x, y, size, anchor: "center"}` → `{id}`: the first line.
2. `equation.steps {id, steps: [{latex, t}, …]}`: each step is shown from `t` on; its transition (default 1 s) ends
   at `t`. With narration, `word: "subtract"` (after `anim.marker.fromNarration`) starts the step on that word and
   follows it when re-voiced. One undo step; replaces the equation's steps (`keep: true` adds).
3. Review a risky step first: `equation.match {a, b}` lists which glyph becomes which (`motion`), `carry` and
   `collisions` (keep 0); `sheet: "/p.png"` writes in-betweens at 0, ¼, ½, ¾, 1; look at it.
4. Render frames (`anim.renderFrames {from, to}`) and look.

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
- Coloured terms (`{\color[HTML]{E8590C} x^2}`) keep their colour, pairing as if plain.
- Two different statements (`carry` under 0.5, no marks) replace each other: the old one lifts away. Pair parts
  with `hints` or `\morphid`, or `force: true`.

## From Python

`sc.morph(eq, latex, duration, at_word=…, hints={a: b}, cancel=[…])` and `sc.steps(eq, [latex, …], wait=1)` on a
`persist.Scene` record `equation.steps`. Scripted scenes: `sx.TransformMatchingTex(a, b, cancel=[…])` pairs
glyphs through `equation.match`; `sx.EquationSteps(lines, x, y, size, align="=")` writes a derivation line under
line (`D.play()`).

## Good derivations

- One idea per step: move a term, divide both sides, cancel a factor. Big jumps read as replacements.
- Give each step 0.8–1.2 s and hold 1–2 s before the next.
- Bare maths is fine (`2x + 3 = 7`); environments need `$…$`.

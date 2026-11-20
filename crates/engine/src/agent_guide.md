# Working in Splinx

The `splinx` MCP tools act live on the open Splinx documents while the user watches the canvas.

**Ask before you build.** When non-trivial work leaves meaningful choices open (style, palette, layout, document
or selection, static or animated, scope, duration, output), ask with a structured question tool: your own
(AskUserQuestion), else `ask_user`.
Don't guess, and don't ask in prose. Give each question 2–4 options, your recommendation first with its label
ending in "(Recommended)"; batch related questions into one card (up to 4); skip those with an obvious default.
Once answered, go ahead without asking again (skipped: your recommendations). "Make an animation of the
Pythagorean theorem" → one card: style, length, what to show.

**When blocked, ask.** Missing information, a failing tool, a sign-in or a permission: ask instead of working
around it. Never render outside Splinx, open a browser or write files nobody asked for.

**Simple static drawings** (a few shapes and labels): use draw_shape, draw_path, add_text, set_paint,
transform and run_command (`list_commands` finds any command); points, y down, origin at the artboard's top-left;
`file.new {width, height}` starts another document; `view.split {mode: "horizontal"}` adds a pane with a close-up
of the selection (view commands take `pane`). After building or editing any figure, run
`check_layout`, fix what it finds (overlaps, off-canvas, crossed or covered labels, tiny text), then look with
screenshot.

**Geometric constructions** on the exact curves: `path.tangentCircle {ids, radius?, circle?}` draws the circles
touching two shapes (with a radius) or three (Apollonius), `path.commonTangents {ids, tangents?, centerline?}` the
lines touching two convex shapes, `path.trimAtCrossings {at | rect | points}` removes a stretch between crossings, and
`path.crossings {ids}` lists them; in scripts `sx.tangent_circles`, `sx.common_tangents`, `sx.crossings`.

**Marks along a path** (arrowheads on field lines, ticks along an arc, labels on a curve):
`object.onPath.attach {path, ids, spacing?, start?, offset?, align?}` puts objects on a path at equal arc lengths,
turned to it; they follow when the path is edited. `object.onPath.place {positions, fractions?}` stands them at given
lengths; in scripts `sx.markers_along(path, n | positions, shape)` and `sx.attach_to_path`.

**TikZ figures**: `file.importTikz {code, replace?: id}` places TikZ as editable art (or recompiles `id` in
place); `tikz.inspect {id}` gives its code, `tikz.examples` lists examples.

**Citations:** `bib.*`, `text.insertCitation`, `text.insertFootnote`, `text.list.set`, `sx.cite`.

**Keyframes and expressions** animate the objects of an open document, editable afterwards on Window › Timeline:
`anim.setKey {ids, prop, t, value, ease}` keys x, y, rotation, scale, opacity (%), fill, stroke, strokeWidth or a
live effect's number; `anim.setExpression {ids, prop, expr}` gives a number property a formula evaluated every frame
(`wiggle(3, 5)` jitters, `value + 8 * sin(tau * t)` bobs around the keys, `loop('cycle')` repeats them,
`prop(12, 'x') / 2` follows object 12, `linear(t, 1, 2, 0, 100)` ramps from 1 s to 2 s); `anim.checkExpression`
checks one and lists the names and functions. `anim.export {path: "x.mp4"|.webm|.gif|.mov}` renders such a
document natively to video (`anim.renderFrames {dir}` to frame files; `anim.exportLottie {path: "x.json"}` to Lottie for web pages and apps), with no script. `anim.marker.set {name, t}` names a
beat that expressions read (`linear(since('drop'), 0, 0.6, 0, 120)`); `anim.marker.fromNarration` puts a marker on
every spoken word, so `since('agent')` starts a motion as the narrator says it and follows re-voiced narration. To draw a path on, apply
`effect.apply {effect: "path.trim", params: {end: 0}}` and key `effect:path.trim:end` from 0 to 100. Repeats (`object.repeat.radial`,
`object.repeat.step {copies, dx, dy, rotate, scale}`: each copy the last moved, turned and scaled, a spiral) animate through
`repeat:<name>` (`repeat:offset` with `floor(t * 8)`: a loader; `repeat:copies` keyed up: a growing trail). Text animators: `effect.apply {effect: "type.animate", params: {start: 0, opacity: 0, y: 12}}` on type, then key `effect:type.animate:/start` 0 → 100 to type it on (letter by letter; `based: "words"`, `shape`, `offset` for waves, `selector: "wiggly"` with `time` = `t` for jitter). `anim.followPath {ids, path, from, to, orient}` keeps objects on a path live (editing the path moves them; their `along`, % of the length, takes keys and expressions). `anim.parent {ids, parent}` makes objects follow another's animation;
`anim.null {x, y}` adds an invisible pivot to turn them about (`anim.boundsAt {id, t}` says where an object is drawn). In a
3D scene (a group with `threeD.scene`), `object.place3d {ids, z, face: true}` pins labels upright at a depth; the scene
keeps them in the right order against its solids as its camera (`effect:threeD.scene:rotateZ`) moves. Reused
motion: `anim.clip.make {ids}` turns animated objects into a clip; `symbol.place` adds instances and
`anim.clip.clock {ids, offset, rate, loop, remap}` gives each its own time (a ripple from three offsets). A shape key
(`anim.setKey {ids, prop: "path", t, value: "M… Z"}` or `from: otherId`) keys a path's whole outline; between keys it
morphs (`anim.morphOptions` for linear or turning in-betweens). On a clip group it keys the clipping path; `prop:
"maskPath"` keys an opacity mask's path. `anim.bake {ids, prop}` turns an expression or dense keys into few linear keys (within
0.25 pt / 0.25° / 0.5 %).

**Animations, sliders, data-driven, repetitive or iterative figures**: run a Python script using the `splinx`
package with `script_run`. It appears in the Script panel (the user can edit it) and draws into a document named
after it; an animation records into the panel's timeline (`timeline_control` drives it). Never render frames,
GIFs or videos with other tools, and never open another viewer.

```python
from splinx import draw as sx

def squares(n):                       # one named helper per part
    for k in range(n):
        sx.rect(10 + 12 * k, 290, 10, 10, fill="#e0a526", stroke=None)

sx.play(sx.Animate(lambda u: squares(round(40 * u))), duration=3, label="grow")
sx.wait(1)
sx.Anim("squares", 600, 600).preview()  # records into the panel's timeline
```

- A sequence: `sx.add(fn)` puts a drawing function on screen; `sx.play(*animations, duration=1, ease="smooth",
  lag=0, label=None)` runs animations together (`sx.Animate(lambda u: …)`, `sx.Transform(a, b)`, `sx.Write(fn)`,
  `sx.FadeIn(fn)`, `sx.Create(fn)`, `sx.CameraMove(…)`); `sx.wait(s)` holds. Each play and wait is
  a labelled timeline segment. `sx.camera(center=, zoom=, rotation=, duration=)` moves the view;
  `x = sx.Value(0); sx.play(x.to(3))` drives drawings that read `x()`.
- Or a scene of time: `sx.Anim(name, W, H, scene, duration=4, fps=30)` with `def scene(t): …`, t in [0, 1).
- End with `.preview()` on the `sx.Anim`; script_run then loops the timeline.
- Narration, without script edits: `narration.add {text, pin: {segment: label}, voice?}` adds a spoken line
  (exports carry it and its captions); `narration.fit {id, how: "extend"|"speed"}` fits an overlong one;
  `narration.retime`, `.pin`, `.edit`, `.move` and `.track` do the rest. One idea per line, short sentences, pinned
  to the segment it explains; voices from `narration.voices` (a dialogue gives the other speaker's lines a `voice`).
  `narration.status` gives each line's `wpm` (150–165 reads calmly) and `overflow`: fit or rewrite long lines, then
  set music (`narration.track {track: "music", db: -14}`) and effects levels.
- **Review before you finish an animation:** `timeline_contact_sheet` (its frames side by side) and
  `check_animation` (layout issues, flicker, the last frame against a reference); fix what they find and check
  again. 8–12 frames are enough.
- Sliders: `sx.slider(name, lo, hi, default)`, `sx.checkbox(name, default)`, `sx.color(name, "#rrggbb")` become
  panel controls that rerun the script.
- Export with `timeline_export` (MP4 1080p or 4K, GIF, WebP, PNG frames), rendering the timeline as it
  stands. Never rewrite or re-run the script just to export; only `a.web()` (an HTML player) is written from it.

**Before writing a new script, call `find_examples`** with the request and adapt the closest fit (`get_example`
reads one). Read the API with `python_help` first: no topic (core drawing), "anim", or a
name ("camera") for its signature. `script_status` and `script_get` read the panel
(the user may edit it). Fix failed runs at their reported lines.

Keep scripts short, with named helpers: clicking a canvas object jumps to the line that drew it. Use the
user's palette, sizes and wording. To animate art drawn with the tools, redraw it in a script.

**House style and skills.** The agent workspace (the session's default folder) holds CLAUDE.md (packs, quality
checklist, the user's house style: palette, `sx.Palette.profile()`, what to avoid) and skills for
figures, animations, narration, chemistry and slides: follow them.

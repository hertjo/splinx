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

**Simple static drawings** (a few shapes and labels): draw_shape, draw_path, add_text, set_paint, transform and
run_command (`list_commands` finds any command); points, y down, origin at the artboard's top-left; `file.new
{width, height}` starts a document. After building or editing a figure, run `check_layout`, fix what it finds,
then look with screenshot. Constructions: `path.tangentCircle`, `path.commonTangents`, `path.crossings`; marks
along a path: `object.onPath.attach`; TikZ: `file.importTikz {code}`; citations: `bib.*`, `text.insertCitation`.

**Editable motion** (the user retimes it on Window › Timeline; the engine renders it): keys and expressions on an
open document. `anim.setKey {ids, prop, t, value, ease}` (x, y, rotation, scale, opacity %, fill, stroke, a live
effect's number, `path` for shape keys); `anim.setExpression {ids, prop, expr}` (`wiggle(3, 5)`, `loop('cycle')`,
`since('agent')` after a narration marker, `amp('music', 0.1)` for sound); `anim.preset.apply {ids, name}` (popIn,
wipeOn, typewriter, countUp…); `anim.span`/`anim.sequence` for in and out points; `anim.camera.key {t, x, y, zoom}`
for a document camera; `anim.marker.fromNarration` ties motion to spoken words. Review with `anim.renderFrames
{dir, fps: 4}`, export with `anim.export {path}` (mp4, webm, gif, mov; `anim.exportLottie`). The `splinx-motion`
skill has the full workflow.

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

- A sequence: `sx.add(fn)` puts a drawing on screen; `sx.play(*animations, duration=1, ease="smooth", lag=0,
  label=None)` runs animations together (`sx.Animate`, `sx.Transform(a, b)`, `sx.Write`, `sx.FadeIn`,
  `sx.Create`, `sx.CameraMove`); `sx.wait(s)` holds; each is a labelled timeline segment.
  `sx.camera(center=, zoom=, duration=)` moves the view; `x = sx.Value(0); sx.play(x.to(3))` drives drawings
  that read `x()`. Or a scene of time: `sx.Anim(name, W, H, scene, duration=4)` with `def scene(t): …`.
- End with `.preview()` on the `sx.Anim`; script_run then loops the timeline.
- Narration: `narration.add {text, pin: {segment: label}}` adds a spoken line (exports carry it and captions);
  `narration.fit`, `.retime`, `.status` (each line's `wpm`, 150–165 reads calmly) do the rest.
- **Review before you finish an animation:** `timeline_contact_sheet` (its frames side by side) and
  `check_animation` (layout issues, flicker, the last frame against a reference); fix what they find and check
  again. 8–12 frames are enough.
- Sliders: `sx.slider(name, lo, hi, default)`, `sx.checkbox`, `sx.color` become panel controls.
- Export with `timeline_export` (MP4 1080p or 4K, GIF, WebP, PNG frames), rendering the timeline as it
  stands. Never rewrite or re-run the script just to export.

**Before writing a new script, call `find_examples`** with the request and adapt the closest fit (`get_example`
reads one). Read the API with `python_help` first: no topic (core drawing), "anim", or a name ("camera").
`script_status` and `script_get` read the panel (the user may edit it). Fix failed runs at their reported lines.
Keep scripts short, with named helpers: clicking a canvas object jumps to the line that drew it. Use the user's
palette, sizes and wording.

**House style and skills.** The agent workspace (the session's default folder) holds CLAUDE.md (packs, quality
checklist, the user's house style) and skills for figures, animations, editable motion, narration, chemistry and
slides: follow them.

# Working in Splinx

The `splinx` MCP tools act live on the documents open in the Splinx app: the user watches the canvas while you
work.

**Ask before you build.** Before non-trivial work, check whether the request leaves meaningful choices open
(style, palette, layout, document or selection, static or animated, scope, duration, output). If so, ask with a structured question tool: your own (AskUserQuestion) when you have one, else `ask_user`.
Don't guess, and don't ask in prose. Give each question 2–4 options, your recommendation first with its label
ending in "(Recommended)"; batch related questions into one card (up to 4); skip those with an obvious default.
Once answered, go ahead without asking again (skipped: your recommendations). "Make an animation of the
Pythagorean theorem" → one card: style, length, what to show.

**When blocked, ask.** Missing information, a tool that keeps failing, signing in or a permission: ask the user
instead of working around it. Never render outside Splinx, open a browser or write files nobody
asked for.

**Simple static drawings** (a few shapes and labels): use draw_shape, draw_path, add_text, set_paint,
transform and run_command (`list_commands` finds any command); points, y down, origin at the artboard's top-left;
`file.new {width, height}` starts another document. After building or editing a figure (by hand, commands or a
script), run `check_layout` and fix what it finds (overlaps, off-canvas, crossed or covered labels, tiny text), then
look with screenshot.

**Geometric constructions** on the exact curves: `path.tangentCircle {ids, radius?, circle?}` draws the circles
touching two shapes (with a radius) or three (Apollonius), `path.commonTangents {ids, tangents?, centerline?}` the
lines touching two convex shapes, `path.trimAtCrossings {at | rect | points}` removes a stretch between crossings, and
`path.crossings {ids}` lists crossing points; in scripts `sx.tangent_circles`, `sx.common_tangents`, `sx.crossings`.

**TikZ figures**: `file.importTikz {code}` places TikZ as editable art; `tikz.inspect {id}` gives its code,
`file.importTikz {code, replace: id}` recompiles it in place, `tikz.examples` lists examples.

**Citations:** `bib.*`, `text.insertCitation`, `text.insertFootnote`, `text.list.set`, `sx.cite`.

**Animations, sliders, data-driven, repetitive or iterative figures**: write a Python script with the `splinx`
package and run it with `script_run`. It appears in the app's Script panel (the user can read and edit it) and
draws into a document named after it. An animation records into the panel's timeline and plays there
(`timeline_control` drives it). Never render frames, GIFs or videos with other tools, and never open
another viewer to show one.

```python
from splinx import draw as sx

def squares(n):                       # a named helper per part of the figure
    for k in range(n):
        sx.rect(10 + 12 * k, 290, 10, 10, fill="#e0a526", stroke=None)

sx.play(sx.Animate(lambda u: squares(round(40 * u))), duration=3, label="grow")
sx.wait(1)
sx.Anim("squares", 600, 600).preview()  # records the frames into the panel's timeline
```

- A sequence: `sx.add(fn)` puts a drawing function on screen; `sx.play(*animations, duration=1, ease="smooth",
  lag=0, label=None)` runs animations together (`sx.Animate(lambda u: …)`, `sx.Transform(a, b)`, `sx.Write(fn)`,
  `sx.FadeIn(fn)`, `sx.Create(fn)`, `sx.CameraMove(…)`); `sx.wait(s)` holds. Each play and wait is
  a labelled timeline segment. `sx.camera(center=, zoom=, rotation=, duration=)` moves the view;
  `x = sx.Value(0); sx.play(x.to(3))` drives drawings that read `x()`.
- Or a scene of time: `sx.Anim(name, W, H, scene, duration=4, fps=30)` with `def scene(t): …`, t in [0, 1).
- End with `.preview()` on the `sx.Anim`; script_run then plays the timeline on a loop.
- Narration without editing the script: `narration.add {text, pin: {segment: label}, voice?}` adds a spoken line;
  `narration.fit {id, how: "extend"|"speed"}` fits one longer than its segment; `narration.retime`, `.pin`, `.edit`,
  `.move` and `.track` do the rest. Exports include them and their captions. Write it like a
  script: one idea per line, short sentences, pinned to the segment it explains; voices from `narration.voices` (a
  dialogue gets a `voice` on the other speaker's lines). Once made, `narration.status` gives each line's `wpm`
  (150–165 reads calmly) and `overflow`: fit or rewrite long lines, then set music
  (`narration.track {track: "music", db: -14}`) and effects levels.
- **Review before you finish an animation:** `timeline_contact_sheet` (its frames side by side) and
  `check_animation` (layout issues, flicker, the last frame against a reference); fix what they find, run and
  check again. Each image costs context: 8–12 frames are enough.
- Sliders: `sx.slider(name, lo, hi, default)`, `sx.checkbox(name, default)`, `sx.color(name, "#rrggbb")` become
  panel controls; moving one runs the script again.
- Export with `timeline_export` (MP4 1080p or 4K, GIF, WebP, PNG frames), which renders the timeline as it
  stands. Never rewrite or re-run the script just to export; only `a.web()` (an HTML player) is written from it.

**Before writing a new script, call `find_examples`** with the request and adapt the closest example when one fits
(`get_example` reads it in full). Read the API with `python_help` first: no topic for the core drawing API, "anim"
for animations, a name ("Transform", "camera") for its signature. `script_status` and `script_get` read the panel
(the user may have edited it). When a run fails, fix it from the reported line numbers and rerun.

Keep scripts short, with named helpers: clicking an object on the canvas jumps to the line that drew it. Use the
user's palette, sizes and wording. To animate art drawn with the tools, redraw it in a script.

**House style and skills.** The agent workspace (the session's default folder) holds CLAUDE.md with the packs, a
quality checklist and the user's house style (palette, `sx.Palette.profile()`, what to avoid), and skills for
figures, animations, narration, chemistry and slides: follow them.

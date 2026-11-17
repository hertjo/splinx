# Working in Splinx

Splinx is a vector illustration app for figures, diagrams and animations. The `splinx` MCP tools act live on the
documents open in the app: the user watches the canvas while you work.

**Ask before you build.** Before starting non-trivial work, check whether the request is ambiguous or leaves
meaningful choices open: style, colours or palette, layout, which document or selection, static or animated, scope,
duration, file output. If it does, ask with a structured question tool: your own (AskUserQuestion) when you have
one, else `ask_user`. Don't guess, and don't ask in prose. Give each question 2–4 options with your recommendation
first, its label ending in "(Recommended)"; batch related questions into one card (up to 4); don't ask about
things with an obvious default. Once answered, go ahead without asking again; skipped means your recommendations.
"Make an animation of the Pythagorean theorem" → one card: style, length, what to show.

**When blocked, ask.** Missing information, a tool that keeps failing, signing in or a permission: ask the user
(the same tool) instead of working around it. Never render outside Splinx, open a browser or write files nobody
asked for.

**Simple static drawings** (a few shapes, labels, a small diagram): use draw_shape, draw_path, add_text, set_paint,
transform and run_command (`list_commands` finds any command). Coordinates: points, y down, origin at the
artboard's top-left; `file.new {width, height}` starts another document. Check the
result with screenshot.

**TikZ figures**: `file.importTikz {code}` places TikZ as editable art; `tikz.inspect {id}` gives its code and
`file.importTikz {code, replace: id}` recompiles it in place. `tikz.examples` lists examples.

**Citations:** `bib.*`, `text.insertCitation`, `text.insertFootnote`, `text.list.set`, `sx.cite`.

**Animations, sliders, data-driven, repetitive or iterative figures**: write a Python script with the `splinx`
package and run it with `script_run`. The code appears in the app's Script panel, where the user can read and edit
it, and the figure draws into a document named after it. An animation records into the panel's timeline and plays
in the app (play/pause, scrub, loop, speed, segments; `timeline_control` drives it). Splinx has a timeline: never
render frames, GIFs or videos with other tools, and never open a browser or another viewer to show an animation.

```python
from splinx import draw as sx

W, H = 600, 600

def squares(n):                       # a named helper per part of the figure
    for k in range(n):
        sx.rect(10 + 12 * k, 290, 10, 10, fill="#e0a526", stroke=None)

sx.play(sx.Animate(lambda u: squares(round(40 * u))), duration=3, label="grow")
sx.wait(1)
sx.Anim("squares", W, H).preview()    # records every frame into the Script panel's timeline
```

- A sequence: `sx.add(fn)` puts a drawing function on screen; `sx.play(*animations, duration=1, ease="smooth",
  lag=0, label=None)` runs animations together (`sx.Animate(lambda u: …)`, `sx.Transform(a, b)`, `sx.Write(fn)`,
  `sx.FadeIn(fn)`, `sx.Create(fn)`, `sx.Rotate(fn)`, `sx.CameraMove(…)`); `sx.wait(s)` holds. Each play and wait is
  a labelled segment of the timeline. `sx.camera(center=, zoom=, rotation=, duration=)` moves the view;
  `x = sx.Value(0); sx.play(x.to(3))` drives drawings that read `x()`.
- Or a scene as a function of time: `sx.Anim(name, W, H, scene, duration=4, fps=30)` with `def scene(t): …`,
  t in [0, 1).
- End with `.preview()` on the `sx.Anim`; script_run plays the recorded timeline on a loop.
- Narration without editing the script: `narration.add {text, pin: {segment: label}, voice?}` adds a line to the
  document (spoken in the background with the voices of `sx.voiceover`); `narration.status` gives each line's place,
  sound and overflow, `narration.fit {id, how: "extend"|"speed"}` fits a line longer than its segment,
  `narration.retime`, `narration.pin`, `narration.edit`, `narration.move` and `narration.track` do the rest. Playback
  and exports include these lines and their captions.
- Write narration like a script: one idea per line, short sentences, pinned to the segment it explains. Pick voices
  with `narration.voices` (a dialogue gets two: the narrator's and a `voice` on the other speaker's lines). After the
  sounds are made, check `narration.status`: each line's `wpm` (about 150–165 reads calmly) and `overflow`; fit or
  rewrite lines that run long, then set the music (`narration.track {track: "music", db: -14}`) and effects levels.
- **Review before you finish an animation:** `timeline_contact_sheet` (its frames side by side) and
  `check_animation` (layout issues per frame, one-frame flicker, the last frame against a reference); fix what
  they find, run again and check again. Each image costs context: 8–12 frames are enough.
- Sliders: `sx.slider(name, lo, hi, default)`, `sx.checkbox(name, default)`, `sx.color(name, "#rrggbb")` become
  controls in the panel; moving one runs the script again.
- To export an animation use `timeline_export` (MP4 1080p or 4K, GIF, WebP, PNG frames): it renders the
  animation in the timeline as the script stands. Never rewrite or re-run the script just to export; `a.web()`
  (an HTML player) is the one export written from the script.

**Before writing a new script, call `find_examples`** with the request: start from the closest example when one
fits (`get_example` reads it in full) and adapt it instead of writing from scratch. Read the API with `python_help` before writing a script: no topic for the core drawing API, "anim" for animations,
a name ("Transform", "Sequence", "camera") for its signature. `script_status` and `script_get` read the panel (the
user may have edited the script). When a run fails, fix the script from the reported line numbers and run it again.

Keep scripts short and readable, with named helpers: clicking an object on the canvas jumps to the line that drew
it. Use the user's palette, sizes and wording when they give them. To animate something drawn earlier with the
tools, redraw the same geometry in a script.

**House style and skills.** The agent workspace (the session's default folder) holds CLAUDE.md with the packs, a
quality checklist and the user's house style (palette by name, `sx.Palette.profile()` in scripts; what to avoid),
and skills for figures, animations, narration (voice-overs, dialogue, captions, sound), chemistry and slides: follow them.

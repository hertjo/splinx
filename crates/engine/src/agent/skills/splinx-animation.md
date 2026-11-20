---
name: splinx-animation
description: Animations in Splinx (explainers, equations being rewritten, geometry in motion, camera moves, data over time). Use when the user asks for an animation, a moving figure, a morph or anything played on Splinx's timeline.
---

# Animations in Splinx

An animation is a Python script run with `script_run`, recorded into the Script panel's timeline; export with
`timeline_export`.

## Workflow: storyboard → build → review → refine

1. **Storyboard** the beats, one idea each. Ask one question card when style, length or content is open.
2. **Call `find_examples`** with the request first and adapt the closest example (`get_example` reads one).
   **Build**: drawing functions per part, one `label=`ed `sx.play` or `sx.wait` per beat. Check layout with
   `script_run` `quick: true`, then one full run.

```python
from splinx import draw as sx

W, H = 640, 360

def lhs():
    sx.tex(r"$a^2 + b^2$", 220, 190, 28, color="#ECE9FF", anchor="center")

def rhs():
    sx.tex(r"$c^2$", 420, 190, 28, color="#9A93F5", anchor="center")

sx.background("#08072A")
sx.play(sx.Write(lhs), duration=1.4, label="write")
sx.wait(0.8)
sx.play(sx.FadeIn(rhs, shift=(0, 8)), duration=0.8, label="result")
sx.wait(1.5)
sx.Anim("pythagoras", W, H, fps=30).preview()
```

3. **Review** (required): `timeline_contact_sheet` (8–12 frames side by side) and `check_animation` (overlaps,
   off-canvas or tiny labels, flicker, morphs that don't read; `compare_to` a reference). Keep frame counts
   modest: images cost context. Never lower `fps` for a long animation: the timeline previews fewer frames,
   exports keep all.
4. **Refine** and review again until clean (one moment: `timeline_control` `seek_frame`, `screenshot`).

## Building blocks

- `sx.add(fn)` on screen from now; `sx.remove(fn)`. `sx.play(*anims, duration=1, ease="smooth", lag=0)` runs
  animations together; `sx.Lagged` / `sx.Chain` stagger and chain them.
- Appear: `sx.Write` (outlines traced, then fills), `sx.Create`, `sx.FadeIn(fn, shift=…)`, `sx.Grow`,
  `sx.GrowArrow`, `sx.Type` (code). Leave: `sx.FadeOut`, `sx.Uncreate`, `sx.Unwrite`.
- Change: `sx.TransformMatchingTex(a, b, key_map={…})` rewrites an equation (shared symbols glide, new ones
  fade); `sx.Transform(a, b)` morphs shapes (`with sx.key("x"):` pairs parts); `sx.MoveTo`, `sx.Rotate`,
  `sx.Scale`, `sx.CrossFade`. Emphasis: `sx.Indicate`, `sx.Circumscribe`.
- Values: `x = sx.Value(0)`; a drawing reads `x()`; `sx.play(x.to(3))`. Numbers: `sx.decimal`.
- Camera: `sx.camera(center=, zoom=, rotation=, duration=)`; 3D: `sx.Camera3D` with `sx.orbit`.
- Or a scene of time: `sx.Anim(name, W, H, scene, duration=4)`, `scene(t)`, t in [0, 1).
- Narration: `with sx.voiceover(text="…") as d:` runs the block while the line plays (captions; a draft voice
  until a recording replaces it). Sounds, soundtracks: `python_help("sound")`.

## Craft

- Easing: `smooth` for most moves, `linear` for constant spins and flows; no bounce unless asked.
- Holds: `sx.wait(0.6–1.5)` after every beat; longer before the end.
- `glow=True` marks the subject; never glow everything. `sx.finish("film")` grades the frame.
- Text: reveal at reading speed (a short equation ~1–1.5 s with `sx.Write`), never several labels at once.
- Morph only when one thing changes form: an equation rewritten (a term moves, cancels or is substituted), a
  shape deforming, a graph laid out anew. A new statement (an estimator, a closed form, an answer) is written
  below the old one, as a derivation, or replaces it. `check_animation` reports morphs between unrelated
  equations: fix them.
- No overlaps at any moment: old parts leave or move before new ones take their place.
- Labels on moving things: `sx.callout(text, x, y)` (never a label re-placed by hand in each frame): its place is
  planned for the whole animation, so it holds still and keeps clear; `sx.keep_clear(points)` for regions drawn as
  one path or image (3D solids, pictures).
- `check_animation` also lists labels that hop (jump away and straight back) or blink: fix them with callouts.
- A final picture the user gives: land the last beat on it and compare the last frame.
- 30 fps; most beats 0.6–2 s.

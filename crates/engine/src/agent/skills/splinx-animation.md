---
name: splinx-animation
description: Animations in Splinx (explainers, equation morphs, geometry in motion, camera moves, data over time). Use when the user asks for an animation, a moving figure, a morph or anything played on Splinx's timeline.
---

# Animations in Splinx

An animation is a Python script run with `script_run`; it records into the Script panel's timeline. Export only
with `timeline_export`.

## Workflow: storyboard → build → review → refine

1. **Storyboard** the beats (what appears, changes, holds), one idea each. Ask one question card when style,
   length or content is open; recommend about 6–12 s.
2. **Call `find_examples`** with the request first and adapt the closest example (`get_example` reads one).
   **Build** a sequence: drawing functions per part, one `label=`ed `sx.play` or `sx.wait` per beat (labels
   become timeline segments). Check layout fast with `script_run` `quick: true`, then one full run.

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
   off-canvas or tiny labels, flicker; `compare_to` a reference). Keep frame counts modest: images cost context.
   The timeline holds 5400 frames; longer animations preview fewer but export every frame, so never lower `fps`
   for it. Headless stills: `python -m splinx render script.py --frames 1,900,last --sheet /tmp/s.png`.
4. **Refine** and review again until clean. One moment in detail: `timeline_control` (`seek_frame`) and
   `screenshot`.

## Building blocks

- `sx.add(fn)` on screen from now; `sx.remove(fn)`. `sx.play(*anims, duration=1, ease="smooth", lag=0)` runs
  animations together; `sx.Lagged` / `sx.Chain` stagger and chain them.
- Appear: `sx.Write` (outlines traced, then fills), `sx.Create`, `sx.FadeIn(fn, shift=…)`, `sx.Grow`,
  `sx.GrowArrow`, `sx.Type` (code). Leave: `sx.FadeOut`, `sx.Uncreate`, `sx.Unwrite`.
- Change: `sx.Transform(a, b)` morphs drawings (LaTeX glyph by glyph; `with sx.key("x"):` pairs parts),
  `sx.MoveTo`, `sx.Rotate`, `sx.Scale`, `sx.CrossFade`. Emphasis: `sx.Indicate`, `sx.Circumscribe`.
- Values: `x = sx.Value(0)`; a drawing reads `x()`; `sx.play(x.to(3))`. Numbers: `sx.decimal`.
- Camera: `sx.camera(center=, zoom=, rotation=, duration=)`; 3D: `sx.Camera3D` with `sx.orbit`.
- A scene as a function of time instead: `sx.Anim(name, W, H, scene, duration=4)`, `scene(t)` with t in [0, 1).
- Narration: `with sx.voiceover(text="…") as d:` runs the block while the line plays (`d`: its length), then
  waits for its end; the text becomes captions. Without a file the computer's voice speaks it, a draft the user
  can replace with a recording. Sounds, soundtracks, captions: `python_help("sound")`.

## Craft

- Easing: `smooth` for most moves, `linear` only for constant spins and flows, `out_cubic` for arrivals. No
  bounce or elastic unless asked.
- Holds: `sx.wait(0.6–1.5)` after every beat; longer before the end.
- `glow=True` marks the subject; never glow everything. `sx.finish("film")` grades the frame.
- Text: reveal at reading speed (a short equation ~1–1.5 s with `sx.Write`), never several labels at once.
- No overlaps at any moment: old parts leave or move before new ones take their place.
- A final picture the user specifies: land the last beat on it (`loop=False`) and compare the last frame.
- 30 fps; most beats 0.6–2 s.

---
name: splinx-animation
description: Animations in Splinx (explainers, equation morphs, geometry in motion, camera moves, data over time). Use when the user asks for an animation, a moving figure, a morph or anything played on Splinx's timeline.
---

# Animations in Splinx

An animation is a Python script run with `script_run`: it records into the Script panel's timeline and plays in
the app. Never export frames, GIFs or videos elsewhere; export with `timeline_export`.

## Workflow: storyboard → build → review → refine

1. **Storyboard.** Write the beats as a short list (what appears, what changes, what holds), one idea per beat.
   Ask one question card when style, length or content is open; recommend about 6–12 s.
2. **Call `find_examples`** with the request first and adapt the closest example (`get_example` reads one).
   **Build** a sequence: drawing functions per part, then one `sx.play` or `sx.wait` per beat, each `label=`ed
   (labels become the timeline's segments). **Check layout fast:** `script_run` `quick: true` (every 3rd frame,
   half resolution), then one full run.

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

3. **Review** (required before you finish): `timeline_contact_sheet` shows 8–12 frames side by side;
   `check_animation` reports overlaps, off-canvas or tiny labels per frame range and one-frame flicker, and with
   `compare_to` the last frame against a reference image. Keep frame counts modest: images cost context.
   The timeline holds up to 5400 frames (three minutes at 30 fps); a longer animation previews fewer frames over
   the same duration, while its export (mp4, gif…) still renders every frame at the script's fps, so never lower
   `fps` for the timeline's sake. Frames beyond what it shows: `python -m splinx render script.py --frames
   1,900,last --sheet /tmp/sheet.png` (headless). Slow frames: `python -m splinx profile script.py`.
4. **Refine** timing and layout, run again, review again until both are clean. For one moment in detail:
   `timeline_control` (`segment`, `seek_frame`) and `screenshot`.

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
- Narration and sound: `with sx.voiceover("vo/01.m4a", "what it says") as d:` plays a recorded line from now,
  the block's animations run while it speaks (time them by `d`, its length) and the sequence waits until it ends;
  `sx.sound(path)` places a sound effect; `sx.Anim(…, audio=path)` adds a soundtrack. MP4, MOV and WebM exports
  carry them all in their audio track. The app's timeline plays silently. Give each voiceover its `text`: it
  becomes the captions (a subtitle track in the exports, `a.srt()`, or `captions=True` drawn on the frames).
  Without a recording, `sx.voiceover(text="…")` speaks the line in the computer's voice: draft every narrated
  explainer this way so its timing is real, and say the user can swap in recorded files later.

## Craft

- Easing: `smooth` for most moves, `linear` only for constant spins and flows, `out_cubic` for arrivals. No
  bounce or elastic unless asked.
- Holds: `sx.wait(0.6–1.5)` after every beat so it can be read; longer before the end.
- Text: reveal at reading speed (a short equation ~1–1.5 s with `sx.Write`), never several labels at once.
- No overlaps at any moment: old parts leave or move before new ones take their place.
- Exact end frame when the user specifies the final picture: build the last beat to land on it and keep
  `loop=False` (a sequence's default); compare the last frame with a screenshot.
- 30 fps; most beats 0.6–2 s.

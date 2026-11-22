---
name: splinx-motion
description: Motion that stays editable in Splinx's app: keyframes, expressions, markers on narration words, camera moves, sound cues and native video export of a document. Use when the user wants an animation they can retime or adjust on the Timeline, or edits an animated document.
---

# Editable motion in Splinx

Objects are drawn once; keys and expressions change them, editable on Window › Timeline (unlike per-frame
`splinx-animation` scripts). Prefer this for explainers.

## Workflow

1. **Storyboard** the beats (ask when style or length is open).
2. **Build** with a persistent scene: objects drawn once, each `play` written as keys.

```python
from splinx import draw as sx
from splinx.anim import persist as p, keys

with p.Scene("intro", 640, 360) as sc:
    dot = sx.circle(120, 180, 16, fill="#3B5BDB", stroke=None)
    sc.play(p.fade_in(dot), duration=0.6, label="appear")
    sc.play(p.move(dot, dx=400), duration=1.2, label="travel")
    keys.expression(dot, "y", "value + 6 * sin(tau * t)")
    sc.wait(0.8)
    sc.export("intro.mp4")
```

   Or commands on an open document: `anim.setKey {ids, prop, t, value, ease}`, `anim.setExpression {ids, prop,
   expr}`, `anim.settings {duration, fps, loop, workArea}`.
3. **Review** (required): `anim.renderFrames {dir, fps: 4}`, look at the frames; `anim.onion {path, t}` shows
   spacing; `anim.valueAt`/`anim.boundsAt {id, t}` say where things are.
4. **Export**: `anim.export {path}` (.mp4/.webm/.gif/.mov, with sound),
   `anim.exportLottie {path}`; several: `anim.queue.add {preset: 1080p|gif|lottie, path}`, `anim.queue.run`.

## Properties

x, y, rotation, scale, scaleX, scaleY, opacity (%), fill, stroke, strokeWidth, `z` (3D), `path`/`maskPath`
(shape keys), `text` (hold), `effect:<effect>:<param>` (e.g. `effect:path.trim:end` draws on), `repeat:<name>`,
`along`, `dashOffset`, `gradientStop:<i>`, `gradientColor:<i>`, `effectColor:<effect>:<param>`, `pathStart`.

## Timing to narration

`anim.marker.set {name, t}` names a beat; `anim.marker.fromNarration` marks every spoken word. Expressions read
them: `linear(since('agent'), 0, 0.6, 0, 120)`. `sc.at_word("agent")` ties the next beats to it. Sounds too: `anim.sound {sound: "whoosh", at: "agent"}`, `sc.sound("chime")`.

## More moves

- Expressions: `wiggle(3, 5)`, `loop('cycle')`, `prop(12, 'x')`, `amp('music', 0.1)` (sound 0–1; `anim.audioToKeys`). On
  text: `"{linear(t,0,2,0,1250):,.0f} users"` counts.
- `anim.parent {ids, parent}`, `anim.null {x, y}`: follow another object.
- `object.anchor {ids, at: "bottom"}`: turn and scale about that point.
- `anim.preset.apply {ids, name: popIn|fadeIn|slideIn|drawOn|wipeOn|typewriter|countUp, t}`; `anim.preset.save`.
- `anim.span {ids, in, out}` (exists only then); `anim.slide {ids, by}`; `anim.sequence {ids, overlap}`.
- `anim.matte {ids, matte, mode: alpha|luma}`: seen through another object.
- `anim.echo {ids, copies, interval}`: fading trail. `anim.wobble {ids, kind: roughen|zigZag, speed}`: drifting outline. `anim.wiggle {ids, prop, frequency, amount}`, `anim.smooth
  {ids, prop, tolerance}`, `anim.sketch {ids, points}`.
- `anim.followPath {ids, path, orient}`; `anim.clip.make`/`clock`: reused motion; `anim.clip.control {symbol, name, target, prop}`, `anim.clip.set {ids, values}`: per-instance texts, colours (key `control:<name>`).
- 3D: `object.place3d {ids, z, face}` in a `threeD.scene`; `camera.frame {ids, t}` keys a camera move; `camera.focus {ids, t}`: depth of field.
- Page camera: `anim.camera.key {t, x, y, zoom}`, `anim.camera.fit {ids, t}`, `anim.camera.depth {ids, depth | attached}`.
- `anim.bake {ids, prop}`: expression → few keys. `anim.easyEase`, `anim.rove`, `anim.autoBezier`,
  `anim.velocity {ids, prop, t, speedIn, speedOut}`.
- x/y keys curve; `anim.motionPath {ids, t, mode: corner}` straightens.
- Keys as `[{id, prop, t}]`: `anim.moveKeys`, `anim.copyKeys`/`pasteKeys`, `anim.timeReverse`;
  `anim.exponentialScale` for a steady zoom.

## Craft

Ease every move (`back`, `bounce`, `spring` for landings); hold 0.6–1.5 s after each beat; one idea at a time;
nothing overlaps; labels on moving things hold still (`sx.callout`).

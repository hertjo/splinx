---
name: splinx-motion
description: Motion that stays editable in Splinx's app: keyframes, expressions, markers on narration words, camera moves, sound cues and native video export of a document. Use when the user wants an animation they can retime or adjust on the Timeline, or edits an animated document.
---

# Editable motion in Splinx

Unlike a frame-by-frame script (`splinx-animation`), objects are drawn once into a document and *tracks* change
their properties: keys (time, value, ease) and, for numbers, expressions. Every key can be dragged on Window ›
Timeline, and the engine renders the video itself. Prefer this for explainers and anything the user will retime.

## Workflow

1. **Storyboard** the beats; ask one question card when style or length is open.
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

   Or the commands on an open document: `anim.setKey {ids, prop, t, value, ease}`, `anim.setExpression
   {ids, prop, expr}`, `anim.settings {duration, fps, loop, workArea}`.
3. **Review** (required): `anim.renderFrames {dir, fps: 4}` (a few frames per second) and look at them;
   `anim.valueAt {id, prop, t}` and `anim.boundsAt {id, t}` say where things are. Fix and review again.
4. **Export**: `anim.export {path}` (.mp4, .webm, .gif, .mov) with the document's sound (`audio: false`,
   or a file), `anim.exportLottie {path}` for the web.

## Properties

x, y, rotation, scale, scaleX, scaleY, opacity (%), fill, stroke, strokeWidth, `z` (placed in 3D), `path` and
`maskPath` (shape keys), `text` (hold keys), `effect:<effect>:<param>` (any live effect number, e.g.
`effect:path.trim:end` draws a path on), `repeat:<name>`, `along` (follow path, %), `dashOffset`
(marching dashes), `gradientStop:<i>`, `gradientColor:<i>`, `effectColor:<effect>:<param>`, `pathStart`.

## Timing to narration

`anim.marker.set {name, t}` names a beat; `anim.marker.fromNarration` puts a marker on every spoken word.
Expressions read them: `linear(since('agent'), 0, 0.6, 0, 120)`. In a scene, `sc.at_word("agent")` ties the next
beats to the word, so re-voiced narration moves them without edits. Sounds the same way:
`anim.sound {sound: "whoosh", at: "agent", offset}`, `sc.sound("chime")`.

## More moves

- Expressions: `wiggle(3, 5)`, `loop('cycle')`, `prop(12, 'x')`; `anim.checkExpression` lists them all.
- `anim.parent {ids, parent}`, `anim.null {x, y}`: follow another object's motion; turn groups about a pivot.
- `object.anchor {ids, at: "bottom"}`: turn and scale about that point (bars grow from their baseline).
- `anim.followPath {ids, path, orient}`: live on a path. `anim.clip.make` and `anim.clip.clock`: reused motion
  with its own clock.
- 3D: `object.place3d {ids, z, face: true}` in a `threeD.scene` group; `camera.frame {ids, t}` keys the
  camera's target and zoom on members (several times: a camera move).
- `anim.bake {ids, prop}`: an expression or dense keys into a few linear keys. `anim.easyEase`, `anim.rove`.
- Keys as `[{id, prop, t}]`: `anim.moveKeys`, `anim.copyKeys`/`pasteKeys`, `anim.timeReverse`, `anim.exponentialScale`.

## Craft

Ease every move (`back`, `bounce`, `spring` for arrivals that land; `linear` only for constant flows and spins); hold 0.6–1.5 s after each beat; one idea at a time;
nothing overlaps at any moment; labels on moving things hold still (`sx.callout`).

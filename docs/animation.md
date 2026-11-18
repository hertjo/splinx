# Keyframe animation

Animate a document's objects without writing a script: move, turn, scale, fade and recolour them over time, and
animate any number in a live effect (a 3D object's turn, its fog's drift). The script animations of the Script
panel (`sx.Anim`) stay as they are; this is the same idea for the canvas, saved in the document.

## The model (`splinx_doc::animation`)

A document may carry an `Animation`: its `duration` (s), `fps`, whether it `loops`, and `tracks`. A track is one
object's one property and its keys; a key is a time, a value and the ease of the stretch that follows it.

| Property | Value | Meaning |
|---|---|---|
| `x`, `y` | pt | moved from the rest pose (right, down) |
| `rotation` | ° | turned about the centre of the rest bounds (counter-clockwise on the page) |
| `scale`, `scaleX`, `scaleY` | × | scaled about the rest centre (1: as drawn; strokes scale with it) |
| `opacity` | % (0–100) | the object's opacity, in percent as in every other command (stored as 0–1; a value of 0–1 is still read as a fraction, a deprecated form that `anim.setKey` flags with `deprecated` in its result) |
| `fill`, `stroke` | colour | a solid fill or stroke colour |
| `strokeWidth` | pt | the stroke's width |
| `effect:<id>:<path>` | number | a number in a live effect's parameters, e.g. `effect:threeD.extrude:rotateY`, `effect:threeD.scene:fog.smokeTime` |

The document as drawn is the **rest pose**. `Animation::frame(doc, t)` gives the document at time `t`: the transform
offsets become one affine per object, $T(x, y)\,T(c)\,R(-\theta)\,S(s\,s_x, s\,s_y)\,T(-c)$ about the rest centre
$c$, applied to its geometry as Object › Transform does; the value properties are set. Only the animated objects are
copied (the document's nodes are shared `Arc`s), so a frame costs about what its objects cost to transform.

**Between keys.** Before the first key a track holds the first value, after the last the last. Between keys $k_i$
and $k_{i+1}$ the value is $v_i + (v_{i+1} - v_i)\,e\!\left(\frac{t - t_i}{t_{i+1} - t_i}\right)$ for the ease $e$ of
$k_i$: `linear` ($x$), `smooth` ($3x^2 - 2x^3$, the default), `in` ($x^3$), `out` ($1 - (1-x)^3$), `hold` (0 until
the next key), or `cubic-bezier(x1, y1, x2, y2)` as in CSS (the curve's parameter found by Newton's method, by
bisection where it stalls). Colours move in OKLab, so red to blue passes through a clear purple rather than RGB's
dark one.

## Commands

| Command | Does |
|---|---|
| `anim.setKey {ids?, prop, t, value?, ease?}` | a key on each object; without `value`, the value it has there now |
| `anim.removeKey {ids?, prop?, t}` | removes the keys at `t` |
| `anim.moveKey {ids?, prop?, from, to}` | moves the keys at one time to another |
| `anim.setEase {ids?, prop?, t, ease}` | how the value moves on from the keys at `t` |
| `anim.settings {duration?, fps?, loop?}` | the timeline |
| `anim.clear {ids?, prop?}` | removes tracks (all: the animation) |
| `anim.followPath {ids?, path?, from?, to?, orient?, keys?}` | the objects travel along a path (evenly fast; turning with it with `orient`); without `path`, the route is picked from the selection as the Timeline picks it (see the guide's Follow Path) |
| `anim.list {ids?}`, `anim.valueAt {id, prop, t}` | read it |

Each change is one undo step; a key past the end lengthens the timeline.

## Plan

1. **Model and commands** (done): the animation in the document, frames at any time, `anim.*`.
2. **Timeline panel** (done): a playhead, play / pause / loop, the length; the canvas shows the document at the playhead;
   the selected objects' tracks with their keys as diamonds to click, drag and delete; a key button per property.
3. **Auto-key** (done): with Record on, moving, turning, scaling, fading or recolouring an object on the canvas at the
   playhead sets keys instead of changing the rest pose.
4. **Ease editor** (done): a curve to drag for the selected key's cubic Bézier, and presets.
5. **Motion paths** (done): an object's path through time drawn on the canvas, its key points draggable; follow a drawn path
   (with orientation).
6. **Export** (done): the animation as MP4, WebM, GIF or WebP, and in slides.

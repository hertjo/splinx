"""Keyframes and expressions on a document's objects: motion that stays editable in the app.

A scene drawn frame by frame (``sx.Anim``) is redrawn for every frame; keyframes and expressions instead belong to
the document. Each object keeps its properties as it is drawn (its rest pose), and a *track* per property says how
that changes over time: *keys* (a time and a value each, eased from one to the next) and, for numbers, an
*expression*, a formula evaluated at every frame from the time, the keyed value and other properties:

    from splinx import draw as sx
    from splinx.anim import keys

    with sx.doc("bob", 300, 120):
        ball = sx.circle(40, 60, 12, fill="#3B5BDB")
        keys.key(ball, "x", 0, 0, ease="linear")
        keys.key(ball, "x", 2, 220)                                  # 220 pt right over 2 s
        keys.expression(ball, "y", "-20 * abs(sin(pi * t))")       # and a bounce on the way

The same document plays on the app's Timeline (Window › Timeline), where every key can be dragged and every
expression edited. The engine commands are ``anim.*``; the expression language is described by
:func:`language` and in the guide's Expressions page.
"""
from __future__ import annotations

__all__ = ["key", "expression", "check", "language", "value_at", "settings", "switches", "matte", "listing", "clear", "easy_ease", "rove", "motion_path", "velocity", "auto_bezier", "echo", "wobble", "puppet", "particles", "wiggle", "smooth", "sketch",
           "bake", "move_keys", "copy_keys", "paste_keys", "time_reverse", "exponential_scale", "span", "slide", "sequence", "apply_preset", "save_preset", "presets", "remove_preset", "audio_envelope", "audio_to_keys"]


def _session():
    from ..draw import session
    return session()


def _ids(obj) -> list[int]:
    objs = obj if isinstance(obj, (list, tuple)) else [obj]
    return [o.id if hasattr(o, "id") else int(o) for o in objs]


def _flush(s):
    if hasattr(s, "flush"):
        s.flush()


def key(obj, prop: str, t: float, value=None, ease: str | None = None) -> dict:
    """Set a keyframe on ``obj`` (an object, its id, or a list of them) at time ``t`` seconds (``anim.setKey``).

    ``prop`` is ``"x"``, ``"y"`` (points from the rest pose), ``"rotation"`` (degrees), ``"scale"``, ``"scaleX"``,
    ``"scaleY"``, ``"opacity"`` (0–100), ``"fill"``, ``"stroke"`` (``"#rrggbb"``), ``"strokeWidth"``,
    ``"effect:<effect id>:<param>"``, or ``"path"`` / ``"maskPath"`` (an outline as SVG path data: shape keys, see
    :mod:`splinx.anim.shapekeys`). Left out, ``value`` is what the object has there now. ``ease`` shapes the way
    to the next key: ``"linear"``, ``"smooth"`` (the default), ``"in"``, ``"out"``, ``"hold"`` or
    ``"cubic-bezier(x1,y1,x2,y2)"``. Returns ``{keys}``."""
    s = _session()
    p = {"ids": _ids(obj), "prop": prop, "t": t}
    if value is not None:
        p["value"] = value
    if ease is not None:
        p["ease"] = ease
    _flush(s)
    return s.ex("anim.setKey", **p)


def expression(obj, prop: str, expr: str | None) -> dict:
    """Give a property of ``obj`` an expression (``anim.setExpression``); ``None`` or ``""`` removes it.

    The expression is evaluated at every frame: ``t`` is the time in seconds and ``value`` the keyed value (the value
    as drawn when there are no keys), so ``"value + 8 * sin(tau * t)"`` bobs around the keys, ``"wiggle(3, 5)"``
    jitters by up to 5 about three times a second, ``"loop('cycle')"`` repeats the keys after the last one and
    ``"prop(12, 'x') / 2"`` follows object 12 at half the distance. On ``"fill"`` or ``"stroke"`` it gives a colour:
    ``"mix(value, '#E8590C', easeExpoOut(since('wrap'), 0, 0.4, 0, 1))"`` turns orange as the word is said. Errors name
    the line and column; expressions that would read each other in a circle are refused. Returns ``{set}`` or
    ``{removed}``."""
    s = _session()
    _flush(s)
    return s.ex("anim.setExpression", ids=_ids(obj), prop=prop, expr=expr)


def check(expr: str, obj=None, prop: str | None = None, t: float = 0.0) -> dict:
    """Compile ``expr`` without setting it (``anim.checkExpression``).

    Returns ``{ok: True, constant, reads}`` (``reads``: the properties it reads) or ``{ok: False, error, line,
    column}``; with ``obj`` and ``prop`` also ``value``, what it would give at time ``t``."""
    s = _session()
    p = {"expr": expr}
    if obj is not None:
        p["id"] = _ids(obj)[0]
    if prop is not None:
        p["prop"] = prop
        p["t"] = t
    _flush(s)
    return s.ex("anim.checkExpression", **p)


def language() -> dict:
    """The names (``t``, ``value``, ``frame``…) and functions (``sin``, ``linear``, ``wiggle``, ``loop``, ``prop``…) an
    expression can use, each with a line about it: ``{names: [{name, about}], functions: [{name, args, about}]}``."""
    return _session().ex("anim.checkExpression")


def value_at(obj, prop: str, t: float):
    """``obj``'s ``prop`` at time ``t``, after its keys and expression, as frames draw it (``anim.valueAt``)."""
    s = _session()
    _flush(s)
    return s.ex("anim.valueAt", id=_ids(obj)[0], prop=prop, t=t)


def settings(duration: float | None = None, fps: float | None = None, loop: bool | None = None, work_area=None,
             hide_shy: bool | None = None) -> dict:
    """The document animation's length (s), frame rate and looping (``anim.settings``); with no arguments, read them.

    ``work_area=(from, to)`` sets the work area, the stretch that plays on the Timeline and that exports render when
    given no times; ``work_area=False`` clears it. ``hide_shy=True`` leaves shy objects' rows out of the Timeline
    (see :func:`switches`)."""
    p = {k: v for k, v in (("duration", duration), ("fps", fps), ("loop", loop), ("hideShy", hide_shy)) if v is not None}
    if work_area is False:
        p["workArea"] = None
    elif work_area is not None:
        a, b = work_area
        p["workArea"] = [float(a), float(b)]
    return _session().ex("anim.settings", **p)


def listing(obj=None) -> dict:
    """The tracks (``anim.list``): ``{duration, fps, loop, tracks: [{id, prop, keys: [{t, value, ease}], expr?}]}``,
    of every animated object or of ``obj``."""
    s = _session()
    _flush(s)
    return s.ex("anim.list", **({"ids": _ids(obj)} if obj is not None else {}))


def clear(obj=None, prop: str | None = None) -> dict:
    """Remove tracks (``anim.clear``): all of them, ``obj``'s, or ``obj``'s ``prop``. Returns ``{removed}``."""
    p = {}
    if obj is not None:
        p["ids"] = _ids(obj)
    if prop is not None:
        p["prop"] = prop
    s = _session()
    _flush(s)
    return s.ex("anim.clear", **p)


def easy_ease(obj, prop: str | None = None, t: float | None = None, ease_in: bool = True, ease_out: bool = True,
              influence: float | None = None) -> dict:
    """Easy Ease (``anim.easyEase``): the motion leaves and arrives at the keys at zero speed, the Bézier handles
    beside each key laid flat, ``influence`` percent of each stretch's time long (33.3). ``prop`` (every number
    property) and ``t`` (every key) narrow it. Returns ``{changed}``."""
    p = {"ids": _ids(obj), "in": ease_in, "out": ease_out}
    for k, v in (("prop", prop), ("t", t), ("influence", influence)):
        if v is not None:
            p[k] = v
    s = _session()
    _flush(s)
    return s.ex("anim.easyEase", **p)


def rove(obj, prop: str | None = None) -> dict:
    """Rove across time (``anim.rove``): re-time the keys between the first and the last so ``obj`` moves through
    them at one constant speed (position by default: x and y together; or one number property). Returns
    ``{retimed}``."""
    p = {"ids": _ids(obj)}
    if prop is not None:
        p["prop"] = prop
    s = _session()
    _flush(s)
    return s.ex("anim.rove", **p)


def motion_path(obj, t: float | None = None, mode: str | None = None, tangent_in=None, tangent_out=None) -> list:
    """The path ``obj`` travels between its position keys (``anim.motionPath``), when its x and y keys sit at the
    same times with the same eases: a curve through every key point, the object placed along it by length.

    ``mode="auto"`` (the default for every key) works each key's handles out from its neighbours, a smooth curve;
    ``mode="corner"`` removes them, so straight lines meet at the key. ``tangent_in`` / ``tangent_out`` set a
    key's handles by hand, ``(dx, dy)`` in pt from its point (give one and the other turns to stay opposite).
    ``t`` names one key (default: every key). With none of these it only reads. Returns the paths:
    ``[{id, keys: [{t, x, y, in, out, auto}], length}]``."""
    p = {"ids": _ids(obj)}
    if t is not None:
        p["t"] = t
    if mode is not None:
        p["mode"] = mode
    if tangent_in is not None:
        p["in"] = list(tangent_in)
    if tangent_out is not None:
        p["out"] = list(tangent_out)
    s = _session()
    _flush(s)
    return s.ex("anim.motionPath", **p)["paths"]


def velocity(obj, prop: str, t: float, speed_in: float | None = None, speed_out: float | None = None,
             influence_in: float | None = None, influence_out: float | None = None, continuous: bool = False) -> list:
    """The speed at which ``prop`` of ``obj`` arrives at and leaves its key at ``t`` (``anim.velocity``), in units
    per second (``prop="position"``: pt/s along the motion path), with each side's *influence*: how far, in percent
    of the stretch's time, its handle reaches. Give speeds or influences to set them; ``continuous=True`` gives
    the side left out the same speed, so the motion goes through the key without a jolt. Returns
    ``[{id, t, in: {speed, influence}, out: {…}}]`` (``None`` for a side without a stretch)."""
    p = {"ids": _ids(obj), "prop": prop, "t": t}
    for k, v in (("speedIn", speed_in), ("speedOut", speed_out), ("influenceIn", influence_in),
                 ("influenceOut", influence_out)):
        if v is not None:
            p[k] = v
    if continuous:
        p["continuous"] = True
    s = _session()
    _flush(s)
    return s.ex("anim.velocity", **p)["keys"]


def auto_bezier(obj, prop: str | None = None, t: float | None = None) -> dict:
    """Auto-Bézier keys (``anim.autoBezier``): ``obj`` moves through each inner key without stopping, at the
    speed of the line from the key before to the key after (influence a third). ``prop`` (default: every number
    property; ``"position"`` along the motion path) and ``t`` (default: every inner key) narrow it. Returns
    ``{changed}``."""
    p = {"ids": _ids(obj)}
    if prop is not None:
        p["prop"] = prop
    if t is not None:
        p["t"] = t
    s = _session()
    _flush(s)
    return s.ex("anim.autoBezier", **p)


def echo(obj, copies: int | None = None, interval: float | None = None, opacity: float | None = None,
         decay: float | None = None, remove: bool = False) -> list:
    """A trail of copies of ``obj`` as it was moments before (``anim.echo``): ``copies`` of it (4), each
    ``interval`` seconds further back (0.06), behind it; the nearest at ``opacity`` percent of its own opacity (50)
    and each further one at ``decay`` percent of the one in front (70). Shown wherever it moves: playback, rendered
    frames and video. The numbers are keyable as ``effect:motion.echo:/copies`` and so on. ``remove=True`` takes it
    off. Returns ``[{id, copies, interval, opacity, decay}]``."""
    p = {"ids": _ids(obj)}
    for k, v in (("copies", copies), ("interval", interval), ("opacity", opacity), ("decay", decay)):
        if v is not None:
            p[k] = v
    if remove:
        p["remove"] = True
    s = _session()
    _flush(s)
    return s.ex("anim.echo", **p)["echoes"]


def wobble(obj, kind: str = "roughen", speed: float | None = None, size: float | None = None,
           detail: float | None = None, ridges: float | None = None, seed: int | None = None,
           remove: bool = False) -> list:
    """Make ``obj``'s outline move smoothly over time (``anim.wobble``): ``kind="roughen"`` drifts a rough outline
    from one random shape to the next, ``"zigZag"`` sends ridges travelling along the path, ``speed`` phases a second
    (2). ``size``, ``detail``, ``ridges`` and ``seed`` set the effect's own numbers. The phase is keyable as
    ``effect:distort.roughen:/phase``. ``remove=True`` takes it off. Returns ``[{id, effect, speed}]``."""
    p = {"ids": _ids(obj), "kind": kind}
    for k, v in (("speed", speed), ("size", size), ("detail", detail), ("ridges", ridges), ("seed", seed)):
        if v is not None:
            p[k] = v
    if remove:
        p["remove"] = True
    s = _session()
    _flush(s)
    return s.ex("anim.wobble", **p)["wobbles"]


def puppet(obj, pins=None, add=None, pin: int | None = None, to=None, t: float | None = None,
           remove_pin: int | None = None, resolution: float | None = None, expand: float | None = None,
           ease: str | None = None, remove: bool = False) -> list:
    """Live puppet pins (``anim.puppet``): pins on ``obj``'s outline bend it as rigidly as possible while the drawn
    outline stays as it is. ``pins=[(x, y), …]`` places pins at page points (``"auto"``, or the first call without
    pins: the centre and the end of each limb); ``add=(x, y)`` adds one; ``pin=i, to=(x, y)`` moves pin ``i`` so it
    lands there, keyed at ``t`` when given (``ease`` for that key), else as its rest offset; ``remove_pin=i`` takes one
    off; ``remove=True`` takes the effect off. Each pin's offsets are keyable as ``effect:distort.puppet:/pins/0/dx``
    and ``/dy``. Returns ``[{id, pins: [{x, y, at, keyed}]}]`` (``at``: where each pin is at ``t``)."""
    p = {"ids": _ids(obj)}
    if pins is not None:
        p["pins"] = pins if isinstance(pins, str) else [[float(x), float(y)] for x, y in pins]
    if add is not None:
        p["add"] = [float(add[0]), float(add[1])]
    if pin is not None:
        p["pin"] = int(pin)
    if to is not None:
        p["to"] = [float(to[0]), float(to[1])]
    for k, v in (("t", t), ("removePin", remove_pin), ("resolution", resolution), ("expand", expand), ("ease", ease)):
        if v is not None:
            p[k] = v
    if remove:
        p["remove"] = True
    s = _session()
    _flush(s)
    return s.ex("anim.puppet", **p)["puppets"]


def particles(obj, shape: str | None = None, symbol: str | None = None, t: float | None = None,
              remove: bool = False, **numbers) -> list:
    """Vector particles (``anim.particles``): ``obj`` becomes an emitter that sends out ``shape="dot"`` (round, its
    fill), ``"copy"`` (copies of itself) or ``"symbol"`` (instances of ``symbol``; a clip plays from each particle's
    birth). Numbers by keyword: ``rate`` (per s), ``speed`` (pt/s), ``speedVar`` (%), ``direction`` (deg, 90 up),
    ``spread`` (deg), ``gravity`` (pt/s gained each second, downwards), ``life`` (s), ``lifeVar`` (%), ``spin`` (deg/s), ``size``, ``sizeEnd``
    (pt), ``opacity``, ``opacityEnd`` (%), ``seed``, ``prewarm`` (s: start as if it had been emitting that long); also ``from_="box"`` and ``emitter=True`` (keep the object shown).
    Each is keyable as ``effect:motion.particles:/<name>``. Every frame is worked out from the time alone.
    ``t`` counts the particles alive then; ``remove=True`` takes it off. Returns ``[{id, params, alive}]``."""
    p = {"ids": _ids(obj)}
    if shape is not None:
        p["shape"] = shape
    if symbol is not None:
        p["symbol"] = symbol
    if t is not None:
        p["t"] = t
    if "from_" in numbers:
        p["from"] = numbers.pop("from_")
    p.update(numbers)
    if remove:
        p["remove"] = True
    s = _session()
    _flush(s)
    return s.ex("anim.particles", **p)["emitters"]


def wiggle(obj, prop: str, start: float | None = None, end: float | None = None, frequency: float | None = None,
           amount: float | None = None, seed: int | None = None, smooth: bool = True) -> list:
    """The wiggler (``anim.wiggle``): random keys on top of ``prop`` of ``obj`` (``"position"``: x and y together)
    between ``start`` and ``end`` (default its first and last key), ``frequency`` a second (5), each up to
    ``amount`` from the curve (10, in the property's units). The keys in between are replaced; the ends keep the
    curve's values. ``seed`` picks the wiggle (the same seed, the same wiggle); ``smooth=False`` gives linear keys,
    a jitter. Returns ``[{id, added}]``."""
    p = {"ids": _ids(obj), "prop": prop}
    for k, v in (("from", start), ("to", end), ("frequency", frequency), ("amount", amount), ("seed", seed)):
        if v is not None:
            p[k] = v
    if not smooth:
        p["smooth"] = False
    s = _session()
    _flush(s)
    return s.ex("anim.wiggle", **p)["keys"]


def smooth(obj, prop: str, start: float | None = None, end: float | None = None, tolerance: float | None = None) -> list:
    """The smoother (``anim.smooth``): replace the keys of ``prop`` (``"position"``: x and y) between ``start``
    and ``end`` with as few auto-Bézier keys as keep the curve within ``tolerance`` (1, in the property's units) of
    what it was at every frame. Returns ``[{id, before, after}]``: the keys there before and after."""
    p = {"ids": _ids(obj), "prop": prop}
    for k, v in (("from", start), ("to", end), ("tolerance", tolerance)):
        if v is not None:
            p[k] = v
    s = _session()
    _flush(s)
    return s.ex("anim.smooth", **p)["keys"]


def sketch(obj, points, tolerance: float | None = None) -> dict:
    """Motion sketch (``anim.sketch``): position keys for ``obj`` from ``points``, ``[(t, x, y), …]`` in time order:
    where its centre should be on the page at each time, as a drag recorded while playing. The fewest auto-Bézier
    keys that keep its path within ``tolerance`` points (1). Returns ``{keys, from, to}``."""
    p = {"ids": _ids(obj), "points": [list(q) for q in points]}
    if tolerance is not None:
        p["tolerance"] = tolerance
    s = _session()
    _flush(s)
    return s.ex("anim.sketch", **p)


def bake(obj=None, prop: str | None = None, start: float | None = None, end: float | None = None,
         fps: float | None = None, tolerance: float | None = None, samples=None) -> list:
    """Sample a property over time and write it back as linear keys, as few as keep every sample within
    ``tolerance`` (``anim.bake``): an expression, a dense run of keys, or ``samples`` (``[(t, value), …]``, e.g. a
    script's own timeline, for one object and ``prop``) becomes keys to edit. ``obj`` is an object, an id or a list
    (default the selection); ``prop`` one property (default every keyed or expression number property). The
    tolerance is in the property's units: 0.25 pt for x, y, z and stroke width, 0.25° for rotation, 0.5 % for scale
    and opacity by default. Returns ``[{id, prop, samples, keys, maxError}]``."""
    s = _session()
    _flush(s)
    p = {}
    if obj is not None:
        p["ids"] = _ids(obj)
    for k, v in (("prop", prop), ("from", start), ("to", end), ("fps", fps), ("tolerance", tolerance)):
        if v is not None:
            p[k] = v
    if samples is not None:
        p["samples"] = [[float(t), float(v)] for t, v in samples]
    return s.ex("anim.bake", **p)["tracks"]


def _refs(keys) -> list[dict]:
    """``(obj, prop, t)`` triples as the ``keys`` parameter of the ``anim.*`` key commands."""
    return [{"id": _ids(o)[0], "prop": p, "t": float(t)} for o, p, t in keys]


def move_keys(keys, by: float) -> dict:
    """Move keyframes together by ``by`` seconds (``anim.moveKeys``), as dragging a selection on the Timeline does.

    ``keys`` is a list of ``(obj, prop, t)``. Returns ``{moved, keys}`` with where they are now."""
    s = _session()
    _flush(s)
    return s.ex("anim.moveKeys", keys=_refs(keys), by=by)


def copy_keys(keys) -> dict:
    """Copy keyframes (``anim.copyKeys``) for :func:`paste_keys`; ``keys`` is a list of ``(obj, prop, t)``, their
    times kept relative to the earliest. Returns ``{copied, objects, span}``."""
    s = _session()
    _flush(s)
    return s.ex("anim.copyKeys", keys=_refs(keys))


def paste_keys(obj, t: float) -> dict:
    """Paste the copied keyframes onto ``obj`` (an object or a list of them) with the earliest at ``t`` seconds
    (``anim.pasteKeys``). Keys copied from one object go onto each; from several, onto the objects in the same order.
    Returns ``{pasted, keys}``."""
    s = _session()
    _flush(s)
    return s.ex("anim.pasteKeys", ids=_ids(obj), t=t)


def time_reverse(keys) -> dict:
    """Play keyframes backwards (``anim.timeReverse``): per property, the given keys' times mirrored within their
    span, each stretch's ease turned round (Ease in becomes Ease out). ``keys``: a list of ``(obj, prop, t)``.
    Returns ``{reversed}``."""
    s = _session()
    _flush(s)
    return s.ex("anim.timeReverse", keys=_refs(keys))


def exponential_scale(obj, prop: str | None = None, start: float | None = None, end: float | None = None) -> dict:
    """Make a scale change between two keys exponential (``anim.exponentialScale``): equal ratios in equal times, a
    steady zoom, written as few linear keys as stay within 0.25 %. ``prop``: ``"scale"``, ``"scaleX"`` or
    ``"scaleY"`` (each keyed one by default); ``start``/``end``: the keys' times (the track's first and last).
    Returns ``{tracks, keys}``."""
    s = _session()
    _flush(s)
    p = {"ids": _ids(obj)}
    if prop is not None:
        p["prop"] = prop
    if start is not None:
        p["from"] = start
    if end is not None:
        p["to"] = end
    return s.ex("anim.exponentialScale", **p)


def span(obj, start: float | dict | None = None, end: float | dict | None = None, remove: bool = False) -> dict:
    """When ``obj`` (an object or a list of them) exists (``anim.span``): drawn from ``start`` (its in point) up to
    ``end`` (its out point), seconds, and not at all outside them; left out, each keeps its current one (else 0 and
    the timeline's end). Either may be :func:`splinx.anim.markers.at` instead of seconds: tied to a marker (a spoken
    word), it moves with it. ``remove=True``: always there again. Returns ``{spans: [{id, in, out}]}``."""
    s = _session()
    _flush(s)
    p = {"ids": _ids(obj)}
    if start is not None:
        p["in"] = start
    if end is not None:
        p["out"] = end
    if remove:
        p["remove"] = True
    return s.ex("anim.span", **p)


_UNSET = object()


def switches(obj=None, visible: bool | None = None, locked: bool | None = None, solo: bool | None = None,
             shy: bool | None = None, label=_UNSET) -> dict:
    """An object's Timeline switches (``anim.switches``): ``visible`` (the eye), ``locked``, ``solo`` (the Timeline's
    canvas shows only soloed objects; frames and exports show all), ``shy`` (its row is left out while
    ``settings(hide_shy=True)``) and ``label``, a row colour: ``"red"``, ``"orange"``, ``"yellow"``, ``"green"``,
    ``"teal"``, ``"blue"``, ``"purple"``, ``"pink"`` or ``None``. With no values, read them (no ``obj``: every
    object with a switch on). Returns ``{objects: [{id, name, visible, locked, solo, shy, label}], hideShy}``."""
    s = _session()
    _flush(s)
    p = {k: v for k, v in (("visible", visible), ("locked", locked), ("solo", solo), ("shy", shy)) if v is not None}
    if label is not _UNSET:
        p["label"] = label
    if obj is not None:
        p["ids"] = _ids(obj)
    elif not p:
        s.ex("select.set", ids=[])
    return s.ex("anim.switches", **p)


def matte(obj, matte=None, mode: str = "alpha", remove: bool = False) -> dict:
    """Show ``obj`` (an object or a list) through another live object (``anim.matte``): by ``"alpha"`` the matte's
    coverage is their opacity, by ``"luma"`` its brightness; ``"alphaInverted"`` and ``"lumaInverted"`` reverse it.
    The matte keeps its own animation and is not drawn. ``remove=True`` shows them plainly again; with neither
    ``matte`` nor ``remove``, read. Returns ``{mattes: [{id, matte, mode}]}``."""
    s = _session()
    _flush(s)
    p = {"ids": _ids(obj)}
    if remove:
        p["remove"] = True
    elif matte is not None:
        p["matte"] = _ids(matte)[0]
        p["mode"] = mode
    return s.ex("anim.matte", **p)


def slide(obj, by: float) -> dict:
    """Move ``obj`` in time by ``by`` seconds (``anim.slide``): its in and out points and all its keys together.
    Returns ``{moved, spans}``."""
    s = _session()
    _flush(s)
    return s.ex("anim.slide", ids=_ids(obj), by=by)


def sequence(objs, overlap: float = 0.0, start: float | None = None) -> dict:
    """Place ``objs`` one after another (``anim.sequence``): each starts as the one before ends, less ``overlap``
    seconds, its keys moving with it. An object's length is its span, else its keys' stretch, else 1 s. Returns
    ``{spans: [{id, in, out}]}``."""
    s = _session()
    _flush(s)
    p = {"ids": _ids(objs), "overlap": overlap}
    if start is not None:
        p["start"] = start
    return s.ex("anim.sequence", **p)


def apply_preset(obj, name: str, t: float = 0.0, duration: float | None = None) -> dict:
    """Give ``obj`` (an object or a list of them) a preset's motion from ``t`` seconds on (``anim.preset.apply``),
    stretched to ``duration`` if given. Built-ins: ``"popIn"``, ``"fadeIn"``, ``"slideIn"``, ``"drawOn"`` (a path),
    ``"wipeOn"`` (left to right), ``"typewriter"`` and ``"countUp"`` (text); or a name saved with
    :func:`save_preset`. Returns ``{applied, keys, length}``."""
    s = _session()
    _flush(s)
    p = {"ids": _ids(obj), "name": name, "t": t}
    if duration is not None:
        p["duration"] = duration
    return s.ex("anim.preset.apply", **p)


def save_preset(obj, name: str, about: str = "") -> dict:
    """Save ``obj``'s keys (relative to its first), expressions and the effects they drive as the preset ``name``
    (``anim.preset.save``), a file in the support folder. Returns ``{name, tracks, keys, length, path}``."""
    s = _session()
    _flush(s)
    return s.ex("anim.preset.save", id=_ids(obj)[0], name=name, about=about)


def presets() -> list[dict]:
    """The presets :func:`apply_preset` takes (``anim.preset.list``): ``[{name, about, builtin, length?}]``."""
    return _session().ex("anim.preset.list")["presets"]


def remove_preset(name: str) -> dict:
    """Delete the saved preset ``name`` (``anim.preset.remove``)."""
    return _session().ex("anim.preset.remove", name=name)


def audio_envelope(file: str | None = None, name: str | None = None) -> dict:
    """Measure how loud the sound is over time for ``amp()`` in expressions (``anim.audioEnvelope``): a sound
    ``file`` (read by ``amp("<name>")``, the file's name without extension by default), else the document's sound
    effects (``amp("sound")`` and ``amp()``; in the app the whole mix: ``voice``, ``sound``, ``music``, ``all``).
    Run it again after the sound changes. Returns ``{tracks: [{track, seconds, peakDb}]}``."""
    p = {}
    if file is not None:
        p["file"] = str(file)
    if name is not None:
        p["name"] = name
    s = _session()
    _flush(s)
    return s.ex("anim.audioEnvelope", **p)


def audio_to_keys(obj, prop: str, track: str = "all", lo: float | None = None, hi: float | None = None,
                  smooth: float = 0.1, tolerance: float | None = None) -> dict:
    """Key ``prop`` of ``obj`` by the sound's level (``anim.audioToKeys``): ``lo`` when silent to ``hi`` at the
    loudest (defaults: the value as drawn, and 1 more for scale, 100 for opacity, 50 otherwise), averaged over
    ``smooth`` seconds, reduced to few linear keys. Returns ``{tracks: [{id, prop, samples, keys, maxError}]}``."""
    p = {"ids": _ids(obj), "prop": prop, "track": track, "smooth": smooth}
    for k, v in (("min", lo), ("max", hi), ("tolerance", tolerance)):
        if v is not None:
            p[k] = v
    s = _session()
    _flush(s)
    return s.ex("anim.audioToKeys", **p)

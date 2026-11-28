r"""Timed sequences of animations played one after another, and the easing functions that pace them.

This module is the core of the animation pack. A script describes a scene as a timeline, adding drawings, playing
transitions over spans of time and waiting, and the result is a scene that :class:`~splinx.anim.Anim` previews and
exports. The transitions defined here (fades, writing, growth, moves, highlights, morphs, camera moves) all take
the drawing functions of the other packs as their objects.

    s1 = lambda: sx.circle(60, 80, 20, fill="#0500b5", stroke=None)
    sx.add(s1)                                            # on screen from the start
    sx.play(sx.Animate(lambda u: sx.circle(60 + 180 * u, 80, 20, fill="#0500b5", stroke=None)), duration=1.5)
    sx.wait(0.5)
    sx.Anim("move", 300, 160).mp4()                       # the default sequence, its duration, no loop

A :class:`Sequence` is a scene for :class:`~splinx.anim.Anim`: called with $t \in [0, 1]$ it draws the moment
$t \cdot T$ seconds in, where $T$ is its duration. It keeps a list of what is on screen (drawing functions, drawn in
the order they were added); ``play`` runs animations over a span of time with an easing, ``wait`` holds the picture,
``add`` and ``remove`` change what is shown at once. Each ``play`` / ``wait`` is a *segment* (``Sequence.segments``)
with a label, which the app's timeline can show.

For slides, :func:`slide` (also :func:`next_slide`) marks where a slide begins; a presentation (the app's Present mode,
``Anim.web(slides=True)``, ``Anim.keyframes``, ``Anim.beamer``) plays one slide per click and holds its last frame
(``Sequence.slides``). A slide marked ``loop=True`` instead plays its span again and again while it is shown (an
idle animation). Changes made at once (``add`` / ``remove``) right after a mark already show on the slide before's
last frame: bring things in with an animation, or put them before the mark.

The module-level :func:`play`, :func:`wait`, :func:`add` and :func:`remove` build the default sequence
(:func:`sequence`), which ``sx.Anim(name, W, H)`` plays when no scene is given.
"""
from __future__ import annotations

import math
import os
from contextlib import contextmanager

import numpy as np

__all__ = [
    "EASINGS", "ease", "squish", "Animation", "Animate", "Transform", "TransformMatchingTex",
    "TransformMatchingShapes", "FadeIn", "FadeOut", "Write", "MoveAlongPath",
    "Indicate", "MoveTo", "Create", "Uncreate", "Unwrite", "Grow", "GrowArrow", "SpinIn", "Shrink", "Rotate", "Scale", "PassingFlash", "Wiggle", "Flash", "Broadcast", "FocusOn", "Cycle", "Swap", "Blink", "ChangeSpeed", "Type", "Value", "ValueTracker", "ValueTo", "decimal", "Wave", "PlotLine", "PlotArea", "Riemann", "Warp",
    "ApplyMatrix", "ApplyComplex", "Homotopy", "TracedPath", "Circumscribe", "CrossFade", "Together", "Lagged",
    "Chain", "Camera3D", "CameraMove", "camera", "camera_matrix", "view", "Sequence", "sequence", "play", "wait",
    "add", "remove", "background", "inset", "slide", "next_slide", "sound", "voiceover", "audio_duration", "narrator", "speak", "pronounce", "effect_sound",
    "at_word", "Spoken",
]


# The label of the waits set_holds inserts (narration from the app's Narration panel holding a segment longer).
HOLD_LABEL = "narration hold"

# Set while a transparent export renders: ``background()`` backdrops draw nothing (see splinx.anim.export).
SKIP_BACKGROUND = False


# ---------------------------------------------------------------- easing
def _smooth(u):
    return u * u * u * (u * (6 * u - 15) + 10)


def _back(u, s=1.70158):
    v = u - 1
    return 1 + (s + 1) * v ** 3 + s * v ** 2


def _elastic(u):
    if u <= 0 or u >= 1:
        return float(u >= 1)
    return 2 ** (-10 * u) * math.sin((u * 10 - 0.75) * (2 * math.pi / 3)) + 1


def _there_and_back(u):
    return _smooth(2 * u) if u < 0.5 else _smooth(2 - 2 * u)


def _cubic_bezier(p1: float, p2: float):
    """The cubic Bézier easing with control values 0, ``p1``, ``p2`` and 1, as a function of its parameter $u$."""
    return lambda u: 3 * (1 - u) ** 2 * u * p1 + 3 * (1 - u) * u * u * p2 + u ** 3


def _bounce_out(u):
    # Four falling arcs, each a parabola touching 1, with heights 1, 1/4, 1/16, 1/64.
    for end, mid, drop in ((1 / 2.75, 0.0, 0.0), (2 / 2.75, 1.5 / 2.75, 0.75), (2.5 / 2.75, 2.25 / 2.75, 0.9375)):
        if u < end:
            return 7.5625 * (u - mid) ** 2 + drop
    return 7.5625 * (u - 2.625 / 2.75) ** 2 + 0.984375


def _spring(u, k=100.0, c=10.0):
    """A damped spring settling on 1 over the span taken as one second (stiffness k, damping c), its small remainder
    at the end taken off linearly, as the Timeline's Spring ease."""
    def off(t):
        w0 = math.sqrt(k)
        z = c / (2 * w0)
        if z < 1:
            wd = w0 * math.sqrt(1 - z * z)
            return math.exp(-z * w0 * t) * (math.cos(wd * t) + z * w0 / wd * math.sin(wd * t))
        return math.exp(-w0 * t) * (1 + w0 * t)
    return 1 - off(u) - (1 - off(1.0) - 1) * u


def _in_out(f_in):
    """The in-and-out easing made of an easing that starts slowly (first half) and its mirror image (second half)."""
    return lambda u: f_in(2 * u) / 2 if u < 0.5 else 1 - f_in(2 - 2 * u) / 2


def _out(f_in):
    return lambda u: 1 - f_in(1 - u)


def squish(f, a: float, b: float):
    """Return the easing ``f`` run between progress ``a`` and ``b`` only, 0 before ``a`` and 1 after ``b``."""
    g = ease(f)
    if b <= a:
        return lambda u: float(u >= b)
    return lambda u: g((u - a) / (b - a))


def _family(name, f_in):
    return {f"in_{name}": f_in, f"out_{name}": _out(f_in), f"in_out_{name}": _in_out(f_in)}


_ELASTIC_IN = lambda u: 0.0 if u <= 0 else 1.0 if u >= 1 else -(2 ** (10 * u - 10)) * math.sin((u * 10 - 10.75) * (2 * math.pi / 3))  # noqa: E731

EASINGS = {
    "linear": lambda u: u,
    "smooth": _smooth,                       # ease in and out (smootherstep: zero speed and acceleration at both ends)
    "in": lambda u: u ** 3,                  # starts slowly
    "out": lambda u: 1 - (1 - u) ** 3,       # ends slowly
    "in_out": lambda u: 4 * u ** 3 if u < 0.5 else 1 - (-2 * u + 2) ** 3 / 2,
    "back": _back,                           # overshoots a little, then settles
    "elastic": _elastic,                     # springs past the end a few times
    "bounce": _bounce_out,                   # dropped onto the end: bounces, each lower
    "spring": _spring,                       # a damped spring: rings past the end and settles
    "there_and_back": _there_and_back,       # 0 → 1 → 0 (a highlight that comes and goes)
    "there_and_back_with_pause": lambda u: _smooth(3 * u) if u < 1 / 3 else 1.0 if u < 2 / 3 else _smooth(3 - 3 * u),
    "rush_into": lambda u: 2 * _smooth(u / 2),             # slow start, arrives at full speed
    "rush_from": lambda u: 2 * _smooth(u / 2 + 0.5) - 1,   # leaves at full speed, slows down
    "slow_into": lambda u: math.sqrt(max(0.0, 1 - (1 - u) ** 2)),  # fast, then creeps the last bit
    "double_smooth": lambda u: _smooth(2 * u) / 2 if u < 0.5 else 0.5 + _smooth(2 * u - 1) / 2,  # two eased halves
    "running_start": _cubic_bezier(-0.5, 1.0),             # backs up first, then runs to the end
    "not_quite_there": lambda u: 0.7 * _smooth(u),         # stops at 70 %
    "wiggle": lambda u: _there_and_back(u) * math.sin(4 * math.pi * u),  # back and forth, ends where it began
    "lingering": lambda u: min(1.0, u / 0.8),              # arrives at 80 % and stays
    "exponential_decay": lambda u: 1 - math.exp(-u / 0.1),  # jumps, then settles exponentially
    **_family("sine", lambda u: 1 - math.cos(u * math.pi / 2)),
    **_family("quad", lambda u: u ** 2),
    **_family("cubic", lambda u: u ** 3),
    **_family("quart", lambda u: u ** 4),
    **_family("quint", lambda u: u ** 5),
    **_family("expo", lambda u: 0.0 if u <= 0 else 2 ** (10 * u - 10)),
    **_family("circ", lambda u: 1 - math.sqrt(max(0.0, 1 - u * u))),
    **_family("back", lambda u: 2.70158 * u ** 3 - 1.70158 * u ** 2),
    **_family("elastic", _ELASTIC_IN),
    **_family("bounce", _out(_bounce_out)),
}


def ease(e="smooth"):
    r"""Return an easing function of the progress $u \in [0, 1]$, given as a name or as a function.

    ``e`` is a name from :data:`EASINGS` or a function; $u$ is clamped to $[0, 1]$."""
    if callable(e):
        f = e
    else:
        try:
            f = EASINGS[e]
        except KeyError:
            raise ValueError(f"unknown easing {e!r}; use one of {', '.join(EASINGS)} or a function") from None
    return lambda u: f(min(1.0, max(0.0, float(u))))


# ---------------------------------------------------------------- animations
class _Entry:
    """Something on screen: the object animations name it by (a drawing function or a captured drawing), and
    what is drawn for it now (``content``: the same object, or e.g. a moved copy of it)."""

    __slots__ = ("obj", "content", "z")

    def __init__(self, obj, content=None):
        self.obj, self.content, self.z = obj, content, None

    @property
    def shown(self):
        return self.obj if self.content is None else self.content


def _draw_obj(obj):
    obj()


class Animation:
    """One animation inside :meth:`Sequence.play`, the base class of every transition.

    Subclasses set what they take off the screen while they run
    (:meth:`bind`) and draw themselves at eased progress ``u`` (:meth:`draw`)."""

    ease = None  # its own easing (None: the play's)

    @property
    def label(self) -> str:
        return type(self).__name__

    def bind(self, screen: list) -> tuple:
        """Return what the animation takes, removes and adds, given the entries on screen before the play.

        The result ``(taken, removed, added)`` holds the entries it draws itself while running, the entries gone
        after it, and the new entries shown after it."""
        return [], [], []

    def draw(self, u: float):
        raise NotImplementedError

    def update(self, u: float):
        """Set what others read (see :class:`Value`), before anything of the moment is drawn."""

    def camera_path(self, u: float, cam, middle):
        """Return the view at progress $u$, from ``cam`` when it starts; only camera moves change it."""
        return cam

    def camera_end(self, cam):
        """Return the view after the animation, from ``cam``."""
        return cam


class Value:
    """A number, point or array that animations change and drawings read.

    With ``x = sx.Value(0)``, ``sx.play(x.to(3))`` moves it, eased, over the play; a drawing function on screen reads ``x()`` and so is
    redrawn from it every frame (a point on a curve, a tangent, a label with :func:`decimal`)."""

    def __init__(self, initial=0.0):
        self.initial = self._now = self._norm(initial)

    @staticmethod
    def _norm(v):
        a = np.asarray(v, float)
        return float(a) if a.ndim == 0 else a

    def __call__(self):
        return self._now

    @property
    def value(self):
        return self._now

    def to(self, target, ease=None) -> "ValueTo":
        """Return an animation taking the value from whatever it is then to ``target``."""
        return ValueTo(self, target, ease)

    def by(self, delta, ease=None) -> "ValueTo":
        """Return an animation adding ``delta`` to whatever the value is then."""
        return ValueTo(self, delta, ease, relative=True)

    def set(self, target) -> "ValueTo":
        """Return an animation that makes the value jump to ``target`` when the play starts.

        ``sx.play(x.set(3), duration=0)`` sets it at once."""
        return ValueTo(self, target, lambda u: 1.0)

    def get_value(self):
        return self._now

    def __repr__(self):
        return f"Value({self._now!r})"


ValueTracker = Value  # the familiar name


class ValueTo(Animation):
    """The animation :meth:`Value.to` returns, taking the value from what it is at the start to ``target``."""

    def __init__(self, v: Value, target, ease=None, relative: bool = False):
        self.v, self.target, self.ease, self.relative = v, Value._norm(target), ease, relative

    @property
    def label(self) -> str:
        return "Value"

    def update(self, u):
        a = self.v._now
        if self.relative:  # by(): the step taken, whatever it started from
            self.v._now = Value._norm(np.asarray(a, float) + np.asarray(self.target, float) * u)
            return
        self.v._now = Value._norm(np.asarray(a, float) + (np.asarray(self.target, float) - np.asarray(a, float)) * u)

    def draw(self, u):
        pass


def _all_anims(anims) -> list:
    """Animations with those inside composites."""
    out = []
    for a in anims:
        out.append(a)
        out += _all_anims(getattr(a, "anims", []))
    return out


def _values(anims) -> list:
    out = []
    for a in anims:
        for v in (getattr(a, "v", None), getattr(a, "value", None)):
            if isinstance(v, Value) and v not in out:
                out.append(v)
        out += [v for v in _values(getattr(a, "anims", [])) if v not in out]
    return out


class _Frozen:
    """``fn(1.0)``: what an :class:`Animate` leaves on screen."""

    def __init__(self, fn):
        self.fn = fn

    def __call__(self):
        self.fn(1.0)


class Animate(Animation):
    """Animate any drawing given as a function of progress.

    ``Animate(lambda u: draw(u))`` draws ``draw(u)`` with $u$ eased from 0 to 1 over the play. ``persist`` (default) keeps ``draw(1)`` on screen afterwards."""

    def __init__(self, fn, persist: bool = True, label: str | None = None, ease=None):
        self.fn, self.persist, self._label, self.ease = fn, persist, label, ease

    @property
    def label(self) -> str:
        return self._label or "Animate"

    def bind(self, screen):
        return [], [], [_Entry(_Frozen(self.fn))] if self.persist else []

    def draw(self, u):
        self.fn(u)


class Transform(Animation):
    """Morph drawing ``a`` into drawing ``b``, putting their shapes in correspondence and interpolating them.

    ``a`` and ``b`` are drawing functions or captured drawings (see :mod:`splinx.morph`). When ``a`` is on screen it is replaced; ``b`` stays afterwards.
    ``arc`` gives the degrees the shapes' centres turn on their way (0: straight; one way moving right, the other moving
    left, so terms trading places pass each other), or ``{name: degrees}`` by key, ``\\morphid`` tag or ``match=``
    part, ``"*"`` for the rest. ``unmatched`` says what shapes without a partner do, ``"fade"``, ``"scale"`` or ``"morph"`` (see :class:`splinx.morph.Morph`). LaTeX labels morph
    glyph by glyph; ``match={"part of a": "part of b"}`` pairs the glyphs of those LaTeX parts. With ``copy=True``,
    ``a`` stays where it is and a copy of it turns into ``b`` (a term carried down to the next line of a derivation).

    Two equations that share little (under half their glyphs carry over in order: a model and its estimator, a
    question and its answer) are different statements, not one rewritten: the morph then shows ``b`` replacing ``a``
    (``a`` lifts away as ``b`` rises in) and the layout check says so. ``match=`` pairs parts and turns this off;
    ``force=True`` morphs glyph by glyph anyway. Between LaTeX labels, glyphs only one side has fade (none is
    copied out of another) unless ``unmatched`` says otherwise."""

    def __init__(self, a, b, arc: float = 0.0, unmatched: str | None = None, match: dict | None = None,
                 copy: bool = False, ease=None, force: bool = False, cancel=None, strike: str | None = None):
        self.a, self.b, self.arc, self.unmatched, self.ease = a, b, arc, unmatched, ease
        self.match, self.copy, self.force = match, copy, force
        self.cancel, self.strike = list(cancel or []), strike
        self.shapes = getattr(self, "shapes", False)
        self._m = None
        self._src = a

    def bind(self, screen):
        e = next((e for e in screen if e.obj is self.a), None)
        if e is None:
            return [], [], [_Entry(self.b)]
        self._src = e.shown  # where a is now (it may have moved)
        if self.copy:
            return [], [], [_Entry(self.b)]
        return [e], [e], [_Entry(self.b)]

    def prepare(self, seq=None):
        if self._m is None:
            from .morphs import Morph
            self._m = Morph(_pinned(self, self._src, "start"), _pinned(self, self.b, "end"), self.arc,
                            self.unmatched, self.match, self.shapes, guard=not getattr(self, "force", False),
                            cancel=getattr(self, "cancel", None), strike=getattr(self, "strike", None))

    def draw(self, u):
        if u == 0 or u == 1:
            # at rest: drawn as itself (in the app, labels stay live equations); a copy at 0 is under a
            if u == 1 or not self.copy:
                _draw_obj(self._src if u == 0 else self.b)
            return
        from .morphs import _same_graph
        if _same_graph(self._src, self.b):
            # one graph laid out anew: the vertices glide, each edge between its two
            self._src.between(self.b, u)()
            return
        self.prepare()
        self._m.draw(u)


class TransformMatchingTex(Transform):
    """Turn one equation into another by its matching parts, so shared glyphs fly to their new places.

    The equations are LaTeX or :func:`splinx.draw.text`. Glyphs both have fly to their new places, each on an arc that grows with how far it goes (``arc="auto"``; a number or
    ``{part: degrees}`` as in :class:`Transform`), and what only one side has fades out / in
    (``unmatched="scale"``: shrinks / grows too). ``key_map={"part of a": "part of b"}`` pairs those parts even
    where they differ (``a`` turning into ``b``); the extra glyphs of a longer part fly into (out of) the other
    side's, fading. Matched glyphs keep the order of ``b``, above what fades, so nothing flickers in front.

    Between two LaTeX labels the engine pairs the glyphs, exactly as its equation steps do (``equation.match``):
    terms that change side keep their sign, which turns from plus to minus, and arcs clear the rest.
    ``cancel=["part of a", …]`` strikes those parts out first (a diagonal draws across each, then it shrinks and
    fades, in ``strike`` colour or the glyphs'), and the rest closes up. Drawings that aren't one LaTeX label each
    (plain text, several labels) are paired by the figure package itself, as before."""

    def __init__(self, a, b, key_map: dict | None = None, unmatched: str = "fade", arc="auto", copy: bool = False,
                 ease=None, force: bool = False, cancel=None, strike: str | None = None):
        super().__init__(a, b, arc=arc, unmatched=unmatched, match=key_map, copy=copy, ease=ease, force=force,
                         cancel=cancel, strike=strike)


class TransformMatchingShapes(Transform):
    """Turn one drawing into another by matching shapes of the same outline, whatever their drawing order.

    Every shape of ``a`` finds the shape of ``b`` with the same outline (up to position and size), whatever order they were drawn in, and flies there on an arc that
    grows with the distance (``arc="auto"``); shapes only one side has fade (``unmatched="scale"``: shrink /
    grow). Works on any drawing: glyphs of LaTeX or plain text, shapes, icons."""

    shapes = True

    def __init__(self, a, b, unmatched: str = "fade", arc="auto", copy: bool = False, ease=None):
        super().__init__(a, b, arc=arc, unmatched=unmatched, copy=copy, ease=ease)


def _find(screen, obj):
    return next((e for e in screen if e.obj is obj), None)


def _pinned(anim, obj, edge):
    """``obj`` drawn with every :class:`Value` as it is when ``anim`` starts (``edge="start"``) or ends
    (``"end"``) in its sequence, whenever it is captured; obj itself outside a sequence or for a Drawing."""
    from .morphs import Drawing
    seq = getattr(anim, "_seq", None)
    if seq is None or isinstance(obj, Drawing) or not callable(obj):
        return obj

    def draw():
        with seq._values_at(anim, edge):
            obj()
    return draw


class _Captured(Animation):
    """An animation of one drawing's captured shapes (as the drawing is when it starts: ``_edge``)."""

    _edge = "start"

    def __init__(self, obj):
        self.obj = obj
        self._src = obj
        self._d = None

    def _take(self, screen):
        """The entry of obj on screen (and what it shows now becomes the source), or None."""
        e = _find(screen, self.obj)
        if e is not None:
            self._src = e.shown
        return e

    def prepare(self, seq=None):
        if self._d is None:
            from .morphs import capture
            self._d = capture(_pinned(self, self._src, self._edge))

    def drawing(self):
        self.prepare()
        return self._d


def _moved(items, dx, dy, k, center):
    """Items scaled by k about center, then shifted."""
    cx, cy = center
    M = [[k, 0, cx * (1 - k) + dx], [0, k, cy * (1 - k) + dy]]
    return [it.transformed(M) for it in items]


def _window(u: float, i: int, n: int, lag: float) -> float:
    """Progress of the i-th of n staggered parts at overall progress u: each starts ``lag`` of its own length
    after the previous, and all of them end at u = 1."""
    span = 1.0 / (1.0 + lag * (n - 1)) if n > 1 else 1.0
    return min(1.0, max(0.0, (u - i * lag * span) / span))


class FadeIn(_Captured):
    """Fade ``obj`` in while it moves and grows into place.

    Its opacity goes from 0 to full while it moves in by ``shift`` (it starts ``shift`` away from where it ends)
    and grows from ``scale`` times its size. With ``lag`` above 0 it appears shape after shape (each glyph of a
    label in turn), each moving and growing about its own centre."""

    _edge = "end"   # what stays on screen after it

    def __init__(self, obj, shift=(0.0, 0.0), scale: float = 1.0, lag: float = 0.0, ease=None):
        super().__init__(obj)
        self.shift, self.scale, self.lag, self.ease = shift, scale, lag, ease

    def bind(self, screen):
        e = self._take(screen)
        return ([e], [e], [_Entry(self.obj, e.content)]) if e is not None else ([], [], [_Entry(self.obj)])

    def _pose(self, items, u, center, out: bool):
        from .morphs import _faded
        v = u if out else 1 - u
        sh = (self.shift[0] * v, self.shift[1] * v) if out else (-self.shift[0] * v, -self.shift[1] * v)
        k = 1 + (self.scale - 1) * v
        return [_faded(it, 1 - u if out else u) for it in _moved(items, sh[0], sh[1], k, center)]

    def _draw(self, u, out):
        from .morphs import emit
        d = self.drawing()
        if not self.lag:
            emit(self._pose(d.items, u, d.center(), out))
            return
        n = len(d.items)
        emit([x for i, it in enumerate(d.items) for x in self._pose([it], _window(u, i, n, self.lag), it.center(), out)])

    def draw(self, u):
        self._draw(u, False)


class FadeOut(FadeIn):
    """Fade ``obj`` out while it moves and shrinks; it is off the screen afterwards.

    Its opacity goes to 0 while it moves by ``shift`` and shrinks to ``scale`` times its size."""

    _edge = "start"

    def bind(self, screen):
        e = self._take(screen)
        return ([e], [e], []) if e is not None else ([], [], [])

    def draw(self, u):
        self._draw(u, True)


class Write(FadeIn):
    """Draw ``obj`` as if by hand, shape after shape, tracing each outline and then filling it.

    Each outline is traced along its length (in its stroke,
    or for a filled shape in its fill colour, ``width`` pt wide: default from its size), then its fill fades in
    and the tracing line fades out. ``lag`` is how far each shape starts after the previous, as a fraction of its
    own time (default: about a fifth, less for many shapes)."""

    def __init__(self, obj, lag: float | None = None, width: float | None = None, ease=None):
        super().__init__(obj)
        self.lag, self.width, self.ease = lag, width, ease

    def draw(self, u):
        from .morphs import Item, _faded, _image, emit, partial
        items = self.drawing().items
        n = len(items)
        lag = self.lag if self.lag is not None else min(0.2, 4.0 / max(n, 1))
        span = 1.0 / (1.0 + lag * (n - 1)) if n > 1 else 1.0
        out = []
        for i, it in enumerate(items):
            v = min(1.0, max(0.0, (u - i * lag * span) / span))
            if v <= 0:
                continue
            if v >= 1:
                out.append(it)
                continue
            if _image(it) is not None:  # an image has no outline to trace: it fades in
                out.append(_faded(it, v))
                continue
            look = it.look
            fill, stroke = look.get("fill"), look.get("stroke")
            x0, y0, x1, y1 = it.bbox()
            width = self.width or min(1.5, max(0.25, 0.035 * min(x1 - x0, y1 - y0)))
            trace = v / 0.6 if fill else v
            line = {**look, "fill": None, "stroke": stroke or fill, "width": look.get("width") if stroke else width,
                    "cap": "round"}
            if fill:
                k = min(1.0, max(0.0, (v - 0.5) / 0.5))
                if k > 0:
                    out.append(Item(it.subs, {**look, "stroke": None, "opacity": look.get("opacity", 100) * k}, src=it.src))
                if not stroke:
                    line["opacity"] = look.get("opacity", 100) * (1 - k)
            subs = [(partial(sg, min(1.0, trace)), closed and trace >= 1) for sg, closed in it.subs]
            subs = [(sg, c) for sg, c in subs if len(sg)]
            if subs and line["opacity"] > 0:
                out.append(Item(subs, line, src=it.src))
        emit(out)


class Create(FadeIn):
    """Draw ``obj`` along its outlines, each growing from its start to its end and filled as it goes.

    All shapes grow together, or with ``lag`` above 0 shape after shape, each starting that fraction of its own time after the
    previous). It stays afterwards."""

    def __init__(self, obj, lag: float = 0.0, ease=None):
        super().__init__(obj)
        self.lag, self.ease = lag, ease

    def _at(self, u):
        from .morphs import Item, _faded, _image, partial
        items = self.drawing().items
        n, out = len(items), []
        for i, it in enumerate(items):
            v = _window(u, i, n, self.lag) if self.lag else min(1.0, max(0.0, u))
            if v <= 0:
                continue
            if v >= 1:
                out.append(it)
                continue
            if _image(it) is not None:  # an image has no outline to grow along: it fades in
                out.append(_faded(it, v))
                continue
            subs = [(partial(sg, v), False) for sg, _ in it.subs]
            subs = [(sg, c) for sg, c in subs if len(sg)]
            if subs:
                out.append(Item(subs, it.look, it.key, it.meta, it.src))
        return out

    def draw(self, u):
        from .morphs import emit
        emit(self._at(u))


class Uncreate(Create):
    """Undraw ``obj`` as :class:`Create` backwards; it is off the screen afterwards.

    Every outline shrinks back to its start (with ``lag``, the last shape first)."""

    _edge = "start"

    def bind(self, screen):
        e = self._take(screen)
        return ([e], [e], []) if e is not None else ([], [], [])

    def draw(self, u):
        from .morphs import emit
        emit(self._at(1 - u))


class Unwrite(Write):
    """Unwrite ``obj`` as :class:`Write` backwards; it is off the screen afterwards.

    The last shape goes first: the fills fade and the outlines are untraced."""

    _edge = "start"

    def bind(self, screen):
        e = self._take(screen)
        return ([e], [e], []) if e is not None else ([], [], [])

    def draw(self, u):
        super().draw(1 - u)


def _anchor_point(d, about):
    """A point of drawing ``d``: ``"center"``, an edge or corner of its box (``"left"``, ``"top right"``…),
    ``"start"`` (where its first outline begins) or a point ``(x, y)``."""
    if not isinstance(about, str):
        return np.asarray(about, float)
    if about == "start":
        for it in d.items:
            for sg, _ in it.subs:
                if len(sg):
                    return np.asarray(sg[0][0], float)
    x0, y0, x1, y1 = d.bbox()
    words = about.lower().split()
    return np.array([x0 if "left" in words else x1 if "right" in words else (x0 + x1) / 2,
                     y0 if "top" in words else y1 if "bottom" in words else (y0 + y1) / 2])


def _about(p, k: float, deg: float = 0.0):
    r"""Return the affine map (a $2 \times 3$ matrix) scaling by ``k`` and turning by ``deg`` about point ``p``.

    The turn is clockwise on the page."""
    a = math.radians(deg)
    c, s = k * math.cos(a), k * math.sin(a)
    return [[c, -s, p[0] - (c * p[0] - s * p[1])], [s, c, p[1] - (s * p[0] + c * p[1])]]


class Grow(FadeIn):
    """Grow ``obj`` out of a point to its full size, at full opacity; it stays afterwards.

    The point is ``about="center"`` (the default), an edge
    or corner of its box (``"left"``, ``"bottom"``, ``"top right"``…), ``"start"`` (where its first outline
    begins) or a point ``(x, y)``. With ``angle`` it also turns, from that many degrees to none."""

    def __init__(self, obj, about="center", angle: float = 0.0, ease=None):
        super().__init__(obj)
        self.about, self.angle, self.ease = about, angle, ease

    def _at(self, k):
        d = self.drawing()
        p = _anchor_point(d, self.about)
        if k <= 0:
            return []
        return d.transformed(_about(p, k, self.angle * (1 - k))).items

    def draw(self, u):
        from .morphs import emit
        emit(self._at(u))


class GrowArrow(Grow):
    """Grow an arrow, or any line, out of its tail, as :class:`Grow` about where its first outline begins."""

    def __init__(self, obj, ease=None):
        super().__init__(obj, about="start", ease=ease)


class SpinIn(Grow):
    """Spin ``obj`` in out of nothing, growing from its centre while it turns into place.

    It turns by ``angle`` degrees, by default half a turn."""

    def __init__(self, obj, angle: float = 180.0, about="center", ease=None):
        super().__init__(obj, about=about, angle=angle, ease=ease)


class Shrink(Grow):
    """Shrink ``obj`` into a point, as :class:`Grow` backwards; it is off the screen afterwards.

    ``obj`` shrinks into a point (its centre by default, or ``about``), turning by
    ``angle`` degrees on the way, and is off the screen afterwards."""

    _edge = "start"

    def bind(self, screen):
        e = self._take(screen)
        return ([e], [e], []) if e is not None else ([], [], [])

    def _at(self, k):
        d = self.drawing()
        if k <= 0:
            return []
        return d.transformed(_about(_anchor_point(d, self.about), k, -self.angle * (1 - k))).items

    def draw(self, u):
        from .morphs import emit
        emit(self._at(1 - u))


class Rotate(_Captured):
    """Turn ``obj`` by ``angle`` degrees about a point, and leave it turned.

    The turn is clockwise on the page (negative: anticlockwise), about its centre, a point of its box (``"left"``, ``"top right"``…) or a point ``(x, y)``, and stays turned. Several turns
    (``angle=720``) with ``ease="linear"`` spin it at an even speed."""

    def __init__(self, obj, angle: float = 90.0, about="center", ease=None):
        super().__init__(obj)
        self.angle, self.about, self.ease = angle, about, ease

    def _matrix(self, u):
        return _about(_anchor_point(self.drawing(), self.about), 1.0, self.angle * u)

    def bind(self, screen):
        from .morphs import Drawing
        e = self._take(screen)
        end = Drawing(self.drawing().transformed(self._matrix(1.0)).items)
        return ([e], [e], [_Entry(self.obj, end)]) if e is not None else ([], [], [_Entry(self.obj, end)])

    def draw(self, u):
        from .morphs import emit
        emit(self.drawing().transformed(self._matrix(u)).items)


class Scale(Rotate):
    """Scale ``obj`` to ``k`` times its size about its centre, or about ``about``, and leave it so.

    Stroke widths scale along."""

    def __init__(self, obj, k: float = 1.5, about="center", ease=None):
        super().__init__(obj, 0.0, about, ease)
        self.k = k

    def _matrix(self, u):
        return _about(_anchor_point(self.drawing(), self.about), 1 + (self.k - 1) * u)


def _track(path, n: int = 400) -> np.ndarray:
    """Return a path as a dense polyline, from points (n, 2), a function of $u$ giving (x, y), or a drawing."""
    if callable(path) and not hasattr(path, "items"):
        try:
            P = np.array([path(u) for u in np.linspace(0, 1, n)], float)
            if P.ndim == 2 and P.shape[1] == 2:
                return P
        except TypeError:
            pass
    from .morphs import capture
    if callable(path):
        d = capture(path)
        if not d.items:
            raise ValueError("MoveAlongPath: the path draws nothing")
        segs = d.items[0].subs[0][0]
        t = np.linspace(0, 1, max(8, n // len(segs)))
        B = np.stack([(1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t ** 2, t ** 3], 1)
        return np.einsum("tk,nkd->ntd", B, segs).reshape(-1, 2)
    P = np.asarray(path, float)
    if P.ndim != 2 or P.shape[1] != 2 or len(P) < 2:
        raise ValueError("MoveAlongPath: a path is points (n, 2), a function of u, or a drawing function")
    return P


class MoveAlongPath(_Captured):
    """Move ``obj`` so that its centre follows a path at even speed, and leave it at the end.

    ``path`` is points, a function of $u$ giving (x, y), or a drawing function whose first outline is the track;
    ``obj`` travels at even speed along its length, and stays at its end. ``rotate=True`` turns
    it with the path's direction."""

    def __init__(self, obj, path, rotate: bool = False, ease=None):
        super().__init__(obj)
        self.path, self.rotate, self.ease = path, rotate, ease
        self._P = None

    def prepare(self, seq=None):
        super().prepare(seq)
        if self._P is None:
            P = _track(self.path)
            L = np.r_[0, np.cumsum(np.hypot(*np.diff(P, axis=0).T))]
            self._P, self._L = P, L

    def _pose(self, u):
        self.prepare()
        P, L = self._P, self._L
        s = min(max(u, 0.0), 1.0) * L[-1]
        p = np.array([np.interp(s, L, P[:, 0]), np.interp(s, L, P[:, 1])])
        ang = 0.0
        if self.rotate and L[-1] > 0:
            def heading(at):
                i = int(min(max(np.searchsorted(L, at, side="right") - 1, 0), len(P) - 2))
                v = P[i + 1] - P[i]
                return math.atan2(v[1], v[0])
            ang = heading(s) - heading(0.0)
        return p, ang

    def _matrix(self, u):
        p, ang = self._pose(u)
        c = self.drawing().center()
        co, si = math.cos(ang), math.sin(ang)
        return [[co, -si, p[0] - (co * c[0] - si * c[1])], [si, co, p[1] - (si * c[0] + co * c[1])]]

    def bind(self, screen):
        e = self._take(screen)
        self.prepare()
        from .morphs import Drawing
        end = Drawing(self.drawing().transformed(self._matrix(1.0)).items)
        return ([e], [e], [_Entry(self.obj, end)]) if e is not None else ([], [], [_Entry(self.obj, end)])

    def draw(self, u):
        from .morphs import emit
        emit(self.drawing().transformed(self._matrix(u)).items)


class MoveTo(_Captured):
    """Move ``obj`` to a point along a straight line or an arc, and leave it there.

    Its centre (or the point ``anchor`` of its box: ``"center"``, ``"left"``, ``"top
    left"``…) lands on ``to``, along a straight line or an arc turning ``arc`` degrees.
    ``by=(dx, dy)`` instead of ``to`` moves it by that much."""

    def __init__(self, obj, to=None, by=None, arc: float = 0.0, anchor: str = "center", ease=None):
        if (to is None) == (by is None):
            raise ValueError("MoveTo: give to=(x, y) or by=(dx, dy)")
        super().__init__(obj)
        self.to, self.by, self.arc, self.anchor, self.ease = to, by, arc, anchor, ease

    @property
    def label(self) -> str:
        return "Move"

    def _ends(self):
        d = self.drawing()
        x0, y0, x1, y1 = d.bbox()
        words = self.anchor.lower().split()
        ax = x0 if "left" in words else x1 if "right" in words else (x0 + x1) / 2
        ay = y0 if "top" in words else y1 if "bottom" in words else (y0 + y1) / 2
        a = np.array([ax, ay])
        b = a + np.asarray(self.by, float) if self.by is not None else np.asarray(self.to, float)
        return a, b

    def _shifted(self, u):
        from .morphs import _arc_point
        a, b = self._ends()
        p = _arc_point(a, b, u, self.arc)
        return self.drawing().shifted(*(p - a))

    def bind(self, screen):
        e = self._take(screen)
        end = self._shifted(1.0)
        return ([e], [e], [_Entry(self.obj, end)]) if e is not None else ([], [], [_Entry(self.obj, end)])

    def draw(self, u):
        from .morphs import emit
        emit(self._shifted(u).items)


class Indicate(_Captured):
    """Highlight ``obj`` briefly, swelling it to ``scale`` times its size in ``color`` and then back."""

    def __init__(self, obj, scale: float = 1.2, color: str = "#1EAAF3", ease=None):
        super().__init__(obj)
        self.scale, self.color, self.ease = scale, color, ease

    def bind(self, screen):
        e = self._take(screen)
        return ([e], [], []) if e is not None else ([], [], [])

    def draw(self, u):
        from .morphs import Item, emit, lerp_color
        d = self.drawing()
        h = _there_and_back(min(1.0, max(0.0, u)))
        out = []
        for it in _moved(d.items, 0, 0, 1 + (self.scale - 1) * h, d.center()):
            look = dict(it.look)
            for k in ("fill", "stroke"):
                if look.get(k):
                    look[k] = lerp_color(look[k], self.color, h)
            out.append(Item(it.subs, look, it.key, it.meta, it.src))
        emit(out)


class Camera3D(Animation):
    r"""Show a 3D figure seen from a moving camera.

    ``draw(camera)`` draws it (a :class:`~splinx.three.Scene3D` built with ``camera=camera``), and ``path`` gives
    the camera over the play: key cameras ``[(u, sx.Camera(…)), …]`` with $u \in [0, 1]$ (passed through smoothly,
    see :func:`~splinx.three.camera_path`) or a function of $u$ giving a Camera (e.g. ``lambda u: sx.orbit(u)``).
    The last camera's picture stays on screen, and a later Camera3D of the
    same ``draw`` replaces it. It draws directly (placed images included), unless the 2D view has moved."""

    def __init__(self, draw, path, ease=None, label: str | None = None):
        self.fn, self.path, self.ease, self._label = draw, path, ease, label

    @property
    def label(self) -> str:
        return self._label or "Camera3D"

    def camera(self, u):
        if callable(self.path):
            return self.path(u)
        from ..three.scene import camera_path
        return camera_path(self.path, u)

    def bind(self, screen):
        e = _find(screen, self.fn)
        end = self.camera(1.0)
        entry = _Entry(self.fn, lambda: self.fn(end))
        return ([e], [e], [entry]) if e is not None else ([], [], [entry])

    def draw(self, u):
        self.fn(self.camera(u))


_CAM0 = (None, 1.0, 0.0)  # centre (None: the canvas centre), zoom, rotation in degrees


class CameraMove(Animation):
    """Move the 2D view, changing its centre, zoom and rotation.

    The parameters are ``center`` (a point of the drawing, shown at the canvas centre), ``zoom`` (magnification)
    and ``rotation`` (degrees the picture turns clockwise on screen), each kept as it was when not
    given; ``center="canvas"`` returns to the canvas centre. The zoom changes geometrically, so zooming in by 4 takes
    as long for each doubling."""

    def __init__(self, center=None, zoom: float | None = None, rotation: float | None = None, ease=None):
        if zoom is not None and not zoom > 0:
            raise ValueError(f"zoom must be > 0, not {zoom}")
        self.home = isinstance(center, str)
        if self.home and center != "canvas":
            raise ValueError(f"center: a point, None (as it is) or \"canvas\", not {center!r}")
        self.center = None if center is None or self.home else (float(center[0]), float(center[1]))
        self.zoom, self.rotation, self.ease = zoom, rotation, ease

    @property
    def label(self) -> str:
        return "Camera"

    def camera_path(self, u, cam, middle):
        return _cam_lerp(cam, self.target(cam), u, middle) if u > 0 else cam

    def camera_end(self, cam):
        return self.target(cam)

    def target(self, cam):
        c, z, r = cam
        return (None if self.home else self.center if self.center is not None else c,
                self.zoom if self.zoom is not None else z,
                self.rotation if self.rotation is not None else r)

    def draw(self, u):
        pass  # the sequence moves the view


def _cam_lerp(a, b, u, middle):
    (ca, za, ra), (cb, zb, rb) = a, b
    pa = np.asarray(ca if ca is not None else middle, float)
    pb = np.asarray(cb if cb is not None else middle, float)
    return (tuple(pa + (pb - pa) * u), za * (zb / za) ** u, ra + (rb - ra) * u)


def camera_matrix(center, zoom, rotation, W, H):
    r"""Return the affine map (a $2 \times 3$ matrix) of a view of the drawing on a canvas of size ``W`` by ``H``.

    The view shows ``center`` at the middle of the canvas, magnified ``zoom`` times and turned ``rotation`` degrees
    clockwise."""
    cx, cy = center if center is not None else (W / 2, H / 2)
    r = math.radians(rotation)
    co, si = math.cos(r) * zoom, math.sin(r) * zoom
    return [[co, -si, W / 2 - (co * cx - si * cy)], [si, co, H / 2 - (si * cx + co * cy)]]


class Wave(_Captured):
    """Send a ripple through ``obj``, a hump travelling across it from left to right; nothing changes afterwards.

    The hump lifts each shape by up to ``amplitude`` pt as it passes (a negative ``amplitude`` pushes it down);
    ``width`` is the hump's width as a fraction of the
    drawing's."""

    def __init__(self, obj, amplitude: float = 6.0, width: float = 0.35, ease=None):
        super().__init__(obj)
        self.amplitude, self.width, self.ease = amplitude, width, ease

    @property
    def label(self) -> str:
        return "Wave"

    def bind(self, screen):
        e = self._take(screen)
        return ([e], [], []) if e is not None else ([], [], [])

    def draw(self, u):
        from .morphs import emit
        d = self.drawing()
        x0, _, x1, _ = d.bbox()
        span = max(x1 - x0, 1e-6)
        w = max(self.width, 1e-3)
        head = -w + u * (1 + 2 * w)  # the hump's centre, in drawing widths, from just before to just after
        out = []
        for it in d.items:
            x = (it.center()[0] - x0) / span
            z = (x - head) / w
            lift = 0.5 * (1 + math.cos(math.pi * z)) if abs(z) < 1 else 0.0
            out.append(it.transformed([[1, 0, 0], [0, 1, -self.amplitude * lift]]) if lift else it)
        emit(out)


class PlotLine(Animation):
    r"""Draw a graph from left to right, revealing a plot line as the play runs; it stays drawn.

    The line is ``P.line(xs, ys, col, w, dash)`` of a :class:`~splinx.draw.Plot`, revealed at progress $u$ up to
    $x = x_0 + u\,(x_{n-1} - x_0)$, where $x_0$ and $x_{n-1}$ are the first and last of ``xs``."""

    def __init__(self, P, xs, ys, col="#1F1F1F", w: float = 1.0, dash=None, ease=None):
        self.P, self.xs, self.ys = P, np.asarray(xs, float), np.asarray(ys, float)
        self.col, self.w, self.dash, self.ease = col, w, dash, ease

    @property
    def label(self) -> str:
        return "Graph"

    def _full(self):
        self.P.line(self.xs, self.ys, self.col, self.w, self.dash)

    def bind(self, screen):
        return [], [], [_Entry(self, self._full)]

    def _cut(self, u):
        xs, ys = self.xs, self.ys
        x = xs[0] + min(1.0, max(0.0, u)) * (xs[-1] - xs[0])
        k = int(np.searchsorted(xs, x, side="right"))
        if k <= 0:
            return xs[:1], ys[:1]
        if k >= len(xs):
            return xs, ys
        y = np.interp(x, xs[k - 1:k + 1], ys[k - 1:k + 1])
        return np.r_[xs[:k], x], np.r_[ys[:k], y]

    def draw(self, u):
        xs, ys = self._cut(u)
        if len(xs) > 1:
            self.P.line(xs, ys, self.col, self.w, self.dash)


class PlotArea(PlotLine):
    """Fill in the area between ``lo`` and ``hi`` over ``xs``, as drawn by ``P.area``.

    ``how="sweep"`` fills from left to right, ``"rise"`` up from ``lo``."""

    def __init__(self, P, xs, lo, hi, col="#0500b5", op=35, how: str = "sweep", ease=None):
        if how not in ("sweep", "rise"):
            raise ValueError(f"how must be sweep or rise, not {how!r}")
        xs = np.asarray(xs, float)
        self.P, self.xs, self.ease = P, xs, ease
        self.lo = np.broadcast_to(np.asarray(lo, float), xs.shape)
        self.hi = np.broadcast_to(np.asarray(hi, float), xs.shape)
        self.col, self.op, self.how = col, op, how

    @property
    def label(self) -> str:
        return "Area"

    def _full(self):
        self.P.area(self.xs, self.lo, self.hi, self.col, self.op)

    def draw(self, u):
        if self.how == "rise":
            v = min(1.0, max(0.0, u))
            if v > 0:
                self.P.area(self.xs, self.lo, self.lo + (self.hi - self.lo) * v, self.col, self.op)
            return
        xs, hi = self._cut_of(self.hi, u)
        _, lo = self._cut_of(self.lo, u)
        if len(xs) > 1:
            self.P.area(xs, lo, hi, self.col, self.op)

    def _cut_of(self, ys, u):
        self.ys = ys
        return self._cut(u)


class Riemann(Animation):
    """Show Riemann sums refining, each set of rectangles splitting into the next.

    The rectangles of ``P.riemann(f, a, b, n)`` rise from the axis for ``ns[0]``, then
    each splits into the rectangles of the next ``n`` in ``ns`` (one morph per step, equal shares of the play).
    The last ones stay. ``value`` is a :class:`Value` set to the sum shown (for a label that counts along)."""

    def __init__(self, P, f, a, b, ns=(2, 4, 8, 16), rule: str = "left", col="#0500b5", op=35, value=None,
                 ease=None):
        if not ns:
            raise ValueError("Riemann needs at least one n")
        self.P, self.f, self.a, self.b, self.ns = P, f, a, b, [int(n) for n in ns]
        self.rule, self.col, self.op, self.value, self.ease = rule, col, op, value, ease
        self._stages = None

    def _rects(self, n, key=None):
        return lambda: self.P.riemann(self.f, self.a, self.b, n, self.rule, self.col, self.op, key=key)

    def _sum(self, n):
        from .morphs import _Capture
        from .. import draw as _draw
        saved, _draw._S = _draw._S, _Capture()
        try:
            return self.P.riemann(self.f, self.a, self.b, n, self.rule)
        finally:
            _draw._S = saved

    def prepare(self, seq=None):
        if self._stages is None:
            from .morphs import Morph
            stages = []
            for n0, n1 in zip(self.ns, self.ns[1:]):
                parent = lambda j, n0=n0, n1=n1: str(min(n0 - 1, int(j * n0 / n1)))
                stages.append(Morph(self._rects(n0, key=str), self._rects(n1, key=parent)))
            self._stages = stages
            self._sums = [self._sum(n) for n in self.ns]

    @property
    def label(self) -> str:
        return "Riemann"

    def bind(self, screen):
        return [], [], [_Entry(self, self._rects(self.ns[-1]))]

    def update(self, u):
        if self.value is None:
            return
        self.prepare()
        k, v = self._where(u)
        sums = self._sums
        self.value._now = sums[0] * v if k < 0 else sums[k] + (sums[k + 1] - sums[k]) * v

    def _where(self, u):
        """(-1, v): the first rectangles rising; (k, v): step k of the refinement at v."""
        parts = len(self.ns)
        x = min(1.0, max(0.0, u)) * parts
        i = min(int(x), parts - 1)
        v = x - i
        return (-1, v) if i == 0 else (i - 1, v)

    def draw(self, u):
        from .morphs import emit, capture
        self.prepare()
        k, v = self._where(u)
        if k < 0:
            d = capture(self._rects(self.ns[0]))
            base = float(self.P.Y(min(max(0.0, min(self.P.ya, self.P.yb)), max(self.P.ya, self.P.yb))))
            emit([it.transformed([[1, 0, 0], [0, v, base * (1 - v)]]) for it in d.items] if v > 0 else [])
        else:
            self._stages[k].draw(v)


class Warp(_Captured):
    """Bend ``obj`` by a point map, every point moving on a straight line to its image; the bent drawing stays.

    Every point $p$ goes to ``fn(p)``, each moving on a straight line as the play runs (curves are first split into
    short segments so they bend smoothly). ``fn(x, y)`` returns ``(x', y')`` and takes numpy arrays.
    With ``P`` (a :class:`~splinx.draw.Plot`) the map works in its data coordinates (y up), else in pt. See also :class:`ApplyMatrix`, :class:`ApplyComplex` and :class:`Homotopy`."""

    def __init__(self, obj, fn, P=None, step: float = 3.0, ease=None):
        super().__init__(obj)
        self.fn, self.P, self.step, self.ease = fn, P, step, ease
        self._dense = None

    @property
    def label(self) -> str:
        return type(self).__name__

    def _to_data(self, pts):
        if self.P is None:
            return pts[..., 0], pts[..., 1]
        P = self.P
        return (P.xa + (pts[..., 0] - P.x0) / P.w * (P.xb - P.xa),
                P.ya + (P.y0 + P.h - pts[..., 1]) / P.h * (P.yb - P.ya))

    def _to_pt(self, x, y):
        if self.P is None:
            return np.stack([x, y], -1)
        return np.stack([self.P.X(x), self.P.Y(y)], -1)

    def _map(self, x, y, u):
        X, Y = self.fn(x, y)
        return np.asarray(X, float), np.asarray(Y, float)

    def prepare(self, seq=None):
        super().prepare(seq)
        if self._dense is None:
            from .morphs import _lengths, resample
            dense = []
            for it in self._d.items:
                subs = []
                for sg, c in it.subs:
                    L = float(_lengths(sg).sum())
                    m = max(len(sg), int(np.ceil(L / max(self.step, 0.1))))
                    subs.append((resample(sg, min(m, 4000)), c))
                dense.append((it, subs))
            self._dense = dense
            self._target = None if isinstance(self, Homotopy) else [
                [self._to_pt(*self._map(*self._to_data(sg), 1.0)) for sg, _ in subs] for _, subs in dense]

    def _items(self, u):
        from .morphs import Item
        self.prepare()
        out = []
        for k, (it, subs) in enumerate(self._dense):
            new = []
            for j, (sg, c) in enumerate(subs):
                if self._target is None:
                    tgt = self._to_pt(*self._map(*self._to_data(sg), u))
                    new.append((tgt, c))
                else:
                    new.append((sg + (self._target[k][j] - sg) * u, c))
            out.append(Item(new, it.look, it.key, it.meta, it.src))
        return out

    def bind(self, screen):
        from .morphs import Drawing
        e = self._take(screen)
        end = _WarpEnd(self)
        return ([e], [e], [_Entry(self.obj, end)]) if e is not None else ([], [], [_Entry(self.obj, end)])

    def draw(self, u):
        from .morphs import emit
        emit(self._items(u))


class _WarpEnd:
    """What a warp leaves on screen (worked out when first drawn)."""

    def __init__(self, warp):
        self.warp, self._d = warp, None

    def __call__(self):
        from .morphs import Drawing
        if self._d is None:
            self._d = Drawing(self.warp._items(1.0))
        self._d()

    @property
    def items(self):
        from .morphs import Drawing
        if self._d is None:
            self._d = Drawing(self.warp._items(1.0))
        return self._d.items


class ApplyMatrix(Warp):
    r"""Apply the matrix ``M`` to ``obj``, every point sliding from where it is to where the matrix takes it.

    ``M`` is $2 \times 2$, or $2 \times 3$ with a shift, acting about ``origin`` (by default $(0, 0)$ of ``P``'s
    data, else the drawing's centre)."""

    def __init__(self, obj, M, P=None, origin=None, step: float = 3.0, ease=None):
        M = np.asarray(M, float)
        if M.shape not in ((2, 2), (2, 3)):
            raise ValueError("M must be 2×2 or 2×3")
        self.M, self.origin = M, origin
        super().__init__(obj, self._apply, P, step, ease)

    def _apply(self, x, y):
        if self.origin is not None:
            ox, oy = self.origin
        elif self.P is not None:
            ox, oy = 0.0, 0.0
        else:
            ox, oy = self._d.center()
        dx, dy = x - ox, y - oy
        t = self.M[:, 2] if self.M.shape == (2, 3) else (0.0, 0.0)
        return ox + self.M[0, 0] * dx + self.M[0, 1] * dy + t[0], oy + self.M[1, 0] * dx + self.M[1, 1] * dy + t[1]


class ApplyComplex(Warp):
    """Apply a complex function to ``obj``, in the data coordinates of the plot ``P``.

    The point $z = x + iy$ goes to $f(z)$; ``f`` takes and returns numpy arrays of complex numbers."""

    def __init__(self, obj, f, P, step: float = 3.0, ease=None):
        self.f = f
        super().__init__(obj, self._apply, P, step, ease)

    def _apply(self, x, y):
        w = np.asarray(self.f(np.asarray(x) + 1j * np.asarray(y)), complex)
        return w.real, w.imag


class Homotopy(Warp):
    """Move ``obj`` by a homotopy, a point map that changes with time; its last state stays.

    ``h(x, y, t)`` returns ``(x', y')`` for numpy arrays, with $t$ running from 0 to 1 over the play, eased;
    $h(x, y, 0)$ should be the identity. It works in ``P``'s data coordinates, or in pt."""

    def __init__(self, obj, h, P=None, step: float = 3.0, ease=None):
        self.h = h
        super().__init__(obj, None, P, step, ease)

    def _map(self, x, y, u):
        X, Y = self.h(x, y, u)
        return np.asarray(X, float) * np.ones_like(x), np.asarray(Y, float) * np.ones_like(y)


class TracedPath(Animation):
    """Draw a trail behind a moving point, as a line in ``color``.

    ``point()`` (reading :class:`Value` s, say) is followed from the start of the
    play to the moment shown; ``fade`` is how many seconds of trail stay (None: all). It
    stays drawn after the play (``persist=False``: it goes)."""

    def __init__(self, point, color: str = "#0500b5", width: float = 1.2, fade: float | None = None,
                 persist: bool = True, dt: float = 1 / 60, ease=None):
        self.point, self.color, self.width, self.fade = point, color, width, fade
        self.persist, self.dt, self.ease = persist, dt, ease
        self._seq = self._span = None

    @property
    def label(self) -> str:
        return "Trace"

    def bind(self, screen):
        return [], [], [_Entry(self, lambda: self._trail(self._span[1]))] if self.persist else []

    def _trail(self, until):
        from .. import draw as _draw
        seq, (a, b) = self._seq, self._span
        if seq is None:
            return
        now = seq._now
        until = min(until, b)
        start = a if self.fade is None else max(a, until - self.fade)
        ts = np.r_[np.arange(start, until, self.dt), until]
        pts = []
        try:
            for t in ts:
                seq._update_values(float(t))
                pts.append(np.asarray(self.point(), float))
        finally:
            seq._update_values(now)
        if len(pts) > 1:
            _draw.poly(np.array(pts), stroke=self.color, width=self.width, fill=None)

    def draw(self, u):
        if self._seq is not None:
            self._trail(self._seq._now)


class Circumscribe(_Captured):
    """Trace a box around ``obj`` and let it fade away, a highlight that leaves nothing behind.

    The box (an ellipse with ``shape="circle"``) is ``pad`` pt out, in ``color``."""

    def __init__(self, obj, color: str = "#1EAAF3", pad: float = 4.0, width: float = 1.6, radius: float = 3.0,
                 shape: str = "box", ease=None):
        if shape not in ("box", "circle"):
            raise ValueError(f"Circumscribe: shape is 'box' or 'circle', not {shape!r}")
        super().__init__(obj)
        self.color, self.pad, self.width, self.radius, self.ease = color, pad, width, radius, ease
        self.shape = shape

    def bind(self, screen):
        self._take(screen)
        return [], [], []

    def draw(self, u):
        from .export import _ellipse_d, _rect_d
        from .morphs import Item, emit, parse_path, partial
        x0, y0, x1, y1 = self.drawing().bbox()
        p = self.pad
        if self.shape == "circle":
            # The ellipse through the box's corners (its axes √2 × the box's), then the padding.
            w, h = (x1 - x0) * 2 ** 0.5 + 2 * p, (y1 - y0) * 2 ** 0.5 + 2 * p
            d = _ellipse_d((x0 + x1 - w) / 2, (y0 + y1 - h) / 2, w, h)
        else:
            d = _rect_d(x0 - p, y0 - p, x1 - x0 + 2 * p, y1 - y0 + 2 * p, self.radius)
        (segs, _), = parse_path(d)
        trace = min(1.0, u / 0.55)
        fade = 1.0 - min(1.0, max(0.0, (u - 0.6) / 0.4))
        part = partial(segs, trace)
        if len(part) and fade > 0:
            look = {"fill": None, "stroke": self.color, "width": self.width, "dash": None, "cap": "round",
                    "opacity": 100 * fade}
            emit([Item([(part, trace >= 1)], look)])


class Blink(_Captured):
    """Blink ``obj`` ``n`` times, fading it out and back in; it is as it was afterwards."""

    def __init__(self, obj, n: int = 2, ease=None):
        super().__init__(obj)
        self.n = max(1, int(n))
        self.ease = "linear" if ease is None else ease

    def bind(self, screen):
        e = self._take(screen)
        return ([e], [], []) if e is not None else ([], [], [])

    def draw(self, u):
        from .morphs import _faded, emit
        k = 0.5 + 0.5 * math.cos(2 * math.pi * self.n * min(1.0, max(0.0, u)))
        emit([_faded(it, k) for it in self.drawing().items])


def _target_point(target):
    """A point ``(x, y)``, or the centre of a drawing."""
    if callable(target) or hasattr(target, "items"):
        from .morphs import capture
        return capture(target).center()
    return np.asarray(target, float)


def _window_of(segs, a: float, b: float):
    """The piece of a curve between fractions ``a`` and ``b`` of its length."""
    from .morphs import _reverse, partial
    a, b = max(0.0, a), min(1.0, b)
    if b <= a:
        return segs[:0]
    head = partial(segs, b)
    return _reverse(partial(_reverse(head), (b - a) / b)) if b > 0 else head[:0]


class PassingFlash(_Captured):
    """Run a stretch of light in ``color`` along the outlines of ``obj``, which itself stays as it is.

    ``length`` is the stretch's share of each outline."""

    def __init__(self, obj, color: str = "#1EAAF3", width: float = 3.0, length: float = 0.25, ease=None):
        super().__init__(obj)
        self.color, self.width, self.length, self.ease = color, width, length, ease

    def bind(self, screen):
        self._take(screen)
        return [], [], []

    def draw(self, u):
        from .morphs import Item, emit
        head = u * (1 + self.length)
        out = []
        for it in self.drawing().items:
            subs = [(_window_of(sg, head - self.length, head), False) for sg, _ in it.subs]
            subs = [(sg, c) for sg, c in subs if len(sg)]
            if subs:
                out.append(Item(subs, {"fill": None, "stroke": self.color, "width": self.width, "cap": "round",
                                       "opacity": 100}, src=it.src))
        emit(out)


class Wiggle(_Captured):
    """Wiggle ``obj`` in place, then let it settle as it was.

    It turns back and forth (``angle`` degrees, ``n`` times) while swelling to ``scale`` times its size."""

    def __init__(self, obj, angle: float = 8.0, scale: float = 1.1, n: int = 4, ease=None):
        super().__init__(obj)
        self.angle, self.scale, self.n, self.ease = angle, scale, n, ease

    def bind(self, screen):
        e = self._take(screen)
        return ([e], [], []) if e is not None else ([], [], [])

    def draw(self, u):
        from .morphs import emit
        d = self.drawing()
        h = _there_and_back(min(1.0, max(0.0, u)))
        turn = self.angle * math.sin(2 * math.pi * self.n * u) * h
        emit(d.transformed(_about(d.center(), 1 + (self.scale - 1) * h, turn)).items)


class Flash(Animation):
    """Flash a burst of ``n`` short rays out from ``target``; nothing stays.

    ``target`` is a point or a drawing's centre; each ray shoots out to ``radius`` and vanishes at its far end."""

    def __init__(self, target, color: str = "#1EAAF3", n: int = 12, radius: float = 24.0, width: float = 2.0,
                 ease=None):
        self.target, self.color, self.n, self.radius, self.width, self.ease = target, color, n, radius, width, ease
        if ease is None:
            self.ease = "out"

    def draw(self, u):
        from .morphs import Item, emit
        if u <= 0 or u >= 1:
            return
        c = _target_point(self.target)
        r0 = self.radius * 0.3
        tail = r0 + (self.radius - r0) * max(0.0, (u - 0.35) / 0.65)
        tip = r0 + (self.radius - r0) * min(1.0, u / 0.6)
        if tip - tail < 0.05:
            return
        out = []
        for k in range(self.n):
            a = 2 * math.pi * k / self.n
            d = np.array([math.cos(a), math.sin(a)])
            p, q = c + d * tail, c + d * tip
            seg = np.array([[p, p + (q - p) / 3, p + 2 * (q - p) / 3, q]])
            out.append(Item([(seg, False)], {"fill": None, "stroke": self.color, "width": self.width, "cap": "round",
                                             "opacity": 100}))
        emit(out)


class Broadcast(Animation):
    """Spread ``n`` rings out from ``target``, one after another, each fading as it grows.

    ``target`` is a point or a drawing's centre; each ring grows from nothing to ``radius``."""

    def __init__(self, target, color: str = "#3B5BDB", n: int = 4, radius: float = 60.0, width: float = 1.5,
                 ease=None):
        self.target, self.color, self.n, self.radius, self.width = target, color, n, radius, width
        self.ease = "linear" if ease is None else ease

    def draw(self, u):
        from .export import _ellipse_d
        from .morphs import Item, emit, parse_path
        c = _target_point(self.target)
        out = []
        for k in range(self.n):
            v = _window(u, k, self.n, 0.35)
            if v <= 0 or v >= 1:
                continue
            r = self.radius * (1 - (1 - v) ** 2)
            (segs, _), = parse_path(_ellipse_d(c[0] - r, c[1] - r, 2 * r, 2 * r))
            out.append(Item([(segs, True)], {"fill": None, "stroke": self.color, "width": self.width,
                                             "opacity": 100 * (1 - v)}))
        emit(out)


class FocusOn(Animation):
    """Close a spotlight in on ``target``, a translucent disc shrinking onto it; nothing stays.

    ``target`` is a point or a drawing's centre; the disc starts at ``radius`` and vanishes."""

    def __init__(self, target, color: str = "#6B6878", radius: float = 220.0, opacity: float = 30.0, ease=None):
        self.target, self.color, self.radius, self.opacity, self.ease = target, color, radius, opacity, ease

    def draw(self, u):
        from .export import _ellipse_d
        from .morphs import Item, emit, parse_path
        if u <= 0 or u >= 1:
            return
        c = _target_point(self.target)
        r = self.radius * (1 - u)
        (segs, _), = parse_path(_ellipse_d(c[0] - r, c[1] - r, 2 * r, 2 * r))
        emit([Item([(segs, True)], {"fill": self.color, "stroke": None, "opacity": self.opacity * min(1.0, 4 * u)})])


class CrossFade(Animation):
    """Fade ``a`` out while ``b`` fades in, without a morph, for drawings too different to morph well."""

    def __init__(self, a, b, ease=None):
        self.out, self.into, self.ease = FadeOut(a), FadeIn(b), ease
        self.anims = [self.out, self.into]

    def bind(self, screen):
        t1, r1, a1 = self.out.bind(screen)
        t2, r2, a2 = self.into.bind(screen)
        return t1 + [e for e in t2 if e not in t1], r1 + [e for e in r2 if e not in r1], a1 + a2

    def prepare(self, seq=None):
        self.out.prepare(seq)
        self.into.prepare(seq)

    def draw(self, u):
        self.out.draw(u)
        self.into.draw(u)


class Together(Animation):
    """Run animations side by side inside one play, each over the whole of it or staggered.

    ``lag``, from 0 to 1, starts each that fraction of its own length after the previous; all end together.
    Together can be nested."""

    def __init__(self, *anims, lag: float = 0.0, ease=None, label: str | None = None):
        if not anims or not all(isinstance(a, Animation) for a in anims):
            raise TypeError(f"{type(self).__name__} takes animations")
        self.anims, self.lag, self.ease, self._label = list(anims), lag, ease, label

    @property
    def label(self) -> str:
        return self._label or " + ".join(a.label for a in self.anims)

    def bind(self, screen):
        taken, removed, added = [], [], []
        for a in self.anims:
            t, r, ad = a.bind(screen)
            taken += [e for e in t if e not in taken]
            removed += [e for e in r if e not in removed]
            added += ad
        return taken, removed, added

    def prepare(self, seq=None):
        for a in self.anims:
            prep = getattr(a, "prepare", None)
            if prep is not None:
                prep(seq)

    def _local(self, a, v):
        return ease(a.ease)(v) if a.ease is not None else v

    def draw(self, u):
        n = len(self.anims)
        for i, a in enumerate(self.anims):
            a.draw(self._local(a, _window(u, i, n, self.lag)))

    def update(self, u):
        n = len(self.anims)
        for i, a in enumerate(self.anims):
            a.update(self._local(a, _window(u, i, n, self.lag)))

    def camera_path(self, u, cam, middle):
        n = len(self.anims)
        for i, a in enumerate(self.anims):
            cam = a.camera_path(self._local(a, _window(u, i, n, self.lag)), cam, middle)
        return cam

    def camera_end(self, cam):
        for a in self.anims:
            cam = a.camera_end(cam)
        return cam


class Lagged(Together):
    """Run animations as a wave, one after another and overlapping, as :class:`Together` with a stagger.

    ``lag`` is 0.25 by default."""

    def __init__(self, *anims, lag: float = 0.25, ease=None, label: str | None = None):
        super().__init__(*anims, lag=lag, ease=ease, label=label)


class Chain(Together):
    """Run animations one after another inside one play, each starting from what the previous left.

    ``weights`` are their shares of its length, equal by default. Chains can be nested."""

    def __init__(self, *anims, weights=None, ease=None, label: str | None = None):
        super().__init__(*anims, ease=ease, label=label)
        w = [float(x) for x in (weights or [1.0] * len(self.anims))]
        if len(w) != len(self.anims) or any(x < 0 for x in w) or sum(w) <= 0:
            raise ValueError("weights: one number ≥ 0 per animation, not all 0")
        total = sum(w)
        edges = np.cumsum([0.0] + w) / total
        self._spans = list(zip(edges[:-1], edges[1:]))

    @property
    def label(self) -> str:
        return self._label or " → ".join(a.label for a in self.anims)

    def bind(self, screen):
        scr = list(screen)
        self._own, self._added, self._taken = [], [], []
        claimed: list = []
        for a in self.anims:
            t, r, ad = a.bind(scr)
            # what it takes off the original screen that no earlier one took: drawn as it is until it starts
            self._own.append([e for e in t if e in screen and e not in claimed])
            claimed += t
            self._taken.append(t)
            self._added.append(ad)
            scr = [e for e in scr if e not in r] + list(ad)
        taken = [e for e in screen if e in claimed]
        removed = [e for e in screen if e not in scr]
        added = [e for e in scr if e not in screen]
        return taken, removed, added

    def draw(self, u):
        n = len(self.anims)
        active = next((i for i, (a, b) in enumerate(self._spans) if u < b), n - 1)
        for i, a in enumerate(self.anims):
            lo, hi = self._spans[i]
            if i < active:
                # finished: its result shows unless a later one that has started took it over
                later = [e for j in range(i + 1, active + 1) for e in self._taken[j]]
                if not any(e in later for e in self._added[i]):
                    a.draw(self._local(a, 1.0))
            elif i == active:
                v = (u - lo) / (hi - lo) if hi > lo else 1.0
                a.draw(self._local(a, min(1.0, max(0.0, v))))
            else:
                for e in self._own[i]:
                    _draw_obj(e.shown)

    def update(self, u):
        for i, a in enumerate(self.anims):
            lo, hi = self._spans[i]
            if u < lo:
                break
            v = (u - lo) / (hi - lo) if hi > lo else 1.0
            a.update(self._local(a, min(1.0, max(0.0, v))))

    def camera_path(self, u, cam, middle):
        for i, a in enumerate(self.anims):
            lo, hi = self._spans[i]
            if u < lo:
                break
            v = (u - lo) / (hi - lo) if hi > lo else 1.0
            cam = a.camera_path(self._local(a, min(1.0, max(0.0, v))), cam, middle)
        return cam


class Cycle(Together):
    """Move each drawing to where the next one is, and the last to where the first is.

    Their centres travel on arcs turning ``arc`` degrees, so they pass each other; they stay in their new places. ``sx.Swap(a, b)`` is
    the case of two."""

    def __init__(self, *objs, arc: float = 90.0, ease=None, label: str | None = None):
        if len(objs) < 2:
            raise ValueError(f"{type(self).__name__} needs at least two drawings")
        super().__init__(*[MoveTo(o, by=(0, 0), arc=arc) for o in objs], ease=ease, label=label)

    @property
    def label(self) -> str:
        return self._label or type(self).__name__

    def bind(self, screen):
        for m in self.anims:
            m._take(screen)
        centres = [m.drawing().center() for m in self.anims]
        for i, m in enumerate(self.anims):
            m.by, m.to = None, centres[(i + 1) % len(centres)]
        return super().bind(screen)


class Swap(Cycle):
    """Make ``a`` and ``b`` trade places, passing each other on arcs of ``arc`` degrees."""

    def __init__(self, a, b, arc: float = 90.0, ease=None, label: str | None = None):
        super().__init__(a, b, arc=arc, ease=ease, label=label)


class ChangeSpeed(Animation):
    """Play ``anim`` at a changing speed within its play.

    ``speeds`` maps points of the play (from 0 to 1) to relative speeds, joined linearly (``{0: 1, 0.4: 0.2, 0.6: 0.2, 1: 1}`` slows down through the middle). The animation
    still runs from its start to its end over the play."""

    def __init__(self, anim, speeds: dict, ease=None):
        if not isinstance(anim, Animation):
            raise TypeError("ChangeSpeed takes an animation")
        pts = sorted((float(k), float(v)) for k, v in speeds.items())
        if not pts or any(v < 0 for _, v in pts) or any(not 0 <= k <= 1 for k, _ in pts):
            raise ValueError("speeds: {point in 0..1: speed ≥ 0}")
        if pts[0][0] > 0:
            pts.insert(0, (0.0, pts[0][1]))
        if pts[-1][0] < 1:
            pts.append((1.0, pts[-1][1]))
        u = np.linspace(0, 1, 513)
        v = np.interp(u, [k for k, _ in pts], [s for _, s in pts])
        cum = np.r_[0, np.cumsum((v[1:] + v[:-1]) / 2 * np.diff(u))]
        if cum[-1] <= 0:
            raise ValueError("speeds: not all 0")
        self._u, self._p = u, cum / cum[-1]
        self.anim, self.anims, self.ease = anim, [anim], ease

    @property
    def label(self) -> str:
        return self.anim.label

    def _map(self, u):
        return float(np.interp(min(1.0, max(0.0, u)), self._u, self._p))

    def bind(self, screen):
        return self.anim.bind(screen)

    def prepare(self, seq=None):
        prep = getattr(self.anim, "prepare", None)
        if prep is not None:
            prep(seq)

    def draw(self, u):
        self.anim.draw(self._map(u))

    def update(self, u):
        self.anim.update(self._map(u))

    def camera_path(self, u, cam, middle):
        return self.anim.camera_path(self._map(u), cam, middle)

    def camera_end(self, cam):
        return self.anim.camera_end(cam)


class Type(FadeIn):
    """Type ``obj`` out shape by shape behind a caret; it stays afterwards.

    Its shapes (a label's glyphs, a code block's characters) appear one at a time in drawing
    order behind a caret on the line being typed (``cursor=False``: none), which goes away at the end. Shapes far
    bigger than a glyph (a code block's panel) are there from the start, with a faint band on the line being
    typed (``line=False``: none)."""

    def __init__(self, obj, cursor: bool = True, color: str | None = None, line: bool = True, ease=None):
        super().__init__(obj)
        self.cursor, self.color, self.line = cursor, color, line
        self.ease = "linear" if ease is None else ease

    def _split(self):
        """(backdrops, glyphs): shapes covering a quarter of the drawing's box or more are backdrops."""
        d = self.drawing()
        x0, y0, x1, y1 = d.bbox()
        whole = max((x1 - x0) * (y1 - y0), 1e-9)
        back, glyphs = [], []
        for it in d.items:
            a, b, c, e = it.bbox()
            (back if (c - a) * (e - b) >= 0.25 * whole and len(d.items) > 1 else glyphs).append(it)
        return back, glyphs

    def draw(self, u):
        from .morphs import Item, emit, parse_path
        from .export import _rect_d
        back, glyphs = self._split()
        k = len(glyphs) if u >= 1 else int(min(1.0, max(0.0, u)) * len(glyphs) + 1e-9)
        out = list(back)
        if u < 1 and glyphs:
            ref = glyphs[k - 1] if k else glyphs[0]
            boxes = np.array([g.bbox() for g in glyphs])
            hs = boxes[:, 3] - boxes[:, 1]
            hm = float(np.median(hs[hs > 0])) if np.any(hs > 0) else 1.0
            cy = (boxes[:, 1] + boxes[:, 3]) / 2
            r = ref.bbox()
            on_line = np.abs(cy - (r[1] + r[3]) / 2) < 0.6 * hm
            ly0, ly1 = float(boxes[on_line, 1].min()), float(boxes[on_line, 3].max())
            col = self.color or ref.look.get("fill") or ref.look.get("stroke") or "#1F1F1F"
            if self.line and back:
                bx = back[0].bbox()
                pad = 0.25 * hm
                (segs, _), = parse_path(_rect_d(bx[0], ly0 - pad, bx[2] - bx[0], ly1 - ly0 + 2 * pad, 0))
                out.append(Item([(segs, True)], {"fill": col, "stroke": None, "opacity": 7}))
            out += glyphs[:k]
            if self.cursor:
                x = r[2] + 0.12 * hm if k else r[0] - 0.12 * hm
                h = ly1 - ly0
                (segs, _), = parse_path(_rect_d(x, ly0 - 0.08 * h, max(0.6, 0.08 * hm), 1.16 * h, 0))
                out.append(Item([(segs, True)], {"fill": col, "stroke": None, "opacity": 100}))
        else:
            out += glyphs[:k]
        emit(out)


# ---------------------------------------------------------------- sequences
def _main_line():
    """The line of the main script that made the current call (None when it isn't the main script's): the Narration
    panel edits a voiceover there, and inserts new ones before a segment's line."""
    try:
        from ..client import _site
        _, _, src = _site()
    except (ImportError, AttributeError, ValueError):
        return None
    return src["line"] if src and "file" not in src else None


class _Step:
    __slots__ = ("kind", "start", "end", "label", "anims", "ease", "lag", "before", "taken", "after", "cam0", "cam1",
                 "cam_i", "anim_z", "line")

    def __init__(self, kind, start, end, label, anims=(), ease_fn=None, lag=0.0):
        self.kind, self.start, self.end, self.label = kind, start, end, label
        self.anims, self.ease, self.lag = list(anims), ease_fn, lag
        self.before, self.taken, self.after = [], {}, []
        self.anim_z: dict = {}  # each animation's z (what it draws is drawn among the drawings by z)
        self.cam0 = self.cam1 = _CAM0
        self.cam_i = None
        self.line = None


class Sequence:
    r"""A timeline of animations in time order, which draws any moment of itself when called.

    Called with $t \in [0, 1]$ (as :class:`~splinx.anim.Anim` does) it draws the moment $t \cdot T$, where $T$ is
    its duration; :meth:`at` takes seconds."""

    def __init__(self):
        self._ops: list = []
        self._op_lines: list = []  # the main script's line of each op (None: elsewhere), for the app's editing
        self._steps: list | None = None
        self._vals: list | None = None
        self._now = 0.0
        self.size = None  # (W, H) of the frames, set by Anim before drawing
        self._holds: list = []  # segments whose last frame is held longer (the app's narration; see set_holds)

    # ------------------------------------------------------------ building
    def _push(self, op):
        self._ops.append(op)
        self.__dict__.setdefault("_op_lines", []).append(_main_line() if op[0] in ("play", "wait", "sound") else None)
        self._steps = self._vals = None
        self.__dict__.pop("_edge_cache", None)
        return self

    def add(self, *objs, z: float = 0.0):
        """Show these drawing functions from now on, drawn after what is already on screen at the same ``z``.

        A drawing with a higher ``z`` is drawn over those with lower ones, whenever it was added; animations of it
        keep its ``z``). Adding a drawing that is on screen again moves it to that ``z`` from then on."""
        return self._push(("add", objs, float(z)))

    def background(self, color: str):
        """Put a backdrop of ``color`` over the whole canvas, under everything, from now on."""
        def backdrop():
            from .. import draw as _draw
            _draw._BG = color  # axes drawn on it pick light ink when it is dark
            if SKIP_BACKGROUND:  # a transparent export (mov, webm, PNG frames): only the art
                return
            W, H = self._canvas()
            _draw.rect(0, 0, W, H, fill=color, stroke=None)
        backdrop.__name__ = "background"
        self._bg = color  # what insets stand on by default
        return self.add(backdrop, z=-1e9)

    def remove(self, *objs):
        """Take these off the screen now."""
        return self._push(("remove", objs))

    def play(self, *anims, duration: float = 1.0, ease="smooth", lag: float = 0.0, label: str | None = None):
        """Run animations together over ``duration`` seconds, eased.

        The easing is a name from :data:`EASINGS` or a function. With ``lag`` in $[0, 1)$, each animation starts that fraction of its length after the previous one."""
        if not anims:
            raise ValueError("play() needs at least one animation")
        for a in anims:
            if not isinstance(a, Animation):
                raise TypeError(f"play() takes animations (sx.Animate, sx.Transform, …), not {type(a).__name__}")
        if duration < 0 or not math.isfinite(duration):
            raise ValueError(f"duration must be a finite number ≥ 0, not {duration}")
        return self._push(("play", anims, float(duration), ease, float(lag), label))

    def camera(self, center=None, zoom: float | None = None, rotation: float | None = None, duration: float = 1.0,
               ease="smooth", label: str | None = None):
        """Move the view (see :class:`CameraMove`) over ``duration`` seconds; 0 sets it at once."""
        return self.play(CameraMove(center, zoom, rotation), duration=duration, ease=ease, label=label)

    def wait(self, seconds: float = 1.0, label: str | None = None):
        """Hold the picture for ``seconds``."""
        if seconds < 0 or not math.isfinite(seconds):
            raise ValueError(f"wait() needs a finite number of seconds ≥ 0, not {seconds}")
        return self._push(("wait", float(seconds), label))

    def slide(self, label: str | None = None, loop: bool = False):
        """Begin a new slide now.

        ``label`` is its name, by default "Slide k". In a presentation each slide plays
        on a click and then holds its last frame; with ``loop=True`` it plays its span over and over while held
        (an idle animation). Content before the first mark is a slide of its own."""
        if label is not None and not isinstance(label, str):
            raise TypeError(f"slide label must be text, not {type(label).__name__}")
        return self._push(("slide", label, bool(loop)))

    next_slide = slide

    def sound(self, path: str, volume: float = 1.0, offset: float = 0.0):
        """Play the audio file ``path`` (or a built-in effect: "whoosh", "impact", "chime", "riser", "click",
        "tick") from now, without changing the timing of what follows.

        Playback starts ``offset`` seconds into the file, at ``volume`` (1: as recorded). It doesn't change the timing: what follows starts now too. MP4, MOV and WebM exports mix every sound into
        the video's audio track; :attr:`sounds` lists them."""
        path = _audio_file(path)
        if not (volume >= 0 and math.isfinite(volume)) or not (offset >= 0 and math.isfinite(offset)):
            raise ValueError(f"sound(): volume and offset must be finite numbers ≥ 0, not {volume!r}, {offset!r}")
        return self._push(("sound", path, float(volume), float(offset), None, "sound"))

    @contextmanager
    def voiceover(self, path: str | None = None, text: str | None = None, volume: float = 1.0,
                  voice: str | None = None, rate: float | None = None):
        """Play a narration clip while the animations in the ``with`` block run, then wait until it has finished.

        The audio file ``path`` plays from now, and the sequence waits for its end (no wait when the animations
        outlast it). ``text`` is what it says (kept with :attr:`sounds`, for captions). Without ``path`` the computer says
        ``text``, offline: the neural voice when ``splinx[voice]`` is installed, else the system's (a narration in its
        own right, or a draft to time the animation by until the line is recorded; ``voice`` and ``rate`` as
        :func:`narrator`).
        Yields the clip's length in seconds (a :class:`Spoken`: a number, with the line's word timing), to time the
        block's animations by::

            with seq.voiceover("vo/01-intro.m4a", "A circle and its radius.") as d:
                seq.play(sx.Create(circle), duration=d / 2)
            with seq.voiceover(text="Its area grows with the square of the radius."):   # the computer's voice for now
                seq.play(sx.Write(area))

        Inside the block, :meth:`at_word` (``sx.at_word``) waits until a word is spoken, so the next animation starts on
        it; ``d.word("square")`` is that word's time from the start of the line."""
        if path is None:
            if not text:
                raise ValueError("voiceover() needs a recorded file, or the text for the computer's voice to say")
            from . import speech
            path = speech.speak(text, voice, rate)
        path = _audio_file(path)
        if not (volume >= 0 and math.isfinite(volume)):
            raise ValueError(f"voiceover(): volume must be a finite number ≥ 0, not {volume!r}")
        if text is not None and not isinstance(text, str):
            raise TypeError(f"voiceover text must be text, not {type(text).__name__}")
        length = audio_duration(path)
        self._push(("sound", path, float(volume), 0.0, text, "voice", voice, rate))
        key = object()
        self._push(("voice", key, None))
        spoken = Spoken(length, path, text)
        self.__dict__.setdefault("_open_voices", []).append((key, spoken))
        try:
            yield spoken
        finally:
            self._open_voices.pop()
        self._push(("voice", key, length))

    def at_word(self, word: str, n: int = 1, end: bool = False):
        """Inside a :meth:`voiceover` block: wait until ``word`` (its ``n``-th occurrence in the line) is spoken, so
        what comes next starts on it (``end``: when it has been said). Nothing waits when the block's animations are
        already past it."""
        open_voices = self.__dict__.get("_open_voices") or []
        if not open_voices:
            raise ValueError("at_word() goes inside a `with sx.voiceover(...)` block")
        key, spoken = open_voices[-1]
        at = spoken.word(word, n, end)
        return self._push(("at", key, at, word))

    def set_holds(self, holds) -> "Sequence":
        """Hold segments' last frames longer: ``[{"segment": label, "occurrence": k, "seconds": s}]``.

        After the ``k``-th segment labelled ``label`` (1 for the first) the picture holds for ``s`` seconds more, and
        everything after it starts that much later; ``{"segment": "", "occurrence": 0}`` holds the first frame before
        anything plays. This is how narration placed in the app's Narration panel stretches an animation to fit its
        lines (exports from the app pass them); each hold is a wait labelled ``"narration hold"``."""
        out = []
        for h in holds or []:
            secs = float(h.get("seconds", 0.0))
            if not (math.isfinite(secs) and secs >= 0):
                raise ValueError(f"set_holds(): seconds must be a finite number ≥ 0, not {secs!r}")
            if secs > 0:
                out.append((str(h.get("segment", "")), int(h.get("occurrence", 1)), secs))
        self._holds = out
        self._steps = self._vals = None
        self.__dict__.pop("_edge_cache", None)
        return self

    # ------------------------------------------------------------ compiling
    def _compile(self) -> list:
        if self._steps is not None:
            return self._steps
        self._compiling = True
        try:
            return self._compile_steps()
        finally:
            self._compiling = False

    def _compile_steps(self) -> list:
        screen: list[_Entry] = []
        steps, t = [], 0.0
        cam = _CAM0

        def find(obj):
            for e in screen:
                if e.obj is obj:
                    return e
            return None

        zs: dict = {}  # each drawing's z as of now
        marks: list = []  # (seconds, label, loop) of each slide mark
        sounds: list = []  # {"path", "start", "volume", "offset", "text"} of each sound
        voices: dict = {}  # when each open voiceover began
        held: dict = {}  # (segment label, occurrence) -> seconds held after it (set_holds)
        for label, occ, secs in self._holds:
            held[(label, occ)] = held.get((label, occ), 0.0) + secs
        seen: dict = {}  # segments so far, by label

        def hold_after(st):
            """Hold the picture after segment ``st`` when the narration asks for it."""
            nonlocal t
            if st.end <= st.start:
                return
            k = seen[st.label] = seen.get(st.label, 0) + 1
            extra = held.get((st.label, k), 0.0)
            if extra > 1e-9:
                h = _Step("wait", t, t + extra, HOLD_LABEL)
                h.before = h.after = list(screen)
                h.cam0 = h.cam1 = cam
                steps.append(h)
                t += extra

        if held.get(("", 0), 0.0) > 1e-9:
            first = _Step("wait", 0.0, held[("", 0)], HOLD_LABEL)
            first.before = first.after = []
            first.cam0 = first.cam1 = cam
            steps.append(first)
            t += held[("", 0)]

        def put(scr, e):
            """Insert ``e`` after every entry with the same z or lower (drawing order within a z: order added)."""
            if e.z is None:
                e.z = zs.get(id(e.obj), 0.0)
            i = len(scr)
            while i > 0 and scr[i - 1].z > e.z:
                i -= 1
            scr.insert(i, e)

        lines = self.__dict__.get("_op_lines", [])
        for oi, op in enumerate(self._ops):
            if op[0] in ("add", "remove") and oi > 0 and self._ops[oi - 1][0] == "slide" and t > 0:
                import warnings
                warnings.warn(f"sx.{op[0]} right after sx.slide at {t:g} s already shows on the slide before's last "
                              "frame: bring it in with an animation (sx.FadeIn …) or put it before the mark",
                              stacklevel=2)
            if op[0] == "add":
                for o in op[1]:
                    zs[id(o)] = op[2]
                    old = find(o)
                    if old is None:
                        put(screen, _Entry(o))
                    elif old.z != op[2]:
                        screen.remove(old)
                        old.z = op[2]
                        put(screen, old)
            elif op[0] == "remove":
                for o in op[1]:
                    e = find(o)
                    if e is not None:
                        screen.remove(e)
            elif op[0] == "slide":
                marks.append((t, op[1], op[2]))
            elif op[0] == "sound":
                sounds.append({"path": op[1], "start": t, "volume": op[2], "offset": op[3], "text": op[4],
                               "kind": op[5] if len(op) > 5 else "sound",
                               **({"voice": op[6], "rate": op[7]} if len(op) > 7 else {}),
                               **({"line": lines[oi]} if oi < len(lines) and lines[oi] else {})})
            elif op[0] == "at":
                pad = voices.get(op[1], t) + op[2] - t
                if pad > 1e-9:  # hold until the word is spoken
                    st = _Step("wait", t, t + pad, f"until {op[3]}")
                    st.before = st.after = list(screen)
                    st.cam0 = st.cam1 = cam
                    steps.append(st)
                    t += pad
                    hold_after(st)
            elif op[0] == "voice":
                if op[2] is None:
                    voices[op[1]] = t
                else:
                    pad = voices.pop(op[1]) + op[2] - t
                    if pad > 1e-9:  # the narration outlasts its animations: hold until it ends
                        st = _Step("wait", t, t + pad, "voiceover")
                        st.before = st.after = list(screen)
                        st.cam0 = st.cam1 = cam
                        steps.append(st)
                        t += pad
                        hold_after(st)
            elif op[0] == "wait":
                st = _Step("wait", t, t + op[1], op[2] or "wait")
                st.line = lines[oi] if oi < len(lines) else None
                st.before = st.after = list(screen)
                st.cam0 = st.cam1 = cam
                steps.append(st)
                t += op[1]
                hold_after(st)
            else:
                _, anims, dur, ease_name, lag, label = op
                st = _Step("play", t, t + dur, label or " + ".join(a.label for a in anims), anims, ease(ease_name), lag)
                st.line = lines[oi] if oi < len(lines) else None
                for a in _all_anims(anims):
                    a._seq, a._span = self, (t, t + dur)
                st.before = list(screen)
                after = list(screen)
                for i, a in enumerate(anims):
                    taken, removed, added = a.bind(st.before)
                    for e in taken:
                        st.taken.setdefault(id(e), i)
                    for e in removed:
                        if e in after:
                            after.remove(e)
                    for e in added:
                        put(after, e)
                    first = added[0] if added else (taken[0] if taken else None)
                    obj = getattr(a, "obj", None)
                    st.anim_z[i] = first.z if first is not None and first.z is not None else zs.get(id(obj), 0.0)
                st.after = after
                screen = after
                st.cam0 = st.cam1 = cam
                if any(isinstance(a, CameraMove) for a in _all_anims(anims)):
                    st.cam_i = 0
                    for a in anims:
                        st.cam1 = a.camera_end(st.cam1)
                cam = st.cam1
                steps.append(st)
                t += dur
                hold_after(st)
        final = _Step("end", t, t, "end")
        final.before = final.after = list(screen)
        final.cam0 = final.cam1 = cam
        steps.append(final)
        self._marks = marks
        self._sounds = sounds
        self._steps = steps
        return steps

    @property
    def duration(self) -> float:
        """The length of the sequence in seconds, from the first segment's start to the last one's end."""
        return self._compile()[-1].start

    @property
    def sounds(self) -> list[dict]:
        """The sounds and voiceovers placed with :meth:`sound` and :meth:`voiceover`.

        Each is ``{"path", "start", "end", "volume", "offset", "text", "kind"}`` in seconds; ``end`` is where the clip
        stops playing, ``kind`` is ``"voice"`` for a voiceover and ``"sound"`` for a sound."""
        self._compile()
        return [{**s, "end": s["start"] + max(0.0, audio_duration(s["path"]) - s["offset"])} for s in self._sounds]

    @property
    def segments(self) -> list[dict]:
        """The segments of the sequence, one per play or wait, as ``[{"label", "start", "end"}]`` in seconds."""
        return [{"label": s.label, "start": round(s.start, 6), "end": round(s.end, 6)}
                for s in self._compile() if s.kind in ("play", "wait") and s.end > s.start]

    def segment_lines(self) -> list:
        """The main script's line of each of :attr:`segments` (None where unknown): the app inserts a voiceover moved
        into the script before its segment's line."""
        return [s.line for s in self._compile() if s.kind in ("play", "wait") and s.end > s.start]

    @property
    def slides(self) -> list[dict]:
        """The slides :meth:`slide` marks, empty when nothing is marked.

        Each is ``{"label", "start", "end", "start_frame", "hold_frame", "loop"}`` (seconds; frames counted from 1
        at 30 fps, :class:`~splinx.anim.Anim` ``.slides`` gives them at its own frame
        count)."""
        return self.slide_list()

    def slide_list(self, n: int | None = None, loop: bool = False) -> list[dict]:
        """Return :attr:`slides` with frames counted for ``n`` frames of a looping or non-looping animation.

        ``n`` defaults to 30 frames per second."""
        self._compile()
        return _slides_from_marks(self._marks, self.duration, n, loop)

    def prepare(self, W=None, H=None):
        """Prepare for drawing frames of the given size, doing once the work every frame shares.

        Anim calls this before drawing frames."""
        if W is not None:
            self.size = (float(W), float(H))
        for st in self._compile():
            for a in st.anims:
                prep = getattr(a, "prepare", None)
                if prep is not None:
                    prep(self)

    # ------------------------------------------------------------ drawing
    def _progress(self, st: _Step, s: float, i: int) -> float:
        n = len(st.anims)
        raw = (s - st.start) / (st.end - st.start) if st.end > st.start else 1.0
        span = 1.0 / (1.0 + st.lag * (n - 1)) if n > 1 else 1.0
        local = min(1.0, max(0.0, (raw - i * st.lag * span) / span))
        own = st.anims[i].ease
        return ease(own)(local) if own is not None else st.ease(local)

    def step_at(self, seconds: float):
        steps = self._compile()
        for st in steps[:-1]:
            if st.start <= seconds < st.end:
                return st
        return steps[-1]

    def camera_at(self, seconds: float):
        """Return the view at that moment as ``(center, zoom, rotation)``; a None centre is the canvas centre."""
        st = self.step_at(seconds)
        if st.cam_i is None or st.kind != "play":
            return st.cam0 if st.kind == "play" else st.cam1
        W, H = self._canvas()
        cam = st.cam0
        for i, a in enumerate(st.anims):
            cam = a.camera_path(self._progress(st, seconds, i), cam, (W / 2, H / 2))
        return cam

    def _canvas(self):
        if self.size:
            return self.size
        from .. import check
        return check._canvas

    def _edges(self, st: _Step) -> dict:
        """Return when each animation of a play, nested ones included, starts and ends, in seconds.

        These are the last moment its progress is still 0 and the first it reaches 1, sampled over the play."""
        cache = self.__dict__.setdefault("_edge_cache", {})
        if id(st) in cache:
            return cache[id(st)]
        anims = _all_anims(st.anims)
        ts = np.linspace(st.start, st.end, 401) if st.end > st.start else np.array([st.start])
        seen = {id(a): [0.0] * len(ts) for a in anims}
        k = 0
        for a in anims:
            def rec(u, a=a, orig=a.update):
                seen[id(a)][k] = u
                orig(u)
            a.update = rec
        saved = [v._now for v in self._vals]
        try:
            for k, t in enumerate(ts):
                self._update_values(float(t), always=True)   # also without Values: each one's progress
        finally:
            for a in anims:
                del a.update
            for v, x in zip(self._vals, saved):
                v._now = x
        out = {}
        for a in anims:
            us = seen[id(a)]
            started = next((i for i, u in enumerate(us) if u > 1e-9), len(ts) - 1)
            done = next((i for i, u in enumerate(us) if u >= 1 - 1e-9), len(ts) - 1)
            out[id(a)] = (float(ts[max(0, started - 1)]), float(ts[done]))
        cache[id(st)] = out
        return out

    @contextmanager
    def _values_at(self, anim, edge: str):
        """Set every :class:`Value` as it is when ``anim`` starts or ends (``edge``), restored afterwards.

        While the
        sequence is being compiled (a move measuring what it moves) the values stay as they are."""
        if self.__dict__.get("_compiling"):
            yield
            return
        steps = self._compile()
        if self._vals is None:
            self._vals = _values([a for st in steps for a in st.anims])
        st = next((st for st in steps if st.kind == "play" and any(a is anim for a in _all_anims(st.anims))), None)
        if st is None:
            yield
            return
        from .updaters import _CURRENT
        t = self._edges(st)[id(anim)][0 if edge == "start" else 1]
        saved = [v._now for v in self._vals]
        # the scene clock too (sx.now()), so a drawing that reads it is captured at that moment, not at 0
        clock = (_CURRENT[0], self.__dict__.get("_now", 0.0))
        _CURRENT[0], self._now = self, t
        self._update_values(t)
        try:
            yield
        finally:
            for v, x in zip(self._vals, saved):
                v._now = x
            _CURRENT[0], self._now = clock

    def _update_values(self, seconds: float, always: bool = False):
        """Set every :class:`Value` as it is at that moment, from its start through each play up to then.

        ``always``: update the animations even without a Value to set (to see their progress, as :meth:`_edges`
        does)."""
        steps = self._compile()
        if self._vals is None:
            self._vals = _values([a for st in steps for a in st.anims])
        if not self._vals and not always:
            return
        for v in self._vals:
            v._now = v.initial
        for st in steps:
            if st.start > seconds:
                break
            if st.kind != "play":
                continue
            for i, a in enumerate(st.anims):
                a.update(1.0 if seconds >= st.end else self._progress(st, seconds, i))

    def inset(self, region, window, **kw):
        """Add a magnifying inset from now on and return it (see :class:`splinx.inset.Inset`).

        ``remove`` takes it off; ``z.show()``, ``z.move(to)``, ``z.zoom(k)`` and ``z.window_to(box)`` animate it."""
        from .insets import Inset
        i = Inset(region, window, **kw)
        self.add(i, z=1e9)
        return i

    def at(self, seconds: float):
        """Draw the moment ``seconds`` into the sequence, with the insets on screen then.

        The moment is drawn through the camera when it has moved, and the insets on screen then (each drawing what the moment shows, enlarged)."""
        from .insets import Inset
        insets = [e.obj for e in self.step_at(seconds).before if isinstance(e.obj, Inset)]
        if insets:
            from .morphs import capture
            d = capture(lambda: self._at(seconds))
            d()
            for i in insets:
                i.draw(d.items, bg=getattr(self, "_bg", None))
            return None
        return self._at(seconds)

    def _at(self, seconds: float):
        from .updaters import _CURRENT
        _CURRENT[0] = self
        self._now = seconds
        self._update_values(seconds)
        _DRAWING[0] += 1
        try:
            center, zoom, rotation = self.camera_at(seconds)
            if center is None and zoom == 1 and rotation == 0:
                return self._moment(seconds)
            W, H = self._canvas()
            try:
                with _camera(camera_matrix(center, zoom, rotation, W, H)):
                    self._moment(seconds)
            except NotImplementedError as e:
                raise NotImplementedError(f"with the camera moved, everything on screen is redrawn through it: {e}") from None
        finally:
            _DRAWING[0] -= 1

    def _moment(self, seconds: float):
        st = self.step_at(seconds)
        if st.kind != "play":
            for e in st.before:
                _draw_obj(e.shown)
            return
        drawn, todo = set(), []
        for e in st.before:
            i = st.taken.get(id(e))
            if i is None:
                todo.append((e.z or 0.0, lambda e=e: _draw_obj(e.shown)))
            elif i not in drawn:
                drawn.add(i)
                todo.append((e.z or 0.0, lambda i=i: st.anims[i].draw(self._progress(st, seconds, i))))
        for i in range(len(st.anims)):
            if i not in drawn:
                todo.append((st.anim_z.get(i, 0.0), lambda i=i: st.anims[i].draw(self._progress(st, seconds, i))))
        # by z, in order within a z (sorted is stable)
        for _, fn in sorted(todo, key=lambda x: x[0]):
            fn()

    def __call__(self, t: float):
        self.at(t * self.duration)


_DEFAULT = Sequence()


def sequence(reset: bool = False) -> Sequence:
    """Return the default sequence that :func:`play`, :func:`wait`, :func:`add` and :func:`remove` build.

    ``reset=True`` starts a new one."""
    global _DEFAULT
    if reset:
        _DEFAULT = Sequence()
    return _DEFAULT


def play(*anims, duration: float = 1.0, ease="smooth", lag: float = 0.0, label: str | None = None) -> Sequence:
    """Run animations together on the default sequence, as :meth:`Sequence.play`."""
    return _DEFAULT.play(*anims, duration=duration, ease=ease, lag=lag, label=label)


def wait(seconds: float = 1.0, label: str | None = None) -> Sequence:
    """Hold the picture on the default sequence, as :meth:`Sequence.wait`."""
    return _DEFAULT.wait(seconds, label)


def slide(label: str | None = None, loop: bool = False) -> Sequence:
    """Begin a new slide now on the default sequence, as :meth:`Sequence.slide`."""
    return _DEFAULT.slide(label, loop)


next_slide = slide


def _slides_from_marks(marks, duration: float, n: int | None = None, loop: bool = False) -> list[dict]:
    """Return the slides given by marks ``(seconds, label, loop)`` in time order over ``duration`` seconds.

    See :attr:`Sequence.slides`; frames are counted for ``n`` frames, by default 30 per second."""
    marks = list(marks)
    if not marks:
        return []
    if marks[0][0] > 1e-9:
        marks.insert(0, (0.0, None, False))  # what plays before the first mark
    spans = []
    for i, (t, label, lp) in enumerate(marks):
        end = min(duration, marks[i + 1][0]) if i + 1 < len(marks) else duration
        if end - t > 1e-9:  # two marks at once: the later one; a mark at the very end: nothing to show
            spans.append((t, end, label, lp))
    if not spans:  # only marks, no time: one still slide
        spans = [(0.0, duration, marks[-1][1], marks[-1][2])]
    n = n or max(2, int(round(duration * 30)))
    return _slide_frames([{"label": label or f"Slide {i + 1}", "start": round(t, 6), "end": round(end, 6),
                          "loop": lp} for i, (t, end, label, lp) in enumerate(spans)], n, duration, loop)


def _slide_frames(slides: list, n: int, duration: float, loop: bool = False) -> list[dict]:
    """Return the slides with ``start_frame`` and ``hold_frame`` added, the frames nearest their start and end.

    The slides are ``{"label", "start", "end", "loop"}`` in seconds; the frames count from 1, of ``n``, as :class:`~splinx.anim.Anim` numbers them."""
    def frame(sec):
        if duration <= 0:
            return 1
        u = min(1.0, max(0.0, sec / duration))
        return max(1, min(n, 1 + int(math.floor(u * (n if loop else n - 1) + 0.5))))

    out = []
    for s in slides:
        a, b = frame(s["start"]), frame(s["end"])
        out.append({**s, "start_frame": a, "hold_frame": max(a, b)})
    return out


def inset(region, window, **kw):
    """Add a magnifying inset to the default sequence and return it (see :meth:`Sequence.inset`)."""
    return _DEFAULT.inset(region, window, **kw)


class Spoken(float):
    """A spoken line's length in seconds, which also knows when each of its words is said (:attr:`words`)."""

    def __new__(cls, length: float, path: str, text: str | None):
        obj = super().__new__(cls, length)
        obj.path, obj.text = path, text
        return obj

    @property
    def words(self) -> list[dict]:
        """``[{"text", "start", "end"}]`` in seconds from the start of the line: exact for the neural voice, found by
        alignment for other voices and recordings (``splinx-cli align``); empty when unknown."""
        if "_words" not in self.__dict__:
            from . import speech
            w = speech.words(self.path)
            if not w and self.text:
                times = speech.align(self.path, self.text.split())
                w = [{"text": x, "start": a, "end": b} for x, (a, b) in zip(self.text.split(), times or [])]
            self._words = w
        return self._words

    def word(self, word: str, n: int = 1, end: bool = False) -> float:
        """When the ``n``-th occurrence of ``word`` starts (``end``: ends), in seconds from the start of the line.

        Matching ignores case and punctuation; ``word`` may be several words ("the curve"), timed from the first."""
        def norm(w):
            return "".join(c for c in w.casefold() if c.isalnum() or c in "_^\\$")
        want = [norm(x) for x in word.split()]
        ws = self.words
        if not ws:
            raise ValueError(f"no word timing for {self.text!r}: the neural voice reports it, other voices need splinx-cli")
        seen = 0
        for i in range(len(ws) - len(want) + 1):
            if [norm(w["text"]) for w in ws[i:i + len(want)]] == want:
                seen += 1
                if seen == n:
                    return float(ws[i + len(want) - 1]["end"] if end else ws[i]["start"])
        raise ValueError(f"the line {self.text!r} doesn't say {word!r}" + (f" {n} times" if n > 1 else ""))


def _audio_file(path) -> str:
    """``path`` as an absolute path to an audio file that exists."""
    if not isinstance(path, (str, os.PathLike)):
        raise TypeError(f"an audio file's path, not {type(path).__name__}")
    name = path[len("builtin:"):] if isinstance(path, str) and path.startswith("builtin:") else path
    if name in EFFECT_SOUNDS and not os.path.isfile(name):
        return effect_sound(name)
    p = os.path.abspath(os.fspath(path))
    if not os.path.isfile(p):
        raise FileNotFoundError(f"no audio file {path!r}")
    return p


_DURATIONS: dict = {}


def audio_duration(path: str) -> float:
    """Return the length of the audio file ``path`` in seconds, remembered per file and change."""
    p = _audio_file(path)
    key = (p, os.path.getmtime(p), os.path.getsize(p))
    if key not in _DURATIONS:
        import shutil
        import subprocess
        if not shutil.which("ffprobe"):
            raise RuntimeError("sounds need ffprobe (part of ffmpeg) to read their length")
        r = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", p],
                           capture_output=True, text=True)
        try:
            _DURATIONS[key] = float(r.stdout.strip())
        except ValueError:
            raise ValueError(f"can't read the length of {path!r} as audio: {r.stderr.strip() or 'no duration'}") from None
    return _DURATIONS[key]


def sound(path: str, volume: float = 1.0, offset: float = 0.0) -> Sequence:
    """Play an audio file from now on the default sequence, as :meth:`Sequence.sound`."""
    return _DEFAULT.sound(path, volume, offset)


def voiceover(path: str | None = None, text: str | None = None, volume: float = 1.0, voice: str | None = None,
              rate: float | None = None):
    """Play a narration clip on the default sequence, as :meth:`Sequence.voiceover`."""
    return _DEFAULT.voiceover(path, text, volume, voice, rate)


def at_word(word: str, n: int = 1, end: bool = False) -> Sequence:
    """Inside a ``voiceover`` block of the default sequence: wait until ``word`` is spoken (see :meth:`Sequence.at_word`)."""
    return _DEFAULT.at_word(word, n, end)


def narrator(voice: str | None = None, rate: float | None = None, engine: str | None = None,
             wpm: float | None = None):
    """Set the voice, rate (or measured pace ``wpm``) and engine of ``sx.voiceover(text=…)`` narration from now on
    (see :mod:`splinx.anim.speech`)."""
    from . import speech
    speech.narrator(voice, rate, engine, wpm)


def speak(text: str, voice: str | None = None, rate: float | None = None, engine: str | None = None,
          wpm: float | None = None) -> str:
    """Return an audio file of ``text`` spoken by the computer, offline and cached (see :mod:`splinx.anim.speech`)."""
    from . import speech
    return speech.speak(text, voice, rate, engine, wpm=wpm)


def pronounce(written: str, spoken: str | None = None, ipa: str | None = None, kind: str = "word",
              case: bool = False, recording: str | None = None) -> list:
    """Say ``written`` as ``spoken`` (or ``ipa``, or as said in the sound file ``recording``) in this script's
    narration; captions keep the written text (see :mod:`splinx.anim.speech` and :mod:`splinx.anim.phonemes`)."""
    from . import speech
    return speech.pronounce(written, spoken, ipa, kind, case, recording)


EFFECT_SOUNDS = ("whoosh", "impact", "chime", "riser", "click", "tick")


def effect_sound(name: str) -> str:
    """Return a WAV file of the built-in sound effect ``name`` ("whoosh", "impact", "chime", "riser", "click",
    "tick"; the Narration panel's effects), made once by the engine and kept in the cache. :func:`sound` takes the
    name directly: ``sx.sound("whoosh")``."""
    if name not in EFFECT_SOUNDS:
        raise ValueError(f"no built-in sound {name!r}: {', '.join(EFFECT_SOUNDS)}")
    import subprocess

    from .. import storage
    from ..client import find_cli
    cli = find_cli()
    st = os.stat(cli)
    folder = storage.cache_dir("sfx")
    path = os.path.join(folder, f"{name}-{st.st_size:x}{int(st.st_mtime):x}.wav")
    if not os.path.isfile(path):
        os.makedirs(folder, exist_ok=True)
        part = f"{path}.{os.getpid()}.part.wav"
        r = subprocess.run([cli, "audio", "sfx", name, part], capture_output=True, text=True)
        if r.returncode != 0 or not os.path.isfile(part):
            raise RuntimeError(f"couldn't make the sound {name!r}: {r.stderr.strip() or r.stdout.strip()}")
        os.replace(part, path)
    return path


_DRAWING = [0]  # > 0 while a moment of a sequence is being drawn


def drawing() -> bool:
    """Whether a frame is being drawn now (inside a drawing function) rather than the script being set up."""
    return _DRAWING[0] > 0


def background(color: str):
    """Put a backdrop of ``color`` under everything, in the default sequence or in a still figure.

    In the default sequence see :meth:`Sequence.background`; called while a still figure is drawn (``sx.single``, ``sx.doc``), under everything in that figure."""
    from .. import draw as _draw
    if _draw._DOC_SIZE is not None:
        return _draw._static_background(color)
    return _DEFAULT.background(color)


def add(*objs, z: float = 0.0) -> Sequence:
    """Show drawing functions from now on in the default sequence, as :meth:`Sequence.add`."""
    return _DEFAULT.add(*objs, z=z)


def remove(*objs) -> Sequence:
    """Take drawings off the screen now in the default sequence, as :meth:`Sequence.remove`."""
    return _DEFAULT.remove(*objs)


def camera(center=None, zoom: float | None = None, rotation: float | None = None, duration: float = 1.0,
           ease="smooth", label: str | None = None) -> Sequence:
    """Move the view of the default sequence, as :meth:`Sequence.camera`."""
    return _DEFAULT.camera(center, zoom, rotation, duration, ease, label)


@contextmanager
def view(center=None, zoom: float = 1.0, rotation: float = 0.0):
    """Draw the block through a camera, for scenes written as a function of time.

    ``center`` is shown at the middle of the canvas, magnified ``zoom`` times and turned ``rotation`` degrees
    clockwise."""
    from .. import check
    W, H = check._canvas
    with _camera(camera_matrix(center, zoom, rotation, W, H)):
        yield


@contextmanager
def _camera(M):
    r"""Draw what the block draws moved by the affine map ``M``, a $2 \times 3$ matrix.

    The layout check (:mod:`splinx.check`) records
    it where it shows."""
    from .. import check as _check
    from .. import draw as _draw
    from .morphs import Drawing, _Capture, emit
    rec = _Capture(forward=("artboard.finish",))   # the finish pass is the frame's, not the view's
    saved, start = _draw._S, len(_check._items)
    _draw._S = rec
    try:
        yield
    finally:
        _draw._S = saved
    _check.transform(start, M)
    emit(Drawing(rec.items).transformed(M).items)
    for command, params in rec.forwarded:
        saved.queue(command, **params)


# ---------------------------------------------------------------- numbers that count
_DIGITS = "0123456789.,-+%"


def _glyph(ch: str):
    """One character typeset alone (math mode): its outline at size 10, its advance and the baseline."""
    from .. import tex as _tex
    src = {"%": r"\%", "-": "-"}.get(ch, ch)
    return _tex.render(f"${src}$", 10.0)


def decimal(value, x, y, size, digits: int = 2, color: str = "#1F1F1F", anchor: str = "left", prefix: str = "",
            suffix: str = "", sign: bool = False) -> float:
    """Draw a number typeset as LaTeX maths at baseline (x, y), quick enough to change every frame.

    Its characters are typeset once each and set side by side, and ``prefix`` and ``suffix`` (LaTeX, for example
    a variable name and an equals sign) once per label. ``digits`` is the number of digits after the point;
    ``sign`` adds a plus sign to positive numbers. Returns the width."""
    from .. import check as _check
    from .. import draw as _draw
    from ..tex import xform
    text = f"{value:+.{digits}f}" if sign else f"{value:.{digits}f}"
    text = text.replace("-", "−")
    sc = size / 10.0
    parts = []
    for ch in text:
        g = _glyph("-" if ch == "−" else ch)
        parts.append((g, g["width"] * sc))
    pre = _draw.texw(prefix, size) if prefix else 0.0
    suf = _draw.texw(suffix, size) if suffix else 0.0
    # after a relation (x = …) the space TeX puts there; else the parts touch as typeset
    tail = prefix.replace("$", "").rstrip()
    gap = 0.278 * size if tail.endswith(("=", "<", ">", "\\approx", "\\le", "\\ge", "\\sim")) else 0.0
    w = pre + gap + sum(a for _, a in parts) + suf
    x0 = {"left": x, "center": x - w / 2, "right": x - w}[anchor]
    if prefix:
        _draw.tex(prefix, x0, y, size, color)
    cx = x0 + pre + gap
    ds = []
    for g, adv in parts:
        top = y - g["baseline"] * sc
        ds += [xform(d, sc, 0, 0, sc, cx, top) for d, _ in g["paths"]]
        cx += adv
    if ds:
        # the number is a label to the layout check too (the prefix and suffix record themselves)
        tops = [y - g["baseline"] * sc for g, _ in parts]
        bottoms = [t + g["height"] * sc for t, (g, _) in zip(tops, parts)]
        _check.add(_check.Item("text", (x0 + pre + gap, min(tops), cx, max(bottoms)), _draw._origin(), label=text,
                               size=size))
        _draw.session().queue("path.create", d=" ".join(ds), closed=True, appearance={"fill": color, "stroke": None},
                              label=_draw._label_tag(text, size))
    if suffix:
        _draw.tex(suffix, cx, y, size, color)
    return w

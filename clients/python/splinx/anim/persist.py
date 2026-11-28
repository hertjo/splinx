"""Persistent scenes: an animation built once as a document of keyframes, not redrawn by Python every frame.

``sx.Anim`` calls its scene for every frame and draws it anew. A persistent scene instead draws its objects once,
into a real document, and turns every ``play`` into keyframes on them: moves become x and y keys, fades opacity
keys, turns rotation keys, a :class:`~splinx.anim.timeline.Value` bound to a property becomes keys baked from its
eased course (``anim.bake``, a few keys within a tolerance). The result is an ordinary animated document: it plays
on the app's Timeline, every key can be dragged and every beat retimed, and it renders natively
(``anim.export``) without Python in the loop:

    from splinx import draw as sx
    from splinx.anim import persist as p

    with p.Scene("intro", 640, 360) as sc:
        dot = sx.circle(120, 180, 16, fill="#3B5BDB", stroke=None)
        sc.play(p.fade_in(dot), duration=0.6)
        sc.play(p.move(dot, dx=400), duration=1.2)
        sc.wait(0.5)
        sc.export("intro.mp4")

``sc.at_word("agent")`` anchors the beats after it to a word of the narration (a Timeline marker): those
properties are written as ``since("agent")`` expressions, so re-voicing the narration moves them without edits.
``sx.Anim(name, W, H, persistent=True)`` gives the same :class:`Scene`.

``sc.morph(eq, latex)`` and ``sc.steps(eq, [...])`` rewrite a live equation step by step (equation steps on the
Timeline, see :mod:`splinx.anim.equations`).
"""
from __future__ import annotations

import numpy as np

__all__ = ["Scene", "move", "move_to", "fade_in", "fade_out", "rotate", "scale", "change"]

_EASES = {"smooth": "ease", "linear": "linear", "in": "easeIn", "out": "easeOut", "back": "easeBack",
          "elastic": "easeElastic", "bounce": "easeBounce", "spring": "easeSpring", "expoIn": "easeExpoIn",
          "expoOut": "easeExpoOut", "expo": "easeExpo"}


class Move:
    """One property of one object going to a value over a play (what :func:`move`, :func:`fade_in`… return)."""

    def __init__(self, obj, prop: str, target: float, relative: bool = False, start: float | None = None):
        self.id = obj.id if hasattr(obj, "id") else int(obj)
        self.prop, self.target, self.relative, self.start = prop, float(target), relative, start

    def __iter__(self):  # several properties at once (move: x and y) unpack into their moves
        yield self


class _Many(Move):
    def __init__(self, moves):
        self.moves = moves

    def __iter__(self):
        yield from self.moves


def move(obj, dx: float = 0.0, dy: float = 0.0) -> Move:
    """Move ``obj`` by (``dx``, ``dy``) points from where it is then."""
    return _Many([m for m, d in ((Move(obj, "x", dx, True), dx), (Move(obj, "y", dy, True), dy)) if d])


def move_to(obj, x: float | None = None, y: float | None = None) -> Move:
    """Move ``obj`` to the offset (``x``, ``y``) points from where it was drawn."""
    return _Many([Move(obj, p, v) for p, v in (("x", x), ("y", y)) if v is not None])


def fade_in(obj) -> Move:
    """Fade ``obj`` in: hidden until the play, at full opacity after it."""
    return Move(obj, "opacity", 100.0, start=0.0)


def fade_out(obj) -> Move:
    """Fade ``obj`` out."""
    return Move(obj, "opacity", 0.0)


def rotate(obj, degrees: float) -> Move:
    """Turn ``obj`` by ``degrees`` about its centre."""
    return Move(obj, "rotation", degrees, True)


def scale(obj, k: float) -> Move:
    """Scale ``obj`` to ``k`` times its drawn size."""
    return Move(obj, "scale", k)


def change(obj, prop: str, value: float) -> Move:
    """Any number property (``"strokeWidth"``, ``"z"``, ``"effect:<id>:<param>"``…) going to ``value``."""
    return Move(obj, prop, value)


_REST = {"x": 0.0, "y": 0.0, "rotation": 0.0, "scale": 1.0, "scaleX": 1.0, "scaleY": 1.0}


class Scene:
    """A document built once whose plays are keyframes (see the module). Use it as a context manager; the
    document stays open inside the block, so :meth:`export`, :meth:`render_frames` and :meth:`save` go there."""

    def __init__(self, name: str, W: float, H: float, fps: float = 30.0, out: str | None = None, **_ignored):
        self.name, self.W, self.H, self.fps, self.out = name, W, H, float(fps), out
        self.t = 0.0
        self._anchor = None          # (word, n, marker time) the beats are tied to
        self._segs: dict = {}        # (id, prop) → [(t0, t1, v0, v1, ease, anchor)]
        self._now: dict = {}         # (id, prop) → its value at the clock
        self._binds: list = []       # (Value, id, prop, fn)
        self._baked: list = []       # (id, prop, [(t, v)])
        self._ctx = None
        self.labels: list = []       # [(label, t0, t1)]
        self._steps: dict = {}       # equation id → [step]: written as equation.steps

    # -- the document -------------------------------------------------------------------------------------------
    def __enter__(self):
        from .. import draw as sx
        self._ctx = sx.doc(self.name, self.W, self.H, out=self.out)
        self._ctx.__enter__()
        return self

    def __exit__(self, *exc):
        if exc[0] is None:
            self.commit()
        return self._ctx.__exit__(*exc)

    @staticmethod
    def _session():
        from ..draw import session
        s = session()
        if hasattr(s, "flush"):
            s.flush()
        return s

    # -- building -----------------------------------------------------------------------------------------------
    def bind(self, value, obj, prop: str, fn=None) -> "Scene":
        """Drive ``obj``'s ``prop`` from a :class:`~splinx.anim.timeline.Value`: ``sc.play(value.to(3))`` then keys
        it with ``fn(value)`` (the value itself without ``fn``), sampled at the scene's rate and baked."""
        self._binds.append((value, obj.id if hasattr(obj, "id") else int(obj), prop, fn or (lambda v: v)))
        return self

    def _value(self, key):
        if key in self._now:
            return self._now[key]
        return 100.0 if key[1] == "opacity" else _REST.get(key[1], 0.0)

    def play(self, *moves, duration: float = 1.0, ease: str = "smooth", lag: float = 0.0, label: str | None = None):
        """Run moves (and ``Value.to`` animations of bound values) together from the clock for ``duration``
        seconds, eased; ``lag`` starts each next one later by that share of the duration. Returns the scene."""
        from .timeline import ValueTo
        flat = []
        for m in moves:
            flat += list(m) if isinstance(m, Move) else [m]
        t0, n = self.t, len(flat)
        span = duration / (1 + lag * (n - 1)) if n > 1 and lag else duration
        for i, m in enumerate(flat):
            a = t0 + i * lag * span
            b = a + span
            if isinstance(m, ValueTo):
                self._play_value(m, a, b, ease)
                continue
            key = (m.id, m.prop)
            v0 = m.start if m.start is not None else self._value(key)
            v1 = v0 + m.target if m.relative else m.target
            if m.start is not None and key not in self._segs:
                # hidden from the start until it fades in
                self._segs.setdefault(key, []).append((0.0, 0.0, m.start, m.start, "hold", None))
            self._segs.setdefault(key, []).append((a, b, v0, v1, ease, self._anchor))
            self._now[key] = v1
        self.t = t0 + duration
        if label:
            self.labels.append((label, t0, self.t))
        return self

    def _play_value(self, anim, a: float, b: float, ease: str):
        from .timeline import ease as easing
        f = easing(anim.ease or ease)
        v = anim.v
        start = np.asarray(v._now, float)
        end = start + np.asarray(anim.target, float) if anim.relative else np.asarray(anim.target, float)
        n = max(2, int(round((b - a) * self.fps)) + 1)
        ts = np.linspace(a, b, n)
        course = [start + (end - start) * f(u) for u in np.linspace(0.0, 1.0, n)]
        for value, oid, prop, fn in self._binds:
            if value is v:
                self._baked.append((oid, prop, [(float(t), float(fn(Value_norm(c)))) for t, c in zip(ts, course)]))
        v._now = Value_norm(end)

    def wait(self, seconds: float = 1.0, label: str | None = None):
        """Hold for ``seconds``."""
        if label:
            self.labels.append((label, self.t, self.t + seconds))
        self.t += seconds
        return self

    def at(self, t: float):
        """Put the clock at ``t`` seconds (and stop anchoring to a word)."""
        self.t, self._anchor = float(t), None
        return self

    def mark(self, name: str, duration: float | None = None):
        """A Timeline marker called ``name`` at the clock (expressions read it with ``since("name")``)."""
        from . import markers
        markers.set(name, self.t, duration)
        return self

    def at_word(self, word: str, n: int = 1):
        """Go to where the marker (or narration word) ``word`` is, the ``n``-th of that name, and tie the beats
        after it to it: their properties are written as ``since()`` expressions, so they move with the marker."""
        from . import markers
        # counted as since() counts them: "The" and "the" are the same word
        found = [m for m in markers.listing(words=True) if m["name"].lower() == word.lower()]
        if len(found) < n:
            raise ValueError(f"no marker or narration word {word!r} (#{n}): add one with sc.mark() or narration")
        self.t = float(found[n - 1]["t"])
        self._anchor = (word, n, self.t)
        return self

    def sound(self, sound: str, offset: float = 0.0, db: float = 0.0):
        """A sound effect at the clock (``"whoosh"``, ``"chime"``, … or a file; ``offset`` seconds later). After
        :meth:`at_word` (a narration word or a marker) it is tied to that marker, so it moves with it."""
        from . import markers
        if self._anchor is not None:
            word, n, t0 = self._anchor
            markers.sound(sound, at=word, n=n, offset=self.t - t0 + offset, db=db)
        else:
            markers.sound(sound, t=self.t + offset, db=db)
        return self

    def morph(self, eq, latex: str, duration: float = 1.0, at_word: str | None = None, n: int = 1, hints=None,
              cancel=None, ease: str = "smooth", **options):
        r"""Rewrite the live equation ``eq`` into ``latex`` over ``duration`` seconds from the clock, glyph by glyph,
        as an equation step (``equation.steps``): what stays slides to its new place, a term that changes side arcs
        over the rest with its sign turning, and parts struck with ``\cancel{…}`` in the source before go.

        ``at_word`` starts the step on that narration word or marker (its ``n``-th), and the clock goes there
        first; after :meth:`at_word` the step is tied to that word too, so re-voicing moves it. ``hints``
        (``{"part before": "part of latex"}``) pairs parts, ``cancel`` lists parts of the source before to strike
        out; ``options`` are the step's other options (``stagger``, ``arc``, ``copies``, ``force``, ``mode``,
        ``align``, ``strikeColor``). The clock moves on by ``duration``. Returns the scene."""
        oid = eq.id if hasattr(eq, "id") else int(eq)
        steps = self._steps.get(oid)
        if steps is None:
            s = self._session()
            first = s.ex("equation.inspect", id=oid)["latex"]
            steps = self._steps[oid] = [{"latex": first, "t": 0}]
        if at_word is not None:
            self.at_word(at_word, n)
        step = {"latex": str(latex), "duration": float(duration), "ease": ease}
        if hints:
            step["hints"] = [{"a": a, "b": b} for a, b in dict(hints).items()]
        if cancel:
            step["cancel"] = [str(c) for c in cancel]
        step.update(options)
        if self._anchor is not None:
            word, k, at = self._anchor
            step.update(word=word, n=k)
            if abs(self.t - at) > 1e-9:
                step["offset"] = self.t - at
        else:
            step["t"] = self.t + float(duration)
        steps.append(step)
        self.t += float(duration)
        return self

    def steps(self, eq, lines, duration: float = 1.0, wait: float = 1.0, **options):
        r"""Play a derivation on the live equation ``eq``: each of ``lines`` (LaTeX, or ``{latex, duration?,
        at_word?, hints?, cancel?, …}``) is a :meth:`morph`, with ``wait`` seconds between them. Returns the
        scene."""
        for k, line in enumerate(lines):
            if k:
                self.wait(wait)
            spec = dict(line) if isinstance(line, dict) else {"latex": line}
            latex = spec.pop("latex")
            d = spec.pop("duration", duration)
            self.morph(eq, latex, d, **{**options, **spec})
        return self

    # -- writing ------------------------------------------------------------------------------------------------
    def commit(self) -> dict:
        """Write the scene's keys and expressions into the document (done on leaving the block, and before an
        export). Returns ``{keys, expressions, baked}``."""
        s = self._session()
        keys = exprs = 0
        for (oid, prop), segs in self._segs.items():
            if any(sg[5] is not None for sg in segs):
                s.ex("anim.setExpression", ids=[oid], prop=prop, expr=_expression(segs))
                exprs += 1
                continue
            for t0, t1, v0, v1, ease, _ in segs:
                s.ex("anim.setKey", ids=[oid], prop=prop, t=t0, value=v0, ease="hold" if ease == "hold" else ease)
                s.ex("anim.setKey", ids=[oid], prop=prop, t=t1, value=v1)
                keys += 2
        baked = 0
        for oid, prop, samples in self._baked:
            r = s.ex("anim.bake", ids=[oid], prop=prop, samples=samples)
            baked += sum(tr["keys"] for tr in r["tracks"])
        for oid, steps in self._steps.items():
            # the first step is the equation as it was drawn: a step only starting on a word has no t
            s.ex("equation.steps", id=oid, steps=steps)
        self._steps = {}
        end = max([self.t] + [sg[1] for segs in self._segs.values() for sg in segs] +
                  [smp[-1][0] for _, _, smp in self._baked if smp])
        s.ex("anim.settings", duration=max(end, 1.0 / self.fps), fps=self.fps)
        self._segs, self._baked = {}, []
        return {"keys": keys, "expressions": exprs, "baked": baked}

    def export(self, path: str, scale: float = 2.0, **opts) -> dict:
        """Commit, then render the document natively to a video or GIF (``anim.export``)."""
        from . import frames
        self.commit()
        return frames.export(path, scale=scale, **opts)

    def render_frames(self, dir: str, **opts) -> dict:
        """Commit, then render frame files natively (``anim.renderFrames``)."""
        from . import frames
        self.commit()
        return frames.render_frames(dir, **opts)

    def save(self, path: str) -> dict:
        """Commit, then save the animated document (``file.saveAs``): open it in the app to edit the motion."""
        self.commit()
        return self._session().ex("file.saveAs", path=path)


def Value_norm(v):  # noqa: N802  (mirrors Value._norm)
    a = np.asarray(v, float)
    return float(a) if a.ndim == 0 else a


def _num(v: float) -> str:
    return f"{v:.6g}"


def _expression(segs) -> str:
    """Segments as one expression: the last one begun gives the value, each eased over its own clock (seconds since
    its word, or since its start)."""
    def clock(t0, anchor):
        if anchor is None:
            return f"(t - {_num(t0)})"
        word, n, at = anchor
        off = t0 - at
        tail = f", {n}" if n != 1 else ""
        return f"(since({word!r}{tail}) - {_num(off)})" if off else f"since({word!r}{tail})"

    out = None
    for t0, t1, v0, v1, ease, anchor in segs:
        c = clock(t0, anchor)
        if ease == "hold" or t1 <= t0:
            term = _num(v1)
        else:
            term = f"{_EASES.get(ease, 'ease')}({c}, 0, {_num(t1 - t0)}, {_num(v0)}, {_num(v1)})"
        out = term if out is None else f"{term} if {c} >= 0 else {out}"
    return out or "value"

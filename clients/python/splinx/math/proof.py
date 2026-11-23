r"""Proofs played step by step, each step with its statement, the parts of the figure it uses, its marks and a line
of narration.

A proof is a sequence of steps. Each step states something (a card in a column beside the figure: Given, Construct,
a numbered step, Claim, and the closing square), shows the objects it needs, marks the equal parts, highlights what
it talks about and says one line of narration. :class:`Proof` records all of it in a persistent scene
(:class:`~splinx.anim.persist.Scene`): every reveal is a key, every line a narration line of the document, and the
beats of a step are tied to a word of its line, so voicing or re-recording the narration moves the proof with it.

    from splinx.anim import persist as p
    with p.Scene("thales", 960, 540) as sc:
        G = sm.Construction(P)
        ...                                                     # points, circles, segments, marks
        pf = sm.Proof(sc, x=40, y=70, width=300)
        pf.given(r"$AB$ is a diameter, $P$ on the circle", show=[circ, A, B, O, P], say="Take a circle with diameter A B.")
        pf.step(r"$OA = OP = OB$", show=[OP], mark=[ticks], say="All three are radii.", at="radii")
        pf.claim(r"$\angle APB = 90^\circ$", show=[right], say="So the angle at P is a right angle.", at="right")
        pf.qed()
        sc.export("thales.mp4")

Objects are any drawing functions: construction objects (drawn on like a compass and a ruler: stroked lines grow
from their first point), shapes, labels. Each is drawn into the document once, at its step, and is hidden before.
"""
from __future__ import annotations

import re

from .. import draw as _draw
from .theme import math_theme

__all__ = ["Proof"]

_TAGS = {"given": "Given", "construct": "Construct", "claim": "Claim", "qed": None}


class _Collect:
    """Stands in for the session while a drawing function runs: passes every command on and keeps what it made."""

    def __init__(self, session, draw_on: bool):
        self._s, self.draw_on, self.made = session, draw_on, []

    def queue(self, command, **p):
        length = None
        if command == "path.create" and self.draw_on:
            length = _stroke_only_length(p)
            if length is not None:   # a dash as long as the path, shifted off it: the stroke grows as it shifts back
                ap = dict(p["appearance"])
                ap["dash"] = list(_draw_on_dash(length)[:2])
                p = {**p, "appearance": ap}
        h = self._s.queue(command, **p)
        self.made.append((command, h, length, p.get("appearance") or {}))
        return h

    def __getattr__(self, name):
        return getattr(self._s, name)


def _draw_on_dash(length: float) -> tuple[float, float, float]:
    """The dash, gap and starting offset that draw a stroke of ``length`` on: one dash longer than the path, and an
    offset that puts the path's start inside the gap (not on its edge, where a round cap would show a dot)."""
    return length + 1.0, length + 3.0, length + 2.0


def _stroke_only_length(p) -> float | None:
    """The length of a stroked, unfilled, undashed path (one that can be drawn on), else None."""
    from ..anim.morphs import _lengths, _parsed
    ap = p.get("appearance") or {}
    if not ap.get("stroke") or ap.get("fill") or ap.get("dash") or not p.get("d"):
        return None
    subs = _parsed(p["d"])
    if not subs:
        return None
    L = float(sum(_lengths(s).sum() for s, _ in subs))
    return L if L > 0.5 else None


class _Placed:
    """What one drawing function made in the document: ``[(id, drawable length or None, appearance)]``."""

    def __init__(self, parts):
        self.parts = parts

    @property
    def ids(self):
        return [i for i, _, _ in self.parts]


class Proof:
    """A proof played step by step in a persistent scene ``scene`` (see the module).

    The statements stand in a column ``width`` pt wide from (``x``, ``y``), in LaTeX at ``size`` pt; ``col`` is
    their colour, ``accent`` that of the tags and highlights (the math theme's ink and sky). ``duration`` is how
    long one reveal takes, ``lag`` the share of it by which each next object of a step starts later, ``hold`` the
    pause after a step without narration. ``dim`` is the opacity (0–100) earlier statements fade to when a new
    one comes. ``steps`` may list the steps at once, as dicts of :meth:`step`'s arguments with an optional
    ``kind`` (``"given"``, ``"construct"``, ``"claim"``, ``"qed"``)."""

    def __init__(self, scene, x: float = 40.0, y: float = 70.0, width: float = 300.0, size: float = 17.0, col=None,
                 accent=None, duration: float = 0.9, lag: float = 0.35, hold: float = 1.2, dim: float = 45.0,
                 gap: float = 16.0, steps=None):
        t = math_theme()
        self.sc, self.x, self.y, self.width, self.size = scene, float(x), float(y), float(width), float(size)
        self.col, self.accent = col or t.ink, accent or t.sky
        self.duration, self.lag, self.hold, self.dim, self.gap = float(duration), float(lag), float(hold), dim, gap
        self.cursor = self.y
        self.n = 0                 # numbered steps so far
        self.cards: list = []      # the statements shown so far (_Placed)
        self.lines: list = []      # narration line ids
        self._words = 0            # word markers made from the narration so far
        self._end = 0.0            # when the last line is said
        self._placed: dict = {}    # id(drawing function) → what it made
        for st in steps or []:
            st = dict(st)
            kind = st.pop("kind", "step")
            getattr(self, kind)(**st)

    # ---------------------------------------------------------------- the steps
    def given(self, text=None, **kw) -> "Proof":
        """The hypotheses: a step tagged Given."""
        return self._step("given", text, **kw)

    def construct(self, text=None, **kw) -> "Proof":
        """An auxiliary construction: a step tagged Construct."""
        return self._step("construct", text, **kw)

    def step(self, text=None, show=(), mark=(), highlight=(), say: str | None = None, at: str | None = None,
             duration: float | None = None, hold: float | None = None, draw_on: bool = True) -> "Proof":
        """One numbered step of the argument.

        ``text`` is its statement (LaTeX text: words with ``$…$`` maths), ``show`` the objects it draws (drawing
        functions, drawn in order), ``mark`` the marks it adds after them (equal ticks, angle arcs: they fade in),
        ``highlight`` objects already shown that it points at (their strokes thicken and settle back), ``say`` its
        narration line, and ``at`` the word of that line its beats start on (default the first). ``draw_on=False``
        fades stroked objects in instead of drawing them on."""
        return self._step("step", text, show, mark, highlight, say, at, duration, hold, draw_on)

    def claim(self, text=None, **kw) -> "Proof":
        """What is to be shown, or what has been shown: a step tagged Claim."""
        return self._step("claim", text, **kw)

    def qed(self, text=None, **kw) -> "Proof":
        """The end of the proof: the closing square after the last statement (and ``text``, if given)."""
        return self._step("qed", text, **kw)

    # ---------------------------------------------------------------- recording
    def _step(self, kind, text=None, show=(), mark=(), highlight=(), say=None, at=None, duration=None, hold=None,
              draw_on=True):
        from ..anim import persist as p
        sc = self.sc
        dur = self.duration if duration is None else float(duration)
        if say:
            self._say(say, at)
        start = sc.t
        moves = []
        # earlier statements step back
        if self.cards and kind == "qed":   # the proof is complete: every statement comes back
            moves = [p.change(i, "opacity", _opacity(ap)) for card in self.cards for i, _, ap in card.parts]
        elif self.cards and self.dim is not None and self.dim < 100:
            moves = [p.change(i, "opacity", _opacity(ap) * self.dim / 100) for card in self.cards
                     for i, _, ap in card.parts]
        if moves:
            sc.play(*moves, duration=dur * 0.6)
            sc.t = start   # the new statement comes in as the old ones step back
        card = self._card(kind, text)
        if card is not None:
            sc.play(*self._reveal(card, fade=True), duration=dur)
        self._beats(show, mark, highlight, dur, draw_on)
        if not say:
            sc.wait(self.hold if hold is None else hold)
        elif hold:
            sc.wait(hold)
        self._end = max(self._end, sc.t)
        return self

    def _beats(self, show, mark, highlight, dur, draw_on):
        sc = self.sc
        shown = [self._place(o, draw_on) for o in _seq(show) if id(o) not in self._placed]   # each drawn once
        if shown:
            moves = [m for pl in shown for m in self._reveal(pl, fade=not draw_on)]
            sc.play(*moves, duration=dur, lag=self.lag if len(moves) > 1 else 0.0, ease="smooth")
        marks = [self._place(o, False) for o in _seq(mark) if id(o) not in self._placed]
        if marks:
            sc.play(*[m for pl in marks for m in self._reveal(pl, fade=True)], duration=dur * 0.7,
                    lag=0.25 if len(marks) > 1 else 0.0)
        hl = [o for o in _seq(highlight)]
        if hl:
            self._highlight(hl, dur)

    def _place(self, obj, draw_on: bool) -> _Placed:
        """Draw ``obj`` into the document now, keeping the ids it made."""
        if isinstance(obj, _Placed):
            return obj
        s = _draw.session()
        rec = _Collect(s, draw_on)
        saved = _draw._S
        _draw._S = rec
        try:
            obj()
        finally:
            _draw._S = saved
        if hasattr(s, "flush"):
            s.flush()
        parts = []
        for command, h, length, ap in rec.made:
            if command in ("path.create", "shape.ellipse", "shape.rectangle", "text.create", "tex.create",
                           "equation.create", "file.place") or command.endswith(".create"):
                i = h.id
                if i is not None:
                    parts.append((int(i), length, ap))
        placed = _Placed(parts)
        self._placed[id(obj)] = placed
        return placed

    def _reveal(self, placed: _Placed, fade: bool):
        from ..anim import persist as p
        out = []
        for i, length, ap in placed.parts:
            if length is not None and not fade:
                out.append(p.Move(i, "dashOffset", 0.0, start=_draw_on_dash(length)[2]))
            else:   # up to its own opacity (a translucent fill stays translucent)
                out.append(p.Move(i, "opacity", _opacity(ap), start=0.0))
        return out

    def _highlight(self, objs, dur):
        from ..anim import persist as p
        sc = self.sc
        up, down = [], []
        for o in objs:
            pl = self._placed.get(id(o)) or (o if isinstance(o, _Placed) else None)
            if pl is None:
                continue
            for i, _, ap in pl.parts:
                if ap.get("stroke"):
                    w = float(ap.get("width") or 1.0)
                    # from its drawn width (a key's default rest is 0)
                    up.append(p.Move(i, "strokeWidth", w * 2.4, start=None if (i, "strokeWidth") in sc._now else w))
                    down.append(p.change(i, "strokeWidth", w))
                else:
                    up.append(p.scale(i, 1.6))
                    down.append(p.scale(i, 1.0))
        if up:
            sc.play(*up, duration=dur * 0.45, ease="out")
            sc.play(*down, duration=dur * 0.8, ease="smooth")

    # ---------------------------------------------------------------- statements
    def _card(self, kind, text):
        if kind == "step":
            self.n += 1
            tag = f"{self.n}"
        else:
            tag = _TAGS[kind]
        if kind == "qed" and not text:
            return self._tombstone()
        if not text:
            return None
        size, col, accent = self.size, self.col, self.accent
        lines = _wrap(text, size, self.width - (2.2 * size if kind == "step" else 0.0))
        lead = size * 1.32
        top = self.cursor

        def card():
            if kind == "step":
                _draw.text(tag, self.x, top + size * 0.95, size * 0.8, accent, weight="bold")
                tx = self.x + 2.2 * size
            else:
                _draw.text(tag.upper(), self.x, top + size * 0.15, size * 0.58, accent, weight="bold", tracking=1.4)
                tx = self.x
            y0 = top + size * (0.95 if kind == "step" else 1.45)
            for k, ln in enumerate(lines):
                _draw.tex(ln, tx, y0 + k * lead, size, col)
            if kind == "qed":
                q = size * 0.55
                yb = y0 + (len(lines) - 1) * lead
                _draw.rect(self.x + self.width - q, yb - q, q, q, fill=accent, stroke=None)

        h = (size * (0.95 if kind == "step" else 1.45)) + (len(lines) - 1) * lead + size * 0.45
        self.cursor = top + h + self.gap
        placed = self._place(card, False)
        self.cards.append(placed)
        return placed

    def _tombstone(self):
        q = self.size * 0.55
        x, y = self.x + self.width - q, self.cursor - self.gap - self.size * 0.45 - q
        placed = self._place(lambda: _draw.rect(x, y, q, q, fill=self.accent, stroke=None), False)
        return placed

    # ---------------------------------------------------------------- narration
    def _say(self, text: str, at: str | None):
        """Add the narration line and put the scene's clock on its word ``at`` (tied to it)."""
        from ..anim import markers
        s = _draw.session()
        if hasattr(s, "flush"):
            s.flush()
        line = s.ex("narration.add", text=text)
        self.lines.append(line["id"])
        total = markers.from_narration()["words"]
        words = [m for m in markers.listing(words=True) if m.get("word")]
        mine = words[self._words:total]
        self._words = total
        if not mine:
            return
        pick = 0
        if at:
            low = at.lower()
            hits = [k for k, m in enumerate(mine) if m["name"].lower() == low]
            if not hits:
                raise ValueError(f"the word {at!r} is not in the line {text!r}")
            pick = hits[0]
        word = mine[pick]["name"]
        g = self._words - len(mine) + pick
        n = sum(1 for m in words[:g + 1] if m["name"].lower() == word.lower())
        self.sc.at_word(word, n)
        self._end = max(self._end, float(mine[-1]["t"]) + 0.6)

    def finish(self, tail: float = 1.0) -> "Proof":
        """Run the scene's clock past the last narration line and the last beat, plus ``tail`` seconds."""
        self.sc.at(max(self.sc.t, self._end) + tail)
        return self


def _opacity(ap) -> float:
    """The opacity (0–100) an object was drawn with."""
    op = ap.get("opacity")
    return 100.0 if op is None else float(op)


def _seq(x):
    if x is None:
        return []
    if callable(x) or isinstance(x, _Placed):
        return [x]
    return list(x)


def _wrap(text: str, size: float, width: float) -> list[str]:
    """``text`` broken into lines no wider than ``width`` pt, never inside ``$…$``."""
    tokens = re.findall(r"(?:[^\s$]*\$[^$]*\$[^\s$]*)+|\S+", text)
    lines, cur = [], ""
    for tok in tokens:
        trial = (cur + " " + tok).strip()
        if cur and _draw.texbox(trial, size)["w"] > width:
            lines.append(cur)
            cur = tok
        else:
            cur = trial
    if cur:
        lines.append(cur)
    return lines or [""]

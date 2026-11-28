r"""Equation steps from Python: derivations whose glyphs the engine pairs, recorded natively or drawn per frame.

Two ways to show a derivation, both paired by the engine's matcher (``equation.match``), so a script, the app's
Timeline and the agent agree on which glyph becomes which:

- **Native steps** on a live equation: :meth:`splinx.anim.persist.Scene.morph` and
  :meth:`~splinx.anim.persist.Scene.steps` record ``equation.steps``. The document keeps one equation object with
  its steps on the Timeline; it plays in the app and exports without Python.
- **Per-frame** in a scripted scene (``sx.play``): :class:`EquationSteps` lays out a derivation line under line,
  aligned on the relation, and each step is a :class:`~splinx.anim.timeline.TransformMatchingTex` from the line
  above. ``TransformMatchingTex`` itself asks the engine which glyph becomes which (``cancel=`` strikes parts out).

:func:`match_equations` is the query underneath: the pairs, their motions and the carry, as the engine reports them.

    from splinx import draw as sx

    D = sx.EquationSteps([r"3x + 5 = 20", r"3x = 20 - 5", r"3x = 15", r"x = 5"], 60, 80, 28)
    D.play(duration=1.2, wait=0.6)
    sx.Anim("derivation", 480, 300).mp4()
"""
from __future__ import annotations

__all__ = ["EquationSteps", "match_equations"]

_MATCHER = None
_CACHE: dict = {}


def _matcher():
    """A headless engine of its own for matching queries (made once): queries work in any scene, also while a
    scene is captured or recorded for the web player, and never touch the document being drawn."""
    global _MATCHER
    if _MATCHER is None or getattr(_MATCHER, "closed", False):
        from ..client import Session
        s = Session()
        s.ex("file.new", width=100, height=100)
        _MATCHER = s
    return _MATCHER


def _bare(src: str) -> str:
    """A source that is one piece of inline maths (``$…$``) without its dollars: the engine typesets bare maths
    between them, so the glyphs are the same and terms read as in bare maths."""
    s = src.strip()
    if len(s) > 2 and s.startswith("$") and s.endswith("$") and s.count("$") == 2:
        return s[1:-1]
    return src


def _hints(key_map) -> list:
    if not key_map:
        return []
    if isinstance(key_map, dict):
        return [{"a": str(a), "b": str(b)} for a, b in key_map.items()]
    return [{"a": str(h["a"]), "b": str(h["b"])} for h in key_map]


def match_equations(a: str, b: str, hints=None, cancel=None, copies: bool = False, force: bool = False,
                    preamble: str | None = None) -> dict:
    r"""Return how equation ``a`` becomes equation ``b``, as the engine's equation steps pair them.

    ``hints`` is ``{"part of a": "part of b"}`` (or a list of ``{a, b}``), ``cancel`` a list of parts of ``a`` struck
    out (besides its ``\cancel{…}``), ``copies`` lets leftover glyphs pair with copies of the same symbol and
    ``force`` morphs even between different statements. The sources are typeset with the figure package's preamble
    (``preamble`` overrides it). The result is ``equation.match``'s: ``{pairs: [{a, b, aText, bText, motion,
    reason, arc, transposed, travel, order, group}], counts, carry, replace, advice, coded, collisions}``, the glyph
    indices in page order of each source (as :func:`splinx.tex.render` lists them)."""
    from .. import tex as _tex
    head = _tex.PREAMBLE if preamble is None else preamble
    p = {"a": _bare(a), "b": _bare(b), "preamble": head}
    if hints:
        p["hints"] = _hints(hints)
    if cancel:
        p["cancel"] = [str(c) for c in cancel]
    if copies:
        p["copies"] = True
    if force:
        p["force"] = True
    import json
    k = json.dumps(p, sort_keys=True)
    r = _CACHE.get(k)
    if r is None:
        r = _matcher().ex("equation.match", **p)
        if len(_CACHE) > 512:
            _CACHE.clear()
        _CACHE[k] = r
    return r


def _glyph_ids(src: str, head: str) -> list:
    from .. import tex as _tex
    import json
    k = json.dumps(["glyphs", src, head])
    r = _CACHE.get(k)
    if r is None:
        shown = _tex.strip_cancel(_tex.strip_morphid(src))
        g = _matcher().ex("equation.glyphs", latex=_bare(shown), preamble=head)
        r = _CACHE[k] = [x["id"] for x in g["glyphs"]]
    return r


def _label(d) -> tuple | None:
    """The one LaTeX label drawing ``d`` holds as glyphs: (its source, {glyph index: item index}, glyph ids in
    order), or None when its glyphs aren't exactly one whole label typeset by :func:`splinx.draw.tex`."""
    gl = [(i, it) for i, it in enumerate(d.items) if "glyph" in it.meta]
    if not gl:
        return None
    srcs = {it.meta.get("tex") for _, it in gl}
    groups = {it.meta.get("group") for _, it in gl}
    if len(srcs) != 1 or len(groups) != 1 or None in srcs:
        return None
    where = {it.meta.get("index"): i for i, it in gl}
    if sorted(where, key=lambda v: -1 if v is None else v) != list(range(len(gl))):
        return None
    ids = [d.items[where[k]].meta["glyph"] for k in range(len(gl))]
    return srcs.pop(), where, ids


def engine_pairs(A, B, hints=None, cancel=None, copies: bool = False, force: bool = False):
    """The engine's correspondence between the LaTeX labels of drawings ``A`` and ``B`` (captured), in item
    indices of each, or None where it can't be used: a drawing that isn't one whole label, glyphs the engine
    typesets differently, or no engine. → ``{pairs: [(i, j, motion, arc, group, travel)], replace, carry, advice, marked}``
    (``i``/``j`` None for fades; ``marked``: ``A``'s source strikes parts with ``\\cancel{…}``, shown struck at
    rest)."""
    la, lb = _label(A), _label(B)
    if la is None or lb is None:
        return None
    from .. import tex as _tex
    head = _tex.PREAMBLE
    try:
        if _glyph_ids(la[0], head) != la[2] or _glyph_ids(lb[0], head) != lb[2]:
            return None
        r = match_equations(la[0], lb[0], hints=hints, cancel=cancel, copies=copies, force=force, preamble=head)
    except Exception:  # noqa: BLE001 - no engine, or LaTeX it rejects: the figure package pairs the glyphs itself
        return None
    if not all(r.get("coded") or [False]):
        return None
    pairs = []
    for p in r["pairs"]:
        i = la[1].get(p["a"]) if p["a"] is not None else None
        j = lb[1].get(p["b"]) if p["b"] is not None else None
        if (p["a"] is not None and i is None) or (p["b"] is not None and j is None):
            return None
        pairs.append((i, j, p["motion"], float(p.get("arc") or 0.0), p.get("group"), bool(p.get("travel"))))
    return {"pairs": pairs, "replace": bool(r.get("replace")), "carry": r.get("carry"), "advice": r.get("advice"),
            "marked": "\\cancel{" in la[0]}


def _split_rel(line: str, rel: str) -> str | None:
    """The part of ``line`` before its first ``rel`` outside braces (None: no such relation)."""
    depth, i, n = 0, 0, len(line)
    while i < n:
        c = line[i]
        if c == "\\":
            j = i + 1
            while j < n and line[j].isalpha():
                j += 1
            word = line[i:max(j, i + 2)]
            if depth == 0 and word == rel:
                return line[:i]
            i = max(j, i + 2)
            continue
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
        elif depth == 0 and line.startswith(rel, i) and not rel.startswith("\\"):
            return line[:i]
        i += 1
    return None


class EquationSteps:
    r"""A derivation drawn per frame: ``lines`` (LaTeX, one step each) laid out one under another at ``(x, y)``,
    ``size`` pt, lined up on the relation ``align`` (``"="``; None: left-aligned).

    ``D[k]`` draws line ``k``; ``D.step(k)`` is the transition into line ``k``: with ``mode="below"`` (the default)
    a copy of the line above turns into it on the next line and the line above stays, with ``mode="rewrite"`` the
    equation rewrites itself where it stands. Glyphs are paired by the engine, as equation steps pair them;
    ``hints={k: {"part of line k-1": "part of line k"}}`` and ``cancel={k: ["part of line k-1"]}`` (struck out on
    the way into line ``k``) refine a step. ``D.play()`` writes line 0 and plays every step.

    ``gap`` is the distance between baselines in sizes; ``x`` is where the relation sits (with ``align``) or where
    the lines start. Lines are set in display style (fractions full size) unless ``display=False``."""

    def __init__(self, lines, x: float, y: float, size: float = 24.0, align: str | None = "=", color: str | None = None,
                 mode: str = "below", gap: float = 1.7, hints: dict | None = None, cancel: dict | None = None,
                 display: bool = True):
        if not lines:
            raise ValueError("EquationSteps needs at least one line")
        if mode not in ("below", "rewrite"):
            raise ValueError(f"mode is 'below' or 'rewrite', not {mode!r}")
        from .. import draw as sx
        self.lines = [str(s) for s in lines]
        self.x, self.y, self.size, self.align, self.mode, self.gap = float(x), float(y), float(size), align, mode, gap
        self.color = color or sx.INK
        self.hints, self.cancel = dict(hints or {}), dict(cancel or {})
        self.display = display

    def __len__(self):
        return len(self.lines)

    def _maths(self, s: str) -> str:
        return f"${chr(92)}displaystyle {s}$" if self.display else f"${s}$"

    def _src(self, k: int) -> str:
        s = self.lines[k]
        return s if "$" in s else self._maths(s)

    def offset(self, k: int) -> float:
        """How far left of :attr:`x` line ``k`` starts: the width of what comes before its relation, and TeX's
        thick space before a relation (0 for a line that starts with it, or without ``align``)."""
        if not self.align:
            return 0.0
        from .. import draw as sx
        s = self.lines[k].strip().strip("$")
        before = _split_rel(s, self.align)
        if before is None or not before.strip():
            return 0.0
        return sx.texbox(self._maths(before), self.size)["w"] + 5.0 / 18.0 * self.size

    def position(self, k: int) -> tuple:
        """Where line ``k`` starts: ``(x, baseline)``. Baselines are ``gap`` sizes apart, farther where tall lines
        (fractions) would come closer than 0.9 sizes."""
        y = self.y
        if self.mode == "below":
            from .. import draw as sx
            boxes = [sx.texbox(self._src(j), self.size) for j in range(k + 1)]
            for j in range(1, k + 1):
                y += max(self.gap * self.size, boxes[j - 1]["descent"] + boxes[j]["ascent"] + 0.9 * self.size)
        return self.x - self.offset(k), y

    def __getitem__(self, k: int):
        if not -len(self.lines) <= k < len(self.lines):
            raise IndexError(k)
        k %= len(self.lines)
        px, py = self.position(k)
        src, size, color = self._src(k), self.size, self.color

        def draw():
            from .. import draw as sx
            sx.tex(src, px, py, size, color)
        draw.__name__ = f"line{k}"
        return draw

    def step(self, k: int, ease=None):
        """The transition from line ``k - 1`` into line ``k`` (an animation for ``sx.play``)."""
        if not 1 <= k < len(self.lines):
            raise IndexError(f"steps go into lines 1 to {len(self.lines) - 1}")
        from .timeline import TransformMatchingTex
        return TransformMatchingTex(self[k - 1], self[k], key_map=self.hints.get(k), cancel=self.cancel.get(k),
                                    copy=self.mode == "below", ease=ease)

    def play(self, duration: float = 1.2, wait: float = 0.6, write: bool = True):
        """Write line 0 (``write``), then play every step for ``duration`` seconds with ``wait`` between them."""
        from . import timeline as tl
        if write:
            tl.play(tl.Write(self[0]), duration=duration)
            tl.wait(wait)
        for k in range(1, len(self.lines)):
            tl.play(self.step(k), duration=duration)
            tl.wait(wait)
        return self

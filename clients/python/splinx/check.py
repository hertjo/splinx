"""Layout checks without looking at the picture, testing what the drawing calls recorded as geometry.

Reading a rendered image to find a clipped label is slow, for people and for agents alike. This module catches the
usual faults (overlapping labels, text off the canvas, lines through labels) from the geometry the drawing calls of
:mod:`splinx.draw` record, and reports them as short messages with the script line that caused each.

While a document is open, :mod:`splinx.draw` records every label's box (from the LaTeX metrics), every stroked
line and every shape's bounds, each with the line of the script that drew it. :func:`report` turns that into short
messages, which cost far less to read than a rendered image:

* ``overlap``: two labels overlap;
* ``off-canvas``: a label (or image) runs past the edge of the canvas;
* ``crossed``: a stroked line or curve passes through a label;
* ``covered``: a label lies partly over a filled shape or an image (a label fully inside one is on purpose: a box's
  label; one fully over it is its backdrop);
* ``tiny``: a label is smaller than ``min_pt`` at the size the figure is shown (``scale``);
* ``empty``: nothing was drawn.

Use it through ``draw.check()``, ``single(..., check=True)`` or ``frames(..., check=True)``.

The engine runs the same checks on any open document, from its objects (``document.checkLayout``, View › Check
Layout in the app): :func:`engine_issues` returns its findings, :func:`format_issue` words one as a message here,
and ``report(engine=True)`` reports the engine's findings for the document being drawn instead of the recorded
geometry. The engine measures labels by their glyphs and lines by their curves, and it also sees what was not drawn
through :mod:`splinx.draw`; its labels are text objects, live equations and text drawn as glyph outlines
(:func:`splinx.draw.tex` outside the app's Script panel, :func:`splinx.plaintext.text`), which these calls tag with
their text so the engine measures them by their glyph contours.
"""
from __future__ import annotations

from dataclasses import dataclass, field

import numpy as np

__all__ = ["Item", "begin", "report", "items", "advise", "engine_issues", "format_issue"]


@dataclass
class Item:
    """One recorded piece of a drawing, a label, line, shape or image, with its box and the script line that drew it."""

    kind: str  # "text" | "line" | "shape" | "image"
    box: tuple  # x0, y0, x1, y1 (pt, y down)
    origin: str = "?"
    label: str = ""
    size: float = 0.0
    pieces: list = field(default_factory=list)  # polylines of a stroked line
    backed: bool = False  # a label on its own backing (``bg``): what was drawn before it is covered


_items: list[Item] = []
_canvas: tuple = (0.0, 0.0)
_advice: list[str] = []   # advice about how the frame was made (a morph that can't read well), reported with it


def begin(W: float, H: float):
    """Start recording a new document of ``W`` by ``H`` pt."""
    global _canvas
    _items.clear()
    _advice.clear()
    _canvas = (float(W), float(H))


def advise(message: str):
    """Report ``message`` with the frame being drawn, once per frame.

    This is advice on how the frame was made rather than on where things landed, such as a morph between two
    different equations."""
    if message not in _advice:
        _advice.append(message)


def items() -> list[Item]:
    """Return a copy of the items recorded so far."""
    return list(_items)


def add(item: Item):
    """Record one item."""
    _items.append(item)


def transform(start: int, M):
    """Move the items recorded since ``start``, an index into the record, by the affine matrix ``M``.

    ``M`` is 2 by 3. What was drawn through a camera is then checked where it shows (boxes of the moved corners,
    sizes scaled)."""
    A = np.asarray(M, float)
    L, t = A[:, :2], A[:, 2]
    k = float(np.sqrt(abs(np.linalg.det(L))))
    for it in _items[start:]:
        x0, y0, x1, y1 = it.box
        c = np.array([[x0, y0], [x1, y0], [x1, y1], [x0, y1]], float) @ L.T + t
        it.box = (*c.min(0), *c.max(0))
        it.size *= k
        it.pieces = [np.asarray(P, float) @ L.T + t for P in it.pieces]


def _seg_hits_box(P: np.ndarray, box) -> bool:
    """Does the polyline P (n×2) pass through the axis-aligned box?"""
    x0, y0, x1, y1 = box
    if len(P) < 2:
        return False
    if P[:, 0].max() < x0 or P[:, 0].min() > x1 or P[:, 1].max() < y0 or P[:, 1].min() > y1:
        return False
    A, B = P[:-1], P[1:]
    inside = lambda Q: (Q[:, 0] >= x0) & (Q[:, 0] <= x1) & (Q[:, 1] >= y0) & (Q[:, 1] <= y1)
    if inside(A).any() or inside(B).any():
        return True
    # a segment that crosses the box with both ends outside crosses one of its edges
    def crosses(c, d):
        def orient(p, q, r):
            return (q[0] - p[0]) * (r[:, 1] - p[1]) - (q[1] - p[1]) * (r[:, 0] - p[0])

        c, d = np.asarray(c, float), np.asarray(d, float)
        o1 = (B[:, 0] - A[:, 0]) * (c[1] - A[:, 1]) - (B[:, 1] - A[:, 1]) * (c[0] - A[:, 0])
        o2 = (B[:, 0] - A[:, 0]) * (d[1] - A[:, 1]) - (B[:, 1] - A[:, 1]) * (d[0] - A[:, 0])
        o3, o4 = orient(c, d, A), orient(c, d, B)
        return ((o1 * o2) < 0) & ((o3 * o4) < 0)

    corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    return any(crosses(corners[i], corners[(i + 1) % 4]).any() for i in range(4))


def _short(s: str, n=28) -> str:
    s = s.replace("\n", " ")
    return repr(s if len(s) <= n else s[: n - 1] + "…")


def engine_issues(session=None, ids=None, artboard: int | None = None, min_pt: float = 4.5, scale: float = 1.0,
                  tol: float = 0.3, max_issues: int | None = None) -> list[dict]:
    """Return the engine's layout issues for the active document of ``session`` (default: :mod:`splinx.draw`'s).

    Each issue is ``{"kind", "message", "ids", "bounds": [x0, y0, x1, y1], "lines"?}``, ``lines`` being the script
    line that drew each of ``ids`` (0: not known). ``ids``: only issues involving these objects; ``artboard``: only
    objects on that artboard (0-based); ``min_pt`` is in points as shown at ``scale``. What is queued is sent first.
    """
    if session is None:
        from .draw import session as _session
        session = _session()
    session.flush()
    params: dict = {"minPt": float(min_pt) / max(float(scale), 1e-9), "tol": float(tol)}
    if ids:
        params["ids"] = [int(getattr(i, "id", i)) for i in ids]
    if artboard is not None:
        params["artboard"] = int(artboard)
    if max_issues is not None:
        params["maxIssues"] = int(max_issues)
    return session.ex("document.checkLayout", **params)["issues"]


def format_issue(issue: dict) -> str:
    """One engine issue as a message like :func:`report`'s: ``"kind: message (line 12; line 15)"``."""
    msg = f"{issue['kind']}: {issue['message']}"
    lines = [n for n in issue.get("lines") or [] if n]
    if lines:
        msg += " (" + "; ".join(f"line {n}" for n in lines) + ")"
    return msg


def report(scale: float = 1.0, min_pt: float = 4.5, tol: float = 0.3, lines: bool = True, engine: bool = False) -> list[str]:
    """Return the layout messages for the document being drawn; an empty list means nothing to report.

    ``scale``: how big the figure is shown relative to its size in points (0.5 = at half size); ``min_pt``: the
    smallest label size, in points as shown; ``tol``: overlaps smaller than this (pt) are ignored; ``lines``: also
    report lines and curves that pass through labels. ``engine=True``: the engine's check of the document's objects
    (:func:`engine_issues`) instead of the recorded geometry.
    """
    out: list[str] = list(_advice)
    if engine:
        found = [format_issue(i) for i in engine_issues(min_pt=min_pt, scale=scale, tol=tol)]
        if not lines:
            found = [m for m in found if not m.startswith("crossed:")]
        return out + found
    W, H = _canvas
    if not _items:
        return out + ["empty: nothing was drawn"]
    texts = [it for it in _items if it.kind == "text"]
    for i, a in enumerate(texts):
        for b in texts[i + 1:]:
            ix = min(a.box[2], b.box[2]) - max(a.box[0], b.box[0])
            iy = min(a.box[3], b.box[3]) - max(a.box[1], b.box[1])
            if ix > tol and iy > tol:
                out.append(f"overlap: text {_short(a.label)} and {_short(b.label)} overlap by {min(ix, iy):.1f} pt ({a.origin}; {b.origin})")
    for it in _items:
        if it.kind not in ("text", "image"):
            continue
        x0, y0, x1, y1 = it.box
        over = {"left": -x0, "top": -y0, "right": x1 - W, "bottom": y1 - H}
        for edge, d in over.items():
            if d > tol:
                what = f"text {_short(it.label)}" if it.kind == "text" else "image"
                out.append(f"off-canvas: {what} runs past the {edge} edge by {d:.1f} pt ({it.origin})")
    order = {id(it): k for k, it in enumerate(_items)}

    def plate(t) -> int:
        """The index of the last shape drawn before label ``t`` that holds it whole (its backdrop, the box it is
        written in, a graph's vertex dot): what was drawn before that shape lies under it, so it neither crosses
        nor covers the label. -1 when there is none."""
        x0, y0, x1, y1 = t.box
        k = -1
        for sh in _items[:order[id(t)]]:
            if sh.kind == "shape" and sh.box[0] <= x0 + tol and sh.box[1] <= y0 + tol \
                    and sh.box[2] >= x1 - tol and sh.box[3] >= y1 - tol:
                k = order[id(sh)]
        return k

    plates = {id(t): plate(t) for t in texts}
    if lines:
        strokes = [it for it in _items if it.kind == "line"]
        for t in texts:
            x0, y0, x1, y1 = t.box
            inner = (x0 + tol, y0 + tol, x1 - tol, y1 - tol)
            if inner[0] >= inner[2] or inner[1] >= inner[3]:
                continue
            for ln in strokes:
                if t.backed and order[id(ln)] < order[id(t)]:
                    continue  # under the label's backing
                if order[id(ln)] < plates[id(t)]:
                    continue  # under a shape that holds the label whole (sx.backdrop)
                if any(_seg_hits_box(np.asarray(P, float), inner) for P in ln.pieces):
                    out.append(f"crossed: text {_short(t.label)} is crossed by a line ({t.origin}; line {ln.origin})")
                    break
    for t in texts:
        x0, y0, x1, y1 = t.box
        area = max(x1 - x0, 0.0) * max(y1 - y0, 0.0)
        if area <= 0:
            continue
        for sh in _items:
            if sh.kind not in ("shape", "image") or sh.origin == t.origin:
                continue  # a shape drawn by the label's own call (lone pairs round an atom symbol) is part of it
            if order[id(sh)] < plates[id(t)]:
                continue  # under the label's backdrop
            ix = min(x1, sh.box[2]) - max(x0, sh.box[0])
            iy = min(y1, sh.box[3]) - max(y0, sh.box[1])
            if ix <= tol or iy <= tol:
                continue
            frac = ix * iy / area
            if 0.08 < frac < 0.92:
                what = "an image" if sh.kind == "image" else "a shape"
                out.append(f"covered: text {_short(t.label)} lies partly over {what} ({t.origin}; {sh.origin})")
                break
    small = sorted({(t.size * scale, t.label, t.origin) for t in texts if t.size * scale < min_pt})
    if len(small) == 1:
        shown, label, origin = small[0]
        out.append(f"tiny: text {_short(label)} is {shown:.1f} pt as shown (min {min_pt:g}) ({origin})")
    elif small:
        shown, label, origin = small[0]
        out.append(f"tiny: {len(small)} labels are below {min_pt:g} pt as shown, smallest {shown:.1f} pt: {_short(label)} ({origin})")
    return out

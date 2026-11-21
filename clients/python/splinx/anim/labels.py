"""Labels that hold still in an animation: placed once for the whole timeline, not afresh in every frame.

A label beside a moving object has a few good places round its anchor: above it, to a side, below it. Choosing the
clearest place in each frame on its own makes the label hop whenever two places are nearly as clear (and differently
in two render workers that each draw every other frame). :func:`callout` instead lets :class:`~splinx.anim.Anim`
plan every label of the animation before the first frame is drawn:

1. **Measure.** Each frame is drawn once without an engine (a dry run), recording what it draws (the boxes of
   labels and shapes and the paths of lines, as the layout check does) and where each label wants to go.
2. **Score.** For every frame and every candidate place, a cost: how close the label's box comes to anything it
   doesn't belong to, whether its leader crosses a label, whether it leaves the frame. The cost of a frame is the
   worst over a short window round it, so a label never sits somewhere that is about to be covered while it fades.
3. **Choose the path.** The places over time form a trellis; the cheapest path through it, with a cost for every
   change of place, is found exactly by dynamic programming (the Viterbi algorithm), in time proportional to
   frames × places. A label changes place only when staying would cost more than moving.
4. **Draw.** Each frame then reads its label's place from the plan: the drawing is a function of the time alone,
   the same in every worker and in the app's preview. A change of place fades out and back in.

Labels are planned one after another (in the order they first appear, or by ``priority``); a planned label is an
obstacle for those after it. Outside an animation (a still figure), a label takes the cheapest place in that drawing,
counting what was drawn before it.
"""
from __future__ import annotations

import math
from dataclasses import dataclass, field

import numpy as np

from ..client import Pending

__all__ = ["callout", "keep_clear", "plan_labels", "label_plan", "LabelPlan"]

# ---------------------------------------------------------------- state
_MEASURE = [False]      # drawing a dry frame: labels are recorded, not drawn
_FRAME: list = []       # the label requests of the frame being measured
_AVOID: list = []       # regions a script keeps labels out of in this frame (keep_clear)
_PLAN: list = [None]    # the plan in force (a LabelPlan), set by Anim before it draws
_TIME = [None]          # the time (seconds) of the frame being drawn, set by Anim


@dataclass
class _Request:
    key: str
    text: str
    x: float
    y: float
    w: float
    h: float
    size: float
    cands: list
    prefer: str
    priority: float
    gap: float
    own: list = field(default_factory=list)   # boxes of what the label belongs to (never obstacles)


def _pill_size(text: str, size: float, font: str | None, weight: str) -> tuple[float, float]:
    from .. import plaintext
    kw = {"weight": weight}
    if font:
        kw["font"] = font
    tw = plaintext.textw(str(text), size, **kw)
    return tw + 1.5 * size, 2.0 * size


_ORDERS = {
    "above": (-90, -60, -120, -30, -150, 0, 180, 30, 150, 90),
    "right": (0, -30, 30, -60, 60, -90, 90, 180, -150, 150),
    "below": (90, 60, 120, 30, 150, 0, 180, -30, -150, -90),
    "left": (180, -150, 150, -120, 120, -90, 90, 0, -30, 30),
}


def _candidates(w: float, h: float, dist: float, prefer: str, rings: int = 5) -> list[tuple[float, float]]:
    """Places round an anchor, nearest and preferred first: rings of directions, each an offset of the label's
    centre that keeps the label `dist` (and further) from the anchor."""
    out = []
    for i in range(rings):
        r = dist * (1.0 + 0.7 * i)
        for ang in _ORDERS.get(prefer, _ORDERS["above"]):
            a = math.radians(ang)
            c, s = math.cos(a), math.sin(a)
            out.append(((r + w / 2 * abs(c)) * c, (r + h / 2 * abs(s)) * s))
    return out


def keep_clear(points):
    """Keep labels clear of a region in this frame: a polygon (n×2 points, in pt), for things the layout record
    doesn't see as they are drawn (a 3D solid's outline, a raster)."""
    P = np.asarray(points, float)
    if P.ndim == 2 and len(P) >= 2:
        _AVOID.append(P)


def callout(text, x, y, *, key=None, size=11.0, color=None, bg="#FFFFFF", line="#D8D4CC", leader_color="#A99F92",
          font=None, weight="semibold", dist=22.0, prefer="above", gap=6.0, priority=0.0, own=None, opacity=100.0,
            planned=True):
    """A label for the point (x, y), joined to it by a thin leader, placed where it keeps clear of everything else.

    In an animation the place is planned for the whole timeline at once (see the module docs): the label keeps its
    place while that place stays clear and changes place (fading out and in) only when staying would cost more.
    ``key`` names the label across frames (default: its text); ``dist`` is how far from the point its nearest places
    are; ``prefer``: "above", "right", "below" or "left" first; ``gap``: the clearance it wants (pt); ``priority``:
    labels with a higher one are placed first; ``own``: boxes ``(x0, y0, x1, y1)`` of what it belongs to (never
    in its way, such as the card it is written on). Returns the label's box, or None when it
    is hidden. ``planned=False`` chooses afresh in every frame instead (to compare; it hops)."""
    from .. import draw
    key = str(text) if key is None else str(key)
    w, h = _pill_size(text, size, font, weight)
    req = _Request(key, str(text), float(x), float(y), w, h, float(size), _candidates(w, h, dist, prefer), prefer,
                   float(priority), float(gap), [tuple(map(float, b)) for b in (own or [])])
    if _MEASURE[0] and planned:
        _FRAME.append(req)
        return None
    plan = _PLAN[0]
    if planned and plan is not None and _TIME[0] is not None and key in plan.tracks:
        slot, vis = plan.at(key, _TIME[0])
        if slot is None or vis <= 0.01:
            return None
    else:  # a still drawing: the cheapest place in this frame, given what was drawn before it
        from .. import check as _check
        obs = _obstacles(_check.items(), list(_AVOID), draw._check._canvas)
        costs = [_cost(req, i, obs, draw._check._canvas, []) for i in range(len(req.cands))]
        slot, vis = int(np.argmin(costs)), 1.0
    return _draw(req, slot, vis * opacity / 100.0, color, bg, line, leader_color, font, weight)


def _draw(req, slot, o, color, bg, line, leader_color, font, weight):
    from .. import draw, plaintext
    dx, dy = req.cands[slot]
    cx, cy = req.x + dx, req.y + dy
    x0, y0 = cx - req.w / 2, cy - req.h / 2
    ex, ey = min(max(req.x, x0), x0 + req.w), min(max(req.y, y0), y0 + req.h)
    if math.hypot(ex - req.x, ey - req.y) > 2.0:
        draw.line(req.x, req.y, ex, ey, stroke=leader_color, width=0.9, opacity=100 * o)
    draw.circle(req.x, req.y, 1.8, fill=leader_color, stroke=None, opacity=100 * o)
    draw.rect(x0, y0, req.w, req.h, radius=req.h / 2, fill=bg, stroke=line, width=0.8, opacity=100 * o)
    kw = {"weight": weight}
    if font:
        kw["font"] = font
    plaintext.text(req.text, x0 + 0.75 * req.size, cy, req.size, color or draw.INK, valign="middle",
                   opacity=100 * o, **kw)
    return (x0, y0, x0 + req.w, y0 + req.h)


# ---------------------------------------------------------------- geometry of a frame
@dataclass
class _Obstacles:
    boxes: np.ndarray        # (n, 4) boxes of shapes, images and labels
    texts: np.ndarray        # (m, 4) boxes of text (leaders must not cross them)
    lines: list              # polylines (k×2)
    polys: list              # polygons from keep_clear()
    line_boxes: np.ndarray = None   # (k, 4) the polylines' boxes, to skip far ones fast

    def __post_init__(self):
        lb = [(P[:, 0].min(), P[:, 1].min(), P[:, 0].max(), P[:, 1].max()) for P in self.lines]
        self.line_boxes = np.asarray(lb, float).reshape(-1, 4)


def _obstacles(items, polys, canvas) -> _Obstacles:
    W, H = canvas
    area = max(W * H, 1.0)
    boxes, texts, lines = [], [], []
    for it in items:
        x0, y0, x1, y1 = it.box
        if it.kind == "line":
            lines += [np.asarray(P, float) for P in it.pieces if len(P) >= 2]
        elif it.kind == "text":
            texts.append(it.box)
            boxes.append(it.box)
        elif (x1 - x0) * (y1 - y0) < 0.5 * area:   # a backdrop (a page-filling shape) is in nobody's way
            boxes.append(it.box)
    as_arr = lambda b: np.asarray(b, float).reshape(-1, 4)  # noqa: E731
    return _Obstacles(as_arr(boxes), as_arr(texts), lines, polys)


def _box_gap(B, boxes):
    """Distances from box B to many boxes (0 when they overlap)."""
    if not len(boxes):
        return np.zeros(0)
    dx = np.maximum(0, np.maximum(boxes[:, 0] - B[2], B[0] - boxes[:, 2]))
    dy = np.maximum(0, np.maximum(boxes[:, 1] - B[3], B[1] - boxes[:, 3]))
    return np.hypot(dx, dy)


def _seg_box_gap(P, B):
    """Distance from a polyline to a box (0 when it passes through)."""
    from ..check import _seg_hits_box
    if _seg_hits_box(P, B):
        return 0.0
    x0, y0, x1, y1 = B
    cx = np.clip(P[:, 0], x0, x1)
    cy = np.clip(P[:, 1], y0, y1)
    d = np.hypot(P[:, 0] - cx, P[:, 1] - cy).min()
    # the segments' nearest approach to the box's corners
    A, Bp = P[:-1], P[1:]
    D = Bp - A
    L2 = (D ** 2).sum(1) + 1e-12
    for c in ((x0, y0), (x1, y0), (x1, y1), (x0, y1)):
        t = np.clip(((c[0] - A[:, 0]) * D[:, 0] + (c[1] - A[:, 1]) * D[:, 1]) / L2, 0, 1)
        q = A + D * t[:, None]
        d = min(d, float(np.hypot(q[:, 0] - c[0], q[:, 1] - c[1]).min()))
    return float(d)


def _owned(req, box) -> bool:
    """Whether a box is one the label may cover: only those given as its ``own`` (its own object is an obstacle too:
    a label sits beside what it names, and only its leader reaches in)."""
    x0, y0, x1, y1 = box
    return any(abs(x0 - a) < 0.5 and abs(y0 - b) < 0.5 and abs(x1 - c) < 0.5 and abs(y1 - d) < 0.5 for a, b, c, d in req.own)


HARD = 1000.0   # a label over something, a leader through a label, a label off the frame


def _cost(req, i, obs: _Obstacles, canvas, placed) -> float:
    """What it costs for `req` to sit at place i in this frame: 0 when it keeps `gap` from everything, rising as it
    comes closer, HARD when it overlaps; plus a little for less preferred places."""
    W, H = canvas
    dx, dy = req.cands[i]
    cx, cy = req.x + dx, req.y + dy
    B = np.array([cx - req.w / 2, cy - req.h / 2, cx + req.w / 2, cy + req.h / 2])
    ex, ey = min(max(req.x, B[0]), B[2]), min(max(req.y, B[1]), B[3])
    lead = np.array([[req.x, req.y], [ex, ey]])
    cost = 0.02 * i                                   # the preferred, nearest places first
    edge = min(B[0], B[1], W - B[2], H - B[3])
    if edge < 0:
        return HARD + i
    if edge < req.gap:
        cost += (req.gap - edge) / req.gap
    g_ = req.gap
    near = lambda bx: (bx[:, 0] < B[2] + g_) & (bx[:, 2] > B[0] - g_) & (bx[:, 1] < B[3] + g_) & (bx[:, 3] > B[1] - g_)  # noqa: E731
    keep = [k for k in np.nonzero(near(obs.boxes))[0] if not _owned(req, obs.boxes[k])] if len(obs.boxes) else []
    gaps = []
    for k in keep:
        bx = obs.boxes[k]
        if bx[0] <= B[0] and bx[1] <= B[1] and bx[2] >= B[2] and bx[3] >= B[3]:
            # a shape holding the label whole is what it is written on (a card, a panel): only its edges count
            gaps.append(max(1e-3, min(B[0] - bx[0], B[1] - bx[1], bx[2] - B[2], bx[3] - B[3])))
        else:
            gaps.append(float(_box_gap(B, bx[None])[0]))
    if len(obs.line_boxes):
        gaps += [_seg_box_gap(obs.lines[k], B) for k in np.nonzero(near(obs.line_boxes))[0]]
    for P in obs.polys:     # a region kept clear: its outline, or its inside when the label would sit in it
        cx_, cy_ = (B[0] + B[2]) / 2, (B[1] + B[3]) / 2
        gaps.append(0.0 if _inside(cx_, cy_, P) else _seg_box_gap(np.r_[P, P[:1]], B))
    gaps += [_box_gap(B, np.asarray([pb]))[0] for pb in placed]
    for g in gaps:
        if g <= 0:
            cost += HARD
        elif g < req.gap:
            cost += (req.gap - g) / req.gap
    # a leader through shapes reads badly (a little cost each, its own object included)
    if len(obs.boxes):
        mid = (lead[0] + lead[1]) / 2
        for bx in obs.boxes[near(obs.boxes)]:
            if not (bx[0] <= B[0] and bx[1] <= B[1] and bx[2] >= B[2] and bx[3] >= B[3]) and _seg_box_gap(np.array([lead[0] + (mid - lead[0]) * 0.15, lead[1]]), bx) <= 0:
                cost += 0.6
    # its leader must not run through a label (its own excepted)
    for tb in list(obs.texts) + list(placed):
        if not _owned(req, tb) and _seg_box_gap(lead, tb) <= 0.5:
            cost += HARD
    return cost


def _inside(x, y, P) -> bool:
    c = False
    n = len(P)
    for k in range(n):
        x1, y1 = P[k - 1]
        x2, y2 = P[k]
        if (y1 > y) != (y2 > y) and x < (x2 - x1) * (y - y1) / (y2 - y1 + 1e-12) + x1:
            c = not c
    return c


# ---------------------------------------------------------------- the plan
@dataclass
class LabelPlan:
    """Where every label sits in every frame: ``tracks[key]`` is a list over the frames of (place or None,
    opacity), at ``fps`` frames a second from time 0."""
    fps: float
    duration: float
    tracks: dict
    costs: dict = field(default_factory=dict)       # the total cost of each label's path
    unary: dict = field(default_factory=dict)       # each label's cost of every place in every frame (frames × places)
    changes: dict = field(default_factory=dict)     # how many times each label changes place

    def at(self, key, seconds):
        tr = self.tracks[key]
        k = int(round(seconds * self.fps))
        return tr[min(max(k, 0), len(tr) - 1)]


def _viterbi(U: np.ndarray, switch: float, hide: float, show_cost: float, dwell: int = 1, early: float = 0.0):
    """The cheapest path through the trellis of places over frames, and its cost.

    U[t, s]: the cost of place s in frame t. The extra last state, index S, is "hidden", at cost `hide` a frame.
    Moving between two places costs `switch`; hiding or showing `show_cost`. Leaving a place held for fewer than
    `dwell` frames costs `early` more, so a label never moves away and straight back. Each state carries how long
    it has been held (up to `dwell`), so the search stays exact: O(frames × places × dwell)."""
    T, S = U.shape
    A = max(1, int(dwell))                        # ages 0 … A-1, and A-1 also means "held long enough"
    P = np.full(A, float(early))                  # the price of leaving at each age
    P[A - 1] = 0.0
    D = np.full((S + 1, A), np.inf)
    D[:, A - 1] = 0.0                             # before the first frame, any place, held long enough
    back = np.zeros((T, S + 1, A, 2), dtype=np.int32)
    idx = np.arange(S + 1)
    for t in range(T):
        u = np.r_[U[t], hide]
        # leave: the cheapest way out of each state (its best age, paying for leaving early)
        out = D + P[None, :]
        a_out = np.argmin(out, axis=1)
        m_out = out[idx, a_out]
        s_pl = int(np.argmin(m_out[:S])) if S else 0
        m_pl, m_hid = m_out[s_pl], m_out[S]
        new = np.full((S + 1, A), np.inf)
        nb = np.zeros((S + 1, A, 2), dtype=np.int32)
        # stay: one frame older
        for a in range(A):
            na = min(a + 1, A - 1)
            better = D[:, a] < new[:, na]
            new[better, na] = D[better, a]
            nb[better, na, 0] = idx[better]
            nb[better, na, 1] = a
        # arrive at a place (age 0): from the cheapest other place, or from hidden
        via_pl, via_hid = m_pl + switch, m_hid + show_cost
        for r in range(S):
            if r == s_pl:      # coming from itself is staying; the second cheapest place instead
                alt = m_out[:S].copy()
                alt[r] = np.inf
                s2 = int(np.argmin(alt))
                c_pl, src = alt[s2] + switch, s2
            else:
                c_pl, src = via_pl, s_pl
            c, src = (c_pl, src) if c_pl <= via_hid else (via_hid, S)
            if c < new[r, 0]:
                new[r, 0] = c
                nb[r, 0] = (src, a_out[src])
        # hide (age 0) from the cheapest place
        if m_pl + show_cost < new[S, 0]:
            new[S, 0] = m_pl + show_cost
            nb[S, 0] = (s_pl, a_out[s_pl])
        D = new + u[:, None]
        back[t] = nb
    s, a = np.unravel_index(int(np.argmin(D)), D.shape)
    total = float(D[s, a])
    path = [int(s)]
    for t in range(T - 1, 0, -1):
        s, a = back[t, s, a]
        path.append(int(s))
    return path[::-1], total


def plan_labels(anim, fps: float | None = None, fade: float = 0.25, switch: float = 8.0, hide: float = 2.0,
                window: float = 0.15) -> LabelPlan | None:
    """Plan every :func:`callout` of ``anim`` over its whole timeline (see the module docs) and return the plan, or
    None when it draws no labels. ``fade``: seconds a label takes to fade out of a place and into the next;
    ``switch``: what one change of place costs (in units of one frame of a label a full ``gap`` too close);
    ``hide``: what a frame of a hidden label costs; ``window``: seconds round each frame whose worst cost counts."""
    fps = float(fps or min(anim.fps, 15))       # a label holds still between planned moments anyway
    return _plan(anim, fps, fade, switch, hide, window)


def _plan(anim, fps, fade, switch, hide, window):
    from .. import check as _check
    from .. import draw
    n = max(2, int(round(anim.duration * fps)) + 1)
    frames: list[list] = []
    obstacles: list = []
    saved, measuring = draw._S, _MEASURE[0]
    draw._S = _DrySession()
    _MEASURE[0] = True

    def measure(k):
        _FRAME.clear()
        _AVOID.clear()
        _check.begin(anim.W, anim.H)
        _TIME[0] = k / fps
        anim.scene(min(1.0, k / fps / anim.duration) if anim.duration > 0 else 0.0)
        return list(_FRAME), _obstacles(_check.items(), list(_AVOID), (anim.W, anim.H))
    try:
        # a quick look first, a frame a second: an animation without callouts costs only those
        probe = sorted(set(range(0, n, max(1, int(fps)))) | {n - 1})
        if not any(measure(k)[0] for k in probe):
            return None
        for k in range(n):
            reqs, obs = measure(k)
            frames.append(reqs)
            obstacles.append(obs)
    except Exception as e:  # a drawing the dry run can't follow: callouts are then placed frame by frame
        import warnings
        warnings.warn(f"callouts not planned ({type(e).__name__}: {e}); they are placed in each frame instead",
                      stacklevel=2)
        return None
    finally:
        draw._S = saved
        _MEASURE[0] = measuring
        _FRAME.clear()
        _AVOID.clear()
        _TIME[0] = None
    keys: dict = {}
    for k, reqs in enumerate(frames):
        for r in reqs:
            keys.setdefault(r.key, (r.priority, k))
    if not keys:
        return None
    order = sorted(keys, key=lambda kk: (-keys[kk][0], keys[kk][1]))
    placed_boxes = [[] for _ in range(n)]
    tracks, costs, changes, unary = {}, {}, {}, {}
    half = max(1, int(round(window * fps)))
    for key in order:
        reqs = [next((r for r in frames[k] if r.key == key), None) for k in range(n)]
        S = max(len(r.cands) for r in reqs if r is not None)
        U = np.full((n, S), np.inf)
        for k, r in enumerate(reqs):
            if r is not None:
                for i in range(len(r.cands)):
                    U[k, i] = _cost(r, i, obstacles[k], (anim.W, anim.H), placed_boxes[k])
        # a place must stay clear a little before and after the frame (labels fade in and out of it)
        Uw = U.copy()
        for k in range(n):
            if reqs[k] is None:
                continue
            lo, hi = max(0, k - half), min(n, k + half + 1)
            win = U[lo:hi]
            Uw[k] = np.where(np.isfinite(win).all(0), win.max(0), U[k])
        shown = np.array([r is not None for r in reqs])
        Uw[~shown] = 0.0                          # not shown: any place is free (the path just carries on)
        path, total = _viterbi(Uw, switch, hide, switch / 2, dwell=max(1, int(round(0.6 * fps))), early=3 * switch)
        track = []
        for k in range(n):
            s = path[k]
            if not shown[k] or s >= S:
                track.append((None, 0.0))
                continue
            track.append((s, 1.0))
            r = reqs[k]
            dx, dy = r.cands[s]
            placed_boxes[k].append((r.x + dx - r.w / 2, r.y + dy - r.h / 2, r.x + dx + r.w / 2, r.y + dy + r.h / 2))
        tracks[key] = _fades(track, max(1, int(round(fade * fps / 2))))
        L_ = U.copy()
        L_[~shown] = np.inf
        unary[key] = L_
        costs[key] = total
        changes[key] = sum(1 for a, b in zip(track, track[1:]) if a[0] is not None and b[0] is not None and a[0] != b[0])
    return LabelPlan(fps, anim.duration, tracks, costs=costs, changes=changes, unary=unary)


def _fades(track, f: int) -> list:
    """Opacity round each change: the old place fades out over f frames before it, the new one in over f after."""
    out = [list(x) for x in track]
    n = len(track)
    for k in range(1, n):
        a, b = track[k - 1][0], track[k][0]
        if a == b:
            continue
        if a is not None:      # fading out of the old place
            for j in range(1, f + 1):
                if k - j >= 0 and track[k - j][0] == a:
                    out[k - j][1] = min(out[k - j][1], j / (f + 1))
        if b is not None:      # into the new one
            for j in range(f):
                if k + j < n and track[k + j][0] == b:
                    out[k + j][1] = min(out[k + j][1], (j + 1) / (f + 1))
    return [tuple(x) for x in out]


def label_plan():
    """The label plan in force (a :class:`LabelPlan`), or None."""
    return _PLAN[0]


# ---------------------------------------------------------------- a session that draws nothing (the dry run)
class _DryPending(Pending):
    """A drawing call the dry run answered at once. A :class:`Pending` like any other, so code that tells a drawn
    object from points or a path (``isinstance(shape, Pending)``, as solids do) takes the same branch as in a real
    frame. Its ``id`` is a negative number no real object has, unique in the run, so calls that join objects
    (connectors, solids made of a drawn shape) are followed too."""
    __slots__ = ()
    _next = [0]

    def __init__(self, params):
        self.session, self.method, self.params, self.origin = None, "engine.execute", params, ""
        _DryPending._next[0] -= 1
        self._result, self.done = {"id": _DryPending._next[0]}, True


class _DrySession:
    """Answers every drawing call without an engine, so a frame can be measured fast."""

    sources = False
    closed = False
    kind = "dry"

    def queue(self, command, **params):
        return _DryPending({"command": command, "params": params})

    def flush(self):
        pass

    def ex(self, command, **params):
        return {}

    def call(self, method, params=None):
        return {"ok": True, "result": {}}

    def close(self):
        pass

r"""Commutative diagrams, diagram chases and integration along the fibre, drawn for lectures on cohomology.

De Rham cohomology is argued with diagrams of groups and maps and with chases through them. This module draws
commutative diagrams and exact sequences whose nodes and arrows light up on cue, a token that rides a diagram
chase while naming the element it stands for, and the integration along the fibre of $M \times \mathbb{R}$ behind
the Poincaré lemma for compactly supported cohomology. It shares the sign colours and the bump forms of the rest of
:mod:`splinx.math.manifold`.

    D = mf.Diagram({"a": (x, y, r"$A^k$"), "b": (x2, y, r"$B^k$")}, [("a", "b", r"$i$")], size=12)
    sx.add(D); sx.play(D.light("b"))                      # a node (or an arrow "a>b") glows
    tok = mf.DiagramToken(D, ["c", "b", "db", "a"], labels=[r"$c$", r"$b$", r"$db$", r"$a$"])
    sx.add(tok); sx.play(tok.go(3))                        # the dot travels along the chase, label by label
    fib = mf.FibreIntegral(P, w(x, t), e(t)); sx.add(fib); sx.play(fib.to(1)); sx.play(fib.to(2))"""
from __future__ import annotations

import numpy as np

from ... import draw as _draw
from ...anim.timeline import Animation, Value
from ..theme import T

__all__ = ["Diagram", "DiagramToken", "FibreIntegral"]


class Diagram:
    """A drawing function for a commutative diagram whose nodes and arrows can be lit one by one.

    Nodes are given as ``{key: (x, y, label)}`` (pt, LaTeX labels) and arrows as ``[(from, to, label)]``, where the
    label may be None or empty. Every node and arrow has a glow Value in ``D.glow``, keyed by the node key or by
    ``"a>b"`` for an arrow; ``light(key)`` and ``dim(key)`` animate it, and lit items are drawn bold in ``pos``.
    ``gap`` is the space arrows leave around nodes (pt); ``colors`` gives, per key, the colour when lit; ``curve``
    gives, per arrow key, a bend."""

    def __init__(self, nodes: dict, arrows=(), size: float = 12.0, gap: float = 13.0, colors=None,
                 arrow_size: float = 9.0, curve: dict | None = None):
        self.nodes = {k: (float(v[0]), float(v[1]), v[2]) for k, v in nodes.items()}
        self.arrows = [tuple(a) + (None,) * (3 - len(a)) for a in arrows]
        self.size, self.gap, self.arrow_size = size, gap, arrow_size
        self.colors = colors or {}
        self.curve = curve or {}
        self.glow = {k: Value(0.0) for k in self.nodes}
        for a, b, _ in self.arrows:
            self.glow[f"{a}>{b}"] = Value(0.0)
        self.__name__ = "Diagram"

    def light(self, *keys, to: float = 1.0, ease=None):
        anims = [self.glow[k].to(to, ease) for k in keys]
        return anims[0] if len(anims) == 1 else _together(anims)

    def dim(self, *keys, ease=None):
        return self.light(*keys, to=0.0, ease=ease)

    def point(self, key):
        x, y, _ = self.nodes[key]
        return np.array([x, y])

    def ends(self, a, b):
        p, q = self.point(a), self.point(b)
        d = q - p
        L = np.linalg.norm(d)
        u = d / (L + 1e-12)
        return p + u * self.gap, q - u * self.gap

    def __call__(self):
        t = T()
        for a, b, lab in self.arrows:
            g = float(self.glow[f"{a}>{b}"]())
            col = self.colors.get(f"{a}>{b}", t.pos) if g > 0.5 else t.soft
            p, q = self.ends(a, b)
            bend = self.curve.get(f"{a}>{b}", 0.0)
            _draw.arrow(tuple(p), tuple(q), col, 0.8 + 0.8 * g, 5 + 2 * g, bend=bend)
            if lab:
                m = 0.5 * (p + q)
                d = q - p
                n = np.array([-d[1], d[0]]) / (np.linalg.norm(d) + 1e-12)
                off = n * 9 if abs(d[0]) >= abs(d[1]) else np.array([8.0, 0.0])
                _draw.tex(lab, m[0] + off[0], m[1] + off[1] + 3, self.arrow_size, col, "center")
        for k, (x, y, lab) in self.nodes.items():
            g = float(self.glow[k]())
            col = self.colors.get(k, t.pos) if g > 0.5 else t.ink
            if g > 0:
                _draw.circle(x, y, self.gap * 0.95, fill=self.colors.get(k, t.pos), stroke=None, opacity=12 * g)
            _draw.tex(lab, x, y, self.size, col, "center", valign="middle")


def _together(anims):
    from ...anim.timeline import Together
    return Together(*anims)


class DiagramToken:
    """A dot that rides a diagram chase from node to node, labelled with the element it stands for.

    It sits on ``path[0]``, and ``go(k)`` moves it smoothly along straight lines to ``path[k]``. ``labels[i]`` is shown
    next to it while it is at, or past, node $i$: the element of that group it stands for. The visited segments stay
    drawn in ``pos`` as a trail."""

    def __init__(self, diagram: Diagram, path, labels=None, r: float = 4.0, label_size: float = 10.0,
                 offset=(10.0, -10.0)):
        self.D, self.path = diagram, list(path)
        self.labels = labels or [None] * len(self.path)
        self.s = Value(0.0)
        self.r, self.label_size, self.offset = r, label_size, offset
        self.__name__ = "DiagramToken"

    def go(self, k: float, ease=None) -> Animation:
        return self.s.to(float(k), ease)

    def where(self):
        s = float(np.clip(self.s(), 0, len(self.path) - 1))
        i = int(min(np.floor(s), len(self.path) - 2)) if len(self.path) > 1 else 0
        u = s - i
        p, q = self.D.point(self.path[i]), self.D.point(self.path[min(i + 1, len(self.path) - 1)])
        return p + u * (q - p), int(round(s))

    def __call__(self):
        t = T()
        s = float(np.clip(self.s(), 0, len(self.path) - 1))
        for i in range(int(np.floor(s))):
            p, q = self.D.point(self.path[i]), self.D.point(self.path[i + 1])
            _draw.line(p[0], p[1], q[0], q[1], stroke=t.pos, width=2.2, opacity=35)
        pos, k = self.where()
        _draw.circle(pos[0], pos[1], self.r * 2.2, fill=t.pos, stroke=None, opacity=20)
        _draw.dot(pos[0], pos[1], self.r, t.pos)
        lab = self.labels[k] if k < len(self.labels) else None
        if lab:
            _draw.tex(lab, pos[0] + self.offset[0], pos[1] + self.offset[1], self.label_size, t.pos)


class FibreIntegral:
    r"""A drawing function for integration along the fibre of a product with the real line.

    The setting is the projection $\pi \colon M \times \mathbb{R} \to M$ and a compactly supported top form
    $w(x, t)\, dx \wedge dt$ on a strip, drawn in the plot ``P`` with $x$ horizontal over $M$ and $t$ vertical over
    $\mathbb{R}$. ``stage`` (a Value; :meth:`to`) runs the picture.

    From 0 to 1 the blob is squeezed onto the base line, keeping each fibre's total, and becomes the profile

    $$\pi_* w(x) = \int_{\mathbb{R}} w(x, t)\, dt,$$

    drawn as a curve under the strip. From 1 to 2 that profile is spread back up along the fixed bump $e(t)$ with
    $\int e = 1$, giving $e_* \pi_* w$. The difference $w - e_* \pi_* w$ has zero integral on every fibre, so it is
    $d$ of a compactly supported form."""

    def __init__(self, P, w, e=None, n: int = 120, profile_height: float = 30.0):
        from .bump import standard_bump
        self.P, self.w = P, w
        self.xs = np.linspace(P.xa, P.xb, n)
        self.ts = np.linspace(P.ya, P.yb, n)
        X, Tt = np.meshgrid(self.xs, self.ts, indexing="ij")
        self.W = np.asarray(w(X, Tt), float) * np.ones_like(X)
        dt = self.ts[1] - self.ts[0]
        self.prof = self.W.sum(1) * dt
        ev = (standard_bump(self.ts / 0.6) if e is None else np.asarray(e(self.ts), float))
        self.e = ev / (ev.sum() * dt)
        self.spread = self.prof[:, None] * self.e[None, :]
        self.stage = Value(0.0)
        self.profile_height = profile_height
        self.vmax = float(max(np.abs(self.W).max(), np.abs(self.spread).max(), 1e-12))
        self.__name__ = "FibreIntegral"

    def to(self, s: float, ease=None) -> Animation:
        """Animate the stage to ``s``; 1 squeezes the form onto its profile, 2 spreads the profile along the bump."""
        return self.stage.to(float(s), ease)

    def _image(self, A):
        from ...anim.morphs import _rgb
        t = T()
        pos, neg, bg = (np.array(_rgb(c)) * 255 for c in (t.pos, t.neg, t.bg))
        v = np.clip(A / self.vmax, -1, 1).T[::-1]
        a = np.abs(v)[..., None] * 0.85
        col = np.where(v[..., None] >= 0, pos, neg)
        img = np.zeros(v.shape + (4,), np.uint8)
        img[..., :3] = np.clip(bg * (1 - a) + col * a, 0, 255)
        img[..., 3] = 255
        return img

    def __call__(self):
        t = T()
        P = self.P
        s = float(self.stage())
        if s <= 1:
            # squeeze: the blob contracts towards t = 0 while keeping each fibre's total
            k = max(1e-3, 1 - s)
            X, Tt = np.meshgrid(self.xs, self.ts, indexing="ij")
            A = np.asarray(self.w(X, Tt / k), float) / k if s < 0.999 else np.zeros_like(self.W)
        else:
            A = (s - 1) * self.spread
        x0, y0 = float(P.X(P.xa)), float(P.Y(P.yb))
        _draw.image(self._image(A), x0, y0, float(P.X(P.xb)) - x0, float(P.Y(P.ya)) - y0, name="fibre", smooth=True)
        _draw.rect(x0, y0, float(P.X(P.xb)) - x0, float(P.Y(P.ya)) - y0, fill=None, stroke=t.soft, width=0.6)
        _draw.line(x0, float(P.Y(0)), float(P.X(P.xb)), float(P.Y(0)), stroke=t.soft, width=0.6, dash=[3, 2])
        if s > 0:
            a = min(1.0, s)
            pm = max(np.abs(self.prof).max(), 1e-12)
            base = float(P.Y(P.ya)) + 8 + self.profile_height
            ys = base - self.prof / pm * self.profile_height * a
            _draw.line(x0, base, float(P.X(P.xb)), base, stroke=t.soft, width=0.6)
            _draw.polyline(np.c_[P.X(self.xs), ys], stroke=t.ink, width=1.4)

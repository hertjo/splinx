import numpy as np
from splinx import draw as sx

# How art lands on a face, with the engine's own maps. (a) A planar face (an extrusion's pentagonal cap) in its UV
# plane, with the art placed on it and the triangle of three of its corners that fixes the map (orange). (b) The same
# face turned by the camera: the affine map P(u, v) = O + P_u (u - u0) + P_v (v - v0), solved from that triangle,
# carries the art onto it, foreshortened with the face; P_u and P_v are drawn at O. (c) A revolve's side unrolled
# (left: u the distance round at the widest radius, v down the profile; one column per step) and wrapped (right): each
# quad maps its rectangle bilinearly, and quads turned away from the eye are left out, so the label wraps round.
INK, DIM, BLUE, ORANGE, PAPER, GREY = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#EEF1FB", "#B9BDCB"


def rot(x, y, z):
    x, y, z = np.radians([x, y, z])
    rx = np.array([[1, 0, 0], [0, np.cos(x), -np.sin(x)], [0, np.sin(x), np.cos(x)]])
    ry = np.array([[np.cos(y), 0, np.sin(y)], [0, 1, 0], [-np.sin(y), 0, np.cos(y)]])
    rz = np.array([[np.cos(z), -np.sin(z), 0], [np.sin(z), np.cos(z), 0], [0, 0, 1]])
    return rz @ ry @ rx


def glyph(cx, cy, s):
    """A small mark: a rising arrow on a disc, in UV points about (cx, cy)."""
    a = np.linspace(0, 2 * np.pi, 49)[:-1]
    disc = np.c_[cx + s * np.cos(a), cy + s * np.sin(a)]
    arrow = np.array([[-0.55, 0.45], [0.05, -0.15], [0.05, 0.12], [0.5, -0.4], [0.2, -0.42], [0.55, -0.55], [0.42, -0.2],
                      [0.4, -0.5], [0.0, -0.05], [0.0, -0.32], [-0.62, 0.3]]) * s + [cx, cy]
    return disc, arrow


with sx.doc("bg-map-faces", 700, 244):
    # (a) the cap in UV: a regular pentagon (its UVs are its own plane)
    ang = np.radians(-90 + 72 * np.arange(5))
    uv = np.c_[np.cos(ang), np.sin(ang)] * 62
    ox, oy = 92, 128
    sx.poly(uv + [ox, oy], closed=True, fill=PAPER, stroke=BLUE, width=1.2)
    disc, arrow = glyph(0, 6, 30)
    sx.poly(disc + [ox, oy], closed=True, fill="#F2C6A8", stroke=None)
    sx.poly(arrow + [ox, oy], closed=True, fill=INK, stroke=None)
    tri = [0, 2, 3]
    sx.poly(uv[tri] + [ox, oy], closed=True, stroke=ORANGE, width=1.2, dash=[3, 2])
    for k, name in zip(tri, ("t_0", "t_1", "t_2")):
        q = uv[k] * 1.22 + [ox, oy]
        sx.circle(*(uv[k] + [ox, oy]), 2.4, fill=ORANGE, stroke=None)  # lint-ok: the triangle's corners on the face
        sx.tex(f"${name}$", q[0], q[1] + 5, 13, ORANGE, anchor="center")
    sx.text("(a) in the UV plane", ox, 230, 13, DIM, anchor="center")
    # (b) the cap in space, turned, and the art carried by the affine map
    R = rot(-28, 46, 6)
    P3 = np.c_[uv, np.zeros(5)] @ R.T
    bx, by = 290, 128

    def page(q):
        return q[..., :2] + [bx, by]

    t0, t1, t2 = uv[tri]
    d1, d2 = t1 - t0, t2 - t0
    det = d1[0] * d2[1] - d2[0] * d1[1]
    e1, e2 = P3[tri[1]] - P3[tri[0]], P3[tri[2]] - P3[tri[0]]
    Pu = (e1 * d2[1] - e2 * d1[1]) / det
    Pv = (-e1 * d2[0] + e2 * d1[0]) / det
    O = P3[tri[0]]
    amap = lambda t: O + np.outer(t[:, 0] - t0[0], Pu) + np.outer(t[:, 1] - t0[1], Pv)
    sx.poly(page(P3), closed=True, fill=PAPER, stroke=BLUE, width=1.2)
    sx.poly(page(amap(disc)), closed=True, fill="#F2C6A8", stroke=None)
    sx.poly(page(amap(arrow)), closed=True, fill=INK, stroke=None)
    o = page(O)
    for vec, name in ((Pu, "P_u"), (Pv, "P_v")):
        tip = o + 40 * vec[:2]
        sx.arrow(o, tip, ORANGE, w=1.2, head=4.5)
        side = 1 if vec[0] >= 0 else -1
        sx.tex(f"${name}$", tip[0] + 12 * side, tip[1] + 4, 13, ORANGE, anchor="left" if side > 0 else "right")
    sx.text("(b) on the turned face", bx, 230, 13, DIM, anchor="center")
    # (c) a cylinder's side: unrolled, then wrapped
    r, h, n = 34.0, 120.0, 24
    span = 2 * np.pi * r
    ux, uy, us = 420, 66, 0.62                     # the unrolled strip, scaled to fit
    for k in range(n + 1):
        sx.line(ux + k * span / n * us, uy, ux + k * span / n * us, uy + h * us, stroke=GREY, width=0.5)
    sx.rect(ux, uy, span * us, h * us, fill=None, stroke=BLUE, width=1.0)
    lab_u, lab_v = np.array([0.58, 0.92]) * span, np.array([0.30, 0.70]) * h
    label = np.array([[lab_u[0], lab_v[0]], [lab_u[1], lab_v[0]], [lab_u[1], lab_v[1]], [lab_u[0], lab_v[1]]])
    sx.poly(label * us + [ux, uy], closed=True, fill="#F2C6A8", stroke=ORANGE, width=0.8)
    sx.tex("$u$", ux + span * us / 2, uy - 8, 13, DIM, anchor="center")
    sx.tex("$v$", ux - 10, uy + h * us / 2 + 4, 13, DIM, anchor="center")
    # wrapped: each quad between steps k and k+1, the label's piece on it mapped bilinearly
    Rc = rot(-18, 0, 0)
    cx, cy = 650, 128
    for k in range(n):
        th0, th1 = 2 * np.pi * k / n, 2 * np.pi * (k + 1) / n
        quad = np.array([[r * np.cos(th0), -h / 2, -r * np.sin(th0)], [r * np.cos(th0), h / 2, -r * np.sin(th0)],
                         [r * np.cos(th1), h / 2, -r * np.sin(th1)], [r * np.cos(th1), -h / 2, -r * np.sin(th1)]])
        nrm = Rc @ np.array([np.cos((th0 + th1) / 2), 0, -np.sin((th0 + th1) / 2)])
        if nrm[2] <= 0:
            continue
        Q = quad @ Rc.T
        sx.poly(Q[:, :2] + [cx, cy], closed=True, fill=PAPER, stroke=GREY, width=0.4)
        u0, u1 = th0 * r, th1 * r
        lo, hi = max(u0, lab_u[0]), min(u1, lab_u[1])
        if lo < hi:
            def bil(u, v):
                s_, t_ = (u - u0) / (u1 - u0), v / h
                return ((1 - s_) * (1 - t_) * Q[0] + (1 - s_) * t_ * Q[1] + s_ * t_ * Q[2] + s_ * (1 - t_) * Q[3])[:2]
            piece = np.array([bil(lo, lab_v[0]), bil(hi, lab_v[0]), bil(hi, lab_v[1]), bil(lo, lab_v[1])])
            sx.poly(piece + [cx, cy], closed=True, fill="#F2C6A8", stroke=None)
    # the top rim, whole (its far half seen over the open top)
    a = np.linspace(0, 2 * np.pi, 97)
    rim = np.c_[r * np.cos(a), np.full_like(a, -h / 2), -r * np.sin(a)] @ Rc.T
    sx.poly(rim[:, :2] + [cx, cy], closed=True, stroke=GREY, width=0.6)
    sx.text("(c) a revolve's side, unrolled and wrapped", 560, 230, 13, DIM, anchor="center")

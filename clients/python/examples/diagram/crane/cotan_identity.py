"""The aspect ratio of a triangle (Discrete Differential Geometry: An Applied Introduction, §6.2, Exercise 6.5,
Figure on p. 106), redrawn and animated: w / h = cot α + cot β. The apex slides along a line, α and β change, and
their cotangents still add up to w / h; then the triangle grows taller and both sides of the identity follow.

Run from the app's Script panel to watch it on the timeline, or: python examples/diagram/crane/cotan_identity.py (writes figs/*.mp4).
"""
import numpy as np

from splinx import draw as sx

W, H = 1200, 680
INK, FILL, LIGHT, ACCENT = "#151515", "#D2D4EA", "#E9EAF5", "#3B3FA8"
S, X0, Y0 = 1.55, 150, 560
A, B = np.array([X0, Y0]), np.array([X0 + (636 - 330) * S, Y0])   # the base, from the page (w = 306 points there)
show, slide, tall = (sx.Value(0.0) for _ in range(3))


def apex():
    x = 548 + 70 * np.sin(np.pi * 2 * slide()) - 0.0      # it slides about where the page has it
    h = 152 * (1 + 0.45 * tall())
    return np.array([X0 + (x - 330) * S, Y0 - h * S])


def brace(p, q, side, label):
    """A curly brace from p to q bulging to ``side`` (a unit vector), with its label."""
    p, q = np.asarray(p, float), np.asarray(q, float)
    n = np.asarray(side, float)
    t = np.linspace(0, 1, 60)
    m = (p + q) / 2
    bulge = 10 * (np.abs(np.sin(np.pi * t)) ** 0.12) + 8 * np.exp(-((t - 0.5) / 0.025) ** 2)
    P = p + (q - p) * t[:, None] + n * bulge[:, None]
    sx.poly(P, stroke=INK, width=2.2)
    sx.tex(label, *(m + n * 42), 30, INK, anchor="center", valign="middle")


def angle(at, d1, d2, r, label, label_at):
    a1, a2 = np.arctan2(d1[1], d1[0]), np.arctan2(d2[1], d2[0])
    da = (a2 - a1 + np.pi) % (2 * np.pi) - np.pi
    t = a1 + np.linspace(0, 1, 30) * da
    P = at + r * np.c_[np.cos(t), np.sin(t)]
    sx.poly(np.vstack([at, P]), closed=True, fill=LIGHT, stroke=None)
    sx.poly(P, stroke=INK, width=1.8)
    sx.tex(label, *label_at, 28, INK, anchor="center", valign="middle")
    return abs(da)


def figure():
    if show() <= 0:
        return
    C = apex()
    sx.poly(np.array([A, B, C]), closed=True, fill=FILL, stroke=INK, width=2.0)
    al = angle(A, B - A, C - A, 58, r"$\alpha$", A + 92 * (np.array([1.0, 0]) + (C - A) / np.linalg.norm(C - A)) / 2.2)
    be = angle(B, A - B, C - B, 58, r"$\beta$", B + 92 * (np.array([-1.0, 0]) + (C - B) / np.linalg.norm(C - B)) / 2.2)
    sx.line(*C, C[0], Y0, stroke=INK, width=1.0, dash=[4, 4])
    brace((A[0] - 18, Y0), (A[0] - 18, C[1]), (-1, 0), "$h$")
    brace((A[0], Y0 + 18), (B[0], Y0 + 18), (0, 1), "$w$")
    w, h = B[0] - A[0], Y0 - C[1]
    ca, cb = 1 / np.tan(al), 1 / np.tan(be)
    x = 840
    sx.tex(r"$\frac{w}{h} = \cot\alpha + \cot\beta$", x, 120, 34, INK)
    # the live numbers in plain type (TeX for what doesn't change: typesetting a new label each frame is slow)
    for y, lab, val, col in ((210, r"$\cot\alpha$", f"{ca:.3f}", ACCENT), (252, r"$\cot\beta$", f"{cb:+.3f}", ACCENT),
                             (304, r"$\cot\alpha + \cot\beta$", f"{ca + cb:.3f}", ACCENT), (346, r"$w / h$", f"{w / h:.3f}", INK)):
        wl = sx.tex(lab + r"$\;=$", x, y, 26, col)
        sx.text(val, x + wl + 8, y - 2, 25, col, font="Menlo")
    sx.line(x, 270, x + 250, 270, stroke=ACCENT, width=1.2)


def title():
    sx.text("Exercise 6.5", 60, 60, 24, INK)


sx.background("#FFFFFF")
sx.add(title, figure)
sx.play(show.to(1.0), duration=0.6, label="the triangle")
sx.wait(1.0)
sx.play(slide.to(1.0), duration=6.0, ease="linear", label="the apex slides: α, β change, their cotangents' sum doesn't")
sx.play(tall.to(1.0), duration=2.0, ease="in_out_sine", label="taller: both sides of the identity follow")
sx.wait(1.5)
sx.Anim("crane_cotan_identity", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline

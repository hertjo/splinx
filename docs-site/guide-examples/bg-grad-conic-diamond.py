import numpy as np
from splinx import draw as sx

# The two centred placements. (a) A conic gradient: a point takes the turn of its direction from the vector,
# clockwise on the page, as a fraction of a whole turn; the vector is also the seam where the last stop meets the
# first. (b) A diamond gradient: in the frame spanned by the vector and its perpendicular (stretched by the aspect
# ratio), a point's level is |u| + |v|, so the colours are nested squares; dashed, the levels 1/3, 2/3 and 1.
INK, DIM, WHITE = "#16143C", "#6B6F86", "#FFFFFF"
WHEEL = ["#ff0000", "#00ff00", "#0000ff", "#ff0000"]


def halo_line(a, b, width=1.3, dash=None):
    sx.line(*a, *b, stroke=WHITE, width=width + 2.2)
    sx.line(*a, *b, stroke=INK, width=width, dash=dash)


with sx.doc("bg-grad-conic-diamond", 680, 280):
    # (a) conic
    cx, cy, r = 160, 138, 104
    sx.circle(cx, cy, r, fill=sx.gradient(WHEEL, kind="conic", center=(cx, cy), radius=r, method="hue-counterclockwise"),
              stroke=None)
    th = np.radians(128)                                  # clockwise on the page from the vector
    p = (cx + 0.72 * r * np.cos(th), cy + 0.72 * r * np.sin(th))
    halo_line((cx, cy), (cx + r, cy), 1.6)                # the vector: start of the sweep, and the seam
    halo_line((cx, cy), p, 1.1)
    arc = [(cx + 30 * np.cos(a), cy + 30 * np.sin(a)) for a in np.linspace(0, th, 40)]
    sx.polyline(arc, stroke=WHITE, width=3.4)
    sx.polyline(arc, stroke=INK, width=1.1)
    sx.circle(*p, 3.6, fill=WHITE, stroke=INK, width=1.2)
    sx.circle(cx, cy, 3.0, fill=INK, stroke=WHITE, width=1.0)
    sx.tex(r"$\theta$", cx + 30, cy + 36, 15, INK)
    sx.tex(r"$\mathbf p$", p[0] - 18, p[1] + 6, 15, INK)
    sx.text("seam", cx + r + 8, cy + 4.5, 13, DIM)
    sx.tex(r"$t = \theta / 2\pi$", cx, cy + r + 30, 14, INK, anchor="center")
    sx.text("(a)", 20, 272, 13, DIM)

    # (b) diamond
    dx, dy, R = 500, 138, 104
    stops = ["#16143C", "#3B5BDB", "#C5D0FA"]
    sx.rect(dx - R, dy - R, 2 * R, 2 * R, fill=sx.gradient(stops, kind="diamond", center=(dx, dy), radius=R), stroke=None)
    for k, lab in [(1, r"$\tfrac13$"), (2, r"$\tfrac23$"), (3, "$1$")]:
        s = R * k / 3
        sq = [(dx + s, dy), (dx, dy + s), (dx - s, dy), (dx, dy - s)]
        sx.poly(sq, closed=True, fill=None, stroke=WHITE, width=0.9, dash=[3, 2.5])
        sx.tex(lab, dx + s / 2 + 5, dy - s / 2 - 5, 12, WHITE if k < 3 else INK, anchor="left")  # lint-ok: level labels sit beside their squares
    halo_line((dx, dy), (dx + R, dy), 1.6)
    q = (dx + 0.30 * R, dy + 0.42 * R)
    halo_line((dx, dy), (q[0], dy), 1.0, dash=[2, 2])
    halo_line((q[0], dy), q, 1.0, dash=[2, 2])
    sx.circle(*q, 3.6, fill=WHITE, stroke=INK, width=1.2)
    sx.circle(dx, dy, 3.0, fill=INK, stroke=WHITE, width=1.0)
    sx.tex("$u$", dx + 0.15 * R - 4, dy - 6, 13, WHITE)
    sx.tex("$v$", q[0] - 14, dy + 0.24 * R + 5, 13, WHITE)
    sx.tex(r"$t = \lvert u\rvert + \lvert v\rvert$", dx, dy + R + 30, 14, INK, anchor="center")
    sx.text("(b)", 380, 272, 13, DIM)

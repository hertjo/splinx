import math

from splinx import draw as sx
from splinx.anim.export import _bed

# A 10 s music bed under a video that holds make 24 s long. The export's own _bed places the copies: the bed is
# looped with a 2 s crossfade and fades out over the last 3 s. Each copy's gain follows the equal-power envelope of
# the app's mixer, sin(pi/2 u) over a fade (u from 0 to 1). The power of the sum of two unrelated signals is the sum
# of their powers, sum e^2: it stays at 1 through every seam, where a straight-line crossfade dips to a half.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"
VIDEO, ANIM_END = 24.0, 10.5
bed = [{"kind": "music", "start": 0.0, "end": 10.0, "path": "bed.wav", "volume": 1.0, "offset": 0.0}]
copies = _bed(bed, {"loop": True, "crossfade": 2.0, "fadeOut": 3.0}, VIDEO, ANIM_END)


def env(c, t, curve):
    if not (c["start"] <= t <= c["end"]):
        return 0.0
    e = 1.0
    fi, fo = c.get("fade_in") or 0.0, c.get("fade_out") or 0.0
    if fi and t - c["start"] < fi:
        e *= curve((t - c["start"]) / fi)
    if fo and c["end"] - t < fo:
        e *= curve((c["end"] - t) / fo)
    return e


power = lambda u: math.sin(math.pi / 2 * u)
linear = lambda u: u
X0, U = 70, 26.0
X = lambda t: X0 + U * t
TS = [k * 0.02 for k in range(int(VIDEO / 0.02) + 1)]


def curve(f, y0, h, color, width, gaps=False):
    """f over the video in a panel of height h whose top is y0 (values 0 … 1.15)."""
    pts = [(X(t), y0 + h - f(t) / 1.15 * h) for t in TS]
    for k, ((x1, y1), (x2, y2)) in enumerate(zip(pts, pts[1:])):
        if not gaps or (k // 6) % 2 == 0:
            sx.line(x1, y1, x2, y2, stroke=color, width=width)


def panel(y0, h, title):
    for v in (0.0, 0.5, 1.0):
        y = y0 + h - v / 1.15 * h
        sx.line(X0, y, X(VIDEO), y, stroke=FAINT, width=0.6)
        sx.text(f"{v:g}", X0 - 8, y, 11, DIM, anchor="right", valign="middle")
    sx.text(title, X0, y0 - 6, 12, INK)


P1, P2, H = 46, 176, 90
with sx.doc("bg-music-loop", X0 + U * VIDEO + 20, 330):
    sx.rect(X(ANIM_END), P1 - 22, X(VIDEO) - X(ANIM_END), P2 + H - P1 + 22, fill="#F2F3F8", stroke=None)
    sx.text("frames held for the narration", (X(ANIM_END) + X(VIDEO)) / 2, P1 - 10, 11, DIM, anchor="center")
    panel(P1, H, "gain of each copy")
    panel(P2, H, "loudness (power) of the bed")
    mids = []
    for i, c in enumerate(copies):
        col = BLUE if i % 2 == 0 else ORANGE
        curve(lambda t, c=c: env(c, t, power), P1, H, col, 1.4)
        a = c["start"] + (c.get("fade_in") or 0.0)
        b = c["end"] - (c.get("fade_out") or 0.0)
        sx.text(f"copy {i + 1}", X((a + b) / 2), P1 + H - 0.75 / 1.15 * H, 11, col, anchor="center", valign="middle")
    curve(lambda t: sum(env(c, t, linear) ** 2 for c in copies), P2, H, DIM, 1.1, gaps=True)
    curve(lambda t: sum(env(c, t, power) ** 2 for c in copies), P2, H, INK, 1.4)
    sx.text("sin(π/2·u) fades: steady", X(0.6), P2 + H - 0.76 / 1.15 * H, 11, INK, valign="middle")
    sx.text("straight-line fades: dip to a half", X(0.6), P2 + H - 0.24 / 1.15 * H, 11, DIM, valign="middle")
    yb = P2 + H + 12
    sx.line(X0, yb, X(VIDEO), yb, stroke=INK, width=0.9)
    for s in range(0, int(VIDEO) + 1, 2):
        sx.line(X(s), yb, X(s), yb + 4, stroke=INK, width=0.9)
        sx.text(f"{s} s", X(s), yb + 17, 11, DIM, anchor="center")
    sx.line(X(ANIM_END), yb, X(ANIM_END), yb + 24, stroke=INK, width=0.8)
    sx.text("animation ends", X(ANIM_END), yb + 36, 11, INK, anchor="center")
    sx.text("video ends", X(VIDEO), yb + 36, 11, INK, anchor="right")

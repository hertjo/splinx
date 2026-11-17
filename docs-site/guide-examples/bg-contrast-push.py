import math

import numpy as np
from splinx import draw as sx
from splinx.deck.color import _oklab_linear, contrast, in_gamut, oklab_rgb, oklch, oklch_hex

# How a role that falls short is pushed, with the palette code's own colour functions: a light deck from #2BB3A3
# needs its main colour at 4.5:1 on white. (a) The slice of OKLCh at the colour's hue, coloured where it lies in
# sRGB: each step lowers L by 0.01 at the same requested chroma, and where that chroma leaves the gamut it is cut
# back to the edge. (b) The contrast of each step on white, until the first that reaches 4.5.
INK, DIM, FAINT, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#E8590C"
START = "#2BB3A3"
L0, C0, HUE = oklch(START)
steps = []
L = L0
while True:
    c = oklch_hex(L, C0, HUE)
    steps.append((L, oklch(c)[1], c, contrast(c, "#FFFFFF")))
    if steps[-1][3] >= 4.5:
        break
    L -= 0.01
cos, sin = math.cos(math.radians(HUE)), math.sin(math.radians(HUE))


def edge(L):
    """The largest chroma at lightness L and this hue that sRGB can show."""
    lo, hi = 0.0, 0.4
    for _ in range(30):
        m = (lo + hi) / 2
        lo, hi = (m, hi) if in_gamut(np.array([L, m * cos, m * sin])) else (lo, m)
    return lo


# (a) the hue slice
AX, AW, AY, AH = 64, 210, 20, 180
CMAX, LLO, LHI = 0.16, 0.50, 0.74
PX = lambda c: AX + AW * c / CMAX
PY = lambda l: AY + AH * (LHI - l) / (LHI - LLO)
NX, NY = 210, 180
cc = np.linspace(0, CMAX, NX)
ll = np.linspace(LHI, LLO, NY)
C_, L_ = np.meshgrid(cc, ll)
lab = np.stack([L_, C_ * cos, C_ * sin], -1)
lin = _oklab_linear(lab)
inside = np.all((lin >= -1e-4) & (lin <= 1 + 1e-4), -1)
rgb = (oklab_rgb(lab) * 255).round().astype(np.uint8)
img = np.where(inside[..., None], rgb, 255).astype(np.uint8)

# (b) contrast against L
BX, BW, BY, BH = 370, 250, 20, 180
LA, LB = steps[0][0] + 0.005, steps[-1][0] - 0.005
QX = lambda l: BX + BW * (LA - l) / (LA - LB)
QY = lambda r: BY + BH * (5.0 - r) / (5.0 - 2.5)

with sx.doc("bg-contrast-push", 660, 262):
    sx.image(img, AX, AY, AW, AH, name="hue-slice", smooth=True)
    sx.poly([(PX(edge(l)), PY(l)) for l in np.linspace(LLO, LHI, 97)], stroke=INK, width=0.9)
    sx.line(PX(C0), PY(LHI), PX(C0), PY(LLO), stroke=DIM, width=0.7, dash=[3, 2])
    sx.line(AX, PY(LLO), AX + AW, PY(LLO), stroke=INK, width=0.9)
    sx.line(AX, PY(LLO), AX, PY(LHI), stroke=INK, width=0.9)
    for v in (0, 0.05, 0.10, 0.15):
        sx.line(PX(v), PY(LLO), PX(v), PY(LLO) + 4, stroke=INK, width=0.9)
        sx.tex(f"${v:.2f}$" if v else "$0$", PX(v), PY(LLO) + 18, 12, INK, anchor="center")
    for v in (0.5, 0.6, 0.7):
        sx.line(AX - 4, PY(v), AX, PY(v), stroke=INK, width=0.9)
        sx.tex(f"${v:.1f}$", AX - 8, PY(v), 12, INK, anchor="right", valign="middle")
    sx.tex("$C$", PX(0.08), PY(LLO) + 40, 13, INK, anchor="center")
    sx.tex("$L$", AX - 8, AY - 10, 13, INK, anchor="right", valign="middle")
    for l, c, col, _ in steps:
        sx.circle(PX(c), PY(l), 2.6, fill="#FFFFFF", stroke=INK, width=0.8)
    sx.text(START, PX(edge(steps[0][0])) + 8, PY(steps[0][0]), 11, INK, valign="middle")  # lint-ok: on the slice's white, out-of-gamut part
    sx.text(steps[-1][2], PX(C0) + 6, PY(steps[-1][0]), 11, INK, valign="middle")
    sx.tex(f"$C = {C0:.3f}$", PX(C0), AY - 10, 12, DIM, anchor="center", valign="middle")

    for r in (3, 4, 5):
        sx.tex(f"${r}$", BX - 8, QY(r), 12, INK, anchor="right", valign="middle")
        sx.line(BX - 4, QY(r), BX, QY(r), stroke=INK, width=0.9)
    sx.line(BX, QY(4.5), BX + BW, QY(4.5), stroke=ORANGE, width=0.8, dash=[3, 2])
    sx.tex("$4.5$", BX + BW + 6, QY(4.5), 12, ORANGE, valign="middle")
    sx.line(BX, QY(2.5), BX + BW, QY(2.5), stroke=INK, width=0.9)
    sx.line(BX, QY(2.5), BX, QY(5.0), stroke=INK, width=0.9)
    for v in (0.70, 0.65, 0.60, 0.55):
        if LB <= v <= LA:
            sx.line(QX(v), QY(2.5), QX(v), QY(2.5) + 4, stroke=INK, width=0.9)
            sx.tex(f"${v:.2f}$", QX(v), QY(2.5) + 18, 12, INK, anchor="center")
    sx.tex("$L$", BX + BW / 2, QY(2.5) + 40, 13, INK, anchor="center")
    sx.text("contrast on white", BX + 8, BY - 10, 12, INK, valign="middle")
    for l, c, col, r in steps:
        sx.circle(QX(l), QY(r), 4.0, fill=col, stroke="#FFFFFF", width=1.0)
    l, c, col, r = steps[-1]
    sx.text(f"{len(steps) - 1} steps, {r:.2f}", QX(l), QY(r) - 12, 11, INK, anchor="right")

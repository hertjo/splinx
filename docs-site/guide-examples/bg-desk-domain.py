import numpy as np

from splinx import draw as sx
from splinx.math import domain as dm
from splinx.math import number as nb

# The domain colouring of zeta as the desk scene uses it (modulus lines every doubling, strength 0.35), over
# 0 <= t <= 42 and -4 <= sigma <= 5: t runs to the right, sigma up. The critical strip 0 <= sigma <= 1 is outlined,
# Re s = 1/2 dashed, the zeros are white dots, the pole at s = 1 a ring. Right: the colour of each phase. The
# point s = -2 + 8i (orange ring) has its phase marked in orange on the bar.
INK, DIM, ORANGE = "#16143C", "#6B6F86", "#E8590C"
T0, T1, S0, S1 = 0.0, 42.0, -4.0, 5.0
X0, Y0, PW, PH = 46, 22, 600, 200
X = lambda t: X0 + PW * (t - T0) / (T1 - T0)
Y = lambda sg: Y0 + PH * (S1 - sg) / (S1 - S0)

NX, NY = 900, 300
t = np.linspace(T0, T1, NX)
sg = np.linspace(S1, S0, NY)
TT, SS = np.meshgrid(t, sg)
z = np.asarray(nb.zeta(SS + 1j * TT), complex)
rgb = dm.colorize(z, modulus="lines", base=2.0, line_width=1.2, strength=0.35, ppt=NX / PW)
zeros = nb.zeta_zeros(12)
zeros = zeros[zeros < T1]

BX, BW = 720, 22                              # the phase bar: arg from -pi (bottom) to pi (top)
ph = np.linspace(np.pi, -np.pi, 256)
bar = dm.colorize(np.exp(1j * ph)[:, None] * np.ones((1, 8)), modulus=None)
BY = lambda a: Y0 + PH * (np.pi - a) / (2 * np.pi)

with sx.doc("bg-desk-domain", 820, 270):
    sx.image(np.clip(rgb, 0, 255).astype(np.uint8), X0, Y0, PW, PH, smooth=True)
    sx.rect(X(T0), Y(1.0), PW, Y(0.0) - Y(1.0), fill=None, stroke="#FFFFFF", width=1.0)
    sx.line(X(T0), Y(0.5), X(T1), Y(0.5), stroke="#FFFFFF", width=0.9, dash=[4, 3])
    for g in zeros:
        sx.circle(X(g), Y(0.5), 3.2, fill="#FFFFFF", stroke=INK, width=0.8)
    sx.circle(X(0.0), Y(1.0), 4.5, fill=None, stroke="#FFFFFF", width=1.4)
    sx.rect(X0, Y0, PW, PH, fill=None, stroke=INK, width=0.8)
    for tk in range(0, 43, 10):
        sx.line(X(tk), Y(S0), X(tk), Y(S0) + 4, stroke=INK, width=0.8)
        sx.text(str(tk), X(tk), Y(S0) + 15, 11, DIM, anchor="center")
    sx.tex(r"$t = \mathrm{Im}\,s$", X(T1), Y(S0) + 30, 12, INK, anchor="right")
    for sv in (-4, -2, 0, 1, 2, 4):
        sx.line(X0 - 4, Y(sv), X0, Y(sv), stroke=INK, width=0.8)
        sx.text(str(sv), X0 - 7, Y(sv), 11, DIM, anchor="right", valign="middle")
    sx.tex(r"$\sigma$", X0 - 26, Y(S1) + 6, 12, INK, anchor="center", valign="middle")
    for g in zeros[:3]:
        sx.text(f"{g:.2f}", X(g), Y(-0.75), 10, "#FFFFFF", anchor="center", valign="middle")
    # one point and its phase
    s0 = -2.0 + 8.0j
    w0 = complex(nb.zeta(s0))
    a0 = float(np.angle(w0))
    sx.circle(X(8.0), Y(-2.0), 4.5, fill=None, stroke=ORANGE, width=1.8)
    sx.tex(rf"$\zeta(-2 + 8i) = {w0.real:.3f} + {w0.imag:.3f}i$", X(8.0) + 10, Y(-2.0), 11, INK, valign="middle", bg="#FFFFFF")
    sx.image(np.clip(bar, 0, 255).astype(np.uint8), BX, Y0, BW, PH, smooth=True)
    sx.rect(BX, Y0, BW, PH, fill=None, stroke=INK, width=0.8)
    for a, lab in ((np.pi, r"$\pi$"), (np.pi / 2, r"$\pi/2$"), (0.0, r"$0$"), (-np.pi / 2, r"$-\pi/2$"), (-np.pi, r"$-\pi$")):
        sx.line(BX + BW, BY(a), BX + BW + 4, BY(a), stroke=INK, width=0.8)
        sx.tex(lab, BX + BW + 8, BY(a), 11, DIM, valign="middle")
    sx.circle(BX - 8, BY(a0), 4.5, fill=None, stroke=ORANGE, width=1.8)
    sx.line(BX - 3, BY(a0), BX + BW, BY(a0), stroke=ORANGE, width=1.6)
    sx.text(f"{a0:.2f}", BX - 16, BY(a0), 11, ORANGE, anchor="right", valign="middle")
    sx.tex(r"$\arg\zeta(s)$", BX + BW / 2, Y0 + PH + 18, 12, INK, anchor="center")

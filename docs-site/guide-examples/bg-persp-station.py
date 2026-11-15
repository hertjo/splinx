import numpy as np
from splinx import draw as sx

# The station point, seen from above. The viewer stands D in front of the picture plane, at the centre of vision c_v.
# A box turned by the viewing angle theta has its sides parallel to the two orange lines of sight, which meet the
# picture plane at the vanishing points, c_v - D cot(theta) and c_v + D tan(theta). The lines of sight meet at a
# right angle, so the station point lies on the circle over the two vanishing points.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
TH, D, CV, PP = np.radians(30), 120.0, 340.0, 84.0
vl, vr = CV - D / np.tan(TH), CV + D * np.tan(TH)
st = np.array([CV, PP + D])
L, Rv = np.array([vl, PP]), np.array([vr, PP])
dl, dr = (L - st) / np.linalg.norm(L - st), (Rv - st) / np.linalg.norm(Rv - st)

with sx.doc("bg-persp-station", 640, 250):
    sx.line(30, PP, 610, PP, stroke=INK, width=1.2)
    sx.text("picture plane", 610, PP + 20, 15, DIM, anchor="right")
    c, r = (L + Rv) / 2, (vr - vl) / 2
    sx.poly([(c[0] + r * np.cos(a), c[1] + r * np.sin(a)) for a in np.linspace(0.02, np.pi - 0.02, 90)], stroke="#C9CCD8",
            width=0.8, dash=[2, 2])  # lint-ok: the circle passes through the station point
    for v in (L, Rv):
        sx.line(st[0], st[1], v[0], v[1], stroke=ORANGE, width=1.3)  # lint-ok: lines of sight end at the vanishing points
        sx.circle(v[0], v[1], 3.2, fill=ORANGE, stroke=None)
    sx.line(CV, PP, st[0], st[1], stroke=DIM, width=0.9, dash=[3, 2])
    m = 11
    sx.poly([tuple(st + m * dl), tuple(st + m * (dl + dr)), tuple(st + m * dr)], stroke=INK, width=0.9)
    sx.circle(st[0], st[1], 3.5, fill=INK, stroke=None)
    sx.text("station point", st[0] + 14, st[1] + 6, 15, INK)
    sx.tex(r"$D$", CV + 7, PP + D * 0.62, 15, DIM, valign="middle")
    corner = np.array([CV - 76, PP - 1])
    s = 52
    box = [corner, corner + s * dl, corner + s * (dl + dr), corner + s * dr]
    sx.poly([tuple(p) for p in box], closed=True, fill="#EEF1FB", stroke=BLUE, width=1.2)
    sx.text("box, from above", corner[0] + 40, PP - 50, 15, BLUE)
    sx.tex(r"$\mathrm{VP}_L$", vl, PP - 12, 15, INK, anchor="center")
    sx.tex(r"$\mathrm{VP}_R$", vr, PP - 12, 15, INK, anchor="center")
    sx.tex(r"$c_v$", CV - 10, PP - 10, 15, DIM, anchor="right")
    sx.tex(r"$c_v - D\cot\theta$", vl - 8, PP + 22, 15, DIM, anchor="right")
    sx.tex(r"$c_v + D\tan\theta$", vr + 8, PP + 22, 15, DIM)

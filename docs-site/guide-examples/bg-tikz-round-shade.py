import math
import re
import tempfile

from splinx import draw as sx

# Exported with File > Export As TikZ (file.exportTikz) and read back. (a) The curve of bg-tikz-map at zero
# decimals, so that the moves are visible: the representable points are the centimetre grid, each control point
# moves to the nearest one (at most 1/2 along each axis, the shaded cells), and since the Bernstein weights are
# non-negative and sum to 1 the curve moves by no more than its points do. (b) A linear gradient from S to E: its
# angle theta in TikZ's coordinates (y up), TikZ's axis shading running up at 90 degrees, and the exported
# shading angle = theta - 90 degrees between them.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"
AW, AH = 240, 150
P = [(22, 120), (50, 30), (150, 20), (210, 100)]
RECT = (20, 15, 200, 120)
S_, E_ = (40, 120), (190, 40)
K = 2.54 / 72
STOPS = [{"offset": 0, "color": "#3B5BDB"}, {"offset": 1, "color": "#FFFFFF"}]

with sx.doc("bg-tikz-src", AW, AH, out=tempfile.mkdtemp()):
    s = sx.session()
    d = f"M {P[0][0]},{P[0][1]} C " + " ".join(f"{x},{y}" for x, y in P[1:])
    s.ex("path.create", d=d, closed=False, appearance={"stroke": "#000000", "width": 1})
    r = s.ex("shape.rectangle", x=RECT[0], y=RECT[1], width=RECT[2], height=RECT[3])
    s.ex("paint.setFill", ids=[r["id"]], gradient={"kind": "linear", "stops": STOPS, "start": list(S_), "end": list(E_)},
         focus=False)
    code = s.ex("file.exportTikz", standalone=False, decimals=0)["text"]
curve = next(ln for ln in code.splitlines() if ".. controls" in ln)
nums = [float(v) for v in re.findall(r"-?\d+(?:\.\d+)?", curve[curve.index("("):])]
PR = [(nums[i], nums[i + 1]) for i in range(0, 8, 2)]
ANGLE = float(re.search(r"shading angle=(-?[\d.]+)", code).group(1))

F = lambda p: (K * p[0], K * (AH - p[1]))
PE = [F(p) for p in P]                                   # exact TikZ coordinates


def bez(C, t):
    u = 1 - t
    w = (u ** 3, 3 * u * u * t, 3 * u * t * t, t ** 3)
    return (sum(a * c[0] for a, c in zip(w, C)), sum(a * c[1] for a, c in zip(w, C)))


ts = [k / 400 for k in range(401)]
dx = max(abs(bez(PE, t)[0] - bez(PR, t)[0]) for t in ts)
dy = max(abs(bez(PE, t)[1] - bez(PR, t)[1]) for t in ts)

AX, AY = 40, 30
T = lambda q: (AX + q[0] / K, AY + AH - q[1] / K)
BX, BY = 376, 30
D = lambda p: (BX + p[0], BY + p[1])
scr = lambda a: (math.cos(math.radians(a)), -math.sin(math.radians(a)))   # a TikZ angle on the page


def arc(c, r, a0, a1, **look):
    n = max(8, int(abs(a1 - a0) / 3))
    sx.poly([(c[0] + r * scr(a0 + (a1 - a0) * k / n)[0], c[1] + r * scr(a0 + (a1 - a0) * k / n)[1])
             for k in range(n + 1)], **look)


with sx.doc("bg-tikz-round-shade", 660, 236):
    # (a) rounding to the grid
    sx.rect(AX, AY, AW, AH, fill=None, stroke=FAINT, width=0.8)
    for (ex, ey), (rx, ry) in zip(PE, PR):
        x0, y0 = T((rx - 0.5, ry + 0.5))
        sx.rect(x0, y0, 1 / K, 1 / K, fill="#FBEBDD", stroke=None)
    for i in range(9):
        for j in range(6):
            sx.dot(*T((i, j)), 1.1, col=DIM)
    sx.poly([T(q) for q in PE], stroke=FAINT, width=0.8, dash=[3, 2])
    sx.poly([T(bez(PE, t)) for t in ts], stroke=INK, width=1.3)
    sx.poly([T(bez(PR, t)) for t in ts], stroke=BLUE, width=1.3)
    for (ex, ey), (rx, ry) in zip(PE, PR):
        sx.line(*T((ex, ey)), *T((rx, ry)), stroke=ORANGE, width=0.9)
        sx.circle(*T((ex, ey)), 2.4, fill="#FFFFFF", stroke=INK, width=0.9)
        sx.dot(*T((rx, ry)), 2.6, col=ORANGE)
    for i in range(0, 9, 2):
        sx.tex(f"${i}$", T((i, 0))[0], AY + AH + 16, 11, DIM, anchor="center")
    sx.text(f"largest move of the curve: {dx:.2f} cm in x, {dy:.2f} cm in y", AX, AY + AH + 36, 11, INK)
    sx.text("0 decimals, cm", AX + AW, AY - 8, 11, DIM, anchor="right")

    # (b) the shading angle
    rx, ry, rw, rh = RECT
    g = sx.rect(*D((rx, ry)), rw, rh, fill="#3B5BDB", stroke=FAINT, width=0.8)
    s = sx.session()
    s.ex("paint.setFill", ids=[g.id], gradient={"kind": "linear", "stops": STOPS, "start": list(D(S_)),
                                                "end": list(D(E_))}, focus=False)
    S, E = D(S_), D(E_)
    theta = ANGLE + 90
    sx.line(S[0], S[1], S[0] + 120, S[1], stroke="#FFFFFF", width=0.8, dash=[3, 2])
    sx.arrow(S, (S[0], S[1] - 84), col="#FFFFFF", w=1.1, head=4.5)
    sx.arrow(S, E, col=INK, w=1.2, head=5)
    arc(S, 54, 0, theta, stroke=INK, width=0.9)
    arc(S, 34, 90, theta, stroke=ORANGE, width=1.1)
    sx.dot(*S, 3, col=INK)
    sx.dot(*E, 3, col=INK)
    sx.tex("$S$", S[0] - 8, S[1] + 4, 12, INK, anchor="right")
    sx.tex("$E$", E[0] + 8, E[1], 12, INK, valign="middle")
    m = (90 + theta) / 2
    sx.tex(f"${ANGLE:g}^\\circ$", S[0] + 46 * scr(m)[0], S[1] + 46 * scr(m)[1], 12, ORANGE, anchor="left",
           valign="middle")
    sx.tex(rf"$\theta = {theta:.1f}^\circ$", S[0] + 64, S[1] - 9, 12, INK, valign="middle")
    sx.text("axis shading, 90°", S[0] + 8, S[1] - 78, 11, "#FFFFFF", valign="middle")
    sx.text("TikZ, y up", D((rx + rw, 0))[0], D((0, ry))[1] - 8, 11, DIM, anchor="right")

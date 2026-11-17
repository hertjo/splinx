import re
import tempfile

from splinx import draw as sx

# A path (one cubic segment, then a straight one) on a 240 x 150 pt artboard, exported with File > Export As TikZ
# (file.exportTikz, cm, two decimals) and read back. Left: the document's coordinates, y down from the top-left
# corner. Right: the exported coordinates, y up from the bottom-left corner (x0, y1), in cm. The curve on the right
# is drawn from the exported control points alone; the dots are the image F(B(t)) of the document's curve at
# t = 0, 1/12, ..., 1, which lie on it.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"
AW, AH = 240, 150
P = [(22, 120), (50, 30), (150, 20), (210, 100)]
Q = (225, 40)
K = 2.54 / 72

with sx.doc("bg-tikz-src", AW, AH, out=tempfile.mkdtemp()):
    s = sx.session()
    d = f"M {P[0][0]},{P[0][1]} C " + " ".join(f"{x},{y}" for x, y in P[1:]) + f" L {Q[0]},{Q[1]}"
    s.ex("path.create", d=d, closed=False, appearance={"stroke": "#000000", "width": 1})
    code = s.ex("file.exportTikz", standalone=False)["text"]
line = next(ln for ln in code.splitlines() if ".. controls" in ln)
nums = [float(v) for v in re.findall(r"-?\d+(?:\.\d+)?", line[line.index("("):])]
PT = [(nums[i], nums[i + 1]) for i in range(0, 8, 2)]
QT = (nums[8], nums[9])


def bez(C, t):
    u = 1 - t
    w = (u ** 3, 3 * u * u * t, 3 * u * t * t, t ** 3)
    return (sum(a * c[0] for a, c in zip(w, C)), sum(a * c[1] for a, c in zip(w, C)))


F = lambda p: (K * p[0], K * (AH - p[1]))              # x0 = 0, y1 = AH: the artboard's bottom-left corner
AX, AY = 40, 30                                         # the document panel
BX, BY = 386, 30                                        # the TikZ panel, 1 cm = 1/K pt
D = lambda p: (AX + p[0], AY + p[1])
T = lambda q: (BX + q[0] / K, BY + AH - q[1] / K)

with sx.doc("bg-tikz-map", 660, 240):
    # the document
    sx.rect(AX, AY, AW, AH, fill=None, stroke=FAINT, width=0.8)
    sx.poly([D(p) for p in P], stroke=DIM, width=0.8, dash=[3, 2])
    sx.poly([D(bez(P, k / 100)) for k in range(101)] + [D(Q)], stroke=INK, width=1.4)
    for i, p in enumerate(P):
        sx.dot(*D(p), 2.8, col=ORANGE if i in (1, 2) else INK)
    sx.dot(*D(Q), 2.8, col=INK)
    sx.arrow((AX, AY), (AX + 36, AY), col=INK, w=0.8, head=3.5)
    sx.arrow((AX, AY), (AX, AY + 36), col=INK, w=0.8, head=3.5)
    sx.tex("$x$", AX + 36, AY - 5, 12, INK, anchor="center", valign="bottom")
    sx.tex("$y$", AX - 6, AY + 36, 12, INK, anchor="right", valign="middle")
    sx.dot(AX, AY + AH, 2.4, col=BLUE)
    sx.tex("$(x_0, y_1)$", AX, AY + AH + 16, 12, BLUE, anchor="center")
    sx.text("document, pt", AX + AW, AY - 8, 11, DIM, anchor="right")
    sx.tex(r"$\mathbf{P}_0$", D(P[0])[0] - 8, D(P[0])[1] + 4, 12, INK, anchor="right")
    sx.tex(r"$\mathbf{P}_1$", D(P[1])[0] - 8, D(P[1])[1], 12, INK, anchor="right", valign="middle")
    sx.tex(r"$\mathbf{P}_2$", D(P[2])[0], D(P[2])[1] - 8, 12, INK, anchor="center")
    sx.tex(r"$\mathbf{P}_3$", D(P[3])[0] - 6, D(P[3])[1] + 10, 12, INK, anchor="right", valign="top")

    # the map
    sx.arrow((AX + AW + 22, AY + AH / 2), (BX - 22, AY + AH / 2), col=INK, w=0.9)
    sx.tex("$F$", (AX + AW + BX) / 2, AY + AH / 2 - 10, 13, INK, anchor="center")

    # TikZ: a centimetre grid, y up
    for c in range(0, 9):
        x = T((c, 0))[0]
        sx.line(x, BY, x, BY + AH, stroke="#ECEEF4", width=0.6)
        sx.tex(f"${c}$", x, BY + AH + 16, 11, DIM, anchor="center")
    for c in range(0, 6):
        y = T((0, c))[1]
        sx.line(BX, y, BX + AW, y, stroke="#ECEEF4", width=0.6)
        sx.tex(f"${c}$", BX - 8, y, 11, DIM, anchor="right", valign="middle")
    sx.rect(BX, BY, AW, AH, fill=None, stroke=FAINT, width=0.8)
    sx.poly([T(q) for q in PT], stroke=DIM, width=0.8, dash=[3, 2])
    sx.poly([T(bez(PT, k / 100)) for k in range(101)] + [T(QT)], stroke=BLUE, width=1.4)
    for i, q in enumerate(PT):
        sx.dot(*T(q), 2.8, col=ORANGE if i in (1, 2) else INK)
    sx.dot(*T(QT), 2.8, col=INK)
    for k in range(1, 12):
        sx.circle(*T(F(bez(P, k / 12))), 2.2, fill="#FFFFFF", stroke=ORANGE, width=0.9)
    sx.text("TikZ, cm", BX + AW, BY - 8, 11, DIM, anchor="right")

    # the exported line
    sx.text(line.split("] ", 1)[1], 330, 226, 9, INK, anchor="center", font="JetBrains Mono")

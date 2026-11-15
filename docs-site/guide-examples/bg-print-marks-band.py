from splinx import draw as sx

# The top of a printed page with all printer's marks, from the same constants as the exporter: Roman trim marks
# 18 pt long starting at the offset (6 pt) or, here, the larger 3 mm bleed, a registration target in the middle of the band
# (rings of a third and a sixth of 18 pt and a cross 18 pt wide), and 10 pt colour bar patches: solid inks and
# their overprints left of the target, black tints right of it, as many as fit. Drawn 1.75 times larger.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
K = 1.75
L, PATCH, OFF, BLEED = 18.0, 10.0, 6.0, 3 * 72 / 25.4
TX0, TX1, TY = 0.0, 290.0, 0.0          # the trim box's top edge, in points
OX, OY = 55.0, 116.0                     # where the trim box's top-left corner is drawn

def P(x, y):
    return (OX + K * x, OY + K * y)

GAP = max(OFF, BLEED)
MID = GAP + L / 2
with sx.doc("bg-print-marks-band", 640, 215):
    a, b = P(TX0 - BLEED, TY - BLEED), P(TX1 + BLEED, TY + 30)
    sx.rect(a[0], a[1], b[0] - a[0], b[1] - a[1], fill="#EEF1FB", stroke=ORANGE, width=1.0, dash=[4, 2])
    a, b = P(TX0, TY), P(TX1, TY + 30)
    sx.rect(a[0], a[1], b[0] - a[0], b[1] - a[1], fill="#FFFFFF", stroke=INK, width=1.2)
    for x, s in ((TX0, -1), (TX1, 1)):
        sx.line(*P(x + s * GAP, TY), *P(x + s * (GAP + L), TY), stroke=INK, width=0.9)
        sx.line(*P(x, TY - GAP), *P(x, TY - GAP - L), stroke=INK, width=0.9)
    cx = (TX0 + TX1) / 2
    c = P(cx, TY - MID)
    for r in (L / 3, L / 6):
        sx.circle(c[0], c[1], K * r, fill=None, stroke=INK, width=0.9)
    sx.line(c[0] - K * L / 2, c[1], c[0] + K * L / 2, c[1], stroke=INK, width=0.9)
    sx.line(c[0], c[1] - K * L / 2, c[0], c[1] + K * L / 2, stroke=INK, width=0.9)
    solids = ["#00AEEF", "#EC008C", "#FFF200", "#16143C", "#2E3192", "#00A651", "#ED1C24", "#231F20"]
    tints = ["#%02X%02X%02X" % ((round(255 - 0.1 * i * 233),) * 3) for i in range(1, 11)]
    clear = L / 2 + 2
    y = TY - MID - PATCH / 2
    for paints, x0, x1 in ((solids, TX0 + PATCH / 2, cx - clear), (tints, cx + clear, TX1 - PATCH / 2)):
        fits = int((x1 - x0) // PATCH)
        for i, col in enumerate(paints[:fits]):
            a = P(x0 + i * PATCH, y)
            sx.rect(a[0], a[1], K * PATCH, K * PATCH, fill=col, stroke=None)
    sx.text("trim box", P(cx, TY + 20)[0], P(cx, TY + 20)[1], 13, INK, anchor="center")
    sx.text("bleed box", P(TX0 - BLEED, 0)[0], P(0, TY + 30)[1] + 20, 13, ORANGE)
    sx.text("trim marks", P(TX1 + GAP + L, 0)[0], P(0, TY + 30)[1] + 20, 13, INK, anchor="right")
    sx.text("solid inks and overprints", P(TX0 + 45, 0)[0], P(0, TY - GAP - L)[1] - 12, 13, DIM, anchor="center")
    sx.text("black tints, 10 to 100 %", P(cx + 72, 0)[0], P(0, TY - GAP - L)[1] - 12, 13, DIM, anchor="center")
    sx.text("registration target", c[0], P(0, TY - GAP - L)[1] - 32, 13, DIM, anchor="center")

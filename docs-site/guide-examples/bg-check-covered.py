# lint-ok: the middle label is placed half over the shape on purpose, to show the case the check reports
from splinx import draw as sx

# Three labels against one filled shape, each with its box (dashed) and the covered fraction phi of the box, as the
# layout check computes it. Touching the edge (phi below 0.08) and lying wholly inside (phi above 0.92) pass;
# half over the edge is reported.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
SHAPE = (40, 70, 580, 80)            # x, y, w, h
S = 14

def phi(bx):
    x0, y0, x1, y1 = bx
    sx0, sy0, sx1, sy1 = SHAPE[0], SHAPE[1], SHAPE[0] + SHAPE[2], SHAPE[1] + SHAPE[3]
    ix = min(x1, sx1) - max(x0, sx0)
    iy = min(y1, sy1) - max(y0, sy0)
    return max(ix, 0) * max(iy, 0) / ((x1 - x0) * (y1 - y0))

with sx.doc("bg-check-covered", 660, 240):
    sx.rect(*SHAPE, fill="#EEF1FB", stroke=BLUE, width=1.0)
    for cx, top, word in [(130, None, "touching"), (330, None, "half over"), (530, 100, "inside")]:
        tb = sx.textbox(word, S)
        w, h = tb["w"], tb["h"]
        if word == "touching":
            top = 70 - h + 0.6
        elif word == "half over":
            top = 150 - h / 2
        bx = (cx - w / 2, top, cx + w / 2, top + h)
        sx.text(word, cx, top + tb["ascent"], S, INK, anchor="center")
        sx.rect(bx[0], bx[1], w, h, fill=None, stroke=DIM, width=0.6, dash=[2, 2])
        f = phi(bx)
        bad = 0.08 < f < 0.92
        sx.tex(f"$\\phi = {f:.2f}$", cx, 196, 13, ORANGE if bad else INK, anchor="center")
        sx.text("reported" if bad else "passes", cx, 220, 13, ORANGE if bad else DIM, anchor="center")

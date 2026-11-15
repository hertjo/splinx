from splinx import draw as sx

# One line as boxes (words) and glue (spaces). Set at its natural width w_j it falls short of the measure W
# (top); justified, each space stretches by the same share r_j of its stretchability (bottom).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
words = [62, 34, 80, 26, 70, 48, 58]
space, stretch = 12.0, 6.0
X0, W = 40, 475

def spring(x1, x2, y, col, width):
    n = 3 if col == DIM else 5
    pts = [(x1, y)]
    for k in range(1, 2 * n):
        pts.append((x1 + (x2 - x1) * k / (2 * n), y + (-3.5 if k % 2 else 3.5)))
    pts.append((x2, y))
    sx.poly(pts, stroke=col, width=width)

def line(y, gap, col):
    x = X0
    for i, w in enumerate(words):
        sx.rect(x, y - 13, w, 26, radius=2, fill="#EEF1FB", stroke=BLUE, width=1.2)
        x += w
        if i < len(words) - 1:
            spring(x + 2, x + gap - 2, y, col, 1.0 if col == DIM else 1.4)
            x += gap
    return x

with sx.doc("bg-boxes-glue", 640, 232):
    natural = sum(words) + space * (len(words) - 1)
    end = line(60, space, DIM)
    r = (W - natural) / (stretch * (len(words) - 1))
    line(150, space + r * stretch, ORANGE)
    # the measure
    for x in (X0, X0 + W):
        sx.line(x, 20, x, 210, stroke=DIM, width=0.8, dash=[3, 2])
    sx.arrow((X0, 96), (end, 96), col=INK, w=0.8, head=3.5, both=True)
    sx.tex("$w_j$", (X0 + end) / 2, 114, 13, INK, anchor="center")
    sx.arrow((X0, 186), (X0 + W, 186), col=INK, w=0.8, head=3.5, both=True)
    sx.tex("$W$", X0 + W / 2, 204, 13, INK, anchor="center")
    sx.text("natural", X0 + W + 14, 60, 13, DIM, valign="middle")
    sx.text("justified", X0 + W + 14, 150, 13, ORANGE, valign="middle")
    sx.tex(rf"$r_j = {r:.2f}$", X0 + W + 14, 172, 13, INK, valign="middle")

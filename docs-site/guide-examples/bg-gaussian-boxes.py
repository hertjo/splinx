import numpy as np
from splinx import draw as sx

# One box blur of width w = 9 px, three of them applied in a row, and the Gaussian of the same variance
# (sigma^2 = 3 (w^2 - 1) / 12 = 20). Three boxes are already very close to the bell.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
w = 9
box = np.ones(w) / w
two = np.convolve(box, box)
three = np.convolve(two, box)
sigma = np.sqrt(3 * (w * w - 1) / 12)
R = 16

x0, y0, W, H = 60, 24, 540, 160
X = lambda k: x0 + W * (k + R) / (2 * R)
Y = lambda v: y0 + H * (1 - v / 0.125)

def centred(kernel):
    n = len(kernel)
    return np.arange(n) - (n - 1) / 2, kernel

with sx.doc("bg-gaussian-boxes", 660, 224):
    sx.line(X(-R), Y(0), X(R), Y(0), stroke=INK, width=0.9)
    for k in (-12, -6, 0, 6, 12):
        sx.line(X(k), Y(0), X(k), Y(0) + 4, stroke=INK, width=0.9)
        sx.tex(f"${k}$", X(k), Y(0) + 20, 13, INK, anchor="center")
    sx.text("pixels", X(R), Y(0) + 20, 13, DIM, anchor="right")
    # one box: a step
    h = 1 / w
    sx.poly([(X(-R), Y(0)), (X(-w / 2), Y(0)), (X(-w / 2), Y(h)), (X(w / 2), Y(h)), (X(w / 2), Y(0)), (X(R), Y(0))],
            stroke=DIM, width=1.2, dash=[3, 2])
    xs, ys = centred(three)
    sx.poly([(X(a), Y(b)) for a, b in zip(xs, ys)], stroke=BLUE, width=1.6)
    g = np.linspace(-R, R, 200)
    sx.poly([(X(a), Y(np.exp(-a * a / (2 * sigma ** 2)) / (np.sqrt(2 * np.pi) * sigma))) for a in g],
            stroke=ORANGE, width=1.4, dash=[5, 3])
    sx.text("one box", X(-w / 2) - 10, Y(h), 13, DIM, anchor="right", valign="middle")
    sx.text("three boxes", X(8.6), Y(0.045), 13, BLUE)
    sx.text("Gaussian", X(-8.2), Y(0.045), 13, ORANGE, anchor="right")

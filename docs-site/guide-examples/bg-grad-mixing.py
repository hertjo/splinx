import numpy as np
from splinx import draw as sx

# The same red-to-green gradient mixed two ways. Top: the stored sRGB values mixed linearly, as Splinx's
# gradients (and the PDF and SVG specifications) do. Bottom: the light itself mixed, then encoded again.
# Right: the relative luminance along each, which dips in the middle of the first.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
A, B = np.array([1.0, 0.0, 0.0]), np.array([0.0, 0.8, 0.0])

def lin(v):
    return np.where(v <= 0.04045, v / 12.92, ((v + 0.055) / 1.055) ** 2.4)

def enc(l):
    return np.where(l <= 0.0031308, 12.92 * l, 1.055 * np.power(np.maximum(l, 0), 1 / 2.4) - 0.055)

t = np.linspace(0, 1, 300)[:, None]
display = (1 - t) * A + t * B
light = enc((1 - t) * lin(A) + t * lin(B))
lum = lambda c: lin(c) @ np.array([0.2126, 0.7152, 0.0722])

with sx.doc("bg-grad-mixing", 640, 200):
    rx, rw, rh = 20, 300, 44
    for k, (c, label, col) in enumerate([(display, "stored values mixed (Splinx)", BLUE), (light, "linear light mixed", ORANGE)]):
        ry = 22 + k * 86
        arr = np.repeat((np.clip(c, 0, 1) * 255).astype(np.uint8)[None], 4, axis=0)
        sx.image(arr, rx, ry, rw, rh, name=f"mix{k}", smooth=True)
        sx.rect(rx, ry, rw, rh, fill=None, stroke=DIM, width=0.6)
        sx.line(rx + rw / 2, ry - 4, rx + rw / 2, ry + rh + 4, stroke=INK, width=1.0)
        sx.text(label, rx, ry + rh + 20, 13, col)
    # luminance plot
    x0, y0, w, h = 390, 22, 220, 130
    X = lambda u: x0 + w * u
    Y = lambda v: y0 + h * (1 - v / 0.5)
    sx.rect(x0, y0, w, h, fill=None, stroke=DIM, width=0.8)
    for c, col in [(display, BLUE), (light, ORANGE)]:
        L = lum(c)
        sx.poly([(X(a), Y(b)) for a, b in zip(t[:, 0], L)], stroke=col, width=1.6)
    sx.text("luminance", x0, y0 + h + 20, 13, DIM)
    sx.text("0", x0 - 8, Y(0) + 4, 13, DIM, anchor="right")
    sx.text("0.5", x0 - 8, Y(0.5) + 10, 13, DIM, anchor="right")

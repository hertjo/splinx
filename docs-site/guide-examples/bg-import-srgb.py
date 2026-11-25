import numpy as np

from splinx import draw as sx

# glTF's colours are linear light; the page's are sRGB-encoded. The transfer curve, with the brass of the still life
# (base colour 0.80, 0.58, 0.28 linear) carried across it channel by channel. Under the linear axis, two strips over
# the same values: the linear numbers painted as they are, and painted after the encoding.
INK, DIM, FAINT = "#16143C", "#6B6F86", "#C9CCDA"
RGB = ["#E03131", "#2B8A3E", "#3B5BDB"]
BRASS = (0.80, 0.58, 0.28)


def srgb(c):
    c = np.clip(np.asarray(c, float), 0, 1)
    return np.where(c <= 0.0031308, 12.92 * c, 1.055 * c ** (1 / 2.4) - 0.055)


with sx.doc("bg-import-srgb", 640, 400):
    x0, y0, W, H = 70, 24, 300, 250
    X = lambda c: x0 + W * c
    Y = lambda v: y0 + H * (1 - v)
    for v in (0.25, 0.5, 0.75, 1.0):
        sx.line(X(0), Y(v), X(1), Y(v), stroke="#E6E8EF", width=0.6)
        sx.line(X(v), Y(0), X(v), Y(1), stroke="#E6E8EF", width=0.6)
    cs = np.linspace(0, 1, 400)
    sx.poly([(X(c), Y(c)) for c in cs], stroke=FAINT, width=1.0, dash=[3, 3])
    sx.poly([(X(c), Y(v)) for c, v in zip(cs, srgb(cs))], stroke=INK, width=2.0)
    sx.line(X(0), Y(0), X(1), Y(0), stroke=INK, width=0.9)
    sx.line(X(0), Y(0), X(0), Y(1), stroke=INK, width=0.9)
    for v in (0, 0.25, 0.5, 0.75, 1):
        sx.text(f"{v:g}", X(v), Y(0) + 15, 11, DIM, anchor="center")
        sx.text(f"{v:g}", X(0) - 7, Y(v), 11, DIM, anchor="right", valign="middle")
    sx.tex(r"$c$", X(1) + 10, Y(0), 13, INK, valign="middle")
    sx.tex(r"$c_\mathrm{sRGB}$", X(0), Y(1) - 12, 13, INK, anchor="center")
    # the brass, channel by channel: linear value up to the curve, across to the encoded value
    for c, col in zip(BRASS, RGB):
        v = float(srgb(c))
        sx.line(X(c), Y(0), X(c), Y(v), stroke=col, width=1.0, dash=[2, 2])
        sx.line(X(c), Y(v), X(0), Y(v), stroke=col, width=1.0, dash=[2, 2])
        sx.circle(X(c), Y(v), 4, fill=col, stroke="#FFFFFF", width=1.4)
        sx.text(f"{v:.2f}", X(0) + 4, Y(v) - 4, 10, col)
    # strips under the axis: the same linear values, unencoded and encoded
    n = 256
    ramp = np.linspace(0, 1, n)
    for k, (vals, lab) in enumerate(((ramp, "as stored"), (srgb(ramp), "encoded"))):
        top = Y(0) + 30 + k * 34
        sx.image(np.tile((vals * 255).astype(np.uint8)[None, :, None], (8, 1, 3)), X(0), top, W, 24, smooth=True)
        sx.text(lab, X(1) + 10, top + 12, 11, DIM, valign="middle")
    # swatches of the brass: the linear numbers painted directly, and encoded
    sx.text("brass", 450, Y(0.86), 12, INK, anchor="center")
    for k, (rgb, lab) in enumerate(((BRASS, "as stored"), (tuple(float(srgb(c)) for c in BRASS), "encoded"))):
        hexc = "#" + "".join(f"{round(255 * c):02X}" for c in rgb)
        sx.rect(420 + 0, Y(0.78) + k * 74, 60, 60, radius=6, fill=hexc, stroke=None)
        sx.text(lab, 490, Y(0.78) + k * 74 + 34, 11, DIM)

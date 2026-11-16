import numpy as np
from splinx import draw as sx

# Two pairs of colours through the colour-blindness proofs (the same conversion as the app's, see bg-cvd-wheel):
# a red and a green of nearly equal lightness, and a blue and an orange. Under each swatch its CIE lightness L*,
# from the luminance row of the engine's sRGB-to-XYZ matrix (D50). The red and green become two near-equal olives;
# the blue and orange keep their difference.
INK, DIM = "#16143C", "#6B6F86"
PROT = np.array([[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]])
DEUT = np.array([[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]])
YROW = np.array([0.2225045, 0.7168786, 0.0606169])
PAIRS = [["#D62728", "#2CA02C"], ["#3B5BDB", "#E8590C"]]


def to_linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def to_srgb(v):
    return np.where(v <= 0.0031308, v * 12.92, 1.055 * np.maximum(v, 0) ** (1 / 2.4) - 0.055)


def rgb(h):
    return np.array([int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)])


def hexc(c):
    return "#%02X%02X%02X" % tuple(int(round(v * 255)) for v in np.clip(c, 0, 1))


def lstar(c):
    Y = to_linear(c) @ YROW
    f = np.cbrt(Y) if Y > (6 / 29) ** 3 else Y / (3 * (6 / 29) ** 2) + 4 / 29
    return 116 * f - 16


VIEWS = [("full colour vision", None), ("protanopia", PROT), ("deuteranopia", DEUT)]

with sx.doc("bg-cvd-palette", 640, 230):
    for col, (name, M) in enumerate(VIEWS):
        cx = 110 + col * 210
        sx.text(name, cx, 20, 14, INK, anchor="center")
        for r, pair in enumerate(PAIRS):
            y = 40 + r * 92
            for j, h in enumerate(pair):
                c = rgb(h)
                if M is not None:
                    c = to_srgb(np.clip(to_linear(c) @ M.T, 0, 1))
                x = cx - 76 + j * 80
                sx.rect(x, y, 72, 48, fill=hexc(c), stroke=None)
                sx.text(f"L* {lstar(c):.0f}", x + 36, y + 68, 14, DIM, anchor="center")

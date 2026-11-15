import numpy as np
from splinx import draw as sx

# Two pairs of colours mixed channel by channel in sRGB (top) and on a straight line in OKLab (bottom). In sRGB the
# in-betweens turn dull and dark; in OKLab the lightness changes evenly.
INK, DIM = "#16143C", "#6B6F86"
PAIRS = [((0x2A, 0x4B, 0xD7), (0xF2, 0xC8, 0x0F)), ((0xE0, 0x31, 0x31), (0x1C, 0x7E, 0xD6))]

M1 = np.array([[0.4122214708, 0.5363325363, 0.0514459929], [0.2119034982, 0.6806995451, 0.1073969566],
               [0.0883024619, 0.2817188376, 0.6299787005]])
M2 = np.array([[0.2104542553, 0.7936177850, -0.0040720468], [1.9779984951, -2.4285922050, 0.4505937099],
               [0.0259040371, 0.7827717662, -0.8086757660]])

def lin(c):
    c = np.asarray(c, float) / 255
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)

def enc(l):
    l = np.clip(l, 0, 1)
    return np.where(l <= 0.0031308, 12.92 * l, 1.055 * l ** (1 / 2.4) - 0.055)

def to_lab(c):
    return M2 @ np.cbrt(M1 @ lin(c))

def from_lab(p):
    return enc(np.linalg.inv(M1) @ (np.linalg.inv(M2) @ p) ** 3)

def hexc(v):
    r, g, b = (int(round(255 * float(np.clip(x, 0, 1)))) for x in v)
    return f"#{r:02X}{g:02X}{b:02X}"

n, w = 40, 250
with sx.doc("bg-oklab-mix", 660, 150):
    for x0, (A, B) in zip((90, 380), PAIRS):
        la, lb = to_lab(A), to_lab(B)
        for k in range(n):
            f = k / (n - 1)
            srgb = (1 - f) * np.array(A) / 255 + f * np.array(B) / 255
            sx.rect(x0 + k * w / n, 24, w / n + 0.4, 40, fill=hexc(srgb), stroke=None)
            sx.rect(x0 + k * w / n, 88, w / n + 0.4, 40, fill=hexc(from_lab((1 - f) * la + f * lb)), stroke=None)
    sx.text("sRGB", 76, 44, 13, INK, anchor="right", valign="middle")
    sx.text("OKLab", 76, 108, 13, INK, anchor="right", valign="middle")

# Examples for splinx.deck.color: colour arithmetic for deck palettes (hex, sRGB, OKLab, OKLCh, WCAG contrast).

# %% contrast
from splinx import draw as sx
from splinx.deck.color import contrast

# WCAG contrast of text on a background: body text wants 4.5:1, large text and marks 3:1
pairs = [("#1E1B26", "#FFFFFF"), ("#B94700", "#FFFFFF"), ("#898D8D", "#FFFFFF"), ("#F6D58A", "#FFFFFF"),
         ("#ECE9FF", "#08072A"), ("#6B67EE", "#08072A")]
with sx.doc("deck-color-contrast", 420, 250):
    for i, (fg, bg) in enumerate(pairs):
        x, y = 20 + (i % 3) * 132, 20 + (i // 3) * 112
        r = contrast(fg, bg)
        verdict = "text" if r >= 4.5 else ("large text" if r >= 3 else "fails")
        sx.rect(x, y, 120, 96, radius=8, fill=bg, stroke="#D9D6E0", width=0.8)
        sx.text("Aa", x + 60, y + 46, 30, anchor="center", color=fg, weight="bold")
        sx.text(f"{r:.2f} : 1", x + 60, y + 70, 12, anchor="center", color=fg)
        sx.text(verdict, x + 60, y + 86, 9, anchor="center", color=fg)

# %% hex_rgb
from splinx import draw as sx
from splinx.deck.color import hex_rgb

# a hex colour as sRGB floats in 0..1: one bar per channel
cols = ["#B94700", "#0E7A6D", "#5753D8", "#F6D58A"]
with sx.doc("deck-color-hex-rgb", 420, 200):
    for i, h in enumerate(cols):
        x = 20 + i * 100
        rgb = hex_rgb(h)
        sx.rect(x, 20, 80, 36, radius=6, fill=h, stroke=None)
        sx.text(h, x + 40, 72, 10, anchor="center")
        for j, (v, c) in enumerate(zip(rgb, ["#D33A3A", "#2F9E44", "#3B5BDB"])):
            bx = x + 6 + j * 25
            sx.rect(bx, 170 - 80 * v, 18, 80 * v, fill=c, stroke=None)
            sx.rect(bx, 90, 18, 80, stroke="#D9D6E0", width=0.6)
            sx.text(f"{v:.2f}", bx + 9, 186, 7, anchor="center", color="#6B6878")

# %% in_gamut
import math
import numpy as np
from splinx import draw as sx
from splinx.deck.color import in_gamut, oklab_rgb, rgb_hex

# which OKLCh colours of one hue exist in sRGB: lightness up, chroma to the right
h = math.radians(150)
nL, nC = 22, 26
with sx.doc("deck-color-in-gamut", 420, 260):
    for i in range(nL):
        for j in range(nC):
            L, C = 0.05 + 0.9 * i / (nL - 1), 0.32 * j / (nC - 1)
            lab = np.array([L, C * math.cos(h), C * math.sin(h)])
            x, y = 50 + j * 13, 220 - i * 9
            if in_gamut(lab):
                sx.rect(x, y, 13, 9, fill=rgb_hex(oklab_rgb(lab)), stroke=None)
            else:
                sx.rect(x, y, 13, 9, fill="#F2F1F5", stroke="#FFFFFF", width=0.5)
    sx.text("chroma C →", 50 + nC * 13 / 2, 245, 10, anchor="center", color="#6B6878")
    sx.text("L", 34, 120, 10, anchor="center", color="#6B6878")
    sx.text("hue 150°: grey cells are outside sRGB", 50, 18, 10, color="#6B6878")

# %% is_hex
from splinx import draw as sx
from splinx.deck.color import is_hex, normalize_hex

# which strings are hex colours (#RGB or #RRGGBB, the # optional)
tests = ["#B94700", "b94700", "#abc", "#12345", "red", "#GG0000"]
with sx.doc("deck-color-is-hex", 360, 210):
    for i, s in enumerate(tests):
        y = 26 + i * 30
        ok = is_hex(s)
        sx.text(repr(s), 30, y + 4, 12)
        sx.text("yes" if ok else "no", 170, y + 4, 12, color="#2F9E44" if ok else "#C92A2A", weight="bold")
        if ok:
            sx.rect(230, y - 10, 100, 20, radius=4, fill=normalize_hex(s), stroke=None)

# %% luminance
from splinx import draw as sx
from splinx.deck.color import luminance

# WCAG relative luminance: how much light a colour gives, from 0 (black) to 1 (white)
cols = ["#08072A", "#1D4F91", "#A51C30", "#B94700", "#0E7A6D", "#898D8D", "#F6D58A", "#ECE9FF"]
cols.sort(key=luminance)
with sx.doc("deck-color-luminance", 420, 220):
    sx.line(20, 180, 400, 180, stroke="#D9D6E0", width=0.8)
    for i, h in enumerate(cols):
        x, v = 30 + i * 47, luminance(h)
        sx.rect(x, 180 - 150 * v, 34, 150 * v, fill=h, stroke="#D9D6E0", width=0.6)
        sx.text(f"{v:.2f}", x + 17, 176 - 150 * v, 9, anchor="center", color="#6B6878")
        sx.text(h, x + 17, 196, 7, anchor="center", color="#6B6878")

# %% mix
from splinx import draw as sx
from splinx.deck.color import mix

# t of a and 1 - t of b: in sRGB (as xcolor's a!t!b) and perceptually in OKLab
a, b = "#1D4F91", "#F6D58A"
with sx.doc("deck-color-mix", 420, 160):
    for row, space in enumerate(["srgb", "oklab"]):
        y = 30 + row * 64
        sx.text(f'space="{space}"', 20, y - 6, 10, color="#6B6878")
        for k in range(11):
            sx.rect(20 + k * 35, y, 35, 34, fill=mix(a, b, 1 - k / 10, space=space), stroke=None)
    sx.text("t = 1", 20, 150, 9, color="#6B6878")
    sx.text("t = 0", 400, 150, 9, anchor="right", color="#6B6878")

# %% normalize_hex
from splinx import draw as sx
from splinx.deck.color import normalize_hex

# every way of writing a hex colour becomes "#RRGGBB"
inputs = ["#abc", "aabbcc", "#0e7a6d", " 5753d8 "]
with sx.doc("deck-color-normalize-hex", 360, 170):
    for i, s in enumerate(inputs):
        y = 30 + i * 36
        out = normalize_hex(s)
        sx.text(repr(s), 24, y + 4, 12, color="#6B6878")
        sx.text("→", 140, y + 4, 12, anchor="center")
        sx.text(out, 170, y + 4, 12, weight="bold")
        sx.rect(270, y - 10, 66, 22, radius=4, fill=out, stroke=None)

# %% oklab
import numpy as np
from splinx import draw as sx
from splinx.deck.color import hex_rgb, oklab

# colours placed by their OKLab a (green-red) and b (blue-yellow) coordinates
cols = ["#B94700", "#0E7A6D", "#5753D8", "#A51C30", "#F6D58A", "#1EAAF3", "#2F9E44"]
labs = oklab(np.array([hex_rgb(c) for c in cols]))     # works on an array of colours
cx, cy, s = 180, 130, 520
with sx.doc("deck-color-oklab", 360, 260):
    sx.line(cx - 130, cy, cx + 130, cy, stroke="#D9D6E0", width=0.8)
    sx.line(cx, cy - 110, cx, cy + 110, stroke="#D9D6E0", width=0.8)
    sx.text("+a", cx + 132, cy + 4, 9, color="#6B6878")
    sx.text("+b", cx + 4, cy - 104, 9, color="#6B6878")
    for c, (L, A, B) in zip(cols, labs):
        sx.circle(cx + s * A, cy - s * B, 11, fill=c, stroke="#16143C", width=0.6)
        sx.text(f"L {L:.2f}", cx + s * A + 14, cy - s * B + 4, 8, color="#6B6878", bg="#FFFFFF")

# %% oklab_rgb
import numpy as np
from splinx import draw as sx
from splinx.deck.color import oklab_rgb

# a slice of OKLab at constant lightness, converted to sRGB pixels in one call (out-of-gamut colours clipped)
n = 120
a, b = np.meshgrid(np.linspace(-0.3, 0.3, n), np.linspace(0.3, -0.3, n))
with sx.doc("deck-color-oklab-rgb", 420, 200):
    for i, L in enumerate([0.45, 0.65, 0.85]):
        lab = np.stack([np.full_like(a, L), a, b], axis=-1)
        img = (oklab_rgb(lab) * 255).astype(np.uint8)
        sx.image(img, 20 + i * 135, 20, 120, 120, smooth=True)
        sx.text(f"L = {L}", 80 + i * 135, 160, 11, anchor="center")
    sx.text("a →, b ↑", 210, 185, 9, anchor="center", color="#6B6878")

# %% oklch
import math
from splinx import draw as sx
from splinx.deck.color import oklch

import numpy as np

# OKLCh: hue as the angle, chroma as the distance from the centre
cols = ["#B94700", "#0E7A6D", "#5753D8", "#A51C30", "#F6D58A", "#1EAAF3", "#2F9E44", "#E39AF0"]
cx, cy, s = 170, 130, 600
with sx.doc("deck-color-oklch", 340, 260):
    a = np.linspace(0, 2 * np.pi, 97)
    for r in (0.05, 0.1, 0.15, 0.2):
        sx.poly(np.c_[cx + s * r * np.cos(a), cy + s * r * np.sin(a)], stroke="#E4E2EA", width=0.6)
    for c in cols:
        L, C, h = oklch(c)
        x, y = cx + s * C * math.cos(math.radians(h)), cy - s * C * math.sin(math.radians(h))
        sx.line(cx, cy, x, y, stroke="#D9D6E0", width=0.6)
        sx.circle(x, y, 10, fill=c, stroke="#16143C", width=0.6)
        left = math.cos(math.radians(h)) < 0           # the label on the outer side, clear of the spoke
        sx.text(f"{h:.0f}°", x - 13 if left else x + 13, y + 4, 8, color="#6B6878", anchor="right" if left else "left",
                bg="#FFFFFF")

# %% oklch_hex
from splinx import draw as sx
from splinx.deck.color import oklch_hex

# twelve hues at the same OKLCh lightness and chroma: equally light, unlike equal HSV steps
with sx.doc("deck-color-oklch-hex", 420, 170):
    for row, (L, C) in enumerate([(0.55, 0.15), (0.80, 0.10)]):
        y = 30 + row * 66
        sx.text(f"L = {L}, C = {C}", 20, y - 6, 10, color="#6B6878")
        for k in range(12):
            h = oklch_hex(L, C, 30 * k)
            sx.rect(20 + k * 32, y, 30, 40, radius=4, fill=h, stroke=None)

# %% rgb_hex
from splinx import draw as sx
from splinx.deck.color import rgb_hex

# sRGB floats in 0..1 (clipped) back to "#RRGGBB"
rgbs = [(1, 0, 0), (0.2, 0.6, 0.4), (0.5, 0.5, 0.5), (0.95, 0.85, 0.3), (0.1, 0.1, 0.4), (1.2, -0.1, 0.5)]
with sx.doc("deck-color-rgb-hex", 400, 160):
    for i, rgb in enumerate(rgbs):
        x = 20 + i * 63
        h = rgb_hex(rgb)
        sx.rect(x, 20, 56, 56, radius=6, fill=h, stroke=None)
        sx.text(h, x + 28, 94, 9, anchor="center", weight="bold")
        sx.text(", ".join(f"{v:g}" for v in rgb), x + 28, 110, 7, anchor="center", color="#6B6878")

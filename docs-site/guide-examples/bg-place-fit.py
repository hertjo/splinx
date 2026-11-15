import numpy as np
from splinx import draw as sx

# Placement Options for a relinked file of another shape, with Splinx's rules: the old image's bounds
# (dashed) and a new, square file. Bounds stretches the new file to the old bounds; Fit scales it by the
# smaller of the two ratios k = min(W / w, H / h) and centres it; Fill by the larger, then clips to the bounds.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
N = 96
yy, xx = (np.mgrid[0:N, 0:N] + 0.5) / N
disc = np.hypot(xx - 0.5, yy - 0.5) < 0.36
img = np.where(disc[..., None], np.array([232, 89, 12]), np.array([238, 241, 251])).astype(np.uint8)
grid = ((xx * 6) % 1 < 0.05) | ((yy * 6) % 1 < 0.05)
img[grid] = np.array([59, 91, 219], np.uint8)

W, H = 150, 90
with sx.doc("bg-place-fit", 640, 190):
    for i, mode in enumerate(("Bounds", "Fit", "Fill")):
        x0, y0 = 30 + i * 205, 30
        if mode == "Bounds":
            sx.image(img, x0, y0, W, H, name="b")
        else:
            k = min(W / N, H / N) if mode == "Fit" else max(W / N, H / N)
            s = N * k
            ox, oy = x0 + (W - s) / 2, y0 + (H - s) / 2
            if mode == "Fit":
                sx.image(img, ox, oy, s, s, name="f")
            else:
                # clipped to the old bounds: the visible part of the scaled image
                c0 = int(round((x0 - ox) / k)); r0 = int(round((y0 - oy) / k))
                part = img[r0:N - r0, c0:N - c0]
                sx.image(part, x0, y0, W, H, name="c")
        sx.rect(x0, y0, W, H, fill=None, stroke=INK, width=1.2, dash=[4, 3])
        sx.text(mode, x0 + W / 2, y0 + H + 34, 13, INK, anchor="center")

import numpy as np
from splinx import draw as sx

# How a placed image is sampled on the canvas: bilinear interpolation of the four nearest pixels. Enlarged
# (left), it gives a smooth picture rather than visible squares. Shown much smaller than its pixels (right),
# each screen pixel still reads only four of them, so a fine pattern of lines is not averaged out but
# aliases into a coarse false pattern; an average over all covered pixels shows it as an even grey-blue.
INK, DIM = "#16143C", "#6B6F86"
blue, cream = np.array([59, 91, 219.0]), np.array([253, 240, 231.0])

def bilinear(img, out, scale):
    h, w = img.shape[:2]
    ys = (np.arange(out) + 0.5) / scale - 0.5
    yf = np.floor(ys).astype(int); y0 = np.clip(yf, 0, h - 1); y1 = np.clip(yf + 1, 0, h - 1); fy = np.clip(ys - np.floor(ys), 0, 1)
    xs = ys
    x0, x1, fx = y0, y1, fy
    a = img[y0][:, x0]; b = img[y0][:, x1]; c = img[y1][:, x0]; d = img[y1][:, x1]
    fx_, fy_ = fx[None, :, None], fy[:, None, None]
    return ((1 - fy_) * ((1 - fx_) * a + fx_ * b) + fy_ * ((1 - fx_) * c + fx_ * d)).astype(np.uint8)

small = np.zeros((8, 8, 3))
yy, xx = np.mgrid[0:8, 0:8]
small[:] = cream
small[np.hypot(xx - 3.5, yy - 3.5) < 2.6] = blue

N = 600
yy, xx = (np.mgrid[0:N, 0:N] + 0.5)
r = np.hypot(xx - N / 2, yy - N / 2)
fine = np.where(((r / 5.4).astype(int) % 2 == 0)[..., None], blue, cream)
OUT = 60
area = fine.reshape(OUT, N // OUT, OUT, N // OUT, 3).mean((1, 3)).astype(np.uint8)

with sx.doc("bg-place-sampling", 640, 200):
    sx.image(small.astype(np.uint8), 20, 14, 120, 120, name="nearest")
    sx.text("pixels as squares", 80, 158, 13, DIM, anchor="center")
    sx.image(bilinear(small, 120, 15), 160, 14, 120, 120, name="bilinear-up")
    sx.text("bilinear, enlarged", 220, 158, 13, INK, anchor="center")
    sx.image(bilinear(fine, OUT, OUT / N), 360, 14, 120, 120, name="alias")
    sx.text("bilinear, reduced", 420, 158, 13, INK, anchor="center")
    sx.image(area, 500, 14, 120, 120, name="area")
    sx.text("area average", 560, 158, 13, DIM, anchor="center")

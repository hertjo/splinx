import numpy as np
from splinx import draw as sx

# The denoiser's a-trous filter on one row of pixels: two surfaces meet at the middle (their normals 60 degrees apart),
# lit at 4 samples per pixel. Top: the taps of the five passes, 5 each, 1, 2, 4, 8 and 16 pixels apart. Below: the
# noisy row (dots), the exact lighting (dashed), the same five passes without edge weights (grey), and with the denoiser's weights for normal and
# lighting (blue), blended with the plain average by 1 / (1 + n / 64) as the ray tracer does.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
KERNEL = np.array([1, 4, 6, 4, 1]) / 16
W, n = 160, 4
x = np.arange(W)
truth = np.where(x < 80, 0.75 + 0.15 * np.sin(x / 18), 0.28)
normal = np.where(x < 80, 0.0, np.radians(60))
rng = np.random.default_rng(11)
noisy = truth * np.clip(1 + rng.normal(0, 0.5 / np.sqrt(n), W), 0.05, None)

def atrous(light, edges):
    cur, sigma = light.copy(), 0.8 / np.sqrt(n)
    for p in range(5):
        step, nxt = 1 << p, cur.copy()
        for i in range(W):
            s = t = 0.0
            for k, kw in enumerate(KERNEL):
                j = i + (k - 2) * step
                if j < 0 or j >= W:
                    continue
                w = kw
                if edges:
                    wn = max(np.cos(normal[i] - normal[j]), 0) ** 32
                    dl = cur[i] - cur[j]
                    e = dl * dl / (sigma * sigma * (cur[i] + 0.05) + 1e-6)
                    w = 0.0 if wn < 1e-4 or e > 12 else kw * wn * np.exp(-e)
                s += cur[j] * w
                t += w
            nxt[i] = s / t if t > 0 else cur[i]
        cur, sigma = nxt, sigma * 0.5
    return cur

mix = 1 / (1 + n / 64)
plain = atrous(noisy, False)
edge = mix * atrous(noisy, True) + (1 - mix) * noisy
X = lambda i: 24 + 3.15 * i
Y = lambda v: 296 - 140 * v

with sx.doc("bg-rt-denoise", 640, 316):
    # the taps
    for p in range(5):
        y = 22 + 17 * p
        sx.line(X(0), y, X(W - 1), y, stroke="#E3E5EE", width=0.8)
        for k in range(5):
            i = 80 + (k - 2) * (1 << p)
            sx.circle(X(i), y, 2.0 + 2.0 * KERNEL[k] / KERNEL.max(), fill=BLUE if k != 2 else INK, stroke=None)
    sx.text("taps of passes 1 to 5", X(W - 1), 22 + 17 * 4 + 22, 13, DIM, anchor="right")
    # the row
    sx.line(X(80), 132, X(80), 296, stroke="#C9CCD8", width=0.8, dash=[2, 2])
    for i in x:
        sx.circle(X(i), Y(noisy[i]), 1.6, fill="#9AA0B5", stroke=None)
    sx.poly([(X(i), Y(v)) for i, v in zip(x, plain)], stroke=DIM, width=1.4)
    sx.poly([(X(i), Y(v)) for i, v in zip(x, edge)], stroke=BLUE, width=1.8)
    sx.poly([(X(i), Y(v)) for i, v in zip(x, truth)], stroke=INK, width=0.9, dash=[3, 2])
    for i, (col, label) in enumerate([("#9AA0B5", "4 samples"), (INK, "exact"), (DIM, "plain blur"), (BLUE, "denoised")]):
        y = 150 + 22 * i
        if i == 0:
            sx.circle(X(W - 1) + 25, y, 2.2, fill=col, stroke=None)
        else:
            sx.line(X(W - 1) + 16, y, X(W - 1) + 34, y, stroke=col, width=0.9 if i == 1 else 1.8, dash=[3, 2] if i == 1 else None)
        sx.text(label, X(W - 1) + 40, y, 13, INK, valign="middle")

import numpy as np
from splinx import draw as sx

# Motion blur as the export computes it (_blurred_frame): m moments over the shutter, ending at the frame's own
# time, t_j = t - beta * dt * (1 - (j + 1/2) / m), each rendered and averaged in premultiplied colour. A disc moving
# 110 pt from one frame to the next, with the shutter beta = 0 (sharp), 0.5 (a film camera's 180 degrees) and 1,
# with the default m = 8 samples, and beta = 1 with m = 32.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
SPEED, R, PX = 110.0, 12.0, 4      # pt per frame, radius, pixels per pt
W, H = 150, 36


def frame(beta, m):
    ys, xs = np.mgrid[0:H * PX, 0:W * PX] / PX + 0.5 / PX
    acc = np.zeros_like(xs)
    times = [1.0] if beta == 0 else [1.0 - beta * (1 - (j + 0.5) / m) for j in range(m)]
    for t in times:
        d = np.hypot(xs - (20 + SPEED * t), ys - H / 2)
        acc += np.clip((R - d) * PX + 0.5, 0, 1)
    rgba = np.zeros((H * PX, W * PX, 4), np.uint8)
    rgba[..., :3] = (0x3B, 0x5B, 0xDB)
    rgba[..., 3] = np.round(255 * acc / len(times)).astype(np.uint8)
    return rgba, times


with sx.doc("bg-motion-blur", 660, 150):
    for i, (beta, m) in enumerate(((0.0, 8), (0.5, 8), (1.0, 8), (1.0, 32))):
        x0 = 12 + 164 * i
        img, times = frame(beta, m)
        sx.image(img, x0, 8, W, H, name=f"blur{i}", smooth=True)
        ty = 74
        X = lambda t: x0 + 20 + SPEED * t
        sx.line(X(0), ty, X(1), ty, stroke=INK, width=0.9)
        for t in (0, 1):
            sx.line(X(t), ty - 4, X(t), ty + 4, stroke=INK, width=0.9)
        if beta > 0:
            sx.rect(X(1 - beta), ty - 6, X(1) - X(1 - beta), 12, fill="#FDF0E7", stroke=ORANGE, width=1)
        for t in times:
            sx.dot(X(t), ty, 1.8 if m > 8 else 2.2, col=ORANGE)
        sx.tex(f"$\\beta = {beta:g},\\ m = {m}$", x0 + W / 2, 132, 13, INK, anchor="center")
    sx.tex("$\\text{frame } k-1$", 36, 100, 13, DIM, anchor="center")
    sx.tex("$\\text{frame } k$", 142, 100, 13, DIM, anchor="center")

import numpy as np
from splinx import draw as sx

# A freeform gradient's field, computed with Splinx's weights: outside every disc of pure colour a
# point's weight is one over the squared distance from the disc's edge; inside a disc the weight
# grows with depth and the disc wins. Left, three points with no spread; right, the orange point
# with a spread of 0.35 (dashed circle).
INK, DIM = "#16143C", "#6B6F86"
W, H = 260, 180
PTS = [((60, 60), (59, 91, 219)), ((200, 50), (232, 89, 12)), ((140, 150), (253, 240, 231))]
SCALE = max(W, H) / 2

def field(spreads, eps=1e-3):
    ys, xs = np.mgrid[0:H, 0:W] + 0.5
    disc_w = np.zeros((H, W)); disc_c = np.zeros((H, W, 3))
    far_w = np.zeros((H, W)); far_c = np.zeros((H, W, 3))
    for ((px, py), col), sp in zip(PTS, spreads):
        r = sp * SCALE
        d = np.hypot(xs - px, ys - py)
        inside = (d < r) | (d <= eps)
        w_in = np.where(inside, r - d + eps, 0.0)
        e = np.maximum(d - r, eps)
        w_out = np.where(inside, 0.0, 1.0 / (e * e))
        disc_w += w_in; disc_c += w_in[..., None] * np.array(col)
        far_w += w_out; far_c += w_out[..., None] * np.array(col)
    use_disc = disc_w > 0
    c = np.where(use_disc[..., None], disc_c / np.maximum(disc_w, 1e-12)[..., None], far_c / far_w[..., None])
    return np.clip(c, 0, 255).astype(np.uint8)

def ring(cx, cy, r, n=64):
    a = np.linspace(0, 2 * np.pi, n, endpoint=False)
    return [(cx + r * np.cos(t), cy + r * np.sin(t)) for t in a]

with sx.doc("bg-grad-freeform", 640, 230):
    for k, (ox, spreads, label) in enumerate([(40, (0, 0, 0), "no spread"), (340, (0, 0.35, 0), "spread 0.35 on the orange point")]):
        sx.image(field(spreads), ox, 10, W, H, name=f"ff{k}", smooth=True)
        sx.rect(ox, 10, W, H, fill=None, stroke=DIM, width=0.6)
        for ((px, py), col), sp in zip(PTS, spreads):
            sx.poly(ring(ox + px, 10 + py, 4.5), closed=True, fill="#FFFFFF", stroke=INK, width=1.2)
            if sp:
                sx.poly(ring(ox + px, 10 + py, sp * SCALE), closed=True, fill=None, stroke=INK, width=0.9, dash=[3, 2])
        sx.text(label, ox + W / 2, 216, 13, DIM, anchor="center")

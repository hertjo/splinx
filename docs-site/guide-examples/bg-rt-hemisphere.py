import numpy as np
from splinx import draw as sx

# Directions a path continues in, seen from the side, drawn with the sampler's formulas: uniform over the hemisphere,
# cosine-weighted (the matte part: a point of the unit disc lifted onto the hemisphere), and the GGX lobe of a glossy
# surface (a microfacet normal drawn from GGX, the view reflected about it) for roughness 0.5, alpha = 0.25.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
N = 72
A1, A2 = 0.7548776662466927, 0.5698402909980533  # R2, as the sampler

def r2(n):
    k = np.arange(n)
    return (0.31 + A1 * k) % 1.0, (0.67 + A2 * k) % 1.0

def uniform(u, v):
    c = 1 - u
    s = np.sqrt(1 - c * c)
    return np.stack([s * np.cos(2 * np.pi * v), s * np.sin(2 * np.pi * v), c], 1)

def cosine(u, v):
    r = np.sqrt(u)
    return np.stack([r * np.cos(2 * np.pi * v), r * np.sin(2 * np.pi * v), np.sqrt(1 - u)], 1)

def ggx(u, v, wo, alpha):
    a2 = alpha * alpha
    c = np.sqrt((1 - u) / (1 + (a2 - 1) * u))
    s = np.sqrt(1 - c * c)
    h = np.stack([s * np.cos(2 * np.pi * v), s * np.sin(2 * np.pi * v), c], 1)
    wi = -wo + 2 * (h @ wo)[:, None] * h
    return wi[wi[:, 2] > 0]

u, v = r2(N)
th = np.radians(40)
wo = np.array([-np.sin(th), 0, np.cos(th)])
panels = [(uniform(u, v), "uniform", r"$p = 1/2\pi$"), (cosine(u, v), "cosine-weighted", r"$p = \cos\theta/\pi$"),
          (ggx(u, v, wo, 0.25), "GGX lobe", r"$\alpha = 0.25$")]
R = 78

with sx.doc("bg-rt-hemisphere", 640, 196):
    for k, (dirs, name, formula) in enumerate(panels):
        cx, cy = 110 + 210 * k, 112
        sx.poly([(cx + R * np.cos(a), cy - R * np.sin(a)) for a in np.linspace(0, np.pi, 64)], stroke="#C9CCD8", width=0.8)
        for w in dirs:
            col = ORANGE if k == 2 else BLUE
            sx.line(cx, cy, cx + R * w[0], cy - R * w[2], stroke=col, width=0.7, opacity=70)
        sx.line(cx - R - 12, cy, cx + R + 12, cy, stroke=INK, width=1.4)
        if k == 2:
            sx.arrow((cx + R * wo[0] * 1.05, cy - R * wo[2] * 1.05), (cx + 4 * wo[0], cy - 4 * wo[2]), col=INK, w=1.2)
            sx.line(cx, cy, cx + R * 1.05 * np.sin(th), cy - R * 1.05 * np.cos(th), stroke=INK, width=0.8, dash=[2, 2])  # lint-ok: the mirror direction runs through the lobe
        sx.text(name, cx, cy + 30, 15, INK, anchor="center")
        sx.tex(formula, cx, cy + 52, 15, DIM, anchor="center")

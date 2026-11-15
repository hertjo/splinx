import math
from splinx import draw as sx

# The same small scene ray traced with 1, 2, 4, 16 and 128 samples per pixel, without the denoiser: the grain falls
# as one over the square root of the samples.
INK, DIM = "#16143C", "#6B6F86"
TOP = 96

def ball(cx, r=30):
    return [(cx + r * math.cos(a), TOP - r + r * math.sin(a)) for a in (math.pi * (k / 32 - 0.5) for k in range(33))]

def scene(x0, samples, denoise):
    table = sx.extrude(sx.rect(x0 + 4, TOP, 112, 6, fill="#cdbfae", stroke=None), depth=120, material="matte", offset_z=20)
    sx.solids(table,
              sx.revolve(ball(x0 + 34, 20), offset_z=-30, segments=40, fill="#d9dde2", material="metal", roughness=30),
              sx.revolve(ball(x0 + 86, 20), offset_z=-30, segments=40, fill="#E8590C", material="matte"),
              turn=(-16, 0, 0), render="raytraced", samples=samples, denoise=denoise, caustics=False,
              environment={"preset": "overcast"})

with sx.doc("bg-rt-samples", 640, 150):
    for k, (n, d, label) in enumerate([(1, False, "1 sample"), (2, False, "2 samples"), (4, False, "4 samples"),
                                       (16, False, "16 samples"), (128, False, "128 samples")]):
        x0 = 6 + 126 * k
        scene(x0, n, d)
        sx.text(label, x0 + 60, 140, 15, INK, anchor="center")

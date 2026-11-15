import numpy as np
from splinx import draw as sx

# A small capture made here: a double helix of 2,400 soft Gaussians, written as a .splat file
# (32 bytes each: centre and size as float32, colour as RGBA bytes, rotation as a quaternion in bytes).
rng = np.random.default_rng(1)
t = rng.uniform(0, 4 * np.pi, 2400)
strand = rng.integers(0, 2, t.size)
centre = np.c_[np.cos(t + np.pi * strand), (t - 2 * np.pi) / 2.2, np.sin(t + np.pi * strand)]
centre += rng.normal(0, 0.04, centre.shape)
colour = np.where(strand[:, None] == 0, [59, 91, 219, 230], [232, 134, 42, 230])
rec = np.zeros(t.size, dtype=[("p", "<f4", 3), ("s", "<f4", 3), ("c", "u1", 4), ("q", "u1", 4)])
rec["p"], rec["s"], rec["c"], rec["q"] = centre, 0.05, colour, [255, 128, 128, 128]
rec.tofile("helix.splat")

with sx.doc("3d-splats-helix", 520, 240):
    for k, azimuth in enumerate([0, 50, 100]):
        sx.splat_scene("helix.splat", 20 + 165 * k, 10, 150, 200,
                       camera={"azimuth": azimuth, "elevation": 15, "distance": 8, "target": [0, 0, 0]}, crop="none")
        sx.text(f"azimuth {azimuth}°", 95 + 165 * k, 230, 11, "#16143C", anchor="center")

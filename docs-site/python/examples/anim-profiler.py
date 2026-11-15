# Examples for splinx.anim.profiler. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is
# shown.

# %% profile
import numpy as np
from splinx import draw as sx


def scene(t):
    for k in range(int(10 + 290 * t)):                      # more shapes as t grows
        sx.circle(10 + (k * 37) % 280, 10 + (k * 53) % 140, 3, fill="#3B5BDB", stroke=None)


p = sx.profile(sx.Anim("dots", 300, 160, scene=scene, duration=1, fps=12), count=6)   # time 6 frames
print(p)
with sx.doc("profile", 400, 170):
    sx.text("time per frame, split", 20, 20, 12, "#16143C")
    top = max(f["total"] for f in p.frames)
    for i, f in enumerate(p.frames):
        x, base = 40 + 48 * i, 140
        y = base
        for part, col in (("python", "#3B5BDB"), ("engine", "#9FD3F5"), ("raster", "#E8862A")):
            h = 100 * f[part] / top
            sx.rect(x, y - h, 30, h, fill=col, stroke=None)
            y -= h
        sx.text(f"{f['shapes']}", x + 15, base + 14, 8, "#6C6A8E", anchor="center")
    sx.text("shapes per frame", 170, 166, 8, "#6C6A8E", anchor="center")
    for k, (part, col) in enumerate((("python", "#3B5BDB"), ("engine", "#9FD3F5"), ("raster", "#E8862A"))):
        sx.rect(326, 40 + 14 * k, 8, 8, fill=col, stroke=None)      # the legend, right of the bars
        sx.text(part, 338, 48 + 14 * k, 9, "#16143C")

# %% Profile
from splinx import draw as sx


def scene(t):
    sx.tex(rf"$t = {t:.2f}$", 150, 80, 20, anchor="center")


p = sx.Anim("tex", 300, 160, scene=scene, duration=1, fps=12).profile(count=5)   # a Profile
with sx.doc("profile-table", 340, 150):
    sx.text("Profile.stats(key): seconds per frame", 20, 20, 12, "#16143C")
    for j, h in enumerate(["", "mean", "p50", "p95", "max"]):
        sx.text(h, 90 + 60 * j, 44, 9, "#6C6A8E", anchor="right")
    for i, key in enumerate(["total", "python", "engine", "raster"]):
        st = p.stats(key)
        sx.text(key, 30, 64 + 18 * i, 10, "#16143C", anchor="left")
        for j, q in enumerate(["mean", "p50", "p95", "max"]):
            sx.text(f"{1000 * st[q]:.1f} ms", 150 + 60 * j, 64 + 18 * i, 9, "#16143C", anchor="right")
    sx.text(f"worst frame: {p.worst(1)[0]['frame']}", 30, 140, 9, "#6C6A8E")

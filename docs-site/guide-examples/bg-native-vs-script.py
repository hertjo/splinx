import math
import os
import tempfile
import time

from splinx import draw as sx
from splinx.anim import frames, keys

# One scene two ways, timed here: a comet on a 3:2 Lissajous figure with a ten-dot tail and a gear train, 480 x 270,
# 6 s at 30 fps, rendered at 2x into an MP4. Native: an animated document (expressions), frames rendered by the
# engine and piped to ffmpeg. Script: sx.Anim redrawing the same shapes from Python for every frame.
INK, DIM, BLUE, ORANGE, PALE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#E7E9F4"
CX, CY, AX, AY, T, N = 240, 135, 110, 70, 6.0, 10
GA, GB = (120, 200), (210, 200)
tmp = tempfile.mkdtemp()


def gear(cx, cy, n, r, phase, turn=0.0):
    p = 2 * math.pi / n
    return [(cx + rr * math.cos(phase + k * p + math.radians(turn) + f * p), cy - rr * math.sin(phase + k * p + math.radians(turn) + f * p))
            for k in range(n) for rr, f in ((r - 6, -0.30), (r + 6, -0.13), (r + 6, 0.13), (r - 6, 0.30))]


GUIDE = [(CX + AX * math.sin(3 * 2 * math.pi * k / 360), CY + AY * math.sin(2 * 2 * math.pi * k / 360)) for k in range(360)]
timings = []
with sx.doc("bench-native", 480, 270, out=tmp):
    sx.poly(GUIDE, closed=True, stroke=PALE, width=1.2)
    tail = [(sx.circle(CX, CY, 7 * (1 - k / (N + 2)), fill=BLUE, stroke=None, opacity=90 - 7 * k), k) for k in range(N, 0, -1)]
    comet = sx.circle(CX, CY, 8, fill=INK, stroke=None)
    keys.expression(comet, "x", f"{AX} * sin(3 * tau * t / {T})")
    keys.expression(comet, "y", f"{AY} * sin(2 * tau * t / {T})")
    for d, k in tail:
        for p in ("x", "y"):
            keys.expression(d, p, f"propAt({comet.id}, '{p}', t - {0.045 * k:.3f})")
    big = sx.poly(gear(*GA, 16, 60, 0.0), closed=True, fill=INK, stroke=None)
    small = sx.poly(gear(*GB, 8, 30, math.pi / 8), closed=True, fill=BLUE, stroke=None)
    keys.expression(big, "rotation", "45 * t")
    keys.expression(small, "rotation", f"-2 * prop({big.id}, 'rotation')")
    keys.settings(duration=T, fps=30, loop=True)
    for label, threads in (("native, 1 thread", 1), ("native, 4 threads", 4)):
        t0 = time.perf_counter()
        frames.render_frames(os.path.join(tmp, label.replace(" ", "")), format="ppm", scale=2, threads=threads)
        timings.append((label + ", frames", time.perf_counter() - t0, BLUE))
    t0 = time.perf_counter()
    frames.export(os.path.join(tmp, "native.mp4"), scale=2)
    timings.append(("native, MP4", time.perf_counter() - t0, BLUE))


def scene(u):
    t = u * T
    sx.poly(GUIDE, closed=True, stroke=PALE, width=1.2)
    pos = lambda tt: (CX + AX * math.sin(3 * 2 * math.pi * tt / T), CY + AY * math.sin(2 * 2 * math.pi * tt / T))
    for k in range(N, 0, -1):
        x, y = pos(t - 0.045 * k)
        sx.circle(x, y, 7 * (1 - k / (N + 2)), fill=BLUE, stroke=None, opacity=90 - 7 * k)
    x, y = pos(t)
    sx.circle(x, y, 8, fill=INK, stroke=None)
    sx.poly(gear(*GA, 16, 60, 0.0, 45 * t), closed=True, fill=INK, stroke=None)
    sx.poly(gear(*GB, 8, 30, math.pi / 8, -90 * t), closed=True, fill=BLUE, stroke=None)


sx.QUIET = True
for w in (1, 4):
    a = sx.Anim("bench-script", 480, 270, scene=scene, duration=T, fps=30, loop=True)
    t0 = time.perf_counter()
    a.mp4(os.path.join(tmp, f"script{w}.mp4"), scale=2.0, workers=w)
    timings.append((f"script, {w} worker{'s' if w > 1 else ''}, MP4", time.perf_counter() - t0, ORANGE))

with sx.doc("bg-native-vs-script", 700, 40 + 34 * len(timings) + 40):
    X0, X1 = 230, 540
    top = max(t for _, t, _ in timings) * 1.1
    for i, (label, secs, col) in enumerate(timings):
        y = 30 + 34 * i
        sx.text(label, X0 - 12, y + 10, 12, INK, anchor="right", valign="middle")
        sx.rect(X0, y, (X1 - X0) * secs / top, 20, fill=col, stroke=None, radius=2)
        sx.text(f"{secs:.2f} s · {180 / secs:.0f} frames/s", X0 + (X1 - X0) * secs / top + 8, y + 10, 11, DIM, valign="middle")
    yb = 30 + 34 * len(timings) + 4
    sx.line(X0, 24, X0, yb, stroke=INK, width=0.9)
    sx.text("180 frames of 960 × 540 px, timed when this page was built", X0, yb + 20, 11, DIM)

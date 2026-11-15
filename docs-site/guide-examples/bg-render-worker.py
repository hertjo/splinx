from splinx import draw as sx

# A pan over a heavy document, simulated with the canvas's rules: every frame (16.7 ms) the view changes and a new
# render job is submitted; the worker thread, when free, takes only the newest job and drops the older ones; the
# canvas meanwhile shows the last finished picture moved to the current view. A render takes 45 ms here.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
D, R, NF = 1000 / 60, 45.0, 10
X0, U = 120, 2.3

def X(t):
    return X0 + U * t

frames = [k * D for k in range(NF)]
done, t, jobs = [], 0.0, []
while True:
    waiting = [k for k, f in enumerate(frames) if f <= t + 1e-9 and all(k > j for j, _, _ in jobs)]
    if not waiting:
        break
    k = waiting[-1]
    jobs.append((k, t, t + R))
    t = t + R
rendered = {k for k, _, _ in jobs}

with sx.doc("bg-render-worker", 700, 190):
    sx.text("UI frames", X0 - 14, 50, 13, INK, anchor="right", valign="middle")
    sx.text("worker", X0 - 14, 112, 13, INK, anchor="right", valign="middle")
    for k, f in enumerate(frames):
        if k in rendered:
            sx.circle(X(f), 50, 4.5, fill=BLUE, stroke=None)
        else:
            sx.circle(X(f), 50, 4.5, fill="#FFFFFF", stroke=DIM, width=1.0)
        sx.text(str(k), X(f), 30, 13, DIM, anchor="center", valign="middle")
    for k, a, b in jobs:
        sx.rect(X(a) + 1, 100, U * R - 2, 24, radius=3, fill="#FDF0E7", stroke=ORANGE, width=1.1)
        sx.text(f"view {k}", X(a) + U * R / 2, 112, 13, INK, anchor="center", valign="middle")
        sx.arrow((X(frames[k]), 56), (X(a) + 4, 99), col=DIM, w=0.8, head=4)
    sx.line(X(0), 160, X(230), 160, stroke=INK, width=0.9)
    for ms in (0, 50, 100, 150, 200):
        sx.line(X(ms), 160, X(ms), 164, stroke=INK, width=0.9)
        sx.text(str(ms), X(ms), 178, 13, DIM, anchor="center")
    sx.text("ms", X(230) + 8, 164, 13, DIM, valign="middle")
    sx.circle(X(172), 40, 4.5, fill=BLUE, stroke=None)
    sx.text("rendered", X(172) + 10, 40, 13, INK, valign="middle")
    sx.circle(X(172), 62, 4.5, fill="#FFFFFF", stroke=DIM, width=1.0)
    sx.text("dropped: a newer one waits", X(172) + 10, 62, 13, INK, valign="middle")

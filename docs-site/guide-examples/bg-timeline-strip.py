import math
from splinx import draw as sx

# The long-timeline example's sequence built with the real Sequence, and what the Script panel's strip draws from
# it: the slides (scenes) and the labelled segments (anim.scene.segments), the frames of a full recording at 24 fps
# (frame k at Anim.t(k, n)) and of a quick preview, every third frame over the same duration.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
seq = sx.Sequence()
title = lambda: None
dots = [lambda k=k: None for k in range(25)]
seq.slide("title")
seq.play(sx.FadeIn(title, shift=(0, 8)), duration=0.8, label="title in")
seq.wait(0.6, label="hold")
seq.slide("spread")
seq.play(sx.FadeOut(title), duration=0.5, label="title out")
seq.play(*[sx.FadeIn(d) for d in dots], duration=0.6, label="particles")
seq.play(*[sx.MoveTo(d, (0, 0)) for d in dots], duration=1.6, label="spread")
seq.wait(0.6, label="hold")
anim = sx.Anim("strip", 400, 200, scene=seq, fps=24)
n = anim.n_frames()
nq = max(2, math.ceil(n / 3))
T = anim.duration
X0, WD = 110, 540
X = lambda t: X0 + WD * t / T

with sx.doc("bg-timeline-strip", 680, 206):
    for i, s in enumerate(anim.slides):
        sx.rect(X(s["start"]), 14, X(s["end"]) - X(s["start"]), 20, fill="#EEF1FB" if i == 0 else "#FDF0E7",
                stroke=BLUE if i == 0 else ORANGE, width=1)
        sx.text(f"{s['label']}: frames {s['start_frame']} to {s['hold_frame']}", (X(s["start"]) + X(s["end"])) / 2, 24,
                13, INK, anchor="center", valign="middle")
    sx.text("scenes", X0 - 12, 24, 13, INK, anchor="right", valign="middle")
    for i, s in enumerate(anim.scene.segments):
        sx.rect(X(s["start"]), 46, X(s["end"]) - X(s["start"]), 20, fill="#F4F5F9", stroke=DIM, width=0.8)
        sx.text(s["label"], (X(s["start"]) + X(s["end"])) / 2, 56, 13, INK, anchor="center", valign="middle")
    sx.text("segments", X0 - 12, 56, 13, INK, anchor="right", valign="middle")
    for r, (k_n, lab) in enumerate(((n, f"{n} frames"), (nq, "quick"))):
        y = 96 + 36 * r
        for k in range(1, k_n + 1):
            x = X0 + WD * anim.t(k, k_n)
            sx.line(x, y - 8, x, y + 8, stroke=INK if r == 0 else ORANGE, width=0.6 if r == 0 else 1.2)
        sx.text(lab, X0 - 12, y, 13, INK, anchor="right", valign="middle")
    sx.text(f"{nq} frames, the same {T:g} s", X0 + WD / 2, 158, 13, DIM, anchor="center")
    sx.line(X0, 176, X0 + WD, 176, stroke=INK, width=0.9)
    for s in range(0, int(T) + 1):
        sx.line(X(s), 176, X(s), 180, stroke=INK, width=0.9)
        sx.text(f"{s} s", X(s), 196, 13, DIM, anchor="center")

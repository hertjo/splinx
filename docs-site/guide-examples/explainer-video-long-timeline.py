import numpy as np
from splinx import draw as sx

rng = np.random.default_rng(3)
spread = np.clip(rng.normal(0, 1, (25, 2)), -2, 2) * (60, 30)   # where each particle has wandered

title = lambda: sx.text("Diffusion", 200, 100, 26, "#16143C", anchor="center")
dots = [lambda k=k: sx.circle(200 + 12 * (k % 5 - 2), 100 + 12 * (k // 5 - 2), 4, fill="#3B5BDB", stroke=None)
        for k in range(25)]

sx.slide("title")                                   # a scene: a label on the timeline and a stop in Present mode
sx.play(sx.FadeIn(title, shift=(0, 8)), duration=0.8, label="title in")
sx.wait(0.6, label="hold")
sx.slide("spread")
sx.play(sx.FadeOut(title), duration=0.5, label="title out")
sx.play(*[sx.FadeIn(d) for d in dots], duration=0.6, label="particles")
sx.play(*[sx.MoveTo(d, (200 + dx, 100 + dy)) for d, (dx, dy) in zip(dots, spread)], duration=1.6, label="spread")
sx.wait(0.6, label="hold")

anim = sx.Anim("explainer-video-long-timeline", 400, 200, fps=24)
for s in anim.scene.segments:                       # what the app's timeline shows under its scrubber
    print(f"{s['start']:5.2f}–{s['end']:5.2f} s  {s['label']}")
anim.mp4()

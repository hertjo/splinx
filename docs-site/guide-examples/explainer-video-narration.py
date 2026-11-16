from splinx import draw as sx

circle = lambda: sx.circle(200, 100, 60, fill=None, stroke="#3B5BDB", width=3)
radius = lambda: sx.line(200, 100, 260, 100, stroke="#E8862A", width=2.5)
label = lambda: sx.tex(r"$r$", 230, 88, 16, color="#E8862A", anchor="center")
area = lambda: sx.tex(r"$A = \pi r^2$", 200, 190, 20, color="#16143C", anchor="center")

# one line of narration per beat; each block lasts as long as its line is spoken
with sx.voiceover(text="Start with a circle.") as d:
    sx.play(sx.Create(circle), duration=d)
with sx.voiceover(text="Call its radius r."):
    sx.play(sx.Create(radius), sx.FadeIn(label), duration=0.8)
with sx.voiceover(text="Then its area is pi r squared."):
    sx.play(sx.Write(area), duration=1.2)
sx.wait(0.5)
sx.Anim("explainer-video-narration", 400, 220, fps=24).mp4()   # the narration is mixed in

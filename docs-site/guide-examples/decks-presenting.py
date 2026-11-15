import math
from splinx import draw as sx

W, H = 360, 200
P = sx.Plot(30, 20, 300, 150, (-4, 4), (0, 1.0))
xs = [i / 20 for i in range(-80, 81)]
t = sx.Value(0.08)                                   # time, driven by the animation

def heat():
    """The heat kernel at time t()."""
    return P.line(xs, [math.exp(-x * x / (4 * t())) / math.sqrt(4 * math.pi * t()) for x in xs],
                  col="#3B5BDB", w=1.6)

sx.slide("a point source")                           # each slide waits for a press when presented
sx.play(sx.FadeIn(lambda: P.frame(xt=[(-2, "-2"), (0, "0"), (2, "2")], yt=[], grid=False)), duration=0.6)
sx.add(sx.always_redraw(heat))
sx.slide("it spreads")
sx.play(t.to(0.6), duration=1.6)
sx.slide("and keeps spreading")
sx.play(t.to(2.0), duration=1.6)

a = sx.Anim("decks-presenting", W, H, fps=24)
a.mp4()                                              # the talk as a video; View › Present plays it live

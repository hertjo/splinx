import math
from splinx import draw as sx

# A three-slide talk on the heat kernel. Each sx.slide(...) starts a slide: presented, the talk stops
# at the start of every slide until → is pressed; exported, it plays straight through.
W, H = 480, 270
INK, DIM, BLUE = "#16143C", "#6B6F86", "#3B5BDB"
TITLES = ["A point source of heat", "It spreads out", "The total heat stays the same"]
P = sx.Plot(40, 100, 400, 135, (-4, 4), (0, 1.2))
xs = [i / 20 for i in range(-80, 81)]
t = sx.Value(0.06)                                    # time, driven by the slides

def heat():
    ys = [math.exp(-x * x / (4 * t())) / math.sqrt(4 * math.pi * t()) for x in xs]
    return P.line(xs, [min(y, 1.2) for y in ys], col=BLUE, w=1.8)

def title(k):
    return lambda: sx.text(TITLES[k], 30, 42, 20, INK)

def counter(k):
    return lambda: sx.text(f"{k + 1} / 3", W - 30, H - 12, 10, DIM, anchor="right")

sx.slide("a point source")
s1 = [title(0), counter(0)]
sx.play(*[sx.FadeIn(f) for f in s1], sx.FadeIn(lambda: P.frame(xt=[(-2, "-2"), (0, "0"), (2, "2")], yt=[], grid=False)),
        duration=0.6)
sx.add(sx.always_redraw(heat))
eq = lambda: sx.tex(r"$u(x,t)=\frac{1}{\sqrt{4\pi t}}\,e^{-x^2/4t}$", 30, 78, 13, INK)
sx.play(sx.Write(eq), duration=1.0)
sx.wait(0.6)

sx.slide("it spreads")
sx.play(sx.FadeOut(s1[0]), sx.FadeOut(s1[1]), duration=0.3)
s2 = [title(1), counter(1)]
sx.play(*[sx.FadeIn(f) for f in s2], duration=0.3)
sx.play(t.to(0.6), duration=1.6)
sx.wait(0.6)

sx.slide("conserved")
sx.play(sx.FadeOut(s2[0]), sx.FadeOut(s2[1]), duration=0.3)
s3 = [title(2), counter(2)]
sx.play(*[sx.FadeIn(f) for f in s3], sx.FadeIn(lambda: sx.tex(r"$\int_{-\infty}^{\infty} u(x,t)\,dx = 1$", 300, 78, 13, BLUE)),
        duration=0.4)
sx.play(t.to(2.0), duration=1.6)
sx.wait(0.8)

a = sx.Anim("decks-presenting", W, H, fps=24)
a.mp4()                                               # the talk as a video; View › Present plays it live

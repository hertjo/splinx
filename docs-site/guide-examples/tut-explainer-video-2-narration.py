import numpy as np
from splinx import draw as sx

# The mathematical heart of the video, narrated: the law derived step by step beside its curve, the halvings
# under a moving camera, and the log scale that turns the curve into a line. Each sentence times its beat.
W, H = 960, 540
BG, INK, MUTED = "#0B0D14", "#ECE7DF", "#9298A8"
NUC, AMBER = "#A9C7FF", "#FFB454"
HUE = {r"\lambda": AMBER, r"T_{1/2}": NUC}            # the same symbol in the same colour in every equation
FULL, LEFT = np.array([150, 120, 680, 300.0]), np.array([70, 150, 380, 230.0])
shrink, logv, reveal = sx.Value(0.0), sx.Value(0.0), sx.Value(0.0)
TT = np.linspace(0, 5, 400)


def plot():
    """The plot's box, moving between the full frame and the left half as `shrink` goes from 0 to 1."""
    return sx.Plot(*(FULL + (LEFT - FULL) * shrink()), (0, 5), (0, 1000))


def Y(P, v):
    """The height of count `v` on a scale morphing from linear (logv = 0) to logarithmic (logv = 1)."""
    lin = np.asarray(v, float) / 1000
    log = np.clip((np.log2(np.maximum(lin, 1e-9)) + 5) / 5, 0, 1)
    return P.y0 + P.h * (1 - ((1 - logv()) * lin + logv() * log))


def axes():
    P = plot()
    base = P.y0 + P.h
    sx.line(P.x0, base, P.x0 + P.w + 8, base, stroke=MUTED, width=0.8)
    sx.line(P.x0, base, P.x0, P.y0 - 8, stroke=MUTED, width=0.8)
    for k in range(6):
        sx.line(P.X(k), base, P.X(k), base + 4, stroke=MUTED, width=0.8)
        sx.tex(f"${k}$", P.X(k), base + 19, 12, MUTED, anchor="center")
    for v in (0, 500, 1000):                          # linear ticks fade out, halvings fade in
        sx.tex(f"${v}$", P.x0 - 9, Y(P, v), 12, MUTED, anchor="right", valign="middle", opacity=100 * (1 - logv()))
    for k in range(6):
        lab = "$N_0$" if k == 0 else f"$N_0/{2 ** k}$"
        sx.tex(lab, P.x0 - 9, Y(P, 1000 / 2 ** k), 12, MUTED, anchor="right", valign="middle", opacity=100 * logv())
    sx.text("nuclei left", P.x0, P.y0 - 18, 12, MUTED)
    sx.text("time, in half-lives", P.x0 + P.w, base + 40, 12, MUTED, anchor="right")


def law():
    P = plot()
    n = max(2, int(len(TT) * reveal()))
    sx.polyline(np.c_[P.X(TT[:n]), Y(P, 1000 * 2.0 ** -TT[:n])], stroke=INK, width=2.2)


EX, EY = 700, 226
eq = lambda s, y=EY, size=30: (lambda: sx.tex(s, EX, y, size, INK, anchor="center", colors=HUE))
rate = eq(r"$\dfrac{dN}{dt} = -\lambda N$")
expo = eq(r"$N(t) = N_0\, e^{-\lambda t}$")
half = [eq(r"$N_0\, e^{-\lambda T_{1/2}} = \tfrac{1}{2} N_0$", 316, 24),
        eq(r"$\lambda\, T_{1/2} = \ln 2$", 316, 24),
        eq(r"$T_{1/2} = \dfrac{\ln 2}{\lambda}$", 320, 24)]
lx, ly, ls = sx.Value(EX), sx.Value(EY), sx.Value(30.0)
halving = lambda: sx.tex(r"$N(t) = N_0\, 2^{-t/T_{1/2}}$", lx(), ly(), ls(), INK, anchor="center", colors=HUE)
marks = [sx.Value(0.0) for _ in range(4)]


def halvings():
    """A bar per half-life, and dashed guides from the axes to the curve at N0/2, N0/4 and N0/8."""
    P = plot()
    for k in range(4):
        m = marks[k]()
        if m <= 0:
            continue
        v = 1000 / 2 ** k
        x, y, base = P.X(k), Y(P, v), P.y0 + P.h
        sx.rect(x + 1.5, base - (base - y) * m, 0.2 * P.w / 5, (base - y) * m, fill=NUC, stroke=None, opacity=20)
        if k == 0:
            continue
        sx.line(P.x0, y, x, y, stroke=AMBER, width=0.9, dash=[3, 3], opacity=90 * m)
        sx.line(x, base, x, y, stroke=AMBER, width=0.9, dash=[3, 3], opacity=90 * m)
        sx.circle(x, y, 3.6, fill=AMBER, stroke=None, opacity=100 * m)
        sx.tex(f"$N_0/{2 ** k}$", x + 8, y - 8, 13, INK, opacity=100 * m * (1 - logv()))


log_law = lambda: sx.tex(r"$\ln N = \ln N_0 - \lambda t$", 820, 170, 24, INK, anchor="right", colors=HUE)
slope = lambda: sx.tex(r"slope $-\lambda$", plot().X(2.5) + 8, Y(plot(), 1000 / 2 ** 2.5) - 14, 16, INK, colors=HUE)

sx.background(BG)
sx.finish("film", bloom=0.45, bloom_threshold=0.8, bloom_radius=12, grain=0.04, vignette=0.32)
sx.narrator(voice="af_heart", rate=150)               # the neural voice (splinx[voice]), at a calm pace
vo = sx.voiceover

sx.slide("the law")
sx.add(axes, law)
sx.play(reveal.to(1), duration=1.6, label="the curve")
with vo(text="Because each nucleus has a fixed chance, the rate of decay is proportional to how many are left."):
    sx.play(shrink.to(1), sx.Write(rate), duration=1.8, label="rate")
with vo(text="Solve that, and you get an exponential."):
    sx.play(sx.TransformMatchingTex(rate, expo), duration=1.4, label="exponential")
with vo(text="Half of them remain when lambda times t equals the natural log of two. We call that time the half-life."):
    sx.play(sx.Write(half[0]), duration=1.2, label="half remain")
    sx.play(sx.TransformMatchingTex(half[0], half[1]), duration=1.2, label="take logs")
    sx.play(sx.TransformMatchingTex(half[1], half[2]), duration=1.2, label="half-life")
with vo(text="Which means we can write the same law in halvings."):
    sx.play(sx.TransformMatchingTex(expo, halving), duration=1.5, label="halvings")

sx.slide("halving")
sx.play(shrink.to(0), sx.FadeOut(half[2]), lx.to(745), ly.to(176), ls.to(24), duration=1.4, label="the curve again")
sx.add(halvings)
halves = ["After one half-life, half are left.", "After two, a quarter.", "After three, an eighth."]
for k, line in enumerate(halves, 1):
    P = sx.Plot(*FULL, (0, 5), (0, 1000))
    with vo(text=line) as d:                          # the camera glides to each halving
        sx.play(*([marks[0].to(1)] if k == 1 else []), sx.CameraMove(center=(P.X(k), P.Y(1000 / 2 ** k)), zoom=1.7),
                marks[k].to(1), duration=max(d, 1.4), label=f"{k} half-lives")
sx.play(sx.CameraMove(center="canvas", zoom=1), duration=1.2, label="back")

sx.slide("log scale")
with vo(text="Put it on a log scale, and the curve straightens into a line, with a slope of minus lambda."):
    sx.play(sx.FadeOut(halving), duration=0.6, label="clear")
    sx.play(logv.to(1), duration=2.6, label="log scale")
    sx.play(sx.Write(log_law), sx.FadeIn(slope), duration=1.2, label="slope")
sx.wait(1.0, label="hold")

anim = sx.Anim("the-law", W, H, fps=30)
for s in anim.sounds:                                 # where each line falls on the timeline
    print(f"{s['start']:5.2f}–{s['end']:5.2f} s  {s['text']}")
anim.mp4(workers=8, bg=BG)                           # the draft voice is the video's audio track

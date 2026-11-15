import numpy as np
from splinx import draw as sx

# Half-life in about a minute: five scenes, one sentence per beat, a draft voice and burnt-in captions.
INK, MUTED, BLUE, ORANGE, SPENT = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#DCDAE6"
W, H = 640, 360
rng = np.random.default_rng(7)
decay_at = rng.exponential(1 / np.log(2), 100)          # in half-lives: the chance per unit time is ln 2
grid = [(58 + 20 * (k % 10), 82 + 19 * (k // 10)) for k in range(100)]
END = 4.0                                             # four half-lives
t = sx.Value(0.0)                                       # the clock, in half-lives
P = sx.Plot(352, 72, 248, 158, (0, 4), (0, 100))

# ---- the pieces, one drawing function each
title = lambda: sx.text("Half-life", W / 2, 160, 40, INK, anchor="center")
subtitle = lambda: sx.text("Why radioactive decay follows an exponential", W / 2, 196, 15, MUTED, anchor="center")

def nuclei():
    for (x, y), d in zip(grid, decay_at):
        col = BLUE if t() < d else ORANGE if t() < min(d + 0.15, END) else SPENT
        sx.circle(x, y, 7, fill=col, stroke=None)

heading = lambda: sx.text("100 unstable nuclei", 148, 52, 15, INK, anchor="center")
axes = lambda: P.frame(xt=[(k, f"${k}$") for k in range(5)], yt=[(0, "$0$"), (50, "$50$"), (100, "$100$")],
                       grid="y", size=10)
axis_names = lambda: (sx.text("time (half-lives)", 476, 266, 11, MUTED, anchor="center"),
                      sx.text("nuclei left", 352, 58, 11, MUTED))

def counted():
    ts = np.linspace(0, max(t(), 1e-3), 600)
    P.line(ts, (decay_at[:, None] > ts).sum(axis=0), col=BLUE, w=1.6)

tt = np.linspace(0, 4, 300)
law = sx.PlotLine(P, tt, 100 * 2.0 ** -tt, col=ORANGE, w=2)
equation = lambda: sx.tex(r"$N(t) = N_0\, e^{-\lambda t}$", 470, 104, 15, INK)
halves = lambda: [(P.line([k, k, 0], [0, 100 / 2 ** k, 100 / 2 ** k], col=MUTED, w=0.7, dash=[3, 2]),
                   P.text(f"$1/{2 ** k}$", k + 0.08, 100 / 2 ** k + 5, size=11, col=INK)) for k in (1, 2, 3)]
half_life = lambda: sx.tex(r"$t_{1/2} = \dfrac{\ln 2}{\lambda}$", 470, 144, 15, INK)
carbon = lambda: sx.text("Carbon-14", W / 2, 120, 26, INK, anchor="center")
carbon_value = lambda: sx.tex(r"$t_{1/2} \approx 5730$ years", W / 2, 165, 18, BLUE, anchor="center")
carbon_law = lambda: sx.tex(r"$N / N_0 = 2^{-t / t_{1/2}}$", W / 2, 215, 18, INK, anchor="center")

# ---- the scenes
sx.narrator(rate=170)
sx.slide("title")
with sx.voiceover(text="Radioactive decay looks random up close.") as d:
    sx.play(sx.FadeIn(title, shift=(0, 8)), duration=d, label="title")
with sx.voiceover(text="Taken together, it follows one of the simplest laws in physics.") as d:
    sx.play(sx.FadeIn(subtitle), duration=1.0, label="subtitle")

sx.slide("nuclei")
sx.play(sx.FadeOut(title), sx.FadeOut(subtitle), duration=0.6, label="clear")
with sx.voiceover(text="Here are a hundred unstable nuclei.") as d:
    sx.play(sx.FadeIn(heading), sx.FadeIn(nuclei, lag=0.4), duration=d, label="nuclei")
with sx.voiceover(text="Each one has the same small chance of decaying in every second, however old it is."):
    sx.play(sx.Indicate(nuclei), duration=1.4, label="same chance")

sx.slide("count")
with sx.voiceover(text="Watch them go, one at a time, at random, and count the ones that are left."):
    sx.play(sx.FadeIn(axes), sx.FadeIn(axis_names), duration=0.8, label="axes")
    sx.add(counted)
    sx.play(t.to(END), duration=7.0, ease="linear", label="decay")
with sx.voiceover(text="The count falls quickly at first, then more and more slowly, "
                       "because fewer nuclei remain to decay."):
    sx.wait(0.1, label="slowing")

sx.slide("law")
with sx.voiceover(text="A fixed chance per nucleus means the rate of decay is proportional to the number left."):
    sx.play(law, duration=2.5, label="exponential")
with sx.voiceover(text="That gives an exponential: N equals N zero, times e to the minus lambda t.") as d:
    sx.play(sx.Write(equation), duration=min(d, 2.0), label="equation")
with sx.voiceover(text="After one half-life half the nuclei remain, after two a quarter, after three an eighth."):
    sx.play(sx.FadeIn(halves, lag=0.5), duration=3.0, label="halvings")
with sx.voiceover(text="The half-life is the natural log of two, divided by lambda."):
    sx.play(sx.Write(half_life), duration=1.6, label="half-life")

sx.slide("carbon")
sx.play(*[sx.FadeOut(f) for f in (heading, nuclei, axes, axis_names, counted, law, equation, halves, half_life)],
        duration=0.8, label="clear")
with sx.voiceover(text="Carbon fourteen has a half-life of about five thousand seven hundred years."):
    sx.play(sx.FadeIn(carbon, shift=(0, 6)), sx.FadeIn(carbon_value), duration=1.2, label="carbon-14")
with sx.voiceover(text="That is why it can date wood and bone that are thousands of years old."):
    sx.play(sx.Write(carbon_law), duration=1.5, label="dating")
sx.wait(1.5, label="end")

anim = sx.Anim("half-life", W, H, fps=24, captions={"plate": INK})
print(f"{anim.duration:.1f} s, {len(anim.slides)} scenes, {len(anim.captions)} caption cues")
anim.srt()                                              # half-life.srt for the video platform
anim.mp4(workers=4)

import numpy as np
from splinx import draw as sx

# The same scene, narrated: each sentence wraps the animation it goes with, and the draft voice reads it.
INK, MUTED, BLUE, ORANGE, SPENT = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#DCDAE6"
rng = np.random.default_rng(7)
decay_at = rng.exponential(1 / np.log(2), 100)        # in half-lives: the chance per unit time is ln 2
grid = [(70 + 19 * (k % 10), 66 + 19 * (k // 10)) for k in range(100)]
END = 4.0                                             # four half-lives
t = sx.Value(0.0)                                     # the scene's clock, in half-lives

def nuclei():
    """Blue until a nucleus decays, orange for a moment as it does (until the clock stops), then spent."""
    for (x, y), d in zip(grid, decay_at):
        col = BLUE if t() < d else ORANGE if t() < min(d + 0.15, END) else SPENT
        sx.circle(x, y, 6.5, fill=col, stroke=None)

heading = lambda: sx.text("100 unstable nuclei", 155.5, 36, 15, INK, anchor="center")
count = lambda: sx.decimal(float((decay_at > t()).sum()), 330, 150, 28, digits=0, color=INK,
                           prefix=r"$N = $")
clock = lambda: sx.decimal(t(), 330, 178, 13, digits=1, color=MUTED, prefix=r"$t = $", suffix=r"$\ t_{1/2}$")

sx.narrator(rate=170)                                  # the draft voice: words a minute
sx.slide("nuclei")
with sx.voiceover(text="Here are a hundred unstable nuclei.") as d:
    sx.play(sx.FadeIn(heading, shift=(0, 6)), sx.FadeIn(nuclei, lag=0.4), duration=d, label="nuclei appear")
with sx.voiceover(text="Each one has the same small chance of decaying in every second, however old it is."):
    sx.play(sx.FadeIn(count), sx.FadeIn(clock), duration=0.8, label="counter")
with sx.voiceover(text="Watch them go, one at a time, at random.") as d:
    sx.play(t.to(END), duration=max(d, 6.0), ease="linear", label="decay")   # the decay sets the pace
sx.wait(0.8, label="hold")

anim = sx.Anim("decay-scene-narrated", 480, 270, fps=24)
for s in anim.sounds:                                  # where each line falls on the timeline
    print(f"{s['start']:5.2f}–{s['end']:5.2f} s  {s['text']}")
anim.mp4()                                             # the draft voice is the video's audio track

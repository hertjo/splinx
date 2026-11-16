import os
import numpy as np
from splinx import draw as sx

deck = os.path.abspath("fourier")
sx.deck.new(deck, title="Fourier series", palette="navy", theme="light", overwrite=True, slides=[])
pal = sx.deck.palette("navy", theme="light")
sx.deck.use(pal)

x = np.linspace(-np.pi, 2 * np.pi, 1500)
P = sx.Plot(34, 14, 400, 160, (-np.pi, 2 * np.pi), (-1.45, 1.45))
N = sx.Value(1.0)                         # the number of terms; animated, it passes through fractions

def partial_sum():
    """S_N with a fractional N: the last term fades in with its fractional part, so the curve morphs smoothly."""
    n = N()
    k = np.arange(1, int(np.ceil(n)) + 1)[:, None]
    weight = np.clip(n - (k - 1), 0, 1)
    y = 4 / np.pi * (weight * np.sin((2 * k - 1) * x) / (2 * k - 1)).sum(axis=0)
    return P.line(x, y, col=pal.main, w=1.8)

axes = lambda: P.frame(xt=[(-np.pi, r"$-\pi$"), (0, "$0$"), (np.pi, r"$\pi$"), (2 * np.pi, r"$2\pi$")],
                       yt=[(-1, "$-1$"), (0, "$0$"), (1, "$1$")], grid="y", size=10)
square = lambda: P.line(x, np.sign(np.sin(x)), col=pal.hair, w=2.6)
counter = lambda: sx.decimal(N(), float(P.X(4.7)), float(P.Y(0.42)), 12, digits=0, color=pal.main, prefix=r"$N = $")

sx.slide("one term")
sx.add(axes, square)
sx.play(sx.Create(sx.always_redraw(partial_sum)), sx.FadeIn(sx.always_redraw(counter)), duration=1.2,
        label="first harmonic")
for target, name in [(3, "three terms"), (9, "nine terms"), (25, "twenty-five terms")]:
    sx.slide(name)
    sx.play(N.to(target), duration=1.6 if target < 25 else 2.4, ease="linear", label=name)
    sx.wait(0.4)

anim = sx.Anim("fourier-terms", 450, 205, fps=24)
sx.deck.add_animation(deck, anim, "Adding one harmonic at a time")   # one click per sx.slide
sx.deck.build(deck, only="pdf")
anim.mp4()                                                            # the same animation as a video

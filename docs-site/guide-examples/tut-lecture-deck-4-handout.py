import glob
import os
import subprocess
import numpy as np
from PIL import Image
from splinx import draw as sx
from splinx.anim.export import contact_sheet

# The whole lecture in one script: the equations of step 1, the figure of step 2 and the animation of step 3.
deck = os.path.abspath("fourier")
pal = sx.deck.palette("navy", theme="light")
sx.deck.new(deck, title="Fourier series", subtitle="Building a square wave from sines",
            presenter="A. Researcher", event="Mathematical Methods, lecture 7", date="Autumn term",
            palette=pal, overwrite=True, slides=[
    {"title": "A periodic signal as a sum of sines",
     "body": r"""\begin{definition}[Fourier series]
A $2\pi$-periodic function $f$ is written as
\[ f(x) \sim \frac{a_0}{2} + \sum_{n=1}^{\infty} \bigl(a_n \cos nx + b_n \sin nx\bigr), \]
with coefficients
\[ a_n = \frac{1}{\pi}\int_{-\pi}^{\pi} f(x)\cos nx \,\mathrm{d}x, \qquad
   b_n = \frac{1}{\pi}\int_{-\pi}^{\pi} f(x)\sin nx \,\mathrm{d}x. \]
\end{definition}"""},
    {"title": "The square wave",
     "body": r"""For $f(x) = \operatorname{sign}(\sin x)$ every $a_n$ vanishes, and
\[ b_n = \frac{2}{\pi}\int_{0}^{\pi} \sin nx \,\mathrm{d}x = \frac{2\,(1 - \cos n\pi)}{n\pi}
       = \begin{cases} \dfrac{4}{n\pi} & n \text{ odd},\\[4pt] 0 & n \text{ even}. \end{cases} \]
\begin{theorem}[partial sums]
\[ S_N(x) = \frac{4}{\pi} \sum_{k=1}^{N} \frac{\sin\bigl((2k-1)\,x\bigr)}{2k-1} \;\longrightarrow\; f(x)
   \quad \text{for every } x \notin \pi\mathbb{Z}. \]
\end{theorem}"""},
])
sx.deck.use(pal)

x = np.linspace(-np.pi, 2 * np.pi, 1500)
P = sx.Plot(34, 14, 400, 160, (-np.pi, 2 * np.pi), (-1.45, 1.45))

def S(n):
    """The partial sum of the first n odd harmonics; a fractional n fades the last one in."""
    k = np.arange(1, int(np.ceil(n)) + 1)[:, None]
    return 4 / np.pi * (np.clip(n - (k - 1), 0, 1) * np.sin((2 * k - 1) * x) / (2 * k - 1)).sum(axis=0)

def axes():
    P.frame(xt=[(-np.pi, r"$-\pi$"), (0, "$0$"), (np.pi, r"$\pi$"), (2 * np.pi, r"$2\pi$")],
            yt=[(-1, "$-1$"), (0, "$0$"), (1, "$1$")], grid="y", size=10)
    P.line(x, np.sign(np.sin(x)), col=pal.hair, w=2.6)

# the figure, built up over four overlays of one frame
for stage, sums in enumerate([[], [(1, pal.accent)], [(1, pal.accent), (3, pal.main)],
                              [(1, pal.accent), (3, pal.main), (25, pal.title)]]):
    with sx.doc(f"square-{stage}", 450, 205, out=os.path.join(deck, "figs")):
        axes()
        for i, (n, col) in enumerate(sums):
            last = i == len(sums) - 1
            P.line(x, S(n), col=col if last else pal.hair, w=1.6 if last else 0.9)
        if sums:
            P.text(f"$S_{{{sums[-1][0]}}}(x)$", 4.7, 0.42, size=12, col=sums[-1][1], bg="#FFFFFF")
        if stage == 3:
            peak = float(S(25)[(x > 0) & (x < 0.3)].max())
            sx.arrow((float(P.X(-0.3)), float(P.Y(0.85))), (float(P.X(0.0)), float(P.Y(peak))), col=pal.ink, w=0.7)
            P.text(r"overshoot $\approx 9\%$", -0.38, 0.72, size=10, col=pal.ink, anchor="right")
pics = "\n".join(rf"\only<{s + 1}|handout:{int(s == 3)}>{{\includegraphics[width=0.9\linewidth]{{figs/square-{s}}}}}"
                 for s in range(4))
sx.deck.add_frame(deck, "Partial sums approach the square wave", r"\centering" + "\n" + pics)

# the animated slide
N = sx.Value(1.0)
sx.slide("one term")
sx.add(axes)
sx.play(sx.Create(sx.always_redraw(lambda: P.line(x, S(N()), col=pal.main, w=1.8))),
        sx.FadeIn(sx.always_redraw(lambda: sx.decimal(N(), float(P.X(4.7)), float(P.Y(0.42)), 12, digits=0,
                                                       color=pal.main, prefix=r"$N = $"))), duration=1.2)
for target, name in [(3, "three terms"), (9, "nine terms"), (25, "twenty-five terms")]:
    sx.slide(name)
    sx.play(N.to(target), duration=1.6 if target < 25 else 2.4, ease="linear", label=name)
    sx.wait(0.4)
sx.deck.add_animation(deck, sx.Anim("fourier-terms", 450, 205, fps=24), "Adding one harmonic at a time")

sx.deck.add_frame(deck, "What to remember", [
    r"Odd harmonics only: $b_n = 4/(n\pi)$ for odd $n$.",
    r"Pointwise convergence away from the jumps, at a rate of order $1/N$.",
    r"Near a jump the partial sums overshoot by about $9\%$ of the jump, for every $N$ (Gibbs)."])

out = sx.deck.build(deck, only=["pdf", "handout"])   # the talk, and one page per frame to hand out
subprocess.run(["pdftoppm", "-r", "72", "-png", out["handout"], "handout"], check=True)
pages = [Image.open(p) for p in sorted(glob.glob("handout-*.png"))]
contact_sheet(pages, cols=3).save("handout-sheet.pdf", resolution=150)

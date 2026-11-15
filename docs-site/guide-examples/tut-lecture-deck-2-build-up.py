import glob
import os
import subprocess
import numpy as np
from PIL import Image
from splinx import draw as sx
from splinx.anim.export import contact_sheet

deck = os.path.abspath("fourier")
sx.deck.new(deck, title="Fourier series", palette="navy", theme="light", overwrite=True, slides=[])
pal = sx.deck.palette("navy", theme="light")
sx.deck.use(pal)                          # figures in the deck's ink and colours

x = np.linspace(-np.pi, 2 * np.pi, 1500)
square = np.sign(np.sin(x))

def S(N):
    """The partial sum with the first N odd harmonics."""
    k = np.arange(1, N + 1)[:, None]
    return 4 / np.pi * (np.sin((2 * k - 1) * x) / (2 * k - 1)).sum(axis=0)

TICKS = [(-np.pi, r"$-\pi$"), (0, "$0$"), (np.pi, r"$\pi$"), (2 * np.pi, r"$2\pi$")]

def figure(stage):
    """One stage of the figure; every stage has the same canvas, so the slides do not jump."""
    P = sx.Plot(34, 14, 400, 160, (-np.pi, 2 * np.pi), (-1.45, 1.45))
    P.frame(xt=TICKS, yt=[(-1, "$-1$"), (0, "$0$"), (1, "$1$")], grid="y", size=10)
    P.line(x, square, col=pal.hair, w=2.6)
    sums = [(1, pal.accent), (3, pal.main), (25, pal.title)][:stage]
    for i, (N, col) in enumerate(sums):
        latest = i == len(sums) - 1
        P.line(x, S(N), col=col if latest else pal.hair, w=1.6 if latest else 0.9)
    if stage:
        N, col = sums[-1]
        P.text(f"$S_{{{N}}}(x)$", 4.7, 0.42, size=12, col=col, bg="#FFFFFF")
    if stage == 3:                       # the Gibbs overshoot, next to the jump at 0
        peak = float(S(25)[(x > 0) & (x < 0.3)].max())
        sx.arrow((float(P.X(-0.3)), float(P.Y(0.85))), (float(P.X(0.0)), float(P.Y(peak))), col=pal.ink, w=0.7)
        P.text(r"overshoot $\approx 9\%$", -0.38, 0.72, size=10, col=pal.ink, anchor="right")

for stage in range(4):
    with sx.doc(f"square-{stage}", 450, 205, out=os.path.join(deck, "figs")):
        figure(stage)

# one frame, four overlays: each click shows the next stage in the same place; the handout keeps the last
pics = "\n".join(rf"\only<{s + 1}|handout:{int(s == 3)}>{{\includegraphics[width=0.9\linewidth]{{figs/square-{s}}}}}"
                 for s in range(4))
sx.deck.add_frame(deck, "Partial sums approach the square wave", r"\centering" + "\n" + pics)
pdf = sx.deck.build(deck, only="pdf")["pdf"]

subprocess.run(["pdftoppm", "-r", "72", "-f", "2", "-png", pdf, "page"], check=True)   # the frame's four pages
pages = [Image.open(p) for p in sorted(glob.glob("page-*.png"))]
contact_sheet(pages, cols=2).save("build-up.pdf", resolution=150)

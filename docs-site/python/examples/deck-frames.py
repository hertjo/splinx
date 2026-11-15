# Examples for splinx.deck.frames: frames for a deck made by sx.deck.new, in the template's own look.

# %% frame_tex
from splinx import draw as sx
from splinx.deck.frames import frame_tex
import splinx.cs as cs

# the LaTeX of one frame: bullet points beside an animation rendered with Anim.beamer, in two columns
tex = frame_tex("Why it works", body=["the loss is a regression", "no simulation in training"],
                anim_tex=r"\input{figs/paths-slides}")
with sx.doc("deck-frames-frame-tex", 470, 230):
    cs.code(tex.rstrip(), 16, 16, 7.5, language="plain")

# %% add_frame
import subprocess
import numpy as np
from PIL import Image
from splinx import draw as sx

sx.deck.new("talk", title="Waves", palette="navy", slides=["Overview"], handout=False, web=False)

# a figure for the frame, drawn into the deck's figs/ folder
x = np.linspace(0, 4 * np.pi, 300)
with sx.doc("wave", 240, 150, out="talk/figs"):
    P = sx.Plot(10, 10, 220, 130, (0, 4 * np.pi), (-1.2, 1.2))
    P.line(x, np.sin(x), col="#1D4F91", w=2)
    P.line(x, np.sin(x - 0.8), col="#5B8DB8", w=2, dash=[4, 3])

# body: a list of bullet points (plain text), or a string with LaTeX as here
sx.deck.add_frame("talk", "A travelling wave", section="Waves",
                  body=r"""$u(x, t) = \sin(x - ct)$ keeps its shape and moves at speed $c$.

  \centering\includegraphics[width=0.6\linewidth]{figs/wave.pdf}""")
pdf = sx.deck.build("talk", only="pdf", quiet=True)["pdf"]


def page(pdf, n, dpi=100):                        # page n of a PDF as pixels
    subprocess.run(["pdftoppm", "-r", str(dpi), "-png", "-singlefile", "-f", str(n), "-l", str(n), pdf, "page"],
                   check=True)
    return np.asarray(Image.open("page.png").convert("RGB"))


n = int(subprocess.run(["pdfinfo", pdf], capture_output=True, text=True).stdout.split("Pages:")[1].split()[0])
with sx.doc("deck-frames-add-frame", 360, 210):
    sx.image(page(pdf, n), 20, 20, 320, 180, smooth=True)          # the new frame is the last page
    sx.rect(20, 20, 320, 180, stroke="#D9D6E0", width=0.6)

# %% add_animation
import subprocess
import numpy as np
from PIL import Image
from splinx import draw as sx

sx.deck.new("talk", title="Curves", palette="teal", slides=["Overview"], handout=False, web=False)
p = sx.deck.use("talk/palette.json").palette       # draw in the deck's colours
sx.QUIET = True

# a two-slide animation: each sx.slide is one click in the PDF
t = np.linspace(0, 2 * np.pi, 160)
sx.background(p.bg)
sx.slide("circle")
sx.play(sx.Create(lambda: sx.poly(np.c_[160 + 70 * np.cos(t), 100 + 70 * np.sin(t)], stroke=p.main, width=3)),
        duration=1)
sx.slide("rose")
sx.play(sx.Create(lambda: sx.poly(np.c_[160 + 70 * np.cos(3 * t) * np.cos(t), 100 + 70 * np.cos(3 * t) * np.sin(t)],
                                  stroke=p.accent, width=3)), duration=1)
r = sx.deck.add_animation("talk", sx.Anim("curves", 320, 200, fps=6), slide_title="Two curves")
pdf = sx.deck.build("talk", only="pdf", quiet=True)["pdf"]


def page(pdf, n, dpi=100):                        # page n of a PDF as pixels
    subprocess.run(["pdftoppm", "-r", str(dpi), "-png", "-singlefile", "-f", str(n), "-l", str(n), pdf, "page"],
                   check=True)
    return np.asarray(Image.open("page.png").convert("RGB"))


with sx.doc("deck-frames-add-animation", 560, 200):
    for k in range(2):                            # the frame's two clicks: pages 3 and 4
        sx.image(page(pdf, 3 + k), 20 + k * 270, 20, 250, 141, smooth=True)
        sx.rect(20 + k * 270, 20, 250, 141, stroke="#D9D6E0", width=0.6)
        sx.text(f"click {k + 1}", 145 + k * 270, 178, 9, anchor="center", color="#6B6878")
    sx.text(f"{r['frames']} frames rendered to figs/{r['base']}-*.pdf", 280, 196, 8, anchor="center",
            color="#6B6878")

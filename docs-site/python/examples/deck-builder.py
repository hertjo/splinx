# Examples for splinx.deck.builder: the PDF, the handout, the web deck and its offline HTML of a deck.

# %% build
import os
import subprocess
import numpy as np
from PIL import Image
from splinx import draw as sx

sx.deck.new("talk", title="Random walks", presenter="A. Author", palette="crimson",
            slides=[{"title": "A walk on the integers", "body": ["each step is +1 or -1", "after n steps: spread of order sqrt(n)"]}])
out = sx.deck.build("talk", only=["pdf", "web"], video_height=360, quiet=True)   # talk/build/…


def page(pdf, n, dpi=100):                        # page n of a PDF as pixels
    subprocess.run(["pdftoppm", "-r", str(dpi), "-png", "-singlefile", "-f", str(n), "-l", str(n), pdf, "page"],
                   check=True)
    return np.asarray(Image.open("page.png").convert("RGB"))


with sx.doc("deck-builder-build", 560, 250):
    for k in range(2):                            # the PDF's two pages
        sx.image(page(out["pdf"], k + 1), 20 + k * 270, 20, 250, 141, smooth=True)
        sx.rect(20 + k * 270, 20, 250, 141, stroke="#D9D6E0", width=0.6)
    for i, key in enumerate(("pdf", "html", "web")):  # what the build wrote
        sx.text(key, 20, 186 + i * 18, 10, weight="bold")
        sx.text(os.path.relpath(out[key]), 60, 186 + i * 18, 9, color="#3B3950")
    sx.text("web/:", 300, 186, 9, color="#6B6878")
    for i, f in enumerate(sorted(os.listdir(out["web"]))):
        sx.text(f, 340 + (i // 3) * 100, 186 + (i % 3) * 16, 9, color="#6B6878")

# %% main
import subprocess
import numpy as np
from PIL import Image
from splinx import draw as sx
from splinx.deck.builder import main

sx.deck.new("talk", title="Spectral graph theory", presenter="A. Author", palette="slate",
            slides=[{"title": "Eigenvalues", "body": ["the Laplacian L = D - A", "its second eigenvalue measures connectivity"]}],
            handout=False, web=False)
main(["talk", "--only", "pdf", "--quiet"])        # as: python -m splinx deck build talk --only pdf --quiet


def page(pdf, n, dpi=100):                        # page n of a PDF as pixels
    subprocess.run(["pdftoppm", "-r", str(dpi), "-png", "-singlefile", "-f", str(n), "-l", str(n), pdf, "page"],
                   check=True)
    return np.asarray(Image.open("page.png").convert("RGB"))


with sx.doc("deck-builder-main", 560, 180):
    for k in range(2):
        sx.image(page("talk/build/spectral-graph-theory.pdf", k + 1), 20 + k * 270, 20, 250, 141, smooth=True)

# %% variant
import subprocess
import numpy as np
from PIL import Image
from splinx import draw as sx
from splinx.deck.builder import variant
import splinx.cs as cs

# a frame that reveals three points one click at a time
sx.deck.new("talk", title="Overlays", palette="forest", handout=False, web=False,
            slides=[{"title": "Three steps", "body": r"""\begin{itemize}
    \item<1-> guess a solution
    \item<2-> check it
    \item<3-> improve it
  \end{itemize}"""}])
name = variant("talk", "main.tex", "handout")    # talk/main-handout.tex: Beamer's handout option
out = sx.deck.build("talk", only=["pdf", "handout"], quiet=True)


def page(pdf, n, dpi=80):                         # page n of a PDF as pixels
    subprocess.run(["pdftoppm", "-r", str(dpi), "-png", "-singlefile", "-f", str(n), "-l", str(n), pdf, "page"],
                   check=True)
    return np.asarray(Image.open("page.png").convert("RGB"))


first = lambda f: open(f).readline().strip()      # noqa: E731
with sx.doc("deck-builder-variant", 560, 280):
    cs.code(f"main.tex:  {first('talk/main.tex')}\n{name}:  {first('talk/' + name)}", 20, 16, 7.5,
            language="plain", numbers=False)
    sx.text("PDF: one page per click", 20, 76, 9, color="#6B6878")
    for k in range(3):
        sx.image(page(out["pdf"], k + 2), 20 + k * 180, 84, 165, 93, smooth=True)
        sx.rect(20 + k * 180, 84, 165, 93, stroke="#D9D6E0", width=0.6)
    sx.text("handout: one page per frame", 20, 196, 9, color="#6B6878")
    sx.image(page(out["handout"], 2), 20, 204, 120, 68, smooth=True)
    sx.rect(20, 204, 120, 68, stroke="#D9D6E0", width=0.6)

# %% animate_pdf
import os
import subprocess
import tempfile
import numpy as np
import pikepdf
from PIL import Image
from splinx import draw as sx
from splinx.deck.builder import animate_pdf

deck = os.path.join(tempfile.mkdtemp(), "talk")
sx.deck.new(deck, title="Growth", palette="ember", slides=["Overview"], handout=False, web=False)
p = sx.deck.use(f"{deck}/palette.json").palette
sx.QUIET = True
sx.background(p.bg)
sx.slide("grow")
sx.play(sx.Create(lambda: [sx.rect(40 + 50 * i, 170 - 30 * (i + 1), 36, 30 * (i + 1), fill=p.main, stroke=None)
                           for i in range(5)], lag=0.5), duration=1.5)
sx.deck.add_animation(deck, sx.Anim("bars", 320, 200, fps=6), slide_title="Five bars")
sx.deck.build(deck, only="web", video_height=240, offline=False, quiet=True)   # main-web.pdf: every frame a page

# the PDF that plays: the animation's middle pages get a display time of 1/fps
info = animate_pdf(f"{deck}/main-web.pdf", f"{deck}/main-web.pagemap", f"{deck}/main-web.anim", "animated.pdf")
pages = pikepdf.open("animated.pdf").pages
dur = [float(pg.obj.get("/Dur", 0)) for pg in pages]


def page(pdf, n, dpi=40):                         # page n of a PDF as pixels
    subprocess.run(["pdftoppm", "-r", str(dpi), "-png", "-singlefile", "-f", str(n), "-l", str(n), pdf, "page"],
                   check=True)
    return np.asarray(Image.open("page.png").convert("RGB"))


shown = list(range(3, len(pages) + 1, 2))
with sx.doc("deck-builder-animate-pdf", 560, 120):
    for i, n in enumerate(shown):
        x = 14 + i * (532 / len(shown))
        w = 532 / len(shown) - 6
        sx.image(page("animated.pdf", n), x, 14, w, w * 9 / 16, smooth=True)
        sx.rect(x, 14, w, w * 9 / 16, stroke="#D9D6E0", width=0.5)
        sx.text(f"p. {n}", x + w / 2, 30 + w * 9 / 16, 7, anchor="center")
        label = f"{dur[n - 1]:.2f} s" if dur[n - 1] else ("click" if n == 3 else "holds")
        sx.text(label, x + w / 2, 42 + w * 9 / 16, 7, anchor="center", color="#6B6878")
    sx.text(f"{info['timed']} of {info['pages']} pages timed", 280, 112, 8, anchor="center", color="#6B6878")

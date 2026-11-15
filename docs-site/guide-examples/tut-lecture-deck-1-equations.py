import glob
import os
import subprocess
from PIL import Image
from splinx import draw as sx
from splinx.anim.export import contact_sheet

# A 20-minute lecture on Fourier series. The deck is a folder made from the lecture template; its frames are
# LaTeX, so equations, definitions and theorems are typeset by LaTeX itself.
deck = os.path.abspath("fourier")
sx.deck.new(deck, title="Fourier series", subtitle="Building a square wave from sines",
            presenter="A. Researcher", event="Mathematical Methods, lecture 7", date="Autumn term",
            palette="navy", theme="light", overwrite=True, slides=[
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
pdf = sx.deck.build(deck, only="pdf")["pdf"]

# the pages side by side in one sheet, to look the deck over
subprocess.run(["pdftoppm", "-r", "64", "-png", pdf, "page"], check=True)
pages = [Image.open(p) for p in sorted(glob.glob("page-*.png"))]
contact_sheet(pages, cols=3).save("deck-sheet.pdf", resolution=150)

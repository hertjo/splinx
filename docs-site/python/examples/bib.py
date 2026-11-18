# Examples for splinx.bib. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% bibliography
from splinx import draw as sx

REFS = r"""
@article{ho2020, author = {Ho, Jonathan and Jain, Ajay and Abbeel, Pieter}, title = {Denoising Diffusion Probabilistic
  Models}, journal = {Advances in Neural Information Processing Systems}, volume = {33}, pages = {6840--6851}, year = {2020}}
@article{song2021, author = {Song, Yang and Sohl-Dickstein, Jascha and Kingma, Diederik P. and Kumar, Abhishek and
  Ermon, Stefano and Poole, Ben}, title = {Score-Based Generative Modeling through Stochastic Differential Equations},
  journal = {International Conference on Learning Representations}, year = {2021}}
"""
with sx.doc("bib-bibliography", 360, 150):
    keys = sx.bibliography(REFS, style="apa")         # a .bib file path works the same way
    sx.text(f"Diffusion models {sx.cite('ho2020')} learn to denoise.", 20, 40, 11)
    sx.text(f"keys: {', '.join(keys)}", 20, 62, 9, color="#6C6A8E")
    sx.references(20, 80, 320, size=8)

# %% cite
from splinx import draw as sx

REFS = r"""
@book{strang2016, author = {Strang, Gilbert}, title = {Introduction to Linear Algebra}, publisher = {Wellesley-Cambridge
  Press}, edition = {5}, year = {2016}}
@book{axler2015, author = {Axler, Sheldon}, title = {Linear Algebra Done Right}, publisher = {Springer}, edition = {3},
  year = {2015}}
"""
with sx.doc("bib-cite", 340, 120):
    sx.bibliography(REFS, style="numeric")
    marker = sx.cite("strang2016", "axler2015")      # "{cite:strang2016,axler2015}"
    sx.text(f"Eigenvalues {sx.cite('axler2015')} and the SVD {marker}.", 20, 40, 12)
    sx.tex(r"$A = U \Sigma V^\top$ " + sx.cite("strang2016"), 20, 75, 12)
    sx.text("the marker holds the keys: " + marker[len("{cite:"):-1], 20, 105, 8, color="#6C6A8E")

# %% references
from splinx import draw as sx

REFS = r"""
@article{watson2023, author = {Watson, Joseph L. and others}, title = {De novo design of protein structure and function
  with {RFdiffusion}}, journal = {Nature}, volume = {620}, pages = {1089--1100}, year = {2023}}
@article{jumper2021, author = {Jumper, John and others}, title = {Highly accurate protein structure prediction with
  {AlphaFold}}, journal = {Nature}, volume = {596}, pages = {583--589}, year = {2021}}
"""
with sx.doc("bib-references", 380, 150):
    sx.bibliography(REFS, style="nature")             # superscript numbers
    sx.text(f"Structure prediction{sx.cite('jumper2021')} and design{sx.cite('watson2023')}.", 20, 35, 11)
    sx.line(20, 52, 360, 52, color="#C9CCD8", width=0.6)
    sx.references(20, 62, 340, size=8)                # a live reference list: the works cited, in order

# %% citations
from splinx import draw as sx

REFS = r"""
@misc{a, author = {Ada, A.}, title = {First}, year = {2019}}
@misc{b, author = {Bose, B.}, title = {Second}, year = {2020}}
@misc{c, author = {Chen, C.}, title = {Third}, year = {2021}}
"""
with sx.doc("bib-citations", 320, 100):
    sx.bibliography(REFS)
    sx.text(f"Later work {sx.cite('c')} builds on {sx.cite('a')}.", 20, 40, 12)
    order = sx.citations()                          # first-cited first: ['c', 'a']
    sx.text(f"cited so far: {order}", 20, 75, 10, color="#6C6A8E")

# %% resolve
from splinx import draw as sx
from splinx import bib

bib.bibliography("@misc{k, author = {Knuth, D.}, title = {Literate Programming}, year = {1984}}\n", style="nature")
pieces = bib.resolve(f"as shown before{bib.cite('k')}")   # [(text, raised), …]
with sx.doc("bib-resolve", 320, 110):
    for i, (t, raised) in enumerate(pieces):
        sx.text(f"{t!r}  raised={raised}", 20, 35 + 20 * i, 11, font="Menlo")
    sx.text("the pieces sx.text sets, the label raised", 20, 95, 9, color="#6C6A8E")

# %% tex_resolve
from splinx import draw as sx
from splinx import bib

bib.bibliography("@misc{k, author = {Knuth, D.}, title = {The TeXbook}, year = {1984}}\n", style="numeric")
src = r"$\int_0^1 f\,dx$ " + bib.cite("k")
latex = bib.tex_resolve(src)                         # the marker as LaTeX text
with sx.doc("bib-tex-resolve", 320, 100):
    sx.text(latex, 20, 35, 10, font="Menlo")
    sx.tex(latex, 20, 75, 14)

# %% reset
from splinx import draw as sx
from splinx import bib

bib.bibliography("@misc{x, title = {X}, year = {2000}}\n@misc{y, title = {Y}, year = {2001}}\n")
with sx.doc("bib-reset", 320, 100):
    sx.text(f"first figure: y {sx.cite('y')}, x {sx.cite('x')}", 20, 35, 12)
    bib.reset()                                      # numbering starts again, as for the next figure
    sx.text(f"next figure: x {sx.cite('x')}, y {sx.cite('y')}", 20, 70, 12)

# Examples for splinx.tex. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% render
import numpy as np
from splinx import draw as sx
from splinx.tex import render, xform

t = render(r"$e^{i\pi} + 1 = 0$", 10.0)          # one path per glyph, in pt at size 10
k = 4.0                                           # draw it 4× larger, each glyph in its own colour
colors = ["#3B5BDB", "#E8862A", "#2E9E5B", "#C0392B", "#7A3EB1", "#16143C", "#1EAAF3"]
with sx.doc("tex-render", 280, 110):
    for i, (d, _) in enumerate(t["paths"]):
        sx.session().queue("path.create", d=xform(d, k, 0, 0, k, 40, 30), closed=True,
                           appearance={"fill": colors[i % len(colors)], "stroke": None})
    sx.text(f"{len(t['paths'])} glyphs, {t['width']:.1f} × {t['height']:.1f} pt at size 10", 140, 95, 9,
            anchor="center", color="#6C6A8E")

# %% xform
from splinx import draw as sx
from splinx.tex import render, xform

t = render(r"$\sum_n a_n$", 10.0)
d = " ".join(p for p, _ in t["paths"])
with sx.doc("tex-xform", 420, 110):
    for i, (a, b, c, dd) in enumerate(((3, 0, 0, 3), (3, 0, -0.6, 3), (3, 0.5, 0, 3))):   # plain, slanted, sheared
        sx.session().queue("path.create", d=xform(d, a, b, c, dd, 20 + 135 * i + (20 if c else 0), 30), closed=True,
                           appearance={"fill": "#3B5BDB", "stroke": None})

# %% escape
from splinx import draw as sx
from splinx.tex import escape

raw = r"\text{50% off, item #3}"
with sx.doc("tex-escape", 320, 110):
    sx.text("source: " + raw, 20, 30, 10, color="#6C6A8E")
    sx.text("escape(): " + escape(raw), 20, 50, 10, color="#6C6A8E")
    sx.tex(escape(raw), 20, 88, 16)              # without escaping, % would cut the label off

# %% LatexError
from splinx import draw as sx
from splinx.tex import LatexError, render

try:
    render(r"$\frac{1}{$")                        # an unbalanced brace
    msg = "typeset"
except LatexError as e:
    msg = str(e)
with sx.doc("tex-latex-error", 340, 100):
    sx.rect(10, 20, 320, 60, radius=6, fill="#FDECEA", stroke="#C0392B", width=0.8)
    sx.text("LatexError", 22, 42, 11, color="#C0392B", weight="semibold")
    sx.text(msg, 22, 62, 8, maxw=296)

# %% set_preamble
from splinx import draw as sx
from splinx.tex import PREAMBLE, set_preamble

macros = r"\newcommand{\R}{\mathbb{R}}\newcommand{\norm}[1]{\lVert #1 \rVert}" + "\n"
set_preamble(PREAMBLE.replace(r"\begin{document}", macros + r"\begin{document}"))
with sx.doc("tex-set-preamble", 320, 90):
    sx.tex(r"$\norm{x}^2 = \sum_i x_i^2, \quad x \in \R^n$", 160, 50, 18, anchor="center")

# %% tag_parts
from splinx import draw as sx
from splinx.tex import tag_parts

src = r"$a^2 + b^2 = c^2$"
tagged = tag_parts(src, [("a^2", "leg"), ("c^2", "hyp")])
with sx.doc("tex-tag-parts", 340, 140):
    sx.text(tagged, 20, 30, 8, color="#6C6A8E", maxw=300)
    eq = lambda: sx.tex(tagged, 170, 85, 26, anchor="center")
    eq()
    sx.surround(sx.part(eq, "hyp"), pad=3, color="#E8862A")
    sx.surround(sx.part(eq, "leg"), pad=3)    # lint-ok: highlights drawn around tagged parts of the label

# %% strip_morphid
from splinx import draw as sx
from splinx.tex import strip_morphid

src = r"$\morphid{lhs}{x^2} \morphid{op}{= 4}$"
with sx.doc("tex-strip-morphid", 320, 100):
    sx.text(src, 20, 30, 9, color="#6C6A8E")
    sx.text(strip_morphid(src), 20, 50, 9, color="#3B5BDB")
    sx.tex(strip_morphid(src), 20, 85, 18)

# Examples for splinx.annotate. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Brace
from splinx import draw as sx
from splinx.annotate import Brace

eq = lambda: sx.tex(r"$a^2 + b^2 = c^2$", 160, 60, 26, anchor="center", colors={"a^2 + b^2": "#3B5BDB"})
with sx.doc("annotate-brace-class", 320, 150):
    eq()
    B = Brace(sx.part(eq, "a^2 + b^2"), "bottom", label=r"\text{legs}", color="#3B5BDB")
    B()                                              # brace and label
    top = Brace(eq, "top", text="Pythagoras", style="line", color="#6C6A8E")
    top.brace(); top.label()                         # the two parts, drawn separately

# %% BraceBetweenPoints
from splinx import draw as sx
from splinx.annotate import BraceBetweenPoints

with sx.doc("annotate-brace-points", 320, 180):
    a, b, c = (40, 150), (260, 150), (40, 40)
    sx.poly([a, b, c], closed=True, fill="#DDEFFA", stroke="#3B5BDB")
    BraceBetweenPoints(a, b, label="$4$")()                          # under the base
    BraceBetweenPoints(c, a, label="$3$", direction=(-1, 0))()       # left of the height
    BraceBetweenPoints(b, c, label="$5$", direction=(1, -1))()       # along the slanted side

# %% brace
from splinx import draw as sx

with sx.doc("annotate-brace", 320, 140):
    bars = lambda: [sx.rect(40 + 30 * i, 40, 22, 40, fill="#3B5BDB", stroke=None) for i in range(5)]
    bars()
    sx.brace(bars, "bottom", r"$n = 5$")
    sx.brace((225, 40, 310, 80), "left", text="a box", gap=4)
    sx.rect(225, 40, 85, 40, fill="#DDEFFA", stroke="#3B5BDB")

# %% surround
from splinx import draw as sx

eq = lambda: sx.tex(r"$E = mc^2$", 160, 70, 26, anchor="center", colors={"mc^2": "#16143C"})
with sx.doc("annotate-surround", 320, 130):
    eq()
    sx.surround(sx.part(eq, "mc^2"), pad=4)           # lint-ok: a highlight drawn around part of the label
    sx.surround(eq, pad=12, color="#9AA0B5", width=0.8, radius=8)

# %% part
from splinx import draw as sx

eq = lambda: sx.tex(r"$\int_a^b f'(x)\,dx = f(b) - f(a)$", 160, 70, 22, anchor="center",
                    colors={"f(b)": "#3B5BDB", "f(a)": "#E8862A"})
with sx.doc("annotate-part", 320, 130):
    eq()
    fb = sx.part(eq, "f(b)")                         # the glyphs of one tagged part, as a Drawing
    x0, y0, x1, y1 = fb.bbox()
    sx.rect(x0 - 2, y0 - 2, x1 - x0 + 4, y1 - y0 + 4, fill=None, stroke="#3B5BDB", width=0.8)
    # lint-ok: the outline around the measured part sits on the equation on purpose
    sx.text(f"part 'f(b)': {x1 - x0:.1f} × {y1 - y0:.1f} pt", 160, 115, 9, anchor="center", color="#6C6A8E")

# %% bbox
from splinx import draw as sx
from splinx.annotate import bbox

shape = lambda: sx.poly([(60, 90), (120, 30), (190, 70), (260, 40), (230, 110)], closed=True, fill="#DDEFFA",
                        stroke="#3B5BDB")
with sx.doc("annotate-bbox", 320, 150):
    shape()
    x0, y0, x1, y1 = bbox(shape)                     # measured, nothing drawn
    sx.rect(x0, y0, x1 - x0, y1 - y0, fill=None, stroke="#E8862A", dash=[4, 3])
    sx.text(f"({x0:.0f}, {y0:.0f}) to ({x1:.0f}, {y1:.0f})", 160, 135, 9, anchor="center", color="#6C6A8E")

# %% underline
from splinx import draw as sx

eq = lambda: sx.tex(r"$\nabla \cdot \mathbf{E} = \rho / \varepsilon_0$", 160, 60, 22, anchor="center")
with sx.doc("annotate-underline", 320, 110):
    eq()
    sx.underline(eq, gap=6)

# %% cross
from splinx import draw as sx

with sx.doc("annotate-cross", 320, 110):
    wrong = lambda: sx.tex(r"$(a+b)^2 = a^2 + b^2$", 30, 60, 18)
    wrong()
    sx.cross(wrong)                                  # lint-ok: striking the label out is the point
    sx.tex(r"$a^2 + 2ab + b^2$", 195, 60, 16, color="#2E9E5B")

# %% backdrop
import numpy as np
from splinx import draw as sx

with sx.doc("annotate-backdrop", 320, 150):
    x = np.linspace(10, 310, 300)
    for k in range(8):
        sx.poly(np.c_[x, 75 + 50 * np.sin(x / 20 + k)], stroke="#3B5BDB", width=0.8)
    label = lambda: sx.tex(r"$y = \sin(x/20 + k)$", 160, 80, 18, anchor="center")
    sx.backdrop(label, pad=5)                        # first, so it sits behind the label
    # lint-ok: the curves run under the backdrop, which hides them behind the label
    label()

# %% link
from splinx import draw as sx

eq = lambda: sx.tex(r"$A = \pi r^2$", 70, 110, 24, colors={"r": "#16143C"})
radius = lambda: sx.line(230, 70, 280, 70, color="#16143C", width=1.5)
with sx.doc("annotate-link", 340, 150):
    sx.circle(230, 70, 50, fill="#F5F5FA", stroke="#9AA0B5")
    radius()
    eq()
    sx.link(eq, "r", radius, color="#1EAAF3")       # the term and the segment it names, lit together
    # lint-ok: the connector starts at the linked term, inside the equation's box

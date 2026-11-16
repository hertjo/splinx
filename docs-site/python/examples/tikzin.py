# Examples for splinx.tikzin. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% tikz
from splinx import draw as sx

# a TikZ figure placed as editable paths; plain labels come in as type, maths as live equations
code = r"""\begin{tikzpicture}[>=stealth]
\draw[->] (-0.2,0) -- (4.2,0) node[right] {$t$};
\draw[->] (0,-0.2) -- (0,2.2) node[above] {$N$};
\draw[thick, blue, domain=0:4, samples=80] plot (\x, {2*exp(-0.7*\x)});
\fill[orange] (0.99,1) circle (1.5pt) node[above right] {$N_0/2$};
\end{tikzpicture}"""
with sx.doc("tikzin-tikz", 260, 160):
    sx.tikz(code, 20, 15)

# %% tikz_examples
from splinx import draw as sx
from splinx.tikzin import tikz_examples

# the starting points of the Import TikZ dialog, one of them placed at a fixed width
examples = tikz_examples()
with sx.doc("tikzin-tikz_examples", 340, 250):
    sx.text(", ".join(sorted(examples)), 170, 16, 9, "#6B6F86", anchor="center")
    sx.tikz(examples["tikzcd"], 80, 34, w=180)

# %% TikzFigure
from splinx import draw as sx

# a placed figure keeps its code: setting .code compiles it again in place (one undo step)
with sx.doc("tikzin-TikzFigure", 260, 120):
    fig = sx.tikz(r"\draw[thick, blue] (0,0) rectangle (2,1) node[midway] {before};", 20, 20)
    fig.code = r"\draw[thick, orange, rounded corners] (0,0) rectangle (3,1) node[midway] {after};"

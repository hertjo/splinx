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

# %% export_tikz
import tempfile
from splinx import draw as sx
from splinx.tikzin import export_tikz

# a small figure, written out as TikZ code (cm, y up); the code is then placed back with sx.tikz
with sx.doc("tikzin-source", 160, 110, out=tempfile.mkdtemp()):
    sx.rect(20, 20, 80, 60, fill="#DDEFFA", stroke="#3B5BDB", width=1.5)
    sx.circle(100, 80, 14, fill="#E8862A", stroke=None)
    sx.line(20, 104, 140, 104, stroke="#16143C", width=1, dash=[4, 3])
    code = export_tikz(standalone=False)["text"]           # {text, bytes, warnings}
body = [ln for ln in code.splitlines() if ln.strip() and not ln.startswith("%")]
with sx.doc("tikzin-export_tikz", 620, 160 + 13 * len(body)):
    sx.tikz(code, 20, 20)                                   # the exported code, read back
    for k, ln in enumerate(body):
        sx.text(ln, 20, 160 + 13 * k, 8, "#16143C", font="JetBrains Mono")

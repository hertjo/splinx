from splinx import draw as sx

# A small neural network drawn in TikZ, brought in as editable paths next to a caption.
NETWORK = r"""
\begin{tikzpicture}[
  x=2.2cm, y=1.2cm, >=Stealth,
  neuron/.style={circle, draw=black!80, thick, minimum size=8mm, inner sep=0pt},
  inp/.style={neuron, fill=green!25}, hid/.style={neuron, fill=blue!20}, outp/.style={neuron, fill=red!25},
]
\foreach \i in {1,...,3} \node[inp] (I\i) at (0,-\i) {$x_\i$};
\foreach \j in {1,...,4} \node[hid] (H\j) at (1,-\j+0.5) {$h_\j$};
\foreach \k in {1,2} \node[outp] (O\k) at (2,-\k-0.5) {$y_\k$};
\foreach \i in {1,...,3} \foreach \j in {1,...,4} \draw[->, gray] (I\i) -- (H\j);
\foreach \j in {1,...,4} \foreach \k in {1,2} \draw[->, gray] (H\j) -- (O\k);
\node[above=4mm of I1, font=\bfseries\small] {Input};
\node[above=4mm of H1, font=\bfseries\small] {Hidden};
\node[above=4mm of O1, font=\bfseries\small] {Output};
\end{tikzpicture}
"""

with sx.doc("files-and-export-tikz", 360, 220):
    fig = sx.tikz(NETWORK, 20, 16, w=200)              # top-left corner at (20, 16), 200 pt wide
    box = fig.result["bounds"]                           # [x, y, width, height] of the placed figure
    sx.text("A TikZ figure, imported", 240, 70, 11, weight="bold")
    sx.text(f"{fig.result['paths']} editable paths", 240, 90, 9.5, color=sx.MUTED)
    sx.text(f"{box[2]:.0f} × {box[3]:.0f} pt", 240, 106, 9.5, color=sx.MUTED)

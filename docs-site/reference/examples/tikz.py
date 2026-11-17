"""Examples for the tikz.* commands, file.importTikz and file.exportTikz."""

CODE = r"""\begin{tikzpicture}[>=stealth]
\draw[->] (-0.2,0) -- (4.2,0) node[right] {$t$};
\draw[->] (0,-0.2) -- (0,2.2) node[above] {$N$};
\draw[thick, blue, domain=0:4, samples=80] plot (\x, {2*exp(-0.7*\x)});
\fill[orange] (0.99,1) circle (1.5pt) node[above right] {$N_0/2$};
\end{tikzpicture}"""

EXAMPLES = {
    "file.importTikz": {"title": "Place a TikZ figure with editable labels", "fixture": "none", "calls": [
        ("file.new", {"width": 260, "height": 160}),
        ("file.importTikz", {"code": CODE, "at": [130, 80]})]},
    "file.exportTikz": {"title": "Write the shapes as a TikZ picture in centimetres", "fixture": "shapes",
                        "picture": False, "calls": [
        ("file.exportTikz", {"standalone": False, "units": "cm"})]},
    "tikz.examples": {"title": "The starting points of the Import TikZ dialog", "picture": False, "calls": [
        ("tikz.examples", {})]},
    "tikz.inspect": {"title": "Read back a placed figure's code", "fixture": "none", "picture": False, "calls": [
        ("file.new", {"width": 260, "height": 160}),
        ("file.importTikz", {"code": CODE, "at": [130, 80]}),
        ("tikz.inspect", {})]},
}

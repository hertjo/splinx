# Examples for splinx.chem.placed. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% drawing
from splinx import chem
from splinx import draw as sx

acetate = chem.example("acetate")
with sx.doc("chem-placed-drawing", 460, 230):
    chem.drawing(acetate, 10, 10, 180)()                                   # skeletal
    chem.drawing(acetate, 240, 10, 180, style="structural", lone_pairs=True)()  # every atom, lone pairs, charge
    sx.text("skeletal", 100, 220, 9.5, anchor="center", color="#6C6A8E")
    sx.text("structural, lone pairs", 330, 220, 9.5, anchor="center", color="#6C6A8E")

# %% Drawing2D
from splinx import chem
from splinx import draw as sx

d = chem.drawing(chem.example("acetic acid"), 20, 20, 170, lone_pairs=True)
with sx.doc("chem-placed-Drawing2D", 440, 210):
    d.draw()
    bx, by, bw, bh = d.box  # what the drawing covers on the page (pt)
    sx.rect(bx, by, bw, bh, stroke="#9C9AE8", width=0.8, dash=[4, 3])
    for i in d.shown.nonzero()[0]:  # where each shown atom sits (pt)
        x, y = d.positions[i]
        sx.circle(x, y, 2.2, fill="#1EAAF3")
    sx.text(f"bond length {d.bond:.1f} pt", 240, 70, 10, color="#16143C")
    sx.text(f"atoms shown: {int(d.shown.sum())} of {len(d.positions)}", 240, 90, 10, color="#16143C")
    sx.text(f"written as letters: {int(d.letters.sum())}", 240, 110, 10, color="#16143C")
    sx.text("dashed: d.box   dots: d.positions", 240, 140, 9, color="#6C6A8E")

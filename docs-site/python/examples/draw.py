# Examples for splinx.draw. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% doc
from splinx import draw as sx

with sx.doc("a-document", 320, 200):  # written to figs/a-document.pdf when the block ends
    sx.rect(20, 20, 280, 160, radius=12, fill="#F5F5FA", stroke="#3B5BDB", width=1.5)
    sx.text("A 320 × 200 pt document", 160, 106, 16, anchor="center", color="#16143C")

# %% circle
from splinx import draw as sx

with sx.doc("circles", 320, 200):
    for i, r in enumerate([70, 50, 30]):
        sx.circle(160, 100, r, fill=["#DDEFFA", "#9FD3F5", "#3B5BDB"][i], stroke="#16143C", width=1)

# %% rect
from splinx import draw as sx

with sx.doc("rects", 320, 200):
    sx.rect(30, 50, 110, 100, fill="#DDEFFA", stroke="#3B5BDB", width=2)
    sx.rect(180, 50, 110, 100, radius=18, fill="#3B5BDB")

# %% line
from splinx import draw as sx

with sx.doc("lines", 320, 200):
    for i in range(6):
        sx.line(40, 40 + 24 * i, 280, 40 + 24 * i, stroke="#3B5BDB", width=0.5 + i, dash=[6, 4] if i % 2 else None)

# %% tex
from splinx import draw as sx

with sx.doc("tex", 320, 120):
    sx.tex(r"$\displaystyle \int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}$", 160, 70, 16, anchor="center")

# %% arrow
from splinx import draw as sx

with sx.doc("arrows", 320, 200):
    sx.circle(70, 100, 26, fill="#DDEFFA", stroke="#3B5BDB")
    sx.circle(250, 100, 26, fill="#3B5BDB")
    sx.arrow((100, 92), (220, 92), col="#16143C", w=1.4, bend=0.25)
    sx.arrow((220, 112), (100, 112), col="#6C6A8E", w=1.0, dash=[4, 3])

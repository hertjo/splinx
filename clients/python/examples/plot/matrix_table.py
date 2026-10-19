"""A matrix product, entry by entry, and a table filled cell by cell.

Run from the app's Script panel to watch it on the timeline, or: python examples/plot/matrix_table.py (writes figs/*.mp4).
"""
from splinx import draw as sx

A = lambda: sx.matrix([[1, 2], [3, 4]], 20, 60, 14)
B = lambda: sx.matrix([[5, 6], [7, 8]], 78, 60, 14)
eq = lambda: sx.tex(r"$=$", 150, 64, 14, anchor="center")
C = lambda: sx.matrix([[19, 22], [43, 50]], 165, 60, 14, colors={"19": "#3B5BDB", "22": "#3B5BDB", "43": "#E8862A", "50": "#E8862A"})
T = sx.Table([[1, 1, 1], [2, 4, 8], [3, 9, 27]], 262, 30, size=11, col_labels=["$n$", "$n^2$", "$n^3$"],
             row_labels=["$a$", "$b$", "$c$"], lines="header", header_color="#3B5BDB")

sx.play(sx.Write(A), sx.Write(B), duration=1)
sx.play(sx.FadeIn(eq), sx.Indicate(lambda: sx.entry(A, 0, 0)()), duration=0.6)
sx.play(sx.FadeIn(C, lag=0.3), duration=1.2)
sx.play(sx.Create(T.grid), duration=0.6)
sx.play(sx.Lagged(*[sx.FadeIn(c, shift=(0, -4)) for c in T.cells()], lag=0.15), duration=2)
sx.play(sx.Circumscribe(T.cell(2, 2), shape="circle"), duration=1)
sx.wait(0.5)
sx.Anim("tables", 380, 170, fps=30).mp4()   # from the app's Script panel: also its timeline

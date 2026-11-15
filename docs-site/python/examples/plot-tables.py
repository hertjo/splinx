# Examples for splinx.plot.tables. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Table
from splinx import draw as sx

with sx.doc("plot-tables-table", 260, 150):
    T = sx.Table([[3, 4, 5], [5, 12, 13], [8, 15, 17], [7, 24, 25]], 40, 20, size=11,
                 col_labels=["$a$", "$b$", "$c$"], row_labels=["1", "2", "3", "4"], lines="header",
                 header_color="#3B5BDB")
    T.highlight_row(1, color="#E8862A", opacity=25)()   # a plate behind row 1
    T()                                                 # the table itself
    T.outline(2, 2, color="#3B5BDB")()                  # a box around one cell
    sx.tex(r"$a^2 + b^2 = c^2$", 200, 75, 10, anchor="center")

# %% matrix
from splinx import draw as sx

with sx.doc("plot-tables-matrix", 300, 100):
    sx.matrix([[1, 2], [3, 4]], 20, 50, 13)
    sx.matrix([[5, 6], [7, 8]], 80, 50, 13, brackets="(")
    sx.tex(r"$=$", 145, 50, 13, anchor="center", valign="middle")
    sx.matrix([[19, 22], [43, 50]], 165, 50, 13, colors={"19": "#3B5BDB", "22": "#3B5BDB"})

# %% entry
from splinx import draw as sx

with sx.doc("plot-tables-entry", 240, 110):
    M = lambda: sx.matrix([[2, -1, 0], [-1, 2, -1], [0, -1, 2]], 30, 55, 13)
    M()
    sx.surround(sx.entry(M, 1, 1), color="#E8862A")   # entry (1, 1) picked out
    sx.text("sx.entry(M, 1, 1)", 140, 58, 10, "#E8862A")

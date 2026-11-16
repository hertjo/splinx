from splinx import draw as sx

with sx.doc("text-tables-and-matrices", 470, 170):
    # a table of fitted values: LaTeX entries, a rule under the header, one row picked out
    T = sx.Table([["$1.003$", "$0.004$", "mm"], ["$0.219$", "$0.002$", r"s$^{-1}$"], ["$6.81$", "$0.01$", r"rad s$^{-1}$"]],
                 20, 30, 10, col_labels=["value", "error", "unit"], row_labels=["$A_0$", r"$\gamma$", r"$\omega_d$"],
                 lines="header")
    T.highlight_row(2, color="#7048E8", opacity=16)()     # every part is a drawing function: call it to draw
    T()
    sx.text("Fitted parameters", 20, 18, 10, "#16143C", weight="bold")
    # a matrix with one entry coloured
    sx.text("Rotation by 90°", 280, 18, 10, "#16143C", weight="bold")
    sx.matrix([[0, -1], [1, 0]], 280, 75, 14, colors={"-1": "#E8590C"})
    sx.text("the entry -1 in orange", 280, 128, 9, "#6C6A8E")

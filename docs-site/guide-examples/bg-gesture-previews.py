from splinx import draw as sx

# A drag as a tool sends it to the engine: Begin keeps the document D0; every Preview applies the gesture's command
# with the pointer's current parameters to D0 itself (not to the previous preview), replacing the preview before;
# Commit keeps the last preview as one undo step D0 -> D3.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

def box(x, y, label, fill="#EEF1FB", stroke=BLUE, dash=None):
    sx.rect(x - 34, y - 15, 68, 30, radius=5, fill=fill, stroke=stroke, width=1.2, dash=dash)
    sx.tex(label, x, y, 14, INK, anchor="center", valign="middle")

with sx.doc("bg-gesture-previews", 680, 230):
    box(110, 112, "$D_0$")
    sx.text("Begin: keep", 76, 150, 13, DIM, valign="middle")
    sx.text("the document", 76, 168, 13, DIM, valign="middle")
    for i, y in enumerate((40, 112, 184)):
        last = i == 2
        box(330, y, f"$D_{i + 1}$",
            fill="#FDF0E7" if last else "#FFFFFF", stroke=ORANGE if last else DIM, dash=None if last else [3, 2])
        sx.arrow((144, 112 + (y - 112) * 0.15), (296, y), col=DIM if not last else ORANGE, w=1.0, head=4.5)
        y0 = 112 + (y - 112) * 0.15
        ya = y0 + (y - y0) * (250 - 144) / 152
        sx.tex(f"$c(\\mathbf{{p}}_{i + 1})$", 250, ya - 18, 13, INK, anchor="center", valign="middle")
    sx.text("Preview, replaced by the next", 372, 40, 13, DIM, valign="middle")
    sx.text("Preview, replaced by the next", 372, 112, 13, DIM, valign="middle")
    sx.text("Commit: one undo step", 372, 184, 13, ORANGE, valign="middle")

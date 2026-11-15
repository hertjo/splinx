from splinx import draw as sx

# What the folder holds at each moment of a save, written in place (top) and as Splinx writes it (bottom): the new
# file goes to a hidden temporary file beside the old one, is flushed to the disk, and then renamed over it in one
# step. A crash at the dashed line leaves a damaged file in the first case and the intact old file in the second.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
X0, X1 = 150.0, 610.0
T = lambda f: X0 + f * (X1 - X0)
OLD, NEW, HALF = "#EEF1FB", "#DCE4FA", "#FDF0E7"

def bar(y, a, b, fill, label, stroke=DIM, dash=None):
    sx.rect(T(a), y, T(b) - T(a), 24, fill=fill, stroke=stroke, width=0.8, dash=dash)
    sx.text(label, (T(a) + T(b)) / 2, y + 16.5, 13, INK, anchor="center")

with sx.doc("bg-save-atomic", 640, 250):
    sx.text("in place", X0 - 12, 46, 13, DIM, anchor="right")
    sx.text("doc.splinx", X0 - 12, 62, 13, INK, anchor="right")
    bar(38, 0.0, 0.2, OLD, "old")
    bar(38, 0.2, 0.8, HALF, "partly written", stroke=ORANGE)
    bar(38, 0.8, 1.0, NEW, "new")
    sx.text("safe save", X0 - 12, 126, 13, DIM, anchor="right")
    sx.text("doc.splinx", X0 - 12, 142, 13, INK, anchor="right")
    bar(118, 0.0, 0.8, OLD, "old")
    bar(118, 0.8, 1.0, NEW, "new")
    sx.text("temporary file", X0 - 12, 178, 13, DIM, anchor="right")
    bar(162, 0.2, 0.7, HALF, "written", stroke=ORANGE, dash=[3, 2])
    bar(162, 0.7, 0.8, "#FFFFFF", "flush", stroke=ORANGE, dash=[3, 2])
    sx.arrow((T(0.8), 162), (T(0.8), 146), col=BLUE, w=1.2)
    sx.text("rename", T(0.8) + 6, 205, 13, BLUE)
    sx.line(T(0.3), 24, T(0.3), 196, stroke=ORANGE, width=1.2, dash=[4, 3])  # lint-ok: the crash line crosses the bars on purpose
    sx.text("a crash here", T(0.3), 216, 13, ORANGE, anchor="center")
    sx.line(X0, 236, X1, 236, stroke=DIM, width=0.8)
    sx.text("time", X1, 230, 13, DIM, anchor="right")

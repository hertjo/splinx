from splinx import draw as sx

# One point of an artboard in Splinx's coordinates (origin top-left, y down) and in the PDF page's (origin
# bottom-left, y up): the same point is written at (x, h - y).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
W, H = 200.0, 140.0
PX, PY = 130.0, 50.0

def board(x0, y0, title, pdf):
    sx.rect(x0, y0, W, H, fill="#EEF1FB" if not pdf else "#FDF0E7", stroke=DIM, width=1.0)
    ox, oy = (x0, y0 + H) if pdf else (x0, y0)
    sy = -1 if pdf else 1
    col = ORANGE if pdf else BLUE
    sx.arrow((ox, oy), (ox + 56, oy), col=col, w=1.4, head=6)
    sx.arrow((ox, oy), (ox, oy + sy * 56), col=col, w=1.4, head=6)
    sx.tex(r"$x$", ox + 50, oy - 8 if not pdf else oy + 18, 14, col, anchor="center")
    sx.tex(r"$y$", ox - 14, oy + sy * 64 + 5, 14, col)
    sx.circle(ox, oy, 3.5, fill=col, stroke=None)
    px, py = x0 + PX, y0 + PY
    sx.circle(px, py, 3.5, fill=INK, stroke=None)
    if pdf:
        sx.line(px, py, px, y0 + H, stroke=col, width=1.0, dash=[3, 2])
        sx.tex(r"$(x,\ h - y)$", px + 8, py - 8, 14, INK)
        sx.tex(r"$h - y$", px + 6, (py + y0 + H) / 2 + 5, 14, col)
    else:
        sx.line(px, y0, px, py, stroke=col, width=1.0, dash=[3, 2])
        sx.tex(r"$(x,\ y)$", px + 8, py + 18, 14, INK)
        sx.tex(r"$y$", px + 6, y0 + PY / 2 + 5, 14, col)
    sx.text(title, x0 + W / 2, y0 + H + 44, 13, DIM, anchor="center")

with sx.doc("bg-export-yflip", 640, 240):
    board(60, 40, "artboard: origin top-left, y down", False)
    board(380, 40, "PDF page: origin bottom-left, y up", True)
    sx.arrow((285, 110), (350, 110), col=DIM, w=1.0)

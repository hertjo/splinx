from splinx import draw as sx

# Four boxes of different widths (top), distributed by their centres (middle) and by their spacing (bottom), with
# the formulas of object.distribute and object.distributeSpacing: the outermost boxes stay where they are.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
boxes = [(20, 40), (120, 100), (280, 24), (345, 130)]  # (left, width)
H = 30


def row(bs, y, title, mark):
    for x, w in bs:
        sx.rect(x, y, w, H, fill="#EEF1FB", stroke=BLUE, width=1.2)
    if mark == "centres":
        for x, w in bs:
            sx.line(x + w / 2, y - 6, x + w / 2, y + H + 6, stroke=ORANGE, width=1.2)
    if mark == "gaps":
        for (x0, w0), (x1, _) in zip(bs, bs[1:]):
            sx.line(x0 + w0, y + H / 2, x1, y + H / 2, stroke=ORANGE, width=1.4)
    sx.text(title, 500, y + H / 2 + 5, 13, DIM, anchor="left")


with sx.doc("bg-distribute-modes", 640, 230):
    row(boxes, 20, "as drawn", "centres")
    c = [x + w / 2 for x, w in boxes]
    first, last, n = c[0], c[-1], len(boxes)
    cen = [(first + (last - first) * i / (n - 1) - w / 2, w) for i, (x, w) in enumerate(boxes)]
    row(cen, 95, "centres even", "centres")
    span = boxes[-1][0] + boxes[-1][1] - boxes[0][0]
    gap = (span - sum(w for _, w in boxes)) / (n - 1)
    pos, sp = boxes[0][0], []
    for x, w in boxes:
        sp.append((pos, w))
        pos += w + gap
    row(sp, 170, "gaps even", "gaps")

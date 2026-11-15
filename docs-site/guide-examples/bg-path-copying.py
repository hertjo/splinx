from splinx import draw as sx

# A document as a persistent tree, before and after one object (e) is edited, as Document::node_mut does it: only
# the nodes on the path from the root to the edited object are copied (orange); every other node is shared by the
# two versions (blue lines from the new root and the new layer reach the old nodes). Keeping the old version costs
# one pointer; the copy costs as many nodes as the edited object is deep.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
BW, BH = 46, 24

def node(x, y, label, new=False):
    sx.rect(x - BW / 2, y - BH / 2, BW, BH, radius=4, fill="#FDF0E7" if new else "#EEF1FB",
            stroke=ORANGE if new else BLUE, width=1.2)
    sx.text(label, x, y, 13, INK, anchor="center", valign="middle")
    return (x, y)

def edge(a, b, col=DIM, dash=None):
    sx.line(a[0], a[1] + BH / 2, b[0], b[1] - BH / 2, stroke=col, width=1.0, dash=dash)

with sx.doc("bg-path-copying", 660, 250):
    r0 = node(200, 30, "doc")
    r1 = node(440, 30, "doc'", new=True)
    L1, L2, L3 = node(110, 110, "layer 1"), node(250, 110, "layer 2"), node(530, 110, "layer 3")
    L2n = node(390, 110, "layer 2'", new=True)
    a, b = node(70, 190, "a"), node(140, 190, "b")
    c, d, e = node(210, 190, "c"), node(280, 190, "d"), node(350, 190, "e")
    en = node(430, 190, "e'", new=True)
    f, g = node(510, 190, "f"), node(580, 190, "g")
    for p, q in ((r0, L1), (r0, L2), (r0, L3), (L1, a), (L1, b), (L2, c), (L2, d), (L2, e), (L3, f), (L3, g)):
        edge(p, q)
    for p, q in ((r1, L1), (r1, L3), (L2n, c), (L2n, d)):
        edge(p, q, BLUE, [3, 2])
    for p, q in ((r1, L2n), (L2n, en)):
        edge(p, q, ORANGE)
    for x, col, dash, lab in ((60, DIM, None, "old version"), (230, BLUE, [3, 2], "new version, shared"),
                              (440, ORANGE, None, "new version, copied")):
        sx.line(x, 236, x + 28, 236, stroke=col, width=1.2, dash=dash)
        sx.text(lab, x + 36, 236, 13, INK, valign="middle")

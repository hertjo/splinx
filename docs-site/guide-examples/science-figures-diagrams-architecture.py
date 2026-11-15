from splinx import draw as sx

# a U-Net for image segmentation: feature maps as blocks (height ~ resolution, width ~ channels), convolutions,
# pooling and up-convolutions as arrows, and the skip connections as connectors that stay joined to their blocks
CONV, POOL, UP, SKIP, OUT = "#212529", "#E8590C", "#2B8A3E", "#7048E8", "#1098AD"
LEVELS = [(64, 572), (128, 284), (256, 140), (512, 68), (1024, 32)]   # channels, side length at each depth
W, H, GAP, FS = 700, 368, 24, 11                                      # page, gap between blocks, label size
size = lambda ch, side: (8 + ch / 18, 20 + side / 14)                  # block width and height, roughly to scale

# row centres: each level sits below the last, with room for the pooling arrow and the labels between
ys = [52.0]
for k in range(1, 5):
    ys.append(ys[-1] + size(*LEVELS[k - 1])[1] / 2 + 30 + size(*LEVELS[k])[1] / 2)

def block(cx, y, ch, side, fill, label=None):
    """A feature map centred at (cx, y), its channel count above or below it; returns its handle and box."""
    w, h = size(ch, side)
    b = sx.rect(cx - w / 2, y - h / 2, w, h, fill=fill, stroke="#495057", width=0.6)
    if label:          # on the side no arrow leaves from
        sx.tex(f"${ch}$", cx, y - h / 2 - 4 if label == "above" else y + h / 2 + FS + 2, FS, "#495057", anchor="center")
    return b, (cx - w / 2, y - h / 2, w, h)

def pair(cx1, y, ch, side, fills, label):
    """Two 3 × 3 convolutions: two blocks side by side joined by a conv arrow."""
    b1, g1 = block(cx1, y, ch, side, fills[0])
    b2, g2 = block(g1[0] + g1[2] + GAP + size(ch, side)[0] / 2, y, ch, side, fills[1], label)
    sx.arrow((g1[0] + g1[2] + 0.5, y), (g2[0] - 0.5, y), CONV, w=1.0, head=5)
    return (b1, g1), (b2, g2)

with sx.doc("science-figures-diagrams-architecture", W, H):
    left, cx = [], 70
    for k, (ch, side) in enumerate(LEVELS[:4]):                 # the contracting path, stepping down to the right
        p = pair(cx, ys[k], ch, side, ("#E7F5FF", "#D0EBFF"), "above")
        sx.tex(rf"${side}^2$", p[0][1][0] - 6, ys[k], FS, "#868E96", anchor="right", valign="middle")
        left.append(p)
        g = p[1][1]
        cx = g[0] + g[2] / 2                                     # the next row starts under this row's end
        sx.arrow((cx, g[1] + g[3] + 1), (cx, ys[k + 1] - size(*LEVELS[k + 1])[1] / 2 - 2), POOL, w=1.2, head=5)
    bottom = pair(cx, ys[4], *LEVELS[4], ("#FFF4E6", "#FFE8CC"), "below")
    sx.tex(rf"${LEVELS[4][1]}^2$", bottom[0][1][0] - 6, ys[4], FS, "#868E96", anchor="right", valign="middle")
    right, g = None, bottom[1][1]
    for k in reversed(range(4)):                                # the expanding path, stepping up to the right
        cx = g[0] + g[2] / 2
        h = size(*LEVELS[k])[1]
        sx.arrow((cx, g[1] - 1), (cx, ys[k] + h / 2 + 2), UP, w=1.2, head=5)
        right = pair(cx, ys[k], *LEVELS[k], ("#EBFBEE", "#D3F9D8"), "below")
        sx.connect(left[k][1][0], right[0][0], color=SKIP, width=1.0, dash=[4, 3])   # copy and crop
        g = right[1][1]
    sx.arrow((g[0] + g[2] + 0.5, ys[0]), (g[0] + g[2] + 34, ys[0]), OUT, w=1.2, head=5)
    sx.tex(r"$1 \times 1$", g[0] + g[2] + 17, ys[0] - 6, FS, OUT, anchor="center")
    sx.tex("map", g[0] + g[2] + 38, ys[0], FS, OUT, valign="middle")
    sx.session().queue("select.none")
    sx.legend([(r"conv $3 \times 3$, ReLU", CONV, "line"), (r"max pool $2 \times 2$", POOL, "line"),
               (r"up-conv $2 \times 2$", UP, "line"), ("copy and crop", SKIP, "dash")], 70, H - 10, size=FS, row=True)

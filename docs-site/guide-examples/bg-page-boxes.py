from splinx import draw as sx

# Left: a printed page with its three boxes and the trim marks at the corners. Right: the top-left corner enlarged.
# The marks start at the offset o, or at the bleed b if that is larger, and are l long.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

def page(tx, ty, w, h, b, o, l, clip=None):
    """Draw the boxes for a trim box at (tx, ty) of size w x h; clip=(x1, y1) cuts everything at that corner."""
    d = max(o, b) + l
    x1, y1 = clip if clip else (None, None)
    def rect(x, y, rw, rh, **look):
        if clip:
            sx.poly([(x1, y), (x, y), (x, y1)], **look)
        else:
            sx.rect(x, y, rw, rh, **look)
    if clip:
        sx.poly([(x1, ty - b), (tx - b, ty - b), (tx - b, y1), (x1, y1)], closed=True, fill="#EEF1FB", stroke=None)
    else:
        sx.rect(tx - b, ty - b, w + 2 * b, h + 2 * b, fill="#EEF1FB", stroke=None)
    rect(tx - d, ty - d, w + 2 * d, h + 2 * d, fill=None, stroke=DIM, width=1.0)
    rect(tx - b, ty - b, w + 2 * b, h + 2 * b, fill=None, stroke=ORANGE, width=1.2, dash=[4, 2])
    rect(tx, ty, w, h, fill=None, stroke=INK, width=1.4)
    s = max(o, b)
    corners = [(tx, ty, -1, -1)] if clip else [(tx, ty, -1, -1), (tx + w, ty, 1, -1), (tx, ty + h, -1, 1),
                                               (tx + w, ty + h, 1, 1)]
    for cx, cy, sxn, syn in corners:
        sx.line(cx + sxn * s, cy, cx + sxn * (s + l), cy, stroke=INK, width=0.9)
        sx.line(cx, cy + syn * s, cx, cy + syn * (s + l), stroke=INK, width=0.9)
    return d

with sx.doc("bg-page-boxes", 660, 260):
    page(70, 80, 160, 110, 6, 9, 18)
    sx.text("trim box", 150, 140, 13, INK, anchor="center", valign="middle")

    T = (500, 120)
    b, o, l = 20, 36, 50
    d = page(T[0], T[1], 0, 0, b, o, l, clip=(650, 250))
    sx.text("media box", 590, T[1] - d - 8, 13, DIM)
    sx.text("bleed box", 590, T[1] - b - 8, 13, ORANGE)
    sx.text("trim box", 590, T[1] + 22, 13, INK)
    # dimensions
    ya = T[1] + 12
    sx.arrow((T[0] - o - l, ya), (T[0] - o, ya), col=INK, w=0.8, head=3.5, both=True)
    sx.tex(r"$\ell$", T[0] - o - l / 2, ya + 18, 13, INK, anchor="center")
    sx.arrow((T[0] - o, ya), (T[0], ya), col=INK, w=0.8, head=3.5, both=True)
    sx.tex("$o$", T[0] - o + 6, ya + 18, 13, INK, anchor="center")
    yb = 190
    sx.arrow((T[0] - b, yb), (T[0], yb), col=INK, w=0.8, head=3.5, both=True)
    sx.tex("$b$", T[0] - b - 8, yb, 13, INK, anchor="right", valign="middle")
    yd = 236
    sx.arrow((T[0] - d, yd), (T[0], yd), col=INK, w=0.8, head=3.5, both=True)
    sx.tex("$d$", T[0] - d / 2, yd - 8, 13, INK, anchor="center")

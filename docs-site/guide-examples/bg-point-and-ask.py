from splinx import draw as sx

# Left: the view on screen. The document's origin sits at (o_x, o_y) and is drawn at zoom z; the box you drag is
# measured in screen pixels. Right: the picture the agent receives, the box in document points with a margin m,
# the margin dimmed.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

def content(ox, oy, z):
    """A small artboard with a title bar, two shapes and lines of text, drawn at zoom z from (ox, oy)."""
    P = lambda x, y: (ox + z * x, oy + z * y)
    sx.rect(*P(0, 0), z * 200, z * 130, fill="#FFFFFF", stroke=INK, width=1.0)
    sx.rect(*P(14, 14), z * 120, z * 10, fill="#D9DCE8", stroke=None)
    sx.ellipse(*P(56, 74), z * 30, z * 30, fill="#EEF1FB", stroke=BLUE, width=1.2)
    sx.rect(*P(110, 48), z * 70, z * 52, fill="#FDF0E7", stroke=ORANGE, width=1.2)
    for k in range(3):
        sx.rect(*P(110, 108 + 7 * k), z * (66 - 14 * k), z * 3, fill="#D9DCE8", stroke=None)

with sx.doc("bg-point-and-ask", 660, 250):
    # the picture: box (98, 40, 92 x 68) in points, margin m = max(0.35 max(w, h), 12)
    w, h = 92, 68
    m = max(0.35 * max(w, h), 12)
    s = 1.0
    px, py = 420, 121 - (h / 2 + m) * s
    def Q(x, y):
        return (px + (x - 98 + m) * s, py + (y - 40 + m) * s)
    rx0, ry0 = px, py
    rw, rh = (w + 2 * m) * s, (h + 2 * m) * s
    # the same view, cut to the padded box: the canvas, the artboard, then white outside the box
    sx.rect(rx0, ry0, rw, rh, fill="#F6F7FB", stroke=None)
    content(*Q(0, 0), s)
    for x, y, ww, hh in ((330, 0, rx0 - 330, 250), (rx0 + rw, 0, 660 - rx0 - rw, 250), (rx0, 0, rw, ry0),
                         (rx0, ry0 + rh, rw, 250 - ry0 - rh)):
        sx.rect(x, y, ww, hh, fill="#FFFFFF", stroke=None)
    # dim the margin
    for x, y, ww, hh in ((rx0, ry0, rw, m * s), (rx0, ry0 + rh - m * s, rw, m * s),
                         (rx0, ry0 + m * s, m * s, h * s), (rx0 + rw - m * s, ry0 + m * s, m * s, h * s)):
        sx.rect(x, y, ww, hh, fill=INK, stroke=None, opacity=14)
    sx.rect(rx0, ry0, rw, rh, fill=None, stroke=DIM, width=1.0)
    sx.rect(rx0 + m * s, ry0 + m * s, w * s, h * s, fill=None, stroke=ORANGE, width=1.6)
    sx.arrow((rx0 + rw + 12, ry0), (rx0 + rw + 12, ry0 + m * s), col=INK, w=0.8, head=3.5, both=True)
    sx.tex("$m$", rx0 + rw + 20, ry0 + m * s / 2, 13, INK, valign="middle")
    sx.arrow((rx0 + m * s, ry0 + rh + 12), (rx0 + m * s + w * s, ry0 + rh + 12), col=INK, w=0.8, head=3.5, both=True)
    sx.tex("$w$", rx0 + m * s + w * s / 2, ry0 + rh + 30, 13, INK, anchor="center")
    sx.arrow((rx0 + rw + 12, ry0 + m * s), (rx0 + rw + 12, ry0 + m * s + h * s), col=INK, w=0.8, head=3.5, both=True)
    sx.tex("$h$", rx0 + rw + 20, ry0 + m * s + h * s / 2, 13, INK, valign="middle")
    sx.text("picture", rx0 + rw / 2, 246, 13, DIM, anchor="center")

    # the screen
    sx.rect(20, 14, 300, 214, fill="#F6F7FB", stroke=DIM, width=1.0)
    ox, oy, z = 56, 54, 1.25
    content(ox, oy, z)
    sx.dot(ox, oy, 3.0, col=INK)
    sx.tex("$(o_x, o_y)$", ox + 4, oy - 10, 13, INK)
    bx, by, bw, bh = 98 * z, 40 * z, 92 * z, 68 * z
    sx.rect(ox + bx, oy + by, bw, bh, fill=None, stroke=ORANGE, width=1.6, dash=[4, 2])
    sx.text("screen", 170, 246, 13, DIM, anchor="center")
    sx.arrow((334, 121), (376, 121), col=INK, w=1.0)
    sx.tex(r"$\div z$", 355, 110, 13, INK, anchor="center")


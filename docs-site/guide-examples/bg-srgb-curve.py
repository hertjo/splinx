from splinx import draw as sx

# The sRGB decoding curve from stored value V to linear light L, with the grey #808080 marked; on the right, eight
# equal steps of V (which look even) above eight equal steps of L (which crowd into the light end).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

def lin(v):
    return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4

def enc(l):
    return 12.92 * l if l <= 0.0031308 else 1.055 * l ** (1 / 2.4) - 0.055

def grey(v):
    k = round(255 * v)
    return f"#{k:02X}{k:02X}{k:02X}"

x0, y0, S = 70, 20, 170
X = lambda v: x0 + S * v
Y = lambda v: y0 + S * (1 - v)

with sx.doc("bg-srgb-curve", 660, 236):
    sx.line(X(0), Y(0), X(1), Y(0), stroke=INK, width=0.9)
    sx.line(X(0), Y(0), X(0), Y(1), stroke=INK, width=0.9)
    sx.line(X(0), Y(0), X(1), Y(1), stroke=DIM, width=0.8, dash=[3, 2])
    sx.poly([(X(k / 200), Y(lin(k / 200))) for k in range(201)], stroke=BLUE, width=1.6)
    v = 0x80 / 255
    sx.line(X(v), Y(0), X(v), Y(lin(v)), stroke=ORANGE, width=0.9, dash=[1.5, 2])
    sx.line(X(0), Y(lin(v)), X(v), Y(lin(v)), stroke=ORANGE, width=0.9, dash=[1.5, 2])
    sx.dot(X(v), Y(lin(v)), 3.0, col=ORANGE)
    sx.tex("$0.502$", X(v), Y(0) + 18, 13, ORANGE, anchor="center")
    sx.tex("$0.216$", X(0) - 8, Y(lin(v)), 13, ORANGE, anchor="right", valign="middle")
    sx.tex("$1$", X(1), Y(0) + 18, 13, INK, anchor="center")
    sx.tex("$1$", X(0) - 8, Y(1), 13, INK, anchor="right", valign="middle")
    sx.tex("$V$", X(0.25), Y(0) + 18, 13, INK, anchor="center")
    sx.tex("$L$", X(0) - 8, Y(0.6), 13, INK, anchor="right", valign="middle")

    # the two ramps
    rx, pw, ph = 330, 36, 40
    for i in range(8):
        sx.rect(rx + i * pw, 50, pw, ph, fill=grey(i / 7), stroke=None)
        sx.rect(rx + i * pw, 130, pw, ph, fill=grey(enc(i / 7)), stroke=None)
    sx.rect(rx, 50, 8 * pw, ph, fill=None, stroke=DIM, width=0.8)
    sx.rect(rx, 130, 8 * pw, ph, fill=None, stroke=DIM, width=0.8)
    sx.text("equal steps of V", rx, 40, 13, DIM)
    sx.text("equal steps of L", rx, 120, 13, DIM)

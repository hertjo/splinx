from splinx import draw as sx

# The OKLab lightness L of the in-between colours of the two pairs of bg-oklab-mix, mixed channel by channel in sRGB
# (dots on the lower curves) and on a straight line in OKLab (the engine's mix(), dots on the straight lines).
INK, DIM = "#16143C", "#6B6F86"
PAIRS = [((0x2A, 0x4B, 0xD7), (0xF2, 0xC8, 0x0F)), ((0xE0, 0x31, 0x31), (0x1C, 0x7E, 0xD6))]


def lin(v):
    return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4


def gam(v):
    v = min(1.0, max(0.0, v))
    return 12.92 * v if v <= 0.0031308 else 1.055 * v ** (1 / 2.4) - 0.055


def lab(c):
    r, g, b = (lin(x / 255) for x in c)
    l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b) ** (1 / 3)
    m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b) ** (1 / 3)
    s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b) ** (1 / 3)
    return (0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
            1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
            0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s)


def rgb(L, a, b):
    l, m, s = ((L + 0.3963377774 * a + 0.2158037573 * b) ** 3, (L - 0.1055613458 * a - 0.0638541728 * b) ** 3,
               (L - 0.0894841775 * a - 1.2914855480 * b) ** 3)
    return tuple(round(255 * gam(v)) for v in (4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
                                               -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
                                               -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s))


hexc = lambda c: "#%02X%02X%02X" % c
W, H, L0, L1 = 230, 150, 0.45, 0.90

with sx.doc("bg-oklab-lightness", 660, 230):
    for x0, (A, B) in zip((70, 400), PAIRS):
        X = lambda f: x0 + W * f
        Y = lambda L: 20 + H * (L1 - L) / (L1 - L0)
        sx.line(X(0), Y(L0), X(1), Y(L0), stroke=INK, width=0.9)
        sx.line(X(0), Y(L0), X(0), Y(L1), stroke=INK, width=0.9)
        for v in (0.5, 0.6, 0.7, 0.8, 0.9):
            sx.line(X(0) - 4, Y(v), X(0), Y(v), stroke=INK, width=0.9)
            sx.text(f"{v:.1f}", X(0) - 8, Y(v), 13, DIM, anchor="right", valign="middle")
        pa, pb = lab(A), lab(B)
        ok = lambda f: tuple(pa[k] + (pb[k] - pa[k]) * f for k in range(3))
        sr = lambda f: tuple(round(A[k] + (B[k] - A[k]) * f) for k in range(3))
        sx.poly([(X(k / 100), Y(lab(sr(k / 100))[0])) for k in range(101)], stroke=DIM, width=1.2, dash=[3, 2])
        sx.poly([(X(k / 100), Y(ok(k / 100)[0])) for k in range(101)], stroke=DIM, width=1.2)
        for k in range(9):
            f = k / 8
            sx.dot(X(f), Y(ok(f)[0]), 5, col=hexc(rgb(*ok(f))))
            sx.dot(X(f), Y(lab(sr(f))[0]), 5, col=hexc(sr(f)))
        sx.tex("$f$", X(1) + 10, Y(L0) + 4, 13, INK)
        sx.text("0", X(0), Y(L0) + 18, 13, DIM, anchor="center")
        sx.text("1", X(1), Y(L0) + 18, 13, DIM, anchor="center")
    sx.tex("$L$", 30, 14, 13, INK)
    sx.text("OKLab", 70 + W * 0.52, 20 + H * (L1 - 0.73) / (L1 - L0) - 14, 13, INK, anchor="right")
    sx.text("sRGB", 70 + W * 0.5, 20 + H * (L1 - 0.6) / (L1 - L0) + 14, 13, INK, anchor="center")

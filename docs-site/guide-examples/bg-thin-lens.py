from splinx import draw as sx

# The rays of one pixel through a lens of radius R all meet on the focal plane at distance D. A point at distance
# Delta beyond that plane lies inside a cone of diameter c = 2 R Delta / D, so it is spread over a disc that size.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
LX, CY, R = 70, 110, 52
D, DELTA = 330, 150
FX, PX = LX + D, LX + D + DELTA
c = 2 * R * DELTA / D

with sx.doc("bg-thin-lens", 660, 240):
    top, bot = (LX, CY - R), (LX, CY + R)
    sx.poly([top, (FX, CY), bot], closed=True, fill="#EEF1FB", stroke=None)
    sx.poly([(FX, CY), (PX, CY + c / 2), (PX, CY - c / 2)], closed=True, fill="#FDF0E7", stroke=None)
    sx.line(top, (PX, CY + c / 2), stroke=BLUE, width=1.2)
    sx.line(bot, (PX, CY - c / 2), stroke=BLUE, width=1.2)
    sx.line(LX, CY, PX + 10, CY, stroke=DIM, width=0.8, dash=[3, 2])
    # lens
    sx.ellipse(LX, CY, 7, R, fill="#EEF1FB", stroke=INK, width=1.2)
    # focal plane and the plane of the point
    sx.line(FX, CY - 80, FX, CY + 80, stroke=INK, width=0.9, dash=[3, 2])
    sx.line(PX, CY - 80, PX, CY + 80, stroke=DIM, width=0.9, dash=[3, 2])
    sx.dot(FX, CY, 3.0, col=INK)
    sx.line(PX, CY - c / 2, PX, CY + c / 2, stroke=ORANGE, width=2.4)
    sx.text("focal plane", FX, CY - 88, 13, DIM, anchor="center")
    # dimensions
    sx.arrow((LX - 26, CY), (LX - 26, CY - R), col=INK, w=0.9, both=True)
    sx.tex("$R$", LX - 34, CY - R / 2, 14, INK, anchor="right", valign="middle")
    yd = CY + 100
    sx.arrow((LX, yd), (FX, yd), col=INK, w=0.9, both=True)
    sx.tex("$D$", (LX + FX) / 2, yd - 8, 14, INK, anchor="center")
    sx.arrow((FX, yd), (PX, yd), col=INK, w=0.9, both=True)
    sx.tex(r"$\Delta$", (FX + PX) / 2, yd - 8, 14, INK, anchor="center")
    sx.tex(r"$c = \dfrac{2R\,\Delta}{D}$", PX + 14, CY, 14, ORANGE, valign="middle")

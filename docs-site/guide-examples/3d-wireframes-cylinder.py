import numpy as np
from splinx import draw as sx

INK, BLUE = "#16143C", "#3B5BDB"
r, h, x, y = 60, 130, 150, 40   # the profile: a rectangle from the axis (at x) out to the radius

with sx.doc("3d-wireframes-cylinder", 360, 250):
    cyl = sx.revolve([(0, 0), (r, 0), (r, h), (0, h)], x=x, y=y, turn=(-20, 0, 0))
    sx.expand_wireframes(cyl, edges="outline", hidden="dash", color=INK, width=1.2)
    # the camera tilts 20 degrees about x: the rims are ellipses whose centres lie h/2 cos 20 above and below the middle
    lift = h / 2 * np.cos(np.radians(20))
    top, bottom = y + h / 2 - lift, y + h / 2 + lift
    sx.line(x, top, x + r, top, stroke=BLUE, width=1.2)
    sx.circle(x, top, 2, fill=BLUE, stroke=None)
    sx.tex("$r$", x + r / 2, top - 6, 16, BLUE, anchor="center")
    sx.arrow((x + r + 22, top), (x + r + 22, bottom), BLUE, w=1, both=True)
    sx.tex("$h$", x + r + 34, (top + bottom) / 2 + 5, 16, BLUE)
    sx.tex(r"$V = \pi r^2 h$", x, bottom + 50, 15, INK, anchor="center")

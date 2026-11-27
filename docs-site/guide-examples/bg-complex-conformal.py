import numpy as np

from splinx import draw as sx
import splinx.math as sm

# Figure style v2: the object itself, short labels only; the maths is in the caption.
# Left: a grid pushed through f(z) = z^2 natively (the Conformal Map effect); one small cell at z0 = 0.9 + 0.5i (orange)
# and its image, turned by arg f'(z0) and scaled by |f'(z0)|. Right: the angle between the images of the two grid
# lines through z, along the ray from 0 to z0: 90° everywhere but at the critical point z = 0, where it doubles.
INK, DIM, FAINT, ORANGE, TEAL = "#16143C", "#62667E", "#C9CCDA", "#E8590C", "#0C8599"
Z0, H = 0.9 + 0.5j, 0.12

with sx.doc("bg-complex-conformal", 900, 380):
    sx.rect(20, 20, 340, 340, fill="#08072A", stroke=None)
    P = sx.Plot(20, 20, 340, 340, (-2, 2), (-2, 2))
    sm.conformal_grid(P, "z^2", step=0.25, minor=1, line_width=0.9)
    # the cell at z0 (drawn on the plane as it is) and its image under z^2
    cell = Z0 + H * np.array([0, 1, 1 + 1j, 1j, 0])
    sx.poly(list(zip(P.X(cell.real), P.Y(cell.imag))), stroke=ORANGE, width=1.6, fill=None)
    t = np.linspace(0, 1, 40)
    side = np.concatenate([Z0 + H * t, Z0 + H + 1j * H * t, Z0 + H * (1 + 1j) - H * t, Z0 + 1j * H - 1j * H * t])
    img = side ** 2
    sx.poly(list(zip(P.X(img.real), P.Y(img.imag))), stroke=ORANGE, width=1.6, fill=ORANGE, opacity=55)
    # angles between the image curves of x = Re z and y = Im z through points z = u z0, 0 <= u <= 1.2
    Q = sx.Plot(460, 40, 380, 280, (0, 1.2), (0, 200))
    for v in (0, 90, 180):
        sx.line(Q.x0, Q.Y(v), Q.x0 + Q.w, Q.Y(v), stroke=FAINT if v != 90 else DIM, width=0.7)
        sx.text(f"{v}°", Q.x0 - 8, Q.Y(v), 11, DIM, anchor="right", valign="middle")
    us = np.linspace(0.02, 1.2, 60)
    d = 1e-6
    ang = []
    for u in us:
        z = u * Z0
        a = ((z + d) ** 2 - z ** 2)              # image of a step along x
        b = ((z + 1j * d) ** 2 - z ** 2)         # image of a step along y
        ang.append(np.degrees(abs(np.angle(b / a))))
    sx.poly(list(zip(Q.X(us), Q.Y(np.array(ang)))), stroke=TEAL, width=1.8, fill=None)
    for u in us[::4]:
        sx.circle(Q.X(u), Q.Y(90), 2.4, fill=TEAL, stroke="#FFFFFF", width=0.8)
    # at 0: the two lines through 0 (the axes) both go onto the positive reals, meeting at 180°
    sx.circle(Q.X(0), Q.Y(180), 4, fill=ORANGE, stroke="#FFFFFF", width=1)
    sx.text("z = 0", Q.X(0) + 8, Q.Y(180) - 14, 11, ORANGE, valign="middle")
    sx.circle(Q.X(1), Q.Y(90), 4, fill=ORANGE, stroke="#FFFFFF", width=1)
    sx.text("z₀", Q.X(1) + 6, Q.Y(90) - 12, 11, ORANGE)
    for tk in (0, 0.5, 1):
        sx.line(Q.X(tk), Q.y0 + Q.h, Q.X(tk), Q.y0 + Q.h + 4, stroke=INK, width=0.8)
        sx.text(f"{tk:g}", Q.X(tk), Q.y0 + Q.h + 16, 11, DIM, anchor="center")
    sx.text("|z| / |z₀|", Q.x0 + Q.w - 50, Q.y0 + Q.h + 30, 12, INK)
    sx.text("angle", Q.x0, Q.y0 - 12, 12, INK)

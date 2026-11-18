import splinx.math as sm
from splinx import draw as sx

# The phase of z^n is n times the angle of z. So the domain colouring of z^n (each pixel coloured by arg z^n, computed
# per pixel by splinx.math) and a conic gradient through the phase loop, swept counter-clockwise and repeated n
# times (drawn by Splinx as one vector gradient), are the same picture.
INK, DIM = "#16143C", "#6B6F86"
S, Y, GAP = 144, 18, 18
STOPS = sm.phase_wheel_stops()

with sx.doc("bg-grad-phase-repeats", 680, 230):
    x = 18
    for n in (1, 3):
        # per pixel: the phase of z^n on the square [-1, 1]^2
        P = sx.Plot(x, Y, S, S, (-1, 1), (-1, 1))
        sm.domain_color(P, lambda z, n=n: z ** n, modulus=None, res=1.0)
        sx.rect(x, Y, S, S, fill=None, stroke=INK, width=0.6)
        sx.tex(rf"$\arg z^{n}$" if n > 1 else r"$\arg z$", x + S / 2, Y + S + 24, 13, INK, anchor="center")
        x += S + GAP
        # one conic gradient: the loop counter-clockwise from the right, n runs around the turn
        c = (x + S / 2, Y + S / 2)
        g = sx.gradient(STOPS, kind="conic", center=c, radius=S / 2, mirror=True, method="perceptual",
                        spread="repeat" if n > 1 else None, repeats=n if n > 1 else None)
        sx.rect(x, Y, S, S, fill=g, stroke=INK, width=0.6)
        sx.text(f"conic, {n} run" + ("s" if n > 1 else ""), x + S / 2, Y + S + 24, 13, DIM, anchor="center")
        x += S + 2.4 * GAP

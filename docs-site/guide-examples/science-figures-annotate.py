import numpy as np
from splinx import draw as sx

# the resonance curve of a driven, damped oscillator, annotated as a textbook figure would be
w0, gam = 1.0, 0.12
w = np.linspace(0.4, 1.6, 600)
A = 1 / np.sqrt((w0 ** 2 - w ** 2) ** 2 + (gam * w) ** 2)
phase = np.degrees(np.arctan2(gam * w, w0 ** 2 - w ** 2))
Amax = A.max()
half = w[A >= Amax / np.sqrt(2)]
BLUE, ORANGE, VIOLET, GREY = "#3B5BDB", "#E8590C", "#7048E8", "#868E96"

with sx.doc("science-figures-annotate", 440, 290):
    p = sx.Plot(52, 34, 340, 150, xlim=(0.4, 1.6), ylim=(0, 9.5))
    p.frame(xt=[(0.5, "$0.5\\,\\omega_0$"), (1, r"$\omega_0$"), (1.5, r"$1.5\,\omega_0$")], yt="auto", grid="y",
            xl=r"$\omega$", yl=r"$A/A_\mathrm{static}$")
    p.area(half, np.zeros_like(half), np.interp(half, w, A), VIOLET, op=12)   # the band inside the half-power width
    p.line(w, A, col=BLUE, w=1.4)

    # the peak, marked and labelled with an arrow
    k = int(np.argmax(A))
    p.dots([w[k]], [A[k]], r=2.2, col=BLUE)
    sx.arrow((float(p.X(1.2)), float(p.Y(8.6))), (float(p.X(w[k])) + 4, float(p.Y(A[k])) - 1), "#212529", w=0.7,
             head=3.5, bend=-20)
    p.text(r"$A_\mathrm{max} \approx Q$ at $\omega_r = \omega_0\sqrt{1 - \gamma^2/2\omega_0^2}$", 1.21, 8.6, size=7,
           dy=2.5)

    # the half-power width, as a brace under a dashed level
    lvl = Amax / np.sqrt(2)
    p.line([half[0], half[-1]], [lvl, lvl], col=VIOLET, w=0.8, dash=[3, 1.5])
    width_box = (float(p.X(half[0])), float(p.Y(lvl)) - 1, float(p.X(half[-1])), float(p.Y(lvl)) + 1)
    sx.brace(width_box, "bottom", r"$\Delta\omega = \gamma$", size=7, color=VIOLET)
    p.text(r"$A_\mathrm{max}/\sqrt{2}$", half[0] - 0.02, lvl, size=6.5, col=VIOLET, anchor="right", dy=-3)

    # the phase lag below, sharing the frequency axis; the point where it crosses 90° is circled
    q = sx.Plot(52, 214, 340, 56, xlim=(0.4, 1.6), ylim=(0, 180))
    q.frame(xt=[], yt=[(0, r"$0^\circ$"), (90, r"$90^\circ$"), (180, r"$180^\circ$")], grid="y", yl=r"$\varphi$")
    q.line(w, phase, col=ORANGE, w=1.3)
    sx.surround((float(q.X(1)) - 4, float(q.Y(90)) - 4, float(q.X(1)) + 4, float(q.Y(90)) + 4), pad=1,
                color=ORANGE, width=0.8, radius=4)
    q.text(r"in quadrature at $\omega_0$", 1.04, 70, size=6.5, col=ORANGE)
    p.text(r"$Q = \omega_0/\gamma = 8.3$", 0.45, 8.4, size=7.5, bg="#FFFFFF")

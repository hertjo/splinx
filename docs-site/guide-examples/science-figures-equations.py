import numpy as np
from splinx import draw as sx

# an equation whose terms are linked to the parts of the picture they describe, and a table of fitted values
t = np.linspace(0, 12, 600)
A0, gam, w = 1.0, 0.22, 2.2
x = A0 * np.exp(-gam * t) * np.cos(w * t)
BLUE, ORANGE, VIOLET = "#3B5BDB", "#E8590C", "#7048E8"

with sx.doc("science-figures-equations", 470, 250):
    eq = lambda: sx.tex(r"$x(t) = A_0\,e^{-\gamma t}\cos(\omega_d t)$", 30, 34, 13,
                        colors={r"e^{-\gamma t}": ORANGE, r"\omega_d": VIOLET})
    eq()
    p = sx.Plot(40, 96, 260, 120, xlim=(0, 12), ylim=(-1.1, 1.1))
    p.frame(xt="auto", yt="auto", grid="y", xl="$t$ (s)", yl="$x$ (mm)")
    p.line(t, x, col=BLUE, w=1.2)
    env = lambda: p.lines([(t, A0 * np.exp(-gam * t)), (t, -A0 * np.exp(-gam * t))], col=ORANGE, w=1.0, dash=[3, 1.5])
    env()
    # one period, between two successive maxima, marked so the frequency term can point at it
    T = 2 * np.pi / w
    period = (float(p.X(T)), float(p.Y(0.95)), float(p.X(2 * T)), float(p.Y(0.95)) + 2)
    B = sx.Brace(period, "top", color=VIOLET, width=0.6)
    B()
    sx.tex(r"$T_d = 2\pi/\omega_d$", period[2] + 6, period[1] - 4, 7, VIOLET, valign="middle", bg="#FFFFFF")
    sx.link(eq, r"e^{-\gamma t}", env, color=ORANGE, connector=False, glow=False)   # the colour alone ties them
    sx.link(eq, r"\omega_d", B.brace, color=VIOLET, glow=False)                   # and a connector to the period

    # the derivation beside it, aligned at the equals signs
    sx.tex(r"$\begin{aligned} & \ddot x + 2\gamma\dot x + \omega_0^2 x = 0 \\"
           r" \Rightarrow\ & \lambda^2 + 2\gamma\lambda + \omega_0^2 = 0 \\"
           r" \Rightarrow\ & \lambda = -\gamma \pm i\,\omega_d, \quad \omega_d = \sqrt{\omega_0^2 - \gamma^2}"
           r" \end{aligned}$", 318, 24, 8, valign="top")

    # fitted parameters as a table
    T_ = sx.Table([["$A_0$", "$1.003$", "$0.004$", "mm"], [r"$\gamma$", "$0.219$", "$0.002$", r"s$^{-1}$"],
                   [r"$\omega_d$", "$2.201$", "$0.001$", r"rad s$^{-1}$"], [r"$\omega_0$", "$2.212$", "$0.001$", r"rad s$^{-1}$"]],
                  330, 120, size=7.5, col_labels=["", "fit", r"$\pm\,\sigma$", "unit"], lines="header")
    T_()
    T_.highlight_row(2, color=VIOLET, opacity=14)()

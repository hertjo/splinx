import numpy as np
from splinx import draw as sx

# (a) The largest error over the 160 days of the SIR solution (R0 = 2.5, gamma = 0.1 per day, as in the tutorial)
# against the step h, on log axes, for fourth-order Runge-Kutta and forward Euler. The reference is Runge-Kutta
# with h = 0.0025 days. The errors fall as h^4 and h; the dashed line marks the tutorial's h = 0.05.
# (b) The infectious share with a step of 4 days: Runge-Kutta lies on the reference, Euler peaks early and high.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"
R0, GAMMA, I0, T = 2.5, 0.1, 1e-3, 160
beta = R0 * GAMMA
f = lambda y: np.array([-beta * y[0] * y[1], beta * y[0] * y[1] - GAMMA * y[1], GAMMA * y[1]])


def solve(h, method):
    """S, I, R at every step from 0 to T."""
    y, out = np.array([1 - I0, I0, 0.0]), []
    for _ in range(round(T / h) + 1):
        out.append(y)
        if method == "rk4":
            a = f(y); b = f(y + h / 2 * a); c = f(y + h / 2 * b); d = f(y + h * c)
            y = y + h / 6 * (a + 2 * b + 2 * c + d)
        else:
            y = y + h * f(y)
    return np.array(out)


HREF = 0.0025
ref = solve(HREF, "rk4")
HS = [4, 2, 1, 0.5, 0.25, 0.1, 0.05, 0.025]


def err(h, method):
    k = round(h / HREF)
    return np.abs(solve(h, method) - ref[::k]).max()


E = {m: np.array([err(h, m) for h in HS]) for m in ("rk4", "euler")}

with sx.doc("bg-sir-step-error", 660, 268):
    P = sx.Plot(52, 22, 290, 196, (np.log10(0.02), np.log10(5)), (-13, 0))
    P.frame(xt=[(np.log10(v), f"${v:g}$") for v in (0.05, 0.5, 5)] + [(np.log10(v), "") for v in (0.1, 1)],
            yt=[(v, f"$10^{{{v}}}$") for v in (-12, -8, -4, 0)], grid=False, size=12)
    h05 = np.log10(0.05)
    sx.line(P.X(h05), P.y0 + P.h, P.X(h05), P.y0 + 10, stroke=DIM, width=0.8, dash=[3, 2])
    for m, col, lab in (("rk4", BLUE, "Runge–Kutta"), ("euler", ORANGE, "Euler")):
        lx, ly = np.log10(HS), np.log10(E[m])
        P.line(lx, ly, col=col, w=1.6)
        P.dots(lx, ly, r=2.2, col=col)
        i = HS.index(0.05)
        e = int(np.floor(ly[i]))
        sx.tex(rf"${E[m][i] / 10.0 ** e:.0f} \times 10^{{{e}}}$", P.X(h05) + 7, P.Y(ly[i]) + 16, 12, col)
    sx.text("Runge–Kutta, error ∝ h⁴", P.X(np.log10(0.6)), P.Y(-11.2), 12, BLUE)
    sx.text("Euler, error ∝ h", P.X(np.log10(0.6)), P.Y(-3.6), 12, ORANGE)
    sx.tex("$h$ (days)", P.x0 + P.w + 6, P.y0 + P.h + 4, 13, DIM)
    sx.text("(a) largest error against the step", P.x0 + P.w / 2, 260, 13, DIM, anchor="center")

    Q = sx.Plot(420, 22, 186, 196, (0, 160), (0, 0.32))
    Q.frame(xt=[(v, f"${v}$") for v in (0, 80, 160)], yt=[(v, f"${v:g}$") for v in (0, 0.1, 0.2, 0.3)],
            grid=False, size=12)
    days = np.arange(0, T + 1e-9, HREF)
    Q.line(days, ref[:, 1], col=FAINT, w=4.0)
    for m, col in (("euler", ORANGE), ("rk4", BLUE)):
        Y = solve(4, m)
        Q.line(np.arange(Y.shape[0]) * 4, Y[:, 1], col=col, w=1.2)
        Q.dots(np.arange(Y.shape[0]) * 4, Y[:, 1], r=1.6, col=col)
    sx.tex("$I$", Q.x0 + 8, Q.y0 + 6, 13, INK)
    for k, (lab, col, wd) in enumerate((("reference", FAINT, 4.0), ("Runge–Kutta", BLUE, 1.4), ("Euler", ORANGE, 1.4))):
        y = Q.y0 + 8 + 17 * k
        sx.line(Q.X(100), y, Q.X(115), y, stroke=col, width=wd)
        sx.text(lab, Q.X(115) + 6, y, 12, INK, valign="middle")
    sx.text("days", Q.x0 + Q.w + 6, Q.y0 + Q.h + 4, 12, DIM)
    sx.text("(b) a step of 4 days", Q.x0 + Q.w / 2, 260, 13, DIM, anchor="center")

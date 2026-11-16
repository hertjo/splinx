import numpy as np
from splinx import draw as sx

# The SIR model of an epidemic: susceptible, infectious and recovered shares of a population.
def sir(R0, vaccinated=0.0, days=160, gamma=0.1, infected=1e-3, dt=0.05):
    """S, I, R once a day for `days` days, by fourth-order Runge-Kutta steps of dt days.

    A `vaccinated` share is immune from the start and stays outside the three groups."""
    beta = R0 * gamma
    f = lambda y: np.array([-beta * y[0] * y[1], beta * y[0] * y[1] - gamma * y[1], gamma * y[1]])
    y, out = np.array([1 - vaccinated - infected, infected, 0.0]), []
    per_day = round(1 / dt)
    for k in range(days * per_day + 1):
        if k % per_day == 0:
            out.append(y)
        a = f(y); b = f(y + dt / 2 * a); c = f(y + dt / 2 * b); d = f(y + dt * c)
        y = y + dt / 6 * (a + 2 * b + 2 * c + d)
    return np.array(out).T

S, I, R = sir(2.5)
days = np.arange(S.size)
peak = int(I.argmax())
COLS = {"susceptible": "#3B5BDB", "infectious": "#E8590C", "recovered": "#2B8A3E"}

with sx.doc("tut-interactive-1-model", 420, 220):
    P = sx.Plot(44, 18, 300, 160, (0, 160), (0, 1))
    P.frame(xt="auto", yt=[(0, "$0$"), (0.5, "$0.5$"), (1, "$1$")], grid="y")
    for (name, col), y in zip(COLS.items(), (S, I, R)):
        P.line(days, y, col=col, w=1.6)
        P.text(name, 163, float(y[-1]) + 0.012, size=7.5, col=col)
    P.dots([peak], [I[peak]], r=2.2, col=COLS["infectious"])
    P.text(f"peak: {I[peak]:.0%} on day {peak}", peak - 9, float(I[peak]) + 0.03, size=7, col="#343A40", anchor="right")
    sx.tex("days", 194, 202, 7.5, anchor="center")
    sx.rotate(lambda: sx.tex("share of population", 14, 98, 7.5, anchor="center", valign="middle"), -90)()
    sx.tex(r"$R_0 = 2.5,\ \gamma = 0.1\ \mathrm{d}^{-1}$", 335, 112, 7.5, anchor="right")

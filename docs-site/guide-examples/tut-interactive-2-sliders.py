import numpy as np
from splinx import draw as sx

# The same model with controls: run in the Script panel, each becomes a slider or a switch, and moving one
# runs the script again. Outside the app they take their defaults.
R0 = sx.slider("R0", 0.8, 5.0, 2.5, step=0.1, label="basic reproduction number")
v = sx.slider("vaccinated", 0.0, 0.9, 0.3, step=0.01, label="share vaccinated")
show_threshold = sx.checkbox("threshold", True, label="herd immunity threshold")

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

def final_size(R0, v):
    """The share ever infected, from z = (1 - v)(1 - exp(-R0 z)), by fixed-point iteration."""
    z = 1.0
    for _ in range(400):
        z = (1 - v) * (1 - np.exp(-R0 * z))
    return z

S, I, R = sir(R0, v)
days = np.arange(S.size)
COLS = {"susceptible": "#3B5BDB", "infectious": "#E8590C", "recovered": "#2B8A3E"}
vs = np.linspace(0, 0.9, 181)

with sx.doc("tut-interactive-2-sliders", 540, 230):
    # a: the epidemic over time
    A = sx.Plot(44, 22, 230, 160, (0, 160), (0, 1))
    A.frame(xt=[(0, "$0$"), (50, "$50$"), (100, "$100$"), (150, "$150$")],
            yt=[(0, "$0$"), (0.5, "$0.5$"), (1, "$1$")], grid="y")
    for (name, col), y in zip(COLS.items(), (S, I, R)):
        A.line(days, y, col=col, w=1.5)
    sx.legend([(name, col, "line") for name, col in COLS.items()], 112, 10, size=7, row=True)
    sx.tex("days", 159, 210, 7.5, anchor="center")
    sx.text("a", 10, 14, 11, "#16143C")

    # b: how many are ever infected, against the share vaccinated
    B = sx.Plot(352, 22, 170, 160, (0, 0.9), (0, 1))
    B.frame(xt=[(0, "$0$"), (0.3, "$0.3$"), (0.6, "$0.6$"), (0.9, "$0.9$")],
            yt=[(0, "$0$"), (0.5, "$0.5$"), (1, "$1$")], grid="y")
    B.line(vs, [final_size(R0, x) for x in vs], col="#343A40", w=1.4)
    if show_threshold and R0 > 1 and 1 - 1 / R0 < 0.9:
        vc = 1 - 1 / R0
        B.line([vc, vc], [0, 1], col="#868E96", w=0.8, dash=[3, 2])
        B.text(r"$v_c = 1 - 1/R_0$", vc + 0.02, 0.9, size=7.5, col="#495057")
    B.dots([v], [final_size(R0, v)], r=2.6, col="#E8590C")
    sx.tex("share vaccinated $v$", 437, 210, 7.5, anchor="center")
    sx.text("b", 318, 14, 11, "#16143C")
    sx.tex(rf"$R_0 = {R0:.1f}$", 522, 14, 8, anchor="right")
    sx.rotate(lambda: sx.tex("ever infected", 330, 102, 7.5, anchor="center", valign="middle"), -90)()

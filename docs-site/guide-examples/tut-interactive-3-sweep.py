import numpy as np
from splinx import draw as sx

# The explainer as an animation: the share vaccinated rises from 0 to 0.7 at R0 = 2.5, and both panels follow.
R0 = 2.5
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

COLS = {"susceptible": "#3B5BDB", "infectious": "#E8590C", "recovered": "#2B8A3E"}
vs = np.linspace(0, 0.9, 181)
v = sx.Value(0.0)
A = sx.Plot(44, 22, 230, 160, (0, 160), (0, 1))
B = sx.Plot(352, 22, 170, 160, (0, 0.9), (0, 1))

def static():
    A.frame(xt=[(0, "$0$"), (50, "$50$"), (100, "$100$"), (150, "$150$")],
            yt=[(0, "$0$"), (0.5, "$0.5$"), (1, "$1$")], grid="y")
    sx.legend([(name, col, "line") for name, col in COLS.items()], 112, 10, size=7, row=True)
    sx.tex("days", 159, 210, 7.5, anchor="center")
    B.frame(xt=[(0, "$0$"), (0.3, "$0.3$"), (0.6, "$0.6$"), (0.9, "$0.9$")],
            yt=[(0, "$0$"), (0.5, "$0.5$"), (1, "$1$")], grid="y")
    B.line(vs, [final_size(R0, x) for x in vs], col="#343A40", w=1.4)
    vc = 1 - 1 / R0
    B.line([vc, vc], [0, 1], col="#868E96", w=0.8, dash=[3, 2])
    B.text(r"$v_c = 1 - 1/R_0$", vc + 0.02, 0.9, size=7.5, col="#495057")
    sx.tex("share vaccinated $v$", 437, 210, 7.5, anchor="center")
    sx.rotate(lambda: sx.tex("ever infected", 330, 102, 7.5, anchor="center", valign="middle"), -90)()
    sx.tex(r"$R_0 = 2.5$", 522, 14, 8, anchor="right")

def epidemic():
    """Redrawn every frame from the current share vaccinated."""
    for (name, col), y in zip(COLS.items(), sir(R0, v())):
        A.line(np.arange(y.size), y, col=col, w=1.5)
    B.dots([v()], [final_size(R0, v())], r=2.6, col="#E8590C")
    sx.decimal(100 * v(), 44, 14, 9, digits=0, color="#16143C", prefix=r"$v = $", suffix=r"$\,\%$")

sx.slide("no vaccination")
sx.add(static)
sx.play(sx.FadeIn(epidemic), duration=0.8, label="epidemic")
sx.wait(1.0)
sx.slide("rising coverage")
sx.play(v.to(0.45), duration=4.0, ease="linear", label="to 45 %")
sx.wait(0.8)
sx.slide("past the threshold")
sx.play(v.to(0.7), duration=3.0, ease="linear", label="to 70 %")
sx.wait(1.2)

anim = sx.Anim("tut-interactive-3-sweep", 540, 230, fps=24)
anim.web(slides=True)       # a stand-alone HTML page: one scene per press of the arrow key
anim.mp4(workers=4)

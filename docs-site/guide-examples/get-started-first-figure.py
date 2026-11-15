import numpy as np
from splinx import draw as sx

steps = np.linspace(0, 100, 7)                   # training steps, in thousands
runs = {                                         # name: (final accuracy, rate, colour, dash)
    "Ours": (0.95, 0.055, "#C0392B", None),
    "Fine-tuned": (0.86, 0.035, "#2E86AB", None),
    "Linear probe": (0.73, 0.022, "#E0A030", [3, 2]),
}
x = np.linspace(0, 100, 200)

# One ACM column, 241 x 180 pt
with sx.doc("get-started-first-figure", 241, 180):
    P = sx.Plot(38, 12, 192, 138, (0, 100), (0.5, 1.0))
    P.frame(xt=[(v, f"{v}k") for v in range(0, 101, 20)],
            yt=[(v, f"{v:.2f}") for v in (0.5, 0.625, 0.75, 0.875, 1.0)],
            yl="Accuracy", grid=False)
    sx.tex("Training steps", 134, 172, 7.5, anchor="center")
    for name, (top, rate, col, dash) in runs.items():
        y = 0.5 + (top - 0.5) * (1 - np.exp(-rate * x))
        P.area(x, y - 0.015, y + 0.015, col, op=18)           # the spread over seeds
        P.line(x, y, col=col, w=1.3, dash=dash)
        P.dots(steps, 0.5 + (top - 0.5) * (1 - np.exp(-rate * steps)), r=1.6, col=col)
    sx.legend([(n, c, "dash" if d else "line") for n, (_, _, c, d) in runs.items()], 160, 112)

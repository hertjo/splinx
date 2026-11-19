import numpy as np
from splinx import draw as sx

# Five boxes drift past each other, the same motion in both panels. Left: each callout takes the clearest place
# in every frame on its own, and hops. Right: sx.callout's default, planned for the whole animation at once.
W, H, PANEL = 640, 280, 300
NAMES = ["Agent", "Vector DB", "Cache", "HR", "Small model"]
COLS = ["#C8643F", "#56789F", "#8A6AA8", "#6C9877", "#8C8378"]
rng = np.random.default_rng(2)
START = [(rng.uniform(60, PANEL - 60), rng.uniform(80, 230)) for _ in NAMES]
t = sx.Value(0.0)


def pos(i, u):
    x0, y0 = START[i]
    a = 2 * np.pi * u
    return x0 + 55 * np.sin(a + i), y0 + 40 * np.sin(1.3 * a + 2 * i)


def panel(x0, title, planned):
    sx.rect(x0, 40, PANEL, H - 50, radius=10, fill="#FBF8F3", stroke="#E4DACB", width=0.8)
    sx.text(title, x0 + PANEL / 2, 26, 12, "#3A342E", anchor="center", valign="middle", weight="semibold")
    for i in range(len(NAMES)):
        x, y = pos(i, t())
        sx.rect(x0 + x - 26, y - 15, 52, 30, radius=7, fill=COLS[i], stroke=None)
    for i, name in enumerate(NAMES):
        x, y = pos(i, t())
        sx.callout(name, x0 + x, y - 15, size=10, dist=16, planned=planned, key=f"{name} {planned}")


sx.background("#F3EEE6")
sx.add(lambda: panel(10, "Chosen in every frame", False), lambda: panel(W - PANEL - 10, "Planned for the whole animation", True))
sx.play(t.to(1), duration=8.0, ease="linear")
sx.Anim("animation-callouts", W, H, fps=24).mp4()

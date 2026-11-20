# Examples for splinx.anim.labels. Each cell starts with "# %% <name>" and runs on its own; the figure or video it
# writes is shown.

# %% callout
import numpy as np
from splinx import draw as sx

t = sx.Value(0.0)
spots = [(70, 70), (150, 110), (230, 80)]


def scene():
    for i, (x, y) in enumerate(spots):                      # three boxes sliding past each other
        dx = 40 * np.sin(2 * np.pi * t() + 2 * i)
        sx.rect(x + dx - 25, y - 14, 50, 28, radius=6, fill="#56789F", stroke=None)
    for i, (x, y) in enumerate(spots):
        dx = 40 * np.sin(2 * np.pi * t() + 2 * i)
        sx.callout(f"box {i + 1}", x + dx, y - 14, size=9)  # placed for the whole animation: it holds still


sx.add(scene)
sx.play(t.to(1), duration=4.0, ease="linear")
sx.Anim("callout", 300, 170, fps=12).mp4()

# %% keep_clear
import numpy as np
from splinx import draw as sx

with sx.doc("keep-clear", 260, 150):
    disc = np.c_[130 + 40 * np.cos(np.linspace(0, 2 * np.pi, 40)), 80 + 40 * np.sin(np.linspace(0, 2 * np.pi, 40))]
    sx.poly(disc, closed=True, fill="#F0D9C8", stroke=None)
    sx.keep_clear(disc)                                     # the disc is drawn as a path: say where it is
    sx.callout("a point inside", 130, 80, size=9)           # its label goes outside the disc

# %% plan_labels
import numpy as np
from splinx import draw as sx

t = sx.Value(0.0)                                           # two boxes that pass each other
sx.add(lambda: sx.rect(30 + 140 * t(), 70, 40, 24, fill="#C8643F", stroke=None))
sx.add(lambda: sx.rect(170 - 140 * t(), 70, 40, 24, fill="#6C9877", stroke=None))
sx.add(lambda: sx.callout("left", 50 + 140 * t(), 70, size=9))
sx.add(lambda: sx.callout("right", 190 - 140 * t(), 70, size=9))
sx.play(t.to(1), duration=3.0)
plan = sx.plan_labels(sx.Anim("plan-labels", 240, 140, fps=12))   # what an export does before its first frame
print({key: plan.changes[key] for key in plan.tracks})

# what it does: the place of the label "right" in each frame, planned for the whole animation (orange) against
# the cheapest place of each frame on its own (grey), which hops while the boxes pass
DIM, ORANGE, GREY = "#6B6F86", "#C4701F", "#A9ABBC"
U = np.asarray(plan.unary["right"])
ts = np.arange(len(U)) / plan.fps
greedy = U.argmin(1)
planned = [p for p, _ in plan.tracks["right"]]
with sx.doc("plan-labels", 420, 200):
    P = sx.Plot(60, 40, 330, 120, (0, 3), (-1, 21))
    P.frame(xt=[(k, f"${k}$") for k in range(4)], yt=[(v, f"${v}$") for v in (0, 10, 20)],
            xl="$t$ (s)", yl="place", size=9)
    step = lambda v: (np.repeat(ts, 2)[1:], np.repeat(np.asarray(v, float), 2)[:-1])   # noqa: E731
    P.line(*step(greedy), GREY, 1.2)
    P.line(*step(planned), ORANGE, 1.8)
    sx.text(f"each frame on its own: {int((np.diff(greedy) != 0).sum())} changes", float(P.X(1.75)),
            float(P.Y(15.5)), 9, DIM, bg="#FFFFFF")
    sx.text(f"planned: {plan.changes['right']} changes", float(P.X(0.1)), float(P.Y(19)) + 16, 9, ORANGE, bg="#FFFFFF")
    sx.text("place 0 is the preferred one, above the box", float(P.X(1.5)), 192, 9, DIM, anchor="center")

# %% label_plan
from splinx import draw as sx

print(sx.label_plan())                                      # None until an animation with callouts is drawn

# %% LabelPlan
import numpy as np
from splinx import draw as sx

t = sx.Value(0.0)
sx.add(lambda: sx.rect(30 + 140 * t(), 70, 40, 24, fill="#C8643F", stroke=None))
sx.add(lambda: sx.rect(170 - 140 * t(), 70, 40, 24, fill="#6C9877", stroke=None))
sx.add(lambda: sx.callout("left", 50 + 140 * t(), 70, size=9))
sx.add(lambda: sx.callout("right", 190 - 140 * t(), 70, size=9))
sx.play(t.to(1), duration=3.0)
plan = sx.plan_labels(sx.Anim("plan", 240, 140, fps=12))     # a LabelPlan
slot, opacity = plan.at("right", 1.5)                       # where the label is 1.5 s in, and how visible
print(slot, opacity)

# what it does: plan.unary["right"], the cost of each place (rows) in each frame (columns), darker is dearer;
# plan.tracks["right"], the path the plan takes through it (orange)
DIM, ORANGE = "#6B6F86", "#C4701F"
U = np.asarray(plan.unary["right"])[:, :24]
T, S = U.shape
finite = np.isfinite(U)
top = np.percentile(U[finite], 95) if finite.any() else 1.0
with sx.doc("label-plan-class", 420, 215):
    x0, y0, cw, ch = 50, 34, 330 / T, 6.0
    for j in range(S):
        for k in range(T):
            v = 1.0 if not finite[k, j] else min(U[k, j] / top, 1.0)
            g = int(round(250 - 170 * v))
            sx.rect(x0 + k * cw, y0 + j * ch, cw + 0.2, ch + 0.2, fill=f"#{g:02x}{g:02x}{min(255, g + 12):02x}", stroke=None)
    path = [(x0 + (k + 0.5) * cw, y0 + (p + 0.5) * ch) for k, (p, _) in enumerate(plan.tracks["right"]) if p is not None]
    sx.poly(path, stroke=ORANGE, width=1.8)
    sx.text("place", x0 - 8, y0 - 10, 9, DIM, anchor="right")
    sx.text("darker: dearer; darkest: not possible", x0 + T * cw, y0 - 10, 9, DIM, anchor="right")
    for j in (0, 10, 20):
        sx.text(str(j), x0 - 8, y0 + (j + 0.5) * ch + 3, 9, DIM, anchor="right")
    for s_ in range(4):
        sx.text(f"{s_} s", x0 + s_ * plan.fps * cw, y0 + S * ch + 14, 9, DIM, anchor="center")
    sx.text("the plan's path for \"right\"", x0 + 0.62 * T * cw, y0 + 19 * ch - 6, 9, ORANGE, anchor="center", bg="#FFFFFF")

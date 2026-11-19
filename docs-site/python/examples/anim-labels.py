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
from splinx import draw as sx

t = sx.Value(0.0)
sx.add(lambda: sx.rect(40 + 120 * t(), 60, 40, 24, fill="#C8643F", stroke=None))
sx.add(lambda: sx.rect(160 - 120 * t(), 66, 40, 24, fill="#6C9877", stroke=None))
sx.add(lambda: sx.callout("left", 60 + 120 * t(), 60, size=9))
sx.add(lambda: sx.callout("right", 180 - 120 * t(), 66, size=9))
sx.play(t.to(1), duration=3.0)
a = sx.Anim("plan-labels", 240, 140, fps=12)
plan = sx.plan_labels(a)                                    # what an export does before its first frame
with sx.doc("plan-labels", 240, 60):
    for i, key in enumerate(plan.tracks):
        sx.text(f"{key}: {plan.changes[key]} change(s) of place", 12, 22 + 20 * i, 10, "#1E1B18")

# %% label_plan
from splinx import draw as sx

print(sx.label_plan())                                      # None until an animation with callouts is drawn

# %% LabelPlan
from splinx import draw as sx

t = sx.Value(0.0)
sx.add(lambda: sx.rect(40 + 100 * t(), 70, 40, 24, fill="#8A6AA8", stroke=None))
sx.add(lambda: sx.callout("moving", 60 + 100 * t(), 70, size=9))
sx.play(t.to(1), duration=2.0)
plan = sx.plan_labels(sx.Anim("plan", 220, 140, fps=12))     # a LabelPlan
slot, opacity = plan.at("moving", 1.0)                      # where the label is one second in, and how visible
with sx.doc("label-plan-class", 220, 40):
    sx.text(f"at 1.0 s: place {slot}, opacity {opacity:.2f}", 12, 24, 10, "#1E1B18")

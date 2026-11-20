# Examples for splinx.anim.persist. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is
# shown.

# %% Scene
import numpy as np

from splinx import draw as sx
from splinx.anim import keys
from splinx.anim import persist as p

INK, DIM, BLUE, ORANGE, GREY = "#16143C", "#6B6F86", "#4757D6", "#C4701F", "#A9ABBC"
with p.Scene("persist-scene", 440, 220) as sc:
    dot = sx.circle(70, 40, 9, fill=BLUE, stroke=None)
    sc.play(p.fade_in(dot), duration=0.5)
    sc.play(p.move(dot, dx=300), duration=1.5, ease="smooth")
    sc.wait(0.5)
    sc.play(p.fade_out(dot), duration=0.5)
    print(sc.commit())                                   # {'keys': 8, 'expressions': 0, 'baked': 0}
    xs = [keys.value_at(dot, "x", t) / 300 for t in np.linspace(0, 3, 121)]
    ops = [keys.value_at(dot, "opacity", t) / 100 for t in np.linspace(0, 3, 121)]
    sx.session().ex("edit.clear", ids=[dot.id])

    # what it does: the keys the plays became, x and opacity against t as the engine plays them
    P = sx.Plot(60, 30, 330, 140, (0, 3), (0, 1.05))
    P.frame(xt=[(k, f"${k}$") for k in range(4)], yt=[(0, "$0$"), (1, "max")], xl="$t$ (s)", size=9)
    ts = np.linspace(0, 3, 121)
    P.line(ts, xs, BLUE, 1.6)
    P.line(ts, ops, ORANGE, 1.6, dash=[4, 3])
    sx.text("x (0 to 300 pt)", float(P.X(1.2)), float(P.Y(0.62)), 9, BLUE, anchor="right", bg="#FFFFFF")
    sx.text("opacity", float(P.X(2.62)), float(P.Y(0.5)), 9, ORANGE, bg="#FFFFFF")
    for name, t0, t1 in [("fade in", 0, 0.5), ("move", 0.5, 2.0), ("wait", 2.0, 2.5), ("fade out", 2.5, 3.0)]:
        sx.text(name, float(P.X((t0 + t1) / 2)), 200, 8.5, DIM, anchor="center")

# %% move
from splinx import draw as sx
from splinx.anim import keys
from splinx.anim import persist as p

DIM, BLUE, HAIR = "#6B6F86", "#4757D6", "#C9CCDA"
with p.Scene("persist-move", 440, 120) as sc:
    box = sx.rect(30, 40, 40, 40, radius=4, fill=BLUE, stroke=None)
    sc.play(p.move(box, dx=320, dy=0), duration=1.0, ease="smooth")
    sc.commit()
    # what it does: the box where the engine draws it at five times
    for t in (0.25, 0.5, 0.75, 1.0):
        x = 30 + keys.value_at(box, "x", t)
        sx.rect(x, 40, 40, 40, radius=4, fill=None, stroke=HAIR, width=1)
        sx.text(f"{t:g} s", x + 20, 100, 9, DIM, anchor="center")
    sx.text("0 s", 50, 100, 9, DIM, anchor="center")

# %% fade_in  [no picture]
from splinx import draw as sx
from splinx.anim import keys
from splinx.anim import persist as p

with p.Scene("persist-fade", 200, 100) as sc:
    dot = sx.circle(100, 50, 10)
    sc.wait(0.5)
    sc.play(p.fade_in(dot), duration=0.5)
    sc.commit()
    print([keys.value_at(dot, "opacity", t) for t in (0, 0.5, 0.75, 1.0)])   # hidden until it fades in

# %% fade_out  [no picture]
from splinx import draw as sx
from splinx.anim import keys
from splinx.anim import persist as p

with p.Scene("persist-fade-out", 200, 100) as sc:
    dot = sx.circle(100, 50, 10)
    sc.play(p.fade_out(dot), duration=1.0, ease="linear")
    sc.commit()
    print([keys.value_at(dot, "opacity", t) for t in (0, 0.5, 1.0)])

# %% move_to  [no picture]
from splinx import draw as sx
from splinx.anim import keys
from splinx.anim import persist as p

with p.Scene("persist-move-to", 200, 100) as sc:
    dot = sx.circle(40, 50, 10)
    sc.play(p.move_to(dot, x=120), duration=1.0)
    sc.commit()
    print(keys.value_at(dot, "x", 1.0))                  # 120: offsets from where it was drawn

# %% rotate  [no picture]
from splinx import draw as sx
from splinx.anim import keys
from splinx.anim import persist as p

with p.Scene("persist-rotate", 200, 100) as sc:
    bar = sx.rect(60, 45, 80, 10)
    sc.play(p.rotate(bar, 90), duration=1.0)
    sc.play(p.rotate(bar, 90), duration=1.0)             # by, from where it is then
    sc.commit()
    print(keys.value_at(bar, "rotation", 2.0))           # 180

# %% scale  [no picture]
from splinx import draw as sx
from splinx.anim import keys
from splinx.anim import persist as p

with p.Scene("persist-scale", 200, 100) as sc:
    dot = sx.circle(100, 50, 10)
    sc.play(p.scale(dot, 2.5), duration=1.0)
    sc.commit()
    print(keys.value_at(dot, "scale", 1.0))

# %% change  [no picture]
from splinx import draw as sx
from splinx.anim import keys
from splinx.anim import persist as p

with p.Scene("persist-change", 200, 100) as sc:
    ring = sx.circle(100, 50, 20, fill=None, stroke="#4757D6", width=1)
    sc.play(p.change(ring, "strokeWidth", 6), duration=1.0)
    sc.commit()
    print(keys.value_at(ring, "strokeWidth", 1.0))

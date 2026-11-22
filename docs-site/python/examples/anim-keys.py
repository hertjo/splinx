# Examples for splinx.anim.keys. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% key
import numpy as np

from splinx import draw as sx
from splinx.anim import keys

INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#4757D6", "#C4701F"
with sx.doc("keys-key", 440, 250):
    ball = sx.circle(30, 34, 7, fill=BLUE, stroke=None)
    keys.key(ball, "x", 0, 0)                            # smooth (the default) on the way to the next key
    keys.key(ball, "x", 1.5, 240, ease="out")            # 240 pt right at 1.5 s, then easing out
    keys.key(ball, "x", 2.5, 160)                        # and back to 160 pt
    print(keys.value_at(ball, "x", 0.75))                # halfway in time, halfway in x: 120.0

    # what it does: the ball at five times, and x against t as the engine plays it
    times = [0, 0.75, 1.5, 2, 2.5]
    for i, t in enumerate(times):
        x0 = 20 + 82 * i
        sx.rect(x0, 18, 74, 32, radius=3, fill=None, stroke="#C9CCDA", width=0.6)
        sx.line(x0 + 6, 43, x0 + 68, 43, stroke="#C9CCDA", width=0.6)
        if i:
            sx.circle(x0 + 10 + 0.2 * keys.value_at(ball, "x", t), 34, 7, fill=BLUE, stroke=None)
        sx.text(f"t = {t:g} s", x0 + 37, 64, 9, DIM, anchor="center")
    P = sx.Plot(60, 92, 330, 118, (-0.12, 3), (-25, 260))
    P.frame(xt=[(k, f"${k}$") for k in range(4)], yt=[(v, f"${v}$") for v in (0, 80, 160, 240)],
            xl="$t$ (s)", yl="$x$ (pt)", size=9)
    ts = np.linspace(0, 3, 151)
    P.line(ts, [keys.value_at(ball, "x", t) for t in ts], BLUE, 1.6)
    for k in keys.listing(ball)["tracks"][0]["keys"]:
        X, Y = float(P.X(k["t"])), float(P.Y(k["value"]))
        sx.poly(np.array([[X, Y - 5], [X + 5, Y], [X, Y + 5], [X - 5, Y]]), True, fill=ORANGE, stroke="#FFFFFF", width=1)
    sx.text("smooth", float(P.X(0.62)), float(P.Y(150)), 9, DIM, anchor="right", bg="#FFFFFF")
    sx.text("out", float(P.X(2.05)), float(P.Y(232)), 9, DIM, bg="#FFFFFF")
    sx.text("keys", float(P.X(2.5)), float(P.Y(160)) - 9, 9, ORANGE, anchor="center", bg="#FFFFFF")

# %% expression
import numpy as np

from splinx import draw as sx
from splinx.anim import keys

INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#4757D6", "#C4701F"
with sx.doc("keys-expression", 440, 200):
    ball = sx.circle(320, 16, 5, fill=BLUE, stroke=None)
    keys.key(ball, "x", 0, 0, ease="linear")
    keys.key(ball, "x", 2, 240)                          # keyed: 240 pt right over two seconds
    keys.expression(ball, "x", "value + 20 * sin(tau * t)")   # a wobble of 20 pt about the keyed move
    print([round(keys.value_at(ball, "x", t), 1) for t in (0, 0.25, 0.5, 0.75)])

    # what it does: the keyed value (blue) and what the expression makes of it (orange), against t
    ts = np.linspace(0, 2.5, 201)
    moved = [keys.value_at(ball, "x", t) for t in ts]
    keys.expression(ball, "x", None)                     # without it: the keys alone
    keyed = [keys.value_at(ball, "x", t) for t in ts]
    P = sx.Plot(60, 30, 330, 130, (-0.1, 2.5), (-35, 270))
    P.frame(xt=[(k / 2, f"${k / 2:g}$") for k in range(6)], yt=[(v, f"${v}$") for v in (0, 120, 240)],
            xl="$t$ (s)", yl="$x$ (pt)", size=9)
    P.line(ts, keyed, BLUE, 1.2, dash=[4, 3])
    P.line(ts, moved, ORANGE, 1.6)
    for k in keys.listing(ball)["tracks"][0]["keys"]:
        X, Y = float(P.X(k["t"])), float(P.Y(k["value"]))
        sx.poly(np.array([[X, Y - 5], [X + 5, Y], [X, Y + 5], [X - 5, Y]]), True, fill=BLUE, stroke="#FFFFFF", width=1)
    sx.text("the ball's x", 330, 19, 9, DIM)
    sx.text("value (the keys)", float(P.X(1.38)), float(P.Y(118)), 9, BLUE, bg="#FFFFFF")
    sx.text("value + 20 sin(τt)", float(P.X(0.9)), float(P.Y(170)), 9, ORANGE, anchor="right", bg="#FFFFFF")

# %% check
from splinx import draw as sx
from splinx.anim import keys

INK, DIM, BLUE, RED, GREEN = "#16143C", "#6B6F86", "#4757D6", "#C8323F", "#2F8F5B"
with sx.doc("keys-check", 400, 130):
    ball = sx.circle(44, 55, 4, fill=BLUE, stroke=None)
    bad = keys.check("value + wiggle(", ball, "x")       # the error, with its line and column
    good = keys.check("wiggle(2, 6)", ball, "x", t=1.5)  # ok, and the value it gives then
    print(bad)
    print(good)

    # what it does: each formula as checked, the error's column marked under it
    mono, size = "JetBrains Mono", 12
    cw = sx.textw("0", size, font=mono)
    sx.text("✓", 20, 40, 14, GREEN)
    sx.text("wiggle(2, 6)", 40, 40, size, INK, font=mono)
    sx.text(f"x of the ball at t = 1.5 s: {good['value']:.2f}".replace("-", "−"), 54, 58, 9.5, DIM)
    sx.text("✗", 20, 92, 14, RED)
    sx.text("value + wiggle(", 40, 92, size, INK, font=mono)
    sx.text("^", 40 + (bad["column"] - 1) * cw, 106, size, RED, font=mono)
    sx.text(f"line {bad['line']}, column {bad['column']}: {bad['error']}", 40, 122, 9.5, RED)

# %% language  [no picture]
from splinx import draw as sx
from splinx.anim import keys

with sx.doc("keys-language", 300, 90):
    lang = keys.language()
    print([n["name"] for n in lang["names"]])
    print(", ".join(f["name"] for f in lang["functions"]))

# %% value_at
import numpy as np

from splinx import draw as sx
from splinx.anim import keys

INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#4757D6", "#C4701F"
with sx.doc("keys-value-at", 400, 200):
    bar = sx.rect(280, 14, 24, 5, fill=BLUE, stroke=None)
    keys.key(bar, "rotation", 0, 0)
    keys.key(bar, "rotation", 3, 360)                    # one turn in three seconds, smooth at both ends
    v = keys.value_at(bar, "rotation", 1)
    print(round(v, 1))                                   # 93.3: a third of the time, a little over a quarter turn

    # what it does: rotation against t, and the value at t = 1 s read off it
    P = sx.Plot(60, 30, 300, 130, (0, 3), (0, 380))
    P.frame(xt=[(k, f"${k}$") for k in range(4)], yt=[(r, f"${r}$") for r in (0, 90, 180, 270, 360)],
            xl="$t$ (s)", yl="rotation ($^\\circ$)", size=9)
    sx.text("the bar's rotation", 310, 19, 9, DIM)
    ts = np.linspace(0, 3, 151)
    P.line(ts, [keys.value_at(bar, "rotation", t) for t in ts], BLUE, 1.6)
    X, Y = float(P.X(1)), float(P.Y(v))
    sx.line(X, float(P.Y(0)), X, Y, stroke=ORANGE, width=0.8, dash=[3, 2])
    sx.line(float(P.X(0)), Y, X, Y, stroke=ORANGE, width=0.8, dash=[3, 2])
    sx.circle(X, Y, 3.5, fill=ORANGE, stroke=None)
    sx.text(f"value_at(bar, \"rotation\", 1) = {v:.1f}", X + 10, Y + 16, 9.5, ORANGE, bg="#FFFFFF")

# %% settings  [no picture]
from splinx import draw as sx
from splinx.anim import keys

with sx.doc("keys-settings", 300, 90):
    print(keys.settings(duration=4, fps=30, loop=True, work_area=(1, 3)))

# %% listing
from splinx import draw as sx
from splinx.anim import keys

INK, DIM, HAIR = "#16143C", "#6B6F86", "#C9CCDA"
with sx.doc("keys-listing", 420, 112):
    ball = sx.circle(25, 14, 5, fill="#4757D6", stroke=None)
    keys.key(ball, "opacity", 0, 0)
    keys.key(ball, "opacity", 1, 100, ease="out")
    keys.expression(ball, "x", "40 * t")
    got = keys.listing(ball)
    print(got)

    # what it returns: the timeline's settings, then one row per track with its keys and its expression
    sx.text(f"the ball, object {got['tracks'][0]['id']}: {got['duration']:g} s at {got['fps']:g} fps", 36, 17, 9.5, INK)
    cols = [20, 90, 310]
    for x, head in zip(cols, ("property", "keys (time → value, ease)", "expression")):
        sx.text(head, x, 44, 9, DIM)
    sx.line(20, 51, 400, 51, stroke=HAIR, width=0.6)
    for i, tr in enumerate(got["tracks"]):
        ks = "    ".join(f"{k['t']:g} s → {k['value']:g}, {k['ease']}" for k in tr["keys"]) or "–"
        for x, cell in zip(cols, (tr["prop"], ks, tr.get("expr") or "–")):
            sx.text(cell, x, 70 + 20 * i, 10, INK)

# %% clear
import numpy as np

from splinx import draw as sx
from splinx.anim import keys

INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#4757D6", "#C4701F"
with sx.doc("keys-clear", 470, 210):
    ball = sx.circle(55, 14, 5, fill=BLUE, stroke=None)
    keys.key(ball, "x", 0, 0)
    keys.key(ball, "x", 2, 120)
    keys.expression(ball, "y", "30 * sin(tau * t)")
    ts = np.linspace(0, 2, 101)
    before = {p: [keys.value_at(ball, p, t) for t in ts] for p in ("x", "y")}
    print(keys.clear(ball, "y"))                         # {'removed': 1}: the y track goes, x stays
    after = {p: [keys.value_at(ball, p, t) for t in ts] for p in ("x", "y")}

    # what it does: x and y against t, before and after the call
    sx.text("the ball: x and y against t", 65, 17, 9.5, INK)
    for x0, title, vals in ((50, "before", before), (270, "after clear(ball, \"y\")", after)):
        P = sx.Plot(x0, 60, 170, 110, (0, 2), (-40, 130))
        P.frame(xt=[(k, f"${k}$") for k in range(3)], yt=[(v, f"${v}$") for v in (-30, 0, 60, 120)],
                xl="$t$", size=9)
        P.line(ts, vals["x"], BLUE, 1.5)
        P.line(ts, vals["y"], ORANGE, 1.5)
        sx.text(title, x0, 44, 9.5, DIM)
        sx.text("x", float(P.X(2)) + 5, float(P.Y(vals["x"][-1])) + 3, 9.5, BLUE)
        sx.text("y", float(P.X(2)) + 5, float(P.Y(vals["y"][-1])) + 10, 9.5, ORANGE)

# %% easy_ease
from splinx import draw as sx
from splinx.anim import keys

# x over two seconds through three keys, linear (grey) and after Easy Ease (blue): flat at every key
with sx.doc("keys-easy-ease", 320, 150):
    ball = sx.circle(-20, -20, 2, fill=None, stroke=None)
    for t, x in ((0, 0), (1, 60), (2, 100)):
        keys.key(ball, "x", t, x, ease="linear")
    before = [keys.value_at(ball, "x", k / 50) for k in range(101)]
    print(keys.easy_ease(ball, "x"))
    after = [keys.value_at(ball, "x", k / 50) for k in range(101)]
    X, Y = (lambda k: 30 + 2.6 * k), (lambda v: 130 - 1.1 * v)
    sx.poly([(X(k), Y(v)) for k, v in enumerate(before)], stroke="#C9CCDA", width=2)
    sx.poly([(X(k), Y(v)) for k, v in enumerate(after)], stroke="#3B5BDB", width=2)
    for k, v in ((0, 0), (50, 60), (100, 100)):
        sx.circle(X(k), Y(v), 3.5, fill="#E8590C", stroke=None)
    sx.text("x over 2 s: linear (grey), Easy Ease (blue)", 30, 146, 9, "#6B6F86")

# %% rove
from splinx import draw as sx
from splinx.anim import keys

# keys one second apart on pieces of 120, 30 and 90 pt; after rove, the frames (dots, 12 a second) fall evenly
with sx.doc("keys-rove", 320, 110):
    dot = sx.circle(-20, -20, 2, fill=None, stroke=None)
    path = [(20, 80), (140, 80), (140, 50), (230, 50)]
    for k, (x, y) in enumerate(path):
        keys.key(dot, "x", k, x + 20, ease="linear")
        keys.key(dot, "y", k, y + 20, ease="linear")
    keys.motion_path(dot, mode="corner")                   # straight pieces, as drawn below
    print(keys.rove(dot))
    sx.poly(path, stroke="#C9CCDA", width=2)
    for f in range(37):
        x, y = keys.value_at(dot, "x", f / 12) - 20, keys.value_at(dot, "y", f / 12) - 20
        sx.circle(x, y, 2, fill="#3B5BDB", stroke=None)

# %% motion_path
from splinx import draw as sx
from splinx.anim import keys

INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#62667E", "#C9CCDA", "#3B5BDB", "#E8590C"
PTS = [(0, 30, 120), (1, 130, 30), (2, 230, 120), (3, 330, 30)]
with sx.doc("keys-motion-path", 400, 170):
    dot = sx.circle(-500, 0, 2, fill=None, stroke=None)    # off the page: only its positions are drawn
    for t, x, y in PTS:
        keys.key(dot, "x", t, x, ease="linear")
        keys.key(dot, "y", t, y, ease="linear")
    path = keys.motion_path(dot)[0]                         # auto keys: a smooth curve through every point
    print([k["out"] for k in path["keys"]])                 # [[16.6667, -15.0], [33.3333, 0.0], [33.3333, 0.0], [16.6667, -15.0]]
    keys.motion_path(dot, t=1, tangent_out=(50, 40))        # bend the stretch after the second key by hand

    # what it does: the positions the engine gives, 20 a second, through the keys; the straight lines are corners
    sx.poly([(x + 20, y + 10) for _, x, y in PTS], stroke=FAINT, width=1.4, dash=(4, 3))
    for f in range(61):
        x, y = keys.value_at(dot, "x", f / 20), keys.value_at(dot, "y", f / 20)
        sx.circle(x + 20, y + 10, 1.8, fill=BLUE, stroke=None)
    ks = keys.motion_path(dot)[0]["keys"]
    for i, k in enumerate(ks):
        px, py = k["x"] + 20, k["y"] + 10
        sides = ([k["in"]] if i else []) + ([k["out"]] if i + 1 < len(ks) else [])   # the ends have one side
        for hx, hy in sides:
            sx.line(px, py, px + hx, py + hy, stroke=ORANGE, width=1)
            sx.rect(px + hx - 2.5, py + hy - 2.5, 5, 5, fill=ORANGE, stroke=None)
        sx.circle(px, py, 4, fill="#FFFFFF", stroke=INK, width=1.4)

# %% velocity
import numpy as np

from splinx import draw as sx
from splinx.anim import keys

INK, DIM, FAINT, BLUE = "#16143C", "#62667E", "#C9CCDA", "#3B5BDB"
with sx.doc("keys-velocity", 440, 230):
    ball = sx.circle(-500, 0, 2, fill=None, stroke=None)    # off the page: drawn below from its values
    for t, x in [(0, 0), (1, 150), (3, 300)]:
        keys.key(ball, "x", t, x, ease="smooth")
    ts = np.linspace(0, 3, 301)
    speed = lambda: np.gradient([keys.value_at(ball, "x", t) for t in ts], ts)
    before = speed()
    print(keys.velocity(ball, "x", 1))                     # [{… 'in': {'speed': 0.0, …}, 'out': {'speed': 0.0, …}}]
    print(keys.velocity(ball, "x", 1, speed_out=80, continuous=True))   # in and out: 80 pt/s

    # what it does: frames of the ball (a dot every 0.1 s), then its speed before (grey) and after (blue)
    X = lambda t: 110 + 100 * t
    label = lambda y, s, c=DIM: sx.text(s.upper(), 92, y + 4, 8, c, anchor="right", weight="bold", tracking=1)
    label(30, "frames")
    for t in (0.5, 1.5, 2.5):
        sx.rect(X(t) - 46, 12, 92, 36, radius=4, fill="#FFFFFF", stroke=FAINT, width=0.8)
        sx.line(X(t) - 40, 30, X(t) + 40, 30, stroke=FAINT, width=0.8)
        for k in range(int(t * 10) + 1):
            sx.circle(X(t) - 40 + 0.26 * keys.value_at(ball, "x", k / 10), 30, 1.3, fill=BLUE, stroke=None)
        sx.circle(X(t) - 40 + 0.26 * keys.value_at(ball, "x", t), 30, 3.5, fill=BLUE, stroke=None)
        sx.text(f"{t:g}", X(t), 60, 8, DIM, anchor="center")
    label(125, "speed")
    Y = lambda v: 180 - v * 0.42
    sx.poly([(X(t), Y(v)) for t, v in zip(ts, before)], stroke=DIM, width=1.2, dash=(4, 3), fill=None)
    sx.poly([(X(t), Y(v)) for t, v in zip(ts, speed())], stroke=BLUE, width=2, fill=None)
    sx.line(X(0), 180, X(3), 180, stroke=FAINT, width=0.8)
    for t in range(4):
        sx.text(f"{t} s", X(t), 196, 8, DIM, anchor="center")

# %% auto_bezier
import numpy as np

from splinx import draw as sx
from splinx.anim import keys

INK, DIM, FAINT, BLUE = "#16143C", "#62667E", "#C9CCDA", "#3B5BDB"
with sx.doc("keys-auto-bezier", 440, 230):
    ball = sx.circle(-500, 0, 2, fill=None, stroke=None)    # off the page: drawn below from its values
    for t, x in [(0, 0), (1, 100), (2, 200), (3, 300)]:
        keys.key(ball, "x", t, x, ease="smooth")
    ts = np.linspace(0, 3, 301)
    speed = lambda: np.gradient([keys.value_at(ball, "x", t) for t in ts], ts)
    before = speed()
    print(keys.auto_bezier(ball))                           # {'changed': 2}

    # what it does: the ball no longer stops at 1 s and 2 s; frames (a dot every 0.1 s), then speed before and after
    X = lambda t: 110 + 100 * t
    label = lambda y, s, c=DIM: sx.text(s.upper(), 92, y + 4, 8, c, anchor="right", weight="bold", tracking=1)
    label(30, "frames")
    for t in (0.5, 1.5, 2.5):
        sx.rect(X(t) - 46, 12, 92, 36, radius=4, fill="#FFFFFF", stroke=FAINT, width=0.8)
        sx.line(X(t) - 40, 30, X(t) + 40, 30, stroke=FAINT, width=0.8)
        for k in range(int(t * 10) + 1):
            sx.circle(X(t) - 40 + 0.26 * keys.value_at(ball, "x", k / 10), 30, 1.3, fill=BLUE, stroke=None)
        sx.circle(X(t) - 40 + 0.26 * keys.value_at(ball, "x", t), 30, 3.5, fill=BLUE, stroke=None)
        sx.text(f"{t:g}", X(t), 60, 8, DIM, anchor="center")
    label(125, "speed")
    Y = lambda v: 180 - v * 0.6
    sx.poly([(X(t), Y(v)) for t, v in zip(ts, before)], stroke=DIM, width=1.2, dash=(4, 3), fill=None)
    sx.poly([(X(t), Y(v)) for t, v in zip(ts, speed())], stroke=BLUE, width=2, fill=None)
    sx.line(X(0), 180, X(3), 180, stroke=FAINT, width=0.8)
    for t in range(4):
        sx.text(f"{t} s", X(t), 196, 8, DIM, anchor="center")

# %% wobble
from splinx import draw as sx
from splinx.anim import keys
from splinx.draw import session

DIM, FAINT, BLUE, ORANGE = "#62667E", "#C9CCDA", "#3B5BDB", "#E8590C"
with sx.doc("keys-wobble", 940, 170):
    blob = sx.circle(-500, 0, 20, fill=BLUE, stroke=None)       # off the page: the wobbling one
    print(keys.wobble(blob, speed=2, size=8))                     # [{'id': …, 'effect': 'distort.roughen', 'speed': 2.0}]
    print(keys.value_at(blob, "effect:distort.roughen:/phase", 0.75))   # 1.5: speed × t

    # what it does every quarter second: the roughen outline drifting on, and a zig zag's ridges travelling
    def fx(obj, effect, params):
        session().flush()
        session().ex("effect.apply", ids=[obj.id], effect=effect, params=params)

    for k in range(6):
        t, cx = k / 4, 170 + 130 * k
        sx.rect(cx - 40, 10, 80, 80, radius=5, fill=None, stroke=FAINT, width=0.9)
        fx(sx.circle(cx, 50, 24, fill=BLUE, stroke=None), "distort.roughen", {"size": 8, "detail": 4, "phase": 2 * t})
        sx.rect(cx - 40, 100, 80, 36, radius=5, fill=None, stroke=FAINT, width=0.9)
        fx(sx.line(cx - 30, 118, cx + 30, 118, stroke=ORANGE, width=1.6), "distort.zigZag",
           {"size": 5, "ridges": 6, "phase": 2 * t})
        sx.text(f"{t:g} s", cx, 154, 10, DIM, anchor="center")
    sx.text("ROUGHEN", 115, 54, 9.5, DIM, anchor="right", weight="bold")
    sx.text("ZIG ZAG", 115, 122, 9.5, DIM, anchor="right", weight="bold")

# %% puppet
from splinx import draw as sx
from splinx.anim import keys

DIM, BLUE, ORANGE = "#62667E", "#3B5BDB", "#E8590C"
with sx.doc("keys-puppet", 960, 150):
    arm = sx.rect(-600, 0, 160, 18, fill=BLUE, stroke=None)        # off the page: the keyed one
    keys.puppet(arm, pins=[(-592, 9), (-520, 9), (-448, 9)])
    keys.puppet(arm, pin=2, to=(-448, 9), t=0)
    print(keys.puppet(arm, pin=2, to=(-458, -51), t=1)[0]["pins"][2])   # {'x': -448.0, 'y': 9.0, 'at': [-458.0, -51.0], 'keyed': True}
    # what it does: the arm with its end pin where the keys put it at 0, 0.25, 0.5, 0.75 and 1 s
    for k, f in enumerate((0, 0.25, 0.5, 0.75, 1)):
        x0 = 30 + 190 * k
        bar = sx.rect(x0, 92, 160, 18, fill=BLUE, stroke=None)
        u = 3 * f * f - 2 * f ** 3
        pins = keys.puppet(bar, pins=[(x0 + 8, 101), (x0 + 80, 101), (x0 + 152, 101)])
        keys.puppet(bar, pin=2, to=(x0 + 152 - 10 * u, 101 - 60 * u))
        sx.text(f"{f:g} s", x0 + 80, 140, 9, DIM, anchor="center")

# %% particles
import os
import tempfile

import numpy as np

from splinx import draw as sx
from splinx.anim import frames, keys

DIM = "#62667E"
tmp = tempfile.mkdtemp()
with sx.doc("fountain", 200, 160, out=tmp):
    dot = sx.circle(100, 150, 4, fill="#3B5BDB", stroke=None)
    out = keys.particles(dot, rate=20, speed=170, spread=50, gravity=300, life=1.4, size=9, sizeEnd=5, t=1)
    print(out[0]["alive"])                                            # how many particles are alive at 1 s
    keys.settings(duration=2, fps=30)
    for i, t in enumerate((0.25, 0.5, 1, 1.5, 2)):
        frames.render_frames(os.path.join(tmp, f"f{i}"), format="ppm", fps=1, start=t, end=t, scale=1)


def ppm(path):
    head = open(path, "rb").read().split(b"\n", 3)
    w, h = map(int, head[1].split())
    return np.frombuffer(head[3], np.uint8).reshape(h, w, 3)


# what it does: the frames at 0.25, 0.5, 1, 1.5 and 2 s, each worked out from its time alone
with sx.doc("keys-particles", 960, 190):
    for i, t in enumerate((0.25, 0.5, 1, 1.5, 2)):
        x0 = 20 + 190 * i
        sx.rect(x0, 10, 170, 136, radius=5, fill="#FFFFFF", stroke="#C9CCDA", width=0.9)
        sx.image(ppm(os.path.join(tmp, f"f{i}", "f-00001.ppm")), x0 + 1, 11, 168, 134, smooth=True)
        sx.text(f"{t:g} s", x0 + 85, 170, 9, DIM, anchor="center")

# %% echo
from splinx import draw as sx
from splinx.anim import keys

DIM, FAINT, BLUE = "#62667E", "#C9CCDA", "#3B5BDB"
with sx.doc("keys-echo", 440, 120):
    ball = sx.circle(-500, 0, 2, fill=None, stroke=None)    # off the page: drawn below from its values
    keys.key(ball, "x", 0, 0, ease="out")
    keys.key(ball, "x", 1, 300)
    print(keys.echo(ball, copies=5, interval=0.08))         # [{'id': …, 'copies': 5, 'interval': 0.08, 'opacity': 50.0, 'decay': 70.0}]

    # what it does: at 0.1, 0.3 and 0.6 s the ball and its five copies, each where the ball was 0.08 s earlier
    tint = lambda a: "#" + "".join(f"{round(255 - (255 - c) * a):02X}" for c in (0x3B, 0x5B, 0xDB))
    for i, t in enumerate((0.1, 0.3, 0.6)):
        y = 22 + 34 * i
        sx.text(f"{t:g} s", 70, y + 3, 8, DIM, anchor="right")
        sx.line(80, y, 410, y, stroke=FAINT, width=0.8)
        for k in range(5, 0, -1):
            if t - 0.08 * k >= 0:
                sx.circle(95 + keys.value_at(ball, "x", t - 0.08 * k), y, 7, fill=tint(0.5 * 0.7 ** (k - 1)), stroke=None)
        sx.circle(95 + keys.value_at(ball, "x", t), y, 7, fill=BLUE, stroke=None)

# %% wiggle
from splinx import draw as sx
from splinx.anim import keys

DIM, FAINT, BLUE = "#62667E", "#C9CCDA", "#3B5BDB"
with sx.doc("keys-wiggle", 440, 150):
    bee = sx.circle(-500, 0, 2, fill=None, stroke=None)     # off the page: drawn below from its values
    keys.key(bee, "x", 0, 0, ease="linear")
    keys.key(bee, "x", 2, 300)
    print(keys.wiggle(bee, "position", frequency=6, amount=14, seed=4))   # [{'id': …, 'added': 11}]

    # what it does: frames at 0.6, 1.2 and 2 s, the path so far (a dot every 0.05 s) wandering about the line
    sx.text("FRAMES", 62, 78, 8, DIM, anchor="right", weight="bold", tracking=1)
    for i, t in enumerate((0.6, 1.2, 2.0)):
        x0 = 80 + 120 * i
        sx.rect(x0, 30, 110, 90, radius=4, fill="#FFFFFF", stroke=FAINT, width=0.8)
        sx.line(x0 + 6, 75, x0 + 104, 75, stroke=FAINT, width=0.8)
        X = lambda tt: (x0 + 6 + 0.327 * keys.value_at(bee, "x", tt), 75 + keys.value_at(bee, "y", tt))
        for k in range(int(t * 20) + 1):
            sx.circle(*X(k / 20), 1.2, fill=BLUE, stroke=None)
        sx.circle(*X(t), 4, fill=BLUE, stroke=None)
        sx.text(f"{t:g} s", x0 + 55, 138, 8, DIM, anchor="center")

# %% smooth
import numpy as np

from splinx import draw as sx
from splinx.anim import keys

DIM, FAINT, BLUE = "#62667E", "#C9CCDA", "#3B5BDB"
with sx.doc("keys-smooth", 440, 170):
    box = sx.rect(-500, 0, 10, 10, fill=BLUE, stroke=None)  # off the page: only its values are drawn
    rng = np.random.default_rng(2)
    for k in range(31):                                     # a jittery recording: a key every frame for a second
        u = k / 30
        keys.key(box, "x", u, 200 * u * u * (3 - 2 * u) + rng.normal(0, 1.5), ease="linear")
    ts = np.linspace(0, 1, 121)
    before = [keys.value_at(box, "x", t) for t in ts]
    print(keys.smooth(box, "x", tolerance=3))                # [{'id': …, 'before': 31, 'after': …}]

    # what it does: the recorded x (grey) and the few keys left (blue, diamonds)
    X, Y = (lambda t: 90 + 320 * t), (lambda v: 150 - 0.62 * v)
    sx.text("X", 72, 90, 8, DIM, anchor="right", weight="bold", tracking=1)
    sx.poly([(X(t), Y(v)) for t, v in zip(ts, before)], stroke=DIM, width=1, fill=None)
    sx.poly([(X(t), Y(keys.value_at(box, "x", t))) for t in ts], stroke=BLUE, width=2, fill=None)
    for k in keys.listing(box)["tracks"][0]["keys"]:
        cx, cy = X(k["t"]), Y(k["value"])
        sx.poly([(cx, cy - 4), (cx + 4, cy), (cx, cy + 4), (cx - 4, cy)], closed=True, fill=BLUE, stroke="#FFFFFF", width=1)
    for t in (0, 0.5, 1):
        sx.text(f"{t:g} s", X(t), 166, 8, DIM, anchor="center")

# %% sketch
import math

from splinx import draw as sx
from splinx.anim import keys

DIM, FAINT, BLUE = "#62667E", "#C9CCDA", "#3B5BDB"
with sx.doc("keys-sketch", 440, 170):
    dot = sx.circle(-500, 0, 4, fill=None, stroke=None)     # off the page, centre (-500, 0): drawn below
    pts = [(k / 30, -500 + 160 + 120 * math.cos(math.pi * k / 30), 85 + 60 * math.sin(2 * math.pi * k / 30))
           for k in range(31)]                              # a recorded drag: 31 points in a second
    print(keys.sketch(dot, pts, tolerance=1))                # {'keys': …, 'from': 0.0, 'to': 1.0}

    # what it does: the drag (grey dots) and the path the keys make (blue), the keys as diamonds
    sx.text("PAGE", 62, 89, 8, DIM, anchor="right", weight="bold", tracking=1)
    P = lambda t: (keys.value_at(dot, "x", t) + 60, keys.value_at(dot, "y", t))   # its centre is at x = −500
    for _, x, y in pts:
        sx.circle(x + 500 + 60, y, 1.8, fill=FAINT, stroke=None)
    sx.poly([P(k / 120) for k in range(121)], stroke=BLUE, width=1.8, fill=None)
    for k in keys.listing(dot)["tracks"][0]["keys"]:
        cx, cy = P(k["t"])
        sx.poly([(cx, cy - 4), (cx + 4, cy), (cx, cy + 4), (cx - 4, cy)], closed=True, fill=BLUE, stroke="#FFFFFF", width=1)

# %% bake
import numpy as np

from splinx import draw as sx
from splinx.anim import keys

INK, DIM, BLUE, ORANGE, GREY = "#16143C", "#6B6F86", "#4757D6", "#C4701F", "#A9ABBC"
with sx.doc("keys-bake", 440, 210):
    dot = sx.circle(320, 16, 5, fill=BLUE, stroke=None)
    keys.settings(duration=3, fps=30)
    keys.expression(dot, "x", "60 * sin(tau * t / 3) + wiggle(2, 8)")
    ts = np.linspace(0, 3, 91)
    before = [keys.value_at(dot, "x", t) for t in ts]
    print(keys.bake(dot, "x", tolerance=1))              # [{'id': …, 'prop': 'x', 'samples': 91, 'keys': …, 'maxError': …}]

    # what it does: the expression's samples (grey) and the linear keys the bake kept (orange), within 1 pt
    P = sx.Plot(60, 30, 330, 130, (-0.08, 3), (-80, 80))
    P.frame(xt=[(k, f"${k}$") for k in range(4)], yt=[(v, f"${v}$") for v in (-60, 0, 60)],
            xl="$t$ (s)", yl="$x$ (pt)", size=9)
    for t, v in zip(ts, before):
        sx.circle(float(P.X(t)), float(P.Y(v)), 1.4, fill=GREY, stroke=None)
    kept = keys.listing(dot)["tracks"][0]["keys"]
    sx.session().ex("edit.clear", ids=[dot.id])
    P.line([k["t"] for k in kept], [k["value"] for k in kept], BLUE, 1.2)
    for k in kept:
        X, Y = float(P.X(k["t"])), float(P.Y(k["value"]))
        sx.poly(np.array([[X, Y - 4], [X + 4, Y], [X, Y + 4], [X - 4, Y]]), True, fill=ORANGE, stroke=None)
    sx.text(f"91 samples → {len(kept)} keys within 1 pt", 390, 19, 9, DIM, anchor="right")

# %% move_keys
import numpy as np

from splinx import draw as sx
from splinx.anim import keys

DIM, BLUE, GREY = "#6B6F86", "#4757D6", "#A9ABBC"
with sx.doc("keys-move-keys", 400, 200):
    dot = sx.circle(-500, 16, 5, fill=BLUE, stroke=None)         # off the page: only its values are drawn
    keys.settings(duration=3)
    keys.key(dot, "x", 0, 0)
    keys.key(dot, "x", 1.5, 120)
    ts = np.linspace(0, 3, 151)
    before = [keys.value_at(dot, "x", t) for t in ts]
    print(keys.move_keys([(dot, "x", 0), (dot, "x", 1.5)], 1))   # {'moved': 2, 'keys': [… 1.0 …, … 2.5 …]}

    # what it does: the move (grey) one second later (blue), its shape unchanged
    P = sx.Plot(60, 30, 300, 130, (0, 3), (0, 130))
    P.frame(xt=[(k, f"${k}$") for k in range(4)], yt=[(v, f"${v}$") for v in (0, 60, 120)], xl="$t$ (s)", yl="$x$ (pt)", size=9)
    P.line(ts, before, GREY, 1.4)
    P.line(ts, [keys.value_at(dot, "x", t) for t in ts], BLUE, 1.6)
    sx.text("moved by 1 s", 360, 19, 9, DIM, anchor="right")

# %% copy_keys  [no picture]
from splinx import draw as sx
from splinx.anim import keys

with sx.doc("keys-copy-keys", 300, 90):
    dot = sx.circle(40, 45, 8, fill="#4757D6", stroke=None)
    keys.key(dot, "x", 0.5, 0)
    keys.key(dot, "x", 1.5, 200)
    print(keys.copy_keys([(dot, "x", 0.5), (dot, "x", 1.5)]))      # {'copied': 2, 'objects': 1, 'span': 1.0}

# %% paste_keys
import numpy as np

from splinx import draw as sx
from splinx.anim import keys

DIM, BLUE, ORANGE = "#6B6F86", "#4757D6", "#C4701F"
with sx.doc("keys-paste-keys", 400, 200):
    a = sx.circle(-500, 16, 5, fill=BLUE, stroke=None)     # off the page: only their values are drawn
    b = sx.circle(-500, 40, 5, fill=ORANGE, stroke=None)
    keys.settings(duration=3)
    keys.key(a, "x", 0, 0, ease="out")
    keys.key(a, "x", 1, 120)
    keys.copy_keys([(a, "x", 0), (a, "x", 1)])
    print(keys.paste_keys(b, 1.5))                       # {'pasted': 2, 'keys': [… 1.5 …, … 2.5 …]}

    # what it does: the same move on the second dot, starting at 1.5 s
    P = sx.Plot(60, 30, 300, 130, (0, 3), (0, 130))
    P.frame(xt=[(k, f"${k}$") for k in range(4)], yt=[(v, f"${v}$") for v in (0, 60, 120)], xl="$t$ (s)", yl="$x$ (pt)", size=9)
    ts = np.linspace(0, 3, 151)
    P.line(ts, [keys.value_at(a, "x", t) for t in ts], BLUE, 1.6)
    P.line(ts, [keys.value_at(b, "x", t) for t in ts], ORANGE, 1.6)
    sx.text("copied", 290, 19, 9, BLUE, anchor="right")
    sx.text("pasted at 1.5 s", 360, 34, 9, ORANGE, anchor="right")

# %% time_reverse
import numpy as np

from splinx import draw as sx
from splinx.anim import keys

DIM, BLUE, GREY = "#6B6F86", "#4757D6", "#A9ABBC"
with sx.doc("keys-time-reverse", 400, 200):
    dot = sx.circle(-500, 16, 5, fill=BLUE, stroke=None)         # off the page: only its values are drawn
    keys.settings(duration=2)
    keys.key(dot, "y", 0, 0, ease="in")                  # slow start, fast arrival
    keys.key(dot, "y", 2, 120)
    ts = np.linspace(0, 2, 101)
    before = [keys.value_at(dot, "y", t) for t in ts]
    print(keys.time_reverse([(dot, "y", 0), (dot, "y", 2)]))   # {'reversed': 2}

    # what it does: the curve read backwards; Ease in became Ease out
    P = sx.Plot(60, 30, 300, 130, (0, 2), (0, 130))
    P.frame(xt=[(k, f"${k}$") for k in (0, 1, 2)], yt=[(v, f"${v}$") for v in (0, 60, 120)], xl="$t$ (s)", yl="$y$ (pt)", size=9)
    P.line(ts, before, GREY, 1.4)
    P.line(ts, [keys.value_at(dot, "y", t) for t in ts], BLUE, 1.6)
    sx.text("before (grey), reversed (blue)", 360, 19, 9, DIM, anchor="right")

# %% exponential_scale
import numpy as np

from splinx import draw as sx
from splinx.anim import keys

DIM, BLUE, GREY = "#6B6F86", "#4757D6", "#A9ABBC"
with sx.doc("keys-exponential-scale", 400, 200):
    box = sx.rect(-500, 10, 10, 10, fill=BLUE, stroke=None)  # off the page: only its values are drawn
    keys.settings(duration=2)
    keys.key(box, "scale", 0, 1, ease="linear")
    keys.key(box, "scale", 2, 6)
    ts = np.linspace(0, 2, 101)
    before = [keys.value_at(box, "scale", t) for t in ts]
    print(keys.exponential_scale(box))                   # {'tracks': 1, 'keys': 14}

    # what it does: equal ratios in equal times, as few linear keys as stay within 0.25 %
    P = sx.Plot(60, 30, 300, 130, (0, 2), (0, 6.5))
    P.frame(xt=[(k, f"${k}$") for k in (0, 1, 2)], yt=[(v, f"${v}$") for v in (1, 2, 4, 6)], xl="$t$ (s)", yl="scale", size=9)
    P.line(ts, before, GREY, 1.4)
    P.line(ts, [keys.value_at(box, "scale", t) for t in ts], BLUE, 1.6)
    for k in keys.listing(box)["tracks"][0]["keys"]:
        sx.circle(float(P.X(k["t"])), float(P.Y(k["value"])), 2, fill=BLUE, stroke=None)
    sx.text("linear keys (grey), exponential (blue)", 360, 19, 9, DIM, anchor="right")

# %% span
from splinx import draw as sx
from splinx.anim import keys

DIM, BLUE, FAINT = "#6B6F86", "#4757D6", "#EEF0FB"
with sx.doc("keys-span", 400, 170):
    title = sx.rect(-500, 0, 10, 10, fill=BLUE, stroke=None)   # off the page: only when it shows is drawn
    keys.settings(duration=4)
    print(keys.span(title, 1, 2.5))                        # {'spans': [{'id': …, 'in': 1.0, 'out': 2.5}]}

    # what it does: the object is drawn only from its in point up to its out point
    X = lambda t: 50 + 80 * t
    sx.rect(X(1), 40, X(2.5) - X(1), 40, fill=FAINT, stroke=BLUE, width=0.8)
    sx.text("drawn", X(1.75), 64, 10, BLUE, anchor="center")
    sx.line(X(0), 110, X(4), 110, stroke=DIM, width=0.7)
    for t in range(5):
        sx.line(X(t), 110, X(t), 114, stroke=DIM, width=0.7)
        sx.text(f"{t} s", X(t), 128, 9, DIM, anchor="center")
    sx.text("in 1 s", X(1), 32, 9, DIM, anchor="center")
    sx.text("out 2.5 s", X(2.5), 32, 9, DIM, anchor="center")

# %% switches  [no picture]
from splinx import draw as sx
from splinx.anim import keys

with sx.doc("keys-switches", 300, 90):
    chart = sx.rect(20, 20, 60, 40, fill="#E8590C", stroke=None)
    keys.key(chart, "scale", 0, 0.4)
    keys.key(chart, "scale", 1, 1)
    print(keys.switches(chart, solo=True, label="orange"))   # {'objects': [{… 'solo': True, 'label': 'orange'}], …}

# %% matte  [no picture]
from splinx import draw as sx
from splinx.anim import keys

with sx.doc("keys-matte", 300, 100):
    title = sx.rect(0, 30, 300, 40, fill="#3B5BDB", stroke=None)
    disc = sx.circle(150, 50, 40, fill="#000000", stroke=None)
    keys.key(disc, "scale", 0, 0.1)
    keys.key(disc, "scale", 1, 1)
    print(keys.matte(title, disc, mode="alpha")["mattes"][0]["mode"])   # alpha

# %% slide
import numpy as np

from splinx import draw as sx
from splinx.anim import keys

DIM, BLUE, GREY = "#6B6F86", "#4757D6", "#A9ABBC"
with sx.doc("keys-slide", 400, 200):
    dot = sx.circle(-500, 16, 5, fill=BLUE, stroke=None)    # off the page: only its values are drawn
    keys.settings(duration=3)
    keys.key(dot, "x", 0.2, 0)
    keys.key(dot, "x", 1.2, 120)
    keys.span(dot, 0.2, 1.6)
    ts = np.linspace(0, 3, 151)
    before = [keys.value_at(dot, "x", t) for t in ts]
    print(keys.slide(dot, 1))                            # {'moved': 1, 'spans': [{… 'in': 1.2, 'out': 2.6}]}

    # what it does: the span and the keys move together
    P = sx.Plot(60, 30, 300, 130, (0, 3), (0, 130))
    P.frame(xt=[(k, f"${k}$") for k in range(4)], yt=[(v, f"${v}$") for v in (0, 60, 120)], xl="$t$ (s)", yl="$x$ (pt)", size=9)
    P.line(ts, before, GREY, 1.4)
    P.line(ts, [keys.value_at(dot, "x", t) for t in ts], BLUE, 1.6)
    sx.text("slid by 1 s", 360, 19, 9, DIM, anchor="right")

# %% sequence
from splinx import draw as sx
from splinx.anim import keys

DIM, BLUE, FAINT = "#6B6F86", "#4757D6", "#EEF0FB"
with sx.doc("keys-sequence", 400, 190):
    cards = [sx.rect(-500, 20 * k, 10, 10, fill=BLUE, stroke=None) for k in range(3)]   # off the page
    for c, ln in zip(cards, (1.0, 0.6, 1.2)):
        keys.span(c, 0, ln)
    r = keys.sequence(cards, overlap=0.25)
    print(r)                                             # {'spans': [{… 0.0, 1.0}, {… 0.75, 1.35}, {… 1.1, 2.3}]}

    # what it does: each starts 0.25 s before the one before ends
    X = lambda t: 60 + 120 * t
    for k, sp in enumerate(r["spans"]):
        y = 24 + 36 * k
        sx.rect(X(sp["in"]), y, X(sp["out"]) - X(sp["in"]), 26, fill=FAINT, stroke=BLUE, width=0.8)
        sx.text(f"card {k + 1}", X(sp["in"]) + 6, y + 13, 9, BLUE, valign="middle")
    sx.line(X(0), 140, X(2.5), 140, stroke=DIM, width=0.7)
    for t in (0, 0.5, 1, 1.5, 2, 2.5):
        sx.line(X(t), 140, X(t), 144, stroke=DIM, width=0.7)
        sx.text(f"{t:g} s", X(t), 158, 9, DIM, anchor="center")

# %% apply_preset
import os
import tempfile

import numpy as np
from splinx import draw as sx
from splinx.anim import frames, keys

# the seven built-ins, each on an object of its own row, all from 0 s; the engine renders the frames
NAMES = ["popIn", "fadeIn", "slideIn", "drawOn", "wipeOn", "typewriter", "countUp"]
TIMES = [0.0, 0.15, 0.3, 0.6, 1.2]
BLUE, INK, DIM = "#4757D6", "#16143C", "#6B6F86"
tmp = tempfile.mkdtemp()
with sx.doc("presets-rows", 160, 350, out=tmp):
    for k, name in enumerate(NAMES):
        y = 50 * k
        if name == "drawOn":
            obj = sx.poly([(30, y + 38), (60, y + 12), (95, y + 34), (130, y + 12)], stroke=BLUE, width=4, fill=None)
        elif name in ("typewriter", "countUp"):                # live text objects (sx.text draws type as art)
            text, x, size = ("Hello, world", 22, 18) if name == "typewriter" else ("42.5 %", 40, 22)
            obj = sx.session().ex("text.create", x=x, y=y + 32, text=text, size=size)["id"]
        else:
            obj = sx.rect(45, y + 10, 70, 30, fill=BLUE, stroke=None)
        print(name, keys.apply_preset(obj, name, t=0))     # popIn {'applied': 1, 'keys': 4, 'length': 0.45} …
    keys.settings(duration=1.2)
    for i, t in enumerate(TIMES):
        frames.render_frames(os.path.join(tmp, str(i)), format="ppm", fps=1, start=t, end=t, scale=2)


def ppm(path):
    head = open(path, "rb").read().split(b"\n", 3)
    w, h = map(int, head[1].split())
    return np.frombuffer(head[3], np.uint8).reshape(h, w, 3)


with sx.doc("keys-apply-preset", 760, 380):                # one row per preset, one column per time
    shots = [ppm(os.path.join(tmp, str(i), "f-00001.ppm")) for i in range(len(TIMES))]
    for i, t in enumerate(TIMES):
        sx.text(f"{t:.2f} s", 175 + 120 * i, 20, 9, DIM, anchor="center")
    for k, name in enumerate(NAMES):
        y = 30 + 49 * k
        sx.text(name, 100, y + 22, 10, INK, anchor="right")
        for i in range(len(TIMES)):
            sx.image(shots[i][100 * k:100 * (k + 1)], 120 + 120 * i, y, 112, 35, smooth=True)
            sx.rect(120 + 120 * i, y, 112, 35, fill=None, stroke="#D9DBE6", width=0.6)

# %% save_preset  [no picture]
from splinx import draw as sx
from splinx.anim import keys

with sx.doc("keys-save-preset", 300, 90):
    dot = sx.circle(40, 45, 8, fill="#4757D6", stroke=None)
    keys.key(dot, "y", 0, -20, ease="out")
    keys.key(dot, "y", 0.5, 0)
    r = keys.save_preset(dot, "Drop")
    print(r["tracks"], r["length"])                      # 1 0.5
    keys.remove_preset("Drop")

# %% presets  [no picture]
from splinx import draw as sx
from splinx.anim import keys

with sx.doc("keys-presets", 300, 90):
    print([p["name"] for p in keys.presets()])           # ['popIn', 'fadeIn', 'slideIn', 'drawOn', 'wipeOn', 'typewriter', 'countUp', …]

# %% remove_preset  [no picture]
from splinx import draw as sx
from splinx.anim import keys

with sx.doc("keys-remove-preset", 300, 90):
    dot = sx.circle(40, 45, 8, fill="#4757D6", stroke=None)
    keys.key(dot, "x", 0, 0)
    keys.key(dot, "x", 1, 100)
    keys.save_preset(dot, "Glide")
    print(keys.remove_preset("Glide"))                   # {'removed': 'Glide'}

# %% audio_envelope  [no picture]
from splinx import draw as sx
from splinx.anim import keys, markers

with sx.doc("keys-audio-envelope", 300, 90):
    keys.settings(duration=3)
    markers.sound("impact", t=1.0)
    print(keys.audio_envelope())                         # {'tracks': [{'track': 'sound', …}, {'track': 'all', …}]}

# %% audio_to_keys
import numpy as np

from splinx import draw as sx
from splinx.anim import keys, markers

DIM, BLUE, ORANGE = "#6B6F86", "#4757D6", "#C4701F"
with sx.doc("keys-audio-to-keys", 400, 200):
    dot = sx.circle(-500, 0, 10, fill=BLUE, stroke=None)  # off the page: only its values are drawn
    keys.settings(duration=3)
    for sound, t in (("click", 0.4), ("impact", 1.2), ("chime", 2.0)):
        markers.sound(sound, t=t)
    r = keys.audio_to_keys(dot, "scale", "sound", lo=1, hi=1.5)
    print(r["tracks"][0]["keys"], "keys")

    # what it does: the scale follows the sound effects, as linear keys
    P = sx.Plot(60, 30, 300, 130, (0, 3), (1, 1.55))
    P.frame(xt=[(k, f"${k}$") for k in range(4)], yt=[(v, f"${v:g}$") for v in (1, 1.25, 1.5)], xl="$t$ (s)", yl="scale", size=9)
    ts = np.linspace(0, 3, 301)
    P.line(ts, [keys.value_at(dot, "scale", t) for t in ts], BLUE, 1.5)
    for k in keys.listing(dot)["tracks"][0]["keys"]:
        sx.circle(float(P.X(k["t"])), float(P.Y(k["value"])), 1.8, fill=ORANGE, stroke=None)
    sx.text("click, impact, chime", 360, 19, 9, DIM, anchor="right")

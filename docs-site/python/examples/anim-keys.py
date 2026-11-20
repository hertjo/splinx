# Examples for splinx.anim.keys. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% key
from splinx import draw as sx
from splinx.anim import keys

with sx.doc("keys-key", 300, 90):
    ball = sx.circle(30, 45, 12, fill="#3B5BDB", stroke=None)
    keys.key(ball, "x", 0, 0, ease="linear")
    keys.key(ball, "x", 2, 240)                          # 240 pt right over two seconds
    print(keys.value_at(ball, "x", 0.5))                 # 60.0

# %% expression
from splinx import draw as sx
from splinx.anim import keys

with sx.doc("keys-expression", 300, 90):
    ball = sx.circle(30, 60, 12, fill="#3B5BDB", stroke=None)
    keys.key(ball, "x", 0, 0, ease="linear")
    keys.key(ball, "x", 2, 240)
    keys.expression(ball, "y", "-30 * abs(sin(pi * t))")  # a bounce on top of the keyed move
    print([round(keys.value_at(ball, "y", t), 1) for t in (0, 0.25, 0.5, 1)])

# %% check
from splinx import draw as sx
from splinx.anim import keys

with sx.doc("keys-check", 300, 90):
    ball = sx.circle(150, 45, 12, fill="#3B5BDB", stroke=None)
    print(keys.check("value + wiggle(", ball, "x"))      # the error, with its line and column
    print(keys.check("wiggle(2, 6)", ball, "x", t=1.5))  # ok, and the value it gives then

# %% language
from splinx import draw as sx
from splinx.anim import keys

with sx.doc("keys-language", 300, 90):
    lang = keys.language()
    print([n["name"] for n in lang["names"]])
    print(", ".join(f["name"] for f in lang["functions"]))

# %% value_at
from splinx import draw as sx
from splinx.anim import keys

with sx.doc("keys-value-at", 300, 90):
    dot = sx.circle(150, 45, 8, fill="#E8590C", stroke=None)
    keys.expression(dot, "rotation", "90 * t")
    print(keys.value_at(dot, "rotation", 2))             # 180.0

# %% settings
from splinx import draw as sx
from splinx.anim import keys

with sx.doc("keys-settings", 300, 90):
    print(keys.settings(duration=4, fps=30, loop=True))

# %% listing
from splinx import draw as sx
from splinx.anim import keys

with sx.doc("keys-listing", 300, 90):
    ball = sx.circle(30, 45, 12, fill="#3B5BDB", stroke=None)
    keys.key(ball, "opacity", 0, 0)
    keys.key(ball, "opacity", 1, 100, ease="out")
    keys.expression(ball, "x", "40 * t")
    print(keys.listing(ball))

# %% clear
from splinx import draw as sx
from splinx.anim import keys

with sx.doc("keys-clear", 300, 90):
    ball = sx.circle(30, 45, 12, fill="#3B5BDB", stroke=None)
    keys.key(ball, "x", 0, 0)
    keys.expression(ball, "y", "wiggle(1, 4)")
    print(keys.clear(ball, "y"))                         # {'removed': 1}

# Examples for splinx.anim.textanim. Each cell starts with "# %% <name>" and runs on its own; the figure it writes
# is shown.

# %% animate
from splinx import draw as sx
from splinx.anim import textanim

# one animator with fixed numbers: a smooth bump over the middle of the word, raised 16 pt and enlarged at its top
with sx.doc("textanim-animate", 320, 110):
    word = sx.session().ex("text.create", x=30, y=75, text="selection", size=40, color="#3B5BDB")["id"]
    textanim.animate(word, start=20, end=80, shape="smooth", y=-16, scale=125)

# %% key
from splinx import draw as sx
from splinx.anim import frames, keys, textanim

# a title typed on: letters after the start are transparent and low; the start is keyed from 0 to 100 % in 2 s
with sx.doc("textanim-key", 360, 100):
    title = sx.session().ex("text.create", x=24, y=62, text="Gradient descent", size=34, color="#16143C")["id"]
    textanim.animate(title, start=0, opacity=0, y=12)
    textanim.key(title, "start", 0, 0, ease="linear")
    textanim.key(title, "start", 2, 100)
    keys.settings(duration=3, loop=True)
    print(frames.export("type-on.mp4", scale=2))

# %% expression
from splinx import draw as sx
from splinx.anim import frames, keys, textanim

# a bump that runs through the word every two seconds, by an expression on the offset
with sx.doc("textanim-expression", 340, 110):
    word = sx.session().ex("text.create", x=24, y=75, text="propagation", size=40, color="#3B5BDB")["id"]
    textanim.animate(word, end=20, shape="smooth", y=-14, scale=130)
    textanim.expression(word, "offset", "linear(t - 2 * floor(t / 2), 0, 2, -20, 100)")
    keys.settings(duration=2, loop=True)
    print(frames.export("wave.mp4", scale=2))

# %% SHAPES
from splinx.anim import textanim

print(textanim.SHAPES)

# %% UNITS
from splinx.anim import textanim

print(textanim.UNITS)

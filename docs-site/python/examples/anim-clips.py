# Examples for splinx.anim.clips. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is
# shown.

# %% make
from splinx import draw as sx
from splinx.anim import clips, frames, keys

# a pulse made into a clip, three looping instances started a third of a second apart: the exported ripple
with sx.doc("clips-make", 240, 120):
    dot = sx.circle(120, 60, 8, fill="#3B5BDB", stroke=None)
    keys.key(dot, "scale", 0, 1, ease="out")
    keys.key(dot, "scale", 1, 5)
    keys.key(dot, "opacity", 0, 100, ease="linear")
    keys.key(dot, "opacity", 1, 0)
    first = clips.make(dot, "Pulse")
    clips.clock(first, loop=True)
    for k in (1, 2):
        clips.clock(clips.place("Pulse", 120, 60), offset=k / 3, loop=True)
    keys.settings(duration=2, loop=True)
    print(frames.export("ripple.mp4", scale=2))

# %% place
from splinx import draw as sx
from splinx.anim import clips, keys

sx.session().ex("file.new", width=240, height=120)
dot = sx.circle(40, 60, 6, fill="#E8590C", stroke=None)
keys.key(dot, "x", 0, 0, ease="linear")
keys.key(dot, "x", 1, 40)
clips.make(dot, "Hop")
print([clips.place("Hop", 40 + 60 * k, 60) for k in (1, 2)])   # two more instances' ids

# %% clock
from splinx import draw as sx
from splinx.anim import clips, keys

sx.session().ex("file.new", width=200, height=100)
dot = sx.circle(50, 50, 6, fill="#3B5BDB")
keys.key(dot, "x", 0, 0, ease="linear")
keys.key(dot, "x", 1, 100)
inst = clips.make(dot, "Slide")
clips.clock(inst, remap=[(0, 0), (1, 0.5), (3, 1)])          # half speed for a second, then slower still
print([round(clips.time_at(inst, t), 3) for t in (0.5, 1, 2, 3)])

# %% time_at
from splinx import draw as sx
from splinx.anim import clips, keys

sx.session().ex("file.new", width=200, height=100)
dot = sx.circle(50, 50, 6, fill="#3B5BDB")
keys.key(dot, "x", 0, 0)
keys.key(dot, "x", 1, 100)
inst = clips.make(dot, "Slide")
clips.clock(inst, offset=0.5, rate=2, loop=True)
print(clips.time_at(inst, 1.0))                               # (1.0 - 0.5) × 2 = 1.0: once round, back to 0

# %% control
from splinx import draw as sx
from splinx.anim import clips, keys

sx.session().ex("file.new", width=240, height=120)
bar = sx.rect(20, 40, 120, 30, fill="#3B5BDB", stroke=None)
keys.key(bar, "scaleX", 0, 0.1)
keys.key(bar, "scaleX", 0.6, 1)
clips.make(bar, "Badge")
print(clips.control("Badge", "Colour", bar, "fill"))          # every instance may now choose its colour

# %% set_values
from splinx import draw as sx
from splinx.anim import clips, keys

sx.session().ex("file.new", width=240, height=120)
bar = sx.rect(20, 40, 120, 30, fill="#3B5BDB", stroke=None)
keys.key(bar, "scaleX", 0, 0.1)
keys.key(bar, "scaleX", 0.6, 1)
first = clips.make(bar, "Badge")
clips.control("Badge", "Colour", bar, "fill")
second = clips.place("Badge", 120, 90)
clips.set_values(second, {"Colour": "#E8590C"})
print([c["value"] for c in clips.controls(first)["controls"]], [c["value"] for c in clips.controls(second)["controls"]])

# %% controls
from splinx import draw as sx
from splinx.anim import clips, keys

sx.session().ex("file.new", width=240, height=120)
bar = sx.rect(20, 40, 120, 30, fill="#3B5BDB", stroke=None)
keys.key(bar, "x", 0, 0)
keys.key(bar, "x", 1, 40)
inst = clips.make(bar, "Badge")
clips.control(inst, "Shown", bar, "shown")
print(clips.controls(inst))

# %% remove_control
from splinx import draw as sx
from splinx.anim import clips, keys

sx.session().ex("file.new", width=240, height=120)
bar = sx.rect(20, 40, 120, 30, fill="#3B5BDB", stroke=None)
keys.key(bar, "x", 0, 0)
keys.key(bar, "x", 1, 40)
clips.make(bar, "Badge")
clips.control("Badge", "Colour", bar, "fill")
print(clips.remove_control("Badge", "Colour"))                # no controls left

# Examples for splinx.anim.operators. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is
# shown.

# %% trim
import math

from splinx import draw as sx
from splinx.anim import operators

# one spiral, four windows: the part kept at each start and end (percent of the length)
spiral = [(math.exp(0.11 * a) * math.cos(a), math.exp(0.11 * a) * math.sin(a)) for a in (k / 20 for k in range(361))]
with sx.doc("operators-trim", 560, 150):
    for i, (start, end) in enumerate(((0, 100), (0, 50), (50, 100), (25, 75))):
        cx, cy = 70 + 140 * i, 64
        pts = [(cx + 8 * x, cy - 8 * y) for x, y in spiral]
        sx.poly(pts, stroke="#E7E9F4", width=1.5)
        operators.trim(sx.poly(pts, stroke="#3B5BDB", width=3), start=start, end=end)
        sx.text(f"start {start} %, end {end} %", cx, 140, 9, "#6C6A8E", anchor="center")

# %% draw_on
import math

from splinx import draw as sx
from splinx.anim import frames, operators

with sx.doc("operators-draw-on", 320, 160):
    wave = sx.poly([(20 + 2.8 * k, 80 - 50 * math.sin(k / 15) * math.exp(-k / 120)) for k in range(101)],
                   stroke="#3B5BDB", width=3)
    operators.draw_on(wave, 0, 2, ease="linear")          # drawn on at an even pace over two seconds
    print(frames.export("draw-on.mp4", end=2.5, scale=2))  # the video below

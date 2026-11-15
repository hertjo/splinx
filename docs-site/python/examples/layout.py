# Examples for splinx.layout. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% group
from splinx import draw as sx

face = sx.group(lambda: sx.circle(60, 60, 30, fill="#DDEFFA", stroke="#3B5BDB"),
                lambda: sx.circle(50, 52, 3, fill="#16143C", stroke=None),
                lambda: sx.circle(70, 52, 3, fill="#16143C", stroke=None))
with sx.doc("layout-group", 320, 130):
    face()                                        # one function draws all three
    sx.shift(face, 110, 0)()                      # and moves as one
    sx.scale(sx.shift(face, 210, 0), 0.6)()

# %% shift
from splinx import draw as sx

box = lambda: sx.rect(20, 40, 60, 40, radius=6, fill="#3B5BDB", stroke=None)
with sx.doc("layout-shift", 320, 130):
    for i in range(4):
        sx.shift(box, 75 * i, 10 * i)()           # the same drawing, moved by (dx, dy)

# %% scale
from splinx import draw as sx

star = lambda: sx.poly([(60, 20), (70, 50), (100, 50), (75, 68), (85, 98), (60, 80), (35, 98), (45, 68), (20, 50), (50, 50)],
                       closed=True, fill="#E8862A", stroke=None)
with sx.doc("layout-scale", 320, 130):
    star()
    sx.scale(sx.shift(star, 110, 0), 0.6)()                    # about its centre
    sx.scale(sx.shift(star, 200, 0), 0.4, about="bottom left")()   # about a corner

# %% rotate
from splinx import draw as sx

bar = lambda: sx.rect(130, 60, 120, 14, radius=7, fill="#3B5BDB", stroke=None, opacity=40)
with sx.doc("layout-rotate", 320, 160):
    for a in range(0, 180, 30):
        sx.rotate(bar, a, about=(160, 67))()      # turned about a point, clockwise on the page
    sx.circle(160, 67, 4, fill="#16143C", stroke=None)

# %% move_to
from splinx import draw as sx

label = lambda: sx.tex(r"$\nabla f$", 0, 0, 18)
target = lambda: sx.circle(220, 70, 40, fill="#DDEFFA", stroke="#3B5BDB")
with sx.doc("layout-move-to", 320, 140):
    target()
    sx.move_to(label, target)()                                   # centred on the circle
    sx.circle(70, 70, 3, fill="#E8862A", stroke=None)
    sx.move_to(label, (70, 70), anchor="bottom left")()           # its bottom-left corner on a point

# %% next_to
from splinx import draw as sx

box = lambda: sx.rect(110, 45, 100, 50, radius=6, fill="#DDEFFA", stroke="#3B5BDB")
tag = lambda s: (lambda: sx.text(s, 0, 0, 10, color="#16143C"))
with sx.doc("layout-next-to", 320, 140):
    box()
    for d in ("left", "right", "above", "below"):
        sx.next_to(tag(d), box, d, buff=6)()

# %% align_to
from splinx import draw as sx

ref = lambda: sx.rect(30, 20, 260, 20, fill="#DDEFFA", stroke="#3B5BDB")
items = [lambda w=w, y=y: sx.rect(120, y, w, 16, fill="#3B5BDB", stroke=None) for w, y in ((80, 55), (150, 80), (40, 105))]
with sx.doc("layout-align-to", 320, 140):
    ref()
    sx.align_to(items[0], ref, "left")()          # left edges lined up
    sx.align_to(items[1], ref, "right")()         # right edges
    sx.align_to(items[2], ref, "center x")()      # centres

# %% to_edge
from splinx import draw as sx

with sx.doc("layout-to-edge", 320, 160):
    sx.rect(0, 0, 320, 160, fill=None, stroke="#9AA0B5", dash=[3, 3])
    for edge in ("top left", "top", "right", "bottom right", "bottom left"):
        label = lambda e=edge: sx.text(e, 160, 80, 10, anchor="center", valign="middle")   # starts in the middle
        sx.to_edge(label, edge, buff=8)()

# %% arrange
from splinx import draw as sx

box = lambda: sx.rect(0, 0, 50, 36, radius=5, fill="#DDEFFA", stroke="#3B5BDB")
eq = lambda: sx.tex(r"$f(x) = x^2$", 0, 0, 14)
with sx.doc("layout-arrange", 320, 150):
    for d in sx.arrange(box, eq, box, direction="right", buff=12, at=(160, 45)):     # a row, centred there
        d()
    for d in sx.arrange(box, box, direction="right", buff=4, align="top", at=(160, 110)):
        d()

# %% grid
from splinx import draw as sx

colors = ["#3B5BDB", "#E8862A", "#2E9E5B", "#C0392B", "#7A3EB1", "#16143C", "#1EAAF3"]
cells = [lambda c=c, r=r: sx.circle(0, 0, r, fill=c, stroke=None) for c, r in zip(colors, (10, 16, 22, 12, 18, 8, 20))]
with sx.doc("layout-grid", 320, 140):
    for d in sx.grid(cells, cols=4, buff=10, at=(160, 70)):   # each centred in a cell as big as the largest
        d()

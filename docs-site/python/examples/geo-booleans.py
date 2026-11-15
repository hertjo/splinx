# Examples for splinx.geo.booleans. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% union
from splinx import draw as sx

a = lambda: sx.circle(110, 85, 55)
b = lambda: sx.circle(170, 85, 55)

with sx.doc("geo-booleans-union", 280, 170):
    sx.union(a, b, fill="#3B5BDB", stroke=None, opacity=85)()   # a drawing function: call it to draw
    sx.circle(110, 85, 55, fill=None, stroke="#9C9AE8", width=1)   # the operands, outlined
    sx.circle(170, 85, 55, fill=None, stroke="#9C9AE8", width=1)
    sx.text("everything either disc covers", 140, 160, 9, "#6C6A8E", anchor="center")

# %% intersection
from splinx import draw as sx

a = lambda: sx.circle(110, 85, 55)
b = lambda: sx.circle(170, 85, 55)

with sx.doc("geo-booleans-intersection", 280, 170):
    sx.intersection(a, b, fill="#3B5BDB", stroke=None, opacity=85)()   # a drawing function: call it to draw
    sx.circle(110, 85, 55, fill=None, stroke="#9C9AE8", width=1)   # the operands, outlined
    sx.circle(170, 85, 55, fill=None, stroke="#9C9AE8", width=1)
    sx.text("what both discs cover", 140, 160, 9, "#6C6A8E", anchor="center")

# %% difference
from splinx import draw as sx

a = lambda: sx.circle(110, 85, 55)
b = lambda: sx.circle(170, 85, 55)

with sx.doc("geo-booleans-difference", 280, 170):
    sx.difference(a, b, fill="#3B5BDB", stroke=None, opacity=85)()   # a drawing function: call it to draw
    sx.circle(110, 85, 55, fill=None, stroke="#9C9AE8", width=1)   # the operands, outlined
    sx.circle(170, 85, 55, fill=None, stroke="#9C9AE8", width=1)
    sx.text("the first disc minus the second", 140, 160, 9, "#6C6A8E", anchor="center")

# %% exclusion
from splinx import draw as sx

a = lambda: sx.circle(110, 85, 55)
b = lambda: sx.circle(170, 85, 55)

with sx.doc("geo-booleans-exclusion", 280, 170):
    sx.exclusion(a, b, fill="#3B5BDB", stroke=None, opacity=85)()   # a drawing function: call it to draw
    sx.circle(110, 85, 55, fill=None, stroke="#9C9AE8", width=1)   # the operands, outlined
    sx.circle(170, 85, 55, fill=None, stroke="#9C9AE8", width=1)
    sx.text("where exactly one disc covers", 140, 160, 9, "#6C6A8E", anchor="center")

# %% Union
from splinx import draw as sx

# the capitalised name is the same function as sx.union: here a square and a star
square = lambda: sx.rect(60, 30, 110, 110)
star = lambda: sx.star(170, 85, 62, 5)

with sx.doc("geo-booleans-Union-alias", 260, 170):
    sx.Union(square, star, fill="#E8862A", stroke="#16143C", width=1)()
    sx.rect(60, 30, 110, 110, fill=None, stroke="#9C9AE8", width=0.8, dash=[3, 2])
    sx.star(170, 85, 62, 5, fill=None, stroke="#9C9AE8", width=0.8, dash=[3, 2])

# %% Intersection
from splinx import draw as sx

# the capitalised name is the same function as sx.intersection: here a square and a star
square = lambda: sx.rect(60, 30, 110, 110)
star = lambda: sx.star(170, 85, 62, 5)

with sx.doc("geo-booleans-Intersection-alias", 260, 170):
    sx.Intersection(square, star, fill="#E8862A", stroke="#16143C", width=1)()
    sx.rect(60, 30, 110, 110, fill=None, stroke="#9C9AE8", width=0.8, dash=[3, 2])
    sx.star(170, 85, 62, 5, fill=None, stroke="#9C9AE8", width=0.8, dash=[3, 2])

# %% Difference
from splinx import draw as sx

# the capitalised name is the same function as sx.difference: here a square and a star
square = lambda: sx.rect(60, 30, 110, 110)
star = lambda: sx.star(170, 85, 62, 5)

with sx.doc("geo-booleans-Difference-alias", 260, 170):
    sx.Difference(square, star, fill="#E8862A", stroke="#16143C", width=1)()
    sx.rect(60, 30, 110, 110, fill=None, stroke="#9C9AE8", width=0.8, dash=[3, 2])
    sx.star(170, 85, 62, 5, fill=None, stroke="#9C9AE8", width=0.8, dash=[3, 2])

# %% Exclusion
from splinx import draw as sx

# the capitalised name is the same function as sx.exclusion: here a square and a star
square = lambda: sx.rect(60, 30, 110, 110)
star = lambda: sx.star(170, 85, 62, 5)

with sx.doc("geo-booleans-Exclusion-alias", 260, 170):
    sx.Exclusion(square, star, fill="#E8862A", stroke="#16143C", width=1)()
    sx.rect(60, 30, 110, 110, fill=None, stroke="#9C9AE8", width=0.8, dash=[3, 2])
    sx.star(170, 85, 62, 5, fill=None, stroke="#9C9AE8", width=0.8, dash=[3, 2])

# %% boolean
from splinx import draw as sx
from splinx.geo.booleans import boolean

a = lambda: sx.rect(40, 40, 120, 100, radius=10)
b = lambda: sx.circle(160, 90, 55)

with sx.doc("geo-booleans-boolean", 260, 180):
    d = boolean("difference", a, b)          # SVG path data of the result, by the engine
    sx.session().queue("path.create", d=d, closed=True, appearance={"fill": "#E8862A", "stroke": None})
    sx.rect(40, 40, 120, 100, radius=10, fill=None, stroke="#9C9AE8", width=1)
    sx.circle(160, 90, 55, fill=None, stroke="#9C9AE8", width=1)
    sx.text(f"{len(d)} characters of path data", 130, 168, 9, "#6C6A8E", anchor="center")

# %% Boolean
from splinx import draw as sx

centres = [(130, 70), (158, 118), (102, 118)]
discs = [lambda c=c: sx.circle(*c, 50) for c in centres]

with sx.doc("geo-booleans-Boolean", 260, 200):
    core = sx.Boolean("intersection", discs, {"fill": "#3B5BDB", "stroke": None})
    core()                                      # draw it
    x0, y0, x1, y1 = core.bbox()                # its bounding box
    sx.rect(x0, y0, x1 - x0, y1 - y0, fill=None, stroke="#E8862A", width=0.8, dash=[3, 2])
    for c in centres:
        sx.circle(*c, 50, fill=None, stroke="#9C9AE8", width=1)

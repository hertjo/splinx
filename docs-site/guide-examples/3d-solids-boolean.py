from splinx import draw as sx

def cube(x):
    """A 70 pt cube: a square extruded 70 pt back."""
    return sx.extrude(sx.rect(x, 60, 70, 70, fill="#3B5BDB", stroke=None), depth=70)

def ball(x):
    """A ball of radius 46 pt, moved back to the cube's centre."""
    return sx.inflate(sx.circle(x + 35, 95, 46, fill="#E8862A", stroke=None), depth=46, offset_z=-35)

with sx.doc("3d-solids-boolean", 560, 210):
    # the backmost solid (drawn first) is the one the others are cut out of
    for x, op in [(60, "union"), (245, "subtract"), (430, "intersect")]:
        sx.solids(cube(x), ball(x), boolean=op, turn=(-24, 34, 0))
        sx.text(op, x + 35, 196, 12, "#16143C", anchor="center")

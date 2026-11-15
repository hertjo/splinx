from splinx import draw as sx

with sx.doc("3d-solids-extrude-revolve-inflate", 600, 220):
    # Extrude: a flat shape pushed back into depth, its front edges rounded off
    sx.extrude(sx.rect(40, 50, 130, 110, radius=14, fill="#3B5BDB", stroke=None),
               depth=40, bevel="round", turn=(-20, 28, 0))
    # Revolve: half a profile (from the axis out and back) turned about its left edge, as on a lathe
    flask = [(0, 0), (14, 0), (14, 50), (52, 118), (52, 140), (0, 140)]
    sx.revolve(flask, x=300, y=40, fill="#2E9E6B", turn=(-14, 0, 0), segments=64)
    # Inflate: the outline puffed up like a cushion
    sx.inflate(sx.star(500, 110, 70, n=5, inner=0.5, fill="#E8862A", stroke=None), depth=26, turn=(-10, 20, 0))
    for x, name in [(105, "extrude"), (300, "revolve"), (500, "inflate")]:
        sx.text(name, x, 208, 12, "#16143C", anchor="center")

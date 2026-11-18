from splinx import draw as sx

with sx.doc("3d-solids-change-kind", 640, 220):
    # One flat shape per column, each extruded with the same turn and material, then switched to another kind in
    # place (threeD.setKind): the turn and the material stay, the extrusion's own options go.
    turn = (-22, 30, 0)
    for cx, kind in [(85, "plane"), (240, "extrude"), (395, "revolve"), (550, "inflate")]:
        if kind == "revolve":
            # a revolve turns the shape about its left edge: half the width, its edge on the column's centre
            shape = sx.rect(cx, 50, 52, 110, radius=18, fill="#3B5BDB", stroke=None)
        else:
            shape = sx.rect(cx - 55, 50, 110, 110, radius=18, fill="#3B5BDB", stroke=None)
        s = sx.extrude(shape, depth=36, turn=turn, material="plastic")
        if kind != "extrude":
            s.change_kind(kind)
        sx.text(kind, cx, 208, 12, "#16143C", anchor="center")

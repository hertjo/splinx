from splinx import draw as sx

with sx.doc("3d-solids-export", 420, 218):
    # a bevelled plastic plate and a turned vase, the two solids to export
    plate = sx.extrude(sx.rect(30, 50, 150, 100, radius=12, fill="#3B5BDB", stroke=None), depth=24,
                       bevel="round", material="plastic", turn=(-24, 30, 0))
    profile = [(0, 0), (20, 0), (15, 12), (17, 30), (34, 58), (46, 84), (44, 112), (34, 132), (28, 140), (0, 140)]
    vase = sx.revolve(profile, x=300, y=30, fill="#E8590C", material="plastic", turn=(-14, 0, 0), segments=64)
    # one glTF file with both, in millimetres, materials included
    info = sx.export_3d("figure.glb", plate, vase, units="mm")
    sx.text(f"figure.glb: {info['solids']} solids, {info['triangles']} triangles", 210, 210, 12, "#16143C",
            anchor="center")

from splinx import draw as sx

# A still life built in Blender (scripts/blender_still_life.py) and exported as glTF Binary, imported as a live
# 3D scene seen through the Blender camera.
with sx.doc("3d-import-blender", 640, 360):
    room = sx.import_scene("still-life.glb")
    for m in room:
        print(f"{m.name}: {m.triangles} triangles")

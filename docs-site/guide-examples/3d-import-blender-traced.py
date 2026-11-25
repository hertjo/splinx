from splinx import draw as sx

# The same scene ray traced: the steel ball reflects, the glass refracts, the ring glows and lights the floor.
with sx.doc("3d-import-blender-traced", 640, 360):
    room = sx.import_scene("still-life.glb")
    room.set(render="raytraced", quality="best")

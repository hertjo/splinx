import os

from splinx import draw as sx

# Blender's keyframes as Timeline keys: the cube slides and turns, the ball bounces (3 s at 30 fps).
with sx.doc("3d-import-blender-motion", 640, 360):
    room = sx.import_scene("still-life.glb")
    print(room.animation)
    s = sx.session()
    s.ex("anim.settings", duration=3.0, fps=30)
    s.ex("anim.export", path=os.path.join(sx.OUT, "3d-import-blender-motion.mp4"), scale=2)

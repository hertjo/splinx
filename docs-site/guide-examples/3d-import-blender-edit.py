from splinx import draw as sx
from splinx.anim import space

with sx.doc("3d-import-blender-edit", 640, 360):
    room = sx.import_scene("still-life.glb")
    # members by their Blender names: their materials are Splinx materials
    room.member("Cube").set(material="glass", opacity=35)
    room.member("Floor").set(material="matte")
    # native members in the same scene: a label pinned above the ball, a line in space to the ring
    x, y, z = room.member("Ball").at()
    label = sx.session().ex("text.create", x=x - 16, y=y, text="Ball", size=15)["id"]
    sx.session().ex("paint.setFill", ids=[label], color="#16143C")
    room.add(label, z=z + 34, face=True)
    space.line([room.member("Ball"), room.member("Lamp Ring")], width=1.5, color="#3B5BDB", dash=[5, 3])

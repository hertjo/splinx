# Examples for splinx.three.gltf. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% import_scene
import os

from splinx import draw as sx
from splinx.three import gltf

# three solids written as one glTF file, then read back as a live 3D scene seen through a turned stage camera
with sx.doc("three-gltf-import-scene", 420, 240):
    s = sx.session()
    ids = []
    for k, (colour, depth) in enumerate((("#3B5BDB", 60), ("#E8590C", 100), ("#2B8A3E", 40))):
        b = sx.rect(60 + 110 * k, 80, 80, 80, fill=colour, stroke=None)
        s.ex("effect.apply", effect="threeD.extrude", ids=[b.id], params={"depth": depth})
        ids.append(b.id)
    path = os.path.abspath("blocks.glb")
    s.ex("threeD.export", path=path, ids=ids, turned=False)
    s.ex("edit.clear", ids=ids)
    room = gltf.import_scene(path)
    room.set(rotate_x=60, rotate_z=-25)
    print(room, "scale", round(room.scale, 1), "pt per metre")

# %% ImportedScene
import os

from splinx import draw as sx
from splinx.three import gltf

# an imported scene's members by name: one recoloured, one hidden, the camera turned
with sx.doc("three-gltf-imported-scene", 420, 240):
    s = sx.session()
    ids = []
    for k, colour in enumerate(("#3B5BDB", "#E8590C", "#2B8A3E")):
        b = sx.rect(60 + 110 * k, 80, 80, 80, fill=colour, stroke=None)
        s.ex("effect.apply", effect="threeD.extrude", ids=[b.id], params={"depth": 50 + 30 * k})
        s.ex("layer.setProps", ids=[b.id], name=("Left", "Middle", "Right")[k])
        ids.append(b.id)
    path = os.path.abspath("row.glb")
    s.ex("threeD.export", path=path, ids=ids, turned=False)
    s.ex("edit.clear", ids=ids)
    room = gltf.import_scene(path)
    print([m.name for m in room])
    s.ex("paint.setFill", ids=[room.member("Middle").id], color="#C2255C")
    s.ex("object.hide", ids=[room.member("Right").id])
    room.set(rotate_x=55, rotate_z=20)

# %% Member
import os

from splinx import draw as sx
from splinx.three import gltf

# a member's own options: the left block made metal and turned 30° about its vertical, the right one scaled up
with sx.doc("three-gltf-member", 420, 240):
    s = sx.session()
    ids = []
    for k, name in enumerate(("Left", "Right")):
        b = sx.rect(90 + 160 * k, 80, 80, 80, fill=("#3B5BDB", "#E8590C")[k], stroke=None)
        s.ex("effect.apply", effect="threeD.extrude", ids=[b.id], params={"depth": 60})
        s.ex("layer.setProps", ids=[b.id], name=name)
        ids.append(b.id)
    path = os.path.abspath("pair.glb")
    s.ex("threeD.export", path=path, ids=ids, turned=False)
    s.ex("edit.clear", ids=ids)
    room = gltf.import_scene(path)
    room.set(rotate_x=58, rotate_z=-20)
    left, right = room.member("Left"), room.member("Right")
    left.set(material="metal", roughness=25, turn_z=30)
    right.set(scale_x=1.3, scale_y=1.3, scale_z=1.6)
    print(left, "at", tuple(round(v, 1) for v in left.at()))

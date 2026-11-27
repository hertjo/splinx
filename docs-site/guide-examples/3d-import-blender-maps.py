import json
import os
import struct

from PIL import Image

from splinx import draw as sx
from splinx.anim import space

# The books, the magnifying glass and the walnut table ray traced twice through the same camera: on the left with the
# file's material maps left out, on the right with them read per texel (the leather's and the wood's normal maps,
# the wood's roughness, and occlusion from the red of each ARM texture).

def patched(src, dst, maps):
    """still-life.glb with its normal, occlusion and metallic-roughness maps removed (maps=False), or with an
    occlusion map added wherever a material's metallic-roughness texture is an ARM image (occlusion in its red)."""
    data = open(src, "rb").read()
    n = struct.unpack_from("<I", data, 12)[0]
    doc, rest = json.loads(data[20:20 + n]), data[20 + n:]
    for m in doc["materials"]:
        pbr = m.get("pbrMetallicRoughness", {})
        arm = pbr.get("metallicRoughnessTexture")
        if not maps:
            m.pop("normalTexture", None)
            m.pop("occlusionTexture", None)
            pbr.pop("metallicRoughnessTexture", None)
        elif arm and "_arm" in doc["images"][doc["textures"][arm["index"]]["source"]].get("name", ""):
            m["occlusionTexture"] = dict(arm)
    js = json.dumps(doc).encode()
    js += b" " * (-len(js) % 4)
    with open(dst, "wb") as f:
        f.write(b"glTF" + struct.pack("<II", 2, 20 + len(js) + len(rest)) + struct.pack("<I", len(js)) + b"JSON" + js + rest)
    return dst

shots = []
for maps in (False, True):
    name = "maps-on" if maps else "maps-off"
    with sx.doc(name, 480, 400):
        room = sx.import_scene(patched("still-life.glb", f"{name}.glb", maps))
        space.frame([room.member(n) for n in ("Book Atlas Binding", "Book Elements Binding", "Book Notes Binding")], margin=0.04)
        room.set(render="raytraced", samples=48, denoise=True,
                 environment={"file": "reading_room_1k.hdr", "rotate": 110, "strength": 35, "keepLights": True})
        shots.append(os.path.join(sx.OUT, f"{name}.png"))
        sx.session().ex("document.export", path=shots[-1], ppi=144)
        room.set(render="vector")

# the two side by side, labelled
a, b = (Image.open(p).convert("RGB") for p in shots)
pair = Image.new("RGB", (a.width + b.width + 16, a.height), "white")
pair.paste(a, (0, 0))
pair.paste(b, (a.width + 16, 0))
pair.save(os.path.join(sx.OUT, "3d-import-blender-maps.png"))
print("left: maps left out; right: normal, roughness and occlusion maps per texel")

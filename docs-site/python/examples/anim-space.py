# Examples for splinx.anim.space. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is
# shown.

# %% place
from splinx import draw as sx
from splinx.anim import space

# the same card and label in a scene, the label lying in the page (left) and facing the camera (right)
with sx.doc("space-place", 460, 200):
    s = sx.session()
    for k, face in enumerate((False, True)):
        card = sx.rect(60 + 230 * k, 70, 120, 70, fill="#3B5BDB", stroke=None)
        s.ex("effect.apply", effect="threeD.extrude", ids=[card.id], params={"depth": 20})
        label = s.ex("text.create", x=88 + 230 * k, y=110, text="engine", size=16)["id"]
        space.place(label, z=10, face=face)
        space.scene([card, label], tilt=58, turn=25)
        sx.text("lying in its plane" if not face else "facing the camera", 120 + 230 * k, 190, 10, "#6C6A8E", anchor="center")

# %% scene
from splinx import draw as sx
from splinx.anim import space

# one row of blocks under three cameras: turned 0°, 30° and 60°
with sx.doc("space-scene", 560, 170):
    s = sx.session()
    for k, turn in enumerate((0, 30, 60)):
        blocks = [sx.rect(40 + 185 * k + 38 * j, 60, 30, 30, fill=("#3B5BDB", "#E8590C", "#16143C")[j], stroke=None) for j in range(3)]
        for b in blocks:
            s.ex("effect.apply", effect="threeD.extrude", ids=[b.id], params={"depth": 30})
        space.scene(blocks, tilt=55, turn=turn)
        sx.text(f"turn {turn}°", 95 + 185 * k, 160, 10, "#6C6A8E", anchor="center")

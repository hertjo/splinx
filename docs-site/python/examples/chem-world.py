# Examples for splinx.chem.world. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% World
from splinx import chem
from splinx import draw as sx

# several molecules in one space, depth-sorted and fading into the background with distance
world = chem.World(background="#08072A", fog=(4, 30))
world.add(chem.example("caffeine"), at=(0, 0, 0))
world.add(chem.example("benzene"), at=(9, 6, 2), turn=chem.turn((1, 0, 0), 50))
world.add(chem.example("water"), at=(-8, 9, 3))
world.add(chem.example("ethyl acetate"), at=(-4, 20, -2))
world.add(chem.example("acetic acid"), at=(12, 22, 0))
with sx.doc("chem-world-World", 480, 270):
    sx.rect(0, 0, 480, 270, fill="#08072A")
    world.draw(0, 0, 480, 270, chem.Eye((1, 9, 0), az=-100, el=25, scale=15, distance=40))

# %% Eye
from splinx import chem
from splinx import draw as sx

world = chem.World(background="#08072A")
world.add(chem.example("caffeine"))
eyes = [("from above", chem.Eye(az=-90, el=80, scale=13)),
        ("from the side", chem.Eye(az=0, el=5, scale=13)),
        ("close, perspective", chem.Eye(az=-60, el=35, scale=15, distance=10))]
with sx.doc("chem-world-Eye", 540, 200):
    sx.rect(0, 0, 540, 200, fill="#08072A")
    for i, (label, eye) in enumerate(eyes):
        world.draw(10 + 177 * i, 0, 170, 180, eye)
        sx.text(label, 95 + 177 * i, 190, 9.5, anchor="center", color="#ECE9FF")

# %% eye_path
import numpy as np

from splinx import chem
from splinx import draw as sx

world = chem.World(background="#08072A")
world.add(chem.example("caffeine"))
keys = [(0.0, chem.Eye(az=-90, el=80, scale=8)), (0.5, chem.Eye(az=0, el=20, scale=11)),
        (1.0, chem.Eye(az=90, el=10, scale=9))]
us = np.linspace(0, 1, 5)
with sx.doc("chem-world-eye_path", 600, 150):
    sx.rect(0, 0, 600, 150, fill="#08072A")
    for i, u in enumerate(us):  # the eye at five points of a smooth path through the three keys
        world.draw(120 * i, 0, 120, 125, chem.eye_path(keys, u))
        sx.text(f"u = {u:.2f}", 60 + 120 * i, 140, 9.5, anchor="center", color="#ECE9FF")

# %% turn
from splinx import chem
from splinx import draw as sx

world = chem.World(background="#08072A")
m = chem.example("acetic acid")
for k in range(6):  # the same molecule turned 0°, 60°, … about the z axis
    world.add(m, at=(6 * k, 0, 0), turn=chem.turn((0, 0, 1), 60 * k))
with sx.doc("chem-world-turn", 600, 140):
    sx.rect(0, 0, 600, 140, fill="#08072A")
    world.draw(0, 0, 600, 125, chem.Eye((15, 0, 0), az=-90, el=60, scale=18))
    for k in range(6):
        sx.text(f"{60 * k}°", 300 + 18 * (6 * k - 15), 132, 9.5, anchor="center", color="#ECE9FF")

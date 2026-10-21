"""Ubiquitin folding up along its chain: the textbook cartoon built from the N terminus to the C terminus.

Ubiquitin (PDB 1UBQ, 76 residues, Vijay-Kumar, Bugg and Cook 1987) is the classic β-grasp fold: a five-stranded mixed
β sheet wrapped around one α helix. The backbone grows residue by residue as the spline through its Cα atoms; each
element takes its shape as it is reached — strands as broad arrows pointing from N to C, the α helix (residues
23–34) and the short 3₁₀ helix (56–59) as ribbons, loops as thin tubes, coloured by secondary structure as the PDB
file records it. The fold turns once around, then its molecular surface (van der Waals, the heavy atoms of the
protein) fades in over it, translucent: the compact globule the chain makes.

The structure is read from ``tests/data/1ubq.cif.gz`` (bundled; ``chem.protein("1UBQ")`` fetches the same entry).
Run from the app's Script panel to watch it on the timeline, or: python examples/chem/protein_cartoon.py (writes
figs/*.mp4).
"""
import os

import numpy as np

from splinx import chem
from splinx import draw as sx

W, H = 960, 540
BG = "#08072A"
HERE = os.path.dirname(os.path.abspath(__file__))
p = chem.protein(os.path.join(HERE, "..", "..", "tests", "data", "1ubq.cif.gz"))

world = chem.World(background=BG, fog=(1e6, 2e6))
fold = world.add(p, color="ss")
# the surface in the cartoon's coordinates: it turns with it
skin = world.add_surface(p.surface("vdw"), follow=fold, colors="#9A93F5", alpha=0.2,
                         bands=2, rim=False, opacity=0.0)

BOX, R = p.frame()
CENTER = (p.ca.mean(0) + BOX) / 2  # between the fold's centre of mass and the tail's reach: steady in the middle
T_GROW, T_TURN, T_SKIN, T_END = (0.6, 10.5), (10.0, 16.5), (15.5, 18.5), 21.0
smooth = lambda x: float(np.clip(x, 0, 1) ** 2 * (3 - 2 * np.clip(x, 0, 1)))  # noqa: E731


def eye_at(t):
    grow = (t - T_GROW[0]) / (T_GROW[1] - T_GROW[0])
    az = -105 + 55 * smooth(grow) + 360 * smooth((t - T_TURN[0]) / (T_TURN[1] - T_TURN[0])) + 6.0 * max(t - 16.5, 0)
    el = 12 + 10 * smooth(grow) - 4 * smooth((t - T_SKIN[0]) / 3)
    scale = H / (2 * R) * (1.04 - 0.1 * smooth((t - T_SKIN[0]) / 3))
    return chem.Eye(tuple(CENTER), az, el, scale)


def frame(u):
    t = u * T_END
    g = np.clip((t - T_GROW[0]) / (T_GROW[1] - T_GROW[0]), 0, 1)
    fold.upto = None if g >= 1 else -0.5 + g * len(p)  # residues reached so far, at an even pace
    skin.opacity = smooth((t - T_SKIN[0]) / (T_SKIN[1] - T_SKIN[0]))
    world.draw(0, 0, W, H, eye_at(t))


sx.background(BG)
sx.play(sx.Animate(frame), duration=T_END, ease="linear")

sx.Anim("protein_cartoon", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline

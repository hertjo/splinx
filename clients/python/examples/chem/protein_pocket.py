"""HIV-1 protease and indinavir: the dimer built from N to C, then a flight into the binding pocket.

HIV-1 protease (PDB 1HSG, Chen et al. 1994) is a homodimer of two 99-residue chains; the drug indinavir (MK1) sits
in the tunnel between them, under the two flaps. The cartoon grows from each chain's N terminus to its C terminus,
coloured by chain, turns once, and its translucent molecular surface fades in. The eye then flies into the pocket:
the drug in ball and stick, the side chains around it as thin sticks, both catalytic aspartates (Asp25 of each
chain) lit in ink with their side chains as bold sticks, one small label, and a closing orbit around the drug.
Colours from the palette only.

The structure is read from ``tests/data/1hsg.cif.gz`` (bundled; ``chem.protein("1HSG")`` fetches the same entry).
Run from the app's Script panel to watch it on the timeline, or: python examples/chem/protein_pocket.py (writes
figs/*.mp4).
"""
import os

import numpy as np

from splinx import chem
from splinx import draw as sx

W, H = 960, 540
BG, INK = "#08072A", "#ECE9FF"
HERE = os.path.dirname(os.path.abspath(__file__))
p = chem.protein(os.path.join(HERE, "..", "..", "tests", "data", "1hsg.cif.gz"))
drug = p.ligands[0]                                       # MK1, indinavir
asp = [p.residue("A", 25), p.residue("B", 25)]           # the catalytic pair, one per chain

world = chem.World(background=BG, fog=(25, 140), haze=0.75, near=6.0)
fold = world.add(p, color="chain", ligands=[drug], sticks=p.pocket(), atom_color="palette",
                 highlight=asp, highlight_color=INK, highlight_sticks=True)
chain_colors = chem.cartoon_colors(p, "chain")
fold.colors = chain_colors.copy()                        # the highlight comes in later (below)
skin = world.add_surface(p.surface("vdw"), follow=fold, colors="#9A93F5", alpha=0.16, bands=2, rim=False,
                         opacity=0.0)
label = world.label(fold, "Asp25", residue=asp[0], atom="tip", size=10, opacity=0.0)

T = 20.0
smooth = lambda x: float(np.clip(x, 0, 1) ** 2 * (3 - 2 * np.clip(x, 0, 1)))  # noqa: E731
ramp = lambda t, a, b: smooth((t - a) / (b - a))  # noqa: E731

CENTER, R = p.frame()
HEART = drug.molecule.coords.mean(0)
wide = lambda az, el: chem.Eye(tuple(CENTER), az, el, H / (2.2 * R))  # noqa: E731
close = lambda az, el: chem.Eye(tuple(HEART), az, el, 21.0, distance=70)  # noqa: E731
KEYS = [(0.0, wide(-100, 10)), (6.5 / T, wide(-60, 16)), (9.0 / T, wide(120, 16)), (11.3 / T, wide(300, 14)),
        (12.3 / T, wide(300, 14)), (15.3 / T, close(345, 14)), (17.5 / T, close(410, 20)), (1.0, close(480, 16))]


def frame(u):
    t = u * T
    g = np.clip((t - 0.6) / 5.9, 0, 1)
    fold.upto = -0.5 if g <= 0 else (None if g >= 1 else -0.5 + g * len(p))  # residues reached, at an even pace
    skin.opacity = ramp(t, 10.8, 12.8) * (1 - 0.45 * ramp(t, 13.5, 16))
    inside = ramp(t, 12.6, 14.4)
    for it in fold.ligand_items + fold.stick_items:
        it.opacity = inside
    lit = ramp(t, 14.8, 15.8)
    for it in fold.highlight_items:
        it.opacity = lit
    fold.colors = chain_colors.copy()
    fold.colors[asp] = chain_colors[asp] * (1 - lit) + np.array([236.0, 233.0, 255.0]) * lit
    label.opacity = ramp(t, 15.4, 16.2)
    world.draw(0, 0, W, H, chem.eye_path(KEYS, u))


sx.background(BG)
sx.play(sx.Animate(frame), duration=T, ease="linear")

sx.Anim("protein_pocket", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline

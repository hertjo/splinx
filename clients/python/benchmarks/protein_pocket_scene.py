"""Benchmark: the protein pocket scene as the panel agent first wrote it (HIV-1 protease 1HSG with indinavir).

The cartoon grows N to C, turns once, a translucent surface fades in, the eye flies into the binding pocket (drug
in ball and stick, pocket side chains as sticks), both Asp25 pulse, a hand-made label, then an orbit. It reads the
bundled test structure, so it runs offline::

    python -m splinx profile clients/python/benchmarks/protein_pocket_scene.py --count 60
"""
import os

import numpy as np

from splinx import chem
from splinx import draw as sx

W, H = 960, 540
BG = "#08072A"
BLUE_A, BLUE_B = "#1EAAF3", "#2A22C8"          # blue, indigo: the two halves of the dimer
LILAC, PALE, SURF = "#C9C6FF", "#ECE9FF", "#9A93F5"
T = 20.0

p = chem.protein(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tests", "data", "1hsg.cif.gz"))
lig = p.ligands[0]
pocket = p.pocket()
ASP = [p.residue("A", 25), p.residue("B", 25)]
hexrgb = lambda h: np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], float)  # noqa: E731
base = np.array([hexrgb(BLUE_A) if c == "A" else hexrgb(BLUE_B) for c in p.res_chain])


def mix(a, b, k):
    c = hexrgb(a) * (1 - k) + hexrgb(b) * k
    return "#%02x%02x%02x" % tuple(int(round(v)) for v in c)


world = chem.World(background=BG, fog=(25, 140), haze=0.75, near=6.0)
fold = world.add(p, color="chain", sticks=pocket, ligands=[lig])
fold.colors = base.copy()
skin = world.add_surface(p.surface("vdw"), follow=fold, colors=SURF, alpha=0.14, bands=2, rim=False, opacity=0.0)

BOX, R = p.frame()
CENTER = p.ca.mean(0)
HEART = lig.molecule.coords.mean(0)
OD = p.coords[p.select("chain A and resi 25 and name OD2")[0]]

smooth = lambda x: float(np.clip(x, 0, 1) ** 2 * (3 - 2 * np.clip(x, 0, 1)))  # noqa: E731
ramp = lambda t, a, b: smooth((t - a) / (b - a))  # noqa: E731

wide = lambda az, el: chem.Eye(tuple(CENTER), az, el, 10.0, shift=(0, 14))  # noqa: E731
close = lambda az, el: chem.Eye(tuple(HEART), az, el, 21.0, distance=70)  # noqa: E731
keys = [(0.0, wide(-100, 10)), (6.5 / T, wide(-60, 16)), (9.0 / T, wide(120, 16)), (11.3 / T, wide(300, 14)),
        (12.5 / T, wide(300, 14)), (15.5 / T, close(345, 14)), (18.0 / T, close(420, 20)), (1.0, close(490, 16))]


def label(eye, t):
    a = ramp(t, 15.4, 16.2) * (1 - ramp(t, 19.0, 19.8))
    if a <= 0.01:
        return
    R_, U_, D_ = eye.axes()
    d = OD - np.asarray(eye.position())
    k = eye.scale * eye.distance / (-d @ D_)
    x = W / 2 + k * (d @ R_) + eye.shift[0]
    y = H / 2 - k * (d @ U_) + eye.shift[1]
    col = mix(BG, PALE, a)
    sx.circle(x, y, 7, stroke=col, width=1.2, fill=None)
    sx.poly([(x + 5, y - 5), (x + 34, y - 30)], stroke=col, width=1.0)
    sx.tex(r"\textsf{Asp25}", x + 38, y - 33, 13, col)


def frame(u):
    t = u * T
    g = np.clip((t - 0.8) / 5.7, 0, 1)
    fold.upto = -0.5 if g <= 0 else (None if g >= 1 else -0.5 + g * len(p))
    skin.opacity = ramp(t, 11.2, 13.2) * (1 - 0.5 * ramp(t, 14, 16.5))
    reveal = ramp(t, 12.6, 14.6)
    for it in fold.ligand_items + fold.stick_items:
        it.opacity = reveal
    pulse = ramp(t, 15.4, 16.2) * (1 - ramp(t, 18.6, 19.6)) * (0.65 + 0.35 * np.sin(2 * np.pi * (t - 15.4) / 1.1) ** 2)
    col = base.copy()
    for k in ASP:
        col[k] = base[k] * (1 - pulse) + hexrgb(PALE) * pulse
    fold.colors = col
    eye = chem.eye_path(keys, u)
    world.draw(0, 0, W, H, eye)
    label(eye, t)


sx.background(BG)
sx.play(sx.Animate(frame), duration=T, ease="linear")
sx.Anim("protein_pocket_scene", W, H, fps=25).preview()

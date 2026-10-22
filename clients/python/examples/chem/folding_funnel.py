"""Protein G B1 domain folding down its energy surface: the cartoon on the left, on the right the energy of the run
over two progress coordinates in 3D, the path it took and the state now as a glowing ball rolling down it.

``chem.fold`` folds protein G B1 (PDB 1PGA) from a random coil in a Cα structure-based (Gō) model (Clementi, Nymeyer
and Onuchic 2000; it folds to the known structure by construction). ``chem.FoldFunnel(f)`` places every frame at
(Q, RMSD to native, energy) and smooths those energies over a grid of (Q, RMSD) with a Gaussian kernel; where the
run never went the surface fades out. It is a picture of the energies the run passed through, not a computed
free-energy surface (that would need equilibrium sampling). The surface is drawn on 3D axes as smooth iso-energy
bands with a few iso-lines;
the camera orbits slowly. The playback follows ``chem.FoldClock``: fast on the plateau, slow through the transition
state; the ball glows as the fold locks in.

The structure is read from ``tests/data/1pga.cif.gz`` (bundled). Run from the app's Script panel to watch it on the
timeline, or: python examples/chem/folding_funnel.py (writes figs/*.mp4).
"""
import os

import numpy as np

from splinx import chem
from splinx import draw as sx

W, H = 960, 540
BG, INK, SOFT, SKY, VIOLET, LILAC = "#08072A", "#ECE9FF", "#9C9AE8", "#1EAAF3", "#6B67EE", "#C9C6FF"
MONO = "JetBrains Mono"
HERE = os.path.dirname(os.path.abspath(__file__))
PDB = os.path.join(HERE, "..", "..", "tests", "data", "1pga.cif.gz")

p = chem.protein(PDB)
f = chem.fold(p, frames=600)
F = len(f)
world = chem.World(background=BG, fog=(12, 55), haze=0.55)
fold = world.add(f, color="ss", smooth=1.0, blend=3.0, lockin=True)
fun = chem.FoldFunnel(f)

T, T0, T1 = 32.0, 3.0, 28.0
clock = chem.FoldClock(f, duration=T1 - T0, start=T0, fast=6.0, slow=0.3)
idx = np.arange(F)
smooth = lambda x: float(np.clip(x, 0, 1) ** 2 * (3 - 2 * np.clip(x, 0, 1)))  # noqa: E731
ramp = lambda t, a, b: smooth((t - a) / (b - a))  # noqa: E731


def box(a, r):
    return np.convolve(np.r_[[a[0]] * r, a, [a[-1]] * r], np.ones(2 * r + 1) / (2 * r + 1), "valid")


cen = np.array([box(c, 60) for c in fold.frames.mean(1).T]).T
reach = box(np.percentile(np.linalg.norm(fold.frames - fold.frames.mean(1, keepdims=True), axis=2), 92, axis=1), 60)


def frame(u):
    t = u * T
    k = clock.frame(t)
    fold.show(k / (F - 1))
    fold.opacity = ramp(t, 0.3, 1.6)
    c = tuple(float(np.interp(k, idx, cen[:, d])) for d in range(3))
    r = float(np.interp(k, idx, reach))
    world.draw(0, 40, 450, H - 80, chem.Eye(c, -95 + 80 * ramp(t, T0, T), 16, 175 / (r + 4)))
    o = ramp(t, 0.6, 2.2)
    fun.draw(450, 40, 500, 470, k, az=-70 + 14 * ramp(t, 0, T), el=27 + 8 * ramp(t, 0, T), zoom=1.05,
             opacity=o, glow=1.0 + 2.0 * fold.lockin.now())
    sx.text("Protein G B1 domain", 36, 52, 17, INK, weight="semibold")
    sx.text("folding down its energy surface  ·  Cα structure-based model", 36, 71, 9.5, SOFT)
    sx.text("surface: potential energy of the sampled frames, kernel-smoothed over (Q, RMSD); faded where the run "
            "never went. Not a free-energy surface.", 36, 512, 8.5, SOFT, opacity=100 * o)
    sx.text(clock.label(t) if T0 <= t <= T1 else "1.0×", W - 36, 52, 11, LILAC, "right", font=MONO,
            opacity=100 * o)
    sx.text(f"Q {f.q[int(round(k))]:.2f}   RMSD {f.rmsd[int(round(k))]:4.1f} Å", W - 36, 70, 9, SOFT, "right",
            font=MONO, opacity=100 * o)


sx.background(BG)
sx.play(sx.Animate(frame), duration=T, ease="linear")

sx.Anim("folding_funnel", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline

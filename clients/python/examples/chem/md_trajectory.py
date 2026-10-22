"""A real simulation: the chignolin mutant CLN025 unfolds and folds again, 60 ns of an unbiased all-atom molecular
dynamics run, with the folding visuals.

Data: V. Rizzi, M. Héritier, S. Aureli, N. Piasentin and F. L. Gervasio, reference unbiased trajectories of
CLN025 (GROMACS 2023, CHARMM22*), Zenodo (2025), doi:10.5281/zenodo.15583283, CC BY 4.0. Changes: of run 3's 100 µs
the frames from 1465 to 1525 ns are used (every 4th: 40 ps apart), read from the start of the archive's XTC on the
first run (101.7 MB, checked by SHA-256, then about 4 MB kept in the cache: see ``chignolin_data.py``); the archive
has no PDB, so the topology is written from the CHARMM residue templates and checked bond by bond against the
frames. The reference native structure is the crystal structure PDB 5AWL (fetched from RCSB once).

``chem.md`` reads the XTC lazily with that topology and measures per frame Q (heavy-atom native contacts of 5AWL),
the Cα RMSD to 5AWL, DSSP from the real backbone and the backbone hydrogen bonds by their DSSP energy (the
trajectory's own amide hydrogens). On screen: the cartoon on the real carbonyls with the side chains as sticks
(Tyr2 and Trp9 pack across the hairpin), the 5AWL hydrogen bonds as dashes made frame by frame, the native contacts
lighting up, Q(t) and RMSD(t), the contact map, and in the corner the free-energy landscape over (Q, RMSD) from how
often this window visits each region (−ln P, a rough picture from 60 ns, not a converged free energy). Playback
follows ``chem.FoldClock``: faster through the unfolded wait, slow through the refolding.

Run from the app's Script panel to watch it on the timeline, or: python examples/chem/md_trajectory.py (downloads the
data once, then writes figs/md_trajectory.mp4).
"""
import os
import sys

import numpy as np

from splinx import chem
from splinx import draw as sx

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import chignolin_data  # noqa: E402

W, H = 960, 540
BG, INK, SOFT, SKY, VIOLET, LILAC = "#08072A", "#ECE9FF", "#9C9AE8", "#1EAAF3", "#6B67EE", "#C9C6FF"
MONO = "JetBrains Mono"

TOP, XTC = chignolin_data.fetch()
md = chem.md(TOP, XTC, reference="5AWL", stride=4)
F = len(md)
world = chem.World(background=BG, fog=(14, 50), haze=0.5)
fold = world.add(md, color="ss", smooth=1.5, blend=3.0, ghost=0.9, hbonds=dict(width=0.12, opacity=0.95),
                 contacts=dict(width=0.06, opacity=0.45), lockin=True, sticks=True)
fun = chem.FoldFunnel(md, trim=0.3, bandwidth=0.1, zlim=(0, float(md.energy.max())))

T, T0, T1 = 36.0, 3.0, 32.0  # intro, the run on the clock from T0 to T1, the close
clock = chem.FoldClock(md, duration=T1 - T0, start=T0, fast=3.0, slow=0.3)
ts = clock.transition
idx = np.arange(F)
smooth = lambda x: float(np.clip(x, 0, 1) ** 2 * (3 - 2 * np.clip(x, 0, 1)))  # noqa: E731
ramp = lambda t, a, b: smooth((t - a) / (b - a))  # noqa: E731


def box(a, r):
    return np.convolve(np.r_[[a[0]] * r, a, [a[-1]] * r], np.ones(2 * r + 1) / (2 * r + 1), "valid")


cen = np.array([box(c, 80) for c in fold.frames.mean(1).T]).T
reach = box(np.percentile(np.linalg.norm(fold.frames - fold.frames.mean(1, keepdims=True), axis=2), 92, axis=1), 80)
qs = box(md.q, 12)
unf = int(np.argmax(qs < 0.4))  # where it has come apart
CAPTIONS = [(0, "folded: a β-hairpin, Tyr2 and Trp9 packed across it"), (max(unf - 40, 1), "the hairpin comes apart"),
            (unf + 60, "unfolded: the chain searches"), (ts.start, "refolding: the turn and its hydrogen bonds return"),
            (ts.end + 20, "folded again")]
SPAN = [(ts.start, ts.end, "refolding", ts.peak)]
RX, RW = 646, 274


def frame(u):
    t = u * T
    k = clock.frame(t)
    fold.show(k / (F - 1))
    fold.ghost.opacity = 1.0 - 0.9 * ramp(t, 0.8, T0)
    fold.opacity = ramp(t, 0.6, 2.2)
    for it in fold.md_atoms.items:
        it.opacity = 0.6 * fold.opacity
    c = tuple(float(np.interp(k, idx, cen[:, d])) for d in range(3))
    r = float(np.interp(k, idx, reach))
    az = -100 + 70 * ramp(t, 0, T)
    el = 14 + 8 * np.sin(np.pi * u)
    world.draw(0, 0, 610, H, chem.Eye(c, az, el, 230 / (r + 4)))
    # titles, time, captions
    sx.text("Chignolin CLN025 unfolds and folds again", 36, 50, 16, INK, weight="semibold")
    sx.text("unbiased all-atom MD  ·  CHARMM22*  ·  60 ns of a 100 µs run", 36, 68, 9.5, SOFT)
    sx.text(f"t = {np.interp(k, idx, md.time):7.1f} ns", 36, 106, 12, LILAC, font=MONO, weight="medium")
    op_run = ramp(t, T0 - 0.4, T0 + 0.2)
    lab = max((cap for cap in CAPTIONS if cap[0] <= k), key=lambda cap: cap[0])
    fresh = ramp(t, clock.at(lab[0]), clock.at(lab[0]) + 0.5) if lab[0] > 0 else 1.0
    sx.text(lab[1], 96, 486, 11, INK, opacity=100 * fresh)
    sx.text("playback", 36, 472, 8, SOFT, opacity=100 * op_run)
    sx.text(clock.label(t), 36, 488, 12, LILAC, font=MONO, weight="medium", opacity=100 * op_run)
    sx.text(chignolin_data.CREDIT + "  ·  frames 1465–1525 ns of run 3", 36, 524, 7.5, SOFT)
    # the panels, in step with the frame
    op = ramp(t, T0 - 1.2, T0)
    if op > 0.004:
        o = 100 * op
        chem.fold_series(md, "q", RX, 58, RW, 48, k, SKY, opacity=op, spans=SPAN, title="native contacts (5AWL)")
        chem.fold_series(md, "rmsd", RX, 140, RW, 48, k, VIOLET, opacity=op, spans=[SPAN[0][:2] + ("",)],
                         title="Cα RMSD to 5AWL")
        chem.contact_map(md, RX, 228, 92, k, flash=True, opacity=op)
        for j, line in enumerate(("Q: heavy-atom native contacts", "dashes: backbone H-bonds of 5AWL,",
                                  "made by their DSSP energy", "sticks: side chains")):
            sx.text(line, RX + 112, 246 + 12 * j, 7.5, SOFT, opacity=o)
        sx.text("free-energy landscape", RX, 352, 9, INK, weight="medium", opacity=o)
        sx.text("−ln P(Q, RMSD) over this window", RX, 364, 7.5, SOFT, opacity=o)
        fun.draw(RX - 30, 352, 320, 186, k, az=-128, el=30, zoom=1.25, opacity=op, size=7.0, margin=22,
                 labels=("Q", "RMSD (Å)", "kT"))


sx.background(BG)
sx.play(sx.Animate(frame), duration=T, ease="linear")

sx.Anim("md_trajectory", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline

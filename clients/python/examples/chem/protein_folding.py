"""Protein G B1 domain folding: from a random coil to the native fold, with what drives it drawn on the chain.

The B1 domain of streptococcal protein G (PDB 1PGA, 56 residues, Gallagher et al. 1994) packs one α helix across a
four-stranded β sheet. ``chem.fold`` simulates it in a Cα structure-based (Gō) model (Clementi, Nymeyer and Onuchic
2000): one bead per residue, an energy built from the native structure, Langevin dynamics from a random coil. The
model folds to the known structure by construction (it is not a prediction); what it shows is how: the chain
collapses, the hairpins and the helix form, and the fold locks in. The run is computed once (about a minute) and
cached.

On the chain, as it plays:
- the cartoon forms from the Cα trace per frame, over a faint native ghost;
- dashed backbone hydrogen bonds snap in as helix turns close and strands pair (``hbonds``: the native bonds, made
  when their Cα geometry is native-like; the model has no N, H or O);
- native contacts light up as thin lines and flash as each is made, with their cells on the contact map;
- hydrophobic residues glow as they are buried, and a faint cloud of water (an illustration, not solvent) is pushed
  out of the core;
- a time remap fast-forwards the wait on the plateau and slows down through the transition state (marked on Q(t));
  the playback speed shows bottom left; the fold glows as it locks in.
At the end each residue is coloured by when it settled into its native place (the folding nucleus first, bright sky;
the last, deep violet), revealed in that order.

The structure is read from ``tests/data/1pga.cif.gz`` (bundled; ``chem.protein("1PGA")`` fetches the same entry).
Run from the app's Script panel to watch it on the timeline, or: python examples/chem/protein_folding.py (writes
figs/*.mp4).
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
F, n = len(f), len(f.native)
world = chem.World(background=BG, fog=(12, 55), haze=0.55)
fold = world.add(f, color="ss", smooth=1.0, blend=3.0, ghost=0.9, hbonds=dict(width=0.16, opacity=0.95),
                 contacts=dict(width=0.07, opacity=0.4), glow=dict(opacity=0.8), water=dict(n=200, opacity=0.0),
                 lockin=True)

T, T0, T1, T2 = 38.0, 3.5, 27.0, 29.5  # intro, folding T0–T1 on the clock, the nucleus from T2
clock = chem.FoldClock(f, duration=T1 - T0, start=T0, fast=8.0, slow=0.25)
ts = clock.transition
t_ts0, t_ts1 = clock.at(ts.start), clock.at(ts.end)
heat = chem.nucleus_colors(f)
idx = np.arange(F)
smooth = lambda x: float(np.clip(x, 0, 1) ** 2 * (3 - 2 * np.clip(x, 0, 1)))  # noqa: E731
ramp = lambda t, a, b: smooth((t - a) / (b - a))  # noqa: E731


def box(a, r):
    return np.convolve(np.r_[[a[0]] * r, a, [a[-1]] * r], np.ones(2 * r + 1) / (2 * r + 1), "valid")


# the eye follows the chain's centre and its size slowly (no chasing): a moving average over the frames
cen = np.array([box(c, 60) for c in fold.frames.mean(1).T]).T
reach = box(np.percentile(np.linalg.norm(fold.frames - fold.frames.mean(1, keepdims=True), axis=2), 92, axis=1), 60)
native_reach = float(np.percentile(np.linalg.norm(f.native - f.native.mean(0), axis=1), 92))

# when things happen (from the per-frame secondary structure): captions
W_ss = fold.weights
helix = np.flatnonzero(f.native_ss == "H")


def runs(ss, code):
    out, k = [], 0
    while k < len(ss):
        j = k
        while j + 1 < len(ss) and ss[j + 1] == ss[k]:
            j += 1
        if ss[k] == code and j > k:
            out.append((k, j))
        k = j + 1
    return out


E_runs = runs(f.native_ss, "E")
first = lambda m: int(np.argmax(m)) if m.any() else F - 1  # noqa: E731
t_helix = first(W_ss[:, helix, 1].mean(1) > 0.6)
t_hp1 = first(W_ss[:, np.r_[E_runs[0][0]:E_runs[0][1] + 1, E_runs[1][0]:E_runs[1][1] + 1], 2].mean(1) > 0.6)
t_hp2 = first(W_ss[:, np.r_[E_runs[2][0]:E_runs[2][1] + 1, E_runs[3][0]:E_runs[3][1] + 1], 2].mean(1) > 0.6)
CAPTIONS = sorted([(0, "the chain collapses; hydrophobic residues are buried"),
                   (t_helix, "the helix zips: its hydrogen bonds snap in turn by turn"),
                   (t_hp1, "the N-terminal hairpin pairs"), (t_hp2, "the C-terminal hairpin pairs"),
                   (ts.start, "the transition state: the last climb of Q"), (ts.end, "the fold locks in")])
SPAN = [(ts.start, ts.end, "transition state", ts.peak)]

RX, RW = 646, 274  # the right column


def frame(u):
    t = u * T
    k = clock.frame(t)
    fold.show(k / (F - 1))
    # the native ghost: whole at first, faint while the chain folds, gone once it has arrived
    fold.ghost.opacity = 1.0 - 0.86 * ramp(t, 1.8, T0) - 0.14 * ramp(t, t_ts0, t_ts1 + 1.0)
    fold.opacity = ramp(t, 2.4, T0)
    late = ramp(t, T1 + 0.5, T2)  # the overlays make way for the nucleus
    fold.water.opacity = 0.32 * ramp(t, 2.6, T0 + 0.5) * (1 - late)
    fold.hbonds.opacity = 0.95 * (1 - late)
    fold.contacts.opacity = 0.4 * (1 - late)
    fold.glow.opacity = 0.8 * (1 - late)
    rev = chem.nucleus_reveal(f, ramp(t, T2, T - 2.5), spread=0.18)
    fold.overlay = (heat, rev) if t > T2 - 0.05 else None
    c = tuple(float(np.interp(k, idx, cen[:, d])) for d in range(3))
    r = float(np.interp(k, idx, reach))
    r = r + (native_reach - r) * (1 - ramp(t, 2.4, T0 + 0.5)) if t < T0 + 0.5 else r
    az = -95 + 18 * ramp(t, 0, T0) + 62 * ramp(t, T0, T1) + 60 * ramp(t, T1, T)
    el = 16 - 4 * ramp(t, T0, T1) + 10 * ramp(t, T1, T2 + 2)
    world.draw(0, 0, 610, H, chem.Eye(c, az, el, 205 / (r + 4)))
    # titles
    sx.text("Protein G B1 domain", 36, 52, 17, INK, weight="semibold")
    sub = "folding from a random coil" if t < T2 - 0.6 else "the folding nucleus: when each residue settled"
    sx.text(sub + "  ·  Cα structure-based model", 36, 71, 9.5, SOFT, opacity=100 * (1 - ramp(t, T2 - 1.2, T2 - 0.6)
                                                                                     + ramp(t, T2 - 0.6, T2)))
    # captions and the playback speed
    op_fold = ramp(t, T0 - 0.3, T0 + 0.3) * (1 - ramp(t, T1 + 0.5, T1 + 1.2))
    if op_fold > 0.004:
        lab = max((cap for cap in CAPTIONS if cap[0] <= k), key=lambda cap: cap[0])
        fresh = ramp(t, clock.at(lab[0]), clock.at(lab[0]) + 0.5) if lab[0] > 0 else 1.0
        sx.text(lab[1], 96, 505, 11, INK, opacity=100 * op_fold * fresh)
        sx.text("playback", 36, 491, 8, SOFT, opacity=100 * op_fold)
        sx.text(clock.label(t), 36, 507, 12, LILAC, font=MONO, weight="medium", opacity=100 * op_fold)
    oc = ramp(t, T - 5.5, T - 4.5)
    if oc > 0.004:
        sx.text("the N-terminal hairpin settles first, the C-terminal hairpin last", 36, 505, 11, INK,
                opacity=100 * oc)
    # panels, in step with the frame: the folding's, then the nucleus
    op = ramp(t, T0 - 1.0, T0) * (1 - ramp(t, T1 + 0.8, T2 - 0.4))
    if op > 0.004:
        chem.fold_series(f, "q", RX, 64, RW, 62, k, SKY, opacity=op, spans=SPAN)
        chem.fold_series(f, "rmsd", RX, 160, RW, 62, k, VIOLET, opacity=op, spans=[SPAN[0][:2] + ("",)])
        chem.contact_map(f, RX, 262, 126, k, flash=True, opacity=op)
        chem.fold_landscape(f, RX + RW - 126, 262, 126, 126, k, opacity=op)
        o = 100 * op
        sx.text("dashes: backbone H-bonds  ·  lines: native contacts  ·  glow: buried hydrophobic", RX, 430, 7.5,
                SOFT, opacity=o)
        sx.text("water: illustrative  ·  H-bonds from Cα geometry", RX, 442, 7.5, SOFT, opacity=o)
    on = ramp(t, T2 - 0.2, T2 + 0.8)
    if on > 0.004:
        chem.nucleus_strip(f, RX, 250, RW, reveal=rev, opacity=on)
        sx.text("settled: its native contacts and its helix or strand", RX, 310, 8.5, SOFT, opacity=100 * on)
        sx.text("formed from then on", RX, 323, 8.5, SOFT, opacity=100 * on)


sx.background(BG)
sx.play(sx.Animate(frame), duration=T, ease="linear")

sx.Anim("protein_folding", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline

"""Protein G B1 domain folding: from a random coil to the native fold, with its analysis beside it.

The B1 domain of streptococcal protein G (PDB 1PGA, 56 residues, Gallagher et al. 1994) packs one α helix across a
four-stranded β sheet. ``chem.fold`` simulates it in a Cα structure-based (Gō) model (Clementi, Nymeyer and Onuchic
2000): one bead per residue, an energy built from the native structure, Langevin dynamics from a random coil. The
model folds to the known structure by construction (it is not a prediction); what it shows is how: the chain
collapses, the helix nucleates and zips, the N-terminal hairpin pairs, then the C-terminal hairpin docks and the
fold locks in. The run is computed once (about a minute) and cached.

The cartoon is built from the Cα trace per frame and forms as it plays (helices widen into ribbons, strands grow
their arrowheads, N → C); the native structure is a faint ghost until the chain reaches it. Beside it, in step with
the frame: Q (the fraction of native contacts) and the RMSD to the native structure over time, the contact map
filling in above the diagonal (the target below it), energy against Q over the run (the funnel, the path so far,
the state now) and the secondary structure along the chain.

The structure is read from ``tests/data/1pga.cif.gz`` (bundled; ``chem.protein("1PGA")`` fetches the same entry).
Run from the app's Script panel to watch it on the timeline, or: python examples/chem/protein_folding.py (writes
figs/*.mp4).
"""
import os

import numpy as np

from splinx import chem
from splinx import draw as sx

W, H = 960, 540
BG, INK, SOFT, SKY, VIOLET, PALE = "#08072A", "#ECE9FF", "#9C9AE8", "#1EAAF3", "#6B67EE", "#C9C6FF"
HERE = os.path.dirname(os.path.abspath(__file__))
PDB = os.path.join(HERE, "..", "..", "tests", "data", "1pga.cif.gz")

p = chem.protein(PDB)
f = chem.fold(p, frames=600)
F, n = len(f), len(f.native)
world = chem.World(background=BG, fog=(12, 55), haze=0.55)
fold = world.add(f, color="ss", smooth=1.0, blend=3.0, ghost=0.9)

T, T0, T1 = 30.0, 3.5, 25.5  # seconds: the intro shows the native fold, the folding plays from T0 to T1
idx = np.arange(F)
smooth = lambda x: float(np.clip(x, 0, 1) ** 2 * (3 - 2 * np.clip(x, 0, 1)))  # noqa: E731
ramp = lambda t, a, b: smooth((t - a) / (b - a))  # noqa: E731


def box(a, r):
    return np.convolve(np.r_[[a[0]] * r, a, [a[-1]] * r], np.ones(2 * r + 1) / (2 * r + 1), "valid")


# the eye follows the chain's centre and its size slowly (no chasing): a moving average over 3 s of frames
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
CAPTIONS = [(0, "the chain collapses"), (t_helix, "the helix nucleates and zips"),
            (t_hp1, "the N-terminal hairpin pairs"), (t_hp2, "the C-terminal hairpin pairs"),
            (f.folded, "the fold locks in")]

RX, RW = 646, 274  # the right column


def ss_strip(x, y, w, op):
    op = 100 * op  # shapes take percent
    bw = w / n
    cols = fold.colors
    sh = fold._state[1]
    groups: dict = {}
    for r in range(n):
        h = 4 + 9 * sh[r, 1] + 5 * sh[r, 2]
        c = "#%02X%02X%02X" % tuple(int(v) for v in np.clip(cols[r], 0, 255))
        groups.setdefault(c, []).append(np.array([[x + r * bw + 0.5, y - h / 2], [x + (r + 1) * bw - 0.5, y - h / 2],
                                                  [x + (r + 1) * bw - 0.5, y + h / 2], [x + r * bw + 0.5, y + h / 2]]))
    for c, rects in groups.items():
        sx.multi(rects, True, fill=c, stroke=None, opacity=op)
    sx.text("secondary structure", x, y - 17, 9.5, INK, weight="medium", opacity=op)
    sx.text("N", x - 5, y + 3, 7.5, SOFT, "right", opacity=op)
    sx.text("C", x + w + 5, y + 3, 7.5, SOFT, opacity=op)
    lx = x + w
    for name, c in (("strand", VIOLET), ("helix", SKY)):
        lx -= sx.textw(name, 8.5) + 4
        sx.text(name, lx, y - 17, 8.5, c, opacity=op)
        lx -= 10


def frame(u):
    t = u * T
    g = np.clip((t - T0) / (T1 - T0), 0, 1)
    k = g * (F - 1)
    fold.show(g)
    # the native ghost: whole at first, faint while the chain folds, gone once it has arrived
    fold.ghost.opacity = 1.0 - 0.86 * ramp(t, 1.8, T0) - 0.14 * ramp(t, T1 - 1.5, T1 + 1.0)
    fold.opacity = ramp(t, 2.4, T0)
    c = tuple(float(np.interp(k, idx, cen[:, d])) for d in range(3))
    r = float(np.interp(k, idx, reach))
    r = r + (native_reach - r) * (1 - ramp(t, 2.4, T0 + 0.5)) if t < T0 + 0.5 else r
    az = -95 + 18 * ramp(t, 0, T0) + 62 * g + 34 * ramp(t, T1, T)
    el = 16 - 4 * g + 4 * ramp(t, T1, T)
    world.draw(0, 0, 610, H, chem.Eye(c, az, el, 205 / (r + 4)))
    # titles
    sx.text("Protein G B1 domain", 36, 52, 17, INK, weight="semibold")
    sx.text("folding from a random coil  ·  Cα structure-based model", 36, 71, 9.5, SOFT)
    lab = max((cap for cap in CAPTIONS if cap[0] <= k), key=lambda cap: cap[0])
    since = (k - lab[0]) / (F - 1) * (T1 - T0)
    op_cap = ramp(t, T0 - 0.3, T0 + 0.3) * min(1.0, since / 0.5 + 0.0) if t < T1 + 2 else 1 - ramp(t, T1 + 2, T1 + 3)
    sx.text(lab[1] if t < T1 + 2 else "", 36, 505, 11, INK, opacity=100 * float(np.clip(op_cap, 0, 1)))
    if t >= T1 + 2:
        sx.text(f"native fold reached  ·  RMSD {f.rmsd[-1]:.1f} Å", 36, 505, 11, INK,
                opacity=100 * ramp(t, T1 + 2.5, T1 + 3.5))
    # panels, in step with the frame
    op = ramp(t, T0 - 1.0, T0)
    if op > 0.004:
        chem.fold_series(f, "q", RX, 64, RW, 62, k, SKY, opacity=op)
        chem.fold_series(f, "rmsd", RX, 160, RW, 62, k, VIOLET, opacity=op)
        chem.contact_map(f, RX, 262, 126, k, opacity=op)
        chem.fold_landscape(f, RX + RW - 126, 262, 126, 126, k, opacity=op)
        ss_strip(RX, 462, RW, op)


sx.background(BG)
sx.play(sx.Animate(frame), duration=T, ease="linear")

sx.Anim("protein_folding", W, H, fps=25).mp4()   # from the app's Script panel: also its timeline

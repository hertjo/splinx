"""splinx.chem.trajectory: multi-frame XYZ / PDB / SDF, frames as molecules, smooth interpolation, alignment onto
frame 0, smoothing, playing it and using it in a World (tests/data/ethane-rotation.*: one methyl group of ethane
turning 120° in 9 frames while the molecule tumbles and drifts)."""
import os

import numpy as np
import pytest

from splinx import chem
from splinx.anim.morphs import capture
from splinx.chem.react3d import _kabsch

DATA = os.path.join(os.path.dirname(__file__), "data")
XYZ, PDB, SDF = (os.path.join(DATA, f"ethane-rotation.{e}") for e in ("xyz", "pdb", "sdf"))


def _dihedral(P, a, b, c, d):
    b0, b1, b2 = P[a] - P[b], P[c] - P[b], P[d] - P[c]
    b1 = b1 / np.linalg.norm(b1)
    v, w = b0 - (b0 @ b1) * b1, b2 - (b2 @ b1) * b1
    return np.degrees(np.arctan2(np.cross(b1, v) @ w, v @ w))


def test_reads_every_format_the_same():
    tx, tp, ts = chem.trajectory(XYZ), chem.trajectory(PDB), chem.trajectory(SDF)
    assert len(tx) == len(tp) == len(ts) == 9
    assert tx.elements == tp.elements == ts.elements == ["C", "C"] + ["H"] * 6
    assert np.allclose(tx.frames, tp.frames, atol=2e-3) and np.allclose(tx.frames, ts.frames, atol=2e-4)
    # bonds perceived once from frame 0 (XYZ), from CONECT (PDB) and from the file (SDF): the same graph
    as_set = lambda b: {tuple(sorted(p)) for p in b.tolist()}  # noqa: E731
    assert as_set(tx.bonds) == as_set(tp.bonds) == as_set(ts.bonds) and len(tx.bonds) == 7
    assert tx.name == "ethane-rotation" and tx.comments[3] == "ethane frame 3"
    with open(XYZ) as f:  # text works too, and a list of molecules
        assert np.allclose(chem.trajectory(f.read()).frames, tx.frames)
    assert np.allclose(chem.trajectory(chem.read_xyz(XYZ)).frames, tx.frames)
    assert np.allclose(chem.trajectory(tx.raw, elements=tx.elements).frames, tx.frames)


def test_frames_are_molecules_with_frame_zeros_bonds():
    tr = chem.trajectory(XYZ)
    m = tr.frame(5)
    assert isinstance(m, chem.Molecule) and np.array_equal(m.bonds, tr.bonds)
    assert np.allclose(m.coords, tr.raw[5])
    assert np.allclose(tr.at(tr.u(5)).coords, tr.raw[5])


def test_interpolation_passes_through_every_frame_and_stays_smooth():
    for interp in ("cubic", "linear"):
        tr = chem.trajectory(XYZ, interp=interp)
        for i in range(len(tr)):
            assert np.allclose(tr.positions(tr.u(i)), tr.frames[i])
        assert np.allclose(tr.positions(-1), tr.frames[0]) and np.allclose(tr.positions(2), tr.frames[-1])
    tr = chem.trajectory(XYZ, align=True)
    us = np.linspace(0, 1, 401)
    P = np.array([tr.positions(u) for u in us])
    step = np.linalg.norm(np.diff(P, axis=0), axis=2).max(1)
    assert step.max() < 3 * np.median(step) + 1e-9, "no jumps between samples"
    cc = np.linalg.norm(P[:, 0] - P[:, 1], axis=1)
    assert np.ptp(cc) < 0.02, "the C–C bond keeps its length in between"
    # in between frames 2 and 3 the methyl group has turned part way
    d2, d3 = _dihedral(tr.frames[2], 2, 0, 1, 5), _dihedral(tr.frames[3], 2, 0, 1, 5)
    dm = _dihedral(tr.positions((tr.u(2) + tr.u(3)) / 2), 2, 0, 1, 5)
    assert min(d2, d3) < dm < max(d2, d3)


def test_align_removes_the_tumbling_and_matches_kabsch():
    raw = chem.trajectory(XYZ)
    tr = chem.trajectory(XYZ, align=True)
    assert np.allclose(tr.frames[0], raw.frames[0])
    heavy = [0, 1]
    for f in range(len(tr)):
        R, t = _kabsch(raw.frames[f], raw.frames[0])  # every atom
        assert np.allclose(chem.trajectory(XYZ, align="all").frames[f], raw.frames[f] @ R.T + t, atol=1e-9)
        assert np.allclose(tr.frames[f][heavy], raw.frames[0][heavy], atol=1e-3), "the C–C axis stays put"
        D = lambda X: np.linalg.norm(X[:, None] - X[None], axis=2)  # noqa: E731
        assert np.allclose(D(tr.frames[f]), D(raw.frames[f])), "rigid: the shape of every frame is kept"
    with pytest.raises(ValueError):
        chem.trajectory(XYZ, align="mass")
    with pytest.raises(ValueError):
        chem.trajectory(XYZ, align=[0, 1])


def test_align_on_chosen_atoms_holds_them_still():
    raw = chem.trajectory(XYZ)
    held = [0, 1, 2, 3, 4]  # one methyl group and the C–C bond: the other methyl turns about the bond
    tr = chem.trajectory(XYZ, align=held)
    for f in range(len(tr)):
        assert np.allclose(tr.frames[f][held], raw.frames[0][held], atol=1e-3)
    d0 = _dihedral(tr.frames[0], 2, 0, 1, 5)
    d8 = _dihedral(tr.frames[8], 2, 0, 1, 5)
    assert abs((d8 - d0) % 360 - 120) < 1e-3, "the far methyl group has turned 120°"


def test_smoothing_keeps_a_steady_motion_and_damps_jitter():
    rng = np.random.default_rng(1)
    t = np.linspace(0, 1, 60)
    base = np.stack([np.stack([t * 4, np.sin(2 * np.pi * t), 0 * t], 1),
                     np.stack([t * 4 + 1.1, np.sin(2 * np.pi * t), 0 * t], 1)], 1)  # (60, 2, 3)
    noisy = base + rng.normal(scale=0.05, size=base.shape)
    tr = chem.trajectory(noisy, elements=["C", "C"], smooth=2.0)
    assert np.abs(tr.frames - base).mean() < 0.5 * np.abs(noisy - base).mean()
    line = chem.trajectory(base[:, :, :] * [1, 0, 0], elements=["C", "C"], smooth=3.0)
    assert np.allclose(line.frames, base * [1, 0, 0], atol=1e-9), "a straight steady motion is unchanged"


def test_loop_runs_the_last_frame_back_into_the_first():
    tr = chem.trajectory(XYZ, align=True, loop=True)
    assert np.allclose(tr.positions(0.0), tr.positions(1.0))
    assert np.allclose(tr.positions(tr.u(8)), tr.frames[8]) and tr.u(8) < 1.0


def test_mismatched_frames_are_refused():
    two = "2\na\nH 0 0 0\nH 0 0 0.74\n2\nb\nH 0 0 0\nO 0 0 0.74\n"
    with pytest.raises(ValueError, match="other atoms"):
        chem.trajectory(two)
    with pytest.raises(ValueError):
        chem.trajectory(np.zeros((3, 4, 3)), elements=["C"] * 3)


def test_playing_draws_a_fixed_framing_and_ends_on_the_last_frame():
    from splinx import draw as sx
    tr = chem.trajectory(XYZ, align=True).place(10, 10, 240, camera=sx.Camera(-60, 20))
    boxes = []
    for u in (0.0, 0.5, 1.0):
        d = capture(lambda: tr.draw(u))
        assert d.items
        boxes.append(np.vstack([it.points() for it in d.items]))
    for B in boxes:
        assert B[:, 0].min() >= 10 - 1e-6 and B[:, 0].max() <= 250 + 1e-6
    assert tr.ease == "linear" and tr.label == "Trajectory"
    taken, gone, added = tr.bind([])
    assert not taken and len(added) == 1 and added[0].obj is tr.last
    sx.play(tr, duration=2)  # it is an animation of the sequence
    turning = chem.trajectory(XYZ).place(0, 0, 200, camera=lambda u: sx.Camera(-60 + 90 * u, 20))
    assert capture(lambda: turning.draw(0.3)).items


def test_in_a_world_it_plays_with_time_and_stays_centred():
    tr = chem.trajectory(XYZ, align=True)
    w = chem.World()
    it = w.add(tr, at=(5, 0, 0), period=4.0, phase=1.0, detail="full")
    assert isinstance(it, chem.world.TrajectoryItem)
    w.time(0.0)
    assert it.u == 0.0 and np.allclose(it.coords, tr.frames[0])
    w.time(3.0)
    assert it.u == pytest.approx(0.5) and np.allclose(it.coords, tr.positions(0.5))
    w.time(5.5)
    assert it.u == pytest.approx(0.125)
    assert np.allclose(it.center(), np.asarray(tr.center) + [5, 0, 0]), "the framing centre stays put"
    b = w.add_trajectory(tr, period=2.0, bounce=True, repeat=2)
    w.time(1.5)
    assert b.u == pytest.approx(0.75)
    w.time(3.0)
    assert b.u == pytest.approx(0.5)
    w.time(9.0)
    assert b.u == 0.0, "after its repeats, back at the start (bounced)"
    eye = chem.Eye((5, 0, 0), -60, 20, 30, None)
    assert capture(lambda: w.draw(0, 0, 300, 200, eye, t=2.0)).items
    manual = chem.World().add(tr)
    manual.show(0.3)
    assert np.allclose(manual.coords, tr.positions(0.3))

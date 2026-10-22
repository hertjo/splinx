"""Folding extras: marks in a World (lines, dashes, dots depth-sorted with cartoons), backbone hydrogen bonds made per
frame and drawn as dashes that snap in."""
import os

import numpy as np
import pytest

from splinx import chem
from splinx.anim.morphs import capture
from splinx.chem import foldview as V
from splinx.chem import marks as M

DATA = os.path.join(os.path.dirname(__file__), "data")


@pytest.fixture(scope="module")
def run(tmp_path_factory):
    os.environ["SPLINX_CHEM_CACHE"] = str(tmp_path_factory.mktemp("fold-cache"))
    try:
        return chem.fold(os.path.join(DATA, "1l2y.pdb.gz"), frames=80, steps=40000, replicas=6, seed=3)
    finally:
        del os.environ["SPLINX_CHEM_CACHE"]


def _subs(d, fill):
    return sum(len(x.subs) for x in d.items if (x.look.get("fill") or "").upper() == fill)


# ---------------------------------------------------------------- marks
def test_marks_lines_dashes_and_dots():
    w = chem.World(fog=(1e6, 2e6))
    m = w.add_marks()
    eye = chem.Eye((0, 0, 0), -90, 0, 20.0)
    m.lines([[-5, 0, 0]], [[5, 0, 0]], "#C9C6FF", width=0.2, dash=(0.5, 0.5))
    d = capture(lambda: w.draw(0, 0, 400, 400, eye))
    assert _subs(d, "#C9C6FF") == 10  # 10 Å: ten dashes of 0.5 Å with nine gaps, stretched to fit
    m.clear()
    m.lines([[-5, 0, 0]], [[5, 0, 0]], "#C9C6FF", width=0.2, split=3.0)
    d = capture(lambda: w.draw(0, 0, 400, 400, eye))
    assert _subs(d, "#C9C6FF") == 4 and len(d.items) == 1  # pieces for the depth order, one shape
    m.clear()
    m.dots([[0, 0, 0], [3, 0, 0]], radius=0.5, color="#1EAAF3", halo=[0.0, 1.0])
    d = capture(lambda: w.draw(0, 0, 400, 400, eye))
    ops = sorted(float(x.look.get("opacity", 100)) for x in d.items)
    assert _subs(d, "#1EAAF3") == 4 and len(ops) == 3  # two cores in one shape, the halo's two discs
    m.opacity = 0.0
    assert capture(lambda: w.draw(0, 0, 400, 400, eye)).items == []


def test_marks_sort_with_the_cartoon(run):
    w = chem.World(fog=(1e6, 2e6))
    it = w.add(run)
    it.show(1.0)
    m = w.add_marks(follow=it)
    c = run.native.mean(0)
    eye = chem.Eye(tuple(c), -90, 0, 12.0)
    R, U, D = eye.axes
    m.lines([c - 3 * R + 15 * D], [c + 3 * R + 15 * D], "#123456", width=0.3)  # in front of everything
    m.lines([c - 3 * R - 15 * D], [c + 3 * R - 15 * D], "#654321", width=0.3)  # behind everything
    d = capture(lambda: w.draw(0, 0, 400, 400, eye))
    fills = [(x.look.get("fill") or "").upper() for x in d.items]
    assert fills.index("#654321") == 0 and fills.index("#123456") == len(fills) - 1 and len(fills) > 5
    it.opacity = 0.0  # marks fade with what they follow
    m.lines([c], [c + R], "#C9C6FF")
    assert m.pieces(w, eye._projector(0, 0, 400, 400), eye, (0, 0, 400, 400)) == []


# ---------------------------------------------------------------- hydrogen bonds
def test_native_hbonds_from_the_atoms(run):
    hb = run.hbonds()
    assert hb is run.hbonds() and len(hb) >= 4
    i, j = hb.pairs.T
    assert (j - i >= 3).all() and hb.formed.shape == (len(run), len(hb))
    h = hb.kind == "H"
    assert h.sum() >= 3 and set(np.unique(j[h] - i[h])) <= {3, 4, 5}
    assert np.allclose(hb.d0, np.linalg.norm(run.native[i] - run.native[j], axis=1))
    # the coil has made few of them, the folded chain most; helix bonds only where the chain is helical
    assert hb.formed[0].mean() < 0.5 and hb.formed[-10:].mean() > 0.7
    hs = run.ss[:, i[h]] == "H"
    assert not (hb.formed[:, h] & ~hs).all(0).any()
    # held for three frames before it counts: no single-frame flicker
    on = hb.formed.astype(int)
    starts, ends = np.flatnonzero(np.diff(on[:, 0]) == 1), np.flatnonzero(np.diff(on[:, 0]) == -1)
    assert len(starts) <= len(run) // 3 and len(ends) <= len(run) // 3


def test_hbond_dashes_snap_in(run):
    w = chem.World(fog=(1e6, 2e6))
    it = w.add(run, hbonds=dict(color="#C9C6FF", flash_color="#ECE9FF"))
    hb = it.hbonds
    assert isinstance(hb, V.HBondMarks) and hb.marks in w.marks and chem.World().add(run).hbonds is None
    eye = chem.Eye(tuple(run.native.mean(0)), -60, 20, 14.0)
    assert np.allclose(hb.strength[0], 0, atol=0.3) and (hb.strength >= 0).all() and (hb.strength <= 1).all()
    assert np.abs(np.diff(hb.strength, axis=0)).max() < 0.5  # fades in, no pop
    # the flash: a pulse right after a bond is made, gone a while later
    on = hb.bonds.formed
    k, b = np.argwhere(on[1:] & ~on[:-1])[0]
    assert hb.flash[k + 1, b] > 0.8 and hb.flash[min(k + 40, len(run) - 1), b] < 0.1 + hb.flash[-1, b]
    it.show(0.0)
    d0 = capture(lambda: w.draw(0, 0, 400, 400, eye))
    it.show(1.0)
    d1 = capture(lambda: w.draw(0, 0, 400, 400, eye))
    dashes = lambda d: sum(len(x.subs) for x in d.items if (x.look.get("fill") or "").upper() in  # noqa: E731
                           ("#C9C6FF", "#ECE9FF") or (x.look.get("fill") or "").startswith("#D"))
    assert dashes(d1) > dashes(d0) and dashes(d1) >= 2 * len(hb.bonds)
    hb.opacity = 0.0
    d2 = capture(lambda: w.draw(0, 0, 400, 400, eye))
    assert len(d2.items) < len(d1.items)


def test_merge_runs_joins_neighbouring_marks():
    box = (0, 0, 1, 1)
    a = (1.0, 5, {"shapes": [(["M0,0Z"], "#C9C6FF", 0.5, box)], "box": box})
    b = (2.0, 5, {"shapes": [(["M1,1Z"], "#C9C6FF", 0.5, box)], "box": box})
    c = (3.0, 0, (0, 0, 1, None, 1))
    out = M.merge_runs([a, b, c, a])
    assert len(out) == 3 and out[0][2]["shapes"][0][0] == ["M0,0Z", "M1,1Z"] and out[1] is c


# ---------------------------------------------------------------- hydrophobic collapse
def test_hydropathy_colours():
    p = chem.protein(os.path.join(DATA, "1pga.cif.gz"))
    h = p.hydropathy()
    assert h.shape == (len(p),) and h[p.res_name == "ILE"].min() == 4.5 and h[p.res_name == "LYS"].max() == -3.9
    c = chem.cartoon_colors(p, "hydropathy")
    sky, violet = chem.render._rgb(["#1EAAF3", "#6B67EE"])
    assert np.allclose(c[p.res_name == "ILE"], violet, atol=1) and np.allclose(c[p.res_name == "LYS"], sky, atol=1)
    mid = chem.hydropathy_colors([0.0])[0]
    assert not np.allclose(mid, sky, atol=5) and not np.allclose(mid, violet, atol=5)


def test_burial_and_glow(run):
    b = run.burial()
    assert b.shape == run.ca.shape[:2] and b is run.burial()
    assert b[-5:].mean() > b[:5].mean() + 1  # the chain collapses: more neighbours
    w = chem.World(fog=(1e6, 2e6))
    it = w.add(run, color="hydropathy", glow=True)
    gl = it.glow
    assert isinstance(gl, V.BurialGlow) and gl.marks in w.marks
    assert (gl.weight[gl.item.chain.hydropathy() < 0.5] == 0).all() and gl.weight.max() > 0.5
    assert 0 <= gl.buried.min() and gl.buried.max() <= 1 and gl.buried[-5:].mean() > gl.buried[:5].mean()
    eye = chem.Eye(tuple(run.native.mean(0)), -60, 20, 14.0)
    it.show(0.0)
    g0 = gl.now().sum()
    d0 = capture(lambda: w.draw(0, 0, 400, 400, eye))
    it.show(1.0)
    assert gl.now().sum() > g0
    d1 = capture(lambda: w.draw(0, 0, 400, 400, eye))
    assert _subs(d1, "#C9C6FF") > _subs(d0, "#C9C6FF")


def test_water_is_pushed_out_of_the_core(run):
    w = chem.World(fog=(1e6, 2e6))
    it = w.add(run, water=dict(n=120, bins=4))
    wc = it.water
    assert isinstance(wc, V.WaterCloud) and wc.points.shape == (len(run), 120, 3)
    X = it.frames - it.frames.mean(1, keepdims=True)
    near = lambda k: (np.linalg.norm(wc.points[k][:, None] - X[k][None], axis=2).min(1) < 3.0).mean()  # noqa
    assert near(-1) < 0.05  # dry where the chain is
    assert (np.linalg.norm(wc.points, axis=2) <= wc.radius_ball + 1e-6).all()
    assert np.abs(np.diff(wc.points, axis=0)).max() < 2.0  # smooth: no jumps
    eye = chem.Eye(tuple(run.native.mean(0)), -60, 20, 10.0)
    it.show(0.5)
    d = capture(lambda: w.draw(0, 0, 400, 400, eye))
    dots = [x for x in d.items if (x.look.get("fill") or "").upper().startswith("#1E")]
    assert sum(len(x.subs) for x in dots) >= 60 and len(dots) <= 4 * 8  # few shapes: slabs of depth


# ---------------------------------------------------------------- contacts in 3D, linked with the map
def test_contacts_held_and_flash(run):
    h = run.contacts_held()
    assert h.shape == run.formed.shape and h is run.contacts_held()
    onsets = lambda a: int((a[1:] & ~a[:-1]).sum())  # noqa: E731
    assert onsets(h) < onsets(run.formed) or onsets(run.formed) == 0  # the flicker gone
    fl = run.contact_flash(8.0)
    k, c = np.argwhere(h[1:] & ~h[:-1])[0]
    assert fl[k + 1, c] > 0.8 and 0 <= fl.min() and fl.max() <= 1


def test_contact_lines_and_map_flash_together(run):
    w = chem.World(fog=(1e6, 2e6))
    it = w.add(run, contacts=dict(color="#1EAAF3", flash_color="#ECE9FF"))
    cl = it.contacts
    assert isinstance(cl, V.ContactLines) and cl.marks in w.marks and chem.World().add(run).contacts is None
    assert cl.flash is run.contact_flash(8.0)  # one pulse for the lines and the map
    h = run.contacts_held()
    k, c = np.argwhere(h[1:] & ~h[:-1])[0]
    it.show((k + 1) / (len(run) - 1))
    s, fl = cl.now()
    assert fl[c] > 0.8
    eye = chem.Eye(tuple(run.native.mean(0)), -60, 20, 14.0)
    d = capture(lambda: w.draw(0, 0, 400, 400, eye))
    assert len(d.items) > 0
    m0 = capture(lambda: chem.contact_map(run, 0, 0, 120, k + 1))
    m1 = capture(lambda: chem.contact_map(run, 0, 0, 120, k + 1, flash=True))
    assert _subs(m1, "#ECE9FF") >= 1 and _subs(m1, "#ECE9FF") > _subs(m0, "#ECE9FF")
    cl.opacity = 0.0
    assert cl.marks.pieces(w, eye._projector(0, 0, 400, 400), eye, (0, 0, 400, 400)) == []


# ---------------------------------------------------------------- time: transition state, remap, lock-in
def test_transition_and_clock(run):
    ts = chem.fold_transition(run)
    assert 0 <= ts.plateau_start <= ts.start < ts.peak <= ts.end < len(run)
    assert ts.plateau < ts.final and run.q[ts.end:ts.end + 5].mean() > ts.plateau
    clock = chem.FoldClock(run, duration=10.0, start=2.0, fast=8.0, slow=0.25, ramp=4.0)
    assert clock.frame(2.0) == 0 and clock.frame(12.0) == pytest.approx(len(run) - 1)
    assert clock.frame(0.0) == 0 and clock.frame(99.0) == pytest.approx(len(run) - 1)
    t = np.linspace(2, 12, 2001)
    k = np.array([clock.frame(x) for x in t])
    assert (np.diff(k) >= 0).all()
    v = np.diff(k) / np.diff(t)  # frames per second: smooth, no jumps
    assert np.abs(np.diff(v)).max() < 0.02 * v.max()
    assert clock.speed(clock.at(ts.peak)) < 0.5  # slow through the transition
    assert clock.label(clock.at(ts.peak)).endswith("×") and clock.at(ts.end) > clock.at(ts.start)


def test_lockin_glow_and_spans(run):
    w = chem.World(fog=(1e6, 2e6))
    it = w.add(run, lockin=True)
    lk = it.lockin
    assert isinstance(lk, V.LockInGlow) and lk.frame == chem.fold_transition(run).end
    eye = chem.Eye(tuple(run.native.mean(0)), -60, 20, 14.0)
    it.show(0.0)
    capture(lambda: w.draw(0, 0, 400, 400, eye))
    base = it.colors.copy()
    assert it.tint_amount < 0.01
    it.show(lk.frame / (len(run) - 1))
    d = capture(lambda: w.draw(0, 0, 400, 400, eye))
    assert it.tint_amount > 0.3 and (it.colors >= it._base_colors - 1e-9).all()  # brightened towards ink
    assert _subs(d, "#C9C6FF") >= len(run.native)  # a halo over every Cα
    assert base.shape == it.colors.shape
    ts = chem.fold_transition(run)
    d0 = capture(lambda: chem.fold_series(run, "q", 0, 0, 200, 60, 10))
    d1 = capture(lambda: chem.fold_series(run, "q", 0, 0, 200, 60, 10, spans=[(ts.start, ts.end, "TS", ts.peak)]))
    assert len(d1.items) >= len(d0.items) + 3


# ---------------------------------------------------------------- the energy surface
def test_fold_funnel(run):
    fun = chem.FoldFunnel(run, grid=16)
    assert fun.E.shape == fun.Q.shape == fun.support.shape == (16, 16)
    assert 0 <= fun.support.min() and fun.support.max() <= 1
    assert fun.path.shape == (len(run), 3) and np.isfinite(fun.E).all()
    # sampled cells carry the run's energies: the folded corner lower than the coil's
    assert fun.energy_at(0.95, 1.0)[0] < fun.energy_at(0.1, fun.rmsd_max * 0.8)[0]
    assert np.allclose(fun.energy_at(fun.Q[3, 5], fun.R[3, 5]), fun.E[3, 5])
    assert fun.elim[0] <= fun.E.min() + 1e-9 and fun.elim[1] >= fun.E.max() - 1e-9
    assert np.allclose(fun.at(4.0), fun.path[4])
    from splinx.anim.morphs import capture as cap
    from splinx.chem import world as Wm
    shapes = []
    orig = Wm._path
    Wm._path = lambda parts, fill, op, box: shapes.append(len(parts)) or orig(parts, fill, op, box)
    try:
        d = cap(lambda: fun.draw(0, 0, 400, 400, len(run) / 2, az=-70, el=30, style="cells"))
    finally:
        Wm._path = orig
    assert sum(shapes) == 15 * 15 and len(shapes) < 15 * 15 // 2  # every cell, grouped into few shapes
    fills = {(x.look.get("fill") or "").upper() for x in d.items}
    assert "#ECE9FF" in fills  # the ball
    assert not fills & {"#E8862A", "#FFA500", "#FF0000"}


def test_fold_funnel_smooth(run):
    """The default look: iso-energy bands cut exactly along the contours of the fine grid's triangles, covering
    the plane once, grouped into few shapes, their outlines kept while the camera stays."""
    fun = chem.FoldFunnel(run, grid=16)
    B = fun._bands(fine=24, bands=12, every=3)
    V, n, st = B["V"], B["n"], B["start"]

    def area(P):
        x, y = P[:, 0], P[:, 1]
        return 0.5 * abs(np.dot(x, np.roll(y, -1)) - np.dot(y, np.roll(x, -1)))

    total = sum(area(V[a:a + k]) for a, k in zip(st.tolist(), n.tolist()))
    assert np.isclose(total, 1.0 * fun.rmsd_max, rtol=1e-6)  # the whole plane, no gaps, no overlaps (trim 0)
    lev = B["levels"]
    for a, k, b in zip(st.tolist(), n.tolist(), B["band"].tolist()):  # every piece inside its band
        assert lev[b] - 1e-9 <= V[a:a + k, 2].min() and V[a:a + k, 2].max() <= lev[b + 1] + 1e-9
    assert len(B["seg"]) > 10 and set(B["ring"].tolist()) <= set(range(5))
    from splinx.anim.morphs import capture as cap
    d = cap(lambda: fun.draw(0, 0, 400, 400, 3, az=-70, el=30))
    view = fun._bands_cache["view"]
    d2 = cap(lambda: fun.draw(0, 0, 400, 400, 5, az=-70, el=30))
    assert fun._bands_cache["view"] is view  # a still camera: the outlines kept
    fills = {(x.look.get("fill") or "").upper() for x in d.items}
    assert len(fills) < 80 and "#ECE9FF" in fills and len(d2.items) > 0
    cap(lambda: fun.draw(0, 0, 400, 400, 5, az=-60, el=30))
    assert fun._bands_cache["view"] is not view
    with pytest.raises(ValueError, match="style"):
        cap(lambda: fun.draw(0, 0, 400, 400, 5, style="pixels"))
    clipped = chem.FoldFunnel(run, grid=16, zlim=(-1e9, float(np.median(run.energy))))
    assert clipped.E.max() <= float(np.median(run.energy)) + 1e-9


# ---------------------------------------------------------------- the folding nucleus
def test_settled_and_nucleus(run):
    s = run.settled()
    assert s.shape == (len(run.native),) and s is run.settled() and (s >= 0).all() and (s < len(run)).all()
    assert s.min() < len(run) - 1  # something settled before the end
    cols = chem.nucleus_colors(run)
    lo, hi = V.nucleus_range(run)
    first, last = np.argmin(s), np.argmax(np.minimum(s, hi))
    sky, deep = chem.render._rgb([V.NUCLEUS[0], V.NUCLEUS[-1]])
    assert np.allclose(cols[first], sky, atol=2) and np.allclose(cols[last], deep, atol=2)
    r0, r1 = chem.nucleus_reveal(run, 0.0), chem.nucleus_reveal(run, 1.0)
    assert r0.max() < 0.01 and r1.min() > 0.99
    mid = chem.nucleus_reveal(run, 0.5)
    assert mid[first] >= mid[last]  # in the order they settled
    w = chem.World(fog=(1e6, 2e6))
    it = w.add(run)
    it.show(1.0)
    eye = chem.Eye(tuple(run.native.mean(0)), -60, 20, 14.0)
    it.overlay = (cols, np.ones(len(cols)))
    capture(lambda: w.draw(0, 0, 400, 400, eye))
    assert np.allclose(it.colors, cols)
    it.overlay = None
    capture(lambda: w.draw(0, 0, 400, 400, eye))
    assert np.allclose(it.colors, it._base_colors)
    d = capture(lambda: chem.nucleus_strip(run, 0, 40, 200, reveal=mid))
    assert len(d.items) >= 5

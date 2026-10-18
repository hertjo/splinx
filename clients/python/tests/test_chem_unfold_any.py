"""splinx.chem: one placed 2D drawing (Drawing2D) for every textbook-style path, and the unfolding into 3D starting
from exactly the drawing on screen (Unfold.from_drawing, rxn.unfold, a textbook reaction's unfold)."""
import os
import shutil
import tempfile

import numpy as np
import pytest

from splinx import chem
from splinx import draw as sx
from splinx.anim.morphs import capture
from splinx.anim.timeline import Sequence


def _same(d1, d2):
    assert len(d1.items) == len(d2.items)
    for a, b in zip(d1.items, d2.items):
        assert a.look.get("fill") == b.look.get("fill") and a.look.get("stroke") == b.look.get("stroke")
        assert a.look.get("opacity") == b.look.get("opacity")
        assert np.allclose(a.points(), b.points(), atol=1e-6)


def _at_v0_on_the_drawing(U, part=0):
    """The atoms at v = 0 projected by the unfolding's own camera: exactly where the drawing has them."""
    p = U.parts[part]
    S, k = p.scene(U.camera(0.0))
    P, _ = p.state(0.0, k)
    x, y, _ = S.proj(P[:, 0], P[:, 1], P[:, 2])
    shown = p.d.shown
    assert np.allclose(np.c_[x, y][shown], p.d.positions[shown], atol=1e-6)
    assert k == pytest.approx(p.k0, rel=1e-9), "the drawing's own scale"


def _rigid_unmirrored(mol, turned):
    D0 = np.linalg.norm(mol.coords[:, None] - mol.coords[None], axis=-1)
    D1 = np.linalg.norm(turned[:, None] - turned[None], axis=-1)
    assert np.allclose(D0, D1, atol=1e-6), "rigid"
    if len(mol) >= 4:
        idx = next(q for q in __import__("itertools").combinations(range(len(mol)), 4)
                   if abs(np.linalg.det(mol.coords[list(q[1:])] - mol.coords[q[0]])) > 0.05)
        v = lambda P: np.linalg.det(P[list(idx[1:])] - P[idx[0]])  # noqa: E731
        assert np.sign(v(mol.coords)) == np.sign(v(turned)), "turned, never mirrored"


def test_skeletal_drawing_unfolds_from_exactly_itself():
    c = chem.example("caffeine")
    d = chem.drawing(c, 10, 10, 220, lone_pairs=True)
    assert isinstance(d, chem.Drawing2D) and d.bond > 0 and d.letters.sum() == 6
    U = d.unfold()
    _same(capture(lambda: U.frame(0)), capture(d))
    _same(capture(U.flat), capture(d))
    _at_v0_on_the_drawing(U)
    _rigid_unmirrored(c, U.molecule.coords)
    # chem.draw's skeletal picture (its own crossings and depth cues) unfolds from exactly itself too
    out = {}
    pic = capture(lambda: out.setdefault("S", chem.draw(c, 5, 5, 200, style="skeletal")))
    V = out["S"].unfold()
    _same(capture(lambda: V.frame(0)), pic)
    assert chem.Unfold.from_drawing(out["S"]).extent == V.extent


def test_reaction_product_with_written_hydrogens_charges_and_lone_pairs():
    ab = chem.textbook("acid-base").place(20, 60, 560)
    rxn = ab.reaction
    water, acetate = rxn.product(1).drawing(), rxn.product(0).drawing()
    assert water is rxn.product(1).drawing(), "one drawing per placed molecule"
    hs = water.molecule.select("H")
    assert water.letters[hs].all() and len(water.lone_pairs[0]) == 2, "H₂O with its H written out and two pairs"
    assert acetate.charges.tolist().count(-1) == 1 and len(acetate.lone_pairs[0]) == 3
    for d in (water, acetate):
        U = chem.Unfold.from_drawing(d)
        _same(capture(lambda: U.frame(0)), capture(d))
        _at_v0_on_the_drawing(U)
        _rigid_unmirrored(d.molecule, U.molecule.coords)
    # written-out hydrogens end as H atoms at their 3D places; charges stay as badges
    U = rxn.product(1).unfold()
    P1, r1 = U.state(1)
    assert np.allclose(P1, U.molecule.coords) and (r1[hs] > 0).all()
    steps = np.array([U.state(v)[0] for v in np.linspace(0, 1, 91)])
    assert np.abs(np.diff(steps, axis=0)).max() < 0.1, "no jumps at 30 fps over 3 s"
    A = rxn.product(0).unfold()
    end = capture(lambda: A.frame(1))
    faded = capture(lambda: rxn.product(0).unfold(charges="fade").frame(1))
    assert len(faded.items) == len(end.items) - 1, "the charge stays, a small sign by its atom"


def test_single_ion_stays_one_ball():
    sn2 = chem.textbook("sn2").place(20, 60, 560)
    br = sn2.reaction.product(1).drawing()
    assert len(br.molecule) == 1 and br.charges.tolist() == [-1]
    U = br.unfold()
    _same(capture(lambda: U.frame(0)), capture(br))
    P1, r1 = U.state(1)
    assert np.allclose(P1[0], U.state(0)[0][0]) and r1[0] > 0, "in place, growing into a ball"
    for v in np.linspace(0, 1, 11):
        assert capture(lambda: U.frame(v)).items


def test_sn2_final_state_unfolds_without_a_jump():
    sn2 = chem.textbook("sn2").place(20, 40, 560)
    end = capture(lambda: sn2.animate().frame(1))
    for which in ("products", "all", "reactants"):
        U = sn2.unfold(which)
        _same(capture(lambda: U.frame(0)), end)
    U = sn2.unfold()
    assert len(U.parts) == 2 and all(p.d.owner[1] == "products" for p in U.parts)
    # in a timeline: the textbook play's last picture is the unfold's first
    q = sx.sequence(reset=True)
    sn2.play(react=3.0)
    t0 = q.duration
    sx.play(U, duration=3)
    q.size = (600, 300)
    _same(capture(lambda: q.at(t0 - 1 / 30)), capture(lambda: q.at(t0)))
    _same(capture(lambda: q.at(t0)), end)
    if os.environ.get("SPLINX_CLI") or shutil.which("splinx-cli"):
        a, b = _pixels(q, [t0 - 1 / 30, t0 + 1 / 30])
        assert np.abs(a - b).mean() < 0.1, "frame diff across the cut below a tiny threshold"
    kept = capture(lambda: sn2.unfold(keep_scheme=True).frame(1))
    gone = capture(lambda: sn2.unfold().frame(1))
    assert len(kept.items) > len(gone.items), "keep_scheme: the arrow, its conditions and the reactants stay"


def _pixels(q, times):
    from PIL import Image
    from splinx.anim.export import Anim
    n = len(times)
    A = Anim("cut", 600, 300, scene=lambda t: q.at(times[int(round(t * (n - 1)))]), duration=n, fps=1, loop=False)
    with tempfile.TemporaryDirectory() as tmp:
        A._render(n, 1.0, tmp, 1)
        return [np.asarray(Image.open(os.path.join(tmp, f"f-{k:05d}.png")).convert("RGBA"), float)
                for k in range(1, n + 1)]


def test_unfolding_a_product_on_screen_keeps_the_rest_of_the_scheme():
    rxn = chem.reaction("hydroxide + bromomethane -> methanol + bromide", above="H₂O").place(5, 5, 500,
                                                                                           lone_pairs=True)
    U = rxn.product(0).unfold()
    q = Sequence().add(rxn.after).play(U, duration=2)
    q.size = (500, 150)
    _same(capture(lambda: q.at(0.0)), capture(rxn.after))
    mid = capture(lambda: q.at(1.0))
    alone = rxn.product(0).unfold()
    assert len(mid.items) > len(capture(lambda: alone.frame(0.5)).items), "the rest of the scheme still drawn"
    after = capture(lambda: q.at(2.0))
    assert after.items
    # rxn.result (after animate(keep=False)) on screen: the unfold starts from it, not the whole scheme
    V = rxn.unfold()
    q = Sequence().add(rxn.result).play(V, duration=2)
    q.size = (500, 150)
    _same(capture(lambda: q.at(0.0)), capture(rxn.result))


def test_reverse_and_orbit():
    sn2 = chem.textbook("sn2").place(20, 40, 560)
    U = sn2.unfold()
    R = sn2.unfold(reverse=True)
    _same(capture(lambda: R.draw(1)), capture(lambda: U.frame(0)))
    _same(capture(lambda: R.draw(0)), capture(lambda: U.frame(1)))
    q = Sequence().add(sn2.after).play(U, duration=2).play(U.orbit(turns=0.5), duration=2)
    q.size = (600, 300)
    _same(capture(lambda: q.at(2.0)), capture(lambda: U.figure(U.cam_end)))
    assert capture(lambda: q.at(3.0)).items


def test_classic_unfold_unchanged():
    c = chem.example("caffeine")
    U = chem.Unfold(c, 5, 5, 200)
    assert not isinstance(U, chem.unfold.DrawnUnfold)
    kw = dict(extent=U.extent, center=U.center)
    _same(capture(lambda: U.frame(0)), capture(lambda: chem.draw(U.molecule, 5, 5, 200, style="skeletal", **kw)))
    a = chem.align2d(c)
    assert np.allclose(U.molecule.coords, a.coords) and np.allclose(U.molecule.coords2d, a.coords2d)

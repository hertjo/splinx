"""splinx.chem.World: molecules in one space seen through an eye (orthographic or perspective), level of detail, fog,
backdrops, eye paths, and continuing exactly the last picture of an unfolding."""
import numpy as np
import pytest

from splinx import chem
from splinx.anim.morphs import capture


def _key(it):
    return (str(it.look.get("fill")), str(it.look.get("opacity")), tuple(np.round(it.points(), 4).ravel()[:6]))


def test_from_unfold_draws_exactly_the_unfoldings_last_picture():
    mech = chem.textbook("diels-alder").place(30, 40, 540, ink="#ECE9FF")
    U = mech.unfold(which="all", size=150)
    world, eye = chem.World.from_unfold(U, 600, 300)
    assert len(world.items) == len(U.parts) == 3 and eye.distance is None
    a = capture(lambda: U.figure())
    b = capture(lambda: world.draw(0, 0, 600, 300, eye))
    assert len(a.items) == len(b.items)
    for p, q in zip(sorted(a.items, key=_key), sorted(b.items, key=_key)):
        assert p.look.get("fill") == q.look.get("fill")
        assert np.allclose(p.points(), q.points(), atol=1e-6)


def test_perspective_far_is_smaller_and_behind_the_eye_is_culled():
    m = chem.example("benzene")
    w = chem.World(fog=(1e6, 2e6))
    near = w.add(m, at=(-3, 0, 0))
    far = w.add(m, at=(3, 25, 0))
    eye = chem.Eye((0, 0, 0), -90, 0, 20, 30)  # looking along +y from y = -30
    proj = w._projector(0, 0, 400, 300, eye)
    rn = np.ptp(proj(near.positions())[0])
    rf = np.ptp(proj(far.positions())[0])
    assert rf < 0.7 * rn, "further away, smaller"
    ortho = w._projector(0, 0, 400, 300, chem.Eye((0, 0, 0), -90, 0, 20, None))
    assert np.ptp(ortho(near.positions())[0]) == pytest.approx(np.ptp(ortho(far.positions())[0]), rel=1e-6)
    behind = chem.World()
    behind.add(m, at=(0, -60, 0))
    assert not capture(lambda: behind.draw(0, 0, 400, 300, eye)).items, "behind the eye: nothing drawn"


def test_small_molecules_take_fewer_shapes_and_opacity_zero_draws_nothing():
    m = chem.example("caffeine")
    w = chem.World()
    it = w.add(m)
    big = capture(lambda: w.draw(0, 0, 400, 300, chem.Eye(scale=40)))
    small = capture(lambda: w.draw(0, 0, 400, 300, chem.Eye(scale=4)))
    assert len(small.items) < len(big.items) / 5, "far away: a few compound shapes"
    it.detail = "full"
    assert len(capture(lambda: w.draw(0, 0, 400, 300, chem.Eye(scale=4))).items) > len(small.items)
    it.opacity = 0.0
    assert not capture(lambda: w.draw(0, 0, 400, 300, chem.Eye(scale=40))).items


def test_fog_fades_towards_the_background():
    m = chem.example("water")
    w = chem.World(background="#08072A", fog=(5, 20), haze=1.0)
    w.add(m, at=(0, 100, 0), detail="full")
    eye = chem.Eye((0, 0, 0), -90, 0, 20, None)
    fills = {it.look.get("fill") for it in capture(lambda: w.draw(0, 0, 200, 200, eye)).items}
    assert fills == {"#08072A"}, "beyond the fog's end: the background's colour"


def test_backdrops_and_their_opacity():
    w = chem.World()
    s = w.stars(200, radius=50, seed=3)
    f = w.floor(z=-5, extent=30, step=5)
    eye = chem.Eye((0, 0, 0), -90, 25, 6, 80)
    assert capture(lambda: w.draw(0, 0, 400, 300, eye)).items
    s.opacity = f.opacity = 0.0
    assert not capture(lambda: w.draw(0, 0, 400, 300, eye)).items


def test_eye_path_and_turn():
    e0 = chem.Eye((0, 0, 0), -90, 30, 20, None)
    e1 = chem.Eye((10, 0, 0), 0, 10, 5, 40)
    assert chem.eye_path([(0, e0), (1, e1)], 0.0) == e0
    end = chem.eye_path([(0, e0), (1, e1)], 1.0)
    assert end.distance == pytest.approx(40) and end.scale == pytest.approx(5)
    mid = chem.eye_path([(0, e0), (1, e1)], 0.5)
    assert mid.distance == pytest.approx(80), "the perspective blends through 1 / distance"
    assert mid.scale == pytest.approx(10), "the scale geometrically"
    R = chem.turn((1, 2, 3), 70)
    assert np.allclose(R @ R.T, np.eye(3)) and np.linalg.det(R) == pytest.approx(1)
    assert np.allclose(chem.turn((0, 0, 1), 90) @ [1, 0, 0], [0, 1, 0])



def test_eye_path_holds_between_equal_keys():
    a = chem.Eye((0, 0, 0), -90, 30, 20, None)
    b = chem.Eye((8, 2, 0), -20, 15, 30, 60)
    keys = [(0, a), (0.3, b), (0.6, b), (1, a)]
    for u in np.linspace(0.3, 0.6, 31):
        assert chem.eye_path(keys, u) == b, "a hold is exactly the key, no drift"
    # one value held while others move: the held value doesn't wander
    c = chem.Eye((8, 2, 0), -20, 15, 50, 60)
    keys = [(0, a), (0.4, b), (1, c)]
    assert all(chem.eye_path(keys, u).az == pytest.approx(-20) for u in np.linspace(0.4, 1, 13))
    # the default still overshoots a turning key a little; monotone never leaves the keys' range
    d = chem.Eye((0, 0, 0), 0, 30, 20, None)
    keys = [(0, a), (0.5, chem.Eye((0, 0, 0), -10, 30, 20, None)), (1, d)]
    az = [chem.eye_path(keys, u, monotone=True).az for u in np.linspace(0, 1, 101)]
    assert min(az) >= -90 - 1e-9 and max(az) <= 0 + 1e-9 and np.all(np.diff(az) >= -1e-9)

# ---------------------------------------------------------------- reactions happening in the world
def _da():
    import os
    d = os.path.join(os.path.dirname(__file__), "data")
    cpd, ma, endo = (chem.read_sdf(os.path.join(d, f)) for f in
                     ("cyclopentadiene.sdf", "maleic-anhydride.sdf", "endo-adduct.sdf"))
    return chem.reaction3d(chem.reaction([cpd, ma], [endo]))


def test_a_reaction_loops_at_its_phase_and_period_and_is_gone_between_cycles():
    r = _da()
    w = chem.World()
    it = w.add_reaction(r, at=[(0, 0, 0), (5, 0, 0)], phase=1.0, period=4.0, every=5.0, repeat=2, fade=0.1)
    eye = chem.Eye(scale=40)
    n = lambda t: len(capture(lambda: w.draw(0, 0, 400, 300, eye, t=t)).items)  # noqa: E731
    assert n(0.5) == 0 and it.cycle == -1, "before its phase: not there"
    assert n(2.0) > 0 and it.cycle == 0 and it.u == pytest.approx(0.25) and it.vis == 1.0
    assert np.allclose(it.positions(), r.positions(0.25) - it.pivot + it.pivot + it.at)
    assert n(5.5) == 0 and it.vis == 0.0, "between cycles: gone"
    assert n(7.0) > 0 and it.cycle == 1 and np.allclose(it.at, (5, 0, 0)), "the next cycle at the next place"
    assert n(20.0) == 0, "after its repeats"
    it.hold = True
    assert n(20.0) > 0 and it.u == 1.0, "hold: the product stays"
    w.time(1.0 + 0.02)
    assert 0 < it.vis < 0.5, "fades in"


def test_a_reaction_draws_its_bonds_forming_and_far_reactions_are_few_shapes():
    r = _da()
    w = chem.World()
    it = w.add_reaction(r, period=10.0, fade=0.01)
    w.time(5.0)                        # u = 0.5: just meeting, no new bond yet
    a0 = {tuple(sorted(p)) for p in zip(it.G.a.tolist(), it.G.b.tolist())}
    w.time(10.0 * (r.meet + r.done) / 2)
    a1 = {tuple(sorted(p)) for p in zip(it.G.a.tolist(), it.G.b.tolist())}
    assert (3, 5) not in a0 and (3, 5) in a1 and (4, 6) in a1
    big = capture(lambda: w.draw(0, 0, 400, 300, chem.Eye(scale=40)))
    small = capture(lambda: w.draw(0, 0, 400, 300, chem.Eye(scale=4)))
    assert len(small.items) < len(big.items) / 5
    w2 = chem.World()
    for k in range(30):
        w2.add_reaction(r, at=(4.0 * k, 60, 0), phase=0.3 * k, spin=((0, 0, 1), 20))
    shapes = len(capture(lambda: w2.draw(0, 0, 960, 540, chem.Eye((60, 60, 0), -90, 30, 3), t=3.0)).items)
    assert shapes < 30 * 12, "a crowd of far reactions stays cheap"


def test_eye_axes_is_a_property_and_project_matches_the_drawing():
    eye = chem.Eye((1.0, 2.0, 3.0), -60, 25, 12.0, distance=40, shift=(5, -3))
    R, U, D = eye.axes
    assert np.allclose(eye.axes(), (R, U, D)), "calling it still works"
    assert np.allclose([R @ U, R @ D, U @ D], 0) and np.allclose(np.cross(R, U), D)
    x, y, d = eye.project((1.0, 2.0, 3.0), 0, 0, 960, 540)
    assert (x, y, d) == pytest.approx((485.0, 267.0, 0.0)), "the target at the panel's centre, moved by shift"
    w = chem.World()
    proj = w._projector(10, 20, 400, 300, eye)
    P = np.random.default_rng(0).normal(size=(5, 3)) * 5
    xs, ys, ds = eye.project(P, 10, 20, 400, 300)
    ax, ay, ww, _, _ = proj(P)
    assert np.allclose(xs, ax) and np.allclose(ys, ay) and np.allclose(ds, -ww)
    behind = eye.project(np.asarray(eye.target) - 10 * D)[2]
    assert behind == pytest.approx(10.0), "depth: Å behind the target's plane"


def test_palette_element_colours_stay_cool_and_apart():
    import colorsys
    from splinx.chem.render import _colors, _rgb
    for el, col in chem.PALETTE_ELEMENTS.items():
        r, g, b = (int(col[i:i + 2], 16) / 255 for i in (1, 3, 5))
        h, s, v = colorsys.rgb_to_hsv(r, g, b)
        assert s < 0.12 or 0.5 <= h <= 0.84, f"{el} {col}: no orange, red, yellow or green"
    main = _rgb([chem.PALETTE_ELEMENTS[e] for e in "CHNOSP"])
    gaps = np.linalg.norm(main[:, None] - main[None], axis=2)[np.triu_indices(6, 1)]
    assert gaps.min() > 30, "carbon, hydrogen, nitrogen, oxygen, sulfur and phosphorus apart"
    m = chem.molecule("caffeine")
    assert np.allclose(_colors(m, "palette"), _rgb([chem.PALETTE_ELEMENTS[e] for e in m.elements]))
    assert np.allclose(_colors(m, {"*": "#9C9AE8"}), _rgb(["#9C9AE8"] * len(m))), "'*': every other element"
    w = chem.World()
    it = w.add(m, color="palette")
    assert np.allclose(it.G.base, _colors(m, "palette"))
    assert not np.allclose(w.add(m).G.base, it.G.base), "the default stays the element colours"


def test_protein_ligands_and_side_chains_in_the_palette():
    import os
    from splinx.chem.render import _rgb
    p = chem.protein(os.path.join(os.path.dirname(__file__), "data", "1hsg.cif.gz"))
    w = chem.World()
    it = w.add(p, sticks=p.pocket(), atom_color="palette")
    lig = it.ligand_items[0]
    els = np.array(lig.molecule.elements)
    assert np.allclose(lig.G.base[els == "C"], _rgb(["#ECE9FF"])), "ligand carbons in ink"
    assert np.allclose(lig.G.base[els == "O"], _rgb([chem.PALETTE_ELEMENTS["O"]]))
    side = it.stick_items[0]
    sel = np.array(side.molecule.elements) == "C"
    assert np.allclose(side.G.base[sel], _rgb(["#9C9AE8"])), "side-chain carbons soft"
    with pytest.raises(ValueError):
        w.add(p, atom_color="cpk")


def test_default_colours_stay_cool_and_cpk_is_a_scheme():
    import colorsys
    from splinx.chem.render import _colors, _rgb
    for el, (_, _, col) in chem.ELEMENTS.items():
        r, g, b = (int(col[i:i + 2], 16) / 255 for i in (1, 3, 5))
        h, s, v = colorsys.rgb_to_hsv(r, g, b)
        assert s < 0.12 or 0.5 <= h <= 0.84, f"{el} {col}: no orange, red, yellow or green by default"
    main = _rgb([chem.ELEMENTS[e][2] for e in ("C", "H", "N", "O", "S", "P", "F", "Cl", "Br", "I")])
    gaps = np.linalg.norm(main[:, None] - main[None], axis=2)[np.triu_indices(len(main), 1)]
    assert gaps.min() > 30, "the common elements stay apart"
    m = chem.molecule("caffeine")
    assert np.allclose(_colors(m, "cpk"), _rgb([chem.CPK_ELEMENTS[e] for e in m.elements]))
    from splinx import annotate
    import inspect
    assert inspect.signature(annotate.underline).parameters["color"].default == "#1EAAF3"

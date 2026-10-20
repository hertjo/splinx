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

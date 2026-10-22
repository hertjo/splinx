"""Surfaces drawn in a chem.World: a few compound shapes per closed part (silhouette, highlight bands, rim), back
faces culled, depth-sorted with the atoms and bonds, fewer triangles when small, palette colours."""
import numpy as np
import pytest

from splinx import chem
from splinx import draw as sx
from splinx.anim.morphs import capture
from splinx.chem.surfaces import NEGATIVE, POSITIVE, Part, Surface

EYE = chem.Eye((0, 0, 0), -90, 0, 40)  # looking along +y: the eye towards −y


def _split(d):
    """(indices of the surface's shapes, indices of the rest): the surface's shapes are translucent."""
    surf = [k for k, it in enumerate(d.items) if (it.look.get("opacity") or 100) < 99]
    rest = [k for k, it in enumerate(d.items) if (it.look.get("opacity") or 100) >= 99]
    return surf, rest


def _polygon_area(P):
    x, y = P[:, 0], P[:, 1]
    return 0.5 * abs(np.sum(x * np.roll(y, -1) - np.roll(x, -1) * y))


def test_a_part_is_a_few_shapes_and_its_silhouette_is_the_front_only():
    atom = chem.Molecule(["C"], [[0.0, 0.0, 0.0]])
    s = chem.surface(atom, "vdw")
    w = chem.World(fog=(1e6, 2e6))
    w.add_surface(s, bands=3, rim=True)
    d = capture(lambda: w.draw(0, 0, 400, 300, EYE))
    assert 2 <= len(d.items) <= 5, "silhouette + up to three bands + a rim"
    sil = d.items[0]
    assert len(sil.subs) == 1, "one outline: back faces culled, no seams"
    r = 1.70 * 40
    assert _polygon_area(sil.points()) == pytest.approx(np.pi * r * r, rel=0.02)
    assert np.allclose(sil.center(), [200, 150], atol=1.0)
    assert all(it.look["fill"].upper() not in ("#E8862A", "#FFA500") for it in d.items)


def test_depth_order_with_atoms_inside_in_front_and_behind():
    mol = chem.Molecule(["C"], [[0.0, 0.0, 0.0]])
    s = chem.surface(mol, "vdw")
    w = chem.World(fog=(1e6, 2e6))
    inside = w.add(mol, detail="full")
    w.add_surface(s, follow=inside, rim=False)
    front = w.add(chem.Molecule(["H"], [[0.0, 0.0, 0.0]]), at=(0.3, -5.0, 0.2), detail="full")
    behind = w.add(chem.Molecule(["H"], [[0.0, 0.0, 0.0]]), at=(-0.3, 5.0, -0.2), detail="full")
    d = capture(lambda: w.draw(0, 0, 400, 300, EYE))
    surf, rest = _split(d)
    first, last = min(surf), max(surf)
    x = lambda k: d.items[k].center()[0]  # noqa: E731
    before = [k for k in rest if k < first]
    after = [k for k in rest if k > last]
    assert not [k for k in rest if first < k < last], "the surface's shapes stay together"
    assert after and all(abs(x(k) - (200 + 0.3 * 40)) < 8 for k in after), "the atom in front: after it"
    xs = sorted(round(x(k)) for k in before)
    assert any(abs(v - 200) < 6 for v in xs) and any(abs(v - (200 - 0.3 * 40)) < 8 for v in xs), \
        "the atom inside and the one behind: before it"
    front.opacity = 0.0
    behind.opacity = 0.0
    d2 = capture(lambda: w.draw(0, 0, 400, 300, EYE))
    surf2, rest2 = _split(d2)
    assert max(rest2) < min(surf2)


def test_lobes_in_two_palette_blues_and_follow_their_molecule():
    a = np.linspace(-4, 4, 41)
    X, Y, Z = np.meshgrid(a, a, a, indexing="ij")
    psi = Z * np.exp(-np.sqrt(X**2 + Y**2 + Z**2))
    from splinx.three.iso import Grid
    v = chem.Volume(Grid(psi, (-4, -4, -4), a[1] - a[0]), chem.Molecule(["C"], [[0, 0, 0]]))
    lobes = v.isosurface(0.05)
    w = chem.World(fog=(1e6, 2e6))
    it = w.add(lobes.molecule, detail="full")
    w.add_surface(lobes, follow=it)
    d = capture(lambda: w.draw(0, 0, 400, 300, EYE))
    surf, _ = _split(d)
    fills = {d.items[k].look["fill"] for k in surf}
    sil = [d.items[k] for k in surf if d.items[k].look["fill"] in fills]
    tops = {it.look["fill"]: it.center()[1] for it in sil}
    assert len(fills) >= 4
    up = [c for c, y in tops.items() if y < 150]
    down = [c for c, y in tops.items() if y > 150]
    assert up and down and not set(up) & set(down), "the + lobe above (+z is up on screen), the − lobe below"
    it.at = np.array([2.0, 0.0, 0.0])
    moved = capture(lambda: w.draw(0, 0, 400, 300, EYE))
    s2, _ = _split(moved)
    assert moved.items[s2[0]].center()[0] == pytest.approx(d.items[surf[0]].center()[0] + 80, abs=1.0)
    assert POSITIVE == "#1EAAF3" and NEGATIVE == "#9C9AE8"


def test_small_on_screen_fewer_points_and_hidden_when_transparent():
    m = chem.example("caffeine")
    s = chem.surface(m, "vdw")
    w = chem.World(fog=(1e6, 2e6))
    si = w.add_surface(s)
    big = capture(lambda: w.draw(0, 0, 600, 400, chem.Eye(tuple(m.coords.mean(0)), -60, 25, 40)))
    small = capture(lambda: w.draw(0, 0, 600, 400, chem.Eye(tuple(m.coords.mean(0)), -60, 25, 6)))
    nb = sum(len(it.points()) for it in big.items)
    ns = sum(len(it.points()) for it in small.items)
    assert ns < nb / 2
    assert len(big.items) <= 6 and len(small.items) <= 6
    si.opacity = 0.0
    assert not capture(lambda: w.draw(0, 0, 600, 400, chem.Eye(tuple(m.coords.mean(0)), -60, 25, 40))).items


def test_surface_draw_in_a_square_and_in_play():
    m = chem.example("water")
    s = chem.surface(m, "vdw")
    d = capture(lambda: s.draw(10, 10, 200, camera=sx.Camera(-60, 20)))
    P = np.concatenate([it.points() for it in d.items])
    assert P[:, 0].min() >= 9 and P[:, 0].max() <= 211 and P[:, 1].min() >= 9 and P[:, 1].max() <= 211
    surf, rest = _split(d)
    assert surf and rest, "the molecule and its surface"
    only = capture(lambda: s.draw(10, 10, 200, molecule=False))
    assert len(only.items) == len(surf)
    assert isinstance(Surface([Part(s.mesh, 0)]), Surface)


def test_a_faded_out_surface_makes_its_meshes_ahead_and_draws_the_same():
    m = chem.molecule("caffeine")

    def scene():
        w = chem.World(fog=(1e6, 2e6))
        it = w.add(m)
        return w, w.add_surface(chem.surface(m, "vdw"), follow=it, opacity=0.0)

    cold_w, cold_s = scene()
    cold_s.opacity = 0.4
    cold = capture(lambda: cold_w.draw(0, 0, 400, 300, EYE))
    w, s = scene()
    for _ in range(12):  # faded out: one mesh, soft normals or patches a frame
        capture(lambda: w.draw(0, 0, 400, 300, EYE))
    part = s.surface.parts[0]
    assert getattr(s, "_warmed", False) and hasattr(part.mesh, "_patches") and part.mesh._soft is not None
    s.opacity = 0.4
    warm = capture(lambda: w.draw(0, 0, 400, 300, EYE))
    assert [(it.look, it.points().tolist()) for it in warm.items] == [(it.look, it.points().tolist()) for it in cold.items]

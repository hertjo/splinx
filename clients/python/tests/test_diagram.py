"""sx.Penrose: autodiff gradients, every shape's geometry, constraints that hold after solving, different layouts from
different seeds, and paths between layouts that keep the constraints."""
import numpy as np
import pytest

from splinx import draw as sx
from splinx.diagram import ad
from splinx.diagram.library import CONSTRAINTS


def test_autodiff_matches_finite_differences():
    rng = np.random.default_rng(1)
    x0 = rng.normal(size=6)

    def f(x):
        a, b = x[0:2], x[2:4]
        return (ad.relu(ad.norm(a - b) - 0.5) ** 2 + ad.exp(x[4]) * ad.cos(x[5]) + ad.maximum(a, b).sum()
                + ad.atan2(x[1], x[0]) + ad.sqrt(x[4] ** 2 + 1) / (2 + x[3] ** 2) + ad.concat([x[0:2], x[5:6]]).mean())
    x = ad.Var(x0)
    f(x).backward()
    num = np.array([(float(f(ad.Var(x0 + h))) - float(f(ad.Var(x0 - h)))) / 2e-6 for h in np.eye(6) * 1e-6])
    assert np.abs(x.grad - num).max() < 1e-6


def venn(seed=0):
    D = sx.Penrose(600, 400, seed=seed)
    U = D.rect(center=(300, 200), width=560, height=360)
    A, B, C = D.circle(), D.circle(), D.circle()
    for X in (A, B, C):
        D.ensure("contains", U, X, 10)
    D.ensure("contains", A, B, 8)
    D.ensure("disjoint", A, C, 12)
    D.ensure("minSize", B, 25)
    D.ensure("minSize", C, 25)
    return D, U, A, B, C


def test_a_venn_diagram_solves_and_its_relations_hold():
    D, U, A, B, C = venn()
    sol = D.solve()
    assert sol.ok
    ca, cb, cc = A.num("center"), B.num("center"), C.num("center")
    ra, rb, rc = float(A.num("r")), float(B.num("r")), float(C.num("r"))
    assert np.linalg.norm(ca - cb) + rb + 8 <= ra + 0.5, "B inside A"
    assert np.linalg.norm(ca - cc) >= ra + rc + 12 - 0.5, "A and C apart"
    assert rb >= 24.5 and rc >= 24.5
    for c, r in ((ca, ra), (cb, rb), (cc, rc)):
        assert 20 + 10 - 0.5 <= c[0] - r and c[0] + r <= 580 - 10 + 0.5, "inside U"


def test_seeds_give_different_valid_layouts_and_paths_keep_the_constraints():
    D, U, A, B, C = venn()
    sols = D.variations(3, seed=2)
    assert all(s.ok for s in sols)
    assert min(np.linalg.norm(sols[i].x - sols[j].x) for i in range(3) for j in range(i + 1, 3)) > 20
    xs = D.path(sols[0], sols[1], steps=12)
    assert np.allclose(xs[0], sols[0].x) and np.allclose(xs[-1], sols[1].x)
    assert max(D._violation(x) for x in xs) < 1.0, "valid all the way"
    blend = 0.5 * (sols[0].x + sols[1].x)
    assert D._violation(xs[6]) <= D._violation(blend) + 1e-9


@pytest.mark.parametrize("make", ["circle", "rect", "ellipse", "polygon", "text"])
def test_every_shape_knows_inside_from_outside(make):
    D = sx.Penrose(400, 300)
    s = {"circle": lambda: D.circle(center=(200, 150), r=40),
         "rect": lambda: D.rect(center=(200, 150), width=80, height=60),
         "ellipse": lambda: D.ellipse(center=(200, 150), rx=50, ry=30),
         "polygon": lambda: D.polygon([[-40, -30], [40, -30], [0, 40]], center=(200, 150)),
         "text": lambda: D.text("label", center=(200, 150), size=14)}[make]()
    D.solve()
    assert float(s.sdf_v(np.array([200.0, 150.0])).value) < 0, "the centre is inside"
    assert float(s.sdf_v(np.array([390.0, 290.0])).value) > 0, "a far point is outside"
    b = s.boundary_v().value
    assert np.abs(s.sdf_v(b).value).max() < 1.5, "boundary samples lie on the edge"
    x0, y0, x1, y1 = s.bbox_v().value
    assert x0 < 200 < x1 and y0 < 150 < y1


def test_arrows_labels_and_formulas():
    D = sx.Penrose(500, 300)
    A = D.circle(r=30)
    B = D.circle(r=30)
    arrow = D.arrow()
    label = D.text("f", center=lambda: (arrow.start + arrow.end) * 0.5 + [0, -14])
    D.ensure("disjoint", A, B, 120)
    D.encourage("centerArrow", arrow, A, B, gap=6)
    D.ensure("disjoint", label, A, 4)
    D.ensure("disjoint", label, B, 4)
    sol = D.solve(seed=5)
    assert sol.ok
    s, e = arrow.num("start"), arrow.num("end")
    assert abs(np.linalg.norm(s - A.num("center")) - 36) < 2 and abs(np.linalg.norm(e - B.num("center")) - 36) < 2
    assert np.allclose(label.num("center"), (s + e) / 2 + [0, -14])


def test_unknown_names_and_drawing():
    D = sx.Penrose(200, 200)
    with pytest.raises(ValueError):
        D.ensure("hugs", D.circle())
    with pytest.raises(ValueError):
        D.encourage("loves", D.circle())
    assert "contains" in CONSTRAINTS and "disjoint" in CONSTRAINTS
    from splinx.anim.morphs import capture
    D2, *_ = venn(1)
    d = capture(D2)
    assert len(d.items) >= 4, "the rectangle and three circles drawn"
    d2 = capture(lambda: D2.settle(0.0))
    assert len(d2.items) == len(d.items)

"""splinx.math.construct: a dynamic construction checked against classical theorems."""
import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx
import splinx.math as sm


@pytest.fixture(autouse=True)
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def triangle(G, cx=0.7, cy=2.9):
    return G.point(-2.0, -1.0, "A"), G.point(3.0, -1.0, "B"), G.point(cx, cy, "C")


@pytest.mark.parametrize("cx, cy", [(0.7, 2.9), (-1.3, 1.1), (2.6, 4.0)])
def test_the_nine_points_lie_on_one_circle(cx, cy):
    G = sm.Construction()
    A, B, C = triangle(G, cx, cy)
    H = G.orthocenter(A, B, C)
    mids = [G.midpoint(A, B), G.midpoint(B, C), G.midpoint(C, A)]
    feet = [G.foot(C, G.line(A, B)), G.foot(A, G.line(B, C)), G.foot(B, G.line(C, A))]
    halves = [G.midpoint(H, A), G.midpoint(H, B), G.midpoint(H, C)]
    o, r = G.circumcircle(*mids).value()
    for p in mids + feet + halves:
        assert np.hypot(*(p.value() - o)) == pytest.approx(r, abs=1e-9)
    # Euler line: the circumcentre O, the centroid and the orthocentre are collinear, with OG : GH = 1 : 2
    O, Gc, Hp = G.circumcenter(A, B, C).value(), G.centroid(A, B, C).value(), H.value()
    np.testing.assert_allclose(Gc - O, (Hp - O) / 3, atol=1e-9)


def test_the_inscribed_angle_is_half_the_central_angle_on_the_long_arc():
    G = sm.Construction()
    th = sx.Value(1.9)
    O = G.point(0, 0)
    c = G.circle(O, 2.2)
    A, B = G.on(c, -2.6), G.on(c, -0.55)
    P = G.on(c, th)
    inscribed, central = G.angle(A, P, B), G.angle(A, O, B)
    for x in np.linspace(-0.4, 3.5, 9):
        th._now = x
        assert inscribed.degrees() == pytest.approx(central.degrees() / 2, abs=1e-9)
    th._now = -1.6  # on the short arc: the supplement
    assert inscribed.degrees() == pytest.approx(180 - central.degrees() / 2, abs=1e-9)


def test_euclid_i1_gives_an_equilateral_triangle_and_moving_points_drag_it():
    G = sm.Construction()
    x = sx.Value(1.0)
    A, B = G.point(-1.0, 0.0), G.point(x, 0.0)
    C = G.intersect(G.circle(A, B), G.circle(B, A), 0)
    for v in (1.0, 2.5):
        x._now = v
        a, b, c = A.value(), B.value(), C.value()
        sides = [np.hypot(*(b - a)), np.hypot(*(c - b)), np.hypot(*(a - c))]
        assert sides == pytest.approx([sides[0]] * 3, abs=1e-9)
        assert c[1] > 0, "which=0 keeps the same apex as the figure moves"


def test_undefined_steps_draw_nothing_and_intersections_are_right():
    G = sm.Construction()
    A, B = G.point(0, 0), G.point(4, 0)
    assert G.intersect(G.line(A, B), G.line(G.point(0, 1), G.point(4, 1))).value() is None, "parallel lines"
    assert G.intersect(G.circle(A, 1.0), G.circle(B, 1.0)).value() is None, "circles apart"
    assert G.circumcircle(A, B, G.point(2, 0)).value() is None, "collinear"
    p = G.intersect(G.line(A, B), G.circle(G.point(2, 0), 1.0), 1).value()
    np.testing.assert_allclose(p, [3, 0])
    np.testing.assert_allclose(G.foot(G.point(1, 3), G.line(A, B)).value(), [1, 0])
    np.testing.assert_allclose(G.bisector(A, B).value()[0], [2, 0])


def test_a_construction_draws_and_animates():
    def fig():
        P = sx.Plot(0, 0, 300, 200, (-4, 4), (-2.67, 2.67))
        G = sm.Construction(P)
        A, B, C = triangle(G)
        for obj in (G.polygon(A, B, C, fill="#141238"), G.circumcircle(A, B, C, glow=True), G.segment(A, B),
                    G.angle(A, C, B, readout=True), A, B, C,
                    G.intersect(G.line(A, B), G.line(G.point(0, 1), G.point(4, 1)))):  # the last: nothing
            obj()
    sx.single("construction", 300, 200, fig)
    G = sm.Construction()
    A, B = G.point(0, 0), G.point(120, 0)
    seq = sx.Sequence()
    seq.add(A, B)
    seq.play(sx.Create(G.circle(A, B)), duration=0.5)
    assert seq.duration == pytest.approx(0.5)


def test_marks_follow_the_figure_and_ticks_sit_on_equal_sides():
    from splinx.morph import capture
    G = sm.Construction()
    x = sx.Value(40.0)
    A, B = G.point(0.0, 100.0), G.point(200.0, 100.0)
    C = G.point(lambda: (100.0, x()))                 # an isosceles apex over the midpoint of AB
    marks = [G.equal_ticks(G.segment(A, C), 2), G.equal_ticks(C, 2, B=B), G.parallel_marks(A, 1, B=B)]
    for v in (40.0, -30.0):
        x._now = v
        a, b, c = A.value(), B.value(), C.value()
        for mark, (p, q) in zip(marks, [(a, c), (c, b), (a, b)]):
            items = capture(mark).items
            segs = [s for it in items for s, _ in it.subs]
            pts = np.concatenate([np.concatenate([s[:, 0], s[-1:, 3]]) for s in segs])
            np.testing.assert_allclose((pts.min(0) + pts.max(0)) / 2, (p + q) / 2, atol=0.01)  # symmetric marks
        assert len([s for it in capture(marks[0]).items for s, _ in it.subs]) == 2


def test_an_angle_with_two_arcs_and_a_right_angle_square():
    from splinx.morph import capture
    G = sm.Construction()
    O, A, B = G.point(0, 0), G.point(10, 0), G.point(10, -10)
    two = G.angle(A, O, B, arcs=2, radius=5, spacing=2)
    strokes = [it for it in capture(two).items if it.look.get("stroke")]
    assert len(strokes) == 2
    radii = sorted(float(np.hypot(*it.subs[0][0][0, 0])) for it in strokes)
    assert radii == pytest.approx([5, 7], abs=0.01)
    # Thales: the angle in a semicircle is right, so it is marked with a square
    c = G.circle(O, 5.0)
    P, Q, X = G.on(c, np.pi), G.on(c, 0.0), G.on(c, 1.1)
    right = G.angle(P, X, Q)
    assert right.degrees() == pytest.approx(90, abs=1e-9)
    corner = [it for it in capture(right).items if it.look.get("stroke")]
    assert len(corner) == 1 and len(corner[0].subs[0][0]) == 2, "two sides of a square, not an arc"


def test_one_tick_count_on_unequal_segments_warns_once():
    import warnings
    from splinx.morph import capture
    G = sm.Construction()
    x = sx.Value(0.0)
    A, B, C = G.point(0.0, 0.0), G.point(lambda: (100.0 + x(), 0.0)), G.point(0.0, 80.0)
    D = G.point(lambda: (B.value()[0], 80.0))                    # AB = CD while B moves
    same = [G.equal_ticks(A, 1, B=B), G.equal_ticks(C, 1, B=D)]
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        for v in (0.0, 40.0):
            x._now = v
            for m in same:
                capture(m)
    wrong = G.equal_ticks(A, 1, B=C)
    with pytest.warns(UserWarning, match="1 tick"):
        capture(wrong)
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        capture(wrong)                                          # once only

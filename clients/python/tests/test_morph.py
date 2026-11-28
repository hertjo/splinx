"""Shape morphs: path parsing, arc-length resampling, correspondence and the in-between shapes."""
import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx
from splinx.morph import Morph, _arc_point, _area, capture, parse_path, path_d, resample
from splinx.transitions import Sequence, Transform


def bez(segs, t):
    a, b, c, d = segs[:, 0], segs[:, 1], segs[:, 2], segs[:, 3]
    return ((1 - t) ** 3)[..., None] * a + (3 * (1 - t) ** 2 * t)[..., None] * b + (3 * (1 - t) * t ** 2)[..., None] * c + (t ** 3)[..., None] * d


def outline(segs, n=64):
    t = np.linspace(0, 1, n)
    return np.concatenate([bez(s[None].repeat(n, 0), t) for s in segs])


def test_parse_path_handles_the_commands_and_closes():
    (segs, closed), = parse_path("M0,0 L10,0 H10 V10 l-10,0 L0,0 Z")
    assert closed and len(segs) == 5, "a zero-length H is kept; Z adds no segment when already home"
    assert np.allclose(segs[3, -1], [0, 10]) and np.allclose(segs[1, 0], [10, 0])
    (segs, _), = parse_path("M0,0 L10,0 L10,10 Z")
    assert len(segs) == 3 and np.allclose(segs[-1, -1], [0, 0]), "Z closes with a line"
    subs = parse_path("M0 0 C 1 2 3 4 5 6 S 9 9 10 10 M20,20 Q25,30 30,20 T40,20 z")
    assert [len(s) for s, _ in subs] == [2, 3] and [c for _, c in subs] == [False, True]
    assert np.allclose(subs[0][0][1, 1], [7, 8]), "S reflects the previous control point"
    assert parse_path("") == [] and parse_path("M1,1") == []


def test_path_d_round_trips():
    subs = parse_path("M0,0 C10,0 10,10 0,10 Z M20,0 L30,0")
    again = parse_path(path_d(subs))
    assert len(again) == 2 and all(np.allclose(a[0], b[0], atol=0.01) for a, b in zip(subs, again))


def test_resample_keeps_the_curve_and_spreads_segments_by_length():
    (segs, _), = parse_path("M0,0 L100,0 C130,0 130,40 100,40 L90,40")
    r = resample(segs, 12)
    assert len(r) == 12
    assert np.allclose(r[0, 0], segs[0, 0]) and np.allclose(r[-1, -1], segs[-1, -1])
    from splinx.morph import _lengths
    L = _lengths(r)
    assert L.max() / L.min() < 4, "about equal arc lengths"
    # every resampled point lies on the original curve
    dense = outline(segs, 400)
    pts = outline(r, 9)
    assert np.sqrt(((pts[:, None] - dense[None]) ** 2).sum(-1)).min(1).max() < 0.5


def test_closed_outlines_line_up_their_starting_points():
    sq = lambda: sx.poly([[0, 0], [10, 0], [10, 10], [0, 10]], True, fill="#000000", stroke=None)
    # the same square starting at another corner, drawn the other way round
    sq2 = lambda: sx.poly([[10, 10], [10, 0], [0, 0], [0, 10]], True, fill="#000000", stroke=None)
    m = Morph(sq, sq2)
    a, b, closed = m.pairs[0][2].subs[0]
    assert closed and np.allclose(a, b), "no twist: the identical shape stays put through the morph"
    mid = m.items(0.5)[0]
    assert np.allclose(np.sort(mid.points(), 0)[[0, -1]], [[0, 0], [10, 10]])


def test_morph_ends_exactly_on_both_drawings_and_travels_between():
    sq = lambda: sx.rect(0, 0, 20, 20, fill="#0500b5", stroke=None)
    ci = lambda: sx.circle(110, 10, 10, fill="#0500b5", stroke=None)
    m = Morph(sq, ci)
    assert m.items(0)[0] is m.a.items[0] and m.items(1)[0] is m.b.items[0]
    assert np.allclose(m.items(0.5)[0].center(), [60, 10], atol=0.5)
    assert m.items(1.1)[0].center()[0] > 110, "an overshooting easing carries on past the end"


def test_arcs_start_and_end_at_the_centres():
    a, b = np.array([0.0, 0.0]), np.array([10.0, 0.0])
    for arc in (30, 90, -90, 180):
        assert np.allclose(_arc_point(a, b, 0, arc), a) and np.allclose(_arc_point(a, b, 1, arc), b)
    assert _arc_point(a, b, 0.5, 90)[1] < -2 < 2 < _arc_point(a, b, 0.5, -90)[1]


def test_subpaths_without_a_partner_grow_from_a_point():
    disc = lambda: sx.circle(50, 50, 20, fill="#000000", stroke=None)
    ring = lambda: sx.multi([[[30, 30], [70, 30], [70, 70], [30, 70]], [[40, 40], [40, 60], [60, 60], [60, 40]]],
                            closed=True, fill="#000000", stroke=None)
    m = Morph(disc, ring)
    subs = m.pairs[0][2].subs
    assert len(subs) == 2
    grow = [s for s in subs if np.ptp(s[0].reshape(-1, 2), 0).max() < 1e-9]
    assert len(grow) == 1, "the hole starts as a point"
    assert np.sign(_area(subs[0][1])) != np.sign(_area(subs[1][1])), "outer outline and hole keep their windings"


def test_unpaired_items_fade():
    two = lambda: (sx.circle(10, 10, 5, fill="#000000", stroke=None), sx.circle(30, 10, 5, fill="#ff0000", stroke=None))
    one = lambda: sx.circle(20, 10, 5, fill="#000000", stroke=None)
    m = Morph(two, one)
    assert len(m.items(0.3)) == 2 and m.items(0.3)[0].look["opacity"] == pytest.approx(50), "leaving, beneath"
    assert m.items(0.7)[0].look["opacity"] == 0


def test_transform_in_a_sequence_replaces_what_it_starts_from(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    try:
        a = lambda: sx.rect(10, 10, 20, 20, fill="#0500b5", stroke=None)
        b = lambda: sx.circle(80, 20, 10, fill="#0500b5", stroke=None)
        q = Sequence().add(a).play(Transform(a, b), duration=1).wait(0.5)
        assert q.segments[0]["label"] == "Transform"
        drawn = []
        for s in (0, 0.5, 1.2):
            d = capture(lambda: q.at(s))
            drawn.append((len(d), round(float(d.center()[0]), 1)))
        assert drawn == [(1, 20.0), (1, 50.0), (1, 80.0)]
        anim = sx.Anim("tr", 100, 40, q, fps=10)
        assert anim.record(4) == anim.record(4), "frames are deterministic"
        anim.frames()
        assert len(list(tmp_path.glob("tr-*.pdf"))) == 15
    finally:
        sx.session().close()
        sx._S = None


def test_morph_caches_the_correspondence():
    from splinx import morph as M
    M._CACHE.clear()
    a = lambda: sx.rect(0, 0, 10, 10, fill="#000000", stroke=None)
    b = lambda: sx.circle(30, 5, 5, fill="#000000", stroke=None)
    for t in (0.2, 0.4):
        capture(lambda: sx.morph(a, b, t))
        capture(lambda: sx.morph(lambda: sx.rect(0, 0, 10, 10, fill="#000000", stroke=None), b, t))
    assert len(M._CACHE) == 1, "same content, one correspondence"


def test_capture_keeps_images():
    d = capture(lambda: sx.image(np.zeros((2, 2, 3), np.uint8), 0, 0, 5, 5))
    assert len(d.items) == 1 and d.items[0].meta["image"].arr.shape == (2, 2, 3) and d.bbox() == (0, 0, 5, 5)


def test_colours_mix_in_oklab():
    from splinx.morph import lerp_color
    assert lerp_color("#ff0000", "#0000ff", 0) == "#ff0000" and lerp_color("#ff0000", "#0000ff", 1) == "#0000ff"
    grey = lerp_color("#000000", "#FFFFFF", 0.5)
    assert grey[1:3] == grey[3:5] == grey[5:7] and 0x5A <= int(grey[1:3], 16) <= 0x6A, "perceptual mid grey"
    mid = lerp_color("#0000FF", "#FFFF00", 0.5)
    r, g, b = (int(mid[i:i + 2], 16) for i in (1, 3, 5))
    assert max(r, g, b) - min(r, g, b) > 20, "blue to yellow doesn't pass through plain grey"
    assert lerp_color("#abc", "#AABBCC", 0.5) == "#AABBCC"
    assert lerp_color("red", "#000000", 0.4) == "red", "names switch half way"


def test_looks_interpolate_and_fills_fade_in_apart_from_strokes():
    a = lambda: sx.circle(10, 10, 5, fill="#FF0000", stroke=None, opacity=40)
    b = lambda: sx.circle(10, 10, 5, fill=None, stroke="#0000FF", width=3)
    m = Morph(a, b)
    fill, stroke = m.items(0.25)
    assert fill.look["stroke"] is None and fill.look["fill"] == "#FF0000"
    assert fill.look["opacity"] == pytest.approx(55 * 0.75), "opacity 40 → 100, fill fading out"
    assert stroke.look["fill"] is None and stroke.look["opacity"] == pytest.approx(55 * 0.25)
    w = lambda k: (lambda: sx.poly([[0, 0], [10, 0]], stroke="#000000", width=k, fill=None))
    one, = Morph(w(1), w(3)).items(0.5)
    assert one.look["width"] == pytest.approx(2) and one.look["fill"] is None


def test_keys_pair_shapes_wherever_they_are_drawn():
    def a():
        with sx.key("left"):
            sx.circle(10, 10, 5, fill="#FF0000", stroke=None)
        with sx.key("right"):
            sx.circle(90, 10, 5, fill="#0000FF", stroke=None)

    def b():  # drawn the other way round
        with sx.key("right"):
            sx.rect(80, 0, 20, 20, fill="#0000FF", stroke=None)
        with sx.key("left"):
            sx.rect(0, 0, 20, 20, fill="#FF0000", stroke=None)

    m = Morph(a, b)
    assert [it.key for it in m.a.items] == ["left", "right"]
    mids = m.items(0.5)
    assert len(mids) == 2 and all(abs(it.center()[0] - c) < 1 for it, c in zip(mids, (90, 10))), "nothing crosses"
    with sx.key("x"), sx.key("y"):
        assert capture(lambda: sx.circle(0, 0, 1)).items[0].key == "x/y", "keys nest"
    assert capture(lambda: sx.circle(0, 0, 1)).items[0].key is None


def test_unmatched_shapes_fade_scale_or_split():
    def one():
        with sx.key("bar"):
            sx.rect(0, 0, 90, 10, fill="#000000", stroke=None)

    def three():
        with sx.key("bar"):
            for k in range(3):
                sx.rect(30 * k, 40, 20, 10, fill="#000000", stroke=None)

    split = Morph(one, three)
    assert len(split.pairs) == 3 and not split.new, "one bar splits into three"
    assert all(it.look["opacity"] == 100 for it in split.items(0.5))
    fade = Morph(one, three, unmatched="fade")
    assert len(fade.pairs) == 1 and len(fade.new) == 2
    scale = Morph(one, three, unmatched="scale")
    grown = scale.items(0.5)[-1]
    x0, y0, x1, y1 = grown.bbox()
    assert x1 - x0 == pytest.approx(10) and grown.look["opacity"] == pytest.approx(100 / 6)
    plain = lambda: sx.circle(0, 0, 3, fill="#000000", stroke=None)
    m = Morph(plain, three)
    assert len(m.new) == 3 and len(m.gone) == 1, "no key in common: they fade"
    with pytest.raises(ValueError, match="unmatched"):
        Morph(one, three, unmatched="explode")


def test_partial_paths_follow_the_arc_length():
    from splinx.morph import _lengths, partial
    (segs, _), = parse_path("M0,0 L100,0 L100,100")
    assert _lengths(partial(segs, 0.25)).sum() == pytest.approx(50, abs=0.1)
    assert np.allclose(partial(segs, 0.75)[-1, -1], [100, 50], atol=0.1)
    assert len(partial(segs, 0)) == 0 and np.allclose(partial(segs, 1), segs)


def drawn(q, s):
    return capture(lambda: q.at(s)).items


def test_fade_in_and_out_move_scale_and_leave_the_screen():
    from splinx.transitions import FadeIn, FadeOut
    dot = lambda: sx.circle(50, 50, 10, fill="#0500b5", stroke=None)
    q = Sequence().play(FadeIn(dot, shift=(0, 20), scale=0.5), duration=1, ease="linear")
    q.play(FadeOut(dot, shift=(30, 0)), duration=1, ease="linear")
    it, = drawn(q, 0.5)
    assert it.look["opacity"] == pytest.approx(50)
    assert np.allclose(it.center(), [50, 40]) and it.bbox()[2] - it.bbox()[0] == pytest.approx(15, abs=0.01)
    it, = drawn(q, 1.5)
    assert it.look["opacity"] == pytest.approx(50) and np.allclose(it.center(), [65, 50])
    assert drawn(q, 2) == [], "gone after FadeOut"
    assert len(drawn(q, 0.999)) == 1 and drawn(q, 0.999)[0].look["opacity"] > 99


def test_write_traces_then_fills():
    from splinx.morph import _lengths
    from splinx.transitions import Write
    sq = lambda: sx.rect(0, 0, 40, 40, fill="#0500b5", stroke=None)
    line = lambda: sx.poly([[0, 60], [100, 60]], stroke="#000000", width=2, fill=None)
    q = Sequence().play(Write(lambda: (sq(), line()), lag=0), duration=1, ease="linear")
    early = drawn(q, 0.3)
    traced = [it for it in early if it.look["fill"] is None and it.look["stroke"] == "#0500b5"]
    assert len(traced) == 1 and _lengths(traced[0].subs[0][0]).sum() == pytest.approx(80, abs=0.5), "half the outline"
    stroke = [it for it in early if it.look["stroke"] == "#000000"]
    assert _lengths(stroke[0].subs[0][0]).sum() == pytest.approx(30, abs=0.5)
    late = drawn(q, 0.75)
    fills = [it for it in late if it.look["fill"] == "#0500b5"]
    assert fills and fills[0].look["opacity"] == pytest.approx(50)
    end = drawn(q, 1)
    assert [it.look["fill"] for it in end] == ["#0500b5", None] and len(end) == 2


def test_move_along_path_at_even_speed_and_later_animations_start_there():
    from splinx.transitions import FadeOut, MoveAlongPath
    dot = lambda: sx.circle(0, 0, 4, fill="#000000", stroke=None)
    q = Sequence().add(dot)
    q.play(MoveAlongPath(dot, [[0, 0], [100, 0], [100, 50]]), duration=1, ease="linear")
    q.play(FadeOut(dot), duration=1, ease="linear")
    assert np.allclose(drawn(q, 0.5)[0].center(), [75, 0], atol=0.01)
    assert np.allclose(drawn(q, 0.9)[0].center(), [100, 35], atol=0.01)
    assert np.allclose(drawn(q, 1.5)[0].center(), [100, 50], atol=0.01), "FadeOut starts where it ended"
    q2 = Sequence().add(dot).play(MoveAlongPath(dot, lambda u: (10 * u, 5 * u)), duration=1).wait(1)
    assert np.allclose(drawn(q2, 1.5)[0].center(), [10, 5], atol=0.01)
    track = lambda: sx.circle(50, 50, 20, fill=None, stroke="#000000")
    q3 = Sequence().play(MoveAlongPath(dot, track), duration=1, ease="linear")
    assert np.hypot(*(drawn(q3, 0.3)[0].center() - [50, 50])) == pytest.approx(20, abs=0.2)


def test_move_along_path_can_turn_with_it():
    from splinx.transitions import MoveAlongPath
    bar = lambda: sx.rect(-10, -2, 20, 4, fill="#000000", stroke=None)
    q = Sequence().play(MoveAlongPath(bar, [[0, 0], [50, 0], [50, 50]], rotate=True), duration=1, ease="linear")
    x0, y0, x1, y1 = drawn(q, 0.9)[0].bbox()
    assert (x1 - x0) == pytest.approx(4, abs=0.01) and (y1 - y0) == pytest.approx(20, abs=0.01), "turned 90°"


def test_indicate_swells_tints_and_returns():
    from splinx.transitions import Indicate
    dot = lambda: sx.circle(0, 0, 10, fill="#000000", stroke=None)
    q = Sequence().add(dot).play(Indicate(dot, scale=1.5, color="#FF0000"), duration=1, ease="linear")
    mid, = drawn(q, 0.5)
    assert mid.bbox()[2] == pytest.approx(15, abs=0.01) and mid.look["fill"] == "#FF0000"
    assert drawn(q, 1)[0].look["fill"] == "#000000", "still on screen, as it was"


def eq_morph(a, b, **kw):
    return Morph(lambda: sx.tex(a, 10, 40, 20), lambda: sx.tex(b, 100, 40, 20), **kw)


def pairs_of(m):
    return sorted((i, j) for j, i, _ in m.pairs)


def test_equations_morph_glyph_by_glyph():
    m = eq_morph(r"$a^2+b^2=c^2$", r"$c^2=a^2+b^2$")
    assert pairs_of(m) == [(0, 3), (1, 4), (2, 5), (3, 6), (4, 7), (5, 2), (6, 0), (7, 1)], "every glyph moves"
    assert not m.gone and not m.new
    for j, i, p in m.pairs:
        a, b, _ = p.subs[0]
        assert np.allclose(a, b, atol=0.05), "a glyph keeps its shape while it flies"

    m = eq_morph(r"$e^{i\pi}+1=0$", r"$e^{i\pi}=-1$")
    assert (0, 0) in pairs_of(m) and (1, 1) in pairs_of(m) and (2, 2) in pairs_of(m)
    assert (5, 3) in pairs_of(m) and (4, 5) in pairs_of(m), "= and 1 find their new places"
    assert (3, 4) in pairs_of(m), "the 1 changes side: its plus turns into the minus (the engine's matcher)"
    assert len(m.gone) == 1 and not m.new, "only the 0 fades out"


def test_expanding_copies_terms_out_of_the_original():
    m = eq_morph(r"$(a+b)^2$", r"$a^2+2ab+b^2$")
    got = pairs_of(m)
    assert {j for _, j in got} == set(range(9)) - {6}, "every glyph of the expansion but the new + comes from somewhere"
    assert (1, 0) in got and (1, 4) in got, "both a's come out of the one a"
    assert (5, 3) in got, "the coefficient 2 comes out of the exponent: same shape, another size"
    assert len(m.gone) == 2, "the parentheses fade"
    assert len(m.new) == 1, "operators are never copied: the second + fades in"
    assert len(eq_morph(r"$(a+b)^2$", r"$a^2+2ab+b^2$", unmatched="fade").new) == 5


def test_tags_and_match_hints_pair_what_they_name():
    m = eq_morph(r"$\morphid{s}{x}+y$", r"$y+\morphid{s}{z}$")
    assert (0, 2) in pairs_of(m), "x turns into z: they carry the same tag"
    m = eq_morph(r"$x+y$", r"$y+z$", match={"x": "z"})
    assert (0, 2) in pairs_of(m)
    plain = eq_morph(r"$x+y$", r"$y+z$")
    assert (0, 2) not in pairs_of(plain)


def test_equation_transform_renders_quickly_and_identically():
    import time
    a = lambda: sx.tex(r"$\sum_{k=1}^{n} k = \frac{n(n+1)}{2}$", 20, 60, 24)
    b = lambda: sx.tex(r"$\frac{n(n+1)}{2} = \sum_{k=1}^{n} k$", 20, 60, 24)
    q = Sequence().add(a).play(Transform(a, b), duration=4)
    anim = sx.Anim("eq", 300, 100, q, fps=30)
    q.prepare()
    t = time.time()
    frames = anim.record(120)
    assert time.time() - t < 3, "120 frames of an equation morph in well under the render time"
    assert frames == anim.record(120)


def test_camera_moves_pan_zoom_and_turn_the_whole_picture():
    from splinx.transitions import camera_matrix
    dot = lambda: sx.circle(30, 20, 2, fill="#000000", stroke=None)
    q = Sequence().add(dot)
    q.camera(center=(30, 20), zoom=4, duration=2, ease="linear")
    q.camera(rotation=90, duration=0)
    q.wait(1)
    q.prepare(100, 50)
    assert q.segments == [{"label": "Camera", "start": 0, "end": 2}, {"label": "wait", "start": 2, "end": 3}]
    assert drawn(q, 0)[0].center().tolist() == [30, 20], "the view starts as it is"
    c, z, r = q.camera_at(1)
    assert c == pytest.approx((40, 22.5)) and z == pytest.approx(2), "zoom grows geometrically"
    it, = drawn(q, 2.5)
    assert np.allclose(it.center(), [50, 25]) and it.bbox()[2] - it.bbox()[0] == pytest.approx(16, abs=0.01)
    M = np.array(camera_matrix((0, 0), 1, 90, 0, 0))
    assert np.allclose(M[:, :2] @ [1, 0], [0, 1]), "turning the view by 90°: x maps to y down"


def test_view_draws_a_block_through_a_camera(tmp_path):
    from splinx.transitions import view
    sx._check.begin(200, 100)

    def scene():
        with view(center=(10, 10), zoom=2):
            sx.rect(5, 5, 10, 10, fill="#000000", stroke=None, width=1)
    it, = capture(scene).items
    assert np.allclose(it.bbox(), (90, 40, 110, 60))


def test_camera3d_runs_a_3d_camera_in_the_timeline():
    from splinx.three import Camera
    from splinx.transitions import Camera3D
    seen = []
    fig = lambda cam: seen.append((round(cam.az, 3), round(cam.el, 3)))
    q = Sequence()
    q.play(Camera3D(fig, [(0, Camera(-60, 20)), (1, Camera(30, 40))]), duration=2, ease="linear")
    q.play(Camera3D(fig, lambda u: Camera(30 + 360 * u, 40)), duration=1, ease="linear")
    q.wait(1)
    for s in (0, 1, 2.5, 3.5):
        q.at(s)
    assert seen[0] == (-60, 20) and seen[1] == (-15, 30), "half way between the keys"
    assert seen[2] == (210, 40), "the orbit takes over"
    assert seen[3] == (390, 40), "its last picture stays, drawn once"
    assert len(seen) == 4


def test_camera3d_draws_a_real_scene3d(tmp_path):
    from splinx.transitions import Camera3D
    sx.use(Session())
    sx.OUT = str(tmp_path)
    try:
        X, Y = np.meshgrid(np.linspace(-1, 1, 12), np.linspace(-1, 1, 12))
        Z = np.exp(-(X ** 2 + Y ** 2))

        def fig(cam):
            S = sx.Scene3D(120, 90, camera=cam, box=((-1, 1), (-1, 1), (0, 1)), fit="sphere")
            S.surface(X, Y, Z)
            S.place()
            S.mesh(X, Y, Z)
        q = Sequence().play(Camera3D(fig, lambda u: sx.orbit(u, turns=0.25)), duration=1)
        sx.Anim("orbit3d", 120, 90, q, fps=4).frames()
        assert len(list(tmp_path.glob("orbit3d-*.pdf"))) == 4
    finally:
        sx.session().close()
        sx._S = None


def test_same_outlines_keep_their_segments_and_paths_format_in_runs():
    from splinx.morph import path_d
    small = lambda: sx.circle(10, 10, 3, fill="#000000", stroke=None)
    big = lambda: sx.circle(80, 40, 9, fill="#000000", stroke=None)
    a, b, _ = Morph(small, big).pairs[0][2].subs[0]
    assert len(a) == len(b) == 4, "a circle to a circle needs no more than its own four segments"
    sq = lambda: sx.rect(0, 0, 10, 10, fill="#000000", stroke=None)
    assert len(Morph(sq, big).pairs[0][2].subs[0][0]) == 16, "different outlines: spread by arc length"
    subs = parse_path("M0,0 C1,1 2,2 3,3 Z M5,5 C6,6 7,7 8,8 Z M0,0 L1,0 L1,1")
    one_by_one = " ".join(path_d([sc]) for sc in subs)
    assert path_d(subs) == one_by_one
    assert path_d(subs).startswith("M0.00,0.00 C1.00,1.00 2.00,2.00 3.00,3.00 C")


def test_a_big_morph_stays_quick():
    import time
    g = np.stack(np.meshgrid(np.linspace(0, 400, 25), np.linspace(0, 300, 20)), -1).reshape(-1, 2)
    A = lambda: [sx.circle(x, y, 2, fill="#0500b5", stroke=None) for x, y in g]
    B = lambda: [sx.circle(200 + 100 * np.cos(i), 150 + 100 * np.sin(i), 2, fill="#F2A03D", stroke=None)
                 for i in range(len(g))]
    m = Morph(A, B)
    t = time.time()
    for k in range(10):
        capture(lambda: m.draw(0.05 + k / 11))
    assert (time.time() - t) / 10 < 0.05, "500 shapes per frame in well under 50 ms"


def test_together_lagged_and_chain_compose():
    from splinx.transitions import Chain, FadeIn, FadeOut, Lagged, Together
    dots = [(lambda x=x: sx.circle(x, 10, 3, fill="#000000", stroke=None)) for x in (10, 30, 50)]
    q = Sequence().play(Lagged(*[FadeIn(d) for d in dots], lag=0.5), duration=1, ease="linear")
    ops = [it.look["opacity"] for it in drawn(q, 0.5)]
    assert ops == pytest.approx([100, 50]), "the third hasn't started"
    assert len(drawn(q, 1)) == 3

    a, b = dots[0], lambda: sx.rect(60, 0, 20, 20, fill="#000000", stroke=None)
    c = Sequence().add(dots[2]).play(Chain(FadeIn(a), Transform(a, b), FadeOut(dots[2]), weights=[1, 2, 1]),
                                     duration=4, ease="linear")
    assert c.segments[0]["label"] == "FadeIn → Transform → FadeOut"
    at = lambda s: [(round(float(it.center()[0])), round(it.look["opacity"])) for it in drawn(c, s)]
    assert at(0.5) == [(10, 50), (50, 100)], "fading in; the dot to fade out later is still there"
    assert at(2) == [(40, 100), (50, 100)], "a morphs half way; nothing doubled"
    assert at(3.5) == [(70, 100), (50, 50)]
    assert at(4) == [(70, 100)], "after the chain: b stays, the faded dot is gone"
    nested = Sequence().play(Together(Chain(FadeIn(dots[0]), FadeOut(dots[0])), FadeIn(dots[1])), duration=2,
                             ease="linear")
    assert [round(it.look["opacity"]) for it in drawn(nested, 1.5)] == [50, 75]


def test_fade_in_with_lag_and_waves_move_shape_by_shape():
    from splinx.transitions import FadeIn, Wave
    row = lambda: [sx.circle(10 + 20 * i, 50, 3, fill="#000000", stroke=None) for i in range(5)]
    q = Sequence().play(FadeIn(row, shift=(0, 10), lag=1.0), duration=1, ease="linear")
    ys = [round(float(it.center()[1]), 1) for it in drawn(q, 0.3)]
    assert ys == [50, 45], "one after another (those not started yet are invisible)"
    w = Sequence().add(row).play(Wave(row, amplitude=10), duration=1, ease="linear")
    subs = [sg for it in drawn(w, 0.5) for sg, _ in it.subs]
    lifts = [50 - float(sg[:, 0, 1].mean()) for sg in subs]
    assert lifts[2] == pytest.approx(10) and lifts[0] == pytest.approx(0) and lifts[4] == pytest.approx(0), "the hump at the middle"
    assert all(float(sg[:, 0, 1].mean()) == pytest.approx(50) for it in drawn(w, 1) for sg, _ in it.subs)


def test_arcs_by_name_and_terms_trading_places_pass_each_other():
    def a():
        with sx.key("p"):
            sx.circle(10, 50, 3, fill="#000000", stroke=None)
        with sx.key("q"):
            sx.circle(90, 50, 3, fill="#000000", stroke=None)

    def b():
        with sx.key("p"):
            sx.circle(90, 50, 3, fill="#000000", stroke=None)
        with sx.key("q"):
            sx.circle(10, 50, 3, fill="#000000", stroke=None)
    same = Morph(a, b, arc=90)
    ys = {p.a.key: float(p.at(0.5)[0].center()[1]) for _, _, p in same.pairs}
    assert ys["p"] < 40 and ys["q"] > 60, "one goes over, the other under"
    named = Morph(a, b, arc={"p": 60, "*": 0})
    ys = {p.a.key: float(p.at(0.5)[0].center()[1]) for _, _, p in named.pairs}
    assert ys["p"] < 45 and ys["q"] == pytest.approx(50), "only p arcs"
    eq = eq_morph(r"$x+y$", r"$y+x$", match={"x": "x"}, arc={"x": 90})
    xs = [p for _, _, p in eq.pairs if p.a.meta.get("tag")]
    assert xs and float(xs[0].at(0.5)[0].center()[1]) < 30, "arcs by match= part"
    assert _arc_point(np.zeros(2), np.array([10.0, 0]), 0.5, 360) is not None


def test_move_to_and_by_with_an_arc():
    from splinx.transitions import FadeOut, MoveTo
    box = lambda: sx.rect(0, 0, 20, 10, fill="#000000", stroke=None)
    q = Sequence().add(box).play(MoveTo(box, to=(100, 100), anchor="top left"), duration=1, ease="linear")
    q.play(MoveTo(box, by=(-50, 0), arc=180), duration=1, ease="linear").play(FadeOut(box), duration=1)
    assert np.allclose(drawn(q, 1)[0].bbox()[:2], (100, 100)), "its top left corner lands on the point"
    mid = drawn(q, 1.5)[0].center()
    assert mid[0] == pytest.approx(85) and abs(mid[1] - 105) == pytest.approx(25), "half a circle"
    assert np.allclose(drawn(q, 2)[0].center(), [60, 105])
    with pytest.raises(ValueError):
        MoveTo(box)


def test_values_animate_and_drawings_follow_them():
    from splinx.transitions import Chain, Lagged, Value
    x = Value(0.0)
    p = Value((0, 0))
    dot = lambda: sx.circle(100 * x(), 10, 2, fill="#000000", stroke=None)
    q = Sequence().add(dot)
    q.play(x.to(1), duration=1, ease="linear").wait(1)
    q.play(Chain(x.to(0.5), p.to((10, 20))), duration=2, ease="linear")
    centers = {s: round(float(drawn(q, s)[0].center()[0]), 3) for s in (0, 0.25, 1.5, 2.5, 3.5, 9)}
    assert centers == {0: 0, 0.25: 25, 1.5: 100, 2.5: 75, 3.5: 50, 9: 50}
    q.at(3.5)
    assert x() == 0.5 and np.allclose(p(), (5, 10))
    q.at(0)
    assert x() == 0 and np.allclose(p(), (0, 0)), "every moment from the start: scrubbing back works"
    y = Value(1)
    Sequence().play(Lagged(y.to(3), x.to(9), lag=0.5), duration=1, ease="linear").at(0.5)
    assert y() == pytest.approx(1 + 2 * 0.75) and x() == pytest.approx(9 * 0.25)


def test_decimals_count_without_typesetting_each_number():
    from splinx import tex as T
    from splinx.transitions import decimal
    sx.texw("$0$", 10)
    before = len(T._MEMO)
    widths = []
    for v in np.linspace(-5, 5, 41):
        d = capture(lambda: widths.append(decimal(v, 0, 20, 12, digits=2)))
        assert len(d.items) == 1
    assert len(T._MEMO) - before <= 13, "a handful of characters typeset once, not 41 numbers"
    assert widths[0] > widths[-1], "the minus sign takes room"
    d = capture(lambda: decimal(3.5, 100, 20, 12, prefix=r"$t = $", suffix=r"\,s", anchor="right"))
    assert d.bbox()[2] <= 100.01 and len(d.items) > 3


def plot():
    return sx.Plot(0, 0, 100, 100, (0, 1), (0, 1))


def test_graphs_draw_left_to_right_and_areas_fill():
    from splinx.transitions import PlotArea, PlotLine
    P = plot()
    xs = np.linspace(0, 1, 11)
    q = Sequence().play(PlotLine(P, xs, xs ** 2), duration=1, ease="linear").wait(1)
    line = drawn(q, 0.5)[0]
    assert line.bbox()[2] == pytest.approx(50) and line.look["fill"] is None
    assert drawn(q, 1.5)[0].bbox()[2] == pytest.approx(100), "the whole graph stays"
    a = Sequence().play(PlotArea(P, xs, 0, xs, how="sweep"), duration=1, ease="linear")
    assert drawn(a, 0.3)[0].bbox()[2] == pytest.approx(30)
    r = Sequence().play(PlotArea(P, xs, 0, xs, how="rise"), duration=1, ease="linear")
    x0, y0, x1, y1 = drawn(r, 0.5)[0].bbox()
    assert (x1, y1, y0) == (pytest.approx(100), pytest.approx(100), pytest.approx(50))


def test_riemann_sums_refine_by_splitting_rectangles():
    from splinx.transitions import Riemann, Value
    P = plot()
    total = Value(0)
    f = lambda x: x
    exact = {n: sum((i / n) / n for i in range(n)) for n in (2, 4, 8)}
    q = Sequence().play(Riemann(P, f, 0, 1, ns=(2, 4, 8), value=total), duration=3, ease="linear").wait(1)
    q.at(0.5)
    assert total() == pytest.approx(exact[2] / 2), "rising: the sum grows with the rectangles"
    q.at(1.5)
    assert total() == pytest.approx((exact[2] + exact[4]) / 2)
    q.at(3.5)
    assert total() == pytest.approx(exact[8])
    rects = lambda s: sum(len(it.subs) for it in drawn(q, s))
    assert rects(1.0) == 2, "n = 2 with the empty first cell (f(0) = 0) flat but there, to split later"
    assert rects(3.5) == 7, "at rest the empty cell draws nothing"
    q.at(0)
    assert total() == 0, "scrubbing back resets the value"
    assert Riemann(P, f, 0, 1, ns=(4,), rule="right")._sum(4) == pytest.approx(sum((i + 1) / 4 / 4 for i in range(4)))


def test_warps_bend_matrices_shear_and_homotopies_move():
    from splinx.transitions import ApplyComplex, ApplyMatrix, Homotopy, Warp
    P = sx.Plot(0, 0, 100, 100, (-1, 1), (-1, 1))
    seg = lambda: sx.poly([[50, 50], [100, 50]], stroke="#000000", width=1, fill=None)   # x from 0 to 1, y = 0
    q = Sequence().add(seg).play(ApplyMatrix(seg, [[0, -1], [1, 0]], P), duration=1, ease="linear").wait(1)
    end = drawn(q, 1.5)[0]
    assert np.allclose(end.bbox(), (50, 0, 50, 50), atol=1e-6), "turned a quarter: now from 0 to i, up"
    mid = drawn(q, 0.5)[0]
    assert np.allclose(mid.bbox(), (50, 25, 75, 50), atol=1e-6), "each point on a straight line: half way"
    sq = Sequence().add(seg).play(ApplyComplex(seg, lambda z: z ** 2, P), duration=1, ease="linear")
    assert np.allclose(drawn(sq, 1)[0].bbox(), (50, 50, 100, 50), atol=1e-6), "z² keeps [0, 1] on itself"
    arc = Sequence().add(seg).play(ApplyComplex(seg, lambda z: np.exp(1j * np.pi / 2 * z), P), duration=1,
                                   ease="linear").wait(1)
    pts = np.concatenate([sg.reshape(-1, 2) for sg, _ in drawn(arc, 1.5)[0].subs])
    r = np.hypot(pts[:, 0] - 50, pts[:, 1] - 50) / 50
    assert np.allclose(r, 1, atol=0.01), "e^{iπz/2} bends the segment onto the unit circle (split finely enough)"
    shift = Sequence().add(seg).play(Homotopy(seg, lambda x, y, t: (x, y + t * x), P), duration=1, ease="linear")
    b = drawn(shift, 0.5)[0].bbox()
    assert b[1] == pytest.approx(25) and b[3] == pytest.approx(50), "y + t x at t = ½: up to half a unit"
    pt = Sequence().add(seg).play(Warp(seg, lambda x, y: (x, y + 10)), duration=1, ease="linear")
    assert drawn(pt, 0.5)[0].bbox()[1] == pytest.approx(55), "no plot: the map works in pt"


def test_plane_lines_bend():
    P = sx.Plot(0, 0, 100, 100, (-2, 2), (-2, 2))
    d = capture(lambda: P.plane(1, 1))
    assert len(d.items) == 2 and len(d.items[0].subs) == 8 and len(d.items[1].subs) == 2, "grid, then the axes"
    assert len(d.items[0].subs[0][0]) == 59, "60 points per line"


def test_coloured_parts_braces_and_boxes():
    from splinx.tex import tag_parts
    assert tag_parts("x^2 + x", [("x", "x"), ("x^2", "sq")]) == r"\morphid{sq}{x^2} + \morphid{x}{x}"
    eq = lambda: sx.tex(r"$a^2 + b^2 = c^2$", 150, 80, 28, anchor="center", colors={"c^2": "#0500b5"})
    d = capture(eq)
    blue = [it for it in d.items if it.look["fill"] == "#0500b5"]
    assert len(blue) == 2 and all(it.meta["tag"] == "c^2" for it in blue)
    flat = capture(lambda: sx.tex(r"$a + c$", 0, 20, 10, colors={"c": "#FF0000"}))
    assert [it.look["fill"] for it in flat.items] == ["#1F1F1F", "#1F1F1F", "#FF0000"]
    c2 = sx.part(eq, "c^2")
    assert len(c2) == 2 and sx.part(eq, "nothing").items == []
    x0, y0, x1, y1 = c2.bbox()
    br = capture(lambda: sx.brace(c2, "bottom", r"$h$"))
    bx0, by0, bx1, by1 = br.items[0].bbox()
    assert bx0 == pytest.approx(x0, abs=0.3) and bx1 == pytest.approx(x1, abs=0.3) and by0 > y1, "under the term, as wide"
    assert br.bbox()[3] > by1, "the label below the tip"
    side = capture(lambda: sx.brace((0, 0, 10, 40), "right"))
    assert side.bbox()[0] > 10 and side.bbox()[3] == pytest.approx(40, abs=0.3)
    box = capture(lambda: sx.surround((10, 10, 20, 20), pad=2))
    assert np.allclose(box.bbox(), (8, 8, 22, 22), atol=0.01), "pad on every side"
    with pytest.raises(ValueError):
        sx.brace((0, 0, 1, 1), "diagonal")


def test_traced_paths_follow_a_point_through_time():
    from splinx.transitions import TracedPath, Value
    x = Value(0)
    q = Sequence().play(x.to(100), TracedPath(lambda: (x(), 50.0)), duration=1, ease="linear").wait(1)
    trail = lambda s: [it for it in drawn(q, s) if it.look["stroke"] == "#0500b5"][0].bbox()
    assert trail(0.5)[0] == 0 and trail(0.5)[2] == pytest.approx(50)
    assert trail(1.5)[2] == pytest.approx(100), "the whole trail stays"
    q.at(0.5)
    assert x() == pytest.approx(50), "the value is back to the moment shown"
    f = Sequence().play(x.to(100), TracedPath(lambda: (x(), 50.0), fade=0.25), duration=1, ease="linear")
    assert [it for it in drawn(f, 0.75) if it.look["stroke"]][0].bbox()[0] == pytest.approx(50)


def test_transform_from_a_copy_crossfade_and_circumscribe():
    from splinx.transitions import Circumscribe, CrossFade
    a = lambda: sx.rect(0, 0, 10, 10, fill="#000000", stroke=None)
    b = lambda: sx.rect(0, 50, 10, 10, fill="#000000", stroke=None)
    q = Sequence().add(a).play(Transform(a, b, copy=True), duration=1, ease="linear").wait(1)
    ys = sorted(round(float(sg[:, 0, 1].mean())) for it in drawn(q, 0.5) for sg, _ in it.subs)
    assert ys[0] < 10 and 20 < ys[-1] < 40, "the original stays, the copy is half way"
    assert len(drawn(q, 1.5)) == 2, "both afterwards"
    c = Sequence().add(a).play(CrossFade(a, b), duration=1, ease="linear").wait(1)
    assert sorted(it.look["opacity"] for it in drawn(c, 0.25)) == pytest.approx([25, 75])
    assert [it.center()[1] for it in drawn(c, 1.5)] == [55]
    h = Sequence().add(a).play(Circumscribe(a, pad=2), duration=1, ease="linear").wait(1)
    box = [it for it in drawn(h, 0.55) if it.look["stroke"]]
    assert box and np.allclose(box[0].bbox(), (-2, -2, 12, 12), atol=0.01) and box[0].subs[0][1], "traced, closed"
    assert [it for it in drawn(h, 0.8) if it.look["stroke"]][0].look["opacity"] == pytest.approx(50)
    assert len(drawn(h, 1.5)) == 1, "nothing left behind"


def test_camera_moves_inside_composites_and_back_to_the_canvas():
    from splinx.transitions import CameraMove, Chain
    dot = lambda: sx.circle(30, 20, 2, fill="#000000", stroke=None)
    q = Sequence().add(dot)
    q.play(Chain(CameraMove(center=(30, 20), zoom=2), CameraMove(center="canvas", zoom=1)), duration=2,
           ease="linear").wait(1)
    q.prepare(100, 50)
    c, z, _ = q.camera_at(1.0)
    assert c == pytest.approx((30, 20)) and z == pytest.approx(2), "the first move done"
    assert drawn(q, 2.5)[0].center().tolist() == pytest.approx([30, 20]), "back to the plain view"
    with pytest.raises(ValueError):
        CameraMove(center="middle")


def test_tagged_operators_keep_their_spacing():
    from splinx.tex import render, strip_morphid
    plain = render(r"$a + 1 = 0$", 10)["width"]
    assert render(r"$a \morphid{t}{+ 1} = 0$", 10)["width"] == pytest.approx(plain, abs=0.01)
    assert strip_morphid(r"a \morphid{t}{+ 1}") == "a + 1" and strip_morphid(r"\morphid{t}{x}") == "{x}"


def test_fades_and_morphs_capture_values_as_they_are_when_they_run():
    """A drawing that reads a Value is captured as it is when the animation starts (FadeOut, the start of a
    Transform) or ends (FadeIn, the end of a Transform), not as it was when the sequence began, whether the
    sequence is prepared up front (as Anim does) or drawn straight away."""
    from splinx.transitions import Chain, FadeIn, FadeOut, Lagged, Together, Value, decimal
    for prepare in (True, False):
        n = Value(2.0)
        counter = lambda: decimal(n(), 0, 20, 12, digits=0)
        bar = lambda: sx.rect(0, 0, 10 * n(), 5, fill="#000000", stroke=None)
        wide = lambda: sx.rect(0, 0, 100, 5, fill="#000000", stroke=None)
        q = Sequence().add(counter, bar)
        q.play(n.to(9), duration=1)
        q.play(FadeOut(counter), Transform(bar, wide), duration=1, ease="linear")
        if prepare:
            q.prepare(200, 100)
        q.at(0.5)                                     # a frame before (lazy captures happen at the first draw)
        mid = drawn(q, 1.5)
        widths = sorted(round(float(it.bbox()[2] - it.bbox()[0]), 1) for it in mid)
        assert widths[-1] == pytest.approx(95, abs=0.5), "the bar morphs from its width at the start (90) to 100"
        digit = capture(lambda: decimal(9, 0, 20, 12, digits=0)).items[0].bbox()
        assert any(np.allclose(it.bbox(), digit, atol=0.2) for it in mid if it.look.get("opacity", 100) < 100), \
            "the counter fades out showing 9, not 2"

    # nested: a fade inside Chain / Lagged / Together sees the value its earlier siblings left
    m = Value(0.0)
    dot = lambda: sx.circle(100 * m(), 10, 2, fill="#000000", stroke=None)
    late = lambda: sx.circle(100 * m(), 30, 2, fill="#000000", stroke=None)
    q = Sequence().add(dot)
    q.play(Chain(m.to(0.5), FadeOut(dot), Together(m.to(1.0), Lagged(FadeIn(late)))), duration=3, ease="linear")
    q.prepare(200, 100)
    fading = [it for it in drawn(q, 1.5) if it.center()[1] < 20]
    assert len(fading) == 1 and fading[0].center()[0] == pytest.approx(50, abs=0.5), "out from where m left it"
    appearing = [it for it in drawn(q, 2.5) if it.center()[1] > 20]
    assert appearing and appearing[0].center()[0] == pytest.approx(100, abs=0.5), "in as it ends (m = 1)"


def test_transform_matching_tex_fades_the_rest_and_arcs_grow_with_the_distance():
    from splinx.transitions import TransformMatchingTex
    a = lambda: sx.tex(r"$a^2+b^2=c^2$", 20, 40, 20)  # noqa: E731
    b = lambda: sx.tex(r"$a^2=c^2-b^2$", 20, 40, 20)  # noqa: E731
    t = TransformMatchingTex(a, b)
    t.prepare()
    m = t._m
    assert not m.gone and not m.new, "b² changes side: its + turns into the - (the engine's matcher)"
    assert any(p.a.meta.get("index") == 2 and p.b.meta.get("index") == 5 for _, _, p in m.pairs)
    arcs = {round(float(np.hypot(*(p.cb - p.ca))), 1): p for _, _, p in m.pairs}
    near, far = min(arcs), max(arcs)
    nudge = arcs[near]
    assert not nudge.lift and min(it.bbox()[1] for it in nudge.at(0.5)) > min(nudge.a.bbox()[1], nudge.b.bbox()[1]) - 3, \
        "a nudge stays on the line"
    assert arcs[far].lift > 20, "the transposed term lifts clear of the line (1.3 sizes) and lands"
    top = min(it.bbox()[1] for it in arcs[far].at(0.5))
    assert top < min(arcs[far].a.bbox()[1], arcs[far].b.bbox()[1]) - 20, "half way it passes high over the rest"
    mid = m.items(0.5)
    k = len(m.gone)
    assert all(it.look["opacity"] < 100 for it in mid[:k]), "what fades is drawn beneath what flies"
    assert all(it.look.get("opacity", 100) == 100 for it in mid[k:k + len(m.pairs)])
    keyed = TransformMatchingTex(a, b, key_map={"+": "-"})
    keyed.prepare()
    assert not keyed._m.gone and not keyed._m.new, "the key map turns + into -"


def test_transform_matching_shapes_pairs_by_outline_not_order():
    from splinx.transitions import TransformMatchingShapes
    a = lambda: (sx.circle(20, 20, 10, fill="#1EAAF3", stroke=None), sx.rect(50, 10, 20, 20, fill="#6B67EE", stroke=None),  # noqa: E731
                 sx.poly([(90, 30), (100, 10), (110, 30)], closed=True, fill="#C9C6FF", stroke=None))
    b = lambda: (sx.rect(10, 60, 30, 30, fill="#6B67EE", stroke=None), sx.circle(120, 70, 15, fill="#1EAAF3", stroke=None))  # noqa: E731
    t = TransformMatchingShapes(a, b)
    t.prepare()
    m = t._m
    assert sorted((i, j) for j, i, _ in m.pairs) == [(0, 1), (1, 0)], "circle to circle, square to square"
    assert len(m.gone) == 1 and not m.new, "the triangle has no partner: it fades"
    plain = Morph(a, b, unmatched="fade")
    assert sorted((i, j) for j, i, _ in plain.pairs) == [(0, 0), (1, 1)], "Transform pairs in drawing order"
    for _, _, p in m.pairs:
        sa, sb, _ = p.subs[0]
        na = (sa - sa.mean((0, 1))) / np.abs(sa).max()
        nb = (sb - sb.mean((0, 1))) / np.abs(sb).max()
        assert np.allclose(na, nb, atol=0.05), "a shape keeps its outline while it flies"

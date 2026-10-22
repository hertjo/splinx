"""More animations: creation and its reverse, growth, rotation, indications (captured drawings, no engine)."""
import numpy as np
import pytest

from splinx import draw as sx
from splinx.morph import _lengths, capture
from splinx.transitions import Sequence


def drawn(q, s):
    return capture(lambda: q.at(s)).items


def length(items):
    return sum(_lengths(sg).sum() for it in items for sg, _ in it.subs)


def square():
    sx.rect(0, 0, 40, 40, fill="#0500b5", stroke="#000000")


def test_create_grows_every_outline_filled_and_stays():
    q = Sequence().play(sx.Create(square), duration=1, ease="linear").wait(1)
    half, = drawn(q, 0.5)
    assert length([half]) == pytest.approx(80, abs=0.5), "half the outline"
    assert half.look["fill"] == "#0500b5" and half.look["stroke"] == "#000000", "its own look, filled as it goes"
    assert length(drawn(q, 1.5)) == pytest.approx(160, abs=0.5), "whole, and still there"


def test_create_with_lag_goes_shape_after_shape():
    two = lambda: (sx.rect(0, 0, 10, 10), sx.rect(20, 0, 10, 10))  # noqa: E731
    q = Sequence().play(sx.Create(two, lag=1), duration=1, ease="linear")
    early = drawn(q, 0.25)
    assert len(early) == 1 and length(early) == pytest.approx(20, abs=0.5), "the second hasn't started"
    assert length(drawn(q, 0.75)) == pytest.approx(60, abs=0.5), "the first whole, the second half"


def test_uncreate_and_unwrite_run_backwards_and_leave_nothing():
    q = Sequence().add(square).play(sx.Uncreate(square), duration=1, ease="linear").wait(1)
    assert length(drawn(q, 0.25)) == pytest.approx(120, abs=0.5)
    assert drawn(q, 1.5) == [], "gone"
    q = Sequence().add(square).play(sx.Unwrite(square), duration=1, ease="linear").wait(1)
    fills = [it for it in drawn(q, 0.25) if it.look["fill"] == "#0500b5"]
    assert fills and 0 < fills[0].look["opacity"] < 100, "the fill fades first"
    assert drawn(q, 1.5) == []
    two = lambda: (sx.rect(0, 0, 10, 10, fill="#000000", stroke=None), sx.rect(20, 0, 10, 10, fill="#ff0000", stroke=None))  # noqa: E731
    q = Sequence().add(two).play(sx.Unwrite(two, lag=1), duration=1, ease="linear")
    left = [it.look["fill"] for it in drawn(q, 0.3) if it.look["fill"] and it.look.get("opacity", 100) == 100]
    assert left == ["#000000"], "the last shape goes first"


def box(items):
    b = np.array([it.bbox() for it in items])
    return b[:, 0].min(), b[:, 1].min(), b[:, 2].max(), b[:, 3].max()


def test_grow_from_centre_edges_points_and_the_start():
    sq = lambda: sx.rect(0, 0, 40, 20, fill="#0500b5", stroke=None)  # noqa: E731
    q = Sequence().play(sx.Grow(sq), duration=1, ease="linear").wait(1)
    half, = drawn(q, 0.5)
    assert half.look.get("opacity", 100) == 100 and np.allclose(box([half]), (10, 5, 30, 15))
    assert np.allclose(box(drawn(q, 1.5)), (0, 0, 40, 20)), "full size, and it stays"
    q = Sequence().play(sx.Grow(sq, about="left"), duration=1, ease="linear")
    assert np.allclose(box(drawn(q, 0.5)), (0, 5, 20, 15))
    q = Sequence().play(sx.Grow(sq, about="top right"), duration=1, ease="linear")
    assert np.allclose(box(drawn(q, 0.5)), (20, 0, 40, 10))
    q = Sequence().play(sx.Grow(sq, about=(0, 20)), duration=1, ease="linear")
    assert np.allclose(box(drawn(q, 0.25)), (0, 15, 10, 20))
    assert drawn(Sequence().play(sx.Grow(sq), duration=1, ease="linear"), 0) == []


def test_grow_arrow_from_its_tail():
    arrow = lambda: sx.arrow((100, 50), (20, 50))  # noqa: E731
    q = Sequence().play(sx.GrowArrow(arrow), duration=1, ease="linear")
    x0, _, x1, _ = box(drawn(q, 0.5))
    assert x1 == pytest.approx(100, abs=0.01) and x0 == pytest.approx(60, abs=0.5), "the tail stays put"


def test_spin_in_turns_into_place_and_shrink_leaves():
    bar = lambda: sx.rect(-20, -2, 40, 4, fill="#000000", stroke=None)  # noqa: E731
    q = Sequence().play(sx.SpinIn(bar, angle=90), duration=1, ease="linear")
    x0, y0, x1, y1 = box(drawn(q, 0.1))
    assert (y1 - y0) > (x1 - x0), "still turned most of a quarter"
    x0, y0, x1, y1 = box(drawn(q, 1))
    assert (x1 - x0) == pytest.approx(40) and (y1 - y0) == pytest.approx(4)
    q = Sequence().add(bar).play(sx.Shrink(bar), duration=1, ease="linear").wait(1)
    assert np.allclose(box(drawn(q, 0.5)), (-10, -1, 10, 1))
    assert drawn(q, 1.5) == []


def test_rotate_and_scale_stay_as_they_end():
    bar = lambda: sx.rect(0, 0, 40, 4, fill="#000000", stroke=None)  # noqa: E731
    q = Sequence().add(bar).play(sx.Rotate(bar, 90), duration=1, ease="linear").wait(1)
    q.play(sx.Scale(bar, 2), duration=1, ease="linear")
    x0, y0, x1, y1 = box(drawn(q, 1.5))
    assert (x1 - x0, y1 - y0) == pytest.approx((4, 40), abs=0.02) and ((x0 + x1) / 2, (y0 + y1) / 2) == pytest.approx((20, 2))
    x0, y0, x1, y1 = box(drawn(q, 3))
    assert (x1 - x0, y1 - y0) == pytest.approx((8, 80), abs=0.02), "scaled from where Rotate left it"
    # Clockwise on the page (y down): a quarter turn about the left end swings the right end downwards.
    q = Sequence().add(bar).play(sx.Rotate(bar, 90, about="left"), duration=1, ease="linear")
    x0, y0, x1, y1 = box(drawn(q, 1))
    assert y1 == pytest.approx(42, abs=0.05) and x0 == pytest.approx(-2, abs=0.05)
    # A whole turn comes back.
    q = Sequence().add(bar).play(sx.Rotate(bar, 360, ease="linear"), duration=1)
    assert np.allclose(box(drawn(q, 1)), (0, 0, 40, 4), atol=0.02)


def test_passing_flash_runs_along_the_outline_and_leaves_it():
    q = Sequence().add(square).play(sx.PassingFlash(square, color="#ff0000", length=0.25), duration=1, ease="linear")
    items = drawn(q, 0.5)
    flash = [it for it in items if it.look["stroke"] == "#ff0000"]
    assert flash and length(flash) == pytest.approx(40, abs=0.5), "a quarter of the 160 pt outline"
    assert [it.look["fill"] for it in drawn(q, 1)] == ["#0500b5"], "only the square afterwards"


def test_wiggle_returns_to_where_it_was():
    q = Sequence().add(square).play(sx.Wiggle(square), duration=1, ease="linear")
    mid = box(drawn(q, 0.4))
    assert not np.allclose(mid, (0, 0, 40, 40), atol=0.5), "moving"
    assert np.allclose(box(drawn(q, 1)), (0, 0, 40, 40), atol=0.01)


def test_flash_broadcast_and_focus_draw_around_a_point_then_vanish():
    for anim in (sx.Flash((50, 50), n=8, radius=20), sx.Broadcast((50, 50), n=3, radius=30), sx.FocusOn(square)):
        q = Sequence().play(anim, duration=1, ease="linear").wait(1)
        mid = drawn(q, 0.5)
        assert mid, type(anim).__name__
        cx, cy = (np.array(box(mid)[:2]) + box(mid)[2:]) / 2
        target = (20, 20) if isinstance(anim, sx.FocusOn) else (50, 50)
        assert (cx, cy) == pytest.approx(target, abs=0.5), type(anim).__name__
        assert drawn(q, 1.5) == [], f"{type(anim).__name__} leaves nothing"
    rays = drawn(Sequence().play(sx.Flash((0, 0), n=8, radius=20), duration=1, ease="linear"), 0.5)
    assert sum(len(it.subs) for it in rays) == 8


def test_circumscribe_can_trace_an_ellipse():
    q = Sequence().add(square).play(sx.Circumscribe(square, shape="circle", pad=0), duration=1, ease="linear")
    ring = [it for it in drawn(q, 0.56) if it.look["fill"] is None]
    x0, y0, x1, y1 = box(ring)
    assert (x1 - x0) == pytest.approx(40 * 2 ** 0.5, abs=0.5)
    with pytest.raises(ValueError, match="shape"):
        sx.Circumscribe(square, shape="star")


def centre(items):
    x0, y0, x1, y1 = box(items)
    return np.array([(x0 + x1) / 2, (y0 + y1) / 2])


def test_swap_and_cycle_trade_places_on_arcs():
    a = lambda: sx.rect(0, 0, 10, 10, fill="#ff0000", stroke=None)  # noqa: E731
    b = lambda: sx.rect(100, 0, 10, 10, fill="#0000ff", stroke=None)  # noqa: E731
    c = lambda: sx.rect(50, 80, 10, 10, fill="#00ff00", stroke=None)  # noqa: E731
    q = Sequence().add(a, b).play(sx.Swap(a, b), duration=1, ease="linear").wait(1)
    by = lambda q, s, col: [it for it in drawn(q, s) if it.look["fill"] == col]  # noqa: E731
    assert np.allclose(centre(by(q, 1.5, "#ff0000")), [105, 5]) and np.allclose(centre(by(q, 1.5, "#0000ff")), [5, 5])
    assert abs(centre(by(q, 0.5, "#ff0000"))[1] - 5) > 10, "on an arc, not straight across"
    q = Sequence().add(a, b, c).play(sx.Cycle(a, b, c), duration=1, ease="linear")
    assert np.allclose(centre(by(q, 1, "#0000ff")), [55, 85]) and np.allclose(centre(by(q, 1, "#00ff00")), [5, 5])
    with pytest.raises(ValueError):
        sx.Cycle(a)


def test_change_speed_reshapes_progress_but_keeps_the_ends():
    x = sx.Value(0.0)
    slow_middle = sx.ChangeSpeed(x.to(1), {0: 1, 0.4: 0.1, 0.6: 0.1, 1: 1})
    q = Sequence().play(slow_middle, duration=1, ease="linear")
    vals = []
    for s in (0.25, 0.5, 0.75, 1.0):
        q.at(s)
        vals.append(x())
    assert vals[-1] == pytest.approx(1)
    assert vals[1] == pytest.approx(0.5, abs=1e-6), "symmetric profile: half way at the middle"
    assert vals[2] - vals[1] < vals[0], "slow through the middle"
    with pytest.raises(ValueError):
        sx.ChangeSpeed(x.to(1), {0: 0, 1: 0})


def test_type_shows_glyphs_one_at_a_time_with_a_caret():
    word = lambda: [sx.rect(12 * k, 0, 10, 10, fill="#000000", stroke=None) for k in range(4)]  # noqa: E731
    q = Sequence().play(sx.Type(word), duration=1).wait(1)
    mid = drawn(q, 0.5)
    assert sum(len(it.subs) for it in mid) == 3, "two glyphs and the caret"
    assert sum(len(it.subs) for it in drawn(q, 1.5)) == 4, "all of it, no caret"


def test_type_keeps_a_panel_and_puts_a_line_high_caret_on_the_line_typed():
    from splinx.codeblock import THEME
    src = "x = 1\ny = 22\nz = 333\n"
    block = lambda: sx.code(src, 0, 0, 10)  # noqa: E731
    q = Sequence().play(sx.Type(block), duration=1).wait(1)
    first = drawn(q, 0.01)
    assert first and first[0].look["fill"] == THEME["panel"], "the panel is there from the start"
    mid = drawn(q, 0.6)
    panel = mid[0].bbox()
    caret = [it for it in mid if it.look.get("opacity", 100) == 100 and it.look["fill"] != THEME["panel"]][-1]
    cx0, cy0, cx1, cy1 = caret.bbox()
    assert (cy1 - cy0) < 0.4 * (panel[3] - panel[1]), "a caret one line high, not the whole block"
    assert caret.look["fill"] != THEME["panel"]
    band = [it for it in mid if it.look.get("opacity") == 7]
    assert len(band) == 1 and band[0].bbox()[2] - band[0].bbox()[0] == pytest.approx(panel[2] - panel[0], abs=0.01), \
        "a faint full-width band on the line"
    end = drawn(q, 1.5)
    assert not [it for it in end if it.look.get("opacity") == 7], "no band or caret afterwards"
    # the band moves down line by line
    ys = [[it for it in drawn(q, s) if it.look.get("opacity") == 7][0].bbox()[1] for s in (0.2, 0.5, 0.9)]
    assert ys[0] < ys[1] < ys[2]


def test_inset_magnifies_and_cuts_the_region():
    from splinx.inset import clip_polygon
    sq = np.array([[0, 0], [10, 0], [10, 10], [0, 10]], float)
    assert np.allclose(sorted(map(tuple, clip_polygon(sq, 5, -5, 20, 5))), sorted([(5, 0), (10, 0), (10, 5), (5, 5)]))
    assert len(clip_polygon(sq, 20, 20, 30, 30)) == 0
    q = Sequence()
    q.add(lambda: sx.circle(50, 50, 10, fill="#ff0000", stroke=None))
    ins = q.inset((40, 40, 60, 60), (100, 0, 80, 80), lines=False)
    q.wait(1)
    items = drawn(q, 0.5)
    red = [it for it in items if it.look["fill"] == "#ff0000"]
    assert len(red) == 2, "the dot, and its enlarged copy"
    x0, y0, x1, y1 = red[1].bbox()
    assert (x1 - x0) == pytest.approx(80, abs=1) and x0 == pytest.approx(100, abs=1), "4× into the window"
    q.remove(ins).wait(1)
    assert len([it for it in drawn(q, 1.5) if it.look["fill"] == "#ff0000"]) == 1, "removed"


def test_underline_cross_backdrop_and_blink():
    t = (10, 10, 50, 20)
    line, = capture(lambda: sx.underline(t, gap=2, over=0)).items
    assert np.allclose(line.bbox(), (10, 22, 50, 22))
    x, = capture(lambda: sx.cross(t, pad=0)).items
    assert len(x.subs) == 2 and np.allclose(x.bbox(), t)
    b, = capture(lambda: sx.backdrop(t, pad=1)).items
    assert np.allclose(b.bbox(), (9, 9, 51, 21)) and b.look["opacity"] == 85
    q = Sequence().add(square).play(sx.Blink(square, n=1), duration=1, ease="linear").wait(1)
    assert drawn(q, 0.5) == [], "fully faded at the middle"
    assert drawn(q, 0.25)[0].look["opacity"] == pytest.approx(50)
    assert drawn(q, 1.5)[0].look.get("opacity", 100) == 100


def test_complex_plane_labels_its_axes():
    P = sx.Plot(0, 0, 200, 200, (-2, 2), (-2, 2))
    items = capture(lambda: P.complex_plane()).items
    assert len(items) > 2, "grid, axes and labels"


def test_inset_animates_its_region_zoom_and_window_and_grows_out_of_the_region():
    q = Sequence()
    q.add(lambda: sx.circle(50, 50, 10, fill="#1EAAF3", stroke=None))
    q.add(lambda: sx.circle(150, 50, 10, fill="#6B67EE", stroke=None))
    z = q.inset((40, 40, 60, 60), (200, 0, 80, 80), lines=False, shown=False)
    q.wait(1)
    assert len([it for it in drawn(q, 0.5) if it.look["fill"] == "#1EAAF3"]) == 1, "hidden until shown"
    q.play(z.show(), duration=1, ease="linear")
    half = [it for it in drawn(q, 1.5) if it.look["fill"] == "#1EAAF3"]
    assert len(half) == 2 and half[1].bbox()[2] - half[1].bbox()[0] == pytest.approx(50, abs=1), \
        "half grown: 2.5× between the region and the window"
    q.play(z.move((150, 50)), duration=1, ease="linear")
    end = [it for it in drawn(q, 2.9999) if it.look["fill"] == "#6B67EE"]
    assert len(end) == 2 and end[1].bbox()[0] == pytest.approx(200, abs=1.5), "the region followed to the other dot"
    q.play(z.zoom(8), duration=1, ease="linear")
    big = [it for it in drawn(q, 3.9999) if it.look["fill"] == "#6B67EE"][1]
    assert big.bbox()[2] - big.bbox()[0] == pytest.approx(80, abs=1), "8×: the dot is cut to the window"
    q.play(z.window_to((0, 100, 40, 40)), duration=1)
    moved = [it for it in drawn(q, 4.9999) if it.look["fill"] == "#6B67EE"][1]
    assert moved.bbox()[1] == pytest.approx(100, abs=1)
    assert [it for it in drawn(q, 0.5) if it.look["fill"] == "#1EAAF3"], "earlier moments unchanged"


def test_inset_redraws_whole_shapes_exactly_and_skips_the_rest():
    from splinx.inset import Inset, _connectors
    from splinx.morph import capture as cap
    d = cap(lambda: (sx.circle(50, 50, 5, fill="#1EAAF3", stroke=None), sx.circle(300, 300, 5, fill="#6B67EE")))
    z = Inset((40, 40, 60, 60), (100, 0, 80, 80), lines=False)
    out = cap(lambda: z.draw(d.items)).items
    blue = [it for it in out if it.look["fill"] == "#1EAAF3"]
    assert len(blue) == 1 and len(blue[0].subs[0][0]) == len(d.items[0].subs[0][0]), "curves kept, not sampled"
    assert not [it for it in out if it.look["fill"] == "#6B67EE"], "outside the region: skipped"
    assert out[1].look["fill"] == "#08072A" and z.color == "#1EAAF3", "dark defaults"
    assert len(_connectors((40, 40, 60, 60), (100, 0, 180, 80))) == 2, "two lines, clear of both boxes"
    follow = Inset(lambda: (0, 0, 10, 10), (100, 0, 50, 50))
    assert follow.region == (0, 0, 10, 10) and follow.matrix()[0] == 5

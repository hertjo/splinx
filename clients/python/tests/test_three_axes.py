"""3D axes (ThreeDAxes): ticks and numbers from the ranges, billboards that thin out instead of piling up, hidden
behind surfaces, nothing for an axis seen end-on, grid planes."""
import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx


@pytest.fixture(autouse=True)
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def texts():
    return [it.label for it in sx._check.items() if it.kind == "text"]


def test_three_d_axes_takes_its_box_aspect_and_steps_from_the_ranges():
    S = sx.ThreeDAxes(300, 200, x_range=(-4, 4, 2), y_range=(-2, 2, 1), z_range=(0, 2, 0.5))
    assert S.box == [(-4.0, 4.0), (-2.0, 2.0), (0.0, 2.0)]
    assert np.allclose(S.aspect, [1, 0.5, 0.25]), "one unit as long on every axis"
    assert S.steps == (2.0, 1.0, 0.5)


def test_numbers_names_and_ticks_at_the_steps(engine):
    def draw():
        S = sx.ThreeDAxes(400, 300, x_range=(-3, 3, 1), y_range=(-3, 3, 1), z_range=(-2, 2, 1), az=-60, el=25)
        n = S.axes()
        got = texts()
        for name in ("$x$", "$y$", "$z$"):
            assert name in got
        assert "$0$" not in got, "the origin's number is left out"
        assert "$3$" not in got, "no number under a tip"
        nums = [t for t in got if t not in ("$x$", "$y$", "$z$")]
        assert {"$-3$", "$-2$", "$-1$", "$1$", "$2$"} <= set(nums)
        assert 10 <= len(nums) <= 14 and n >= len(got) + 3, "lines, ticks and tips besides the labels"
        assert [m for m in sx.check() if not m.startswith("tiny")] == []

    sx.single("axes", 400, 300, draw)


def test_crowded_views_thin_out_and_never_overlap(engine):
    def draw():
        for k, az in enumerate(range(-180, 180, 30)):
            S = sx.ThreeDAxes(160, 130, az=az, el=25, ox=160 * (k % 6), oy=130 * (k // 6))
            S.axes()
        issues = [m for m in sx.check() if not m.startswith("tiny")]
        assert not [m for m in issues if m.startswith("overlap")], issues
        assert not [m for m in issues if m.startswith("crossed") and "$x$" not in m and "$y$" not in m], issues

    sx.single("crowded", 960, 260, draw)


def test_an_axis_seen_end_on_gets_no_ticks_numbers_or_name(engine):
    def draw():
        S = sx.ThreeDAxes(300, 240, az=-90, el=0)  # looking along +y
        S.axes()
        got = texts()
        assert "$y$" not in got and "$x$" in got and "$z$" in got
        assert len([t for t in got if t not in ("$x$", "$z$")]) <= 9, "only x and z numbers"

    sx.single("endon3", 300, 240, draw)


def test_numbers_behind_a_surface_are_left_out(engine):
    def draw():
        S = sx.ThreeDAxes(300, 240, x_range=(-3, 3, 1), y_range=(-3, 3, 1), z_range=(-2, 2, 1), az=-60, el=30)
        S.place()
        S.axes()
        free = len(texts())
        sx._check.begin(300, 240)
        S = sx.ThreeDAxes(300, 240, x_range=(-3, 3, 1), y_range=(-3, 3, 1), z_range=(-2, 2, 1), az=-60, el=30)
        S.sphere((0, 0, 0), 2.6, n=24)  # swallows most of the axes
        S.place()
        S.axes()
        assert len(texts()) < free - 4

    sx.single("hidden", 300, 240, draw)


def test_planes_and_their_levels(engine):
    def draw():
        S = sx.ThreeDAxes(300, 240)
        d = sx.capture(lambda: S.axes(planes="xy", numbers=False, labels=None, tips=False, tick=0))
        assert len(d.items) == 2, "the grid and the axis lines"
        grid = d.items[0]
        assert len(grid.subs) == 14, "7 lines each way at the ticks -3..3"
        ys = np.concatenate([np.asarray(sc)[:, :, 1].ravel() for sc, _ in grid.subs])
        d2 = sx.capture(lambda: S.axes(planes={"xy": -2}, numbers=False, labels=None, tips=False, tick=0))
        ys2 = np.concatenate([np.asarray(sc)[:, :, 1].ravel() for sc, _ in d2.items[0].subs])
        assert ys2.mean() > ys.mean() + 5, "the plane at z = -2 sits lower on the page"
        with pytest.raises(ValueError):
            S.axes(planes="xx")

    sx.single("planes", 300, 240, draw)


def test_explicit_ticks_and_formats(engine):
    def draw():
        S = sx.ThreeDAxes(400, 300)
        S.axes(ticks={"x": [-2, 2], "y": [], "z": [1]}, fmt=lambda v: rf"${v:+g}$", labels=None)
        assert sorted(texts()) == ["$+1$", "$+2$", "$-2$"]

    sx.single("ticks", 400, 300, draw)


def test_a_plain_label_function_is_used_for_numbers(engine):
    seen = []

    def label(s, x, y, size, col):
        seen.append((s, round(size, 1)))
    label.measure = lambda s, size: (0.55 * size * len(s), size)

    def draw():
        S = sx.ThreeDAxes(400, 300)
        S.axes(text=label, fmt=lambda v: f"{v:g}", labels=("x", "y", "z"))
        assert ("x", 7.5) in seen and any(s == "-1" for s, _ in seen)

    sx.single("plain", 400, 300, draw)

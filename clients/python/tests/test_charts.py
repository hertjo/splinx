"""Chart helpers: nice ticks, bars with value labels, quiver, vector heat maps, colour bars, broken axes."""
import numpy as np
import pytest

from jonzier import Session
from jonzier import draw as jz


@pytest.fixture(autouse=True)
def engine(tmp_path):
    jz.use(Session())
    jz.OUT = str(tmp_path)
    yield tmp_path
    jz.session().close()
    jz._S = None


def texts():
    return [it for it in jz._check.items() if it.kind == "text"]


def run(draw, W=300, H=200):
    out = {}

    def body():
        out["r"] = draw()
        out["texts"] = texts()
        out["check"] = jz.check()

    jz.single("c", W, H, body)
    return out


@pytest.mark.parametrize("a, b, want", [
    (0, 10, [0, 2, 4, 6, 8, 10]),
    (0, 1, [0, 0.2, 0.4, 0.6, 0.8, 1.0]),
    (-1, 1, [-1, -0.5, 0, 0.5, 1]),
    (0, 0.1, [0, 0.02, 0.04, 0.06, 0.08, 0.1]),
    (3, 97, [20, 40, 60, 80]),
])
def test_nice_ticks(a, b, want):
    got = jz.nice_ticks(a, b)
    assert np.allclose([v for v, _ in got], want)
    assert all(lab.startswith("$") for _, lab in got)


def test_nice_tick_labels():
    assert [lab for _, lab in jz.nice_ticks(0, 0.1)][:2] == ["$0.00$", "$0.02$"]
    assert [lab for _, lab in jz.nice_ticks(0, 10, 4)] == ["$0.0$", "$2.5$", "$5.0$", "$7.5$", "$10.0$"]
    assert [lab for _, lab in jz.nice_ticks(-1, 1)][2] == "$0.0$", "no -0"
    assert jz.nice_ticks(1, 1) == [] and jz.nice_ticks(0, float("nan")) == []
    assert jz.nice_ticks(0, 4, fmt="{:.0f}%")[1][1] == "$1%$"


def test_bars_label_above_below_and_inside():
    def draw():
        P = jz.Plot(20, 20, 260, 160, (-0.5, 3.5), (-5, 10))
        P.bars(range(4), [4, -3, 9.95, 20])
    r = run(draw)
    labels = {it.label: it.box for it in r["texts"]}
    P = jz.Plot(20, 20, 260, 160, (-0.5, 3.5), (-5, 10))
    assert labels["$4$"][3] <= P.Y(4), "above a positive bar"
    assert labels["$-3$"][1] >= P.Y(-3), "below a negative bar"
    assert labels["$9.95$"][1] >= P.Y(9.95), "inside when there's no room above"
    assert "$20$" not in labels, "a value outside the window has no label"
    assert r["check"] == []


def test_grouped_bars_sit_side_by_side():
    def draw():
        P = jz.Plot(20, 20, 260, 160, (-0.5, 1.5), (0, 10))
        P.bars([0, 1], [3, 4], group=(0, 2), labels=False)
        P.bars([0, 1], [5, 6], group=(1, 2), labels=False)
    run(draw)
    boxes = sorted(it.box for it in jz._check.items() if it.kind == "shape")
    assert len(boxes) == 4
    for a, b in zip(boxes, boxes[1:]):
        assert a[2] <= b[0] + 1e-6, "no overlap"


def test_quiver_scale_and_two_calls():
    def draw():
        P = jz.Plot(0, 0, 200, 200, (0, 10), (0, 10))
        X, Y = np.meshgrid(np.arange(0.5, 10, 1.0), np.arange(0.5, 10, 1.0))
        before = len(jz.session()._queue)
        s = P.quiver(X, Y, np.ones_like(X), np.zeros_like(X))
        return s, len(jz.session()._queue) - before
    r = run(draw)
    scale, calls = r["r"]
    # 100 arrows in 200×200 pt: spacing 20 pt, longest arrow 18 pt for a vector of length 1 (= 20 pt of data)
    assert abs(scale * 20 - 18) < 1e-9 and calls == 2


def test_cells_colours(engine):
    seen = []

    def draw():
        P = jz.Plot(0, 0, 100, 50, (0, 2), (0, 1))
        P.cells([[0.0, 10.0]], 0, 10, fmt="{:.0f}")
        seen.extend(p.params["params"]["appearance"]["fill"] for p in jz.session()._queue)
    jz.single("cells", 100, 50, draw)
    assert seen[0] == "#FFFFFF" and seen[1] == "#1F1F1F", "light cell, dark label"
    assert seen[2] == "#7A2E00" and seen[3] == "#FFFFFF", "dark cell, white label"


def test_colorbar_vertical_and_horizontal():
    def draw():
        jz.colorbar(20, 20, 8, 120, 0, 1, label="$v$")
        jz.colorbar(80, 20, 150, 8, -1, 1, stops=jz.DIV)
    r = run(draw)
    labels = [it.label for it in r["texts"]]
    assert "$v$" in labels and "$1.0$" in labels and "$-1.0$" in labels
    assert r["check"] == []


def test_broken_axis_parts_and_drawing():
    B = jz.Broken(20, 20, 200, 160, (-0.5, 3.5), [(0, 10), (90, 110)], gap=6, ratios=[2, 1])
    lo, hi = B.parts
    assert abs(lo.h - 2 * hi.h) < 1e-9 and abs((lo.y0 - (hi.y0 + hi.h)) - 6) < 1e-9
    assert abs(lo.y0 + lo.h - 180) < 1e-9 and abs(hi.y0 - 20) < 1e-9
    with pytest.raises(ValueError):
        jz.Broken(0, 0, 10, 10, (0, 1), [(0, 1)])
    with pytest.raises(AttributeError):
        B.nonsense

    def draw():
        B.frame(xt=[(k, f"${k}$") for k in range(4)], yl="count")
        B.bars(range(4), [4, 8.5, 102, 6])
        B.text("peak", 2, 105, anchor="left", dx=20)
    r = run(draw, 260, 200)
    labels = [it.label for it in r["texts"]]
    assert labels.count("$102$") == 1 and "peak" in labels
    assert "$90$" not in labels and "$10$" not in labels, "no tick labels crowding the cut"
    assert r["check"] == []


def test_auto_ticks_in_frame():
    def draw():
        jz.Plot(30, 20, 200, 140, (0, 1), (0, 100)).frame(xt="auto", yt="auto")
    labels = [it.label for it in run(draw)["texts"]]
    assert "$0.4$" in labels and "$100$" in labels

"""Plots of large data: a million-point scatter as one image, a dense line thinned to what shows."""
import numpy as np

from splinx import Session
from splinx import draw as sx
from splinx.draw import _decimate_columns, _splat_dots


def test_thinning_keeps_each_columns_first_last_lowest_and_highest_point():
    x = np.linspace(0, 10, 100_000)
    y = np.sin(x * 40) + np.where(np.arange(x.size) == 51_234, 5.0, 0.0)   # one spike
    P = np.c_[x, y]
    T = _decimate_columns(P, 0.0, 8.0)
    assert len(T) < len(P) // 10
    assert T[0].tolist() == P[0].tolist() and T[-1].tolist() == P[-1].tolist()
    assert np.isclose(T[:, 1].max(), 5.0 + np.sin(x[51_234] * 40)), "the spike is kept"
    assert np.all(np.diff(T[:, 0]) >= 0), "in order"
    # each pixel column keeps its range
    cols = np.floor(P[:, 0] * 8).astype(int)
    tcols = np.floor(T[:, 0] * 8).astype(int)
    for c in (0, 17, 79):
        assert np.isclose(T[tcols == c, 1].min(), P[cols == c, 1].min())
        assert np.isclose(T[tcols == c, 1].max(), P[cols == c, 1].max())
    # a curve that turns back (x not increasing) is left alone
    t = np.linspace(0, 6.28, 5000)
    C = np.c_[np.cos(t), np.sin(t)]
    assert len(_decimate_columns(C, 0.0, 8.0)) == len(C)


def test_dots_splat_into_ink_that_builds_up():
    # one dot: opaque in its middle, nothing far away
    img = _splat_dots(np.array([[10.0, 10.0]]), 1.0, "#3B5BDB", 4.0, None, (0, 0, 20, 20))
    assert img.shape == (80, 80, 4) and img[40, 40, 3] == 255 and img[5, 5, 3] == 0
    assert img[40, 40, :3].tolist() == [0x3B, 0x5B, 0xDB]
    # translucent dots: two on top of each other are darker than one
    one = _splat_dots(np.array([[10.0, 10.0]]), 1.0, "#000000", 4.0, 30, (0, 0, 20, 20))[40, 40, 3]
    two = _splat_dots(np.array([[10.0, 10.0], [10.0, 10.0]]), 1.0, "#000000", 4.0, 30, (0, 0, 20, 20))[40, 40, 3]
    assert 0 < one < two < 255


def test_a_million_point_scatter_is_one_image_and_a_small_one_stays_vector():
    rng = np.random.default_rng(1)
    with Session() as s:
        s.call("engine.execute", {"command": "file.new", "params": {"width": 400, "height": 300}})
        sx.use(s)
        P = sx.Plot(20, 20, 360, 260, (-4, 4), (-4, 4))
        P.dots(rng.normal(size=1_000_000), rng.normal(size=1_000_000), r=0.5)
        P.dots(rng.normal(size=100), rng.normal(size=100), r=1.5, col="#E5484D")
        s.flush()
        s.call("engine.execute", {"command": "select.all", "params": {}})
        import base64
        r = s.call("engine.execute", {"command": "document.export", "params": {"format": "svg"}})
        doc = r.get("text") or base64.b64decode(r["dataBase64"]).decode()
        assert doc.count("<image") == 1, "the million points: one image"
        assert doc.count("<path") >= 1, "the hundred: vector"

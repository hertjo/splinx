"""Objects on Path from Python (sx.markers_along, sx.attach_to_path, sx.path_info) against a headless engine."""
import pytest

from splinx import Session
from splinx import draw as sx


@pytest.fixture
def fresh(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def test_markers_sit_at_equal_arc_lengths_and_follow_the_path(fresh):
    def draw():
        line = sx.line(100, 200, 400, 200, stroke="#000000")
        g = sx.markers_along(line, n=4, shape="dot", size=6)
        info = sx.path_info(g)
        assert info["length"] == pytest.approx(300)
        assert [m["at"] for m in info["members"]] == pytest.approx([0, 100, 200, 300])
        placed = sx.markers_along(line, positions=[0.25, 0.75], fractions=True, shape="arrow")
        assert [m["at"] for m in sx.path_info(placed)["members"]] == pytest.approx([75, 225])
        assert all(m["own"] for m in sx.path_info(placed)["members"])

    sx.single("markers", 500, 300, draw)
    assert (fresh / "markers.pdf").read_bytes().startswith(b"%PDF")


def test_attach_needs_a_path_with_length_and_rejects_unknown_shapes(fresh):
    def draw():
        dot = sx.rect(0, 0, 0, 0)
        box = sx.rect(10, 10, 10, 10)
        with pytest.raises(Exception):
            sx.attach_to_path(dot, [box]).result
        with pytest.raises(Exception):
            sx.markers_along(box, n=2, shape="star")

    sx.single("bad", 200, 200, draw)

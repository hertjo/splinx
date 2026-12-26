"""Detail views from a script (sx.detail): frames the app draws from a 3D object, linked to it."""
import pytest

from splinx import Session
from splinx import draw as sx


@pytest.fixture
def s():
    with Session() as s:
        s.ex("file.new", width=600, height=400)
        sx.use(s)
        yield s


def link(s, d):
    return next(x for x in s.ex("threeD.links") if x["id"] == d.id)


def test_a_detail_is_linked_to_its_solid_and_follows_it(s):
    solid = sx.inflate(sx.circle(150, 200, 90, fill="#3b5bdb"), depth=60, turn=(0, 0, 0))
    d = solid.detail(at=(170, 180), rect=(320, 60, 160, 160), zoom=5)
    s.flush()
    was = link(s, d)
    assert (was["source"], was["state"], was["anchored"], was["zoom"]) == (solid.id, "live", True, 5)
    assert was["region"] == pytest.approx([170, 180], abs=0.01)
    solid.turn(0, 25, 0)
    s.flush()
    now = link(s, d)
    assert abs(now["region"][0] - was["region"][0]) > 5, "pinned to the surface: the region turned with it"


def test_look_at_zoom_and_unlink(s):
    solid = sx.extrude(sx.rect(60, 60, 200, 200, fill="#e64980"), depth=30, turn=(0, 0, 0))
    d = sx.detail(solid, at=(100, 100), zoom=4, shape="circle", look="shaded", anchor=False)
    d.look_at(200, 150, zoom=8)
    s.flush()
    now = link(s, d)
    assert now["region"] == pytest.approx([200, 150], abs=1e-6)
    assert (now["zoom"], now["anchored"]) == (8, False)
    d.unlink()
    s.flush()
    assert link(s, d)["state"] == "cut"


def test_wrong_options_are_refused_before_they_are_sent():
    with pytest.raises(ValueError, match="mesh, shaded"):
        sx.detail(1, look="wire")
    with pytest.raises(ValueError, match="circle"):
        sx.detail(1, shape="star")

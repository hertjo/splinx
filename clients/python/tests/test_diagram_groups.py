"""Groups (clipped or not), images, rotation and Penrose's arrowhead styles in diagrams."""
import os

import numpy as np
import pytest

from splinx import draw as sx
from splinx.anim.morphs import capture
from splinx.diagram.shapes import _clip_polyline

HERE = os.path.join(os.path.dirname(__file__), "..", "examples", "diagram", "trios")


def test_polylines_are_cut_at_the_clip():
    square = np.array([[0, 0], [10, 0], [10, 10], [0, 10]], float)
    pieces = _clip_polyline(np.array([[-5, 5], [15, 5]], float), square)
    assert len(pieces) == 1
    assert pieces[0][0] == pytest.approx([0, 5], abs=1e-4) and pieces[0][-1] == pytest.approx([10, 5], abs=1e-4)
    zig = np.array([[-5, 2], [5, 2], [5, 15], [8, 15], [8, 2], [20, 2]], float)
    assert len(_clip_polyline(zig, square)) == 2, "out and back in: two pieces"


def test_a_group_draws_its_members_once_and_clipped():
    D = sx.Penrose(300, 200, seed=1)
    region = D.circle(center=(150, 100), r=40)
    line = D.line(start=(20, 100), end=(280, 100), stroke="#FF0000")
    disk = D.circle(center=(190, 100), r=30, fill="#00FF00")
    D.group([line, disk], clip=region)
    D.solve()
    d = capture(D.draw)
    xs = np.concatenate([np.asarray(sc[0] if isinstance(sc, tuple) else sc, float).reshape(-1, 2)
                         for it in d.items for sc in it.subs])
    assert xs[:, 0].min() >= 110 - 1 and xs[:, 0].max() <= 190 + 1, "nothing drawn outside the clip circle"
    assert len(d.items) >= 2, "the line's inside piece and the disk's lens"


def test_style_groups_clip_and_list_members():
    sty = """canvas { width = 300  height = 200 }
forall T t {
  t.a = Circle { center: (0, 0)  r: 30 }
  t.b = Line { start: (-140, 0)  end: (140, 0) }
  t.m = Rectangle { center: (0, 0)  width: 80  height: 80 }
  t.g = Group { shapes: [t.a, t.b]  clipPath: clip(t.m) }
}
"""
    D = sx.penrose("type T\n", "T x\n", sty, solve=False)
    names = [s.name for s in D.shapes]
    g = D.shapes[names.index("x.g")]
    assert [m.name for m in g.members()] == ["x.a", "x.b"] and g.style["clip"].name == "x.m"
    assert names.index("x.g") == names.index("x.a") - 1, "the group is drawn where its first member was"
    for n in ("x.a", "x.b", "x.m"):
        assert D.shapes[names.index(n)].style["_member"]


def test_images_and_rotation(tmp_path):
    from PIL import Image as PIL
    PIL.new("RGBA", (4, 4), (255, 0, 0, 255)).save(tmp_path / "red.png")
    sty = """canvas { width = 300  height = 200 }
forall T t {
  t.pic = Image { href: "red.png"  center: (0, 0)  width: 40  height: 20 }
  t.box = Rectangle { center: (0, 0)  width: 100  height: 20  rotation: 90 }
}
"""
    D = sx.penrose("type T\n", "T x\n", sty, solve=False, base=str(tmp_path))
    pic, box = D.shapes
    assert pic.style["href"] == str(tmp_path / "red.png")
    b = box.bbox_v().value
    assert b[2] - b[0] == pytest.approx(20, abs=1e-6) and b[3] - b[1] == pytest.approx(100, abs=1e-6), "turned"
    c = box.num("center")
    assert float(box.sdf_v(c + [0, 45]).value) < 0 < float(box.sdf_v(c + [45, 0]).value)
    D.draw()


@pytest.mark.parametrize("head,tip", [("straight", "triangle"), ("concave", "stealth"), ("perp", "bar"),
                                      ("line", "line"), ("doubleLine", "doubleLine"), ("loop", "loop")])
def test_arrowhead_styles(head, tip):
    sty = f"""canvas {{ width = 300  height = 200 }}
forall T t {{ t.a = Line {{ start: (-100, 0)  end: (100, 0)  endArrowhead: "{head}" }} }}
"""
    D = sx.penrose("type T\n", "T x\n", sty, solve=False)
    assert D.shapes[0].style["tip"] == tip
    capture(D.draw)


def test_stokes_trio():
    d, s, st = (open(os.path.join(HERE, "stokes" + e)).read() for e in (".domain", ".substance", ".style"))
    D = sx.penrose(d, s, st, seed=1)
    sh = {x.name: x for x in D.shapes}
    grid = sh["Omega.grid"]
    assert len(grid.members()) == 35 and grid.style["clip"].name == "Omega.mask"
    q = sh["Omega.edge"].points().value
    n0 = sh["n_0.arrow"]
    a, b = n0.num("start"), n0.num("end")
    inside = lambda p: __import__("splinx.diagram.shapes", fromlist=["_inside"])._inside(p[None], q)[0]  # noqa: E731
    assert not inside(b + (b - a) * 0.01), "the normals point out"

"""Labels pinned in 3D (Scene3D.seen, Scene3D.callout) and equation terms linked to what they mean (sx.link)."""
import numpy as np
import pytest

from splinx import draw as sx
from splinx.three.scene import Scene3D


class Rec:
    def __init__(self):
        self.q = []

    def queue(self, command, **params):
        self.q.append((command, params))


@pytest.fixture
def rec(monkeypatch):
    r = Rec()
    monkeypatch.setattr(sx, "session", lambda: r)
    sx._check.begin(400, 300)
    return r


def ball_scene():
    S = Scene3D(400, 300, az=-90, el=0, box=((-1, 1), (-1, 1), (-1, 1)), aspect=(1, 1, 1), res=1)
    S.sphere((0, 0, 0), 0.6, "#C9C6FF", n=40)
    return S


def test_seen_tells_front_from_back():
    S = ball_scene()   # seen from -y: the front of the ball is at y = -0.6
    assert S.seen(0, -0.6, 0) == 1.0
    assert S.seen(0, 0.6, 0) == 0.0, "behind the ball"
    assert S.seen(0, 0, 0.9) == 1.0, "above it, nothing in front"
    assert S.seen(5, 0, 0) == 0.0, "off the panel"


def test_a_callout_follows_its_point_and_fades_behind(rec):
    S = ball_scene()
    b = S.callout("front", (0, -0.6, 0.2))
    assert b is not None
    px, py, _ = S.proj(0, -0.6, 0.2)
    leader = [p for c, p in rec.q if c == "path.create"][0]
    assert f"{float(px):.2f}"[:4] in leader["d"], "the leader starts at the point"
    rec.q.clear()
    assert S.callout("back", (0, 0.6, 0.2)) is None and not rec.q, "hidden: nothing drawn"


def test_callouts_keep_clear_of_each_other(rec):
    S = ball_scene()
    boxes = [S.callout(f"label {i}", (0.05 * i, -0.6, 0.3)) for i in range(4)]
    for i in range(4):
        for j in range(i + 1, 4):
            a, b = boxes[i], boxes[j]
            assert a[2] < b[0] or b[2] < a[0] or a[3] < b[1] or b[3] < a[1], "no two overlap"


def eq():
    sx.tex(r"$K > 0 \quad K < 0$", 200, 250, 20, "#ECE9FF", anchor="center", colors={"K > 0": "#1EAAF3"})


def test_link_lights_the_term_and_the_target():
    from splinx.anim.morphs import capture
    out = {}
    d = capture(lambda: out.update(box=sx.link(eq, "K > 0", (40, 40, 120, 90), amount=1.0)))
    assert out["box"] == (40.0, 40.0, 120.0, 90.0)
    fills = {it.look.get("fill") for it in d.items} | {it.look.get("stroke") for it in d.items}
    assert "#1EAAF3" in fills, "the term and the target in the link's colour"
    assert capture(lambda: sx.link(eq, "K > 0", (40, 40, 120, 90), amount=0.0)).items == []
    with pytest.raises(ValueError):
        capture(lambda: sx.link(eq, "K = 0", (40, 40, 120, 90)))


def test_link_to_a_target_below_ends_on_its_top():
    from splinx.anim.morphs import capture
    d = capture(lambda: sx.link(eq, "K > 0", (150, 320, 210, 340), glow=False))
    # the connector and its arrowhead stay above the box: it comes down onto it, never through it
    curve = [it for it in d.items if it.look.get("stroke") == "#1EAAF3" and float(it.points()[:, 1].min()) < 300]
    assert curve, "a connector from the equation"
    lowest = max(float(it.points()[:, 1].max()) for it in d.items if float(it.points()[:, 1].min()) > 250
                 and it not in curve and float(it.points()[:, 1].max()) < 316)   # its arrowhead
    assert max(float(it.points()[:, 1].max()) for it in curve) < 320 and lowest < 320


def test_link_to_points_of_a_scene():
    from splinx.anim.morphs import capture
    S = ball_scene()
    pts = np.array([[0, -0.6, 0], [0.1, -0.59, 0.05], [0, 0.6, 0]])   # two in front, one behind
    out = {}
    capture(lambda: out.update(box=sx.link(eq, "K > 0", (S, pts), amount=0.5)))
    px, _, _ = S.proj(pts[:2, 0], pts[:2, 1], pts[:2, 2])
    assert out["box"][0] == pytest.approx(px.min()) and out["box"][2] == pytest.approx(px.max()), "only the visible points"

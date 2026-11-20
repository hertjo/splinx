"""The motion check: labels followed from frame to frame; hops (a jump undone soon after) and blinks (gone for a
few frames) are found, steady motion and a single move are not."""
import os

import numpy as np

from splinx import draw as sx
from splinx.anim.export import Anim
from splinx.anim.motion import object_issues


def _scene():
    t = sx.Value(0.0)
    rng = np.random.default_rng(2)
    paths = [(rng.uniform(80, 560), rng.uniform(70, 300)) for _ in range(5)]

    def pos(i, u):
        x0, y0 = paths[i]
        a = 2 * np.pi * u
        return x0 + 90 * np.sin(a + i), y0 + 60 * np.sin(1.3 * a + 2 * i)

    def draw():
        for i in range(5):
            x, y = pos(i, t())
            sx.rect(x - 34, y - 20, 68, 40, radius=8, fill="#C8643F", stroke=None)
        for i in range(5):
            x, y = pos(i, t())
            sx.callout(f"box {i}", x, y - 20)

    seq = sx.sequence(reset=True)
    seq.add(draw)
    seq.play(t.to(1), duration=8.0, ease="linear")
    return Anim("plan-test", 640, 360, scene=seq, fps=30)


def _track(points):
    return [[("A", x, y)] if (x is not None) else [] for x, y in points]


def test_steady_motion_and_one_move_are_fine():
    moving = _track([(10 + 3 * k, 50) for k in range(40)])
    assert object_issues(moving, 30) == {}
    moved = _track([(10 + 3 * k, 50) for k in range(20)] + [(10 + 3 * k + 60, 50) for k in range(20, 40)])
    assert object_issues(moved, 30) == {}


def test_a_jump_and_back_is_a_hop():
    pts = [(10 + 3 * k, 50) for k in range(40)]
    pts[20] = (pts[20][0] + 50, 80)          # one frame elsewhere
    found = object_issues(_track(pts), 30)
    assert list(found) == [20] and found[20][0].startswith("hop: label 'A' jumps")


def test_gone_for_a_frame_is_a_blink():
    pts = [(10 + 3 * k, 50) for k in range(40)]
    pts[15] = (None, None)
    found = object_issues(_track(pts), 30)
    assert list(found) == [15] and "vanishes for 1 frame" in found[15][0]


def test_planned_callouts_pass_and_per_frame_ones_hop():
    a = _scene()
    assert a.check_motion() == []
    os.environ["SPLINX_LABEL_PLAN"] = "0"
    try:
        a2 = _scene()
        msgs = a2.check_motion()
    finally:
        os.environ.pop("SPLINX_LABEL_PLAN")
    assert msgs and all(m.startswith("hop:") or m.startswith("blink:") for m in msgs)

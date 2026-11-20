"""Callouts planned over a whole animation: they hold still where the per-frame choice hops, keep clear, and every
frame reads the same plan however it is drawn (no engine needed: frames are measured and drawn dry)."""
import numpy as np

from splinx import check as _check
from splinx import draw as sx
from splinx.anim import labels as L
from splinx.anim.export import Anim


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


def _places(a, planned: bool):
    """Which place each callout takes in every frame, drawn in order with a dry session."""
    saved = sx._S
    sx._S = L._DrySession()
    seen, orig = [], L._draw
    L._draw = lambda req, slot, o, *rest: seen.append((req.key, slot)) or orig(req, slot, o, *rest)
    try:
        a._label_plan = L.plan_labels(a) if planned else None
        n = a.n_frames(30)
        out, clashes = [], 0
        for k in range(1, n + 1):
            seen.clear()
            _check.begin(a.W, a.H)
            a.draw_frame(a.t(k, n))
            out.append(dict(seen))
            clashes += sum(1 for m in _check.report(min_pt=4) if m.split(":")[0] in ("overlap", "crossed", "covered"))
        return out, clashes
    finally:
        L._draw = orig
        sx._S = saved


def _changes(frames):
    return sum(1 for a, b in zip(frames, frames[1:]) for k in a if k in b and a[k] != b[k])


def test_planned_callouts_hold_still_and_keep_clear():
    a = _scene()
    greedy, greedy_clashes = _places(a, planned=False)
    planned, planned_clashes = _places(a, planned=True)
    assert _changes(planned) * 5 <= _changes(greedy)          # far fewer changes of place
    assert planned_clashes <= greedy_clashes
    # no hop back within half a second
    for key in planned[0]:
        ks = [k for k in range(1, len(planned)) if key in planned[k] and key in planned[k - 1] and planned[k][key] != planned[k - 1][key]]
        assert all(b - a_ >= 15 for a_, b in zip(ks, ks[1:]))


def test_the_plan_is_a_function_of_time_alone():
    a = _scene()
    plan = L.plan_labels(a)
    assert plan is not None and set(plan.tracks) == {f"box {i}" for i in range(5)}
    # any frame asked twice, or out of order, gets the same answer
    for key in plan.tracks:
        assert [plan.at(key, s) for s in (3.0, 1.0, 3.0)][0] == plan.at(key, 3.0)


def test_viterbi_finds_the_cheapest_path():
    # two places: the first is cheap until frame 5, then the second; one switch beats staying
    U = np.array([[0, 1]] * 5 + [[10, 0]] * 5, float)
    path, cost = L._viterbi(U, switch=3.0, hide=50.0, show_cost=50.0)
    assert path == [0] * 5 + [1] * 5 and cost == 3.0
    # a short dip doesn't pay for two switches
    U = np.array([[0, 1]] * 4 + [[2, 0]] + [[0, 1]] * 4, float)
    path, _ = L._viterbi(U, switch=3.0, hide=50.0, show_cost=50.0)
    assert path == [0] * 9


def test_a_blurred_frame_keeps_each_label_on_one_side():
    """Motion blur averages moments before the frame's time; drawn with the frame's own time (as a blurred export
    passes it), every moment reads the frame's place, even where the plan changes place in between."""
    a = _scene()
    saved = sx._S
    sx._S = L._DrySession()
    seen, orig = [], L._draw
    L._draw = lambda req, slot, o, *rest: seen.append((req.key, slot)) or orig(req, slot, o, *rest)
    try:
        a._label_plan = L.plan_labels(a)
        plan = a._label_plan
        # a frame whose label changes place since the frame before
        key = next(iter(plan.tracks))
        tr = plan.tracks[key]
        k = next(i for i in range(1, len(tr)) if tr[i][0] is not None and tr[i - 1][0] is not None and tr[i][0] != tr[i - 1][0])
        t = k / plan.fps / a.duration                     # the frame where it changes place
        dt = 1.0 / plan.fps / a.duration
        sides = set()
        for j in range(8):                                  # a fully open shutter: the frame before, up to this one
            seen.clear()
            _check.begin(a.W, a.H)
            a.draw_frame(t - dt * (1 - (j + 0.5) / 8), caption_t=t)
            sides |= {slot for kk, slot in seen if kk == key}
        assert len(sides) == 1, sides
    finally:
        L._draw = orig
        sx._S = saved

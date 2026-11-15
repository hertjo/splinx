"""Every frame of a sequence shows what should be on screen, once: at segment boundaries (a frame landing exactly on
one, or just either side), inside composites, through a moving camera, at the usual frame rates."""
import numpy as np
import pytest

from splinx import draw as sx
from splinx.morph import capture
from splinx.transitions import (Chain, CameraMove, FadeIn, FadeOut, Lagged, MoveAlongPath, PlotArea, PlotLine, Sequence,
                                Together, TracedPath, Transform, Value, Write)

W, H = 400, 240
COL = {"bg": "#101010", "a": "#200000", "c": "#000030", "d": "#303000", "line": "#E8862A",
       "area": "#0500b5", "trace": "#00A0A0"}


def dot(x, y, col, r=6):
    return lambda: sx.circle(x, y, r, fill=col, stroke=None)


def counts(q, s):
    sx._check.begin(W, H)
    items = capture(lambda: q.at(s)).items
    out = {}
    for it in items:
        col = it.look.get("fill") or it.look.get("stroke")
        name = next((k for k, v in COL.items() if v == col), None)
        if name:
            out[name] = out.get(name, 0) + 1
    return out


def build():
    """A sequence touching every kind of animation, back to back, with segment ends at whole and awkward times.
    Returns it and ``{name: (first second it must show, at most how many shapes)}``."""
    P = sx.Plot(200, 40, 180, 120, (0, 2 * np.pi), (-1.2, 1.2))
    xs = np.linspace(0, 2 * np.pi, 120)
    theta = Value(0.0)
    bg, a, b = dot(20, 20, COL["bg"]), dot(60, 60, COL["a"]), dot(90, 60, COL["a"], 9)  # a turns into b
    c, d = dot(60, 150, COL["c"]), dot(120, 150, COL["d"])
    q = Sequence().add(bg)
    q.play(Write(a), duration=1.0)                                    # 0 → 1
    q.play(Transform(a, b), duration=0.5)                             # 1 → 1.5, straight after
    q.play(FadeIn(c, shift=(0, 10)), duration=0.5)                    # 1.5 → 2
    q.play(Together(PlotLine(P, xs, np.sin(xs), COL["line"], 2.0), CameraMove(center=(150, 100), zoom=1.5)),
           duration=2.2)                                              # 2 → 4.2: a graph drawn while the view moves
    q.play(MoveAlongPath(c, [(60, 150), (100, 120), (140, 150)]), duration=1.8)  # 4.2 → 6
    trace = TracedPath(lambda: (float(P.X(theta())), float(P.Y(np.sin(theta())))), COL["trace"], width=2.2)
    q.play(theta.to(2 * np.pi), trace, Chain(CameraMove(center=(250, 100), zoom=1.3), CameraMove(center="canvas",
                                                                                              zoom=1.0)),
           duration=2.0, ease="in_out")                               # 6 → 8: a trace while the camera chains
    q.play(Lagged(FadeIn(d, scale=0.5), PlotArea(P, xs, 0, np.sin(xs), COL["area"]), lag=0.5), duration=1.0)
    q.wait(0.4)                                                       # 9 → 9.4
    q.prepare(W, H)
    expect = {"bg": (0.0, 1), "a": (0.0, 2), "c": (1.5, 1), "line": (2.0, 1), "trace": (6.0, 1), "d": (8.0, 1),
              "area": (8.0, 1)}
    return q, expect


def check_moment(q, expect, s, eps=1e-9):
    got = counts(q, s)
    for name, (start, most) in expect.items():
        if s > start + eps:
            assert got.get(name, 0) >= 1, f"{name} missing at {s:.4f} s ({got})"
        assert got.get(name, 0) <= most, f"{name} drawn {got.get(name)} times at {s:.4f} s"
    if s >= 1.0:
        assert got.get("a") == 1, f"written, then turning into b: one shape at {s:.4f} s ({got})"


@pytest.mark.parametrize("fps", [24, 25, 30, 60])
def test_every_frame_shows_everything_once(fps):
    q, expect = build()
    anim = sx.Anim("frames", W, H, q, fps=fps)
    n = anim.n_frames()
    for k in range(1, n + 1):
        check_moment(q, expect, anim.t(k, n) * q.duration)


@pytest.mark.parametrize("fps", [24, 25, 30, 60])
def test_moments_on_and_beside_every_boundary(fps):
    q, expect = build()
    ends = sorted({round(seg["end"], 9) for seg in q.segments})
    for j in range(int(round(q.duration * fps)) + 1):
        check_moment(q, expect, j / fps)
    for e in ends:
        for s in (e - 1e-9, e, e + 1e-9, np.nextafter(e, 0), np.nextafter(e, 10 * e)):
            check_moment(q, expect, min(max(float(s), 0.0), q.duration))


def test_plot_line_drawn_with_a_camera_move_grows_and_stays():
    P = sx.Plot(200, 40, 180, 120, (0, 2 * np.pi), (-1.2, 1.2))
    xs = np.linspace(0, 2 * np.pi, 120)
    line = PlotLine(P, xs, np.sin(xs), COL["line"], 2.0)
    q = Sequence().play(Together(line, CameraMove(center=(150, 100), zoom=1.5)), duration=1.0)
    q.play(CameraMove(center="canvas", zoom=1.0), duration=1.0).wait(0.5)
    q.prepare(W, H)
    for fps in (24, 25, 30, 60):
        widths = []
        for j in range(1, int(2.5 * fps) + 1):
            s = j / fps
            sx._check.begin(W, H)
            its = [it for it in capture(lambda: q.at(s)).items if it.look.get("stroke") == COL["line"]]
            assert len(its) == 1, f"the graph at {s:.4f} s at {fps} fps: {len(its)} shapes"
            if s <= 1.0:
                x0, _, x1, _ = its[0].bbox()
                widths.append(x1 - x0)
        assert all(b >= a - 1e-6 for a, b in zip(widths, widths[1:])), "drawn left to right, never shrinking"


def test_layout_check_sees_through_the_camera():
    from splinx.morph import _Capture
    label = lambda: sx.tex(r"$\theta$", 380, 120, 12)
    q = Sequence().add(label).play(CameraMove(center=(200, 120), zoom=2), duration=1.0, ease="linear")
    q.prepare(W, H)

    def checked(s):
        saved, sx._S = sx._S, _Capture()
        try:
            sx._check.begin(W, H)
            q.at(s)
        finally:
            sx._S = saved
        return [it for it in sx._check.items() if it.kind == "text"], sx._check.report()
    (item,), msgs = checked(0.0)
    assert item.box[2] < W and not [m for m in msgs if m.startswith("off-canvas")]
    (item,), msgs = checked(1.0)
    assert item.box[0] > W, "the label recorded where the camera shows it: past the right edge"
    assert item.size == pytest.approx(24), "and at the size it shows"
    assert any(m.startswith("off-canvas") for m in msgs)


class _Commands:
    """A stand-in engine that only notes which commands a frame sends."""
    kind = "commands"

    def __init__(self):
        self.sent = []

    def queue(self, command, **params):
        self.sent.append(command)


def test_finish_pass_goes_through_a_camera_move():
    from splinx.look import finish
    q = Sequence().add(lambda: finish("film"), dot(200, 120, COL["a"]))
    q.play(CameraMove(center=(200, 120), zoom=2), duration=1.0)
    q.prepare(W, H)
    rec = _Commands()
    saved, sx._S = sx._S, rec
    try:
        sx._check.begin(W, H)
        q.at(0.5)    # the view moved: the frame is redrawn through the camera, and its finish is sent on as it is
    finally:
        sx._S = saved
    assert "artboard.finish" in rec.sent and "path.create" in rec.sent


def test_fade_out_shows_a_clock_driven_drawing_as_it_is_when_it_starts():
    from splinx.anim.updaters import now
    moving = lambda: sx.circle(20 + 10 * now(), 100, 5, fill=COL["c"], stroke=None)
    q = Sequence().add(moving).wait(2.0).play(FadeOut(moving), duration=1.0)
    q.prepare(W, H)
    sx._check.begin(W, H)
    (item,) = [it for it in capture(lambda: q.at(2.5)).items if it.look.get("fill") == COL["c"]]
    x0, _, x1, _ = item.bbox()
    assert (x0 + x1) / 2 == pytest.approx(40, abs=0.5), "captured at 2 s, where the fade starts, not at 0 s"

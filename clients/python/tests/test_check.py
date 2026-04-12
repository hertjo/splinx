"""jz.check(): layout problems reported as text, from what the drawing calls recorded."""
import numpy as np
import pytest

from jonzier import Session
from jonzier import draw as jz


@pytest.fixture(autouse=True)
def engine(tmp_path):
    jz.use(Session())
    jz.OUT = str(tmp_path)
    yield
    jz.session().close()
    jz._S = None


def report(draw, W=200, H=100, **opts):
    out = {}

    def run():
        draw()
        out["msgs"] = jz.check(**opts)

    jz.single("c", W, H, run)
    return out["msgs"]


def kinds(msgs):
    return sorted({m.split(":")[0] for m in msgs})


def test_a_clean_figure_reports_nothing():
    def draw():
        jz.poly([[10, 80], [190, 80]], stroke="#000000", fill=None)
        jz.tex(r"$x$", 20, 30, 9)
        jz.tex(r"$y$", 150, 30, 9)
    assert report(draw) == []


def test_overlapping_labels():
    def draw():
        jz.tex(r"first label", 20, 30, 9)
        jz.tex(r"second label", 30, 32, 9)
    msgs = report(draw)
    assert kinds(msgs) == ["overlap"], msgs
    assert "first label" in msgs[0] and "second label" in msgs[0]
    assert "test_check.py:" in msgs[0], "names the drawing lines"


def test_labels_off_the_canvas():
    def draw():
        jz.tex(r"too far right", 170, 30, 9)
        jz.tex(r"above", 20, 2, 9)
    msgs = report(draw)
    assert kinds(msgs) == ["off-canvas"], msgs
    assert any("right edge" in m for m in msgs) and any("top edge" in m for m in msgs)


def test_a_curve_through_a_label():
    def draw():
        x = np.linspace(0, 200, 100)
        jz.poly(np.c_[x, 30 - 3 * np.sin(x / 10)], stroke="#0500b5", fill=None)
        jz.tex(r"$f(x)$", 90, 32, 9)
    msgs = report(draw)
    assert kinds(msgs) == ["crossed"], msgs
    assert report(draw, lines=False) == []


def test_small_labels_at_the_shown_size():
    def draw():
        jz.tex(r"small", 20, 30, 6)
    assert report(draw) == []
    msgs = report(draw, scale=0.5)
    assert kinds(msgs) == ["tiny"] and "3.0 pt as shown" in msgs[0], msgs


def test_an_empty_figure():
    assert report(lambda: None) == ["empty: nothing was drawn"]


def test_frames_report_each_distinct_issue_once_with_its_frames(capsys):
    def frame(k):
        jz.tex(r"label", 20, 30, 9)
        if k >= 3:
            jz.tex(r"label", 22, 31, 9)

    issues = jz.frames("f", 5, 200, 100, frame, workers=2, check=True)
    assert [k for k, ms in sorted(issues.items()) if ms] == [3, 4, 5]
    out = capsys.readouterr().out
    assert "check f: 1 issue" in out and "[frames 3-5]" in out, out

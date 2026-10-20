"""One process draws figure after figure: frames(), single() and the animation exports each leave a session the
next call can draw with (frames() with one worker used to leave its closed engine behind: "write to closed file")."""
import os

import pytest

from splinx import SplinxError, Session
from splinx import draw as sx


@pytest.fixture
def fresh(monkeypatch):
    """No session yet, as at the start of a script (restored afterwards)."""
    monkeypatch.delenv("SPLINX_PORT", raising=False)
    saved = sx._S
    sx._S = None
    yield
    if sx._S is not None and sx._S is not saved:
        sx._S.close()
    sx._S = saved


def dot(k=1):
    sx.circle(10 + 5 * k, 20, 6, fill="#E8862A", stroke=None)


def test_frames_then_frames_then_single_in_one_process(fresh, tmp_path):
    out = str(tmp_path)
    sx.frames("a", 3, 80, 40, dot, out=out, workers=1)
    assert sx._S is None, "frames() closes the engine it started, and forgets it"
    sx.frames("b", 2, 80, 40, dot, out=out, workers=1)
    sx.single("c", 80, 40, dot, out=out)
    for f in ["a-1", "a-3", "b-2", "c"]:
        assert os.path.exists(os.path.join(out, f"{f}.pdf")), f


def test_frames_after_single_draws_with_the_same_session(fresh, tmp_path):
    out = str(tmp_path)
    sx.single("s", 80, 40, dot, out=out)
    s = sx._S
    assert s is not None and not s.closed
    sx.frames("f", 2, 80, 40, dot, out=out, workers=1)
    assert sx._S is s and not s.closed, "an open session is drawn with and left open"
    sx.single("t", 80, 40, dot, out=out)


def test_parallel_frames_leave_the_session_alone(fresh, tmp_path):
    out = str(tmp_path)
    sx.frames("p", 4, 80, 40, dot, out=out, workers=2)
    sx.single("q", 80, 40, dot, out=out)
    assert sx._S is not None and not sx._S.closed
    sx.frames("r", 4, 80, 40, dot, out=out, workers=2)
    assert all(os.path.exists(os.path.join(out, f"{f}.pdf")) for f in ["p-1", "p-4", "q", "r-4"])


def test_animation_exports_restore_the_session(fresh, tmp_path):
    pytest.importorskip("PIL")
    out = str(tmp_path)
    a = sx.Anim("anim", 60, 30, lambda t: dot(t * 4), duration=0.25, fps=8, out=out)
    a.gif()
    assert sx._S is None, "the export's own engine is closed and forgotten"
    a.frames()
    a.gif()
    sx.single("after", 80, 40, dot, out=out)
    a.web(keyframes=2)
    sx.single("again", 80, 40, dot, out=out)
    assert os.path.exists(os.path.join(out, "anim.gif")) and os.path.exists(os.path.join(out, "again.pdf"))


def test_a_session_closed_by_hand_is_replaced(fresh, tmp_path):
    s = sx.session()
    s.close()
    assert s.closed
    with pytest.raises(SplinxError, match="closed"):
        s.ex("file.new", width=10, height=10)
    assert sx.session() is not s
    sx.single("z", 80, 40, dot, out=str(tmp_path))


def test_closing_twice_is_harmless():
    s = Session()
    s.close()
    s.close()
    assert s.closed

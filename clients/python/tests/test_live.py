"""Running from the app's Script panel: $SPLINX_PORT picks the app's engine, $SPLINX_LIVE=1 redraws a figure in
place. A headless engine (splinx-cli serve) stands in for the app: live mode only needs engine commands."""
import os

import pytest

from splinx import SplinxError, Session
from splinx import draw as sx


@pytest.fixture
def fresh(monkeypatch, tmp_path):
    """No session yet, output in a temporary folder, no environment from the caller."""
    monkeypatch.delenv("SPLINX_PORT", raising=False)
    monkeypatch.delenv("SPLINX_LIVE", raising=False)
    monkeypatch.setattr(sx, "_S", None)
    monkeypatch.setattr(sx, "OUT", str(tmp_path))
    monkeypatch.setattr(sx, "QUIET", True)
    yield monkeypatch
    if sx._S is not None:
        sx._S.close()
        sx._S = None


def test_the_port_in_the_environment_connects_to_the_app(fresh):
    calls = []
    fresh.setattr(Session, "connect", classmethod(lambda cls, port, **kw: calls.append(port) or "app session"))
    fresh.setenv("SPLINX_PORT", "54321")
    assert sx.session() == "app session"
    assert calls == [54321]
    sx._S = None


def test_a_bad_port_says_so(fresh):
    fresh.setenv("SPLINX_PORT", "not-a-port")
    with pytest.raises(SplinxError, match="SPLINX_PORT"):
        sx.session()


def test_without_the_port_a_headless_engine_starts(fresh):
    s = sx.session()
    assert s.kind == "headless"
    assert not sx.live()


def test_live_needs_both_variables(fresh):
    fresh.setenv("SPLINX_LIVE", "1")
    assert not sx.live(), "no app to draw into"
    fresh.setenv("SPLINX_PORT", "1")
    assert sx.live()
    fresh.setenv("SPLINX_LIVE", "0")
    assert not sx.live()


def documents(s):
    return s.ex("document.list")


def objects(s):
    return s.call("document.inspect")["layers"][0]["children"]


def live_engine(fresh):
    """A headless engine standing in for the app, in live mode."""
    s = Session()
    sx.use(s)
    fresh.setenv("SPLINX_PORT", "1")  # live() only looks at it; the session is the one installed above
    fresh.setenv("SPLINX_LIVE", "1")
    return s


def test_runs_redraw_one_document_in_place(fresh, tmp_path):
    s = live_engine(fresh)
    s.ex("file.new", name="other", width=50, height=50)

    def draw_circles(n):
        def draw():
            for i in range(n):
                sx.circle(20 + 10 * i, 20, 4)
        return draw

    sx.single("live-fig", 200, 100, draw_circles(3))
    docs = [d for d in documents(s) if d["name"] == "live-fig"]
    assert len(docs) == 1, "the figure stays open in the app"
    assert docs[0]["active"]
    assert len(objects(s)) == 3
    assert (tmp_path / "live-fig.pdf").exists(), "the PDF is written as usual"
    # Run again: the same document, its contents replaced, nothing piling up.
    sx.single("live-fig", 200, 100, draw_circles(5))
    names = [d["name"] for d in documents(s)]
    assert names.count("live-fig") == 1 and len(names) == 2, names
    assert len(objects(s)) == 5
    # The same run unchanged is drawn again (never skipped as unchanged in live mode).
    sx.single("live-fig", 200, 100, draw_circles(5))
    assert len(objects(s)) == 5
    assert s.call("document.inspect")["selection"] == [], "no selection showing on the figure"
    assert not [d for d in documents(s) if d["name"] == "live-fig"][0]["dirty"], "the script and PDF keep it"


def test_a_new_size_replaces_the_document(fresh):
    s = live_engine(fresh)
    sx.single("sized", 200, 100, lambda: sx.rect(10, 10, 20, 20))
    sx.single("sized", 300, 120, lambda: sx.rect(10, 10, 20, 20))
    docs = [d for d in documents(s) if d["name"] == "sized"]
    assert len(docs) == 1 and (docs[0]["width"], docs[0]["height"]) == (300, 120)


def test_frames_never_stay_open(fresh):
    s = live_engine(fresh)
    sx.frames("anim", 3, 100, 60, lambda k: sx.circle(10 * k, 30, 5))
    assert not [d for d in documents(s) if d["name"].startswith("anim")]


def test_outside_live_mode_documents_close(fresh):
    s = Session()
    sx.use(s)
    sx.single("closed", 100, 60, lambda: sx.circle(10, 30, 5))
    assert documents(s) == []


def test_labels_are_live_equations_in_the_app(fresh, tmp_path):
    s = live_engine(fresh)

    def draw():
        sx.tex(r"$f(x)=\sin x$", 20, 40, 12, "#2F6690")
        sx.tex(r"$\alpha$", 150, 40, 10, anchor="center", valign="top")

    sx.single("live-tex", 200, 100, draw)
    kids = objects(s)
    eqs = [k for k in kids if k["kind"] == "Equation"]
    assert [e["equation"]["latex"] for e in eqs] == [r"$\alpha$", r"$f(x)=\sin x$"], kids
    first = s.ex("equation.inspect", id=eqs[1]["id"])
    assert first["anchorPoint"] == [20, 40] and first["size"] == 12 and first["color"].lower() == "#2f6690"
    assert first["usesDocumentPreamble"], "the package's preamble is the document's default"
    assert s.ex("equation.inspect", id=eqs[0]["id"])["anchor"] == "center"
    # The outlines are the ones a headless run draws (same typesetting, same place): the ink inside the box.
    b, w = eqs[1]["bounds"], sx.texw(r"$f(x)=\sin x$", 12)
    assert 0.9 * w < b["width"] <= w and 20 <= b["x"] < 22 and b["y"] < 40 < b["y"] + b["height"] + 4
    # Editing in the app typesets again.
    r = s.ex("equation.edit", id=eqs[1]["id"], latex=r"$f(x)=\cos x$")
    assert r["latex"] == r"$f(x)=\cos x$"
    assert (tmp_path / "live-tex.pdf").exists()


def test_outside_live_mode_labels_stay_paths(fresh):
    s = Session()
    sx.use(s)
    with sx.doc("plain-tex", 100, 60):
        sx.tex(r"$x^2$", 10, 30, 10)
        kinds = [k["kind"] for k in objects(s)]
    assert kinds == ["Path"], kinds


def test_video_frames_render_headless_even_in_live_mode(fresh, monkeypatch):
    # In the app's Script panel session() is the app; the frames of mp4()/gif()/webp() must not be drawn there.
    from splinx import anim as _anim
    from splinx import Session
    made = []
    real = Session.__init__

    def spy(self, *a, **k):
        made.append("headless")
        real(self, *a, **k)
    monkeypatch.setattr(Session, "__init__", spy)
    sentinel = object()
    sx._S = sentinel  # stands for the app's session: rendering must not touch it
    a = sx.Anim("w", 40, 30, lambda t: sx.circle(20, 15, 5), duration=0.2, fps=10)
    with __import__("tempfile").TemporaryDirectory() as tmp:
        a._render(2, 1.0, tmp, 1)
        assert sorted(__import__("os").listdir(tmp)) == ["f-00001.png", "f-00002.png"]
    assert made == ["headless"] and sx._S is sentinel, "a headless engine of its own; the app's session is back"
    sx._S = None

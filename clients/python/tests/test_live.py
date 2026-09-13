"""Running from the app's Script panel: $JONZIER_PORT picks the app's engine, $JONZIER_LIVE=1 redraws a figure in
place. A headless engine (jonzier-cli serve) stands in for the app: live mode only needs engine commands."""
import os

import pytest

from jonzier import JonzierError, Session
from jonzier import draw as jz


@pytest.fixture
def fresh(monkeypatch, tmp_path):
    """No session yet, output in a temporary folder, no environment from the caller."""
    monkeypatch.delenv("JONZIER_PORT", raising=False)
    monkeypatch.delenv("JONZIER_LIVE", raising=False)
    monkeypatch.setattr(jz, "_S", None)
    monkeypatch.setattr(jz, "OUT", str(tmp_path))
    monkeypatch.setattr(jz, "QUIET", True)
    yield monkeypatch
    if jz._S is not None:
        jz._S.close()
        jz._S = None


def test_the_port_in_the_environment_connects_to_the_app(fresh):
    calls = []
    fresh.setattr(Session, "connect", classmethod(lambda cls, port, **kw: calls.append(port) or "app session"))
    fresh.setenv("JONZIER_PORT", "54321")
    assert jz.session() == "app session"
    assert calls == [54321]
    jz._S = None


def test_a_bad_port_says_so(fresh):
    fresh.setenv("JONZIER_PORT", "not-a-port")
    with pytest.raises(JonzierError, match="JONZIER_PORT"):
        jz.session()


def test_without_the_port_a_headless_engine_starts(fresh):
    s = jz.session()
    assert s.kind == "headless"
    assert not jz.live()


def test_live_needs_both_variables(fresh):
    fresh.setenv("JONZIER_LIVE", "1")
    assert not jz.live(), "no app to draw into"
    fresh.setenv("JONZIER_PORT", "1")
    assert jz.live()
    fresh.setenv("JONZIER_LIVE", "0")
    assert not jz.live()


def documents(s):
    return s.ex("document.list")


def objects(s):
    return s.call("document.inspect")["layers"][0]["children"]


def live_engine(fresh):
    """A headless engine standing in for the app, in live mode."""
    s = Session()
    jz.use(s)
    fresh.setenv("JONZIER_PORT", "1")  # live() only looks at it; the session is the one installed above
    fresh.setenv("JONZIER_LIVE", "1")
    return s


def test_runs_redraw_one_document_in_place(fresh, tmp_path):
    s = live_engine(fresh)
    s.ex("file.new", name="other", width=50, height=50)

    def draw_circles(n):
        def draw():
            for i in range(n):
                jz.circle(20 + 10 * i, 20, 4)
        return draw

    jz.single("live-fig", 200, 100, draw_circles(3))
    docs = [d for d in documents(s) if d["name"] == "live-fig"]
    assert len(docs) == 1, "the figure stays open in the app"
    assert docs[0]["active"]
    assert len(objects(s)) == 3
    assert (tmp_path / "live-fig.pdf").exists(), "the PDF is written as usual"
    # Run again: the same document, its contents replaced, nothing piling up.
    jz.single("live-fig", 200, 100, draw_circles(5))
    names = [d["name"] for d in documents(s)]
    assert names.count("live-fig") == 1 and len(names) == 2, names
    assert len(objects(s)) == 5
    # The same run unchanged is drawn again (never skipped as unchanged in live mode).
    jz.single("live-fig", 200, 100, draw_circles(5))
    assert len(objects(s)) == 5
    assert s.call("document.inspect")["selection"] == [], "no selection showing on the figure"
    assert not [d for d in documents(s) if d["name"] == "live-fig"][0]["dirty"], "the script and PDF keep it"


def test_a_new_size_replaces_the_document(fresh):
    s = live_engine(fresh)
    jz.single("sized", 200, 100, lambda: jz.rect(10, 10, 20, 20))
    jz.single("sized", 300, 120, lambda: jz.rect(10, 10, 20, 20))
    docs = [d for d in documents(s) if d["name"] == "sized"]
    assert len(docs) == 1 and (docs[0]["width"], docs[0]["height"]) == (300, 120)


def test_frames_never_stay_open(fresh):
    s = live_engine(fresh)
    jz.frames("anim", 3, 100, 60, lambda k: jz.circle(10 * k, 30, 5))
    assert not [d for d in documents(s) if d["name"].startswith("anim")]


def test_outside_live_mode_documents_close(fresh):
    s = Session()
    jz.use(s)
    jz.single("closed", 100, 60, lambda: jz.circle(10, 30, 5))
    assert documents(s) == []

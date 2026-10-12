"""The client against a real headless engine (jonzier-cli serve --stdio, found by find_cli)."""
import base64
import os

import numpy as np
import pytest

from jonzier import JonzierError, Session
from jonzier import draw as jz


@pytest.fixture
def s():
    with Session() as s:
        s.ex("file.new", width=200, height=100)
        yield s


def objects(s):
    return s.call("document.inspect")["layers"][0]["children"]


def test_queued_calls_go_as_one_batch(s):
    before = s.requests
    handles = [s.queue("shape.rectangle", x=i * 10, y=0, width=5, height=5) for i in range(50)]
    assert s.requests == before, "nothing sent while queueing"
    s.flush()
    assert s.requests == before + 1, "fifty shapes, one round trip"
    assert all(h.done and isinstance(h.id, int) for h in handles)
    assert len(objects(s)) == 50


def test_a_pending_result_sends_the_queue(s):
    h = s.queue("shape.ellipse", x=0, y=0, width=10, height=10)
    assert not h.done
    assert isinstance(h.id, int) and h.done


def test_errors_name_the_command_and_the_callers_line(s):
    s.queue("shape.rectangle", x=0, y=0, width=5, height=5)
    s.queue("shape.rectangle", x=0, y=0, width=5, height=5, appearance={"colour": "red"})
    with pytest.raises(JonzierError) as e:
        s.flush()
    msg = str(e.value)
    assert "shape.rectangle" in msg and "colour" in msg
    assert "test_client.py:" in msg, msg


def test_immediate_calls_raise_too(s):
    with pytest.raises(JonzierError, match="no.such.command"):
        s.ex("no.such.command")


def test_large_queues_flush_by_themselves(s):
    s.max_batch_bytes = 2_000
    before = s.requests
    for i in range(100):
        s.queue("shape.rectangle", x=i, y=0, width=1, height=1)
    assert s.requests > before, "flushed on size"
    s.flush()
    assert len(objects(s)) == 100


def test_sessions_are_separate_engines():
    with Session() as a, Session() as b:
        for x in (a, b):
            x.ex("file.new", width=50, height=50)
        a.queue("shape.rectangle", x=0, y=0, width=5, height=5)
        a.flush()
        assert (len(objects(a)), len(objects(b))) == (1, 0)


@pytest.fixture
def fresh(tmp_path):
    jz.use(Session())
    jz.OUT = str(tmp_path)
    yield tmp_path
    jz.session().close()
    jz._S = None


def test_doc_writes_a_pdf_with_the_drawn_look(fresh):
    def draw():
        jz.paint(stroke="#0500b5", weight=2)
        h = jz.poly([[0, 0], [100, 50]])
        jz.opacity(h, 40)
        jz.rect(10, 10, 20, 20, fill="#2fbf8f", stroke=None)
        jz.dots([[50, 50], [60, 60]], 2, "#6b67ee")
        layer = jz.session().call("document.inspect")["layers"][0]["children"]
        assert len(layer) == 3
        line = next(o for o in layer if o.get("stroke") == "#0500b5")
        assert line.get("opacity") == pytest.approx(0.4, abs=1e-6), line

    jz.single("look", 120, 80, draw)
    pdf = (fresh / "look.pdf").read_bytes()
    assert pdf.startswith(b"%PDF")


def test_frames_in_parallel_write_every_frame(fresh):
    def frame(k):
        jz.poly(np.c_[np.linspace(0, 100, 50), 20 + 10 * np.sin(np.linspace(0, 6, 50) + k)], stroke="#000000", fill=None)

    jz.frames("anim", 7, 120, 60, frame, workers=3)
    assert sorted(p.name for p in fresh.glob("*.pdf")) == sorted(f"anim-{k}.pdf" for k in range(1, 8))


def test_cmap_and_plot_coordinates():
    rgb = jz.cmap([0, 0.5, 1], 0, 1, [(0, "#000000"), (1, "#ffffff")])
    assert rgb.tolist() == [[0, 0, 0], [127, 127, 127], [255, 255, 255]]
    P = jz.Plot(10, 20, 100, 50, (0, 1), (0, 1))
    assert P.P([0, 1], [0, 1]).tolist() == [[10, 70], [110, 20]]

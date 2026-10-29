"""The client against a real headless engine (splinx-cli serve --stdio, found by find_cli)."""
import base64
import os

import numpy as np
import pytest

from splinx import SplinxError, Session
from splinx import draw as sx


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


def test_a_batch_is_one_undo_step(s):
    for i in range(20):
        s.queue("shape.rectangle", x=i * 10, y=0, width=5, height=5)
    s.flush()
    assert len(objects(s)) == 20
    s.ex("edit.undo")
    assert objects(s) == [], "one undo takes the whole batch back"


def test_a_call_failing_partway_takes_the_batch_back(s):
    s.queue("shape.rectangle", x=0, y=0, width=5, height=5)
    s.queue("shape.rectangle", x=3.9e6, y=0, width=2e5, height=5)  # made, then found beyond the canvas
    with pytest.raises(SplinxError, match="taken back"):
        s.flush()
    assert objects(s) == []


def test_a_pending_result_sends_the_queue(s):
    h = s.queue("shape.ellipse", x=0, y=0, width=10, height=10)
    assert not h.done
    assert isinstance(h.id, int) and h.done


def test_errors_name_the_command_and_the_callers_line(s):
    s.queue("shape.rectangle", x=0, y=0, width=5, height=5)
    s.queue("shape.rectangle", x=0, y=0, width=5, height=5, appearance={"colour": "red"})
    with pytest.raises(SplinxError) as e:
        s.flush()
    msg = str(e.value)
    assert "shape.rectangle" in msg and "colour" in msg
    assert "test_client.py:" in msg, msg


def test_immediate_calls_raise_too(s):
    with pytest.raises(SplinxError, match="no.such.command"):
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


def test_requests_can_target_a_document_by_id_or_name():
    with Session() as s:
        wave = s.ex("file.new", name="wave", width=300, height=160)["doc"]
        s.ex("file.new", name="surface", width=200, height=100)
        # One call, a block of queued calls, and a session default.
        s.call("engine.execute", {"command": "shape.rectangle", "params": {"x": 0, "y": 0, "width": 5, "height": 5}}, doc=wave)
        with s.target("wave"):
            for i in range(3):
                s.queue("shape.ellipse", x=i * 10, y=0, width=5, height=5)
        s.queue("shape.ellipse", x=0, y=0, width=5, height=5)  # the active document
        s.flush()
        assert len(s.call("document.inspect", doc="wave")["layers"][0]["children"]) == 4
        assert len(objects(s)) == 1, "the active document got only the untargeted call"
        docs = s.ex("document.list")
        assert [d["active"] for d in docs] == [False, True] and docs[0]["doc"] == wave
        s.doc = wave
        assert s.call("document.inspect")["artboards"][0]["width"] == 300
        with pytest.raises(SplinxError, match="no open document"):
            s.call("document.inspect", doc="nope")


@pytest.fixture
def fresh(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def test_doc_writes_a_pdf_with_the_drawn_look(fresh):
    def draw():
        sx.paint(stroke="#0500b5", weight=2)
        h = sx.poly([[0, 0], [100, 50]])
        sx.opacity(h, 40)
        sx.rect(10, 10, 20, 20, fill="#2fbf8f", stroke=None)
        sx.dots([[50, 50], [60, 60]], 2, "#6b67ee")
        layer = sx.session().call("document.inspect")["layers"][0]["children"]
        assert len(layer) == 3
        line = next(o for o in layer if o.get("stroke") == "#0500b5")
        assert line.get("opacity") == pytest.approx(0.4, abs=1e-6), line

    sx.single("look", 120, 80, draw)
    pdf = (fresh / "look.pdf").read_bytes()
    assert pdf.startswith(b"%PDF")


def test_frames_in_parallel_write_every_frame(fresh):
    def frame(k):
        sx.poly(np.c_[np.linspace(0, 100, 50), 20 + 10 * np.sin(np.linspace(0, 6, 50) + k)], stroke="#000000", fill=None)

    sx.frames("anim", 7, 120, 60, frame, workers=3)
    assert sorted(p.name for p in fresh.glob("*.pdf")) == sorted(f"anim-{k}.pdf" for k in range(1, 8))


def test_cmap_and_plot_coordinates():
    rgb = sx.cmap([0, 0.5, 1], 0, 1, [(0, "#000000"), (1, "#ffffff")])
    assert rgb.tolist() == [[0, 0, 0], [127, 127, 127], [255, 255, 255]]
    P = sx.Plot(10, 20, 100, 50, (0, 1), (0, 1))
    assert P.P([0, 1], [0, 1]).tolist() == [[10, 70], [110, 20]]


def test_a_large_call_goes_in_a_batch_of_its_own_rather_than_overflowing_one(s):
    """Two calls that each fit the batch limit but not together go out in two batches (the engine refuses a request
    line over 4 MiB)."""
    s.max_batch_bytes = 1_000_000
    blob = "x" * 700_000
    before = s.requests
    s.queue("shape.rectangle", x=0, y=0, width=5, height=5, name=blob)
    s.queue("shape.rectangle", x=10, y=0, width=5, height=5, name=blob)
    s.flush()
    assert s.requests == before + 2, "one batch each"
    assert len(objects(s)) == 2


def test_a_path_larger_than_four_mebibytes_goes_through():
    # a line plot of 400,000 samples is one request of about 6 MB: the engine took at most 4 MiB a line and closed
    # the connection
    import numpy as np

    from splinx import Session
    from splinx import draw as sx

    with Session() as s:
        s.call("engine.execute", {"command": "file.new", "params": {"width": 800, "height": 600}})
        sx.use(s)
        x = np.linspace(0, 800, 400_000)
        sx.poly(np.c_[x, 300 + 100 * np.sin(x / 20)], stroke="#3B5BDB", width=0.5)
        s.flush()
        s.call("engine.execute", {"command": "select.all", "params": {}})
        assert s.call("engine.execute", {"command": "effect.list", "params": {}})["applied"], "the path is there"

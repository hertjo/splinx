"""sx.Anim in the app's Script panel: every frame drawn into the app's document and kept for the timeline.

A headless engine stands in for the app; the timeline's UI commands (script.timeline.*) are answered by a small
stand-in that keeps what the document holds at each frame, as the panel does."""
import math

import pytest

from splinx import Session, SplinxError
from splinx import anim as A
from splinx import draw as sx


class TimelineApp:
    """Wraps a headless Session's wire: script.timeline.* requests (alone or in a batch) are handled here."""

    def __init__(self, s: Session, supported=True, clears=False, max_frames=None):
        self.s, self.supported, self.clears, self.max_frames = s, supported, clears, max_frames
        # what the page held after each batch (what the canvas would show between batches)
        self.shown = []
        self.raw = s._send
        self.begun = None
        self.frames = {}
        self.ended = 0
        # Run after frame k is kept (k, the frame's params): a user switching tabs, closing one.
        self.after_frame = None
        s._send = self.send

    def objects(self, doc=None):
        r = self.raw("document.inspect", {} if doc is None else {"doc": doc})
        return [(c.get("kind"), round(c["bounds"]["x"], 1)) for c in r["result"]["layers"][0]["children"]]

    def timeline(self, params):
        cmd, p = params["command"], params.get("params") or {}
        doc = params.get("doc")
        target = {} if doc is None else {"doc": doc}
        if not cmd.startswith("script.timeline."):
            return None
        if not self.supported:
            return {"ok": False, "error": f"unknown command `{cmd}`"}
        if cmd == "script.timeline.begin":
            if self.max_frames and p["frames"] > self.max_frames:
                return {"ok": False, "error": f"frames must be 1 to {self.max_frames}"}
            self.begun = p
            if self.clears:
                return {"ok": True, "result": {"frames": p["frames"], "clears": True}}
        elif cmd == "script.timeline.clear":
            if self.objects(doc):
                self.raw("engine.execute", {"command": "select.all", "params": {}, **target})
                self.raw("engine.execute", {"command": "edit.clear", "params": {}, **target})
        elif cmd == "script.timeline.frame":
            self.frames[p["frame"]] = self.objects(doc)
            if p.get("clear"):
                self.raw("engine.execute", {"command": "select.all", "params": {}, **target})
                self.raw("engine.execute", {"command": "edit.clear", "params": {}, **target})
            if self.after_frame:
                self.after_frame(p["frame"])
        elif cmd == "script.timeline.end":
            self.ended += 1
            self.check = p.get("check")
        return {"ok": True, "result": {}}

    def send(self, method, params):
        if method == "engine.execute":
            r = self.timeline(params)
            if r is not None:
                return r
        if method == "batch":
            results = []
            for c in params["calls"]:
                r = self.timeline(c["params"]) if c["method"] == "engine.execute" else None
                if r is None:
                    r = self.raw("batch", {"calls": [c]})["result"]["results"][0]
                results.append(r)
                if not r.get("ok"):
                    break  # stopOnError, as the app does
            page = self.raw("document.inspect", {})
            if page.get("ok"):
                self.shown.append(len(page["result"]["layers"][0]["children"]))
            return {"ok": True, "result": {"results": results, "completed": len(results)}}
        return self.raw(method, params)


@pytest.fixture
def live(monkeypatch, tmp_path):
    s = Session()
    sx.use(s)
    monkeypatch.setattr(sx, "OUT", str(tmp_path))
    monkeypatch.setattr(sx, "QUIET", True)
    monkeypatch.setenv("SPLINX_PORT", "1")
    monkeypatch.setenv("SPLINX_LIVE", "1")
    yield s
    s.close()
    sx._S = None


def scene(t):
    sx.circle(20 + 100 * t, 50, 5, fill="#0500b5", stroke=None)
    sx.rect(10, 80, 20, 10, fill="#2fbf8f", stroke=None)


def test_preview_keeps_every_frame_for_the_timeline(live):
    app = TimelineApp(live)
    a = sx.Anim("dot", 200, 100, scene, duration=1, fps=4)
    assert a.preview() == 4
    assert app.begun == {"name": "dot", "frames": 4, "fps": 4.0, "duration": 1, "loop": True}
    assert sorted(app.frames) == [1, 2, 3, 4] and app.ended == 1
    xs = [next(x for kind, x in app.frames[k] if kind == "Ellipse") for k in range(1, 5)]
    assert xs == [pytest.approx(15 + 100 * a.t(k, 4), abs=0.2) for k in range(1, 5)], "each frame drawn at its t"
    assert all(len(f) == 2 for f in app.frames.values()), "the document emptied between frames"
    docs = live.ex("document.list")
    assert [d["name"] for d in docs].count("dot") == 1, "drawn into the document named after the animation"


def test_a_long_animation_previews_whole_up_to_the_apps_limit(live):
    # 2 minutes at 30 fps: every frame fits the timeline now
    assert A.MAX_PREVIEW_FRAMES >= 3600
    a = sx.Anim("long", 200, 100, scene, duration=120, fps=30)
    assert min(a.n_frames(), A.MAX_PREVIEW_FRAMES) == 3600
    # an older app that holds fewer frames: the same duration in as many as it takes, not no preview at all
    app = TimelineApp(live, max_frames=6)
    a = sx.Anim("dot", 200, 100, scene, duration=1, fps=12)
    assert a.preview() == 6
    assert app.begun["frames"] == 6 and app.begun["fps"] == pytest.approx(6.0) and app.begun["duration"] == 1
    assert sorted(app.frames) == [1, 2, 3, 4, 5, 6]


def test_an_app_that_clears_first_never_shows_an_empty_page(live):
    app = TimelineApp(live, clears=True)
    a = sx.Anim("dot", 200, 100, scene, duration=1, fps=4)
    assert a.preview() == 4
    assert all(len(app.frames[k]) == 2 for k in range(1, 5)), "each frame kept on its own"
    # after every frame's batch the page holds that frame (two shapes), never an empty page
    assert app.shown and all(n == 2 for n in app.shown), app.shown


def test_the_recording_ends_with_the_layout_check_per_frame(live):
    app = TimelineApp(live)

    def labels(t):
        sx.tex("$a$", 20, 50, 12)
        if t > 0.4:  # the second label lands on the first from the middle on
            sx.tex("$b$", 21, 50, 12)

    sx.Anim("clash", 200, 100, labels, duration=1, fps=5, loop=False).preview()
    issues = app.check["issues"]
    assert not app.check["clean"] and len(issues) == 1, app.check
    assert issues[0]["message"].startswith("overlap:") and issues[0]["frames"] == "3-5", issues
    sx.Anim("calm", 200, 100, scene, duration=1, fps=4).preview()
    assert app.check == {"issues": [], "more": 0, "clean": True}


def test_the_exports_preview_first_in_live_mode(live):
    app = TimelineApp(live)
    a = sx.Anim("w", 200, 100, scene, duration=1, fps=3, loop=False)
    a.web()
    assert app.begun["frames"] == 3 and app.begun["loop"] is False
    a.web()
    assert app.ended == 1, "once per animation"


def test_previews_are_capped(live):
    TimelineApp(live)
    a = sx.Anim("long", 10, 10, scene, duration=100, fps=30)
    with pytest.raises(ValueError):
        a.preview(n=A.MAX_PREVIEW_FRAMES + 1)


def test_an_app_without_the_timeline_still_runs_the_script(live):
    app = TimelineApp(live, supported=False)
    assert sx.Anim("old", 200, 100, scene, duration=1, fps=4).preview() is None
    assert app.frames == {}


def test_outside_the_panel_preview_does_nothing(monkeypatch):
    monkeypatch.delenv("SPLINX_LIVE", raising=False)
    calls = []
    monkeypatch.setattr(sx, "_S", type("S", (), {"__getattr__": lambda self, k: calls.append(k)})())
    assert sx.Anim("x", 10, 10, lambda t: math.sin(t)).preview() is None
    assert calls == []
    monkeypatch.setattr(sx, "_S", None)


def test_a_sequence_previews_with_its_segments(live, monkeypatch):
    import sys
    from splinx.transitions import Sequence, Transform
    # segments record lines of the main script (the panel runs the user's script as __main__); this test file plays
    # it, whichever runner's __main__ is in charge (pytest's own, or a pytest-xdist worker's)
    monkeypatch.setattr(sys.modules["__main__"], "__file__", __file__, raising=False)
    app = TimelineApp(live)
    sq = lambda: sx.rect(10, 10, 20, 20, fill="#0500b5", stroke=None)
    eq = lambda: sx.tex(r"$x^2$", 60, 30, 12)
    eq2 = lambda: sx.tex(r"$2x$", 120, 30, 12)
    q = Sequence().add(sq, eq).play(Transform(eq, eq2), duration=1, label="morph").wait(0.5)
    a = sx.Anim("seq", 200, 60, q, fps=4)
    assert a.preview() == 6
    assert app.begun["loop"] is False and app.begun["duration"] == 1.5
    # each with the line of the script that made it (the app's Narration panel inserts voiceovers there)
    assert [{k: v for k, v in s.items() if k != "line"} for s in app.begun["segments"]] == [
        {"label": "morph", "start": 0, "end": 1}, {"label": "wait", "start": 1, "end": 1.5}]
    assert all(isinstance(s.get("line"), int) for s in app.begun["segments"])
    kinds = [sorted({k for k, _ in app.frames[i]}) for i in (1, 3, 6)]
    assert kinds[0] == ["Equation", "Rectangle"], "static labels stay live equations"
    assert kinds[1] == ["Path", "Rectangle"], "morphing glyphs are paths while they move"
    assert kinds[2] == ["Equation", "Rectangle"], "the end state is a live equation again"


def test_images_record_in_one_request_per_frame_and_are_sent_once(live):
    import numpy as np

    app = TimelineApp(live)
    sent = []
    send = live._send

    def spy(method, params):
        sent.append((method, params))
        return send(method, params)

    live._send = spy
    still = np.full((4, 4, 3), 200, np.uint8)

    def pictures(t):
        sx.image(still, 10, 10, 30, 20, "still")
        moving = np.zeros((3, 3, 3), np.uint8)
        moving[..., 0] = int(250 * t)
        sx.image(moving, 50 + 40 * t, 10, 20, 20, "moving")

    assert sx.Anim("pics", 200, 100, pictures, duration=1, fps=4).preview() == 4
    assert all(sorted(k for k, _ in f) == ["Image", "Image"] for f in app.frames.values()), app.frames
    xs = [sorted(x for _, x in app.frames[k]) for k in range(1, 5)]
    assert xs == [[10, pytest.approx(50 + 40 * (k - 1) / 4, abs=0.1)] for k in range(1, 5)], "each image filling its box"
    places = [c["params"] for m, p in sent if m == "batch" for c in p["calls"] if c["params"]["command"] == "file.place"]
    places = [p["params"] for p in places]
    assert len(places) == 8 and all(p["stretch"] and "rect" in p for p in places)
    still_data = [p for p in places if p["name"] == "still.png" and "dataBase64" in p]
    assert len(still_data) == 1, "the same picture again: placed by its key"
    assert sum(p["name"] == "moving.png" and "dataBase64" in p for p in places) == 4
    singles = [p["command"] for m, p in sent if m == "engine.execute"]
    assert not {"select.set", "object.setBounds"} & set(singles), "no selection involved"
    assert sx._IMAGES is None, "the cache lasts one recording"


def test_a_recording_keeps_to_its_document_when_the_active_one_changes(live):
    app = TimelineApp(live)
    sent = []
    send = live._send

    def spy(method, params):
        sent.append((method, params))
        return send(method, params)

    live._send = spy

    def switch(k):
        # The user opens another tab, then clicks back and forth between the two.
        if k == 1:
            app.raw("engine.execute", {"command": "file.new", "params": {"name": "elsewhere", "width": 50, "height": 50}})
        else:
            docs = app.raw("engine.execute", {"command": "document.list", "params": {}})["result"]
            index = next(d["index"] for d in docs if d["name"] == ("elsewhere" if k % 2 else "dot"))
            app.raw("engine.execute", {"command": "document.activate", "params": {"index": index}})

    app.after_frame = switch
    a = sx.Anim("dot", 200, 100, scene, duration=2, fps=4)
    assert a.preview() == 8
    recorded = list(sent)
    docs = {d["name"]: d for d in live.ex("document.list")}
    dot = docs["dot"]["doc"]
    xs = [next(x for kind, x in app.frames[k] if kind == "Ellipse") for k in range(1, 9)]
    assert xs == [pytest.approx(15 + 100 * a.t(k, 8), abs=0.2) for k in range(1, 9)], "every frame, in its document"
    assert all(len(f) == 2 for f in app.frames.values())
    assert app.objects(docs["elsewhere"]["doc"]) == [], "nothing drawn into the tab the user switched to"
    # Every request of the recording names the animation's document.
    begin = next(i for i, (m, p) in enumerate(recorded) if m == "engine.execute" and p["command"] == "script.timeline.begin")
    calls = [p for m, p in recorded[begin:] if m == "engine.execute"]
    calls += [c["params"] for m, p in recorded[begin:] if m == "batch" for c in p["calls"]]
    assert len(calls) > 16
    assert all(c.get("doc") == dot for c in calls), [c for c in calls if c.get("doc") != dot][:3]
    assert {"script.timeline.frame", "script.timeline.end", "document.markSaved"} <= {c["command"] for c in calls}
    assert live.doc is None, "the session's own target is back as it was"


def test_closing_the_document_mid_recording_stops_with_a_clear_error(live):
    app = TimelineApp(live)

    def close(k):
        if k == 3:
            docs = app.raw("engine.execute", {"command": "document.list", "params": {}})["result"]
            index = next(d["index"] for d in docs if d["name"] == "dot")
            app.raw("engine.execute", {"command": "file.close", "params": {"index": index}})

    app.after_frame = close
    with pytest.raises(SplinxError, match="stopped at frame 4 of 8: its document was closed during recording"):
        sx.Anim("dot", 200, 100, scene, duration=2, fps=4).preview()
    assert sorted(app.frames) == [1, 2, 3] and app.ended == 1, "the recording was ended"
    assert sx._IMAGES is None

"""The render queue: outputs from presets, rendered in order."""
import os

from splinx import draw as sx
from splinx.anim import frames, keys


def test_queue_renders_presets(tmp_path, monkeypatch):
    with sx.doc("queue", 160, 90, out=str(tmp_path)):
        box = sx.rect(10, 10, 20, 20, fill="#3B5BDB", stroke=None)
        keys.key(box, "x", 0, 0)
        keys.key(box, "x", 0.3, 100)
        names = [p["name"] for p in frames.render_presets()]
        assert {"1080p", "vertical", "gif", "lottie", "pngAlpha"} <= set(names)
        a = frames.queue_add("lottie", str(tmp_path / "web"))
        assert a["path"].endswith("web.json")
        frames.queue_add("pngAlpha", str(tmp_path / "seq"), end=0.1)
        r = frames.queue_run()
        assert r["rendered"] == 2 and r["failed"] == 0
        assert os.path.exists(tmp_path / "web.json") and os.path.exists(tmp_path / "seq" / "f-00001.png")
        assert frames.queue_remove(done=True)["removed"] == 2


def test_queue_renders_in_the_background(tmp_path):
    import time
    with sx.doc("queue-bg", 160, 90, out=str(tmp_path)):
        box = sx.rect(10, 10, 20, 20, fill="#3B5BDB", stroke=None)
        keys.key(box, "x", 0, 0)
        keys.key(box, "x", 0.3, 100)
        frames.queue_add("pngAlpha", str(tmp_path / "seq"), end=0.1)
        assert frames.queue_run(background=True)["running"]
        t0 = time.time()
        while frames.queue().get("running") and time.time() - t0 < 30:
            time.sleep(0.05)
        assert frames.queue()["items"][0]["status"] == "done"
        assert frames.queue_cancel()["cancelled"] is None, "nothing left to cancel"

"""Quick previews (sx.quick / $SPLINX_QUICK): every stride-th frame recorded over the same duration, rasters at a
lower resolution while recording, the timeline's spans labelled, the script's own exports skipped."""
import numpy as np
import pytest

from splinx import draw as sx
from splinx.anim import export as ex


@pytest.fixture(autouse=True)
def reset(monkeypatch):
    monkeypatch.delenv("SPLINX_QUICK", raising=False)
    monkeypatch.setattr(sx, "_QUICK", None)
    yield


def test_settings_from_the_environment_and_the_call(monkeypatch):
    assert sx.quick_settings() is None
    for env, want in (("1", {"stride": 3, "scale": 0.5}), ("4", {"stride": 4, "scale": 0.5}),
                      ("stride=5,scale=0.25", {"stride": 5, "scale": 0.25}),
                      ('{"scale": 0.75}', {"stride": 3, "scale": 0.75}), ("0", None), ("", None)):
        monkeypatch.setenv("SPLINX_QUICK", env)
        assert sx.quick_settings() == want, env
    monkeypatch.setenv("SPLINX_QUICK", "1")
    assert sx.quick(False) is None, "off whatever the environment says"
    assert sx.quick() == {"stride": 3, "scale": 0.5}
    assert sx.quick(6, scale=0.3) == {"stride": 6, "scale": 0.3}
    for bad in ({"stride": 0}, {"scale": 2}, {"speed": 1}):
        with pytest.raises(ValueError):
            sx._quick_spec(bad)


class _Timeline:
    """Stands in for the app: answers the timeline commands, keeps what it was sent."""

    kind = "fake"

    def __init__(self):
        self.begin, self.frames, self._queue, self.prelude, self.doc = None, [], [], None, None
        self.scales = []

    def _targeted(self, p):
        return p

    def _send(self, method, p):
        if p.get("command") == "script.timeline.begin":
            self.begin = p["params"]
        return {"ok": True, "result": {}}

    def queue(self, command, **p):
        from splinx.client import Pending
        if command == "script.timeline.frame":
            self.frames.append(p["frame"])
        h = Pending(self, "engine.execute", {"command": command, "params": p}, "?")
        h.done, h._result = True, {"id": 1}
        return h

    def flush(self):
        pass


def _record(quick, monkeypatch):
    s = _Timeline()
    monkeypatch.setattr(sx, "_S", s)
    times = []

    def scene(t):
        times.append(t)
        s.scales.append(sx.raster_scale())
        sx.rect(10, 10, 20, 20, fill="#000000", stroke=None)

    a = sx.Anim("q", 100, 60, scene, duration=2.0, fps=30)
    n = a._record(s, a.n_frames(), None, quick)
    return a, s, n, times


def test_quick_records_every_stride_th_moment_with_lower_rasters(monkeypatch):
    a, s, n, times = _record({"stride": 3, "scale": 0.5}, monkeypatch)
    assert n == 20 and s.frames == list(range(1, 21))
    assert s.begin["frames"] == 20 and s.begin["duration"] == 2.0 and abs(s.begin["fps"] - 10) < 1e-9
    assert s.begin["quick"] == {"stride": 3, "scale": 0.5, "full_frames": 60}
    assert [sg["label"] for sg in s.begin["segments"]] == ["quick preview: 20/60 frames, rasters 0.5x"]
    assert np.allclose(times, np.arange(20) / 20), "the same duration, sampled coarser"
    assert set(s.scales) == {0.5} and sx.raster_scale() == 1.0, "rasters scaled only while recording"
    _, s2, n2, _ = _record(None, monkeypatch)
    assert n2 == 60 and "quick" not in s2.begin and set(s2.scales) == {1.0}


def test_quick_labels_a_sequence_s_spans(monkeypatch):
    s = _Timeline()
    monkeypatch.setattr(sx, "_S", s)
    v = sx.Value(0.0)
    seq = sx.Sequence()
    seq.add(lambda: sx.rect(10, 10, 20 + v(), 20, fill="#000000", stroke=None))
    seq.play(v.to(10), duration=1.0)
    seq.wait(1.0)
    a = sx.Anim("q2", 100, 60, seq, fps=30)
    a._record(s, a.n_frames(), None, {"stride": 4, "scale": 0.5})
    labels = [sg["label"] for sg in s.begin["segments"]]
    assert labels and all(lab.startswith("quick · ") for lab in labels)


def test_domain_colouring_follows_the_raster_scale(monkeypatch):
    import splinx.math as sm
    P = sx.Plot(0, 0, 120, 60, (-2, 2), (-1, 1))
    assert sm.domain_rgb(P, lambda z: z).shape == (60, 120, 3)
    monkeypatch.setattr(sx, "_RASTER_SCALE", 0.5)
    assert sm.domain_rgb(P, lambda z: z).shape == (30, 60, 3)
    assert sx.Scene3D(100, 50).img.shape[:2] == (75, 150), "Scene3D's default 3 px/pt, halved"
    assert sx.Scene3D(100, 50, res=2).img.shape[:2] == (100, 200), "an explicit res stays"


def test_quick_in_the_app_skips_the_script_s_own_exports(monkeypatch, tmp_path):
    calls = []
    monkeypatch.setattr(ex.Anim, "preview", lambda self, n=None: calls.append("preview"))
    a = sx.Anim("q3", 100, 60, lambda t: None, duration=1.0, out=str(tmp_path))
    monkeypatch.setattr(sx, "live", lambda: True)
    monkeypatch.setenv("SPLINX_QUICK", "1")
    assert a.mp4() == "" and a.gif() == "" and calls == ["preview"] * 2
    assert not list(tmp_path.iterdir()), "nothing written"
    monkeypatch.setattr(sx, "live", lambda: False)
    assert a._skip() is False, "outside the app quick changes nothing"

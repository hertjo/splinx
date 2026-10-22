"""sx.Anim: one scene, exported as PDF frames, an MP4 and a web player."""
import json
import math
import shutil
import subprocess

import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx


@pytest.fixture(autouse=True)
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def scene(t):
    x = np.linspace(0, 1, 40)
    sx.poly(np.c_[10 + 180 * x, 50 + 20 * np.sin(2 * math.pi * (x + t))], stroke="#0500b5", width=1.5, fill=None)
    sx.circle(100, 20, 5, fill="#6b67ee", stroke=None, opacity=50 + 40 * math.sin(2 * math.pi * t))
    sx.rect(10, 80, 20, 10, fill="#2fbf8f", stroke=None)


def test_frames_follow_duration_and_fps(engine):
    a = sx.Anim("a", 200, 100, scene, duration=1, fps=12)
    a.frames(workers=2)
    assert len(list(engine.glob("a-*.pdf"))) == 12
    assert a.t(1, 12) == 0 and a.t(12, 12) == pytest.approx(11 / 12), "a loop never repeats its first frame"
    assert sx.Anim("b", 1, 1, scene, loop=False).t(12, 12) == 1


def test_web_stores_static_shapes_once_and_interpolates_the_rest(engine):
    path = sx.Anim("w", 200, 100, scene, duration=2, fps=30).web(keyframes=10)
    data = json.loads((engine / "w.json").read_text())
    slots = data["slots"]
    assert len(slots) == 3
    curve, dot, box = slots
    assert "tmpl" in curve and len(curve["nums"]) == 10, "the curve's numbers are interpolated"
    assert "d" in dot and len(dot["alpha"]) == 10, "a fading circle: one path, opacity per key frame"
    assert "d" in box and "alpha" not in box, "a static shape is stored once"
    html = open(path).read()
    assert "new Path2D" in html and '"slots"' in html and "location.search" in html


def test_web_rejects_what_it_cannot_record(engine):
    def asks(t):
        sx.session().ex("document.info")
    with pytest.raises(NotImplementedError, match="frames\\(\\)/mp4\\(\\)"):
        sx.Anim("i", 50, 50, asks).web(keyframes=2)


def test_changing_shape_counts_make_runs_of_key_frames(engine):
    def growing(t):
        for i in range(1 + int(t * 4)):
            sx.circle(10 + 10 * i, 10, 3, fill="#000000", stroke=None)
    sx.Anim("g", 100, 30, growing, duration=1, fps=8).web()
    data = json.loads((engine / "g.json").read_text())
    assert [(r["a"], r["b"], len(r["slots"])) for r in data["runs"]] == [(0, 1, 1), (2, 3, 2), (4, 5, 3), (6, 7, 4)]
    assert all("d" in sl for r in data["runs"] for sl in r["slots"]), "each run stores its static shapes once"


def test_counts_changing_every_frame_fall_back_to_whole_frames(engine):
    def growing(t):
        for i in range(1 + int(t * 8)):
            sx.circle(10 + 10 * i, 10, 3, fill="#000000", stroke=None)
    sx.Anim("g", 100, 30, growing, duration=1, fps=8).web()
    data = json.loads((engine / "g.json").read_text())
    assert "frames" in data and len(data["frames"]) == 8


@pytest.mark.skipif(not shutil.which("ffmpeg"), reason="needs ffmpeg")
def test_mp4_has_every_frame_at_the_requested_size(engine):
    path = sx.Anim("m", 200, 100, scene, duration=1, fps=10).mp4(scale=2, workers=2)
    probe = subprocess.run(["ffprobe", "-v", "error", "-count_frames", "-show_entries", "stream=width,height,nb_read_frames",
                            "-of", "json", path], capture_output=True, text=True, check=True)
    st = json.loads(probe.stdout)["streams"][0]
    assert (st["width"], st["height"], int(st["nb_read_frames"])) == (400, 200, 10)


def test_gif_and_webp_have_every_frame():
    from PIL import Image
    a = sx.Anim("wave", 200, 100, scene, duration=0.4, fps=10)
    g = Image.open(a.gif(colors=32))
    assert g.size == (200, 100) and g.n_frames == 4 and g.info.get("loop") == 0, "loops forever like the animation"
    assert g.info["duration"] == 100
    w = Image.open(a.webp(scale=1, quality=60))
    assert w.size == (200, 100) and w.n_frames == 4
    once = sx.Anim("once", 200, 100, scene, duration=0.4, fps=10, loop=False)
    assert "loop" not in Image.open(once.gif()).info or Image.open(once.gif()).info.get("loop") != 0
    exact = Image.open(a.webp(path=str(sx.OUT) + "/exact.webp", scale=1, lossless=True))
    assert exact.convert("RGB").getpixel((15, 85)) == (0x2F, 0xBF, 0x8F), "lossless keeps colours exactly"

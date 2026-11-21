"""Native rendering from Python: frames to a folder (in order, any number of threads) and a video through ffmpeg."""
import os
import shutil

import pytest

from splinx import draw as sx
from splinx.anim import frames, keys


def test_render_frames_and_export(tmp_path):
    with sx.doc("orbit", 120, 80, out=str(tmp_path)):
        dot = sx.circle(60, 40, 6, fill="#3B5BDB", stroke=None)
        keys.expression(dot, "x", "40 * cos(tau * t)")
        keys.settings(duration=1, fps=12, loop=True)
        r = frames.render_frames(str(tmp_path / "f"), format="ppm", threads=3)
        assert (r["frames"], r["width"], r["height"]) == (12, 120, 80), "a loop stops one frame short of its end"
        assert sorted(os.listdir(tmp_path / "f"))[:2] == ["f-00001.ppm", "f-00002.ppm"]
        part = frames.render_frames(str(tmp_path / "part"), start=0.25, end=0.5, scale=2)
        assert part["frames"] == 4 and part["width"] == 240
        if shutil.which("ffmpeg"):
            v = frames.export(str(tmp_path / "orbit.mp4"), scale=1)
            assert v["frames"] == 12 and os.path.getsize(tmp_path / "orbit.mp4") > 300
        with pytest.raises(Exception, match="ppm"):
            frames.render_frames(str(tmp_path / "x"), format="ppm", transparent=True)


def test_motion_blur(tmp_path):
    with sx.doc("blur", 120, 80, out=str(tmp_path)):
        dot = sx.circle(20, 40, 6, fill="#3B5BDB", stroke=None)
        keys.key(dot, "x", 0, 0, ease="linear")
        keys.key(dot, "x", 0.5, 80)
        keys.settings(duration=1, fps=10)
        r = frames.render_frames(str(tmp_path / "b"), format="ppm", motion_blur=0.5, blur_samples=6)
        # 80 pt in half a second: 8 pt while the shutter is half open, 8 px at scale 1, kept to the most (6);
        # at rest before the start and once it holds, one moment
        assert r["blurSamples"][0] == 1 and r["blurSamples"][1:6] == [6] * 5, r["blurSamples"]
        assert r["blurSamples"][6:] == [1] * 5, r["blurSamples"]
        assert r["renders"] == sum(r["blurSamples"])


def test_export_carries_the_documents_sound(tmp_path):
    from splinx.draw import session
    with sx.doc("chime", 120, 80, out=str(tmp_path)):
        dot = sx.circle(60, 40, 6, fill="#3B5BDB", stroke=None)
        keys.key(dot, "x", 0, 0)
        keys.key(dot, "x", 1, 30)
        keys.settings(duration=1.5, fps=12)
        session().ex("narration.effect.add", sound="builtin:chime", start=0.5)
        s = frames.soundtrack(str(tmp_path / "s.wav"))
        assert (s["effects"], s["seconds"]) == (1, 1.5) and s["peak"] <= -0.9
        if shutil.which("ffprobe"):
            v = frames.export(str(tmp_path / "chime.mp4"), scale=1)
            # 19 frames (0 to 1.5 s): the sound lasts as long as they show
            assert v["audio"]["source"] == "document" and abs(v["audio"]["seconds"] - 19 / 12) < 1e-9
            quiet = frames.export(str(tmp_path / "quiet.mp4"), scale=1, audio=False)
            assert quiet["audio"] is None

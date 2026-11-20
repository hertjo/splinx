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

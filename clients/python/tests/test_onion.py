"""Onion skin as a picture: ghosts before and after the frame."""
import os

from splinx import draw as sx
from splinx.anim import frames, keys


def test_onion_writes_a_frame_with_ghosts(tmp_path):
    with sx.doc("onion", 300, 80, out=str(tmp_path)):
        dot = sx.circle(20, 40, 10, fill="#16143C", stroke=None)
        keys.key(dot, "x", 0, 0, ease="linear")
        keys.key(dot, "x", 1, 250)
        path = str(tmp_path / "onion.png")
        r = frames.onion(path, t=0.5, before=3, after=2)
        assert r["ghosts"] == 5 and os.path.getsize(path) > 100

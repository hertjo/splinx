"""Clips from Python: make, place, clocks, clip time."""
from splinx import draw as sx
from splinx.anim import clips, keys


def test_clips(tmp_path):
    with sx.doc("clips", 200, 100, out=str(tmp_path)):
        dot = sx.circle(50, 50, 6, fill="#3B5BDB")
        keys.key(dot, "x", 0, 0, ease="linear")
        keys.key(dot, "x", 1, 100)
        first = clips.make(dot, "Slide")
        second = clips.place("Slide", 150, 50)
        clips.clock(second, offset=0.5)
        assert clips.time_at(first, 0.75) == 0.75 and clips.time_at(second, 0.75) == 0.25
        clips.clock(second, remap=[(0, 0), (2, 0.5)])
        assert clips.time_at(second, 1) == 0.25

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


def test_clip_controls(tmp_path):
    with sx.doc("controls", 300, 120, out=str(tmp_path)):
        bar = sx.rect(10, 10, 120, 30, fill="#3B5BDB", stroke=None)
        keys.key(bar, "x", 0, 0)
        keys.key(bar, "x", 0.5, 20)
        first = clips.make(bar, "Badge")
        clips.control("Badge", "Colour", bar, "fill")
        clips.control(first, "Show", bar, "shown")
        second = clips.place("Badge", 200, 60)
        clips.set_values(second, {"Colour": "#E8590C", "Show": False})
        c = clips.controls(second)
        got = {x["name"]: x["value"] for x in c["controls"]}
        assert got == {"Colour": "#e8590c", "Show": False}
        assert {x["name"]: x["value"] for x in clips.controls(first)["controls"]}["Colour"] == "#3b5bdb"
        keys.key(second, "control:Colour", 1, "#2B8A3E")
        assert [x["name"] for x in clips.remove_control("Badge", "Show")] == ["Colour"]

"""Audio-reactive motion: amp() follows a sound effect; audio_to_keys writes it as keys."""
from splinx import draw as sx
from splinx.anim import keys, markers


def test_amp_and_audio_to_keys(tmp_path):
    with sx.doc("amp", 200, 200, out=str(tmp_path)):
        dot = sx.circle(100, 100, 20, fill="#3B5BDB", stroke=None)
        keys.settings(duration=3)
        markers.sound("impact", t=1.0)
        assert [t["track"] for t in keys.audio_envelope()["tracks"]] == ["sound", "all"]
        keys.expression(dot, "scale", "1 + amp()")
        assert keys.value_at(dot, "scale", 0.5) == 1 and keys.value_at(dot, "scale", 1.03) > 1.5
        keys.expression(dot, "scale", None)
        r = keys.audio_to_keys(dot, "opacity", smooth=0)
        assert r["tracks"][0]["keys"] >= 3

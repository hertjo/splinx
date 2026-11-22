"""Track mattes: an object shown through another live object."""
from splinx import draw as sx
from splinx.anim import frames, keys


def test_matte_reveals_through_a_moving_shape(tmp_path):
    with sx.doc("matte", 200, 100, out=str(tmp_path)):
        title = sx.rect(0, 0, 200, 100, fill="#3B5BDB", stroke=None)
        wipe = sx.rect(0, 0, 40, 100, fill="#000000", stroke=None)
        keys.key(wipe, "scaleX", 0, 1)
        keys.key(wipe, "scaleX", 1, 5)
        r = keys.matte(title, wipe, mode="alpha")
        assert r["mattes"][0]["mode"] == "alpha"
        assert keys.matte(title)["mattes"][0]["matte"] == r["mattes"][0]["matte"]
        out = frames.render_frames(str(tmp_path / "f"), format="ppm", fps=1, start=0, end=1)
        assert out["frames"] == 2
        assert keys.matte(title, remove=True)["mattes"] == []

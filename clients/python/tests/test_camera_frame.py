"""A 3D scene's camera framed on members: the target, zoom and view point come back, and keyed framings key them."""
from splinx import draw as sx
from splinx.anim import keys, space


def test_frame_fills_the_artboard_and_keys_a_move(tmp_path):
    with sx.doc("frame", 300, 300, out=str(tmp_path)):
        tall = sx.rect(20, 20, 40, 200, fill="#3B5BDB", stroke=None)
        square = sx.rect(200, 100, 40, 40, fill="#E8590C", stroke=None)
        stage = space.scene([tall, square], tilt=0, turn=0)
        r = space.frame(square, margin=0)
        assert r["target"] == [220.0, 120.0, 0.0] and r["view"] == [150.0, 150.0]
        assert abs(r["zoom"] - 750.0) < 1e-6
        space.frame(stage, t=0, margin=0)
        space.frame(square, t=2, margin=0)
        z = [keys.value_at(stage, "effect:threeD.scene:zoom", t) for t in (0, 1, 2)]
        assert abs(z[0] - 100 * 300 / 220) < 1e-6 and z[0] < z[1] < z[2] and abs(z[2] - 750) < 1e-6

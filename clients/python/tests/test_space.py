"""3D placement from Python: depth and facing, a scene with a camera, depth keyed."""
from splinx import draw as sx
from splinx.anim import keys, space


def test_place_and_scene(tmp_path):
    with sx.doc("space", 300, 200, out=str(tmp_path)):
        s = sx.session()
        card = sx.rect(100, 80, 100, 60, fill="#3B5BDB")
        label = s.ex("text.create", x=130, y=114, text="card", size=12)["id"]
        assert space.place(label, z=20, face=True) == {"placed": 1}
        g = space.scene([card, label], tilt=55, turn=20)
        fx = s.ex("effect.list", ids=[g])
        assert "threeD.scene" in str(fx)
        keys.key(label, "z", 0, 0)
        keys.key(label, "z", 1, 40)
        assert keys.value_at(label, "z", 0.5) > 0
        keys.expression(g, "effect:threeD.scene:rotateZ", "20 + 30 * t")
        assert keys.value_at(g, "effect:threeD.scene:rotateZ", 1) == 50

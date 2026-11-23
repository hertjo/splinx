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


def test_line_in_space_follows_its_members(tmp_path):
    with sx.doc("space-line", 300, 200, out=str(tmp_path)):
        a = sx.circle(80, 80, 5, fill="#62667E")
        b = sx.circle(220, 140, 5, fill="#E8590C")
        space.place(a, z=60, face=True)
        space.place(b, z=-20, face=True)
        space.scene([a, b], tilt=55, turn=20)
        ln = space.line([a, b], width=1.5, color="#3B5BDB")
        fixed = space.line([(80, 80, 60), (150, 40, 0)], follow=False)
        assert ln != fixed
        keys.key(b, "x", 0, 0)
        keys.key(b, "x", 1, 30)
        assert keys.value_at(ln, "effect:threeD.line:/points/1/0", 1) == 250
        assert keys.value_at(ln, "effect:threeD.line:/points/0/2", 1) == 60

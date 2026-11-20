"""Text animators from Python: applied, keyed, and a wiggly one following the timeline."""
from splinx import draw as sx
from splinx.anim import textanim


def test_textanim(tmp_path):
    with sx.doc("textanim", 300, 120, out=str(tmp_path)):
        s = sx.session()
        title = s.ex("text.create", x=20, y=70, text="Hello", size=36)["id"]
        textanim.animate(title, end=0, shape="rampDown", opacity=0, y=12)
        textanim.key(title, "end", 0, 0, ease="linear")
        textanim.key(title, "end", 2, 100)
        assert s.ex("anim.valueAt", id=title, prop="effect:type.animate:/end", t=1) == 50.0
        other = s.ex("text.create", x=20, y=110, text="wobble", size=20)["id"]
        textanim.animate(other, wiggly=True, rotation=20)
        assert s.ex("anim.valueAt", id=other, prop="effect:type.animate:/time", t=1.5) == 1.5

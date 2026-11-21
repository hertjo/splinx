"""Dash offsets, gradient stops and effect colours keyed from Python."""
from splinx import draw as sx
from splinx.anim import keys


def test_dashes_gradients_and_effect_colours_take_keys(tmp_path):
    with sx.doc("paint", 200, 100, out=str(tmp_path)):
        s = sx.session()
        line = s.ex("shape.line", x1=10, y1=50, x2=190, y2=50, appearance={"fill": None, "stroke": "#3B5BDB", "width": 3})["id"]
        s.ex("stroke.set", ids=[line], dash=[8, 4])
        keys.key(line, "dashOffset", 0, 0, ease="linear")
        keys.key(line, "dashOffset", 2, -24)
        assert abs(keys.value_at(line, "dashOffset", 1) + 12) < 1e-9
        card = sx.rect(20, 20, 60, 40, fill="#3B5BDB", stroke=None)
        s.ex("paint.setFill", ids=[card.id], gradient={"stops": [{"offset": 0, "color": "#000000"}, {"offset": 1, "color": "#ffffff"}]})
        keys.key(card, "gradientStop:1", 0, 100, ease="linear")
        keys.key(card, "gradientStop:1", 1, 50)
        assert abs(keys.value_at(card, "gradientStop:1", 0.5) - 75) < 1e-6
        s.ex("effect.apply", ids=[card.id], effect="stylize.dropShadow", params={"color": "#000000"})
        keys.key(card, "effectColor:stylize.dropShadow:color", 0, "#000000")
        keys.key(card, "effectColor:stylize.dropShadow:color", 1, "#3b5bdb")

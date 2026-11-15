"""Small API promises that examples depend on."""
import numpy as np

from splinx import Session
from splinx import draw as sx
from splinx.anim.export import _caption_style


def test_names_of_the_animation_pack_are_on_sx():
    for name in ("ValueTo", "Animation", "camera_matrix", "Inset", "clip_polygon", "Item", "Morph", "parse_path",
                 "partial", "path_d", "resample"):
        assert getattr(sx, name, None) is not None, name


def test_a_placed_image_has_an_id(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    try:
        with sx.doc("img", 100, 100):
            p = sx.image(np.zeros((4, 4, 3), np.uint8), 10, 10, 40, 40)
            assert isinstance(p.id, int)
    finally:
        sx.session().close()
        sx._S = None


def test_caption_plates_on_off_or_coloured():
    assert _caption_style({"plate": True})["plate"] == "#000000"
    assert _caption_style({"plate": False})["plate"] is None
    assert _caption_style({"plate": "#16143C"})["plate"] == "#16143C"

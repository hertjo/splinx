"""Video safe areas (artboard.safeAreas, sx.safe_areas): the frame scaled about its centre."""
from splinx import draw as sx


def test_safe_areas_of_a_full_hd_frame(tmp_path):
    with sx.doc("safe", 1920, 1080, out=str(tmp_path)):
        a = sx.safe_areas()
        assert a["frame"] == (0, 0, 1920, 1080)
        assert a["action"] == (96, 54, 1728, 972)
        assert a["title"] == (192, 108, 1536, 864)
        assert a["center"] == (960, 540)
        hd = sx.safe_areas(action=93, title=90)
        assert hd["title"] == (96, 54, 1728, 972)

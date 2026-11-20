"""Shape keys from Python: outlines keyed and morphed, options, a clip group's path, the matching query."""
import pytest

from splinx import draw as sx
from splinx.anim import keys, shapekeys
from splinx.client import SplinxError

STAR = "M150 30 L168 76 L216 78 L178 108 L191 156 L150 129 L109 156 L122 108 L84 78 L132 76 Z"


def test_shape_keys_options_and_matching(tmp_path):
    with sx.doc("shapekeys", 300, 200, out=str(tmp_path)):
        blob = sx.circle(150, 100, 60, fill="#3B5BDB", stroke=None)
        assert shapekeys.key(blob, 0, ease="linear")["keys"] == 1
        shapekeys.key(blob, 2, STAR)
        mid = keys.value_at(blob, "path", 1)
        assert mid.startswith("M") and mid != STAR
        assert shapekeys.options(blob, linear=True)["linear"] is True
        assert shapekeys.options(blob)["linear"] is True
        assert shapekeys.options(blob, reset=True)["linear"] is False
        target = sx.rect(20, 20, 40, 40, fill="#E8590C")
        assert shapekeys.morph_to(blob, target, 2, 3)["keys"] == 2
        assert len(keys.listing()["tracks"][0]["keys"]) == 3
        m = shapekeys.match(STAR, blob, at=[0.5], spacing=0)
        assert m["anchors"] >= 10 and len(m["shapes"]) == 1
        bad = shapekeys.match(STAR, blob, first_vertex=True, spacing=0)
        assert m["crossings"] <= bad["crossings"]
        with pytest.raises(SplinxError, match="opacity mask"):
            shapekeys.mask_key(blob, 1)

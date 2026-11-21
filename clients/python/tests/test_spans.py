"""In and out points: an object exists only in its span; slide and sequence move spans and keys together."""
from splinx import draw as sx
from splinx.anim import keys


def test_spans_slide_and_sequence(tmp_path):
    with sx.doc("spans", 300, 200, out=str(tmp_path)):
        boxes = [sx.rect(20 + 60 * k, 20, 20, 20, fill="#3B5BDB", stroke=None) for k in range(3)]
        for b in boxes:
            keys.key(b, "x", 0, 0)
            keys.key(b, "x", 1, 40)
        assert keys.span(boxes[0], 0.5, 2)["spans"] == [{"id": boxes[0].id, "in": 0.5, "out": 2.0}]
        keys.slide(boxes[0], 1)
        assert keys.value_at(boxes[0], "x", 2) == 40
        r = keys.sequence(boxes[1:], overlap=0.5)
        assert [(sp["in"], sp["out"]) for sp in r["spans"]] == [(0.0, 1.0), (0.5, 1.5)]
        assert keys.span(boxes[0], remove=True)["spans"] == []

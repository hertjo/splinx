"""The document camera: keyed, fitted to objects, with depth and attached objects."""
from splinx import draw as sx
from splinx.anim import rig


def test_document_camera(tmp_path):
    with sx.doc("camera", 400, 200, out=str(tmp_path)):
        box = sx.rect(300, 100, 50, 50, fill="#3B5BDB", stroke=None)
        title = sx.rect(10, 10, 60, 20, fill="#16143C", stroke=None)
        rig.camera_key(0)
        assert rig.camera_fit(box, 2, margin=0)["zoom"] == 4
        rig.camera_depth(title, attached=True)
        at = rig.camera_at(2)
        assert at["center"] == [325.0, 125.0] and at["zoom"] == 4
        assert rig.camera_remove()["removed"]

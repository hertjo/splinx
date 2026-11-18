"""Variables from Python: bind objects, data sets from rows or CSV, apply one, batch one file per data set."""
import os

from splinx import draw as sx
from splinx import variables as var


def test_bind_data_sets_apply_and_batch(tmp_path):
    with sx.doc("vars", 300, 100, out=str(tmp_path)):
        s = sx.session()
        title = s.ex("text.create", x=20, y=50, text="Sample", size=18)["id"]
        dot = sx.circle(250, 50, 10, fill="#E8590C")
        var.bind(title, "title")
        var.bind(dot, "dot")
        r = var.data_sets([{"dataset": "a", "title": "Sample A", "dot": True},
                           {"dataset": "b", "title": "Sample, B", "dot": False}])
        assert r["dataSets"] == 2
        info = var.listing()
        assert [v["kind"] for v in info["variables"]] == ["text", "visibility"]
        assert info["dataSets"][1]["values"] == {"title": "Sample, B", "dot": False}
        var.apply("b")
        texts = s.ex("document.export", format="txt")
        import base64
        assert "Sample, B" in base64.b64decode(texts["dataBase64"]).decode()
        files = var.batch(str(tmp_path / "batch"), format="txt")
        assert [os.path.basename(f) for f in files] == ["a.txt", "b.txt"]
        assert open(files[0]).read().strip() == "Sample A"

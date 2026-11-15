import gzip
import json
import tempfile
from pathlib import Path

from splinx import draw as sx

with sx.doc("reference-file-format", 360, 200):
    sx.rect(40, 40, 120, 90, fill="#DDEFFA", stroke="#3B5BDB", width=1.5)
    sx.circle(250, 85, 48, fill="#FFE8CC", stroke="#E8590C", width=1.5)
    s = sx.session()

    folder = Path(tempfile.mkdtemp())
    s.ex("document.save", path=str(folder / "figure.splinx"), format="splinx", preview=True)
    s.ex("document.save", path=str(folder / "small.splinx"), format="splinx", compress=True)
    s.ex("document.save", path=str(folder / "old.splinx"), format="splinx", version=2)

    raw = (folder / "figure.splinx").read_bytes()
    top = json.loads(raw)
    print(top["format"], top["version"], top["generator"])        # splinx 3 Splinx 0.4.0
    print(sorted(top))     # ['document', 'format', 'generator', 'images', 'preview', 'version']
    print([layer["name"] for layer in top["document"]["layers"]])  # the layer tree, as JSON

    small = (folder / "small.splinx").read_bytes()
    print(small[:2] == b"\x1f\x8b", len(small) < len(raw))         # gzip magic bytes; smaller
    print(json.loads(gzip.decompress(small))["version"])           # 3
    print(json.loads((folder / "old.splinx").read_bytes())["version"])  # 2, for older versions of Splinx

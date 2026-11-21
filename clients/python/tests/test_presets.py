"""Animation presets: built-ins applied at a time, a motion saved and given to another object."""
from splinx import draw as sx
from splinx.anim import keys


def test_presets(tmp_path, monkeypatch):
    # a fresh engine whose support folder is a temporary one: saved presets go there
    monkeypatch.setenv("SPLINX_SUPPORT_DIR", str(tmp_path / "support"))
    monkeypatch.setattr(sx, "_S", None)
    with sx.doc("presets", 300, 200, out=str(tmp_path)):
        a = sx.rect(20, 20, 40, 40, fill="#3B5BDB", stroke=None)
        keys.apply_preset(a, "popIn", t=1)
        assert keys.value_at(a, "scale", 1) == 0
        b = sx.rect(120, 20, 40, 40, fill="#E8862A", stroke=None)
        keys.key(b, "y", 0, -20, ease="out")
        keys.key(b, "y", 0.5, 0)
        assert keys.save_preset(b, "Drop")["length"] == 0.5
        assert "Drop" in [p["name"] for p in keys.presets()]
        keys.apply_preset(a, "Drop", t=2, duration=1)
        assert keys.value_at(a, "y", 2) == -20 and keys.value_at(a, "y", 3) == 0
        keys.remove_preset("Drop")

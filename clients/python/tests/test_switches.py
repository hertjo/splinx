"""Timeline switches: solo, shy, label colours, eye and lock."""
from splinx import draw as sx
from splinx.anim import keys


def test_switches_set_and_read(tmp_path):
    with sx.doc("switches", 300, 200, out=str(tmp_path)):
        a = sx.rect(20, 20, 20, 20, fill="#3B5BDB", stroke=None)
        b = sx.rect(20, 120, 20, 20, fill="#E8862A", stroke=None)
        keys.key(a, "x", 0, 0)
        keys.key(a, "x", 1, 100)
        r = keys.switches(a, solo=True, label="teal")
        assert r["objects"][0]["solo"] is True and r["objects"][0]["label"] == "teal"
        keys.switches(b, shy=True, locked=True)
        keys.settings(hide_shy=True)
        every = keys.switches()
        assert len(every["objects"]) == 2 and every["hideShy"] is True
        assert keys.switches(b)["objects"][0]["locked"] is True
        keys.switches(a, label=None, solo=False)
        assert keys.switches(a)["objects"][0]["label"] is None

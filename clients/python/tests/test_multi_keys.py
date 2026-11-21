"""Editing many keys: move together, copy and paste onto another object, time-reverse, exponential scale."""
from splinx import draw as sx
from splinx.anim import keys


def test_keys_move_paste_reverse_and_scale(tmp_path):
    with sx.doc("multi", 300, 200, out=str(tmp_path)):
        a = sx.rect(20, 20, 20, 20, fill="#3B5BDB", stroke=None)
        b = sx.rect(20, 120, 20, 20, fill="#E8862A", stroke=None)
        keys.key(a, "x", 0, 0, ease="linear")
        keys.key(a, "x", 1, 100)
        assert keys.move_keys([(a, "x", 0), (a, "x", 1)], 0.5)["moved"] == 2
        assert keys.value_at(a, "x", 1.5) == 100
        keys.copy_keys([(a, "x", 0.5), (a, "x", 1.5)])
        keys.paste_keys(b, 2)
        assert keys.value_at(b, "x", 3) == 100
        keys.time_reverse([(b, "x", 2), (b, "x", 3)])
        assert keys.value_at(b, "x", 2) == 100 and keys.value_at(b, "x", 3) == 0
        keys.key(a, "scale", 0, 1, ease="linear")
        keys.key(a, "scale", 2, 9)
        keys.exponential_scale(a)
        assert abs(keys.value_at(a, "scale", 1) - 3) < 0.01

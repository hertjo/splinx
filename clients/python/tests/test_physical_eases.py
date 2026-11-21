"""The Timeline's physical eases from Python: keys eased by back, bounce and spring, and the per-frame easings of
the same names."""
from splinx import draw as sx
from splinx.anim import keys
from splinx.anim.timeline import EASINGS


def test_physical_eases_on_keys_match_the_python_easings(tmp_path):
    with sx.doc("eases", 200, 100, out=str(tmp_path)):
        dots = {}
        for k, name in enumerate(["back", "bounce", "spring"]):
            d = sx.circle(20, 20 + 30 * k, 4, fill="#3B5BDB", stroke=None)
            keys.key(d, "x", 0, 0, ease=name)
            keys.key(d, "x", 1, 100)
            dots[name] = d
        for name, d in dots.items():
            for u in (0.1, 0.35, 0.6, 0.85):
                assert abs(keys.value_at(d, "x", u) - 100 * EASINGS[name](u)) < 1e-6, (name, u)
        assert max(keys.value_at(dots["back"], "x", u / 100) for u in range(101)) > 109
        assert max(keys.value_at(dots["bounce"], "x", u / 100) for u in range(101)) <= 100 + 1e-9

"""splinx.math.prob examples: every example compiles and keeps the house rules (palette only, an Anim at 25 fps, no
file paths of its own); the README's transport tile draws within its budget."""
import pathlib
import py_compile
import re

import pytest

EX = pathlib.Path(__file__).resolve().parents[1] / "examples"
FILES = sorted((EX / "math" / "prob").glob("*.py"))


@pytest.mark.parametrize("path", FILES, ids=lambda p: p.name)
def test_example_compiles_and_follows_the_rules(path):
    py_compile.compile(str(path), doraise=True)
    src = path.read_text()
    assert "sx.Anim(" in src and "fps=25" in src
    assert "__file__" not in src
    for c in re.findall(r"#[0-9A-Fa-f]{6}\b", src):
        assert c.upper() in {"#08072A", "#ECE9FF", "#9C9AE8", "#1EAAF3", "#6B67EE", "#C9C6FF"}, c


def test_three_flagships_exist():
    names = {p.stem for p in FILES}
    assert {"flagship_mit", "flagship_dartmouth", "flagship_eth"} <= names


def test_transport_tile_draws(monkeypatch):
    import sys
    from splinx import draw as sx

    class Rec:
        q = []

        def queue(self, command, **params):
            self.q.append((command, params))
    r = Rec()
    monkeypatch.setattr(sx, "session", lambda: r)
    sx._check.begin(720, 549)
    sys.path.insert(0, str(EX))
    try:
        import readme_packs as R
        assert R.TILES[-1][0] == "Transport" and R.TILES[-1][1] == "splinx.math.prob"
        # one path per colour group of the logo the word flows into (never one per particle)
        groups = len(set(R._transport_data()["group"].tolist()))
        for t in (1.0, 3.0, 5.5):
            r.q.clear()
            R.transport(t, 10, 10, 190, 80)
            assert 1 <= len([1 for c, _ in r.q if c == "path.create"]) <= groups
        boxes = R.boxes()
        assert len(boxes) == len(R.TILES) and boxes[-1][2] == boxes[0][2], "every tile the same size"
    finally:
        sys.path.remove(str(EX))

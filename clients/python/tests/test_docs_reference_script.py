"""The command reference generator (docs-site/scripts/reference.py) writes example code and prose that stay right."""
import importlib.util
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parents[3] / "docs-site" / "scripts" / "reference.py"


@pytest.fixture(scope="module")
def ref():
    if not SCRIPT.exists():
        pytest.skip("no docs site in this checkout")
    spec = importlib.util.spec_from_file_location("docs_reference", SCRIPT)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def test_a_dollar_string_stays_a_string(ref):
    assert ref.py("$rect") == "rect", "a stored id is the variable"
    assert ref.py("$E = mc^2$") == '"$E = mc^2$"', "LaTeX is a string, not a variable"
    assert ref.py(r"$\sqrt{\pi}$") == r'"$\\sqrt{\\pi}$"'


def test_formulas_in_prose_keep_their_braces(ref):
    out = ref.esc("stops follow $e^{-r^2/2}$ → {changed} for `a{b}` <file>")
    assert "$e^{-r^2/2}$" in out
    assert r"\{changed\}" in out and "`a{b}`" in out and "&lt;file&gt;" in out


def test_python_keywords_are_passed_as_a_dict(ref):
    src = ref.call_src(None, "connector.create", {"from": "$a", "to": "$b", "global": True})
    assert src == 's.ex("connector.create", **{"from": a}, to=b, **{"global": True})'
    compile(src, "call", "exec")
    anchors = ref.py([{"x": 1, "in": [0, 0]}, {"x": 2}])
    assert anchors == '[{"x": 1, "in": [0, 0]}, dict(x=2)]'


def test_every_reference_example_compiles():
    import re

    pages = SCRIPT.parents[1] / "content" / "docs" / "reference"
    if not pages.exists():
        pytest.skip("no docs site in this checkout")
    blocks = 0
    bad = []
    for f in sorted(pages.rglob("*.mdx")):
        text = f.read_text()
        for m in re.finditer(r"^```python\n(.*?)^```", text, re.S | re.M):
            blocks += 1
            try:
                compile(m.group(1), f.name, "exec")
            except SyntaxError as e:
                line = text[: m.start()].count("\n") + 1 + (e.lineno or 0)
                bad.append(f"{f.relative_to(pages)}:{line}: {e.msg}")
    assert blocks > 500
    assert not bad, "Python examples that don't parse:\n" + "\n".join(bad)

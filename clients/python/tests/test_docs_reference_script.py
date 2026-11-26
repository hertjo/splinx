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


def test_kept_results_keep_the_engines_key_order(ref):
    import json

    results = {"color.convert": {"ok": True, "result": {"model": "cmyk", "hex": "#1eaaf3", "deltaE": 2.9}, "picture": False},
               "anim.add": {"ok": True, "result": {"set": 1, "at": [{"t": 0, "id": 3}]}, "picture": True}}
    kept = json.loads(ref.examples_text(results))
    assert list(kept) == ["anim.add", "color.convert"], "the commands in order"
    assert list(kept["color.convert"]["result"]) == ["model", "hex", "deltaE"], "a result's keys as returned"
    assert list(kept["anim.add"]["result"]["at"][0]) == ["t", "id"]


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


def _parses_as_signature(block: str) -> bool:
    """A Python library page's signature block (``class sx.Anim(*args, **kw)``, ``splinx.x.f(a: int = 1) -> dict``):
    valid as the head of a ``def``."""
    import re

    m = re.fullmatch(r"(?:class |async def |def )?([\w.]+)(\(.*\))(\s*->.*)?", block.strip(), re.S)
    if not m:
        return False
    for src in (f"def {m.group(1).split('.')[-1]}{m.group(2)}{m.group(3) or ''}: ...", m.group(1) + m.group(2)):
        try:
            compile(src, "signature", "exec")
            return True
        except SyntaxError:
            pass
    return False


def test_every_python_library_block_parses():
    """Every ```python block on the Python library pages parses (signature blocks as the head of a def): pseudo-code
    cheat sheets are fenced as text (python_reference.py does so for a docstring block that isn't Python)."""
    import re

    pages = SCRIPT.parents[1] / "content" / "docs" / "python"
    if not pages.exists():
        pytest.skip("no docs site in this checkout")
    blocks = 0
    bad = []
    for f in sorted(pages.rglob("*.mdx")):
        text = f.read_text()
        for m in re.finditer(r"^```python[^\n]*\n(.*?)^```", text, re.S | re.M):
            blocks += 1
            try:
                compile(m.group(1), f.name, "exec")
            except SyntaxError as e:
                if _parses_as_signature(m.group(1)):
                    continue
                line = text[: m.start()].count("\n") + 1 + (e.lineno or 0)
                bad.append(f"{f.relative_to(pages)}:{line}: {e.msg}")
    assert blocks > 1000
    assert not bad, "Python blocks that don't parse (fence pseudo-code as text):\n" + "\n".join(bad)


def test_a_docstring_block_that_is_not_python_is_text():
    script = SCRIPT.with_name("python_reference.py")
    if not script.exists():
        pytest.skip("no docs site in this checkout")
    spec = importlib.util.spec_from_file_location("docs_python_reference", script)
    ref = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(ref)
    doc = "Overview.\n\n    a = f(1)\n\nCheat sheet:\n\n    sb.plan()  sb.sigma()\n"
    out = ref.doc_md(doc)
    assert "```python\na = f(1)\n```" in out and "```text\nsb.plan()  sb.sigma()\n```" in out

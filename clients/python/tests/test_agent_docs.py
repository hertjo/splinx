"""The agent workspace's instructions and skills (crates/engine/src/agent) and the session guide name only API that
exists: every ``sx.<name>``, ``chem.<name>``, ``sm.<name>`` and ``sp.<name>`` they mention resolves, the textbook reactions and easings they name
are real, their Python blocks compile, and the static-figure skill's example draws cleanly."""
import re
from pathlib import Path

import pytest

import splinx.chem as chem
import splinx.math as sm
import splinx.math.prob as sp
from splinx import draw as sx

ROOT = Path(__file__).resolve().parents[3]
DOCS = sorted((ROOT / "crates/engine/src/agent").rglob("*.md")) + [ROOT / "crates/engine/src/agent_guide.md"]
NAME = re.compile(r"\b(sx|chem|sm|sp)\.([A-Za-z_]\w*(?:\.[A-Za-z_]\w*)*)")
CODE = re.compile(r"```python\n(.*?)```", re.S)
SPAN = re.compile(r"`([^`\n]+)`")


def _code(text: str) -> str:
    """What the text shows as code: fenced blocks and inline spans."""
    return "\n".join(CODE.findall(text) + SPAN.findall(text))


def _resolve(root, dotted: str):
    obj = root
    for part in dotted.split("."):
        obj = getattr(obj, part)
    return obj


def test_the_docs_are_found():
    names = {p.name for p in DOCS}
    assert {"project.md", "splinx-figures.md", "splinx-animation.md", "splinx-motion.md", "splinx-chemistry.md", "splinx-math.md",
            "splinx-math-prob.md", "splinx-slides.md", "splinx-3d.md",
            "agent_guide.md"} <= names, names


@pytest.mark.parametrize("path", DOCS, ids=lambda p: p.name)
def test_every_api_name_exists(path):
    missing = []
    for root, dotted in NAME.findall(_code(path.read_text())):
        # attributes of results (U.flat, rxn.draw) aren't named through sx / chem
        try:
            _resolve({"sx": sx, "chem": chem, "sm": sm, "sp": sp}[root], dotted)
        except AttributeError:
            missing.append(f"{root}.{dotted}")
    assert not missing, f"{path.name}: {sorted(set(missing))}"


@pytest.mark.parametrize("path", DOCS, ids=lambda p: p.name)
def test_named_textbooks_and_easings_exist(path):
    text = path.read_text()
    from splinx.chem.textbooks import NAMES
    for call in re.findall(r"chem\.textbook\(([^)]*)\)", text):
        for name in re.findall(r'"([^"]+)"', call):
            assert name in NAMES, f"{path.name}: textbook {name!r}"
    for name in re.findall(r'ease="([^"]+)"', text) + re.findall(r"`(\w+)` for", text):
        if name in ("linear", "smooth") or "_" in name:
            assert name in sx.EASINGS, f"{path.name}: easing {name!r}"


@pytest.mark.parametrize("path", DOCS, ids=lambda p: p.name)
def test_python_blocks_compile(path):
    for i, block in enumerate(CODE.findall(path.read_text())):
        compile(block, f"{path.name}[{i}]", "exec")


def test_the_figure_skill_example_draws_cleanly(tmp_path, monkeypatch, capsys):
    block = CODE.findall((ROOT / "crates/engine/src/agent/skills/splinx-figures.md").read_text())[0]
    monkeypatch.setattr(sx, "OUT", str(tmp_path))
    exec(compile(block, "splinx-figures.md", "exec"), {})
    out = capsys.readouterr().out
    assert (tmp_path / "sine.pdf").is_file()
    assert "clean" in out, out

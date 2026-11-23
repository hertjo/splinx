"""Glyph identities are shared with the engine: `equation.glyphs` (crates/engine/src/tex.rs) reports the same ids as
``splinx.tex.render`` for the corpus in crates/engine/tests/data/glyph_ids.json, which the engine's tests check too."""
import json
import shutil
from pathlib import Path

import pytest

from splinx import tex

FIXTURE = Path(__file__).resolve().parents[3] / "crates" / "engine" / "tests" / "data" / "glyph_ids.json"
TOOLS = shutil.which("tectonic") and shutil.which("pdftocairo")


def test_the_glyph_id_hash_is_pinned():
    # the engine's tests check the same value (tex::tests::reads_pdftocairo_svg)
    assert tex._glyph_id("M 0 0 L 2 0 L 2 -5 Z") == "55c906b8393f"


@pytest.mark.skipif(not TOOLS, reason="needs tectonic and pdftocairo")
@pytest.mark.skipif(not FIXTURE.exists(), reason="outside the repository")
def test_glyph_ids_match_the_engine_corpus():
    want = json.loads(FIXTURE.read_text())
    for src, ids in want.items():
        assert [g["id"] for g in tex.render(src)["glyphs"]] == ids, src

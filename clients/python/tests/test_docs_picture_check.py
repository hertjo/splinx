"""The reference's picture check (docs-site/scripts/picture_check.py) catches blank pictures and copies on a page."""
import importlib.util
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parents[3] / "docs-site" / "scripts" / "picture_check.py"


@pytest.fixture(scope="module")
def check():
    if not SCRIPT.exists():
        pytest.skip("no docs site in this checkout")
    spec = importlib.util.spec_from_file_location("docs_picture_check", SCRIPT)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def _picture(path, dots=(), size=(400, 150)):
    from PIL import Image, ImageDraw
    im = Image.new("RGB", size, "white")
    d = ImageDraw.Draw(im)
    for x, y, r, c in dots:
        d.ellipse((x - r, y - r, x + r, y + r), fill=c)
    im.save(path, "WEBP")
    return path


def test_blank_and_duplicate_pictures_are_found(check, tmp_path):
    blank = _picture(tmp_path / "blank.webp")
    hair = _picture(tmp_path / "hair.webp", [(200, 75, 1, "#4757D6")])
    dot = _picture(tmp_path / "dot.webp", [(60, 75, 20, "#4757D6")])
    same = _picture(tmp_path / "same.webp", [(60, 75, 20, "#4757D6")])
    moved = _picture(tmp_path / "moved.webp", [(300, 75, 20, "#4757D6")])
    orange = _picture(tmp_path / "orange.webp", [(60, 75, 20, "#C4701F")])
    found = check.problems({"keys": [("blank", blank), ("hair", hair), ("dot", dot), ("same", same),
                                     ("moved", moved), ("orange", orange)]})
    assert any(p.startswith("blank: blank ") for p in found)
    assert any(p.startswith("blank: hair ") for p in found), "a hairline on an empty page is still blank"
    assert any(p.startswith("duplicate: same ") and "as dot" in p for p in found)
    assert not any(" moved " in p or " orange " in p for p in found), "a moved or recoloured dot is a different picture"


def test_the_same_picture_on_another_page_is_fine(check, tmp_path):
    a = _picture(tmp_path / "a.webp", [(60, 75, 20, "#4757D6")])
    b = _picture(tmp_path / "b.webp", [(60, 75, 20, "#4757D6")])
    assert check.problems({"one": [("a", a)], "two": [("b", b)]}) == []


def test_known_names_skip_comments(check, tmp_path):
    f = tmp_path / "known.txt"
    f.write_text("# why\nselect.set   # looks like select.nextAbove\n\nobject.rotate\n")
    assert check.known(f) == {"select.set", "object.rotate"}

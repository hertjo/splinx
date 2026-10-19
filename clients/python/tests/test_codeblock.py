"""Code blocks: the tokenizer, and the typeset block."""
from splinx import draw as sx
from splinx.codeblock import THEME, tokens
from splinx.morph import capture

SRC = '''@cache
def f(x, n=3):  # a comment
    s = "it's #1"
    return max(x ** n, 0.5e-3) if x else None
'''


def test_tokens_cover_the_source_and_classify_it():
    toks = tokens(SRC)
    assert "".join(t for _, t in toks) == SRC
    kinds = {t: k for k, t in toks}
    assert kinds["def"] == "keyword" and kinds["f"] == "definition" and kinds["@cache"] == "decorator"
    assert kinds["# a comment"] == "comment" and kinds['"it\'s #1"'] == "string"
    assert kinds["max"] == "builtin" and kinds["0.5e-3"] == "number" and kinds["3"] == "number"
    assert kinds["None"] == "keyword" and kinds["return"] == "keyword"
    plain = dict((t, k) for k, t in tokens("def f(x)", language="plain"))
    assert plain["def"] == "text" and plain["f"] == "text"
    assert [k for k, _ in tokens("x = '''a\nb''' + y")][4] == "string", "triple quotes span lines"


def test_the_block_is_coloured_and_one_shape_per_glyph_when_captured():
    items = capture(lambda: sx.code(SRC, 10, 10, 9)).items
    fills = {it.look["fill"] for it in items}
    assert THEME["keyword"] in fills and THEME["string"] in fills and THEME["comment"] in fills
    assert THEME["panel"] in fills and THEME["lineno"] in fills
    glyphs = [it for it in items if it.look["fill"] != THEME["panel"]]
    assert len(glyphs) > 60, "a shape per character"
    box = capture(lambda: sx.code(SRC, 10, 10, 9, numbers=False, panel=False)).bbox()
    assert box[0] >= 10 and box[1] >= 10

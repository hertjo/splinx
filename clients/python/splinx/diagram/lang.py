"""Three small languages that describe a diagram in text, compiled into a diagram that the optimiser lays out.

A diagram is written as three programs: a **Domain** (what kinds of things there are and how they may relate), a
**Substance** (the things of one diagram and the facts about them) and a **Style** (how each kind of thing and each
fact is drawn). This module parses them and compiles the trio onto :class:`~splinx.diagram.core.Penrose`, so one
Style can draw many Substances, such as every set diagram or every graph of a course. Bundled domains (sets, graphs,
linear algebra, geometry and more) mean that often only the Substance needs writing.

    D = sx.penrose(domain, substance, style, seed=1)     # the text of the three programs in, a solved diagram out
    sx.add(D)

**Domain**: ``type Set``, ``type Vector <: Point`` (subtypes), ``predicate Subset(Set s1, Set s2)``,
``function Intersection(Set a, Set b) -> Set``, ``constructor``s, comments ``--`` and ``//``.

**Substance**: ``Set A, B, C``, ``Subset(B, A)``, ``C := Intersection(A, B)``, ``Label A $A$`` (LaTeX) or
``Label A "A"``, ``AutoLabel All`` (each name its label).

**Style**: an optional ``canvas { width = 800  height = 700 }`` and blocks

    forall Set x { x.icon = Circle { r: ?  fillColor: rgba(0.1, 0.6, 0.9, 0.3) }
                   x.text = Equation { string: x.label  fontSize: "22px" }
                   ensure contains(x.icon, x.text)
                   encourage near(x.text, x.icon) }
    forall Set x; Set y where Subset(x, y) { ensure contains(y.icon, x.icon, 5)  layer x.icon above y.icon }

Coordinates in a Style put the origin at the canvas centre, with y up. Values: numbers, ``?`` (free), strings,
``#rrggbb`` / ``rgba(r, g, b, a)`` (0–1), vectors ``(x, y)``, paths
(``x.icon.r``, ``x.label``), arithmetic (addition, subtraction, multiplication, division, unary minus) and computations (``norm``, ``vdist``, ``max``, ``min``,
``sqrt``, ``abs``, ``cos``, ``sin``, ``unit``, ``rot90``, ``dot``). Shapes and their parameters are: Circle (center, r),
Rectangle (center, width, height, cornerRadius), Ellipse (center, rx, ry), Line / Arrow (start, end), Polygon /
Polyline (points: each fixed, ``(?, ?)`` or computed, so a face follows its vertices), Path (``d``: the path
helpers, :mod:`splinx.diagram.paths`), Equation / Text (string, fontSize, center), with fillColor, strokeColor,
strokeWidth, strokeDasharray, ``endArrowhead`` / ``startArrowhead`` and ``midArrowhead`` (an oriented edge).
Later blocks override what earlier ones set; ``override`` and ``delete`` are accepted.

Beyond the basics: indexed Substance (``Vertex v_i for i in [0, 5]``, ``… for i in [0, 5], j in
[0, 5] where j == (i + 1) % 6``), ``symmetric predicate``, ``notation``, number and string literals; Style
namespaces (``global { … }``), typed declarations, locals, ``with``, ``collect … into xs … foreach …`` with
``listof f from xs`` / ``numberof xs``, ``match_id`` / ``match_total``, ``x has math label``, ``?[init]``, free
numbers (``g = ?``), indexing (``v[0]``), ``ensure a < b``; matches de-duplicated (the same Substance statements
and objects make one match) and layering solved as one order.

3D: free points in space (``vec3 q = (?, ?, ?)``), matrices (``R * q``), ``lookAt``, ``perspective``,
``project`` / ``projectList`` (:mod:`splinx.diagram.linalg`), names read inside their own namespace, ``canvas.width``,
``random`` sampled once per seed, ``ensureOnCanvas: false``. Two extensions: ``depth:`` (shapes drawn far to near)
and ``params.name`` (read live from ``D.params``: a camera turns without solving again).

Curves (:mod:`splinx.diagram.curves`): tangents, normals, curvatures, turning number, offset and evolute curves,
energies and the constraints isConvex, isEquilateral…; ``layout = [round, dent]`` with ``ensure … in round``:
stages solved in turn; layering without the keyword (``a above b``); TeX backslashes kept in strings.

Every computation, constraint and objective of the Style language's library is here by its name: geometric queries
(:mod:`splinx.diagram.queries`: signed distance, closest and silhouette points, rays, shape distance), colours (hsva,
sampleColor, setOpacity), random values drawn once per seed (that still follow their arguments), and the rest.
Shapes: Group (``shapes``, ``clipPath: clip(s)``), Image (``href``, read from ``base``), ``rotation`` and every
arrowhead style; ``concat`` joins lists (an extension).
"""
from __future__ import annotations

import itertools
import os
import re

import numpy as np

from . import ad
from .curves import FUNCTIONS as CURVES
from .queries import FUNCTIONS as QUERIES
from .linalg import FUNCTIONS as LINALG
from .paths import HELPERS, PathData, Seg
from .shapes import FreeInit

__all__ = ["parse_domain", "parse_substance", "parse_style", "penrose", "bundled", "DOMAINS", "PenroseError"]


class Local:
    """A match's local variable (``x = …`` inside a block): its own object, ``@block.match``."""

    def __init__(self, lid: str, name: str):
        self.lid, self.name = lid, name


class Collection(list):
    """The objects a ``collect … into xs`` gathered."""


def _resolve(path, env):
    """A path with a local variable at its head made absolute: (lid, name, …)."""
    head = env.get(path[0]) if isinstance(path[0], str) else None
    return (head.lid, head.name) + tuple(path[1:]) if isinstance(head, Local) else tuple(path)


class PenroseError(ValueError):
    """The error raised when a Domain, Substance or Style program can't be read or compiled, naming the line."""


# ---------------------------------------------------------------- tokens
_TOKEN = re.compile(r"""
    (?P<ws>[ \t\r]+) | (?P<nl>\n) | (?P<comment>(--|//)[^\n]*|/\*.*?\*/) |
    (?P<num>\d+\.\d*(?:[eE][-+]?\d+)?|\.\d+(?:[eE][-+]?\d+)?|\d+(?:[eE][-+]?\d+)?) |
    (?P<str>"(?:[^"\\]|\\.)*") | (?P<tex>\$[^$]*\$) | (?P<color>\#[0-9A-Fa-f]{3,8}\b) |
    (?P<op>:=|<:|->|==|<=|>=|!=|&&|\|\||[{}()\[\],;:.=+\-*/^?<>!%~]) | (?P<name>[^\W\d][\w']*)
""", re.X | re.S)


def _tokens(text: str):
    out, line = [], 1
    pos = 0
    while pos < len(text):
        m = _TOKEN.match(text, pos)
        if not m:
            raise PenroseError(f"line {line}: can't read {text[pos:pos + 20]!r}")
        kind = m.lastgroup
        val = m.group()
        if kind == "nl":
            out.append(("nl", "\n", line))
            line += 1
        elif kind == "comment":
            line += val.count("\n")
        elif kind != "ws":
            out.append((kind, val, line))
        pos = m.end()
    out.append(("eof", "", line))
    return out


class _Stream:
    def __init__(self, tokens, skip_nl=True):
        self.t = [x for x in tokens if not (skip_nl and x[0] == "nl")]
        self.i = 0

    def peek(self, k=0):
        return self.t[min(self.i + k, len(self.t) - 1)]

    def next(self):
        tok = self.t[self.i]
        self.i += 1
        return tok

    def at(self, val):
        return self.peek()[1] == val

    def eat(self, val=None, kind=None):
        tok = self.peek()
        if (val is not None and tok[1] != val) or (kind is not None and tok[0] != kind):
            want = val if val is not None else kind
            raise PenroseError(f"line {tok[2]}: expected {want!r}, found {tok[1] or 'the end'!r}")
        return self.next()

    def maybe(self, val):
        if self.at(val):
            return self.next()
        return None


# ---------------------------------------------------------------- Domain
class Domain:
    """Types (with their supertypes), predicates and functions (argument types; functions' result type)."""

    def __init__(self):
        self.types: dict[str, str | None] = {}
        self.predicates: dict[str, list] = {}
        self.functions: dict[str, tuple] = {}
        self.symmetric: set[str] = set()
        self.notations: list[tuple] = []      # (pattern, replacement) Substance sugar

    def is_a(self, t: str, want: str) -> bool:
        seen = set()
        while t is not None and t not in seen:
            if t == want:
                return True
            seen.add(t)
            t = self.types.get(t)
        return False


def parse_domain(text: str) -> Domain:
    """Parse the text of a Domain program into its types, predicates and functions."""
    d = Domain()
    s = _Stream(_tokens(text))
    while not s.at(""):
        tok = s.next()
        kw = tok[1]
        if kw == "type":
            name = s.eat(kind="name")[1]
            sup = s.eat(kind="name")[1] if s.maybe("<:") else None
            d.types[name] = sup
            if s.maybe("("):   # a type with parameters: skip them
                while not s.maybe(")"):
                    s.next()
        elif kw in ("predicate", "function", "constructor") or (kw == "symmetric" and s.at("predicate")):
            if kw == "symmetric":
                kw = s.next()[1]
            symmetric = tok[1] == "symmetric"
            name = s.eat(kind="name")[1]
            if symmetric:
                d.symmetric.add(name)
            args = []
            s.eat("(")
            while not s.at(")"):
                t = s.eat(kind="name")[1]
                if s.peek()[0] == "name":
                    s.next()   # the argument's name
                args.append(t)
                s.maybe(",")
            s.eat(")")
            if kw == "predicate":
                d.predicates[name] = args
            else:
                res = s.eat(kind="name")[1] if s.maybe("->") else None
                if res and s.peek()[0] == "name" and s.peek(1)[1] not in ("(",) and s.peek()[1] not in (
                        "type", "predicate", "function", "constructor", "notation", "symmetric"):
                    s.next()   # a named result
                d.functions[name] = (args, res)
        elif kw == "notation":   # notation "{ a, b }" ~ "MakeSegment(a, b)"
            lhs = s.eat(kind="str")[1][1:-1]
            s.eat("~")
            rhs = s.eat(kind="str")[1][1:-1]
            d.notations.append(_notation(lhs, rhs))
        elif tok[0] == "eof":
            break
        else:
            raise PenroseError(f"line {tok[2]}: a Domain declares type, predicate, function or constructor, not {kw!r}")
    return d


def _notation(lhs: str, rhs: str):
    """A Substance rewrite for ``notation "lhs" ~ "rhs"``: the words of ``lhs`` that appear in ``rhs`` are its
    variables; everything else must appear as written (spacing free)."""
    rhs_words = set(re.findall(r"[A-Za-z_]\w*", rhs))
    out, names = [], []
    for part in re.findall(r"[A-Za-z_]\w*|\S", lhs):
        if part in rhs_words and re.fullmatch(r"[A-Za-z_]\w*", part):
            out.append(r"([A-Za-z_][\w']*)")
            names.append(part)
        else:
            out.append(re.escape(part))
    pattern = re.compile(r"\s*".join(out))

    def sub(m):
        values = dict(zip(names, m.groups()))
        return re.sub(r"[A-Za-z_]\w*", lambda w: values.get(w.group(), w.group()), rhs)
    return pattern, sub


_RANGE = re.compile(r"([A-Za-z_]\w*)\s+in\s+\[\s*(-?\d+)\s*,\s*(-?\d+)\s*\]")


def _condition(text: str):
    """A Substance ``where`` condition (== != < > && || ! % mod ^ + - * /) as a Python function of the indices."""
    py = text.replace("&&", " and ").replace("||", " or ").replace("^", "**")
    py = re.sub(r"!(?!=)", " not ", py)
    py = re.sub(r"\bmod\b", "%", py)
    py = re.sub(r"\btrue\b", "True", py)
    py = re.sub(r"\bfalse\b", "False", py)
    code = compile(py, "<where>", "eval")
    return lambda env: bool(eval(code, {"__builtins__": {}}, env))


def _expand_substance(text: str, domain) -> str:
    """Notation rewritten, and indexed statements expanded: ``Vertex v_i for i in [0, 5]`` becomes v_0 … v_5;
    ``Edge e_i := MakeEdge(v_i, v_j) for i in [0, 5], j in [0, 5] where j == (i + 1) % 6``."""
    out = []
    for n, line in enumerate(text.split("\n"), 1):
        for pattern, sub in domain.notations:
            line = pattern.sub(sub, line)
        m = re.search(r"\s+for\s+(?=[A-Za-z_]\w*\s+in\s+\[)", line.split("--")[0])
        if not m:
            out.append(line)
            continue
        stmt, rest = line[:m.start()], line[m.end():]
        cond = None
        if re.search(r"\bwhere\b", rest):
            rest, cond_text = re.split(r"\bwhere\b", rest, maxsplit=1)
            try:
                cond = _condition(cond_text.split("--")[0].strip())
            except SyntaxError:
                raise PenroseError(f"line {n}: can't read the condition {cond_text.strip()!r}") from None
        ranges = _RANGE.findall(rest)
        if not ranges:
            raise PenroseError(f"line {n}: expected i in [a, b] after for")
        names = [r[0] for r in ranges]
        word = re.compile(r"\b([A-Za-z][\w']*?)_(%s)\b" % "|".join(map(re.escape, names)))
        for combo in itertools.product(*[range(int(a), int(b) + 1) for _, a, b in ranges]):
            env = dict(zip(names, combo))
            if cond is not None and not cond(env):
                continue
            out.append(word.sub(lambda w: f"{w.group(1)}_{env[w.group(2)]}", stmt))
    return "\n".join(out)


# ---------------------------------------------------------------- Substance
class Substance:
    """A parsed Substance program, holding its objects, facts and labels.

    Objects map a name to a type, facts are (predicate, argument names), and labels map a name to (text, is LaTeX)."""

    def __init__(self):
        self.objects: dict[str, str] = {}
        self.facts: list[tuple] = []
        self.labels: dict[str, tuple] = {}
        self.defined: dict[str, tuple] = {}


def parse_substance(text: str, domain: Domain) -> Substance:
    """Parse the text of a Substance program against its Domain into objects, facts and labels."""
    sub = Substance()
    s = _Stream(_tokens(_expand_substance(text, domain)), skip_nl=False)
    auto = False

    def skip_nl():
        while s.at("\n"):
            s.next()

    skip_nl()
    while not s.at(""):
        tok = s.peek()
        if tok[0] == "name" and tok[1] in domain.types and s.peek(1)[0] == "name":
            t = s.next()[1]
            while True:
                name = s.eat(kind="name")[1]
                sub.objects[name] = t
                if s.maybe(":="):
                    sub.defined[name] = _substance_call(s)
                if not s.maybe(","):
                    break
        elif tok[1] == "Label":
            s.next()
            name = s.eat(kind="name")[1]
            lab = s.next()
            if lab[0] == "tex":
                sub.labels[name] = (lab[1], True)
            elif lab[0] == "str":
                sub.labels[name] = (lab[1][1:-1], False)
            else:
                raise PenroseError(f"line {lab[2]}: a Label is $LaTeX$ or \"text\"")
        elif tok[1] == "AutoLabel":
            s.next()
            while not s.at("\n") and not s.at(""):
                s.next()
            auto = True
        elif tok[1] == "NoLabel":
            s.next()
            while not s.at("\n") and not s.at(""):
                name = s.next()[1]
                sub.labels.pop(name, None)
        elif tok[1] == "Let":
            s.next()
            name = s.eat(kind="name")[1]
            s.eat(":=")
            call = _substance_call(s)
            res = domain.functions.get(call[0], ([], None))[1]
            sub.objects[name] = res or "?"
            sub.defined[name] = call
        elif tok[0] == "name" and s.peek(1)[1] == ":=":
            name = s.next()[1]
            s.next()
            call = _substance_call(s)
            sub.defined[name] = call
            if name not in sub.objects:   # its type: the function's result type
                sub.objects[name] = domain.functions.get(call[0], ([], None))[1] or "?"
        elif tok[0] == "name" and s.peek(1)[1] == "(":
            pred, args = _substance_call(s)
            if pred not in domain.predicates:
                raise PenroseError(f"line {tok[2]}: {pred!r} isn't a predicate of the Domain")
            sub.facts.append((pred, args))
        else:
            raise PenroseError(f"line {tok[2]}: can't read {tok[1]!r} in the Substance")
        if not (s.at("\n") or s.at("") or s.maybe(";")):
            raise PenroseError(f"line {s.peek()[2]}: one statement per line")
        skip_nl()
    if auto:
        for name in sub.objects:
            sub.labels.setdefault(name, (f"${name}$", True))
    return sub


def _substance_call(s):
    name = s.eat(kind="name")[1]
    s.eat("(")
    args = []
    while not s.at(")"):
        tok = s.next()
        if tok[0] not in ("name", "num", "str"):
            raise PenroseError(f"line {tok[2]}: can't read {tok[1]!r} as an argument")
        args.append(tok[1])   # an object, or a number or "string" literal
        s.maybe(",")
    s.eat(")")
    return name, args


# ---------------------------------------------------------------- Style
class Block:
    """A Style block: ``forall`` declarations [(type, variable)] (``with`` ones too), ``where`` clauses, statements;
    a ``collect`` gathers the matches of one variable ``into`` a list for each ``foreach`` match; a namespace
    (``global { … }``) has no variables."""

    def __init__(self, decls, where, body, collect=None, foreach=(), namespace=None):
        self.decls, self.where, self.body = decls, where, body
        self.collect, self.foreach, self.namespace = collect, list(foreach), namespace


class Style:
    def __init__(self):
        self.canvas = {"width": 800.0, "height": 700.0}
        self.blocks: list[Block] = []
        self.layout: list[str] = []


KEYWORDS = ("forall", "collect", "canvas", "layout", "import", "where", "with", "foreach", "into")
# Penrose's typed declarations (``scalar x = 1``, ``shape s = Circle {}``): the type is read and dropped
TYPE_WORDS = {"scalar", "int", "bool", "string", "path", "color", "file", "style", "shape", "vec2", "vec3", "vec4",
              "mat2x2", "mat3x3", "mat4x4", "vector", "vectorV", "matrix", "list", "tuple", "pathData", "num",
              "float", "colorType", "listV", "tupV", "lListV", "LListV", "matrixV", "ptListV"}


def _parse_decls(s):
    """``Type a, b; Type c`` read as [(type, variable)]."""
    decls = []
    while True:
        t = s.eat(kind="name")[1]
        decls.append((t, s.eat(kind="name")[1]))
        while s.at(",") and s.peek(1)[0] == "name" and (s.peek(2)[0] != "name" or s.peek(2)[1] in KEYWORDS):
            s.next()
            decls.append((t, s.next()[1]))
        if not (s.at(";") and s.peek(1)[0] == "name" and s.peek(2)[0] == "name"):
            break
        s.next()
    return decls


def _parse_where(s):
    """``P(a, b) as e``, ``w := F(u, v)``, ``x has math label``, separated by ; or ,."""
    where = []
    while True:
        if s.peek()[0] == "name" and s.peek(1)[1] == "has":
            v = s.next()[1]
            s.next()
            kind = s.next()[1] if s.peek()[1] in ("math", "text") else "any"
            s.eat("label")
            where.append(("__has", [v], None, kind))
        else:
            target = None
            if s.peek()[0] == "name" and s.peek(1)[1] == ":=":   # w := Add(u, v): a defined object
                target = s.next()[1]
                s.next()
            pred = s.eat(kind="name")[1]
            s.eat("(")
            args = []
            while not s.at(")"):
                args.append(s.next()[1])
                s.maybe(",")
            s.eat(")")
            alias = s.eat(kind="name")[1] if s.maybe("as") else None   # P(a, b) as e: e names this match
            where.append((pred, args, target, alias))
        if not ((s.at(";") or s.at(",")) and s.peek(1)[0] == "name" and s.peek(1)[1] not in KEYWORDS):
            s.maybe(";")
            break
        s.next()
    return where


def parse_style(text: str) -> Style:
    """Parse the text of a Style program into its canvas, namespaces and blocks."""
    st = Style()
    s = _Stream(_tokens(text))
    while not s.at(""):
        tok = s.peek()
        if tok[1] == "canvas":
            s.next()
            s.eat("{")
            while not s.maybe("}"):
                if s.peek()[1] in TYPE_WORDS and s.peek(1)[0] == "name":
                    s.next()
                key = s.eat(kind="name")[1]
                if not (s.maybe("=") or s.maybe(":")):
                    raise PenroseError(f"line {s.peek()[2]}: canvas {key} = number")
                node = _parse_expr(s)
                if node[0] != "num":
                    raise PenroseError(f"line {s.peek()[2]}: canvas {key} must be a number")
                st.canvas[key] = float(node[1])
                s.maybe(";")
        elif tok[1] in ("forall", "collect"):
            s.next()
            decls, collect, where, foreach = _parse_decls(s), None, [], []
            if tok[1] == "collect":
                s.eat("into")
                collect = (decls[0], s.eat(kind="name")[1])
                decls = []
            while s.peek()[1] in ("where", "with", "foreach"):
                kw = s.next()[1]
                if kw == "where":
                    where += _parse_where(s)
                elif kw == "with":
                    decls += _parse_decls(s)
                else:
                    foreach += _parse_decls(s)
            st.blocks.append(Block(decls, where, _parse_body(s), collect, foreach))
        elif tok[1] == "layout" and s.peek(1)[1] == "=":   # layout = [convex, blob]: stages solved in turn
            s.next()
            s.next()
            s.eat("[")
            while not s.maybe("]"):
                t = s.next()
                if t[0] == "name":
                    st.layout.append(t[1])
        elif tok[1] == "import":
            s.next()
            s.next()
        elif tok[0] == "name" and s.peek(1)[1] == "{":   # a namespace: global { x = 1 }
            ns = s.next()[1]
            st.blocks.append(Block([], [], _parse_body(s, ns), namespace=ns))
        else:
            raise PenroseError(f"line {tok[2]}: a Style has canvas, forall, collect and namespace blocks, not {tok[1]!r}")
    return st


_SUGAR = {"<": "lessThan", "<=": "lessThan", ">": "greaterThan", ">=": "greaterThan", "==": "equal"}


def _parse_body(s, namespace=None):
    s.eat("{")
    body = []
    while not s.maybe("}"):
        tok = s.peek()
        if tok[1] in ("ensure", "encourage"):
            s.next()
            if s.peek()[0] == "name" and s.peek(1)[1] == "(" and s.peek()[1] not in COMPUTE:
                name = s.eat(kind="name")[1]
                args = _parse_args(s)
            else:   # ensure a < b, encourage a == b
                left = _parse_expr(s)
                op = s.next()
                if op[1] not in _SUGAR:
                    raise PenroseError(f"line {op[2]}: expected a constraint name, or a < b / a == b / a > b")
                name, args = _SUGAR[op[1]], [left, _parse_expr(s)]
            weight = None
            if s.maybe("weight"):   # encourage f(...) weight 2 (an extension)
                weight = _parse_expr(s)
            body.append((tok[1], name, args, weight, tok[2], _skip_stage(s)))
        elif tok[0] == "name" and s.peek(1)[1] in ("above", "below") or (
                tok[0] == "name" and s.peek(1)[1] == "." and _peek_layer(s)):   # a above b (no keyword)
            a = _parse_path(s)
            rel = s.eat(kind="name")[1]
            b = _parse_path(s)
            body.append(("layer", a, rel, b, tok[2]))
        elif tok[1] == "layer":
            s.next()
            a = _parse_path(s)
            rel = s.eat(kind="name")[1]
            b = _parse_path(s)
            body.append(("layer", a, rel, b, tok[2]))
        elif tok[1] == "delete":
            s.next()
            body.append(("delete", _prefix(_parse_path(s), namespace), None, None, tok[2]))
        else:
            s.maybe("override")
            if s.peek()[1] in TYPE_WORDS and s.peek(1)[0] == "name":
                s.next()
            path = _prefix(_parse_path(s), namespace)
            if not (s.maybe("=") or s.maybe(":")):
                raise PenroseError(f"line {s.peek()[2]}: expected = after {'.'.join(path)}")
            if s.peek()[0] == "name" and s.peek(1)[1] == "{" and s.peek()[1][0].isupper():
                kind = s.next()[1]
                s.eat("{")
                props = {}
                while not s.maybe("}"):
                    key = s.eat(kind="name")[1]
                    if not (s.maybe(":") or s.maybe("=")):
                        raise PenroseError(f"line {s.peek()[2]}: expected : after {key}")
                    props[key] = _parse_expr(s)
                    _skip_stage(s)
                    s.maybe(",")
                body.append(("shape", path, kind, props, tok[2]))
            else:
                body.append(("assign", path, _parse_expr(s), None, tok[2]))
                _skip_stage(s)
        s.maybe(";")
    return body


def _peek_layer(s):
    """Whether the statement ahead is ``x.y above z`` (a layering without the keyword)."""
    k = 0
    while s.peek(k)[0] == "name" and s.peek(k + 1)[1] == ".":
        k += 2
    return s.peek(k)[0] == "name" and s.peek(k + 1)[1] in ("above", "below")


def _prefix(path, namespace):
    return (namespace,) + path if namespace and len(path) == 1 else path


def _skip_stage(s):
    """``… in convex`` / ``in [convex, blob]``: the optimisation stages (``layout = […]``) a relation takes part in;
    None: all of them."""
    if s.at("in") and (s.peek(1)[0] == "name" or s.peek(1)[1] == "["):
        s.next()
        if s.maybe("["):
            out = []
            while not s.maybe("]"):
                tok = s.next()
                if tok[0] == "name":
                    out.append(tok[1])
            return tuple(out)
        return (s.next()[1],)
    return None


def _parse_path(s):
    parts = [s.eat(kind="name")[1]]
    while s.at(".") and s.peek(1)[0] == "name":
        s.next()
        parts.append(s.next()[1])
    return tuple(parts)


def _parse_args(s):
    s.eat("(")
    args = []
    while not s.at(")"):
        args.append(_parse_expr(s))
        s.maybe(",")
    s.eat(")")
    return args


# expressions: nodes ("num", v) ("str", s) ("free",) ("color", rgba) ("vec", [nodes]) ("path", parts) ("call", name,
# args) ("bin", op, a, b) ("neg", a)
class _Node(tuple):
    @property
    def value(self):   # a number node's value (canvas sizes)
        return self[1]


def _parse_expr(s, prec=0):
    left = _parse_unary(s)
    ops = {"+": 1, "-": 1, "*": 2, "/": 2, "^": 3}
    while s.peek()[1] in ops and ops[s.peek()[1]] > prec:
        op = s.next()[1]
        right = _parse_expr(s, ops[op] if op != "^" else ops[op] - 1)
        left = _Node(("bin", op, left, right))
    return left


def _parse_unary(s):
    node = _parse_atom(s)
    while s.at("[") and node[0] in ("path", "call", "vec", "listof", "index"):   # x.icon.center[0], p[0][1]
        s.next()
        i = _parse_expr(s)
        s.eat("]")
        node = _Node(("index", node, i))
    return node


def _parse_atom(s):
    tok = s.next()
    kind, val = tok[0], tok[1]
    if val == "-":
        return _Node(("neg", _parse_unary(s)))
    if val == "?":
        if s.at("["):   # ?[init]: free, starting at init
            s.next()
            init = _parse_expr(s)
            s.eat("]")
            return _Node(("free", init))
        return _Node(("free",))
    if kind == "num":
        return _Node(("num", float(val)))
    if kind == "str":
        return _Node(("str", val[1:-1].replace('\\"', '"')))   # TeX's backslashes kept, as Penrose does
    if kind == "tex":
        return _Node(("str", val))
    if kind == "color":
        h = val[1:]
        if len(h) in (3, 4):
            h = "".join(c * 2 for c in h)
        rgba = [int(h[i:i + 2], 16) / 255 for i in range(0, len(h), 2)] + ([1.0] if len(h) == 6 else [])
        return _Node(("color", rgba))
    if val in ("(", "["):
        close = ")" if val == "(" else "]"
        items = [_parse_expr(s)]
        while s.maybe(","):
            items.append(_parse_expr(s))
        s.eat(close)
        return items[0] if len(items) == 1 and val == "(" else _Node(("vec", items))
    if kind == "name" and val == "listof":   # listof center from xs: a field of each collected object
        parts = _parse_path(s)
        s.eat("from")
        return _Node(("listof", parts, s.eat(kind="name")[1]))
    if kind == "name" and val == "numberof":
        return _Node(("numberof", s.eat(kind="name")[1]))
    if kind == "name":
        if val in ("rgba", "rgb") and s.at("("):
            args = _parse_args(s)
            return _Node(("rgba", args))
        if val in ("true", "false"):
            return _Node(("num", 1.0 if val == "true" else 0.0))
        if s.at("("):
            return _Node(("call", val, _parse_args(s)))
        parts = [val]
        while s.at(".") and s.peek(1)[0] == "name":
            s.next()
            parts.append(s.next()[1])
        return _Node(("path", tuple(parts)))
    raise PenroseError(f"line {tok[2]}: can't read {val!r} in an expression")


# ---------------------------------------------------------------- compiling
SHAPES = {"Circle": "circle", "Rectangle": "rect", "Square": "rect", "Ellipse": "ellipse", "Line": "line",
          "Arrow": "arrow", "Polygon": "polygon", "Polyline": "polyline", "Path": "polyline", "Group": "group", "Image": "image", "Equation": "equation", "Text": "text"}
PROPS = {"center": "center", "r": "r", "width": "width", "height": "height", "rx": "rx", "ry": "ry", "start": "start",
         "end": "end", "side": "width"}
COMPUTE = {
    "norm": lambda v: ad.norm(v), "vdist": lambda a, b: ad.norm(ad.lift(a) - ad.lift(b)),
    "max": lambda a, b: ad.maximum(a, b), "min": lambda a, b: ad.minimum(a, b), "sqrt": ad.sqrt,
    "abs": ad.abs_, "cos": ad.cos, "sin": ad.sin, "dot": lambda a, b: ad.dot(a, b),
    "unit": lambda v: ad.lift(v) / ad.norm(v), "normalize": lambda v: ad.lift(v) / ad.norm(v),
    "rot90": lambda v: ad.stack([-ad.lift(v)[1], ad.lift(v)[0]]),
    "average2": lambda a, b: (ad.lift(a) + ad.lift(b)) * 0.5,
    "midpoint": lambda a, b: (ad.lift(a) + ad.lift(b)) * 0.5,
    "atan2": lambda y, x: ad.atan2(y, x), "tan": lambda x: ad.sin(x) / ad.cos(x),
    "acos": lambda x: ad.atan2(ad.sqrt(1 - ad.lift(x) * x), x), "asin": lambda x: ad.atan2(x, ad.sqrt(1 - ad.lift(x) * x)),
    "atan": lambda x: ad.atan2(x, 1.0), "exp": ad.exp, "log": ad.log, "pow": lambda a, b: ad.lift(a) ** float(b),
    "sqr": lambda x: ad.lift(x) * x, "toRadians": lambda d: ad.lift(d) * (np.pi / 180),
    "toDegrees": lambda r: ad.lift(r) * (180 / np.pi), "MathPI": lambda: np.pi, "MathE": lambda: np.e,
    "length": lambda v: ad.norm(v), "normsq": lambda v: ad.dot(v, v),
    "vdistsq": lambda a, b: ad.dot(ad.lift(a) - b, ad.lift(a) - b), "unitVector": lambda v: ad.lift(v) / ad.norm(v),
    "angleOf": lambda v: ad.atan2(ad.lift(v)[1], ad.lift(v)[0]),
    "cross2D": lambda u, v: ad.lift(u)[0] * ad.lift(v)[1] - ad.lift(u)[1] * ad.lift(v)[0],
    "rotateBy": lambda v, t: ad.stack([ad.cos(t) * ad.lift(v)[0] + ad.sin(t) * ad.lift(v)[1],
                                       -ad.sin(t) * ad.lift(v)[0] + ad.cos(t) * ad.lift(v)[1]]),
    "sign": lambda x: float(np.sign(ad.lift(x).value)), "mul": lambda a, b: ad.lift(a) * b,
    "average": lambda xs: _listsum(xs) / max(len(xs), 1), "sum": lambda xs: _listsum(xs),
    "count": lambda xs: float(len(xs)), "sumVectors": lambda xs: _listsum(xs),
    "maxList": lambda xs: _fold(ad.maximum, xs), "minList": lambda xs: _fold(ad.minimum, xs),
    **HELPERS,
    **LINALG,
    **CURVES,
    **QUERIES,
    "none": lambda: "none",
    "clip": lambda shape: ("clip", shape), "noClip": lambda: None,
}


def _uv(x):
    return ad.lift(x) if not isinstance(x, (list, tuple)) else ad.stack([ad.lift(c) for c in x])


# random functions: (how many uniform numbers, the value from them); the numbers are drawn once per seed and kept, so
# the value still follows its arguments (a point sampled in a triangle moves with the triangle), as in Penrose
RANDOM = {
    "random": (1, lambda u, lo, hi: float(lo) + (float(hi) - float(lo)) * u[0]),
    "unitRandom": (1, lambda u: float(u[0])),
    "normalRandom": (2, lambda u: float(np.sqrt(-2 * np.log(max(u[0], 1e-300))) * np.cos(2 * np.pi * u[1]))),
    "randomIndex": (1, lambda u, n: float(int(u[0] * int(float(n))))),
    "diskRandom": (2, lambda u: np.array([np.sqrt(u[0]) * np.cos(2 * np.pi * u[1]),
                                          np.sqrt(u[0]) * np.sin(2 * np.pi * u[1])])),
    "circleRandom": (1, lambda u: np.array([np.cos(2 * np.pi * u[0]), np.sin(2 * np.pi * u[0])])),
    "sphereRandom": (2, lambda u: np.array([np.sqrt(1 - (2 * u[0] - 1) ** 2) * np.cos(2 * np.pi * u[1]),
                                            np.sqrt(1 - (2 * u[0] - 1) ** 2) * np.sin(2 * np.pi * u[1]),
                                            2 * u[0] - 1])),
    "triangleRandom": (2, lambda u, a, b, c: _uv(a) * (1 - np.sqrt(u[0])) + _uv(b) * (np.sqrt(u[0]) * (1 - u[1]))
                       + _uv(c) * (np.sqrt(u[0]) * u[1])),
    "sampleColor": (3, lambda u, alpha, kind="rgb": [0.1 + 0.8 * u[0], 0.1 + 0.8 * u[1], 0.1 + 0.8 * u[2],
                                                     float(ad.lift(alpha).value)] if kind == "rgb"
                    else _hsv(360 * u[0], 100, 80, float(ad.lift(alpha).value))),
    "diffusionProcess": (4000, lambda u, n, X0, A, omega: _diffusion(u, n, X0, A, omega)),
}


def _diffusion(u, n, X0, A, omega):
    r"""The Style function diffusionProcess: $n$ points of the walk $X \leftarrow X + A W + \omega$ ($W$ standard normal)."""
    n = int(float(ad.lift(n).value))
    z = np.sqrt(-2 * np.log(np.maximum(u[0::2], 1e-300))) * np.cos(2 * np.pi * u[1::2])
    X, out = _uv(X0), [_uv(X0)]
    A, w = (ad.lift(A) if not isinstance(A, list) else ad.stack([_uv(r) for r in A])), _uv(omega)
    for i in range(1, n):
        X = X + ad.matmul(A, ad.lift(z[2 * i:2 * i + 2])) + w
        out.append(X)
    return ad.stack(out)


def _tsne(points, projected):
    r"""The t-SNE energy $\operatorname{KL}(P \,\Vert\, Q)$, $P$ from the points (Gaussian kernel), $Q$ from their projections (Student-t)."""
    X = _uv(points) if not isinstance(points, ad.Var) else points
    Y = _uv(projected) if not isinstance(projected, ad.Var) else projected
    n = len(X.value)
    iu = np.triu_indices(n, 1)

    def pair_d(Z):
        D = ad.Var(Z.value[:, None, :] - Z.value[None, :, :],
                   [(Z, lambda g: np.asarray(g).sum(1) - np.asarray(g).sum(0))])
        return ad.norm(D)[iu]
    p = ad.exp(-pair_d(X) * 0.5)
    p = p / p.sum()
    q = 1 / (1 + pair_d(Y))
    q = q / q.sum()
    return (p * ad.log((p + 1e-16) / (q + 1e-16))).sum()


def _impossible(center=(0.0, 0.0), radius=50.0, holeSize=0.35, angle=0.0, nSides=3, chirality="cw"):
    """An impossible polygon (the impossible triangle for three sides)."""
    from .paths import PathBuilder
    n = int(max(float(ad.lift(nSides).value), 3))
    c, R = _uv(center), ad.lift(radius)
    r = ad.lift(holeSize) * R
    alpha = np.pi * (n - 2) / n
    w = (R - r) / (4 * np.cos(alpha / 2))
    sgn = 1.0 if chirality == "cw" else -1.0
    a, b = [], []
    for k in range(n):
        th = ad.lift(angle) + 2 * k * np.pi / n
        p = ad.stack([ad.sin(th) * sgn, ad.cos(th)])
        a.append(c + p * r)
        b.append(c + p * R)
    u = [(a[(i + 1) % n] - a[i]) / ad.norm(a[(i + 1) % n] - a[i]) for i in range(n)]
    cc = [a[i] - u[i] * w for i in range(n)]
    dd = [b[i] - u[(i - 1) % n] * w for i in range(n)]
    path = PathBuilder()
    for i in range(n):
        j, k = (i + 1) % n, (i + 2) % n
        q = [dd[i], b[i], dd[j], cc[k], a[k], cc[j]]
        path.moveTo(q[0])
        for pt in q[1:]:
            path.lineTo(pt)
        path.closePath()
    return path.getPath()


def _corners(g, order):
    """A shape's bounding box corners (in the Style frame, y up) in the order asked."""
    from .queries import _outline
    P = _outline(g) if g.kind != "box" else None
    if g.kind == "box":
        lo, hi = g.lo, g.hi
    else:
        lo = ad.stack([ad.amin(P[:, 0], -1), ad.amin(P[:, 1], -1)])
        hi = ad.stack([-ad.amin(-P[:, 0], -1), -ad.amin(-P[:, 1], -1)])
    pts = {"tl": ad.stack([lo[0], hi[1]]), "tr": hi, "br": ad.stack([hi[0], lo[1]]), "bl": lo}
    return [pts[k] for k in order]


def _hsv(h, s, v, a=1.0):
    """The Style function hsva: hue in degrees, saturation and value in percent, alpha 0 to 1, giving [r, g, b, a] (0 to 1)."""
    h, s, v = float(ad.lift(h).value) % 360, float(ad.lift(s).value) / 100, float(ad.lift(v).value) / 100
    c = v * s
    x = c * (1 - abs((h / 60) % 2 - 1))
    m = v - c
    r, g, b = [(c, x, 0), (x, c, 0), (0, c, x), (0, x, c), (x, 0, c), (c, 0, x)][int(h // 60) % 6]
    return [r + m, g + m, b + m, float(ad.lift(a).value)]


def _texify(s: str) -> str:
    """The Style function TeXify, turning ``a_b_c`` into ``a_{b_{c}}``."""
    parts = str(s).split("_")
    out = parts[-1]
    for p in reversed(parts[:-1]):
        out = f"{p}_{{{out}}}"
    return out


def _unit_mark2(ends, t, size):
    a, b = (_uv(e) for e in ends)
    d = (b - a) / ad.norm(b - a)
    n = ad.stack([-d[1], d[0]])
    base = a if t == "start" else b
    return [base + n * size, base - n * size]


def _make_path(start, end, h, pad):
    from .paths import PathBuilder
    s, e = _uv(start), _uv(end)
    u = (s - e) / ad.norm(s - e)
    n = ad.stack([-u[1], u[0]])
    half = ad.norm(s - e) * 0.5
    ctrl = e + u * half + n * h
    return PathBuilder().moveTo(s - u * pad).quadraticCurveTo(ctrl, e + u * pad).getPath()


def _connect(path_type, paths):
    pts = ad.concat([p for path in paths for p, _ in path.pieces])
    return PathData([(pts, path_type == "closed")])


def _triangle(l1, l2, l3):
    from .paths import pathFromPoints
    return pathFromPoints("closed", [l1.start, l2.start, l3.start])


def _skew2(ax, ay):
    return ad.stack([ad.stack([ad.lift(1.0), ad.sin(ax) / ad.cos(ax)]), ad.stack([ad.sin(ay) / ad.cos(ay), ad.lift(1.0)])])


EXTRA = {
    "acosh": lambda x: ad.log(ad.lift(x) + ad.sqrt(ad.lift(x) * x - 1)),
    "asinh": lambda x: ad.log(ad.lift(x) + ad.sqrt(ad.lift(x) * x + 1)),
    "atanh": lambda x: ad.log((1 + ad.lift(x)) / (1 - ad.lift(x))) * 0.5,
    "cosh": lambda x: (ad.exp(x) + ad.exp(-ad.lift(x))) * 0.5, "sinh": lambda x: (ad.exp(x) - ad.exp(-ad.lift(x))) * 0.5,
    "tanh": lambda x: (ad.exp(ad.lift(x) * 2) - 1) / (ad.exp(ad.lift(x) * 2) + 1),
    "cbrt": lambda x: ad.lift(float(np.sign(ad.lift(x).value))) * ad.abs_(x) ** (1 / 3),
    "expm1": lambda x: ad.exp(x) - 1, "log1p": lambda x: ad.log(ad.lift(x) + 1),
    "log2": lambda x: ad.log(x) / np.log(2), "log10": lambda x: ad.log(x) / np.log(10),
    "floor": lambda x: float(np.floor(ad.lift(x).value)), "ceil": lambda x: float(np.ceil(ad.lift(x).value)),
    "round": lambda x: float(np.floor(ad.lift(x).value + 0.5)), "trunc": lambda x: float(np.trunc(ad.lift(x).value)),
    "mod": lambda a, n: ad.lift(a) - float(n) * float(np.floor(float(ad.lift(a).value) / float(n))),
    "vmul": lambda c, v: _uv(v) * c, "get": lambda xs, i: xs[int(float(ad.lift(i).value))],
    "oneBasedElement": lambda xs, i: xs[int(float(ad.lift(i).value)) - 1],
    "repeat": lambda n, k: [k] * int(float(ad.lift(n).value)),
    "rgba": lambda r, g, b, a: [float(ad.lift(c).value) for c in (r, g, b, a)],
    "hsva": _hsv, "setOpacity": lambda c, f: list(c[:3]) + [float(c[3] if len(c) > 3 else 1.0) * float(ad.lift(f).value)]
    if isinstance(c, (list, tuple, np.ndarray)) else c,
    "selectColor": lambda c1, c2, level: c1 if int(float(ad.lift(level).value)) % 2 == 0 else c2,
    "TeXify": _texify, "tsneEnergy": _tsne, "Penrose": _impossible,
    "concat": lambda *lists: [x for xs in lists for x in _as_list(xs)],   # lists joined (an extension)
    "bboxPts": lambda g: _corners(g, ("tl", "tr", "br", "bl")), "rectPts": lambda g: _corners(g, ("tr", "tl", "bl", "br")), "unitMark2": _unit_mark2, "makePath": _make_path, "connectPaths": _connect,
    "triangle": _triangle,
    "arcSweepFlag": lambda c, start, end: 0.0 if float(
        (lambda a, b: a[0] * b[1] - a[1] * b[0])(_uv(start).value - _uv(c).value, _uv(end).value - _uv(c).value)) > 0
    else 1.0,
    "skew2d": _skew2, "skew": lambda ax, ay: _homog(_skew2(ax, ay)),
    "shear2d": lambda u, v: ad.lift(np.eye(2)) + ad.matmul(ad.Var(_uv(u).value[:, None], [(_uv(u), lambda g: g[:, 0])]),
                                                           ad.Var(_uv(v).value[None, :], [(_uv(v), lambda g: g[0])])),
    "shear": lambda u, v: _homog(EXTRA["shear2d"](u, v)),
    "shear3d": lambda u, v: _homog(ad.lift(np.eye(3)) + ad.lift(np.outer(_uv(u).value, _uv(v).value))),
}


COMPUTE.update(EXTRA)


def _homog(A):
    from .linalg import toHomogeneousMatrix
    return toHomogeneousMatrix(A)


def _is_vec2(v) -> bool:
    return not isinstance(v, (str, list)) and not hasattr(v, "sdf_v") and np.shape(ad.lift(v).value) == (2,)


def _flip(v):
    """A direction from the Style frame (y up) to the page's (y down)."""
    v = ad.lift(v)
    return ad.stack([v[0], -v[1]])


# which arguments of a relation are points (to the page's frame) and which are directions (flipped); the others
# (numbers, intervals, shapes) are passed as they are
POINT_ARGS = {
    "collinear": ("all", ()), "collinearOrdered": ("all", ()), "nearPt": ((1,), ()), "repelPt": ((1,), ()),
    "pointLineDist": ((0,), ()), "inDirection": ((0, 1), (2,)), "centerLabel": ((), (2,)),
    "containsPolyPoint": ((1,), ()), "containsCirclePoint": ((1,), ()), "perpendicular": ("all", ()),
}


# Penrose's arrowheads → Splinx's tips
TIPS = {"straight": "triangle", "concave": "stealth", "perp": "bar", "line": "line", "doubleLine": "doubleLine",
        "loop": "loop", "loopup": "loopup", "loopdown": "loopdown"}


def _as_list(v):
    return list(v) if isinstance(v, (list, tuple)) else [v]


def _has_free(node) -> bool:
    if not isinstance(node, tuple):
        return False
    if node and node[0] == "free":
        return True
    return any(_has_free(n) if isinstance(n, tuple) else any(_has_free(m) for m in n) if isinstance(n, list) else False
               for n in node[1:])


def _listsum(xs):
    out = ad.lift(0.0)
    for v in xs:
        out = out + v
    return out


def _fold(f, xs):
    out = ad.lift(xs[0])
    for v in xs[1:]:
        out = f(out, v)
    return out


def _rgba_hex(rgba):
    r, g, b = (int(round(255 * float(np.clip(c, 0, 1)))) for c in rgba[:3])
    return f"#{r:02x}{g:02x}{b:02x}", float(rgba[3]) if len(rgba) > 3 else 1.0


# the bundled styles' dark-page colours and their counterparts on a white page
LIGHT = {"#ECE9FF": "#1A1F4A", "#9A93F5": "#4B47B8", "#8F89D9": "#4B47B8", "#2FD3C9": "#0E8F87",
         "#FFB86B": "#C46A12", "#3B3990": "#D9DAF2", "#1EAAF3": "#0C7CC0"}

DOMAINS = ("sets", "graphs", "linear", "geometry", "simplicial", "trianglemesh", "exterior")


def bundled(name: str) -> tuple:
    """Return the Domain and Style text of a bundled domain.

    The bundled domains (``DOMAINS``) are sets, graphs, linear (algebra), geometry, and for
    discrete differential geometry simplicial (complexes), trianglemesh (corners, circumcentres, dual edges) and
    exterior (vectors and 2-vectors)."""
    import os
    if name not in DOMAINS:
        raise PenroseError(f"no bundled domain {name!r} ({', '.join(DOMAINS)})")
    folder = os.path.join(os.path.dirname(os.path.abspath(__file__)), "domains")
    return tuple(open(os.path.join(folder, f"{name}.{ext}"), encoding="utf-8").read() for ext in ("domain", "style"))


def penrose(domain: str, substance: str, style: str | None = None, x: float = 0.0, y: float = 0.0, seed: int = 0,
            solve: bool = True, params: dict | None = None, base: str | None = None, theme: str = "dark"):
    """Compile the text of a Domain, Substance and Style program into a solved diagram.

    The result is a :class:`~splinx.diagram.core.Penrose`, solved unless ``solve=False``. Its size is the Style's canvas, placed at (``x``, ``y``) of the page. ``domain`` may name a bundled
    domain (``DOMAINS``) instead: then only the Substance is needed (``style`` defaults to the bundled one).
    ``params``: values the Style reads as ``params.name`` (defaults from its own ``params { … }`` block); change
    ``D.params`` later (an angle, a time) and drawing follows without solving again (a camera turning). ``base``: the
    folder an Image's ``href`` is read from (default: the working folder). ``theme="light"``: the bundled styles'
    colours for a white page (navy ink, deeper accents) instead of a dark one."""
    from .core import Penrose
    if domain in DOMAINS:
        domain, own = bundled(domain)
        style = style or own
    if theme == "light":
        for dark, light in LIGHT.items():
            style = style.replace(dark, light) if style else style
    if style is None:
        raise PenroseError("a Style is needed (or name a bundled domain: " + ", ".join(DOMAINS) + ")")
    dom = parse_domain(domain)
    sub = parse_substance(substance, dom)
    sty = parse_style(style)
    W, H = sty.canvas.get("width", 800.0), sty.canvas.get("height", 700.0)
    D = Penrose(W, H, x=x, y=y, seed=seed)
    D.params = dict(params or {})
    D.layout = list(sty.layout)
    fields: dict[tuple, object] = {}     # (object, field) → a shape spec or a value node with its bindings
    order: list[tuple] = []              # shape fields in the order made
    relations: list[tuple] = []          # (kind, name, args, weight, bindings, line)
    layers: list[tuple] = []

    facts: dict[str, list] = {}
    for k, (pred, args) in enumerate(sub.facts):
        facts.setdefault(pred, []).append((k, list(args)))

    def clause_hit(clause, env):
        """Whether a where clause holds for the bound variables: (the Substance statement it matched, the id an
        ``as`` alias gets), or None."""
        pred, args, target, alias = clause
        if pred == "__has":
            lab = sub.labels.get(env.get(args[0], args[0]))
            ok = lab is not None and (alias == "any" or (alias == "math") == lab[1])
            return ("has", args[0]) if ok else None
        names = [env.get(a, a) for a in args]
        if target is not None:
            obj = env.get(target, target)
            got = sub.defined.get(obj)
            if got is None or got[0] != pred:
                return None
            if list(got[1]) == names or (pred in dom.symmetric and list(got[1])[::-1] == names):
                return ("def", obj), obj
            return None
        for k, fa in facts.get(pred, ()):
            if fa == names or (pred in dom.symmetric and fa[::-1] == names):
                return ("fact", k), f"{pred}({', '.join(fa)})"
        return None

    def assignments(decls, where, env0):
        """Every assignment of distinct Substance objects to ``decls`` satisfying ``where`` (given ``env0``), with
        the Substance statements matched; each clause is checked as soon as its variables are bound."""
        names = [v for _, v in decls]
        pools = [[o for o, t in sub.objects.items() if dom.is_a(t, want)] for want, _ in decls]
        due: dict[int, list] = {}
        for c in where:
            idx = [names.index(a) for a in list(c[1]) + ([c[2]] if c[2] else []) if a in names]
            due.setdefault(max(idx) if idx else -1, []).append(c)

        def check(k, env, rels):
            for c in due.get(k, ()):
                hit = clause_hit(c, env)
                if hit is None:
                    return False
                rels.append(hit[0])
                if c[0] != "__has" and c[3]:
                    env[c[3]] = hit[1]
            return True

        def go(k, env, rels, used):
            if k == len(decls):
                yield dict(env), list(rels)
                return
            for o in pools[k]:
                if o in used:
                    continue
                env[names[k]] = o
                r = list(rels)
                if check(k, env, r):
                    yield from go(k + 1, env, r, used | {o})
            env.pop(names[k], None)

        env, rels = dict(env0), []
        if check(-1, env, rels):
            yield from go(0, env, rels, frozenset(o for o in env0.values() if isinstance(o, str)))

    def matches(block):
        """The block's matches, de-duplicated (the same Substance statements and the same
        objects make one match), numbered (``match_id`` from 1, ``match_total``)."""
        out, seen = [], set()
        if block.namespace is not None:
            out.append({"__ns__": block.namespace})
        elif block.collect is None:
            for env, rels in assignments(block.decls, block.where, {}):
                key = (frozenset(rels), frozenset(env[v] for _, v in block.decls))
                if key not in seen:
                    seen.add(key)
                    out.append(env)
        else:   # collect T x into xs [with …] where … foreach U y
            (want, var), into = block.collect
            for fenv, _ in (assignments(block.foreach, [], {}) if block.foreach else [({}, [])]):
                got = []
                for o, t in sub.objects.items():
                    if not dom.is_a(t, want) or o in fenv.values():
                        continue
                    trial = dict(fenv, **{var: o})
                    if next(assignments(block.decls, block.where, trial), None) is not None and o not in got:
                        got.append(o)
                out.append(dict(fenv, **{into: Collection(got)}))
        for i, env in enumerate(out):
            env["match_id"], env["match_total"] = float(i + 1), float(len(out))
        return out

    for bi, block in enumerate(sty.blocks):
        for mi, env in enumerate(matches(block)):
            lid = f"@{bi}.{mi}"   # this match's own (local) variables
            for stmt in block.body:
                kind = stmt[0]
                if kind in ("shape", "assign", "delete"):
                    path = stmt[1]
                    if len(path) == 1:   # a local variable of this match
                        env[path[0]] = Local(lid, path[0])
                    path = _resolve(path, env)
                    key = (env.get(path[0], path[0]), ".".join(path[1:]))
                    if kind == "delete":
                        fields.pop(key, None)
                        continue
                    if kind == "shape":
                        old = fields.get(key)
                        props = dict(old[2]) if old and old[0] == "shape" and old[1] == stmt[2] else {}
                        props.update({k: (v, env) for k, v in stmt[3].items()})
                        fields[key] = ("shape", stmt[2], props)
                        if key not in order:
                            order.append(key)
                    elif len(path) > 2 and (env.get(path[0], path[0]), path[1]) in fields:
                        shape_key = (env.get(path[0], path[0]), path[1])
                        f = fields[shape_key]
                        props = dict(f[2])
                        props[path[2]] = (stmt[2], env)
                        fields[shape_key] = (f[0], f[1], props)
                    elif _has_free(stmt[2]):   # ? in a value: numbers of their own, optimised with the rest
                        fields[key] = ("value", stmt[2], env, "free")   # bound below, once evaluate exists
                    else:
                        fields[key] = ("value", stmt[2], env)
                elif kind in ("ensure", "encourage"):
                    relations.append((kind, stmt[1], stmt[2], stmt[3], env, stmt[4], stmt[5]))
                elif kind == "layer":
                    layers.append((_resolve(stmt[1], env), stmt[2], _resolve(stmt[3], env), env))

    shapes: dict[tuple, object] = {}
    # Penrose's coordinates: the origin at the canvas centre, y up; the page's: points from the top left, y down
    cx, cy = D.x + W / 2, D.y + H / 2
    POINTS = ("center", "start", "end")

    def to_page(v):
        v = ad.lift(v)
        return ad.stack([cx + v[0], cy - v[1]])

    def to_pen(v):
        v = ad.lift(v)
        return ad.stack([v[0] - cx, cy - v[1]])

    def _to_page_all(v):
        if isinstance(v, PathData):
            return v.map(_to_page_all)
        if isinstance(v, (list, tuple)):
            v = ad.stack([ad.lift(q) for q in v])
        v = ad.lift(v)
        page = ad.lift(np.array([cx, cy])) + v * ad.lift(np.array([1.0, -1.0]))
        return page

    def bind_free(node, env):
        if not isinstance(node, tuple):
            return node
        if node[0] == "free":
            init = float(ad.lift(evaluate(node[1], env)).value) if len(node) > 1 else None
            return _Node(("freeref", D.scalar(init)))
        return _Node(tuple(bind_free(n, env) if isinstance(n, tuple) else
                           [bind_free(m, env) for m in n] if isinstance(n, list) else n for n in node))

    rand = np.random.default_rng(seed)
    sampled: dict = {}
    for key, f in list(fields.items()):
        if f[0] == "value" and len(f) == 4:
            fields[key] = ("value", bind_free(f[1], f[2]), f[2])

    def geom_of(shape):
        """A shape as query geometry (:mod:`splinx.diagram.queries`) in the Style's coordinates."""
        from . import queries as Q
        kind = shape.kind
        if kind == "circle":
            return Q.circle(to_pen(shape.v("center")), shape.v("r"))
        if kind == "ellipse":
            return Q.ellipse(to_pen(shape.v("center")), shape.v("rx"), shape.v("ry"))
        if kind in ("line", "arrow"):
            return Q.line(to_pen(shape.v("start")), to_pen(shape.v("end")))
        if kind == "path":
            parts = [Q.poly(P * ad.lift(np.array([1.0, -1.0])) + ad.lift(np.array([-cx, cy])), closed)
                     for P, closed in shape.pieces()]
            return parts[0] if len(parts) == 1 else Q.group(parts)
        if kind == "group":
            return Q.group([geom_of(x) for x in shape.members()])
        b = shape.bbox_v()   # rectangles, text, equations: their box
        return Q.box(ad.stack([b[0] - cx, cy - b[3]]), ad.stack([b[2] - cx, cy - b[1]]))

    def label_of(obj):
        """An object's label: its TeX (without its dollar signs, so it can be added to) or text."""
        text, tex = sub.labels.get(obj, (obj, True))
        return (text[1:-1] if tex and len(text) > 1 and text[0] == text[-1] == "$" else text), tex

    def evaluate(node, env, want="value"):
        """A node's value: numbers, strings and colours as they are; shape parameters as AD values."""
        k = node[0]
        if k == "num":
            return node[1]
        if k == "str":
            return node[1]
        if k == "free":
            return "?"
        if k == "color":
            return node[1]
        if k == "rgba":
            return [float(evaluate(a, env)) for a in node[1]]
        if k == "vec":
            vals = [evaluate(a, env) for a in node[1]]
            if any(hasattr(v, "sdf_v") or isinstance(v, (str, tuple, PathData)) for v in vals):
                return vals   # a list of shapes, strings, clips or paths
            if any(isinstance(v, ad.Var) for v in vals):
                return ad.stack(vals)
            return np.array(vals, float)
        if k == "neg":
            return -evaluate(node[1], env)
        if k == "bin":
            a, b = evaluate(node[2], env), evaluate(node[3], env)
            if isinstance(a, list):
                a = np.asarray(a, float)
            if isinstance(b, list):
                b = np.asarray(b, float)
            op = node[1]
            if op == "*" and np.ndim(getattr(a, "value", a)) == 2 and np.ndim(getattr(b, "value", b)) >= 1:
                return ad.matmul(a, b)   # matrix · vector, matrix · matrix
            a = ad.lift(a) if isinstance(b, ad.Var) and not isinstance(a, ad.Var) else a
            return {"+": lambda: a + b, "-": lambda: a - b, "*": lambda: a * b, "/": lambda: a / b,
                    "^": lambda: a ** float(b if not isinstance(b, ad.Var) else b.value)}[op]()
        if k == "call" and node[1] in RANDOM:   # its random numbers sampled once, then fixed (as Penrose's)
            ck = (id(node), id(env))
            n_u, fn = RANDOM[node[1]]
            if ck not in sampled:
                sampled[ck] = rand.uniform(size=n_u)
            return fn(sampled[ck], *[evaluate(a, env) for a in node[2]])
        if k == "call":
            f = COMPUTE.get(node[1])
            if f is None:
                raise PenroseError(f"unknown computation {node[1]!r} ({', '.join(sorted(COMPUTE))})")
            args = [evaluate(a, env) for a in node[2]]
            if node[1] in QUERIES or node[1] in ("bboxPts", "rectPts"):   # shapes as geometry, Penrose's frame
                args = [geom_of(a) if hasattr(a, "sdf_v") else [geom_of(x) for x in a]
                        if isinstance(a, list) and a and hasattr(a[0], "sdf_v") else a for a in args]
            else:   # Penrose's helpers read Line shapes as their two ends (in Penrose's coordinates)
                args = [Seg(to_pen(a.v("start")), to_pen(a.v("end"))) if getattr(a, "kind", None) in ("line", "arrow")
                        else a for a in args]
            return f(*args)
        if k == "freeref":
            return D.scalar_value(node[1])
        if k == "listof":
            coll = env.get(node[2])
            if not isinstance(coll, Collection):
                raise PenroseError(f"{node[2]} isn't a collection (collect … into {node[2]})")
            return [evaluate(_Node(("path", (o,) + tuple(node[1]))), env) for o in coll]
        if k == "numberof":
            coll = env.get(node[1])
            if not isinstance(coll, Collection):
                raise PenroseError(f"{node[1]} isn't a collection (collect … into {node[1]})")
            return float(len(coll))
        if k == "index":
            v, i = evaluate(node[1], env), int(float(ad.lift(evaluate(node[2], env)).value))
            return v[i]
        if k == "path":
            parts = _resolve(node[1], env)
            if parts[0] == "params" and len(parts) == 2 and parts[1] in D.params and "params" not in env:
                return D.params[parts[1]]
            if parts[0] == "canvas" and len(parts) == 2 and parts[0] not in env:
                return {"width": W, "height": H}.get(parts[1], sty.canvas.get(parts[1]))
            ns = env.get("__ns__")
            if ns and parts[0] not in env and (ns, parts[0]) in fields:   # a name of the block's own namespace
                parts = (ns,) + tuple(parts)
            obj = env.get(parts[0], parts[0])
            if len(parts) == 1:
                return shapes.get((obj, "")) or obj
            if parts[1] == "label" and len(parts) == 2 and (obj, "label") not in fields:
                return label_of(obj)[0]
            shape_key = (obj, parts[1])
            if shape_key in shapes:
                shp = shapes[shape_key]
                if len(parts) == 2:
                    return shp
                prop = PROPS.get(parts[2], parts[2])
                if prop not in POINTS:
                    return shp.v(prop)
                memo = D._memo()
                ck = ("pen", id(shp), prop)   # read once per evaluation (or layout), however often it's used
                hit = memo.get(ck)
                if hit is None:
                    hit = memo[ck] = to_pen(shp.v(prop))
                return hit
            fk = (obj, ".".join(parts[1:]))
            f = fields.get(fk)
            if f is not None and f[0] == "value":
                memo = D._memo()
                ck = ("field", fk)   # once per evaluation (or layout), however often it's read
                if ck not in memo:
                    memo[ck] = evaluate(f[1], f[2])
                return memo[ck]
            if f is not None and f[0] == "freevar":
                return D.scalar_value(f[1])
            raise PenroseError(f"{'.'.join(parts)} isn't defined (for {obj})")
        raise PenroseError(f"can't evaluate {node!r}")

    def param(node_env, point=False):
        """A shape parameter: a constant, "?" or a function evaluated each time (it may read other shapes); points
        given in the Style's coordinates are turned into the page's."""
        node, env = node_env
        def free(n, k=None):
            if len(n) == 1:
                return "?"
            v = float(ad.lift(evaluate(n[1], env)).value)
            return FreeInit(v if k is None else (cx + v if k == 0 else cy - v))
        if node[0] == "free":
            return free(node)
        if node[0] in ("num",):
            return node[1]
        if node[0] == "vec" and all(n[0] in ("num", "free") for n in node[1]):
            if point and len(node[1]) == 2:
                return tuple(free(n, k) if n[0] == "free" else (cx + n[1] if k == 0 else cy - n[1])
                             for k, n in enumerate(node[1]))
            return tuple(free(n) if n[0] == "free" else n[1] for n in node[1])
        if point:
            return lambda: to_page(evaluate(node, env))
        return lambda: ad.lift(evaluate(node, env))

    # make the shapes, in order (groups last: they need their members)
    groups = [k for k in order if fields.get(k, ("",))[0] == "shape" and fields[k][1] == "Group"]
    for key in [k for k in order if k not in groups] + groups:
        f = fields.get(key)
        if f is None or f[0] != "shape":
            continue
        kind, props = f[1], f[2]
        if kind not in SHAPES:
            raise PenroseError(f"{key[0]}.{key[1]}: no shape {kind!r} ({', '.join(SHAPES)})")
        style, params = {}, {}
        for name, ne in props.items():
            if name in ("fillColor", "strokeColor", "color"):
                v = evaluate(*ne)
                if isinstance(v, (list, np.ndarray)) and len(v) >= 3:
                    hexc, alpha = _rgba_hex(list(v))
                    tgt = {"fillColor": "fill", "strokeColor": "stroke", "color": "color"}[name]
                    style[tgt] = hexc if alpha > 0 else None
                    if 0 < alpha < 1 and tgt == "fill":
                        style["fill_opacity"] = 100 * alpha   # the fill fades, the outline stays (as in Penrose)
                elif isinstance(v, str):
                    style[{"fillColor": "fill", "strokeColor": "stroke", "color": "color"}[name]] = None if v == "none" else v
            elif name == "strokeWidth":
                style["stroke_width"] = float(evaluate(*ne))
            elif name == "fontSize":
                v = evaluate(*ne)
                style["size"] = float(str(v).replace("px", "").replace("pt", "")) if isinstance(v, str) else float(v)
            elif name == "string":
                style["text"] = str(evaluate(*ne))
            elif name == "cornerRadius":
                style["radius"] = float(evaluate(*ne))
            elif name in ("endArrowhead", "startArrowhead", "midArrowhead"):
                v = evaluate(*ne)
                if v in ("none", 0.0, False, ""):
                    continue
                if isinstance(v, str):
                    style["tip"] = TIPS.get(v, "triangle")
                style["arrowhead"] = True
                ends = style.setdefault("_heads", set())
                ends.add(name[:-len("Arrowhead")])
                if name == "startArrowhead":
                    style["both"] = True
            elif name in ("points", "d"):
                node, nenv = ne
                if node[0] == "vec" and all(n[0] == "vec" for n in node[1]):
                    style["points"] = [param((n, nenv), point=True) for n in node[1]]   # each its own: fixed, ?, computed
                else:   # one computation giving them all (a curve); Penrose's helpers name "open" or "closed" first
                    style["points"] = (lambda node=node, nenv=nenv: _to_page_all(evaluate(node, nenv)))
                    if node[0] == "call" and node[2] and node[2][0][0] == "str" and node[2][0][1] == "closed":
                        style["closed"] = True
            elif name in PROPS:
                params[PROPS[name]] = param(ne, PROPS[name] in POINTS)
            elif name == "strokeDasharray":
                v = evaluate(*ne)
                nums = [float(x) for x in re.split(r"[\s,]+", str(v).strip()) if x] if isinstance(v, str) else [4, 3]
                style["dash"] = nums or [4, 3]
            elif name == "strokeStyle":
                if evaluate(*ne) == "dashed":
                    style["dash"] = [4, 3]
            elif name == "depth":   # an extension: shapes with a depth are drawn far to near
                style["depth"] = (lambda ne=ne: float(ad.lift(evaluate(*ne)).value))
            elif name == "shapes":
                style["members"] = (lambda ne=ne: [m for m in _as_list(evaluate(*ne)) if hasattr(m, "sdf_v")])
            elif name == "clipPath":
                style["clip"] = (lambda ne=ne: evaluate(*ne))
            elif name == "href":
                style["href"] = os.path.join(base, str(evaluate(*ne))) if base else str(evaluate(*ne))
            elif name == "rotation":
                style["rotation"] = float(ad.lift(evaluate(*ne)).value)
            elif name == "ensureOnCanvas":
                style["on_canvas"] = bool(evaluate(*ne)) and evaluate(*ne) != "false"
            elif name == "opacity":
                style["opacity"] = 100 * float(evaluate(*ne))
        method = SHAPES[kind]
        heads = style.pop("_heads", set())
        if method == "line" and style.pop("arrowhead", False):
            method = "arrow"
            if "mid" in heads:   # an oriented edge: a line with its head halfway
                method, style["arrow"] = "polyline", "mid"
                style.pop("both", None)
                params = {"p0": params.get("start", "?"), "p1": params.get("end", "?")}
        elif method == "polyline" and heads:
            style.pop("arrowhead", None)
            style.pop("both", None)
            style["arrow"] = "mid" if heads == {"mid"} else "both" if {"start", "end"} <= heads else heads.pop()
        name = f"{key[0]}.{key[1]}"
        if method in ("equation", "text"):
            style.setdefault("color", "#000000")   # Penrose's default for text
            text = style.pop("text", label_of(key[0])[0])
            size = style.pop("size", 16.0)
            if method == "equation" and not (text.startswith("$") and text.endswith("$")):
                text = f"${text}$"
            if method == "text" and text.startswith("$") and text.endswith("$"):
                text = text[1:-1]
            shp = getattr(D, method)(text, center=params.get("center", "?"), size=size, name=name, **style)
        elif method in ("polygon", "polyline") and kind not in ("Line", "Arrow"):
            if kind in ("Path", "Polyline"):
                style.setdefault("fill", None)   # Penrose's paths are unfilled unless asked
            pts = style.pop("points", [(cx - 20, cy + 20), (cx + 20, cy + 20), (cx, cy - 20)])
            closed = kind == "Polygon" or bool(style.pop("closed", False))
            shp = D.polyline(pts, closed=closed, name=name, **style)
        elif method == "group":
            members = style.pop("members", lambda: [])()
            clip = style.pop("clip", lambda: None)()
            clip = clip[1] if isinstance(clip, tuple) and clip and clip[0] == "clip" else None
            shp = D.group(members, clip=clip, name=name, **style)
        elif method == "image":
            href = style.pop("href", "")
            shp = D.image(href, center=params.get("center", "?"), width=params.get("width", "?"),
                          height=params.get("height", "?"), name=name, **style)
        elif method == "polyline":   # a Line with a head halfway
            shp = D.polyline([params["p0"], params["p1"]], name=name, **style)
        else:
            if kind == "Square" and "width" in params:
                params["height"] = params["width"]
            shp = getattr(D, method)(name=name, **params, **style)
        shapes[key] = shp

    from .library import CONSTRAINTS, OBJECTIVES
    probe = ad.Var(D._start(seed))
    for kind, name, args, weight, env, line, stages in relations:
        table = CONSTRAINTS if kind == "ensure" else OBJECTIVES
        if name not in table:
            raise PenroseError(f"line {line}: no {'constraint' if kind == 'ensure' else 'objective'} {name!r}")

        def make(args=args, env=env, name=name, table=table, stages=stages):
            def f(*_):
                # points worked out in Penrose's coordinates go to the library in the page's, as shapes do
                vals = [evaluate(a, env) for a in args]
                pts, dirs = POINT_ARGS.get(name, ((), ()))
                vals = [to_page(v) if (i in pts or pts == "all") and _is_vec2(v) else
                        _flip(v) if i in dirs and _is_vec2(v) else v for i, v in enumerate(vals)]
                return table[name](*vals)
            f.__name__ = name
            f.stages = stages
            return f
        D._x, D._cache = probe, {}   # resolve now, at a starting point (not a solve), so a missing shape is
        try:                         # reported with its line
            [evaluate(a, env) for a in args]
        except PenroseError as e:
            raise PenroseError(f"line {line}: {e}") from None
        finally:
            D._x, D._cache = None, {}
        if kind == "ensure":
            D.ensure(make())
        else:
            D.encourage(make(), weight=float(evaluate(weight, env)) if weight is not None else 1.0)

    # layering: "a above b" draws a after b; all of them at once (a topological order that otherwise keeps the
    # order the shapes were made in), as Penrose does
    above: dict[int, set] = {}
    for a, rel, b, env in layers:
        sa = evaluate(_Node(("path", a)), env)
        sb = evaluate(_Node(("path", b)), env)
        if sa in D.shapes and sb in D.shapes and sa is not sb:
            top, bottom = (sa, sb) if rel == "above" else (sb, sa)
            above.setdefault(id(top), set()).add(id(bottom))
    if above:
        import heapq
        rank = {id(sh): i for i, sh in enumerate(D.shapes)}
        by_id = {id(sh): sh for sh in D.shapes}
        need = {i: len(above.get(i, ())) for i in rank}
        lifts: dict[int, list] = {}
        for top, bottoms in above.items():
            for b in bottoms:
                lifts.setdefault(b, []).append(top)
        ready = [(rank[i], i) for i, n in need.items() if n == 0]
        heapq.heapify(ready)
        out = []
        while ready:
            _, i = heapq.heappop(ready)
            out.append(by_id[i])
            for t in lifts.get(i, ()):
                need[t] -= 1
                if need[t] == 0:
                    heapq.heappush(ready, (rank[t], t))
        if len(out) == len(D.shapes):   # (a cycle: the order as made)
            D.shapes[:] = out
    if solve:
        D.solve()
    return D

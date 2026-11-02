"""Penrose's three languages, compiled onto :class:`~splinx.diagram.core.Penrose`: a **Domain** (what kinds of things
there are and how they may relate), a **Substance** (the things of one diagram and the facts about them) and a
**Style** (how each kind of thing and each fact is drawn), so a Penrose trio draws in Splinx.

    D = sx.penrose(domain, substance, style, seed=1)     # text of the three programs → a solved sx.Penrose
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

Coordinates are Penrose's: the origin at the canvas centre, y up. Values: numbers, ``?`` (free), strings,
``#rrggbb`` / ``rgba(r, g, b, a)`` (0–1), vectors ``(x, y)``, paths
(``x.icon.r``, ``x.label``), arithmetic (+ − × ÷, unary −) and computations (``norm``, ``vdist``, ``max``, ``min``,
``sqrt``, ``abs``, ``cos``, ``sin``, ``unit``, ``rot90``, ``dot``). Shapes take Penrose's names: Circle (center, r),
Rectangle (center, width, height, cornerRadius), Ellipse (center, rx, ry), Line / Arrow (start, end), Polygon /
Polyline (points: each fixed, ``(?, ?)`` or computed, so a face follows its vertices), Path (``d``: Penrose's path
helpers, :mod:`splinx.diagram.paths`), Equation / Text (string, fontSize, center), with fillColor, strokeColor,
strokeWidth, strokeDasharray, ``endArrowhead`` / ``startArrowhead`` and ``midArrowhead`` (an oriented edge).
Later blocks override what earlier ones set; ``override`` and ``delete`` are accepted.
"""
from __future__ import annotations

import itertools
import re

import numpy as np

from . import ad
from .paths import HELPERS, PathData, Seg

__all__ = ["parse_domain", "parse_substance", "parse_style", "penrose", "bundled", "DOMAINS", "PenroseError"]


class PenroseError(ValueError):
    """A Domain, Substance or Style program that can't be read or compiled, with the line it is on."""


# ---------------------------------------------------------------- tokens
_TOKEN = re.compile(r"""
    (?P<ws>[ \t\r]+) | (?P<nl>\n) | (?P<comment>(--|//)[^\n]*|/\*.*?\*/) |
    (?P<num>\d+\.\d*(?:[eE][-+]?\d+)?|\.\d+(?:[eE][-+]?\d+)?|\d+(?:[eE][-+]?\d+)?) |
    (?P<str>"(?:[^"\\]|\\.)*") | (?P<tex>\$[^$]*\$) | (?P<color>\#[0-9A-Fa-f]{3,8}\b) |
    (?P<op>:=|<:|->|==|[{}()\[\],;:.=+\-*/^?]) | (?P<name>[A-Za-z_][A-Za-z_0-9']*)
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

    def is_a(self, t: str, want: str) -> bool:
        seen = set()
        while t is not None and t not in seen:
            if t == want:
                return True
            seen.add(t)
            t = self.types.get(t)
        return False


def parse_domain(text: str) -> Domain:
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
        elif kw in ("predicate", "function", "constructor"):
            name = s.eat(kind="name")[1]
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
        elif kw in ("notation", "symmetric"):
            while not s.at("") and s.peek()[1] not in ("type", "predicate", "function", "constructor"):
                s.next()
        elif tok[0] == "eof":
            break
        else:
            raise PenroseError(f"line {tok[2]}: a Domain declares type, predicate, function or constructor, not {kw!r}")
    return d


# ---------------------------------------------------------------- Substance
class Substance:
    """Objects (name → type), facts (predicate, argument names) and labels (name → (text, is LaTeX))."""

    def __init__(self):
        self.objects: dict[str, str] = {}
        self.facts: list[tuple] = []
        self.labels: dict[str, tuple] = {}
        self.defined: dict[str, tuple] = {}


def parse_substance(text: str, domain: Domain) -> Substance:
    sub = Substance()
    s = _Stream(_tokens(text), skip_nl=False)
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
        args.append(s.eat(kind="name")[1])
        s.maybe(",")
    s.eat(")")
    return name, args


# ---------------------------------------------------------------- Style
class Block:
    """``forall`` declarations [(type, variable)], ``where`` conditions [(predicate, variables)], statements."""

    def __init__(self, decls, where, body):
        self.decls, self.where, self.body = decls, where, body


class Style:
    def __init__(self):
        self.canvas = {"width": 800.0, "height": 700.0}
        self.blocks: list[Block] = []


def parse_style(text: str) -> Style:
    st = Style()
    s = _Stream(_tokens(text))
    while not s.at(""):
        tok = s.peek()
        if tok[1] == "canvas":
            s.next()
            s.eat("{")
            while not s.maybe("}"):
                key = s.eat(kind="name")[1]
                if not (s.maybe("=") or s.maybe(":")):
                    raise PenroseError(f"line {s.peek()[2]}: canvas {key} = number")
                node = _parse_expr(s)
                if node[0] != "num":
                    raise PenroseError(f"line {s.peek()[2]}: canvas {key} must be a number")
                st.canvas[key] = float(node[1])
        elif tok[1] in ("forall", "collect"):
            s.next()
            decls = []
            while True:
                t = s.eat(kind="name")[1]
                v = s.eat(kind="name")[1]
                decls.append((t, v))
                if not s.maybe(";"):
                    break
            where = []
            if s.maybe("where"):
                while True:
                    target = None
                    if s.peek()[0] == "name" and s.peek(1)[1] == ":=":   # w := Add(u, v): a defined object
                        target = s.next()[1]
                        s.next()
                    pred = s.eat(kind="name")[1]
                    s.eat("(")
                    args = []
                    while not s.at(")"):
                        args.append(s.eat(kind="name")[1])
                        s.maybe(",")
                    s.eat(")")
                    alias = s.eat(kind="name")[1] if s.maybe("as") else None   # P(a, b) as e: e names this match
                    where.append((pred, args, target, alias))
                    if not s.maybe(";") and not s.maybe(","):
                        break
            st.blocks.append(Block(decls, where, _parse_body(s)))
        elif tok[1] in ("layout", "import"):
            s.next()
            while not s.at("") and not s.at("forall") and not s.at("canvas"):
                s.next()
        else:
            raise PenroseError(f"line {tok[2]}: a Style has canvas and forall blocks, not {tok[1]!r}")
    return st


def _parse_body(s):
    s.eat("{")
    body = []
    while not s.maybe("}"):
        tok = s.peek()
        if tok[1] in ("ensure", "encourage"):
            s.next()
            name = s.eat(kind="name")[1]
            args = _parse_args(s)
            weight = None
            if s.maybe("weight"):   # encourage f(...) weight 2 (an extension)
                weight = _parse_expr(s)
            body.append((tok[1], name, args, weight, tok[2]))
        elif tok[1] == "layer":
            s.next()
            a = _parse_path(s)
            rel = s.eat(kind="name")[1]
            b = _parse_path(s)
            body.append(("layer", a, rel, b, tok[2]))
        elif tok[1] == "delete":
            s.next()
            body.append(("delete", _parse_path(s), None, None, tok[2]))
        else:
            s.maybe("override")
            path = _parse_path(s)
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
                    s.maybe(",")
                body.append(("shape", path, kind, props, tok[2]))
            else:
                body.append(("assign", path, _parse_expr(s), None, tok[2]))
        s.maybe(";")
    return body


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
    tok = s.next()
    kind, val = tok[0], tok[1]
    if val == "-":
        return _Node(("neg", _parse_unary(s)))
    if val == "?":
        return _Node(("free",))
    if kind == "num":
        return _Node(("num", float(val)))
    if kind == "str":
        return _Node(("str", bytes(val[1:-1], "utf-8").decode("unicode_escape")))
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
          "Arrow": "arrow", "Polygon": "polygon", "Polyline": "polyline", "Path": "polyline", "Equation": "equation", "Text": "text"}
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
    **HELPERS,
}


def _rgba_hex(rgba):
    r, g, b = (int(round(255 * float(np.clip(c, 0, 1)))) for c in rgba[:3])
    return f"#{r:02x}{g:02x}{b:02x}", float(rgba[3]) if len(rgba) > 3 else 1.0


DOMAINS = ("sets", "graphs", "linear", "geometry")


def bundled(name: str) -> tuple:
    """The Domain and Style text of a bundled domain (``DOMAINS``: sets, graphs, linear (algebra), geometry)."""
    import os
    if name not in DOMAINS:
        raise PenroseError(f"no bundled domain {name!r} ({', '.join(DOMAINS)})")
    folder = os.path.join(os.path.dirname(os.path.abspath(__file__)), "domains")
    return tuple(open(os.path.join(folder, f"{name}.{ext}"), encoding="utf-8").read() for ext in ("domain", "style"))


def penrose(domain: str, substance: str, style: str | None = None, x: float = 0.0, y: float = 0.0, seed: int = 0,
            solve: bool = True):
    """Compile a Penrose trio (the programs' text) into a :class:`~splinx.diagram.core.Penrose`, solved unless
    ``solve=False``. Its size is the Style's canvas, placed at (``x``, ``y``) of the page. ``domain`` may name a bundled
    domain (``DOMAINS``) instead: then only the Substance is needed (``style`` defaults to the bundled one)."""
    from .core import Penrose
    if domain in DOMAINS:
        domain, own = bundled(domain)
        style = style or own
    if style is None:
        raise PenroseError("a Style is needed (or name a bundled domain: " + ", ".join(DOMAINS) + ")")
    dom = parse_domain(domain)
    sub = parse_substance(substance, dom)
    sty = parse_style(style)
    W, H = sty.canvas.get("width", 800.0), sty.canvas.get("height", 700.0)
    D = Penrose(W, H, x=x, y=y, seed=seed)
    fields: dict[tuple, object] = {}     # (object, field) → a shape spec or a value node with its bindings
    order: list[tuple] = []              # shape fields in the order made
    relations: list[tuple] = []          # (kind, name, args, weight, bindings, line)
    layers: list[tuple] = []

    def matches(block):
        """Every assignment of Substance objects to the block's variables that satisfies its where clauses; a
        clause named ``as e`` binds ``e`` to that match (its own fields: one arrow per edge)."""
        pools = [[o for o, t in sub.objects.items() if dom.is_a(t, want)] for want, _ in block.decls]
        for combo in itertools.product(*pools):
            if len(set(combo)) < len(combo):
                continue
            env = {v: o for (_, v), o in zip(block.decls, combo)}
            ok = True
            for pred, args, target, alias in block.where:
                names = [env.get(a, a) for a in args]
                if target is not None:
                    hit = sub.defined.get(env.get(target, target)) == (pred, names)
                else:
                    hit = (pred, names) in [(f, list(fa)) for f, fa in sub.facts]
                if not hit:
                    ok = False
                    break
                if alias:
                    env[alias] = f"{pred}({', '.join(names)})"
            if ok:
                yield env

    for block in sty.blocks:
        for env in matches(block):
            for stmt in block.body:
                kind = stmt[0]
                if kind in ("shape", "assign", "delete"):
                    path = stmt[1]
                    if len(path) < 2:
                        raise PenroseError(f"line {stmt[4]}: assign to a field of a variable (x.icon)")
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
                    else:
                        fields[key] = ("value", stmt[2], env)
                elif kind in ("ensure", "encourage"):
                    relations.append((kind, stmt[1], stmt[2], stmt[3], env, stmt[4]))
                elif kind == "layer":
                    layers.append((stmt[1], stmt[2], stmt[3], env))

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

    def label_of(obj):
        return sub.labels.get(obj, (f"${obj}$", True))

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
            a = ad.lift(a) if isinstance(b, ad.Var) and not isinstance(a, ad.Var) else a
            return {"+": lambda: a + b, "-": lambda: a - b, "*": lambda: a * b, "/": lambda: a / b,
                    "^": lambda: a ** float(b if not isinstance(b, ad.Var) else b.value)}[op]()
        if k == "call":
            f = COMPUTE.get(node[1])
            if f is None:
                raise PenroseError(f"unknown computation {node[1]!r} ({', '.join(sorted(COMPUTE))})")
            args = [evaluate(a, env) for a in node[2]]
            # Penrose's helpers read Line shapes as their two ends (in Penrose's coordinates)
            args = [Seg(to_pen(a.v("start")), to_pen(a.v("end"))) if getattr(a, "kind", None) in ("line", "arrow")
                    else a for a in args]
            return f(*args)
        if k == "path":
            parts = node[1]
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
                if D._x is None:
                    return to_pen(shp.v(prop))
                ck = ("pen", id(shp), prop)   # read once per energy evaluation, however often it's used
                hit = D._cache.get(ck)
                if hit is None:
                    hit = D._cache[ck] = to_pen(shp.v(prop))
                return hit
            f = fields.get((obj, ".".join(parts[1:])))
            if f is not None and f[0] == "value":
                return evaluate(f[1], f[2])
            raise PenroseError(f"{'.'.join(parts)} isn't defined (for {obj})")
        raise PenroseError(f"can't evaluate {node!r}")

    def param(node_env, point=False):
        """A shape parameter: a constant, "?" or a function evaluated each time (it may read other shapes); points
        given in Penrose's coordinates are turned into the page's."""
        node, env = node_env
        if node[0] == "free":
            return "?"
        if node[0] in ("num",):
            return node[1]
        if node[0] == "vec" and all(n[0] in ("num", "free") for n in node[1]):
            vals = ["?" if n[0] == "free" else n[1] for n in node[1]]
            if point and len(vals) == 2:
                vals = [v if v == "?" else (cx + v if k == 0 else cy - v) for k, v in enumerate(vals)]
            return tuple(vals)
        if point:
            return lambda: to_page(evaluate(node, env))
        return lambda: ad.lift(evaluate(node, env))

    # make the shapes, in order
    for key in order:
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
                    style[tgt] = hexc
                    if alpha < 1 and tgt == "fill":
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
            text = style.pop("text", label_of(key[0])[0])
            size = style.pop("size", 16.0)
            if method == "equation" and not (text.startswith("$") and text.endswith("$")):
                text = f"${text}$"
            if method == "text" and text.startswith("$") and text.endswith("$"):
                text = text[1:-1]
            shp = getattr(D, method)(text, center=params.get("center", "?"), size=size, name=name, **style)
        elif method in ("polygon", "polyline") and kind not in ("Line", "Arrow"):
            pts = style.pop("points", [(cx - 20, cy + 20), (cx + 20, cy + 20), (cx, cy - 20)])
            closed = kind == "Polygon" or bool(style.pop("closed", False))
            shp = D.polyline(pts, closed=closed, name=name, **style)
        elif method == "polyline":   # a Line with a head halfway
            shp = D.polyline([params["p0"], params["p1"]], name=name, **style)
        else:
            if kind == "Square" and "width" in params:
                params["height"] = params["width"]
            shp = getattr(D, method)(name=name, **params, **style)
        shapes[key] = shp

    from .library import CONSTRAINTS, OBJECTIVES
    probe = ad.Var(D._start(seed))
    for kind, name, args, weight, env, line in relations:
        table = CONSTRAINTS if kind == "ensure" else OBJECTIVES
        if name not in table:
            raise PenroseError(f"line {line}: no {'constraint' if kind == 'ensure' else 'objective'} {name!r}")

        def make(args=args, env=env, name=name, table=table):
            def f(*_):
                # points worked out in Penrose's coordinates go to the library in the page's, as shapes do
                vals = [evaluate(a, env) for a in args]
                vals = [to_page(v) if not isinstance(v, (str, list)) and not hasattr(v, "sdf_v")
                        and np.shape(ad.lift(v).value) == (2,) else v for v in vals]
                return table[name](*vals)
            f.__name__ = name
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

    # layering: "a above b" draws a after b
    for a, rel, b, env in layers:
        sa = evaluate(_Node(("path", a)), env)
        sb = evaluate(_Node(("path", b)), env)
        if sa in D.shapes and sb in D.shapes:
            top, bottom = (sa, sb) if rel == "above" else (sb, sa)
            if D.shapes.index(top) < D.shapes.index(bottom):
                D.shapes.remove(top)
                D.shapes.insert(D.shapes.index(bottom) + 1, top)
    if solve:
        D.solve()
    return D

"""From zeta(2) to the zeros of zeta: four derivations as native equation steps, narrated, with computed figures.

One native document: every derivation is one live equation whose steps start on words of the narration; the
figures are paths whose outlines are keyed frame by frame from the data (curves recomputed, never scaled),
domain colourings recomputed for every frame of the zoom, and opacity keys. Each step is coloured after it lands
by a coloured copy of its source laid over it.
"""
import base64
import io
import os
import re
import wave

import numpy as np
from PIL import Image

from splinx import Session
from splinx.anim import speech
from splinx.draw import Plot
from splinx.math import domain as dm
from splinx.math import number as nb

FAST = os.environ.get("SXZ_FAST") == "1"     # quick previews: coarser rasters, fewer zoom frames
OUT = os.environ.get("SX_EXAMPLE_OUT", os.getcwd())
W, H, FPS = 960, 540, 30
INK, DIM, FAINT, BLUE, SKY = "#16143C", "#62667E", "#C9CCDA", "#3B5BDB", "#1EAAF3"
ORANGE, VIOLET, PLUM, TEAL, GREEN, NAVY, PAPER = "#E8590C", "#6B67EE", "#7048E8", "#0C8599", "#2B8A3E", "#13113A", "#F5F5FA"
HTML = lambda c: c.lstrip("#")


def col(c, body):
    return r"{\color[HTML]{%s}%s}" % (HTML(c), body)


s = Session()
s.ex("file.new", width=W, height=H)
KEYS = {}            # (id, prop) -> [(t, value, ease)]


def key(oid, prop, t, value, ease="smooth"):
    KEYS.setdefault((oid, prop), []).append((round(float(t), 4), value, ease))


def life(oid, t_in, t_out=None, fin=0.4, fout=0.4, peak=100.0):
    """Hidden until t_in, faded in over fin, out over fout ending at t_out."""
    key(oid, "opacity", 0, 0.0, "hold")
    key(oid, "opacity", t_in, 0.0)
    key(oid, "opacity", t_in + fin, peak)
    if t_out is not None:
        key(oid, "opacity", t_out - fout, peak)
        key(oid, "opacity", t_out, 0.0)


def d_of(P):
    P = np.asarray(P, float)
    return "M" + (("%.2f,%.2f L" * len(P)) % tuple(P.ravel().tolist()))[:-2]


def path(P, stroke=INK, width=1.5, fill=None, dash=None, closed=False, effects=None, d=None):
    ap = {"stroke": stroke, "fill": fill}
    if stroke:
        ap.update(width=width, cap="round", join="round")
    if dash:
        ap["dash"] = dash
    if effects:
        ap["effects"] = effects
    src = d if d is not None else d_of(P) + (" Z" if closed else "")
    return s.ex("path.create", d=src, closed=closed, appearance=ap)["id"]


def circle_d(x, y, r):
    k = 0.5523 * r
    return (f"M{x + r:.2f},{y:.2f} C{x + r:.2f},{y + k:.2f} {x + k:.2f},{y + r:.2f} {x:.2f},{y + r:.2f} "
            f"C{x - k:.2f},{y + r:.2f} {x - r:.2f},{y + k:.2f} {x - r:.2f},{y:.2f} "
            f"C{x - r:.2f},{y - k:.2f} {x - k:.2f},{y - r:.2f} {x:.2f},{y - r:.2f} "
            f"C{x + k:.2f},{y - r:.2f} {x + r:.2f},{y - k:.2f} {x + r:.2f},{y:.2f} Z")


def dot(x, y, r, fill, stroke=None, width=1.0, glow=None):
    fx = None
    if glow:
        fx = [{"effect": "stylize.outerGlow", "params": {"color": glow, "blur": 2.0, "opacity": 100, "mode": "normal"}},
              {"effect": "stylize.outerGlow", "params": {"color": glow, "blur": 7.0, "opacity": 85, "mode": "normal"}}]
    return path(None, stroke=stroke, width=width, fill=fill, closed=True, effects=fx, d=circle_d(x, y, r))


def eq(latex, x, y, size, color=INK, anchor="left"):
    return s.ex("equation.create", latex=latex, x=x, y=y, size=size, color=color, anchor=anchor)["id"]


def length(P):
    return float(np.hypot(*np.diff(np.asarray(P, float), axis=0).T).sum())


def draw_on(oid, P, t0, t1, ease="smooth"):
    """A stroke drawn from its start between t0 and t1 (a dash as long as the path, its offset keyed)."""
    L = length(P) + 2
    key(oid, "dashOffset", 0, L, "hold")
    key(oid, "dashOffset", t0, L, ease)
    key(oid, "dashOffset", t1, 0.0)
    return L


def place(arr, rect, name="img"):
    b = io.BytesIO()
    Image.fromarray(arr).save(b, "PNG", optimize=False, compress_level=3)
    r = s.ex("file.place", name=f"{name}.png", dataBase64=base64.b64encode(b.getvalue()).decode(), rect=list(rect),
             stretch=True, link=False)
    return r["ids"][0]


def frames_between(t0, t1):
    n = max(1, int(round((t1 - t0) * FPS)))
    return [t0 + (t1 - t0) * i / n for i in range(n + 1)]


def smooth(u):
    u = min(max(u, 0.0), 1.0)
    return u * u * (3 - 2 * u)


def curve_keys(oid, t0, t1, fn, ease=smooth):
    """Outline keys on every frame from t0 to t1: fn(u) gives the points at share u (eased)."""
    ts = frames_between(t0, t1)
    for i, t in enumerate(ts):
        key(oid, "path", t, d_of(fn(ease(i / (len(ts) - 1)))), "linear")


# ------------------------------------------------------------------ narration: lines, their sound, their words
LINES = [
    ("s1a", "Euler wrote the sine function as a product over its zeros."),
    ("s1b", "Each factor adds a pair of zeros, and the products close in on the curve."),
    ("s1c", "Multiply out the product. The coefficient of x squared is minus the sum of one over n squared."),
    ("s1d", "The Taylor series of the sine gives the same coefficient as minus pi squared over six."),
    ("s1e", "Matching the two, the sum of one over n squared is pi squared over six."),
    ("s2a", "For real part above one, zeta of s is the sum of n to the minus s."),
    ("s2b", "Multiply by one minus two to the minus s, and every even term cancels."),
    ("s2c", "Then by one minus three to the minus s: the multiples of three go."),
    ("s2d", "Five and seven do the same. Every prime removes its multiples, until only the one is left."),
    ("s2e", "So zeta of s is a product over the primes."),
    ("s3a", "Riemann extended zeta to the whole complex plane, with a single pole at one."),
    ("s3b", "Colour each point by the phase of zeta. Where all colours meet, zeta is zero: at the negative even numbers,"),
    ("s3c", "and inside the critical strip, where every zero found so far lies on the line real part one half."),
    ("s3c2", "Raised by the size of zeta, the pole at one becomes a peak, and every zero a pit that reaches the floor."),
    ("s3d", "The functional equation links s with one minus s."),
    ("s3e", "Legendre's duplication formula splits gamma of one minus s, and two to the s cancels."),
    ("s3f", "The reflection formula turns the sine and a gamma factor into pi over gamma of s over two."),
    ("s3g", "Moving it across gives the same expression on both sides, with s replaced by one minus s."),
    ("s3h", "The completed zeta function is symmetric about the critical line."),
    ("s4a", "The Riemann hypothesis states that every nontrivial zero has real part one half."),
    ("s4a2", "On the twentieth of November 2026, Levent Alpöge released a proof of it in the Lean proof assistant, "
             "about seventeen million lines long."),
    ("s4a3", "The next day the Lean and Mathlib teams endorsed the formal proof, and others have checked it in Lean. "
             "No written proof has been published yet, and mathematicians say they do not yet understand why it works."),
    ("s4b", "On the critical line, Hardy's function Z of t is real, and it changes sign at every zero."),
    ("s4b2", "Traced in the plane, zeta of one half plus i t winds round and passes through zero at the height of every zero."),
    ("s4c", "Riemann's explicit formula counts primes with these zeros, starting from the smooth curve R of x."),
    ("s4d", "Each pair of zeros adds one wave. With a hundred pairs, the curve follows the staircase."),
    ("s4e", "The hypothesis is equivalent to a bound: the prime count never strays from the logarithmic integral "
            "by more than the square root of x times log x, over eight pi, once x is past 2657."),
]
LEXICON = [{"written": "Alpöge", "spoken": "Alpuh-gay"}]
# seconds of picture after a line before the next one starts (room for what the line set going)
AFTER = {"s1b": 1.0, "s1c": 0.7, "s1d": 0.5, "s1e": 1.7, "s2b": 0.5, "s2d": 0.7, "s2e": 1.5, "s3a": 0.35,
         "s3c": 1.2, "s3c2": 4.0, "s3e": 0.7, "s3f": 0.5, "s3g": 0.7, "s3h": 3.0, "s4a": 0.4, "s4a2": 0.4, "s4a3": 0.7,
         "s4b": 1.6, "s4b2": 4.4, "s4c": 0.5, "s4d": 2.6, "s4e": 3.2}
SOUND, WORDS, START, LEN = {}, {}, {}, {}
t = 0.8
for name, text in LINES:
    wav = speech.speak(text, voice="af_sarah", wpm=160, engine="kokoro", lexicon=LEXICON)
    with wave.open(wav) as w:
        LEN[name] = w.getnframes() / w.getframerate()
    SOUND[name], WORDS[name], START[name] = wav, speech.words(wav), t
    t += LEN[name] + AFTER.get(name, 0.35)
END = t + 0.6


def at(line, word, n=1, end=False):
    """When `word` (its n-th time in the line) is said, or its end."""
    k = 0
    for w in WORDS[line]:
        if re.sub(r"[^\w']", "", w["text"]).lower() == word.lower():
            k += 1
            if k == n:
                return START[line] + (w["end"] if end else w["start"])
    raise KeyError(f"{word!r} not in {line}")


def line_end(line):
    return START[line] + LEN[line]


MARKS = {}


def mark(line, word, n=1):
    """A Timeline marker on a narration word, for steps to start on."""
    name = f"{line}-{word.lower()}" + (f"-{n}" if n > 1 else "")
    if name not in MARKS:
        MARKS[name] = at(line, word, n)
        s.ex("anim.marker.set", name=name, t=round(MARKS[name], 3))
    return name


s.ex("anim.settings", duration=round(END, 2), fps=FPS)
bg = path([[0, 0], [W, 0], [W, H], [0, H]], stroke=None, fill=PAPER, closed=True)


# ------------------------------------------------------------------ equations with steps, and their coloured copies
def glyph_layout(latex, size):
    """[(atom text, x, y, w, h)] of each glyph of `latex` set at `size`, relative to the anchor of a left-anchored
    equation at (0, 0)."""
    tmp = eq(latex, 0, 0, size)
    g = s.ex("equation.glyphs", id=tmp)["glyphs"]
    b = s.ex("anim.boundsAt", id=tmp, t=0)
    s.ex("edit.clear", ids=[tmp])
    texts = [p["aText"] for p in sorted(s.ex("equation.match", a=latex, b=latex)["pairs"], key=lambda p: p["a"] if p["a"] is not None else 1e9)]
    k = size / 10
    x0 = b["x"] - min(q["bbox"]["x"] for q in g) * k
    y0 = b["y"] - min(q["bbox"]["y"] for q in g) * k
    return [(texts[i] if i < len(texts) else None, x0 + q["bbox"]["x"] * k, y0 + q["bbox"]["y"] * k,
             q["bbox"]["width"] * k, q["bbox"]["height"] * k) for i, q in enumerate(g)]


def equals_x(latex, size):
    """x of the left edge of the first '=' of `latex` (left-anchored at 0)."""
    for txt, x, y, w, h in glyph_layout(latex, size):
        if txt in ("=", r"\approx"):
            return x
    raise ValueError("no = in " + latex)


DS = "\\displaystyle "
ALL_STEPS = []   # every derivation's steps (SXZ_STEPS writes them out)


def strip_tags(latex):
    """The source without \\morphid{name}{…} marks (kept: the marked part)."""
    out, i = [], 0
    while True:
        j = latex.find(r"\morphid{", i)
        if j < 0:
            return "".join(out) + latex[i:]
        out.append(latex[i:j])
        k = latex.index("}", j + 9) + 1          # past the name
        depth, m = 0, k
        while True:                                # the marked group, braces balanced
            if latex[m] == "{":
                depth += 1
            elif latex[m] == "}":
                depth -= 1
                if depth == 0:
                    break
            m += 1
        out.append(latex[k + 1:m])
        i = m + 1


def fix(latex):
    """\\cdots right before a closing bracket stops a source being traced to its terms; braced, it traces."""
    return latex.replace(r"{\cdots}", r"\cdots").replace(r"\cdots", r"{\cdots}")


class Derivation:
    """One live equation and its steps; each step may have a coloured copy laid over it once it has landed."""

    def __init__(self, first, x, y, size, eq_at=None):
        first = DS + fix(first)
        self.size, self.y = size, y
        if eq_at is not None:     # place it so that its '=' stands at x = eq_at
            x = eq_at - equals_x(strip_tags(first).replace(r"\cancel", ""), size)
        self.x = x
        self.id = eq(strip_tags(first).replace(r"\cancel", ""), x, y, size)
        self.steps = []           # dicts for equation.steps
        self.copies = []          # (coloured latex, rest time, until)

    def step(self, latex, word=None, t=None, coloured=None, **opts):
        st = {"latex": DS + fix(latex), "copies": False}   # a glyph only travels to what it really is
        coloured = DS + fix(coloured) if coloured else None
        if word is not None:
            st["word"] = word
        else:
            st["t"] = t
        if "hints" in opts:
            opts = dict(opts, hints=[{"a": fix(h["a"]), "b": fix(h["b"])} for h in opts["hints"]])
        st.update(opts)
        self.steps.append((st, coloured))
        return self

    def commit(self, t_in, t_out=None):
        steps = [st for st, _ in self.steps]
        ALL_STEPS.append(steps)
        r = s.ex("equation.steps", id=self.id, steps=steps)
        for a_, b_ in zip(steps, steps[1:]):   # how each step plays: shown as a replacement? glyphs colliding?
            o = {k: b_[k] for k in ("hints", "force", "copies") if k in b_}
            m = s.ex("equation.match", a=a_["latex"], b=b_["latex"], **o)
            print(f"  step carry {m['carry']:.2f} replace {m['replace']} collisions {m['collisions']}: {b_['latex'][14:60]}")
        life(self.id, t_in, t_out)
        # rest times: where each step is complete
        info = []
        for st, coloured in self.steps:
            if "word" in st:
                t0 = MARKS[st["word"]] + st.get("offset", 0.0)
                info.append((t0 + st.get("duration", 1.0), t0))
            else:
                t1 = st["t"]
                info.append((t1, t1 - st.get("duration", 1.0)))
        for i, (st, coloured) in enumerate(self.steps):
            rest = info[i][0] if i else t_in + 0.4
            until = info[i + 1][1] if i + 1 < len(info) else (t_out if t_out is not None else END)
            if not coloured or until - rest < 0.9:   # colour only a step that stays long enough to be read
                continue
            src = coloured
            cid = eq(strip_tags(src), self.x, self.y, self.size)
            a = s.ex("anim.boundsAt", id=self.id, t=rest + 0.05)
            b = s.ex("anim.boundsAt", id=cid, t=0)
            s.ex("object.move", ids=[cid], dx=a["x"] - b["x"], dy=(a["y"] + a["height"]) - (b["y"] + b["height"]))
            key(cid, "opacity", 0, 0.0, "hold")
            key(cid, "opacity", rest, 0.0)
            key(cid, "opacity", rest + 0.35, 100.0)
            key(cid, "opacity", max(rest + 0.4, until - 0.2), 100.0)
            key(cid, "opacity", max(rest + 0.45, until), 0.0)
        return r


def label(latex, x, y, size=11, color=DIM, anchor="center"):
    return eq(latex, x, y, size, color, anchor)


# ================================================================== 1. zeta(2) = pi^2 / 6
A = Plot(70, 200, 470, 285, (-4.4, 4.4), (-0.6, 1.2))
xs = np.linspace(-4.4, 4.4, 701)
sinc = np.sinc(xs)
S1_IN, S1_OUT = START["s1a"] - 0.4, START["s2a"] - 0.1


def clip_to(ids, box):
    """The objects inside a clipping group cut to the box (x, y, w, h); returns the group."""
    x0, y0, w, h = box
    m = path([[x0, y0], [x0 + w, y0], [x0 + w, y0 + h], [x0, y0 + h]], stroke=None, fill="#000000", closed=True)
    s.ex("select.set", ids=list(ids) + [m])
    g = s.ex("object.clippingMask.make")["id"]
    s.ex("select.none")
    return g


def axes(P, xt, yt, t_in, t_out, xl=None, yl=None, size=11, clip=True):
    ids = []
    for v in xt:
        ids.append(path([[P.X(v), P.y0], [P.X(v), P.y0 + P.h]], stroke=FAINT, width=0.6))
        ids.append(label(f"{v:g}".replace("-", "-") if not isinstance(v, str) else v, P.X(v), P.y0 + P.h + 15, size))
    for v in yt:
        ids.append(path([[P.x0, P.Y(v)], [P.x0 + P.w, P.Y(v)]], stroke=FAINT, width=0.6))
        ids.append(label(f"{v:g}", P.x0 - 7, P.Y(v) + size * 0.35, size, anchor="right"))
    if P.ya < 0 < P.yb:
        ids.append(path([[P.x0, P.Y(0)], [P.x0 + P.w, P.Y(0)]], stroke=DIM, width=0.9))
    if P.xa < 0 < P.xb:
        ids.append(path([[P.X(0), P.y0], [P.X(0), P.y0 + P.h]], stroke=DIM, width=0.9))
    if xl:
        ids.append(label(xl, P.x0 + P.w + 8, P.Y(0) + 4 if P.ya < 0 < P.yb else P.y0 + P.h + 4, size + 2, INK, "left"))
    if yl:
        ids.append(label(yl, P.x0, P.y0 - 9, size + 2, INK, "center"))
    for i in ids:
        life(i, t_in, t_out)
    return ids


axes(A, list(range(-4, 5)), [-0.5, 0.5, 1], S1_IN, S1_OUT, xl="x", yl=None)
box_A = (A.x0, A.y0, A.w, A.h)
sinc_P = A.P(xs, sinc)
sinc_id = path(sinc_P, stroke=INK, width=2.2, dash=[length(sinc_P) + 2] * 2)
life(sinc_id, S1_IN, S1_OUT, fin=0.1)
draw_on(sinc_id, sinc_P, at("s1a", "sine"), at("s1a", "zeros") + 0.2)
lab_sinc = label(r"\frac{\sin \pi x}{\pi x}", A.X(0.62), A.Y(1.08), 14, INK, "left")
life(lab_sinc, at("s1a", "function"), S1_OUT)
# the zeros: dots at ±1 … ±4
zero_dots = {}
for n in range(1, 5):
    for sg in (-1, 1):
        zid = dot(A.X(sg * n), A.Y(0), 3.6, ORANGE)
        zero_dots[(n, sg)] = zid
        life(zid, at("s1a", "zeros") + 0.08 * n, S1_OUT, fin=0.3)


def product(N, x=xs):
    return np.prod([1 - x ** 2 / n ** 2 for n in range(1, N + 1)], axis=0) if N else np.ones_like(x)


# partial products P_N, N = 1 … 8, each step a continuous homotopy
prod_id = path(A.P(xs, product(1)), stroke=BLUE, width=1.8)
t_b0 = at("s1b", "factor")
life(clip_to([prod_id], box_A), t_b0 - 0.2, S1_OUT, fin=0.4)
key(prod_id, "path", 0, d_of(A.P(xs, product(1))), "hold")
t_b1 = line_end("s1b") + 0.9
NMAX = 8
step_len = (t_b1 - t_b0) / (NMAX - 1)
for N in range(1, NMAX):
    a, b = product(N), product(N + 1)
    t0 = t_b0 + (N - 1) * step_len
    curve_keys(prod_id, t0 + 0.05, t0 + step_len * 0.85, lambda u, a=a, b=b: A.P(xs, (1 - u) * a + u * b))
    if N + 1 <= 4:   # a new pair of zeros is pinned: its dots pulse
        for sg in (-1, 1):
            zid = zero_dots[(N + 1, sg)]
            key(zid, "scale", 0, 1.0, "hold")
            key(zid, "scale", t0 + step_len * 0.5, 1.0)
            key(zid, "scale", t0 + step_len * 0.7, 1.9)
            key(zid, "scale", t0 + step_len * 0.95, 1.0)
for N in range(1, NMAX + 1):
    lid = label(r"\prod_{n \le %d}\Bigl(1 - \frac{x^2}{n^2}\Bigr)" % N, A.X(-4.25), A.Y(1.08), 13, BLUE, "left")
    t0 = t_b0 - 0.2 if N == 1 else t_b0 + (N - 2) * step_len + step_len * 0.85
    t1 = t_b0 + (N - 1) * step_len + step_len * 0.85 if N < NMAX else S1_OUT
    key(lid, "opacity", 0, 0.0, "hold")
    key(lid, "opacity", t0, 0.0, "hold" if N > 1 else "smooth")
    key(lid, "opacity", t0 + (0.4 if N == 1 else 0.0), 100.0, "hold")
    key(lid, "opacity", t1, 0.0 if N < NMAX else 100.0, "hold")
    if N == NMAX:
        key(lid, "opacity", S1_OUT - 0.4, 100.0)
        key(lid, "opacity", S1_OUT, 0.0)

# the osculating parabola 1 - c x^2: c = the partial sum S_8, then on to pi^2/6
SN = np.cumsum(1.0 / np.arange(1, 4001) ** 2)
xp = np.linspace(-1.25, 1.25, 161)
par = lambda c: A.P(xp, np.maximum(1 - c * xp ** 2, -2.0))
par_id = path(par(SN[NMAX - 1]), stroke=ORANGE, width=1.8, dash=[5, 4])
t_coef = at("s1c", "coefficient")
life(clip_to([par_id], box_A), t_coef, S1_OUT)

# equation A: the product, multiplied out, then matched
SIZE1 = 20
EQX = 300
A0 = r"\frac{\sin \pi x}{\pi x} = \prod_{n=1}^{\infty}\Bigl(1 - \frac{x^2}{n^2}\Bigr)"
A1 = (r"\frac{\sin \pi x}{\pi x} = \Bigl(1 - \frac{x^2}{1}\Bigr)\Bigl(1 - \frac{x^2}{4}\Bigr)\Bigl(1 - \frac{x^2}{9}\Bigr)"
      r"\Bigl(1 - \frac{x^2}{16}\Bigr)\cdots")
SUM = r"1 + \frac{1}{4} + \frac{1}{9} + \frac{1}{16} + \cdots"
A2 = r"\frac{\sin \pi x}{\pi x} = 1 - \Bigl(%s\Bigr)x^2 + \cdots" % SUM
A2c = r"\frac{\sin \pi x}{\pi x} = 1 - %s + \cdots" % col(ORANGE, r"\Bigl(%s\Bigr)x^2" % SUM)
T2 = r"1 - \frac{\pi^2}{6}x^2 + \cdots"
A3 = r"\cancel{1 -} \frac{\pi^2}{6}\cancel{x^2 + \cdots} = \cancel{1 -} \Bigl(%s\Bigr)\cancel{x^2 + \cdots}" % SUM
A4 = r"\frac{\pi^2}{6} = %s" % SUM
A4c = r"%s = %s" % (col(ORANGE, r"\frac{\pi^2}{6}"), col(ORANGE, SUM))
A5 = r"\frac{\pi^2}{6} = \sum_{n=1}^{\infty}\frac{1}{n^2}"
A6 = r"\frac{\pi^2}{6} = \sum_{n=1}^{\infty}\frac{1}{n^2} = \zeta(2)"
A6c = r"%s = \sum_{n=1}^{\infty}\frac{1}{n^2} = \zeta(2)" % col(ORANGE, r"\frac{\pi^2}{6}")
FACTOR = r"\Bigl(1 - \frac{x^2}{n^2}\Bigr)"
dA = Derivation(A0, 0, 78, SIZE1, eq_at=EQX)
dA.step(A0, t=0)
dA.step(A1, word=mark("s1c", "Multiply"), duration=1.3, force=True)
dA.step(A2, word=mark("s1c", "coefficient"), duration=1.3, coloured=A2c)
# substitute the Taylor series for the left side, then strike what both sides share
dA.step(A3, word=mark("s1e", "Matching"), duration=1.2, copies=False,
        hints=[{"a": r"\frac{\sin \pi x}{\pi x}", "b": T2}])
dA.step(A4, word=mark("s1e", "sum"), duration=1.3, strikeColor=ORANGE)
dA.step(A5, word=mark("s1e", "is"), duration=1.1, hints=[{"a": SUM, "b": r"\sum_{n=1}^{\infty}\frac{1}{n^2}"}])
dA.step(A6, word=mark("s1e", "six"), duration=1.0, coloured=A6c)
dA.commit(START["s1a"], S1_OUT)

# equation B: the Taylor series
B0 = r"\sin y = y - \frac{y^3}{6} + \frac{y^5}{120} - \cdots"
B1 = r"\sin \pi x = \pi x - \frac{\pi^3 x^3}{6} + \frac{\pi^5 x^5}{120} - \cdots"
B2 = r"\frac{\sin \pi x}{\pi x} = 1 - \frac{\pi^2}{6}x^2 + \frac{\pi^4}{120}x^4 - \cdots"
B2c = r"\frac{\sin \pi x}{\pi x} = 1 - %s + \frac{\pi^4}{120}x^4 - \cdots" % col(ORANGE, r"\frac{\pi^2}{6}x^2")
t_tay = at("s1d", "Taylor")
dB = Derivation(B0, 0, 146, SIZE1, eq_at=EQX)
dB.step(B0, t=0)
dB.step(B1, word=mark("s1d", "sine"), duration=1.1)
dB.step(B2, word=mark("s1d", "coefficient"), duration=1.3, coloured=B2c)
t_go = at("s1e", "pi") - 0.2
dB.commit(t_tay - 0.3, t_go + 0.9)

# right: the partial sums S_N creeping up to pi^2/6
R = Plot(640, 200, 270, 285, (0, 40), (1.0, 1.7))
t_r = at("s1e", "sum") - 0.3
axes(R, [0, 10, 20, 30, 40], [1.0, 1.2, 1.4, 1.6], t_r - 0.4, S1_OUT, xl="N")
lim = path([[R.x0, R.Y(np.pi ** 2 / 6)], [R.x0 + R.w, R.Y(np.pi ** 2 / 6)]], stroke=ORANGE, width=1.4, dash=[6, 4])
life(lim, t_r, S1_OUT)
lab_R = label(r"\sum_{n \le N} \frac{1}{n^2}", R.x0 + R.w - 4, R.Y(1.12), 14, BLUE, "right")
life(lab_R, t_r, S1_OUT)
for N in range(1, 41):
    did = dot(R.X(N), R.Y(SN[N - 1]), 2.6, BLUE)
    life(did, t_r + 0.06 * N, S1_OUT, fin=0.2)
# the parabola's curvature follows the partial sums to pi^2/6
curve_keys(par_id, t_r + 0.2, t_r + 2.6, lambda u: par(SN[NMAX - 1] + u * (np.pi ** 2 / 6 - SN[NMAX - 1])))
# pi^2/6 travels from equation B onto the line it is the height of
gl = glyph_layout(DS + B2, SIZE1)
eqx_B = next(g[1] for g in gl if g[0] == "=")
pis = [g for g in gl if g[0] and ("pi" in g[0]) and g[1] > eqx_B]
bB = s.ex("anim.boundsAt", id=dB.id, t=t_go - 0.3)
ox, oy = bB["x"] - min(g[1] for g in gl), bB["y"] - min(g[2] for g in gl)
num = [g for g in gl if g[1] >= pis[0][1] - 1 and g[1] <= pis[0][1] + 12 and g[0] and g[0] != "="]
fx = ox + min(g[1] for g in num)
fy_top = oy + min(g[2] for g in num)
trav = label(DS + r"\frac{\pi^2}{6}", fx, 0, SIZE1, ORANGE, "left")
bt = s.ex("anim.boundsAt", id=trav, t=0)
s.ex("object.move", ids=[trav], dx=fx - bt["x"], dy=fy_top - bt["y"])
gy0 = fy_top - dB.y
key(trav, "opacity", 0, 0.0, "hold")
key(trav, "opacity", t_go - 0.3, 0.0)
key(trav, "opacity", t_go, 100.0)
key(trav, "opacity", S1_OUT - 0.4, 100.0)
key(trav, "opacity", S1_OUT, 0.0)
tx, ty = R.x0 + 8 - fx, R.Y(np.pi ** 2 / 6) - bt["height"] - 6 - fy_top
key(trav, "x", 0, 0.0, "hold")
key(trav, "x", t_go, 0.0)
key(trav, "x", t_go + 1.4, tx)
key(trav, "y", 0, 0.0, "hold")
key(trav, "y", t_go, 0.0, "out")
key(trav, "y", t_go + 1.4, ty)
lab_lim = label(r"= 1.6449\ldots", R.x0 + 8 + bt["width"] + 6, R.Y(np.pi ** 2 / 6) - 6 - bt["height"] / 2 + 4, 13, ORANGE, "left")
life(lab_lim, t_go + 1.4, S1_OUT)

# ================================================================== 2. the Euler product, by the sieve
S2_IN, S2_OUT = START["s2a"] - 0.3, START["s3a"] - 0.2
SIZE2 = 17
EQX2 = 405
PR = {2: BLUE, 3: SKY, 5: VIOLET, 7: TEAL}
F2, F3, F5, F7 = (r"\morphid{f%d}{\bigl(1 - %d^{-s}\bigr)}" % (p, p) for p in (2, 3, 5, 7))
F2c, F3c, F5c, F7c = (col(PR[p], r"\bigl(1 - %d^{-s}\bigr)" % p) for p in (2, 3, 5, 7))


def series(ns, cancel=(), rest=False):
    """1 + 2^{-s} + …; a cancelled term is struck with its plus sign; rest: everything after the 1 struck."""
    terms = []
    for n in ns:
        t = "1" if n == 1 else (r"+ \cancel{%d^{-s}}" if False else "+ %d^{-s}") % n
        terms.append(r"\cancel{%s}" % t if n in cancel and n != 1 else t)
    tail = r"+ {\cdots}"
    if rest:   # every term after the 1 struck, each with its plus sign
        return " ".join([terms[0]] + [r"\cancel{%s}" % t for t in terms[1:]] + [r"\cancel{%s}" % tail])
    return " ".join(terms) + " " + tail


ZS = r"\zeta(s) = "
S0 = ZS + series(range(1, 10))
S1 = F2 + ZS + series(range(1, 10), cancel=(2, 4, 6, 8))
S2 = F2 + ZS + series([1, 3, 5, 7, 9, 11, 13])
S2c = F2c + ZS + series([1, 3, 5, 7, 9, 11, 13])
S3 = F3 + F2 + ZS + series([1, 3, 5, 7, 9, 11, 13], cancel=(3, 9))
S4 = F3 + F2 + ZS + series([1, 5, 7, 11, 13, 17, 19])
S4c = F3c + F2c + ZS + series([1, 5, 7, 11, 13, 17, 19])
S4x = F7 + F5 + F3 + F2 + ZS + series([1, 5, 7, 11, 13, 17, 19], cancel=(5, 7))
S5 = F7 + F5 + F3 + F2 + ZS + series([1, 11, 13, 17, 19, 23], rest=True)
S5c = F7c + F5c + F3c + F2c + ZS + series([1, 11, 13, 17, 19, 23])
S6 = r"{\cdots}" + F7 + F5 + F3 + F2 + r"\zeta(s) = 1"
S7 = r"\morphid{P}{\prod_{p}} \bigl(\morphid{q}{1 - p^{-s}}\bigr)\morphid{z}{\zeta(s)} = \morphid{one}{1}"
S8 = r"\morphid{z}{\zeta(s)} = \morphid{P}{\prod_{p}} \frac{\morphid{one}{1}}{\morphid{q}{1 - p^{-s}}}"
S8c = r"\zeta(s) = \prod_{p} %s" % col(ORANGE, r"\frac{1}{1 - p^{-s}}")
dS = Derivation(S0, 0, 84, SIZE2, eq_at=EQX2)
dS.step(S0, t=0)
dS.step(S1, word=mark("s2b", "Multiply"), duration=1.2)
dS.step(S2, word=mark("s2b", "cancels"), duration=1.4, strikeColor=BLUE, coloured=S2c)
dS.step(S3, word=mark("s2c", "Then"), duration=1.2)
dS.step(S4, word=mark("s2c", "multiples"), duration=1.4, strikeColor=SKY, coloured=S4c)
dS.step(S4x, word=mark("s2d", "Five"), duration=1.1)
dS.step(S5, word=mark("s2d", "same"), duration=1.3, strikeColor=VIOLET, coloured=S5c)
dS.step(S6, word=mark("s2d", "until"), duration=1.2, strikeColor=DIM)
dS.step(S7, word=mark("s2e", "So"), duration=1.2,
        hints=[{"a": F2, "b": r"\bigl(\morphid{q}{1 - p^{-s}}\bigr)"}])
dS.step(S8, word=mark("s2e", "product"), duration=1.3, coloured=S8c)
S8_OUT = START["s4a"] + 0.2
dS.commit(START["s2a"], S8_OUT)

# the integers 1 … 60, struck in the colour of the prime that removes them
GX, GY, CW, CH = 205, 190, 56, 48
cells = {}
for n in range(1, 61):
    r_, c_ = divmod(n - 1, 10)
    cx, cy = GX + c_ * CW + CW / 2, GY + r_ * CH + CH / 2
    nid = label(str(n), cx, cy + 6, 17, INK)
    cells[n] = (cx, cy, nid)
    life(nid, S2_IN + 0.3 + 0.008 * n, S2_OUT, fin=0.3)
alive = set(range(1, 61))
sieve = [(2, at("s2b", "even") - 0.2, at("s2b", "cancels", end=True) + 0.4),
         (3, at("s2c", "multiples") - 0.2, at("s2c", "go", end=True) + 0.4),
         (5, at("s2d", "Five"), at("s2d", "Five") + 0.9),
         (7, at("s2d", "seven"), at("s2d", "seven") + 0.9)]
later = [p for p in range(11, 60) if all(p % q for q in range(2, p))]
t_every = at("s2d", "Every")
t_left = at("s2d", "one", end=True)
sieve += [(p, t_every + (t_left - t_every - 0.6) * i / len(later), None) for i, p in enumerate(later)]


def strike(n, t0, c):
    cx, cy, nid = cells[n]
    P = np.array([[cx - 13, cy + 11], [cx + 13, cy - 11]])
    sid = path(P, stroke=c, width=2.2, dash=[length(P) + 2] * 2)
    draw_on(sid, P, t0, t0 + 0.25)
    life(sid, t0, S2_OUT, fin=0.05)
    key(nid, "opacity", t0 + 0.1, 100.0)
    key(nid, "opacity", t0 + 0.45, 28.0)
    key(nid, "opacity", S2_OUT - 0.4, 28.0)


for p, t0, t1 in sieve:
    c = PR.get(p, DIM)
    cx, cy, nid = cells[p]
    ring = path(None, stroke=c, width=1.8, d=circle_d(cx, cy, 17))
    life(ring, t0 - 0.15, S2_OUT, fin=0.25)
    hit = [m for m in sorted(alive) if m % p == 0]
    span = (t1 - t0 - 0.3) if t1 else 0.25
    for i, m in enumerate(hit):
        strike(m, t0 + span * i / max(1, len(hit)), c)
    alive -= set(hit)
one = path(None, stroke=ORANGE, width=2.2, d=circle_d(cells[1][0], cells[1][1], 17))
life(one, t_left - 0.1, S2_OUT, fin=0.3)
# the check at s = 2: the product over primes up to 1000 against pi^2/6
primes = [p for p in range(2, 1000) if all(p % q for q in range(2, int(p ** 0.5) + 1))]
prod2 = float(np.prod([1 / (1 - p ** -2.0) for p in primes]))
chk = label(r"s = 2:\ \ \prod_{p < 1000} \frac{1}{1 - p^{-2}} = %.5f\ldots \qquad \frac{\pi^2}{6} = %.5f\ldots"
            % (int(prod2 * 1e5) / 1e5, int(np.pi ** 2 / 6 * 1e5) / 1e5), W / 2, 506, 14, DIM)
life(chk, at("s2e", "primes") + 0.4, S2_OUT)

# ================================================================== 3. zeta in the complex plane
# t (Im s) runs across, sigma (Re s) up, so the strip shares its t axis with Z(t) below
PX, PY, PW, PH = 70, 150, 830, 200
WIN0 = (-41.5, 41.5, -10.0, 10.0)     # t range, sigma range: equal units
WIN1 = (-1.0, 50.0, -1.5, 2.5)
RES = 1.0 if FAST else 2.0
S3_IN = START["s3a"] - 0.1


def plot_of(win):
    return Plot(PX, PY, PW, PH, (win[0], win[1]), (win[2], win[3]))


def zeta_ts(z):
    """zeta at s = sigma + i t for z = t + i sigma (the plot's x is t, its y sigma)."""
    sgm = z.imag
    out = nb.zeta(sgm + 1j * z.real)
    return out


def rgb_of(win, f=zeta_ts, res=RES):
    return dm.domain_rgb(plot_of(win), f, res=res, modulus="lines", strength=0.45)


def lerp_win(u):
    a, b = np.array(WIN0), np.array(WIN1)
    # zoom in on the log of the half-widths, centres moving with them
    c0, c1 = (a[[0, 2]] + a[[1, 3]]) / 2, (b[[0, 2]] + b[[1, 3]]) / 2
    h0, h1 = (a[[1, 3]] - a[[0, 2]]) / 2, (b[[1, 3]] - b[[0, 2]]) / 2
    h = h0 * (h1 / h0) ** u
    w_ = (h - h0) / (h1 - h0)
    c = c0 + (c1 - c0) * w_
    return (c[0] - h[0], c[0] + h[0], c[1] - h[1], c[1] + h[1])


plane_ids = []
t_zoom0 = at("s3c", "critical") - 0.6
t_zoom1 = t_zoom0 + 2.6
start_img = place(rgb_of(WIN0), (PX, PY, PW, PH), "zeta-wide")
life(start_img, S3_IN, None, fin=0.6)
key(start_img, "opacity", t_zoom0, 100.0, "hold")
key(start_img, "opacity", t_zoom0 + 1 / FPS, 0.0, "hold")
zts = frames_between(t_zoom0, t_zoom1)
zstep = 2 if FAST else 1
for i in range(1, len(zts) - 1, zstep):
    u = smooth(i / (len(zts) - 1))
    fid = place(rgb_of(lerp_win(u), res=0.8 if FAST else 1.5), (PX, PY, PW, PH), f"zeta-zoom-{i}")
    key(fid, "opacity", 0, 0.0, "hold")
    key(fid, "opacity", zts[i], 100.0, "hold")
    key(fid, "opacity", zts[min(i + zstep, len(zts) - 1)], 0.0, "hold")
strip_img = place(rgb_of(WIN1), (PX, PY, PW, PH), "zeta-strip")
P1 = plot_of(WIN1)
t_lam = at("s3h", "completed") + 0.2
LAM_OUT = START["s4a"] + 0.6
# Lambda's modulus over the strip, divided by a function of t alone: exactly symmetric about Re s = 1/2
def lam_ts(z):
    sg, tt = z.imag, z.real
    sv = sg + 1j * tt
    lam = np.pi ** (-sv / 2) * nb._gamma(sv / 2) * nb.zeta(sv)
    norm = np.abs(np.pi ** -0.25 * nb._gamma(0.25 + 0.5j * tt))
    return np.abs(lam) / norm + 0j


def landscape(win, f, res):
    """|f| as a relief: dark navy at the zeros rising through plum and sky to paper, with level lines."""
    Pw = plot_of(win)
    nx, ny = int(round(PW * res)), int(round(PH * res))
    x = Pw.xa + (np.arange(nx) + 0.5) / nx * (Pw.xb - Pw.xa)
    y = Pw.yb - (np.arange(ny) + 0.5) / ny * (Pw.yb - Pw.ya)
    z = x[None, :] + 1j * y[:, None]
    L = np.log2(np.maximum(np.abs(f(z)), 1e-12))
    u = np.clip((L + 4.0) / 7.0, 0, 1)[..., None]
    ramp = np.array([[0x13, 0x11, 0x3A], [0x70, 0x48, 0xE8], [0x1E, 0xAA, 0xF3], [0xF5, 0xF5, 0xFA]], float)
    k = np.minimum((u * 3).astype(int), 2)
    fr = u * 3 - k
    rgb = ramp[k[..., 0]] * (1 - fr) + ramp[k[..., 0] + 1] * fr
    gy, gx = np.gradient(L)
    g = np.hypot(gx, gy) + 1e-9
    dist = np.abs(L - np.round(L)) / g       # distance to the nearest level line, in pixels
    a = np.clip(1.2 - dist / (0.6 * res), 0, 1)[..., None] * 0.35
    rgb = rgb * (1 - a) + np.array([0x13, 0x11, 0x3A]) * a
    return np.clip(rgb + 0.5, 0, 255).astype(np.uint8)


lam_rgb = landscape(WIN1, lam_ts, RES)
yh = P1.Y(0.5)
cut = int(round((yh - PY) * RES))
lam_img = place(lam_rgb[:cut], (PX, PY, PW, yh - PY), "lambda-upper-half")        # Re s > 1/2
lam_low = place(lam_rgb[cut:], (PX, yh, PW, PY + PH - yh), "lambda-lower-half")   # Re s < 1/2
S4_OUT_STRIP = START["s4c"] + 0.4
key(strip_img, "opacity", 0, 0.0, "hold")
key(strip_img, "opacity", zts[-2], 100.0, "hold")
key(strip_img, "opacity", S4_OUT_STRIP - 0.5, 100.0)
key(strip_img, "opacity", S4_OUT_STRIP, 0.0)
frame_ = path([[PX, PY], [PX + PW, PY], [PX + PW, PY + PH], [PX, PY + PH]], stroke=INK, width=0.8, closed=True)
life(frame_, S3_IN, S4_OUT_STRIP)
# the wide view: pole at 1, trivial zeros at -2, -4, ...
P0 = plot_of(WIN0)
wide = []
pole = path(None, stroke=PAPER, width=1.6, d=circle_d(P0.X(0), P0.Y(1), 6))
wide.append((pole, at("s3a", "pole")))
lp = label("1", P0.X(0) + 12, P0.Y(1) + 4, 12, PAPER, "left")
wide.append((lp, at("s3a", "pole")))
for k_, v in enumerate((-2, -4, -6, -8)):
    rid = path(None, stroke=PAPER, width=1.4, d=circle_d(P0.X(0), P0.Y(v), 5))
    wide.append((rid, at("s3b", "negative") + 0.15 * k_))
    lid = label(str(v).replace("-", "-"), P0.X(0) + 11, P0.Y(v) + 4, 11, PAPER, "left")
    wide.append((lid, at("s3b", "negative") + 0.15 * k_))
for oid, t0 in wide:
    life(oid, t0, t_zoom0 - 0.05, fin=0.3, fout=0.3)
ax_wide = [label(r"\operatorname{Re} s", PX - 8, PY + 12, 12, INK, "right"),
           label(r"\operatorname{Im} s", PX + PW + 6, PY + PH + 5, 12, INK, "left")]
for oid in ax_wide:
    life(oid, S3_IN + 0.3, S4_OUT_STRIP)
# the strip view: ticks, the critical line, the zeros
t_land = zts[-1]
ZEROS = nb.zeta_zeros(100)
strip_items = []
for tv in range(0, 51, 10):
    strip_items.append(path([[P1.X(tv), PY + PH], [P1.X(tv), PY + PH + 4]], stroke=INK, width=0.8))
    strip_items.append(label(str(tv), P1.X(tv), PY + PH + 16, 11))
for sv, txt in ((0, "0"), (0.5, r"\tfrac12"), (1, "1")):
    strip_items.append(path([[PX - 4, P1.Y(sv)], [PX, P1.Y(sv)]], stroke=INK, width=0.8))
    strip_items.append(label(txt, PX - 7, P1.Y(sv) + 4, 11, DIM, "right"))
for sv in (0, 1):
    strip_items.append(path([[PX, P1.Y(sv)], [PX + PW, P1.Y(sv)]], stroke=PAPER, width=0.8, dash=[3, 3]))
for oid in strip_items:
    life(oid, t_land, S4_OUT_STRIP)
crit = path([[PX, P1.Y(0.5)], [PX + PW, P1.Y(0.5)]], stroke=ORANGE, width=1.6, dash=[7, 4])
life(crit, at("s3c", "line"), S4_OUT_STRIP)
zero_ids = []
for k_, g in enumerate(ZEROS[ZEROS < 50]):
    zid = dot(P1.X(g), P1.Y(0.5), 3.4, PAPER, stroke=ORANGE, width=1.4, glow=ORANGE)
    zero_ids.append(zid)
    life(zid, at("s3c", "zero") + 0.12 * k_, S4_OUT_STRIP, fin=0.3)
for k_, g in enumerate(ZEROS[:3]):
    lid = label("%.2f\\ldots" % (int(g * 100) / 100), P1.X(g), P1.Y(0.5) - 12, 11, PAPER)
    life(lid, at("s3c", "half") + 0.2 * k_, START["s3d"] - 0.1)

# the functional equation, derived (bottom band)
SIZE3 = 18
G1 = r"\morphid{g1}{\Gamma\Bigl(\frac{1-s}{2}\Bigr)}"     # the factors that survive the derivation, tagged
G2 = r"\Gamma\Bigl(1-\frac{s}{2}\Bigr)"
Z1 = r"\morphid{z1}{\zeta(1-s)}"
GS = r"\morphid{gs}{\Gamma(s/2)}"
F0 = r"\zeta(s) = 2^{s}\pi^{s-1}\sin\frac{\pi s}{2}\,\Gamma(1-s)\," + Z1
F0c = r"\zeta(s) = 2^{s}\pi^{s-1}\sin\frac{\pi s}{2}\,\Gamma(1-s)\,%s" % col(PLUM, r"\zeta(1-s)")
F1 = (r"\zeta(s) = \cancel{2^{s}}\pi^{s-1}\sin\frac{\pi s}{2}\,\cancel{2^{-s}}\pi^{-1/2}\," + G1 + G2 + Z1)
DUP = r"\cancel{2^{-s}}\pi^{-1/2}\," + G1 + G2
F2_ = r"\zeta(s) = \pi^{s-3/2}\sin\frac{\pi s}{2}\," + G2 + G1 + Z1
F2c_ = (r"\zeta(s) = \pi^{s-3/2}%s" % col(PLUM, r"\sin\frac{\pi s}{2}\," + G2)) + G1 + Z1
F3_ = r"\zeta(s) = \frac{\pi^{s-1/2}}{" + GS + r"}\," + G1 + Z1
F4_ = GS + r"\zeta(s) = \pi^{s-1/2}\," + G1 + Z1
F5_ = r"\pi^{-s/2}\," + GS + r"\zeta(s) = \pi^{-(1-s)/2}\," + G1 + Z1
F5c_ = r"%s = %s" % (col(BLUE, r"\pi^{-s/2}\,\Gamma(s/2)\zeta(s)"),
                     col(PLUM, r"\pi^{-(1-s)/2}\,\Gamma\Bigl(\frac{1-s}{2}\Bigr)\zeta(1-s)"))
F6_ = r"\Lambda(s) = \Lambda(1-s)"
F6c_ = r"%s = %s" % (col(BLUE, r"\Lambda(s)"), col(PLUM, r"\Lambda(1-s)"))
dF = Derivation(F0, 0, 452, SIZE3, eq_at=330)
dF.step(F0, t=0, coloured=F0c)
dF.step(F1, word=mark("s3e", "duplication"), duration=1.3)
dF.step(F2_, word=mark("s3e", "cancels"), duration=1.4, strikeColor=PLUM)
dF.step(F3_, word=mark("s3f", "reflection"), duration=1.4, hints=[
    {"a": r"\pi^{s-3/2}", "b": r"\pi^{s-1/2}"}, {"a": r"\sin\frac{\pi s}{2}\," + G2, "b": GS}])
dF.step(F4_, word=mark("s3g", "Moving"), duration=1.4)
dF.step(F5_, word=mark("s3g", "replaced"), duration=1.3, coloured=F5c_)
dF.step(F6_, word=mark("s3h", "completed"), duration=1.3, coloured=F6c_, hints=[
    {"a": r"\pi^{-s/2}\," + GS + r"\zeta(s)", "b": r"\Lambda(s)"},
    {"a": r"\pi^{-(1-s)/2}\," + G1 + Z1, "b": r"\Lambda(1-s)"}])
F_OUT = START["s4a"] + 0.2
dF.commit(START["s3d"], F_OUT)
lam_def = label(r"\Lambda(s) = \pi^{-s/2}\,\Gamma(s/2)\,\zeta(s)", 590, 452, 17, INK, "left")
life(lam_def, at("s3h", "completed") + 1.0, F_OUT)

t_sym = at("s3h", "symmetric")
t_lam = at("s3h", "completed") + 0.2
LAM_OUT = START["s4a"] + 0.6
life(lam_img, t_lam, LAM_OUT, fin=0.8, fout=0.6)
# the lower half (Re s < 1/2) gives way to zeta's colours, and the upper half folds down over the critical line
# onto it: where it lands is exactly the lower half again
life(lam_low, t_lam, LAM_OUT, fin=0.8, fout=0.6)
key(lam_low, "opacity", t_sym - 0.6, 100.0)
key(lam_low, "opacity", t_sym - 0.1, 0.0, "hold")
key(lam_low, "opacity", t_sym + 1.8, 100.0)
fold = place(lam_rgb[:cut], (PX, PY, PW, yh - PY), "lambda-fold")
s.ex("object.anchor", ids=[fold], at="bottom")
key(fold, "opacity", 0, 0.0, "hold")
key(fold, "opacity", t_sym - 0.2, 0.0)
key(fold, "opacity", t_sym, 100.0)
key(fold, "scaleY", 0, 1.0, "hold")
key(fold, "scaleY", t_sym, 1.0)
key(fold, "scaleY", t_sym + 1.8, -1.0)
key(fold, "opacity", t_sym + 1.8, 100.0, "hold")
key(fold, "opacity", t_sym + 1.85, 0.0, "hold")
# a point s and its mirror 1 - conj(s): |Lambda| is the same at both
sx_, st_ = 1.7, 20.0
ps = dot(P1.X(st_), P1.Y(sx_), 3.6, BLUE)
pm = dot(P1.X(st_), P1.Y(1 - sx_), 3.6, PLUM)
lps = label("s", P1.X(st_) + 9, P1.Y(sx_) + 5, 15, INK, "left")
lpm = label(r"1 - \bar{s}", P1.X(st_) + 9, P1.Y(1 - sx_) + 5, 15, INK, "left")
life(ps, t_lam + 0.6, LAM_OUT)
life(lps, t_lam + 0.6, LAM_OUT)
life(pm, t_sym + 1.8, LAM_OUT)
life(lpm, t_sym + 1.8, LAM_OUT)

# ================================================================== 4. the hypothesis, Z(t), the explicit formula
RH = r"\zeta(\rho) = 0,\ \ 0 < \operatorname{Re}\rho < 1 \ \Longrightarrow\ \operatorname{Re}\rho = \tfrac{1}{2}"
rh = label(RH, 70, 84, 21, INK, "left")
RH_OUT = START["s4c"] + 0.2
life(rh, START["s4a"] + 0.3, RH_OUT, fin=0.6)
# where the hypothesis stands (as of 23 November 2026)
note1 = label(r"\text{20 Nov 2026: a formal proof in Lean by Levent Alp\"oge, about 17 million lines;}", 70, 118, 15, DIM, "left")
note2 = label(r"\text{endorsed by the Lean FRO and the Mathlib Initiative on 21 Nov. A written proof is still to come.}", 70, 137, 15, DIM, "left")
life(note1, at("s4a2", "twentieth") - 0.2, RH_OUT)
life(note2, at("s4a3", "next") - 0.2, RH_OUT)
# the critical line brightens while the hypothesis is stated
key(crit, "strokeWidth", 0, 1.6, "hold")
key(crit, "strokeWidth", START["s4a"], 1.6)
key(crit, "strokeWidth", START["s4a"] + 0.6, 2.6)

# Hardy's Z on the same t axis
Z_ = Plot(PX, 392, PW, 112, (WIN1[0], WIN1[1]), (-4.2, 4.2))
tz = np.linspace(0.3, 50, 1600)
zv = nb.hardy_z(tz)
assert np.abs(zv).max() < 4.2
ZP = Z_.P(tz, zv)
t_z0, t_z1 = at("s4b", "Hardy's") - 0.2, line_end("s4b") + 1.4
z_items = [path([[PX, Z_.Y(0)], [PX + PW, Z_.Y(0)]], stroke=DIM, width=0.9),
           label(r"Z(t) = e^{i\theta(t)}\,\zeta\bigl(\tfrac12 + it\bigr)", PX + 6, Z_.y0 + 10, 14, INK, "left")]
for v in (-3, 3):
    z_items.append(path([[PX, Z_.Y(v)], [PX + PW, Z_.Y(v)]], stroke=FAINT, width=0.6))
    z_items.append(label(str(v), PX - 7, Z_.Y(v) + 4, 11, DIM, "right"))
for oid in z_items:
    life(oid, t_z0 - 0.4, S4_OUT_STRIP)
Lz = length(ZP) + 2
zid_ = path(ZP, stroke=BLUE, width=1.8, dash=[Lz, Lz])
draw_on(zid_, ZP, t_z0, t_z1, ease="linear")
life(zid_, t_z0, S4_OUT_STRIP, fin=0.05)
cum = np.r_[0, np.cumsum(np.hypot(*np.diff(ZP, axis=0).T))] / (Lz - 2)
for g in ZEROS[ZEROS < 50]:
    tg = t_z0 + (t_z1 - t_z0) * float(np.interp(g, tz, cum))
    tick = path([[P1.X(g), P1.Y(0.5) + 5], [P1.X(g), Z_.Y(0)]], stroke=ORANGE, width=0.9, dash=[2, 3])
    life(tick, tg - 0.05, S4_OUT_STRIP, fin=0.25)
    zd = dot(P1.X(g), Z_.Y(0), 3.0, ORANGE)
    life(zd, tg, S4_OUT_STRIP, fin=0.15)

# Riemann's explicit formula: pi(x) from R(x) and the zeros
EULER = 0.5772156649015329


def ei(z):
    """Ei(z) for complex z off the positive real axis: its series near 0, the continued fraction of E1 beyond."""
    z = np.asarray(z, complex)
    out = np.empty_like(z)
    small = np.abs(z) <= 3.0
    if small.any():
        w = z[small]
        term, acc = np.ones_like(w), np.zeros_like(w)
        for k in range(1, 80):
            term = term * w / k
            acc += term / k
        out[small] = EULER + np.log(w) + acc
    if (~small).any():
        w = -z[~small]
        b = w + 1.0
        c = np.full_like(w, 1e300)
        d = 1.0 / b
        h = d.copy()
        for i in range(1, 400):
            a = -float(i * i)
            b = b + 2.0
            d = 1.0 / (a * d + b)
            c = b + a / c
            de = c * d
            h = h * de
            if np.all(np.abs(de - 1) < 1e-15):
                break
        out[~small] = -h * np.exp(-w) + 1j * np.pi * np.sign(z[~small].imag)
    return out


def moebius(n):
    r, m, p = 1, n, 2
    while p * p <= m:
        if m % p == 0:
            m //= p
            if m % p == 0:
                return 0
            r = -r
        p += 1
    return -r if m > 1 else r


X = np.linspace(1.6, 100, 700)
LX = np.log(X)
Rx = np.ones_like(X)
term = np.ones_like(X)
for k in range(1, 120):     # Gram's series for R(x)
    term = term * LX / k
    Rx += term / (k * nb.zeta(k + 1.0).real)
smooth_part = Rx - 1 / LX + np.arctan(np.pi / LX) / np.pi
# each pair of zeros rho, conj(rho): 2 Re R(x^rho), R(x^rho) = sum mu(n)/n li(x^(rho/n)) over n <= log2 x
waves = np.zeros((100, len(X)))
for j, g in enumerate(ZEROS[:100]):
    for n in range(1, 8):
        mu = moebius(n)
        if mu == 0:
            continue
        m = X ** (1 / n) >= 2
        waves[j, m] += 2 * mu / n * ei((0.5 + 1j * g) * LX[m] / n).real
pix = np.array([sum(1 for p in primes if p <= x) for x in X])
KS = [0, 1, 2, 3, 5, 10, 20, 50, 100]
approx = {k: smooth_part - waves[:k].sum(0) for k in KS}
off = (np.abs(X - np.round(X)) > 0.3) & (X > 2.5)
print("explicit formula, mean |error| off the jumps:", {k: round(float(np.abs(approx[k] - pix)[off].mean()), 3) for k in KS})

E_ = Plot(PX + 10, 205, PW - 20, 285, (0, 100), (0, 27))
S4C = START["s4c"] + 0.2
EXP = (r"\pi(x) = R(x) - \sum_{\rho} R\bigl(x^{\rho}\bigr) - \frac{1}{\ln x} + \frac{1}{\pi}\arctan\frac{\pi}{\ln x}")
EXPc = (r"\pi(x) = %s - %s - \frac{1}{\ln x} + \frac{1}{\pi}\arctan\frac{\pi}{\ln x}"
        % (col(SKY, "R(x)"), col(BLUE, r"\sum_{\rho} R\bigl(x^{\rho}\bigr)")))
dE = Derivation(EXP, 70, 92, 21)
dE.step(EXP, t=0, coloured=EXPc)
# the close: the hypothesis as a bound on the prime count (Schoenfeld 1976: for x >= 2657, and equivalent to RH)
BOUND = r"\bigl|\pi(x) - \operatorname{li}(x)\bigr| < \frac{1}{8\pi}\sqrt{x}\,\ln x"
dE.step(BOUND, word=mark("s4e", "equivalent"), duration=1.4, mode="replace", align=False)
dE.commit(at("s4c", "explicit") - 0.2, END + 1)
t_bound = MARKS[mark("s4e", "equivalent")]
rdef = label(r"R(x) = \sum_{n \ge 1} \frac{\mu(n)}{n}\,\operatorname{li}\bigl(x^{1/n}\bigr)", 900, 126, 13, DIM, "right")
life(rdef, at("s4c", "smooth"), t_bound + 0.2)
bnote = label(r"\text{for } x \ge 2657 \text{; equivalent to the Riemann hypothesis (Schoenfeld, 1976)}", 900, 126, 14, DIM, "right")
life(bnote, t_bound + 1.0, END + 1)
axes(E_, [0, 20, 40, 60, 80, 100], [5, 10, 15, 20, 25], S4C + 0.3, END + 1, xl="x")
# the staircase pi(x)
xs_st = [0.0]
ys_st = [0.0]
for p in primes:
    if p > 100:
        break
    k_ = ys_st[-1]
    xs_st += [p, p]
    ys_st += [k_, k_ + 1]
xs_st.append(100)
ys_st.append(ys_st[-1])
STP = E_.P(xs_st, ys_st)
Ls = length(STP) + 2
st_id = path(STP, stroke=INK, width=1.8, dash=[Ls, Ls])
t_st = S4C + 0.6
draw_on(st_id, STP, t_st, t_st + 2.2)
life(st_id, t_st, END + 1, fin=0.05)
lab_pi = label(r"\pi(x)", E_.X(100) - 4, E_.Y(25) - 16, 15, INK, "right")
life(lab_pi, t_st + 1.8, END + 1)
r_id = path(E_.P(X, Rx), stroke=SKY, width=1.6)
life(r_id, at("s4c", "smooth"), END + 1)
lab_r = label("R(x)", E_.X(74), E_.Y(np.interp(74, X, Rx)) + 22, 14, SKY, "left")
life(lab_r, at("s4c", "smooth") + 0.2, START["s4d"] + 1.0)
# the curve with k pairs of zeros: each step a continuous morph
cv = path(E_.P(X, approx[0]), stroke=BLUE, width=1.8)
t_w0 = at("s4d", "Each") - 0.1
t_w1 = line_end("s4d") + 2.8
life(cv, t_w0, END + 1, fin=0.3)
key(cv, "path", 0, d_of(E_.P(X, approx[0])), "hold")
seg = (t_w1 - t_w0) / (len(KS) - 1)
# the zeros row: the imaginary parts of the first hundred zeros; each lights up as its pair joins
ZR = Plot(PX + 10, 150, PW - 20, 20, (0, 240), (0, 1))
zr_items = [path([[ZR.x0, 160], [ZR.x0 + ZR.w, 160]], stroke=ORANGE, width=1.0, dash=[4, 3]),
            label(r"\operatorname{Im}\rho", ZR.x0 - 6, 164, 12, DIM, "right")]
for v in (0, 50, 100, 150, 200):
    zr_items.append(label(str(v), ZR.X(v), 182, 10))
for oid in zr_items:
    life(oid, S4C + 0.4, END + 1)
zr_dots = [dot(ZR.X(g), 160, 2.2, FAINT) for g in ZEROS[:100]]
for zd in zr_dots:
    life(zd, S4C + 0.4, END + 1)
lit = {}
for i in range(1, len(KS)):
    k0, k1 = KS[i - 1], KS[i]
    a0 = t_w0 + (i - 1) * seg
    curve_keys(cv, a0, a0 + seg * 0.8, lambda u, k0=k0, k1=k1: E_.P(X, (1 - u) * approx[k0] + u * approx[k1]))
    for j in range(k0, k1):
        zd = zr_dots[j]
        key(zd, "fill", 0, FAINT, "hold")
        key(zd, "fill", a0 + seg * 0.8 * (j - k0) / max(1, k1 - k0), FAINT)
        key(zd, "fill", a0 + seg * 0.8 * (j - k0) / max(1, k1 - k0) + 0.2, ORANGE)
    for j in range(k0, k1):
        lit[j] = a0 + seg * 0.8 * (j - k0) / max(1, k1 - k0) + 0.1
# the counter: how many pairs are in the sum, rising as each zero lights up
for v in range(1, 101):
    cid = label(r"%d \text{ pair%s of zeros}" % (v, "" if v == 1 else "s"), E_.X(98), E_.Y(3), 15, BLUE, "right")
    key(cid, "opacity", 0, 0.0, "hold")
    key(cid, "opacity", lit[v - 1], 100.0, "hold")
    key(cid, "opacity", lit[v] if v < 100 else END + 1, 0.0, "hold")

# ================================================================== the two 3D shots (drawn above everything)
CAM = ("targetX", "targetY", "targetZ", "zoom", "viewX", "viewY")


def veil(t0, t1, fade=0.4):
    """A full-frame paper sheet over the 2D picture while a 3D shot plays."""
    v = path([[0, 0], [W, 0], [W, H], [0, H]], stroke=None, fill=PAPER, closed=True)
    key(v, "opacity", 0, 0.0, "hold")
    key(v, "opacity", t0, 0.0)
    key(v, "opacity", t0 + fade, 100.0)
    key(v, "opacity", t1 - fade, 100.0)
    key(v, "opacity", t1, 0.0)
    return v


def stage(members, tilt=0.0, turn=0.0, perspective=0.0):
    s.ex("select.set", ids=members)
    g = s.ex("object.group")["id"]
    s.ex("effect.apply", effect="threeD.scene", ids=[g],
         params={"rotateX": tilt, "rotateZ": turn, "rotateY": 0, "perspective": perspective})
    s.ex("select.none")
    return g


def cam(g, prop, pts):
    """Keys of one camera number: [(t, value), ...]."""
    for t_, v in pts:
        key(g, f"effect:threeD.scene:{prop}", t_, float(v))


# -- shot A: |zeta| as a landscape over the strip, the domain colouring as its floor
tA0, tA1 = START["s3c2"] - 0.2, START["s3d"] - 0.5
veil(tA0, tA1)
floor = place(rgb_of(WIN1), (PX, PY, PW, PH), "zeta-floor")
pit_ids = []
for g_ in ZEROS[ZEROS < 50]:
    d_ = dot(P1.X(g_), P1.Y(0.5), 3.2, PAPER, stroke=ORANGE, width=1.4, glow=ORANGE)
    pit_ids.append(d_)
gA = stage([floor] + pit_ids)
s.ex("object.place3d", ids=pit_ids, z=0.6)
HZ = 95.0


def lift(sg, tt):
    """Height over the floor: |zeta| itself, eased so the pole does not leave the frame (0 exactly at a zero)."""
    with np.errstate(all="ignore"):
        v = np.abs(nb.zeta(sg + 1j * tt))
    return HZ * np.tanh(np.nan_to_num(v, nan=50.0, posinf=50.0) / 2.2)


def phase_colours(sg, tt, front):
    """The floor's colours (phase of zeta) at those points, darkened towards the front (low Re s) for depth."""
    with np.errstate(all="ignore"):
        w = nb.zeta(sg + 1j * tt)
    rgb = dm.colorize(np.asarray(w, complex)[None, :], modulus=None)[0]
    k = np.reshape(0.45 * np.asarray(front, float), (-1, 1))   # 0 at the back, 0.45 at the front: towards navy
    rgb = rgb * (1 - k) + np.array([0x13, 0x11, 0x3A]) * k
    return ["#%02X%02X%02X" % tuple(int(round(c)) for c in np.clip(px, 0, 255)) for px in rgb]


wire = []
tt_ = np.linspace(WIN1[0], WIN1[1], 521)
SIGS = sorted(set(np.round(np.r_[np.arange(-1.5, 2.501, 0.1), np.arange(0.2, 0.81, 0.05)], 3)))
SEG = 40                                 # points per coloured piece
for sg in SIGS:
    z_ = lift(sg, tt_)
    pts = np.c_[P1.X(tt_), np.full_like(tt_, P1.Y(sg)), z_]
    crit_line = abs(sg - 0.5) < 1e-9
    front = (2.5 - sg) / 4.0
    cols = phase_colours(np.full(len(tt_), sg), tt_, front)
    for i0 in range(0, len(tt_) - 1, SEG):
        i1 = min(len(tt_), i0 + SEG + 1)
        c_ = ORANGE if crit_line else cols[(i0 + i1) // 2]
        wire.append(s.queue("threeD.addLine", points=np.round(pts[i0:i1], 2).tolist(), scene=gA, color=c_,
                            width=2.0 if crit_line else 0.7))
sgs = np.linspace(-1.5, 2.5, 81)
for tv in np.arange(0.0, 50.01, 1.0):
    z_ = lift(sgs, np.full_like(sgs, tv))
    pts = np.c_[np.full_like(sgs, P1.X(tv)), P1.Y(sgs), z_]
    cols = phase_colours(sgs, np.full_like(sgs, tv), (2.5 - sgs) / 4.0)
    for i0 in range(0, len(sgs) - 1, 27):
        i1 = min(len(sgs), i0 + 28)
        wire.append(s.queue("threeD.addLine", points=np.round(pts[i0:i1], 2).tolist(), scene=gA,
                            color=cols[(i0 + i1) // 2], width=0.45))
s.flush()
wire = [w_.result["id"] for w_ in wire]
for w_ in wire:
    key(w_, "opacity", 0, 0.0, "hold")
    key(w_, "opacity", tA0 + 0.9, 0.0)
    key(w_, "opacity", tA0 + 2.6, 100.0)
    key(w_, "opacity", tA1 - 2.0, 100.0)
    key(w_, "opacity", tA1 - 0.9, 0.0)
key(gA, "opacity", 0, 0.0, "hold")
key(gA, "opacity", tA0 + 0.3, 0.0, "hold")
key(gA, "opacity", tA0 + 0.31, 100.0, "hold")
key(gA, "opacity", tA1 - 0.35, 0.0, "hold")
a1, a2, a3, a4 = tA0 + 0.5, tA0 + 3.0, tA1 - 2.8, tA1 - 0.6
cam(gA, "rotateX", [(0, 0), (a1, 0), (a2, 62), (a3, 58), (a4, 0)])
cam(gA, "perspective", [(0, 0), (a1, 0), (a2, 35), (a3, 35), (a4, 0)])
cam(gA, "rotateZ", [(0, 0), (a1, 0), (a2, -22), (a3, 14), (a4, 0)])
# the camera looks at the middle of the strip (t near 25, on the critical line): zooming in glides down onto it
mid = (a2 + a3) / 2
cam(gA, "zoom", [(0, 100), (a2, 100), (mid - 0.4, 175), (mid + 0.6, 175), (a3, 100)])
lab_up = label(r"\bigl|\zeta(s)\bigr|", 70, 60, 20, INK, "left")
life(lab_up, a2 - 0.6, a3 + 0.6)

# -- shot B: zeta(1/2 + it) in the plane, lifted along t: it crosses the axis at every zero
tB0, tB1 = START["s4b2"] - 0.2, START["s4c"] - 0.3
veil(tB0, tB1)
CX, CY, KS_, KZ = 480.0, 300.0, 52.0, 6.0
tsp = np.linspace(0.0, 50.0, 3001)
zsp = nb.zeta(0.5 + 1j * tsp)
SP = np.c_[CX + KS_ * zsp.real, CY - KS_ * zsp.imag, KZ * tsp]
ax_re = path([[CX - 200, CY], [CX + 230, CY]], stroke=FAINT, width=0.8)
ax_im = path([[CX, CY - 200], [CX, CY + 200]], stroke=FAINT, width=0.8)
marks_ = []
for g_ in ZEROS[ZEROS < 50]:
    m_ = dot(CX, CY, 3.6, PAPER, stroke=ORANGE, width=1.5, glow=ORANGE)
    marks_.append((g_, m_))
zlabels = []
for g_ in ZEROS[:4]:
    l_ = label(r"t = %.2f\ldots" % (int(g_ * 100) / 100), CX - 78, CY + 5, 15, INK, "right")
    zlabels.append((g_, l_))
gB = stage([ax_re, ax_im] + [m_ for _, m_ in marks_] + [l_ for _, l_ in zlabels])
for g_, m_ in marks_:
    s.ex("object.place3d", ids=[m_], z=round(KZ * g_, 2), face=True)
for g_, l_ in zlabels:
    s.ex("object.place3d", ids=[l_], z=round(KZ * g_, 2), face=True)
leaders = [s.ex("threeD.addLine", points=[[CX - 74, CY, KZ * g_], [CX - 6, CY, KZ * g_]], scene=gB, color=DIM,
                width=0.8)["id"] for g_, _ in zlabels]
axis = s.ex("threeD.addLine", points=[[CX, CY, 0.0], [CX, CY, KZ * 51]], scene=gB, color=ORANGE, width=1.2,
            dash=[5, 4])["id"]
NCH = 150


def ramp_colour(u):
    """Sky to violet to plum along t."""
    stops = [np.array([0x1E, 0xAA, 0xF3]), np.array([0x6B, 0x67, 0xEE]), np.array([0x70, 0x48, 0xE8])]
    v = stops[0] + (stops[1] - stops[0]) * min(1, 2 * u) if u < 0.5 else stops[1] + (stops[2] - stops[1]) * (2 * u - 1)
    return "#%02X%02X%02X" % tuple(int(round(c)) for c in v)

draw0, draw1 = tB0 + 0.5, tB0 + 5.0
chunks = []
for i in range(NCH):
    a_, b_ = i * (len(SP) - 1) // NCH, (i + 1) * (len(SP) - 1) // NCH + 1
    u = i / (NCH - 1)
    c_ = ramp_colour(u)
    cid = s.ex("threeD.addLine", points=np.round(SP[a_:b_], 2).tolist(), scene=gB, color=c_, width=2.2)["id"]
    ton = draw0 + (draw1 - draw0) * tsp[a_] / 50
    key(cid, "opacity", 0, 0.0, "hold")
    key(cid, "opacity", ton, 0.0)
    key(cid, "opacity", ton + 0.08, 100.0)
b1, b2 = draw1 + 0.2, draw1 + 2.6
for g_, m_ in marks_:
    life(m_, b1 + 0.6 * g_ / 50, None, fin=0.3)
for g_, l_ in zlabels:
    life(l_, b2 - 0.4, None, fin=0.4)
for ld in leaders:
    life(ld, b2 - 0.4, None, fin=0.4)
key(axis, "opacity", 0, 0.0, "hold")
key(axis, "opacity", b1, 0.0)
key(axis, "opacity", b1 + 0.6, 100.0)
key(gB, "opacity", 0, 0.0, "hold")
key(gB, "opacity", tB0 + 0.3, 0.0, "hold")
key(gB, "opacity", tB0 + 0.31, 100.0, "hold")
key(gB, "opacity", tB1 - 0.35, 0.0, "hold")
cam(gB, "rotateX", [(0, 0), (b1, 0), (b2, 56), (tB1, 62)])
cam(gB, "perspective", [(0, 0), (b1, 0), (b2, 30)])
cam(gB, "rotateZ", [(0, 0), (b1, 0), (b2, -35), (tB1, 40)])
cam(gB, "zoom", [(0, 100), (b1, 100), (b2, 88)])
lab_sp = label(r"\zeta\bigl(\tfrac12 + it\bigr),\ \ 0 \le t \le 50", 70, 60, 20, INK, "left")
life(lab_sp, tB0 + 0.4, tB1 - 0.3)

# ------------------------------------------------------------------ write every key
for (oid, prop), ks in KEYS.items():
    ks = sorted(ks, key=lambda k: k[0])
    seen = {}
    for t_, v, e in ks:      # the last key written at a time wins
        seen[t_] = (v, e)
    for t_, (v, e) in sorted(seen.items()):
        s.queue("anim.setKey", ids=[oid], prop=prop, t=t_, value=v, ease=e)
s.flush()
path_ids = sorted({oid for (oid, prop) in KEYS if prop == "path"})
s.ex("anim.morphOptions", ids=path_ids, prop="path", firstVertex=True, quality=0, spacing=0, linear=True)

# ------------------------------------------------------------------ narration: each line at its time, with its sound
for name, text in LINES:
    r = s.ex("narration.add", text=text, file=SOUND[name])
    s.ex("narration.retime", id=r["id"], start=round(START[name], 3))

print(f"{END:.1f} s, {len(KEYS)} animated properties, {len(MARKS)} word markers")
if os.environ.get("SXZ_STEPS"):
    import json
    json.dump(ALL_STEPS, open(os.environ["SXZ_STEPS"], "w"), indent=1)
if os.environ.get("SXZ_TIMES"):
    import json
    json.dump({"start": START, "len": LEN, "marks": MARKS, "end": END}, open(os.environ["SXZ_TIMES"], "w"), indent=1)
if os.environ.get("SXZ_FRAMES"):
    out = os.environ["SXZ_FRAMES"]
    a_, b_ = (float(v) for v in os.environ.get("SXZ_RANGE", f"0,{END}").split(","))
    print(s.ex("anim.renderFrames", dir=out, fps=FPS, scale=1, threads=2, **{"from": a_, "to": b_}))
if os.environ.get("SXZ_SAVE"):
    s.ex("file.saveAs", path=os.environ["SXZ_SAVE"])
if not os.environ.get("SXZ_NO_EXPORT"):
    r = s.ex("anim.export", path=os.path.join(OUT, "animation-equation-steps-zeta.mp4"), scale=2, threads=2, audio=True)
    print(r)

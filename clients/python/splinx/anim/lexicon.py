r"""Pronunciation: how written narration is said.

Captions and the script keep the text as written ("the DDPM update", "$\bar\alpha_k$"); speech uses a respelling
("the D D P M update", "alpha bar sub k"). :func:`respell` turns written text into what a voice reads, word by word,
so that every spoken word stays tied to the written word it came from: word timings measured on the speech land on
the written words, and captions highlight what was written.

Each entry of a pronunciation list is a dict:

* ``{"written": "DDPM", "spoken": "D D P M"}``: a plain respelling of a word or phrase (case-insensitive unless
  ``"case": True``);
* ``{"written": "Kokoro", "ipa": "kˈOkəɹO"}``: a phoneme spelling for the neural voice (other voices read
  ``spoken`` when given, else the word);
* ``{"kind": "regex", "written": r"v(\d+)", "spoken": r"version \1"}``: a pattern matched against a whole word;
* ``{"kind": "latex", "written": r"\mathcal{L}", "spoken": "the loss"}``: a LaTeX command or symbol read by the
  maths reader below.

Without entries, maths is read with a default table (:data:`GREEK`, :data:`SYMBOLS`, and the reader in
:func:`read_maths`): Greek letters, accents (``\bar{x}`` "x bar"), sub- and superscripts (``x_t`` "x sub t",
``x^2`` "x squared", ``T_{1/2}`` "T one half"), fractions (``\frac{a}{b}`` "a over b") and common operators.
"""
from __future__ import annotations

import re
import unicodedata

__all__ = ["respell", "read_maths", "GREEK", "SYMBOLS", "is_maths"]

GREEK = {
    "alpha": "α", "beta": "β", "gamma": "γ", "delta": "δ", "epsilon": "ε", "varepsilon": "ε", "zeta": "ζ",
    "eta": "η", "theta": "θ", "vartheta": "ϑ", "iota": "ι", "kappa": "κ", "lambda": "λ", "mu": "μ", "nu": "ν",
    "xi": "ξ", "pi": "π", "rho": "ρ", "sigma": "σ", "tau": "τ", "upsilon": "υ", "phi": "φ", "varphi": "φ",
    "chi": "χ", "psi": "ψ", "omega": "ω", "Gamma": "Γ", "Delta": "Δ", "Theta": "Θ", "Lambda": "Λ", "Xi": "Ξ",
    "Pi": "Π", "Sigma": "Σ", "Phi": "Φ", "Psi": "Ψ", "Omega": "Ω",
}
# a Unicode Greek letter read by its name (capitals read "capital …")
_GREEK_NAME = {v: (k if k[0].islower() else "capital " + k.lower()) for k, v in GREEK.items() if not k.startswith("var")}

SYMBOLS = {
    "=": "equals", "≈": "is approximately", "≃": "is approximately", "∝": "is proportional to", "≠": "is not",
    "<": "is less than", ">": "is greater than", "≤": "is at most", "≥": "is at least", "+": "plus",
    "−": "minus", "-": "minus", "×": "times", "·": "times", "∑": "the sum of", "∏": "the product of",
    "∫": "the integral of", "∇": "nabla", "∂": "partial", "→": "to", "∞": "infinity", "√": "the square root of",
    "±": "plus or minus", "∈": "in", "∼": "is distributed as", "~": "is distributed as", "|": "given",
    "%": "percent",
}
_COMMANDS = {
    "sum": "the sum of", "prod": "the product of", "int": "the integral of", "nabla": "nabla", "partial": "partial",
    "infty": "infinity", "approx": "is approximately", "propto": "is proportional to", "le": "is at most",
    "leq": "is at most", "ge": "is at least", "geq": "is at least", "neq": "is not", "to": "to", "cdot": "times",
    "times": "times", "pm": "plus or minus", "in": "in", "sim": "is distributed as", "mid": "given", "log": "log",
    "ln": "the natural log of", "exp": "exp", "sin": "sine", "cos": "cosine", "tan": "tangent", "max": "max",
    "min": "min", "lim": "the limit", "mathbb{E}": "the expectation of", "mathcal{N}": "normal", "ell": "ell",
}
_ACCENTS = {"bar": "bar", "overline": "bar", "hat": "hat", "widehat": "hat", "tilde": "tilde", "dot": "dot",
            "ddot": "double dot", "vec": "vector"}
_POWERS = {"2": "squared", "3": "cubed", "-1": "inverse", "T": "transpose", "\\top": "transpose"}
_NUMBERS = {"1/2": "one half", "1/3": "one third", "1/4": "one quarter", "0": "zero", "1": "one", "2": "two",
            "3": "three", "4": "four", "5": "five", "6": "six", "7": "seven", "8": "eight", "9": "nine"}
_MATHS_CHARS = set("".join(SYMBOLS) + "".join(GREEK.values()) + "_^\\$") | {"\u0304", "ᾱ", "ȳ"}


# Unicode superscripts and subscripts (σ², x₀)
_SUPERS = dict(zip("⁰¹²³⁴⁵⁶⁷⁸⁹⁻ⁿᵀ", "0123456789-nT"))
_SUBS = dict(zip("₀₁₂₃₄₅₆₇₈₉ₜₖᵢⱼₙ", "0123456789tkijn"))
# a hyphen or dash joining two words ("half-life", "well-known") is prose, not a minus
_JOINED = re.compile(r"^[^\W\d_]+(?:[-‐–][^\W\d_]+)+[.,;:!?…]*$")


def is_maths(word: str) -> bool:
    """Whether a written word holds maths the reader should read (LaTeX, Greek, sub/superscripts, symbols). A
    hyphenated word ("half-life") is prose."""
    if _JOINED.match(word.strip("\"'“”‘’()")):
        return False
    return (any(c in _MATHS_CHARS or c in _SUPERS or c in _SUBS for c in word)
            or any(unicodedata.combining(c) for c in word) or bool(re.fullmatch(r"\(?(\d+|[A-Za-z]{1,2})/(\d+|[A-Za-z]{1,2})\)?[.,;:!?]*", word)))


def _group(s: str, i: int) -> tuple[str, int]:
    """The argument starting at `s[i]`: a {…} group or one character (or a \\command); and where it ends."""
    while i < len(s) and s[i].isspace():  # \vec v: the argument after a space
        i += 1
    if i >= len(s):
        return "", i
    if s[i] == "{":
        depth, j = 0, i
        while j < len(s):
            depth += {"{": 1, "}": -1}.get(s[j], 0)
            if depth == 0:
                return s[i + 1:j], j + 1
            j += 1
        return s[i + 1:], len(s)
    if s[i] == "\\":
        m = re.match(r"\\[A-Za-z]+", s[i:])
        if m:
            return m.group(0), i + len(m.group(0))
    return s[i], i + 1


def read_maths(s: str) -> str:
    """Maths, in LaTeX or Unicode, as words: ``\\frac{dN}{dt}`` "d N over d t", ``\\bar\\alpha_k`` "alpha bar sub k"."""
    s = s.strip().strip("$")
    if s in ("1/2", "1/3", "1/4"):
        return _NUMBERS[s]
    s = unicodedata.normalize("NFD", s)
    out: list[str] = []
    i = 0
    while i < len(s):
        c = s[i]
        if c.isspace() or c in "{}":
            i += 1
            continue
        if c == "\\":
            m = re.match(r"\\(mathbb\{E\}|mathcal\{N\}|[A-Za-z]+|.)", s[i:])
            name = m.group(1) if m else ""
            i += len(m.group(0)) if m else 1
            if name in ("frac", "dfrac", "tfrac"):
                a, i = _group(s, i)
                b, i = _group(s, i)
                out += [read_maths(a), "over", read_maths(b)]
            elif name == "sqrt":
                a, i = _group(s, i)
                out += ["the square root of", read_maths(a)]
            elif name in _ACCENTS:
                a, i = _group(s, i)
                out += [read_maths(a), _ACCENTS[name]]
            elif name in ("mathrm", "text", "mathbf", "operatorname", "mathit", "boldsymbol", "left", "right", "big",
                          "Big", "!", ",", ";", ":", "quad", "qquad"):
                if name in ("mathrm", "text", "mathbf", "operatorname", "mathit", "boldsymbol"):
                    a, i = _group(s, i)
                    out.append(a if name == "text" else read_maths(a))
            elif name in GREEK:
                out.append(_GREEK_NAME.get(GREEK[name], name))
            elif name in _COMMANDS:
                out.append(_COMMANDS[name])
            else:
                out.append(name)
            continue
        if c == "_":
            a, i = _group(s, i + 1)
            out += ["sub", _NUMBERS.get(a.strip(), read_maths(a))] if a.strip() != "1/2" else ["one half"]
            continue
        if c == "^":
            a, i = _group(s, i + 1)
            a = a.strip()
            out += [_POWERS[a]] if a in _POWERS else ["to the", read_maths(a)]
            continue
        if c == "\u0304":  # a combining macron (ᾱ → α + macron)
            out.append("bar")
            i += 1
            continue
        if unicodedata.combining(c):
            i += 1
            continue
        if c in _SUPERS:  # σ² → "sigma squared", x³ "x cubed", xⁿ "x to the n"
            j = i
            while j < len(s) and s[j] in _SUPERS:
                j += 1
            a = "".join(_SUPERS[x] for x in s[i:j])
            out += [_POWERS[a]] if a in _POWERS else ["to the", read_maths(a)]
            i = j
            continue
        if c in _SUBS:  # x₀ → "x sub zero"
            j = i
            while j < len(s) and s[j] in _SUBS:
                j += 1
            a = "".join(_SUBS[x] for x in s[i:j])
            out += ["sub", _NUMBERS.get(a, read_maths(a))]
            i = j
            continue
        if c == "/":  # dN/dt → "d N over d t"
            out.append("over")
            i += 1
            continue
        if c in _GREEK_NAME:
            out.append(_GREEK_NAME[c])
        elif c in SYMBOLS:
            out.append(SYMBOLS[c])
        elif c.isdigit() or c == ".":
            m = re.match(r"[\d.,]+", s[i:])
            out.append(m.group(0) if m else c)
            i += len(m.group(0)) if m else 1
            continue
        elif c.isalpha():
            m = re.match(r"[A-Za-z]+", s[i:])
            word = m.group(0) if m else c
            # a run of letters in maths is a product of symbols ("dN" is "d N"), unless it is a known name
            out += [word] if len(word) > 3 else list(word)
            i += len(word)
            continue
        elif c in "()[],":
            pass
        else:
            out.append(c)
        i += 1
    return " ".join(w for w in out if w).replace("  ", " ")


_PUNCT = ".,;:!?…\"'“”‘’()"


def _split(token: str) -> tuple[str, str, str]:
    """Leading punctuation, the core, trailing punctuation (maths keeps its own brackets)."""
    a = 0
    while a < len(token) and token[a] in _PUNCT and token[a] not in "(":
        a += 1
    b = len(token)
    while b > a and token[b - 1] in _PUNCT and not (token[b - 1] == ")" and "(" in token[a:b]):
        b -= 1
    return token[:a], token[a:b], token[b:]


def _match(entry: dict, core: str) -> str | None:
    """What `entry` reads `core` as, or None when it doesn't apply."""
    written = entry.get("written", "")
    kind = entry.get("kind", "word")
    spoken = entry.get("spoken")
    if kind == "regex":
        try:
            m = re.fullmatch(written, core, 0 if entry.get("case") else re.IGNORECASE)
        except re.error:
            return None
        return m.expand(spoken) if m and spoken is not None else None
    if kind == "latex":
        return spoken if core.strip("$").replace(" ", "") == written.replace(" ", "") else None
    same = core == written if entry.get("case") else core.casefold() == written.casefold()
    return (spoken if spoken is not None else core) if same else None


def respell(text: str, entries: list[dict] | None = None, maths: bool = True) -> tuple[str, list[dict]]:
    """Return what a voice reads for `text`, and, for each written word, its spoken form.

    The words are ``[{"written", "spoken", "ipa"}]``, one per whitespace-separated written word in order (a word
    respelled as several is one entry; a phrase entry gives its later words an empty ``spoken``). Entries are tried
    in order, phrases (several written words) first; maths a plain entry doesn't cover is read by :func:`read_maths`
    when `maths` is on."""
    entries = [e for e in (entries or []) if isinstance(e, dict) and e.get("written")]
    tokens = text.split()
    words: list[dict] = [{"written": t, "spoken": None, "ipa": None} for t in tokens]
    # phrases: several written words read together
    for e in (e for e in entries if e.get("kind", "word") == "word" and " " in e["written"].strip()):
        want = [w.casefold() for w in e["written"].split()]
        k = len(want)
        for i in range(len(tokens) - k + 1):
            cores = [_split(t)[1].casefold() for t in tokens[i:i + k]]
            if cores == want and all(w["spoken"] is None for w in words[i:i + k]):
                lead, _, trail = _split(tokens[i + k - 1])
                words[i]["spoken"] = _split(tokens[i])[0] + e.get("spoken", e["written"]) + trail
                words[i]["ipa"] = e.get("ipa")
                for w in words[i + 1:i + k]:
                    w["spoken"] = ""
    for w in words:
        if w["spoken"] is not None:
            continue
        lead, core, trail = _split(w["written"])
        said = None
        for e in entries:
            said = _match(e, core)
            if said is not None:
                w["ipa"] = e.get("ipa")
                break
        if said is None and maths and core and is_maths(core):
            said = read_maths(core)
        w["spoken"] = lead + (said if said is not None else core) + trail
    spoken = " ".join(w["spoken"] for w in words if w["spoken"])
    return spoken, words

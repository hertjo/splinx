"""Speaker notes and slide order in a deck's LaTeX, the same edits the app's Deck view makes.

Notes are Beamer's ``\\note{…}`` inside a frame, written as plain text (TeX's special characters escaped, each line
ending in ``\\par``), so they build with the deck and print with ``deck build --only notes``. A frame is a
``\\begin{frame}`` … ``\\end{frame}`` of ``main.tex`` or of a file it ``\\input``s, numbered from 1 in document order.

    sx.deck.set_notes("talk", 2, "Start from the picture.\\nThen the definition.")
    sx.deck.notes("talk")              # [{"frame": 1, "title": …, "file": …, "line": …, "notes": …}, …]
    sx.deck.move_frame("talk", 4, 2)   # frame 4 becomes frame 2 (its lines move, notes included)

The Deck view shows the notes under each slide and in the presenter view, and moves slides by drag and drop
(commands ``deck.notes``, ``deck.setNotes``, ``deck.moveSlide``).
"""
from __future__ import annotations

import json
import os
import re

__all__ = ["notes", "set_notes", "move_frame", "list_frames", "escape", "unescape"]

_SPECIAL = {"\\": "\\textbackslash{}", "^": "\\^{}", "~": "\\~{}", "{": "\\{", "}": "\\}", "%": "\\%", "&": "\\&",
            "#": "\\#", "$": "\\$", "_": "\\_"}
_BACK = [("\\textbackslash{}", "\\"), ("\\textbackslash", "\\"), ("\\textasciicircum{}", "^"),
         ("\\textasciitilde{}", "~"), ("\\^{}", "^"), ("\\~{}", "~"), ("\\{", "{"), ("\\}", "}"), ("\\%", "%"),
         ("\\&", "&"), ("\\#", "#"), ("\\$", "$"), ("\\_", "_")]


def escape(text: str) -> str:
    """Plain text as the body of a ``\\note{…}``: special characters escaped, lines joined with ``\\par``."""
    text = text.replace("\r\n", "\n").replace("\r", "\n").strip()
    if not text:
        return ""
    return "\\par\n".join("".join(_SPECIAL.get(c, c) for c in line.rstrip()) for line in text.split("\n"))


def unescape(body: str) -> str:
    """A note's body as plain text (the reverse of :func:`escape`; other TeX stays as written)."""
    out, i = [], 0
    while i < len(body):
        if body[i] == "\\":
            hit = next(((t, c) for t, c in _BACK if body.startswith(t, i)), None)
            if hit:
                out.append(hit[1])
                i += len(hit[0])
                continue
            m = re.match(r"\\par(?![A-Za-z])\n?", body[i:])
            if m:
                out.append("\n")
                i += m.end()
                continue
            m = re.match(r"\\\\[ \t]*\n?[ \t]*", body[i:])
            if m:
                out.append("\n")
                i += m.end()
                continue
        if body[i] == "\n":
            m = re.match(r"\n[ \t]*(\n[ \t]*)?", body[i:])
            if m.group(1):
                out.append("\n")
            elif out and out[-1] not in (" ", "\n"):
                out.append(" ")
            i += m.end()
            continue
        out.append(body[i])
        i += 1
    return "".join(out).strip()


def _skip_comment(s: str, i: int) -> int:
    j = s.find("\n", i)
    return len(s) if j < 0 else j


def _close(s: str, i: int) -> int | None:
    """Index just past the brace closing the ``{`` at ``i``."""
    depth = 0
    while i < len(s):
        c = s[i]
        if c == "\\":
            i += 1
        elif c == "%":
            i = _skip_comment(s, i)
        elif c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    return None


def _note_calls(s: str):
    """(start, end, body_start, body_end) of each ``\\note…{…}`` outside comments."""
    out, i = [], 0
    while i < len(s):
        c = s[i]
        if c == "%":
            i = _skip_comment(s, i)
        elif c == "\\" and s.startswith("note", i + 1) and not (s[i + 5:i + 6].isalpha()):
            j = i + 5
            while True:
                while j < len(s) and s[j].isspace():
                    j += 1
                if j < len(s) and s[j] in "<[":
                    k = s.find(">" if s[j] == "<" else "]", j)
                    if k < 0:
                        break
                    j = k + 1
                else:
                    break
            end = _close(s, j) if j < len(s) and s[j] == "{" else None
            if end:
                out.append((i, end, j + 1, end - 1))
                i = end
                continue
            i += 5
        elif c == "\\":
            i += 2
        else:
            i += 1
    return out


def _uncomment(line: str) -> str:
    i = 0
    while i < len(line):
        if line[i] == "\\":
            i += 2
            continue
        if line[i] == "%":
            return line[:i]
        i += 1
    return line


def _main(deck: str) -> str:
    cfg = os.path.join(deck, "deck.json")
    main = "main.tex"
    if os.path.exists(cfg):
        with open(cfg, encoding="utf-8") as fh:
            main = json.load(fh).get("main", main)
    return os.path.join(deck, main)


def _resolve(deck: str, including: str, name: str) -> str | None:
    for base in (deck, os.path.dirname(including)):
        p = os.path.join(base, name)
        for cand in ([p] if os.path.splitext(name)[1] else [p + ".tex", p]):
            if os.path.isfile(cand):
                return cand
    return None


def list_frames(deck: str) -> list:
    """The deck's ``\\begin{frame}`` frames in document order (``\\input``/``\\include`` followed): each a dict with
    ``frame`` (1-based), ``file``, ``line`` and ``end`` (1-based lines), ``title`` and ``notes``."""
    deck = os.path.abspath(os.path.expanduser(str(deck)))
    out = []
    state = {"doc": False, "open": None}

    def walk(path, depth, stack):
        if depth > 8 or path in stack or not os.path.isfile(path):
            return
        with open(path, encoding="utf-8") as fh:
            lines = fh.read().split("\n")
        for n, raw in enumerate(lines, 1):
            line = _uncomment(raw)
            if not state["doc"]:
                state["doc"] = "\\begin{document}" in line
                continue
            for m in re.finditer(r"\\(?:input|include)(?![A-Za-z])\s*\{([^}]*)\}", line):
                if state["open"] is None:
                    p = _resolve(deck, path, m.group(1).strip())
                    if p:
                        walk(p, depth + 1, stack + [path])
            if state["open"] is not None:
                f = state["open"]
                f["text"] += line + "\n"
                if "\\end{frame}" in line:
                    f["end"] = n if f["file"] == path else None
                    out.append(f)
                    state["open"] = None
                continue
            at = line.find("\\begin{frame}")
            if at >= 0:
                rest = line[at + len("\\begin{frame}"):]
                rest = re.sub(r"^(\s*(<[^>]*>|\[[^\]]*\]))*", "", rest)
                t = re.match(r"\s*\{((?:[^{}]|\{[^{}]*\})*)\}", rest)
                f = {"file": path, "line": n, "end": None, "title": t.group(1) if t else "", "text": line[at:] + "\n"}
                if "\\end{frame}" in line[at:]:
                    f["end"] = n
                    out.append(f)
                else:
                    state["open"] = f

    walk(_main(deck), 0, [])
    if not state["doc"]:
        return []
    for i, f in enumerate(out, 1):
        text = f.pop("text")
        f["frame"] = i
        f["notes"] = "\n\n".join(t for t in (unescape(text[a:b]) for _, _, a, b in _note_calls(text)) if t)
        m = re.search(r"\\frametitle\s*\{([^}]*)\}", text)
        if not f["title"] and m:
            f["title"] = m.group(1)
    return out


def notes(deck: str) -> list:
    """Every frame's speaker notes: ``[{"frame", "title", "file", "line", "notes"}, …]`` (see :func:`list_frames`)."""
    return [{k: f[k] for k in ("frame", "title", "file", "line", "notes")} for f in list_frames(deck)]


def _pick(deck: str, frame: int) -> dict:
    fs = list_frames(deck)
    if not 1 <= int(frame) <= len(fs):
        raise IndexError(f"frame must be 1 to {len(fs)}")
    f = fs[int(frame) - 1]
    if f["end"] is None:
        raise ValueError(f"frame {frame} ends in another file than it starts: edit it in the source")
    return f


def _lines(path):
    with open(path, encoding="utf-8") as fh:
        return fh.read().splitlines(keepends=True)


def _write(path, lines):
    with open(path, "w", encoding="utf-8") as fh:
        fh.write("".join(lines))


def set_notes(deck: str, frame: int, text: str) -> dict:
    """Sets frame ``frame``'s (1-based) speaker notes to ``text`` (plain text; ``""`` removes them) and returns the
    frame as :func:`list_frames` reads it afterwards. The note goes on its own line just before ``\\end{frame}``."""
    f = _pick(deck, frame)
    lines = _lines(f["file"])
    block = "".join(lines[f["line"] - 1:f["end"]])
    cut = []
    for s, e, _, _ in _note_calls(block):
        ls = block.rfind("\n", 0, s) + 1
        le = block.find("\n", e)
        le = len(block) if le < 0 else le + 1
        alone = not block[ls:s].strip() and not block[e:le].strip()
        cut.append((ls, le) if alone else (s, e))
    kept, at = "", 0
    for s, e in cut:
        kept += block[at:max(s, at)]
        at = max(at, e)
    kept += block[at:]
    body = escape(text)
    if body:
        ends = [m.start() for m in re.finditer(r"\\end\{frame\}", kept)]
        end = ends[-1]
        ls = kept.rfind("\n", 0, end) + 1
        indent = re.match(r"[ \t]*", kept[ls:]).group(0)
        call = f"{indent}  \\note{{{body}}}\n"
        kept = kept[:ls] + call + kept[ls:] if not kept[ls:end].strip() else kept[:end] + "\n" + call + indent + kept[end:]
    _write(f["file"], lines[:f["line"] - 1] + [kept] + lines[f["end"]:])
    return list_frames(deck)[int(frame) - 1]


def move_frame(deck: str, frame: int, to: int) -> list:
    """Moves frame ``frame`` (1-based) so that it becomes frame ``to``: its lines (notes included) move to before
    frame ``to``'s when moving up, after them when moving down, also between files the deck ``\\input``s. Returns
    the frames' titles in their new order."""
    deck = os.path.abspath(os.path.expanduser(str(deck)))
    frame, to = int(frame), int(to)
    a, t = _pick(deck, frame), _pick(deck, to)
    if frame != to:
        for f in (a, t):
            first = _lines(f["file"])[f["line"] - 1].lstrip()
            last = _uncomment(_lines(f["file"])[f["end"] - 1])
            if not first.startswith("\\begin{frame}") or last.rstrip()[-len("\\end{frame}"):] != "\\end{frame}":
                raise ValueError(f"frame {f['frame']} shares a line with other source: move it in the source")
        src = _lines(a["file"])
        block = src[a["line"] - 1:a["end"]]
        if not block[-1].endswith("\n"):
            block[-1] += "\n"
        rest = src[:a["line"] - 1] + src[a["end"]:]
        at = t["line"] if to < frame else t["end"] + 1
        if a["file"] == t["file"]:
            if at > a["end"]:
                at -= len(block)
            _write(a["file"], rest[:at - 1] + block + rest[at - 1:])
        else:
            dst = _lines(t["file"])
            if dst and not dst[-1].endswith("\n"):
                dst[-1] += "\n"
            _write(a["file"], rest)
            _write(t["file"], dst[:at - 1] + block + dst[at - 1:])
    return [f["title"] for f in list_frames(deck)]

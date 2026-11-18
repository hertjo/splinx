"""Spell checking for figure labels: the words of a drawing's text and the text parts of its equations, or of any
string, checked against the engine's Hunspell dictionary (English (USA) bundled).

    from splinx import spell
    for issue in spell.check_drawing():               # the open drawing's text and equations
        print(issue["word"], "→", [s["word"] for s in issue["suggestions"]])
    spell.check("Teh rate of chnage")                 # a string → [{word, start, end, kind, suggestions}]
    spell.add_words("Splinx", "photoactivation")      # the custom dictionary, kept with the preferences

Suggestions come closest first, by the Damerau–Levenshtein distance to the word (``distance``). A repeated word
(``the the``) has ``kind == "repeated"`` and a range that covers the space before it, so replacing the range with
``""`` removes it. The engine commands behind this are ``spell.check``, ``spell.suggest``, ``spell.dictionary`` and
``spell.changeAll``.
"""
from __future__ import annotations

__all__ = ["check", "check_drawing", "suggest", "is_correct", "add_words", "remove_words", "words", "change_all",
           "languages", "set_language"]


def _session(session=None):
    if session is not None:
        return session
    from . import draw
    return draw.session()


def check(text: str, *, latex: bool = False, suggestions: int = 5, language: str | None = None, session=None) -> list:
    """The misspelled and repeated words of ``text``: ``[{word, kind, start, end, context, suggestions}]``.

    ``start`` and ``end`` are UTF-8 byte offsets, as the engine counts them. ``latex=True`` checks only the text
    parts of LaTeX source (``\\text{…}``, ``\\textrm{…}``, ``\\mbox{…}`` and the like)."""
    p = {"text": text, "latex": latex, "suggestions": suggestions}
    if language:
        p["language"] = language
    return _session(session).ex("spell.check", **p)["issues"]


def check_drawing(*, scope: str = "document", equations: bool = True, suggestions: int = 5, session=None) -> list:
    """The misspelled and repeated words of the open drawing's text objects and equations, with the ``id`` of the
    object each is in and ``source`` (``"text"`` or ``"equation"``)."""
    return _session(session).ex("spell.check", scope=scope, equations=equations, suggestions=suggestions)["issues"]


def suggest(word: str, limit: int = 8, *, session=None) -> list:
    """Replacements for ``word``, closest first: ``[{word, distance}]``."""
    return _session(session).ex("spell.suggest", word=word, limit=limit)["suggestions"]


def is_correct(word: str, *, session=None) -> bool:
    """Whether the dictionary or the custom dictionary accepts ``word``."""
    return bool(_session(session).ex("spell.suggest", word=word, limit=0)["correct"])


def add_words(*words: str, session=None) -> list:
    """Add words to the custom dictionary; returns all of its words."""
    return _session(session).ex("spell.dictionary", add=list(words))["words"]


def remove_words(*words: str, session=None) -> list:
    """Remove words from the custom dictionary; returns the words left."""
    return _session(session).ex("spell.dictionary", remove=list(words))["words"]


def words(*, session=None) -> list:
    """The custom dictionary's words."""
    return _session(session).ex("spell.dictionary")["words"]


def change_all(word: str, to: str, *, session=None) -> int:
    """Replace every occurrence of the whole word ``word`` in the drawing's text and equations (one undo step);
    returns how many were changed."""
    return _session(session).ex("spell.changeAll", word=word, to=to, scope="document")["count"]


def languages(*, session=None) -> list:
    """The dictionaries available: ``[{code, name, source}]``."""
    return _session(session).ex("spell.languages")["languages"]


def set_language(code: str, *, session=None) -> str:
    """Use the dictionary ``code`` (``spell.languages``) from now on."""
    return _session(session).ex("spell.setLanguage", language=code)["language"]

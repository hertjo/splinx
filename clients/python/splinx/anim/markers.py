"""Timeline markers: named moments of a document's animation that expressions read, set by hand or made from the
words of the narration.

A motion written against a marker follows it when the marker moves, so a beat is retimed by moving one marker
instead of every key:

    from splinx import draw as sx
    from splinx.anim import keys, markers

    with sx.doc("drop", 300, 160):
        ball = sx.circle(150, 30, 10, fill="#3B5BDB")
        markers.set("drop", 1.5)
        keys.expression(ball, "y", "linear(since('drop'), 0, 0.6, 0, 100)")   # falls at 1.5 s
        markers.set("drop", 2.0)                                               # …now at 2 s

:func:`from_narration` makes a marker per spoken word, so ``since('agent')`` starts a motion when the narrator says
"agent", and follows the narration when it is re-voiced; :func:`move_word` moves one word to where the recording
says it, and the word keeps that offset through later re-voicing. :func:`sound` ties a sound effect to a marker the same
way. The engine commands are ``anim.marker.*`` and ``anim.sound``.
"""
from __future__ import annotations

__all__ = ["set", "remove", "listing", "from_narration", "move_word", "sound", "at"]



def _session():
    from ..draw import session
    s = session()
    if hasattr(s, "flush"):
        s.flush()
    return s


def set(name: str, t: float, duration: float | None = None) -> list:  # noqa: A001  (the module's verb)
    """Add a marker called ``name`` at ``t`` seconds, or move the one of that name there (``anim.marker.set``);
    ``duration`` gives it a length. Expressions read it with ``marker("name")`` (its time) and ``since("name")``
    (seconds since it). Returns the markers, in time order."""
    p = {"name": name, "t": t}
    if duration is not None:
        p["duration"] = duration
    return _session().ex("anim.marker.set", **p)["markers"]


def remove(name: str | None = None, words: bool = False) -> int:
    """Remove the marker called ``name``, or with ``words=True`` every marker made from the narration
    (``anim.marker.remove``). Returns how many went."""
    p = {"words": True} if words else {}
    if name is not None:
        p["name"] = name
    return _session().ex("anim.marker.remove", **p)["removed"]


def listing(words: bool = False) -> list:
    """The markers, ``[{t, name, duration?, word?, shift?}]`` in time order (``anim.marker.list``); with ``words=True`` also
    the narration's word markers."""
    return _session().ex("anim.marker.list", words=words)["markers"]


def from_narration(lengths: dict | None = None) -> dict:
    """A marker per spoken word of the document's narration, at the time it is said (``anim.marker.fromNarration``):
    each line's words are timed by their share of its characters, as captions are. The word markers made before are
    replaced, so running it again after re-voicing moves every motion that reads a word. ``lengths`` gives lines'
    spoken lengths in seconds by line id (the app fills in the measured ones). Returns ``{words, lines}``."""
    p = {"lengths": {str(k): v for k, v in lengths.items()}} if lengths else {}
    return _session().ex("anim.marker.fromNarration", **p)


def move_word(name: str, n: int = 1, t: float | None = None, by: float | None = None, reset: bool = False,
              ripple: bool = False) -> dict:
    """Move the ``n``-th word marker ``name`` (as ``since(name, n)`` counts) to ``t`` seconds, or ``by`` seconds
    (``anim.marker.moveWord``); ``reset=True`` puts it back where the narration places it. With ``ripple=True`` the
    words after it in its line move as far (or go back too). Motions and sounds on the word follow it, and it keeps
    its offset when :func:`from_narration` runs again after re-voicing. Returns ``{t, shift, moved}``, for example:

        markers.from_narration()
        markers.move_word("agent", n=2, by=0.25)        # the recording says it a quarter second later
    """
    p = {"name": name, "n": n, "ripple": ripple}
    if reset:
        p["reset"] = True
    if t is not None:
        p["t"] = t
    if by is not None:
        p["by"] = by
    return _session().ex("anim.marker.moveWord", **p)


def sound(sound: str, at: str | None = None, offset: float = 0.0, n: int = 1, t: float | None = None,
          db: float = 0.0, label: str | None = None, track: str | None = None) -> dict:
    """A sound effect tied to the marker ``at`` (or a narration word made a marker), ``offset`` seconds after it
    (``anim.sound``): it starts wherever the marker is, so moving the marker or re-voicing the narration moves the
    sound too. ``sound`` is ``"whoosh"``, ``"impact"``, ``"chime"``, ``"riser"``, ``"click"``, ``"tick"`` or a
    sound file; ``n`` picks the n-th marker of that name (a word said twice); ``t`` places it at a fixed time
    instead; ``db`` is its level. ``track="music"`` puts it on the Music track: ducked under the narration and
    looped as the bed when the video is longer. The sound plays on the Timeline and goes into
    :func:`splinx.anim.frames.export`. Returns ``{id, start, at, n, offset}``."""
    p = {"sound": sound, "offset": offset, "db": db}
    if at is not None:
        p.update(at=at, n=n)
    if t is not None:
        p["t"] = t
    if label is not None:
        p["label"] = label
    if track is not None:
        p["track"] = track
    return _session().ex("anim.sound", **p)


def at(name: str, n: int = 1, offset: float = 0.0) -> dict:
    """A time tied to a marker or a spoken word: ``offset`` seconds after the ``n``-th marker called ``name``. Pass it
    where a time is taken: ``keys.span(obj, start=markers.at("agent", offset=-0.2))``, ``space.frame(obj,
    t=markers.at("cloud"))``, ``space.focus``. The time then moves with the marker when it moves (making the word
    markers again after re-voicing, moving a word); a time in seconds, or moving it by hand, lets go of it."""
    return {"at": name, "n": int(n), "offset": float(offset)}

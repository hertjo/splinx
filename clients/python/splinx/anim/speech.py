"""Draft narration, spoken by the computer's own voice into an audio file.

This module lets an explainer be timed and heard before its lines are recorded. ``sx.voiceover(text="…")`` without a
file speaks the text this way; swap in a recording later (``sx.voiceover("vo/01.m4a", "…")``) and the animation
follows its timing.

The voices are macOS ``say``, Windows' speech synthesizer (System.Speech, through PowerShell), elsewhere ``espeak-ng``
or ``espeak``. Each line is made once and kept in the cache (by its text, voice and rate)."""
from __future__ import annotations

import hashlib
import os
import shutil
import subprocess
import sys

from .. import storage

__all__ = ["speak", "narrator"]

KIND = "voice"
# the default voice and rate (words a minute) of draft narration; sx.narrator sets them
VOICE: str | None = None
RATE: float | None = None


def narrator(voice: str | None = None, rate: float | None = None):
    """Set the voice and speaking rate of draft narration from now on.

    ``voice`` is a name the system knows (``say -v '?'`` lists them on macOS); ``rate`` is in words a minute,
    about 180 by default. None keeps the system's default."""
    global VOICE, RATE
    if rate is not None and not (40 <= rate <= 500):
        raise ValueError(f"rate: words a minute from 40 to 500, not {rate!r}")
    VOICE, RATE = voice, rate


def engine() -> str | None:
    """Return the speech engine draft narration uses on this machine, or None when there is none.

    One of ``"say"``, ``"sapi"``, ``"espeak-ng"`` or ``"espeak"``."""
    if sys.platform == "darwin" and shutil.which("say"):
        return "say"
    if sys.platform == "win32" and shutil.which("powershell"):
        return "sapi"
    for e in ("espeak-ng", "espeak"):
        if shutil.which(e):
            return e
    return None


def speak(text: str, voice: str | None = None, rate: float | None = None) -> str:
    """Return an audio file of ``text`` spoken by the system's voice, made once and then taken from the cache.

    ``voice`` and ``rate`` default to those set with :func:`narrator`."""
    if not isinstance(text, str) or not text.strip():
        raise ValueError("speak() needs the text to say")
    voice = VOICE if voice is None else voice
    rate = RATE if rate is None else rate
    eng = engine()
    if eng is None:
        raise RuntimeError("no speech engine for draft narration: macOS has `say`; on Linux install espeak-ng; or give "
                           "sx.voiceover a recorded file")
    ext = "aiff" if eng == "say" else "wav"
    key = hashlib.sha1(f"{eng}|{voice}|{rate}|{text}".encode()).hexdigest()[:20]
    folder = storage.cache_dir(KIND)
    path = os.path.join(folder, f"{key}.{ext}")
    if os.path.exists(path):
        storage.touch(path)
        return path
    os.makedirs(folder, exist_ok=True)
    part, words = f"{path}.{os.getpid()}.part.{ext}", f"{path}.{os.getpid()}.txt"
    try:
        with open(words, "w", encoding="utf-8") as f:
            f.write(text)
        subprocess.run(_command(eng, words, part, voice, rate), check=True, capture_output=True)
        os.replace(part, path)
    except subprocess.CalledProcessError as e:
        msg = (e.stderr or b"").decode(errors="replace").strip()
        raise RuntimeError(f"the {eng} voice couldn't say {text[:40]!r}: {msg or e}") from None
    finally:
        for f in (part, words):
            if os.path.exists(f):
                os.remove(f)
    storage.note_write(folder, storage.cap(KIND))
    return path


def _command(eng, words, out, voice, rate) -> list[str]:
    if eng == "say":
        return ["say", *(["-v", voice] if voice else []), *(["-r", str(round(rate))] if rate else []), "-f", words, "-o", out]
    if eng == "sapi":
        sel = f"$s.SelectVoice('{voice.replace(chr(39), chr(39) * 2)}');" if voice else ""
        # System.Speech's rate is -10 … 10 around its usual ~180 words a minute
        r = f"$s.Rate = {max(-10, min(10, round((rate / 180 - 1) * 10)))};" if rate else ""
        q = lambda p: p.replace("'", "''")  # noqa: E731
        script = ("Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; "
                  f"{sel}{r}$s.SetOutputToWaveFile('{q(out)}'); "
                  f"$s.Speak([IO.File]::ReadAllText('{q(words)}', [Text.Encoding]::UTF8)); $s.Dispose()")
        return ["powershell", "-NoProfile", "-NonInteractive", "-Command", script]
    return [eng, *(["-v", voice] if voice else []), *(["-s", str(round(rate))] if rate else []), "-f", words, "-w", out]

"""Which clips under `public/media/` have sound: MP4s asked with ffprobe for an audio stream, the answer kept in
`data/media-audio.json` (`checked`: every clip looked at, `sound`: those with an audio track).

    python scripts/media_audio.py                 # every clip the repository has: the file written afresh
    python scripts/media_audio.py CLIP …          # only these (paths under public/media/ or files in it)

The site's video player reads it at build time and gives a clip with sound its unmute button. `film.py`,
`guide_examples.py` and `python_reference.py` pass the clips they write, so the rest of the file stays as it is. A
full run lists the clips git tracks (all MP4s when the site isn't in a git checkout): a stray local clip doesn't get
into the file.
"""
from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

SITE = Path(__file__).resolve().parent.parent
MEDIA = SITE / "public" / "media"
DATA = SITE / "data" / "media-audio.json"


def has_audio(path: Path) -> bool:
    r = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "a", "-show_entries", "stream=index", "-of", "csv=p=0",
                        str(path)], capture_output=True, text=True)
    return r.returncode == 0 and bool(r.stdout.strip())


def tracked(media: Path = MEDIA) -> list[str] | None:
    """The MP4s under `media` that git tracks and that are there, relative to it; None outside a git checkout."""
    try:
        r = subprocess.run(["git", "ls-files", "-z", "--", "*.mp4"], cwd=media, capture_output=True, text=True)
    except OSError:
        return None
    if r.returncode != 0:
        return None
    return sorted(p for p in r.stdout.split("\0") if p and (media / p).is_file())


def rel(clip, media: Path = MEDIA) -> str:
    """A clip as the file names it: its path under `media`."""
    p = Path(clip)
    return (p.resolve().relative_to(media.resolve()) if p.is_absolute() else p).as_posix()


def update(clips=None, media: Path = MEDIA, data: Path = DATA, probe=has_audio) -> dict:
    """Check `clips` (paths under `media` or files in it) and keep every other entry of `data`; with none, check every
    clip the repository has and write the file afresh. Returns what is written."""
    if clips is None:
        names = tracked(media)
        if names is None:
            names = sorted(p.relative_to(media).as_posix() for p in media.rglob("*.mp4"))
        old = {"checked": [], "sound": []}
    else:
        names = [rel(c, media) for c in clips]
        old = json.loads(data.read_text()) if data.exists() else {"checked": [], "sound": []}
    checked, sound = set(old.get("checked", [])), set(old.get("sound", []))
    for n in names:
        if not (media / n).is_file():
            checked.discard(n)
            sound.discard(n)
            continue
        checked.add(n)
        if probe(media / n):
            sound.add(n)
        else:
            sound.discard(n)
    out = {"checked": sorted(checked), "sound": sorted(sound & checked)}
    text = json.dumps(out, indent=1) + "\n"
    if not data.exists() or data.read_text() != text:
        data.write_text(text)
    return out


def main(clips=None) -> dict:
    data = update(clips)
    print(f"{len(data['sound'])} of {len(data['checked'])} clips have sound -> {DATA.relative_to(SITE)}")
    return data


if __name__ == "__main__":
    main(sys.argv[1:] or None)

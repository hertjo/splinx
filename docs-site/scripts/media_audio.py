"""Which clips under `public/media/` have sound: every MP4 asked with ffprobe for an audio stream, the answer written
to `data/media-audio.json` (`checked`: every clip looked at, `sound`: those with an audio track).

    python scripts/media_audio.py

The site's video player reads it at build time and gives a clip with sound its unmute button. `guide_examples.py`
runs it after rendering; run it by hand after filming clips with sound elsewhere.
"""
from __future__ import annotations

import json
import subprocess
from pathlib import Path

SITE = Path(__file__).resolve().parent.parent
MEDIA = SITE / "public" / "media"
DATA = SITE / "data" / "media-audio.json"


def has_audio(path: Path) -> bool:
    r = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "a", "-show_entries", "stream=index", "-of", "csv=p=0",
                        str(path)], capture_output=True, text=True)
    return r.returncode == 0 and bool(r.stdout.strip())


def main() -> dict:
    clips = sorted(p.relative_to(MEDIA).as_posix() for p in MEDIA.rglob("*.mp4"))
    data = {"checked": clips, "sound": [c for c in clips if has_audio(MEDIA / c)]}
    DATA.write_text(json.dumps(data, indent=1) + "\n")
    print(f"{len(data['sound'])} of {len(clips)} clips have sound -> {DATA.relative_to(SITE)}")
    return data


if __name__ == "__main__":
    main()

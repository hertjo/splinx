"""A contact sheet of a filmed clip, for reviewing what it shows: evenly spaced frames, each stamped with its time.

    python scripts/clip_sheet.py <scene> [--dark] [--frames 10] [--out DIR]   → DIR/<scene>.png (default /tmp/clips)
"""
import argparse
import subprocess
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw

SITE = Path(__file__).resolve().parent.parent


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("scene")
    ap.add_argument("--dark", action="store_true")
    ap.add_argument("--frames", type=int, default=10)
    ap.add_argument("--out", default="/tmp/clips")
    a = ap.parse_args()
    clip = SITE / "public" / "media" / f"{a.scene}{'-dark' if a.dark else ''}.mp4"
    dur = float(subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", str(clip)],
                               capture_output=True, text=True, check=True).stdout)
    tmp = Path(tempfile.mkdtemp())
    ims = []
    for k in range(a.frames):
        t = min(dur - 0.05, dur * k / (a.frames - 1))
        f = tmp / f"{k}.png"
        subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-ss", f"{t:.2f}", "-i", str(clip), "-frames:v", "1",
                        "-vf", "scale=620:-1", str(f)], check=True)
        im = Image.open(f).convert("RGB")
        ImageDraw.Draw(im).rectangle((0, 0, 64, 18), fill=(0, 0, 0))
        ImageDraw.Draw(im).text((5, 4), f"{t:4.1f} s", fill=(255, 255, 255))
        ims.append(im)
    w, h = ims[0].size
    cols = 2
    sheet = Image.new("RGB", (cols * w + 6, ((len(ims) + 1) // cols) * (h + 6)), (120, 120, 120))
    for i, im in enumerate(ims):
        sheet.paste(im, ((i % cols) * (w + 6), (i // cols) * (h + 6)))
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    sheet.save(out / f"{a.scene}.png")
    print(out / f"{a.scene}.png", f"{dur:.1f} s")


if __name__ == "__main__":
    main()

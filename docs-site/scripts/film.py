"""Finish filmed scenes into the docs' clips: the pointer, click ripples and key chips drawn over the frames that
`film_scenes` (crates/ui-egui/src/tests_film.rs) wrote, then encoded as MP4 with a poster.

    python scripts/film.py /tmp/film [scene …]     # → public/media/<scene>.mp4, <scene>-dark.mp4, posters .webp

Frames are at 2× (the window's points × 2); clips are written at `--width` pixels wide (default 1600, sharp on
high-density screens), H.264, 30 fps.
"""
from __future__ import annotations

import argparse
import json
import math
import shutil
import subprocess
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

import media_audio  # which clips have sound

SITE = Path(__file__).resolve().parent.parent
MEDIA = SITE / "public" / "media"
FONT = SITE / "public" / "fonts" / "Inter-Medium.ttf"

# The pointer: the usual arrow, in points (tip at 0, 0), white with a dark outline.
ARROW = [(0, 0), (0, 17), (4.2, 13.2), (7.2, 20), (9.8, 18.8), (6.9, 12.2), (12.2, 12.2)]


def pointer(scale: float) -> Image.Image:
    """The pointer, drawn 4x larger and scaled down: a white arrow inside one clean dark outline, on a soft
    shadow (wide outlines drawn directly come out with stray inner edges that read as a second pointer)."""
    k = scale * 1.15
    pad = 6 * k
    w, h = int(14 * k + 2 * pad), int(22 * k + 2 * pad)
    S = 4
    pts = [((pad + x * k) * S, (pad + y * k) * S) for x, y in ARROW]
    mask = Image.new("L", (w * S, h * S), 0)
    ImageDraw.Draw(mask).polygon(pts, fill=255)
    ring = max(5, round(2.4 * k * S)) | 1
    outer = mask.filter(ImageFilter.MaxFilter(ring))
    big = Image.new("RGBA", (w * S, h * S), (0, 0, 0, 0))
    big.paste((22, 20, 60, 255), (0, 0), outer)
    big.paste((255, 255, 255, 255), (0, 0), mask)
    arrow = big.resize((w, h), Image.LANCZOS)
    # a soft, close shadow under it
    sh = outer.resize((w, h), Image.LANCZOS).filter(ImageFilter.GaussianBlur(1.8 * k))
    im = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    im.paste((10, 10, 30, 255), (round(0.4 * k), round(0.8 * k)), sh.point(lambda v: v * 70 // 255))
    im.alpha_composite(arrow)
    return im, pad


def chip(text: str, scale: float, dark: bool) -> Image.Image:
    font = ImageFont.truetype(str(FONT), int(15 * scale))
    tw = font.getbbox(text)[2]
    w, h = int(tw + 26 * scale), int(34 * scale)
    im = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    bg, fg = ((236, 239, 251, 240), (19, 17, 58, 255)) if dark else ((22, 20, 60, 235), (255, 255, 255, 255))
    d.rounded_rectangle((0, 0, w - 1, h - 1), radius=int(9 * scale), fill=bg)
    d.text((w / 2, h / 2), text, font=font, fill=fg, anchor="mm")
    return im


def finish(src: Path, name: str, dark: bool, width: int):
    tl = json.loads((src / "timeline.json").read_text())
    scale = tl.get("scale", 2.0)
    frames = tl["frames"]
    arrow, pad = pointer(scale)
    out = Path(tempfile.mkdtemp(prefix="sx-filmed-"))
    downs = [i for i in range(1, len(frames)) if frames[i]["down"] and not frames[i - 1]["down"]]
    # the window without the transparent margin round it (it would turn black)
    box = Image.open(src / "frame-00000.png").convert("RGBA").getchannel("A").point(lambda v: 255 if v > 250 else 0).getbbox()
    # a scene's "region": [x0, y0, x1, y1] in points of the window, the part shown (the Timeline and the canvas
    # above it, say), so small controls read at the docs' size
    scene_file = SITE / "scenes" / f"{name}.json"
    region = json.loads(scene_file.read_text()).get("region") if scene_file.exists() else None
    if region:
        x0, y0, x1, y1 = (round(v * scale) for v in region)
        box = (box[0] + x0, box[1] + y0, min(box[0] + x1, box[2]), min(box[1] + y1, box[3]))
    for i, f in enumerate(frames):
        im = Image.open(src / f"frame-{i:05d}.png").convert("RGBA").crop(box)
        x, y = f["x"] * scale - box[0], f["y"] * scale - box[1]
        # a ripple for a third of a second after each press
        for d0 in downs:
            age = (i - d0) / tl["fps"]
            if 0 <= age < 0.35:
                r = (8 + 70 * age) * scale
                a = int(150 * (1 - age / 0.35))
                ov = Image.new("RGBA", im.size, (0, 0, 0, 0))
                ImageDraw.Draw(ov).ellipse((x - r, y - r, x + r, y + r), outline=(59, 91, 219, a), width=max(2, int(2.2 * scale)))
                im.alpha_composite(ov)
        im.alpha_composite(arrow, (int(x - pad), int(y - pad)))
        if f.get("key"):
            c = chip(f["key"], scale, dark)
            im.alpha_composite(c, ((im.width - c.width) // 2, im.height - c.height - int(22 * scale)))
        im.convert("RGB").save(out / f"f{i:05d}.png")
    suffix = "-dark" if dark else ""
    MEDIA.mkdir(parents=True, exist_ok=True)
    mp4 = MEDIA / f"{name}{suffix}.mp4"
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-framerate", str(tl["fps"]), "-i", str(out / "f%05d.png"),
                    "-vf", f"scale={width}:-2:flags=lanczos", "-c:v", "libx264", "-preset", "slow", "-crf", "23",
                    "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(mp4)], check=True)
    # the poster: the last frame (the result), the same size as the clip
    last = Image.open(out / f"f{len(frames) - 1:05d}.png")
    last = last.resize((width, round(last.height * width / last.width)), Image.LANCZOS)
    last.save(MEDIA / f"{name}{suffix}.webp", "WEBP", quality=88, method=6)
    shutil.rmtree(out, ignore_errors=True)
    return mp4


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("frames", help="the folder film_scenes wrote (SX_FILM_OUT)")
    ap.add_argument("scenes", nargs="*")
    ap.add_argument("--width", type=int, default=1600)
    a = ap.parse_args()
    root = Path(a.frames)
    clips = []
    for scene in sorted(p for p in root.iterdir() if p.is_dir()):
        if a.scenes and scene.name not in a.scenes:
            continue
        for theme, dark in (("light", False), ("dark", True)):
            if (scene / theme / "timeline.json").exists():
                f = finish(scene / theme, scene.name, dark, a.width)
                clips.append(f)
                print(f"{f.relative_to(SITE)}  {f.stat().st_size // 1024} KB")
    if clips:
        media_audio.main(clips)  # the clips filmed: which have sound (none do; one that had keeps no stale entry)


if __name__ == "__main__":
    main()

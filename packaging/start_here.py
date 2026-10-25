"""`Start Here.html` for the installers: how to install and which tools are optional, then the README, in one
self-contained page (images embedded, resized to the page so it stays small; links into the repository go to
GitHub).

Usage: python packaging/start_here.py <out.html> [--cache DIR]   (needs Pillow and Markdown)
The repository's images aren't changed; the resized copies are cached in DIR between builds.
"""
from __future__ import annotations

import argparse
import base64
import hashlib
import io
import mimetypes
import os
import re

import markdown
from PIL import Image

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
REPO = "https://github.com/hertjo/splinx"
WIDTH = 880  # the page's content width in CSS pixels
SHARP = 1.25  # images are kept at this many pixels per CSS pixel of their share of the page, at most
QUALITY = 55  # WebP quality of the resized copies
MAX_FRAMES = 150  # longer animations keep every k-th frame (each shown k times as long): the same pace, smaller

INSTALL = """
<section class="install">
<h2>Install</h2>
<ol>
  <li>Drag <b>Splinx</b> onto <b>Applications</b> in the window this page came from.</li>
  <li>Open it from Applications. The first time, macOS says it can't verify the app (this build isn't notarized).
      Go to <b>System Settings › Privacy &amp; Security</b>, scroll down, click <b>Open Anyway</b> and confirm.
      Only once.</li>
</ol>
<h3>The tools it uses</h3>
<p>Drawing by hand needs nothing more. Scripts need <b>uv</b>; the rest is optional, each for one thing. With
<a href="https://brew.sh">Homebrew</a>, in Terminal:</p>
<pre>brew install uv tectonic poppler ffmpeg node</pre>
<table>
<tr><th>Tool</th><th>For</th></tr>
<tr><td>uv</td><td>Python scripts: the Script panel, the Agent panel, examples. If the Script panel asks which Python to use, click <b>Use uv</b>.</td></tr>
<tr><td>tectonic, poppler</td><td>Optional: LaTeX equations and labels, slide decks</td></tr>
<tr><td>ffmpeg</td><td>Optional: video export (MP4, with narration and captions)</td></tr>
<tr><td>node</td><td>Optional: the Agent panel (pick an agent there and sign in with your own account)</td></tr>
</table>
<p>Splinx finds them by itself; restart it after installing. Narration without a recording uses the Mac's own voice.
More: <a href="REPO/blob/main/SETUP.md">SETUP.md</a>.</p>
</section>
""".replace("REPO", REPO)

CSS = """
:root { --ink: #1f2328; --muted: #59636e; --line: #d1d9e0; --accent: #4b47d6; --code: #f3f2fb; }
body { font: 16px/1.6 -apple-system, BlinkMacSystemFont, "Helvetica Neue", sans-serif; color: var(--ink);
       max-width: 880px; margin: 32px auto 80px; padding: 0 24px; }
h1, h2 { border-bottom: 1px solid var(--line); padding-bottom: .3em; }
h2 { margin-top: 2em; } a { color: var(--accent); text-decoration: none; } a:hover { text-decoration: underline; }
img { max-width: 100%; height: auto; border-radius: 6px; }
code, pre { font: 14px/1.5 ui-monospace, Menlo, monospace; background: var(--code); border-radius: 6px; }
code { padding: 1px 5px; } pre { padding: 12px 14px; overflow-x: auto; } pre code { padding: 0; background: none; }
table { border-collapse: collapse; margin: 1em 0; width: 100%; }
th, td { border: 1px solid var(--line); padding: 8px 12px; vertical-align: top; text-align: left; }
details { margin: 1em 0; } summary { cursor: pointer; font-weight: 600; }
.install { border: 1px solid #cfcbf3; background: #f7f6ff; border-radius: 10px; padding: 4px 24px 16px; margin-bottom: 40px; }
.install h2 { border: none; margin-top: .8em; }
"""


def resized(path: str, share: float, cache: str | None) -> tuple[bytes, str]:
    """The image at `path` as embeddable bytes and MIME type: at most 2x its share of the page width (animations
    keep every frame), else the file as it is."""
    mime = mimetypes.guess_type(path)[0] or "application/octet-stream"
    if mime == "image/svg+xml":
        return open(path, "rb").read(), mime
    max_w = int(WIDTH * share * SHARP)
    key = hashlib.sha1(f"{path}|{os.path.getmtime(path)}|{max_w}|{QUALITY}|{MAX_FRAMES}".encode()).hexdigest()[:16]
    hit = os.path.join(cache, f"{key}.webp") if cache else None
    if hit and os.path.exists(hit):
        return open(hit, "rb").read(), "image/webp"
    im = Image.open(path)
    if im.width <= max_w and os.path.getsize(path) < 400_000:
        return open(path, "rb").read(), mime
    scale = min(1.0, max_w / im.width)
    size = (max(1, round(im.width * scale)), max(1, round(im.height * scale)))
    frames, durations = [], []
    n = getattr(im, "n_frames", 1)
    step = -(-n // MAX_FRAMES)
    for i in range(0, n, step):
        im.seek(i)
        frames.append(im.convert("RGBA").resize(size, Image.LANCZOS))
        durations.append((im.info.get("duration") or 40) * step)
    out = io.BytesIO()
    if len(frames) > 1:
        frames[0].save(out, "WEBP", save_all=True, append_images=frames[1:], duration=durations, loop=0,
                       quality=QUALITY, method=4)
    else:
        frames[0].save(out, "WEBP", quality=QUALITY + 18, method=4)
    data = out.getvalue()
    if hit:
        os.makedirs(cache, exist_ok=True)
        with open(hit, "wb") as f:
            f.write(data)
    return data, "image/webp"


def share_of(tag: str) -> float:
    """The share of the page width an <img> takes: its width="NN%" (in a table cell, the cell's share), else all."""
    m = re.search(r'width="(\d+)%"', tag)
    return max(0.25, int(m.group(1)) / 100) if m else 1.0


def render(cache: str | None) -> str:
    text = open(os.path.join(ROOT, "README.md"), encoding="utf-8").read()
    # Markdown inside <details> (python-markdown renders it there only when asked to)
    text = re.sub(r"<details>", '<details markdown="1">', text)
    body = markdown.markdown(text, extensions=["tables", "fenced_code", "md_in_html", "toc"],
                             extension_configs={"toc": {"slugify": lambda s, sep: re.sub(r"[^\w\- ]", "", s).strip().lower().replace(" ", sep)}})

    # images: embedded, resized; a cell's images take the cell's share of the width
    def cell_share(pos: int) -> float:
        td = body.rfind("<td", 0, pos)
        return share_of(body[td:body.find(">", td) + 1]) if td != -1 and body.rfind("</td>", 0, pos) < td else 1.0

    out, last = [], 0
    for m in re.finditer(r'<img\b[^>]*\bsrc="([^"]+)"[^>]*>', body):
        src = m.group(1)
        out.append(body[last:m.start()])
        local = os.path.join(ROOT, src)
        if not re.match(r"https?:", src) and os.path.isfile(local):
            data, mime = resized(local, cell_share(m.start()) * share_of(m.group(0)), cache)
            tag = m.group(0).replace(f'src="{src}"', f'src="data:{mime};base64,{base64.b64encode(data).decode()}"')
            out.append(tag.replace("<img", '<img loading="lazy"', 1))
        else:
            out.append(m.group(0))
        last = m.end()
    out.append(body[last:])
    body = "".join(out)

    # links into the repository: on GitHub (the page has no repository beside it)
    def link(m):
        href = m.group(1)
        if re.match(r"(https?:|mailto:|#|data:)", href):
            return m.group(0)
        kind = "tree" if os.path.isdir(os.path.join(ROOT, href.split("#")[0])) else "blob"
        return f'href="{REPO}/{kind}/main/{href}"'
    body = re.sub(r'href="([^"]+)"', link, body)
    return (f"<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>Splinx</title>\n"
            f"<style>{CSS}</style>\n</head>\n<body>\n{INSTALL}\n{body}\n</body>\n</html>\n")


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("--cache")
    a = ap.parse_args()
    page = render(a.cache)
    with open(a.out, "w", encoding="utf-8") as f:
        f.write(page)
    print(f"wrote {a.out} ({len(page) / 1048576:.1f} MB)")

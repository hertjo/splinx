"""A built web deck as one self-contained HTML file that plays offline in any browser.

The web deck made by :mod:`splinx.deck.builder` is a folder of slides and videos; this module packs it, with the
viewer, into a single file that can be sent or archived and opened without a server or a network connection.

    from splinx.deck.offline import offline_html
    offline_html("build/web", "build/talk.html", palette=p)

Slides stay vector (SVG, gzip-compressed inside the file and unpacked by the browser); animations are the web deck's
videos.

The file is kept under ``max_mb`` (default 90 MB, below GitHub's 100 MB limit): the largest videos are
embedded re-encoded at 1440p, then 1080p, largest first, until it fits; the web deck's own videos keep their size;
re-encodes are cached (``~/.cache/splinx/offline``).

Click or the arrow keys advance; an animation waits on its first
frame, plays once on the next click and holds its last frame (one marked autoplay plays on arrival and loops);
Present (or P) goes full screen, Esc leaves. Colours come from the deck's palette; fonts are the system's unless
``fonts={"serif": file.woff2, "mono": file.woff2}`` gives files to embed (only fonts you may redistribute).
"""
from __future__ import annotations

import base64
import gzip
import hashlib
import json
import os
import subprocess
import sys

from .color import contrast, mix

__all__ = ["offline_html", "cache_dir"]

SERIF = "Palatino, 'Palatino Linotype', 'Book Antiqua', 'TeX Gyre Pagella', Georgia, serif"
MONO = "ui-monospace, 'SF Mono', Menlo, Consolas, 'DejaVu Sans Mono', monospace"


def cache_dir() -> str:
    """The folder where re-encoded videos are cached, under ``SPLINX_CACHE`` or the platform's cache folder."""
    base = os.environ.get("SPLINX_CACHE")
    if not base:
        if sys.platform.startswith("win") and os.environ.get("LOCALAPPDATA"):
            base = os.path.join(os.environ["LOCALAPPDATA"], "splinx")
        else:
            base = os.path.join(os.environ.get("XDG_CACHE_HOME") or os.path.expanduser("~/.cache"), "splinx")
    return os.path.join(base, "offline")


def _steps(m):
    """Frames → steps, exactly as the viewer groups them."""
    frames = []
    for p in m["pages"]:
        if frames and frames[-1]["frame"] == p["frame"]:
            frames[-1]["pages"].append(p["src"])
        else:
            frames.append({"frame": p["frame"], "anim": p["anim"], "pages": [p["src"]], "video": p.get("video"),
                           "autoplay": p.get("autoplay", False), "stops": p.get("stops")})
    steps = []
    for f in frames:
        if f["anim"]:
            steps.append({"kind": "anim", "pages": f["pages"], "video": f["video"],
                          **({"autoplay": 1} if f["autoplay"] else {}), **({"stops": f["stops"]} if f.get("stops") else {})})
        else:
            steps += [{"kind": "page", "pages": [s]} for s in f["pages"]]
    name = lambda url: url.rsplit("/", 1)[-1]  # noqa: E731
    for s in steps:
        s["pages"] = [name(u) for u in s["pages"]]
        if s.get("video"):
            s["video"] = name(s["video"])
        else:
            s.pop("video", None)
    return steps


def _smaller(data: bytes, height: int, aspect: float) -> bytes:
    """The video re-encoded at the given height, cached by content."""
    cache = cache_dir()
    os.makedirs(cache, exist_ok=True)
    width = int(round(height * aspect / 2)) * 2
    key = os.path.join(cache, hashlib.sha1(data).hexdigest()[:20] + f"-{height}.mp4")
    if not os.path.exists(key):
        tmp_in = key + ".in.mp4"
        with open(tmp_in, "wb") as fh:
            fh.write(data)
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", tmp_in, "-vf", f"scale={width}:{height}:flags=lanczos",
                        "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv",
                        "-c:v", "libx264", "-preset", "medium", "-crf", "20", "-pix_fmt", "yuv420p", "-movflags", "+faststart",
                        key + ".tmp.mp4"], check=True)
        os.replace(key + ".tmp.mp4", key)
        os.remove(tmp_in)
    with open(key, "rb") as fh:
        return fh.read()


def _colours(p):
    """CSS colours of the viewer from a deck palette (None: the light default)."""
    if p is None:
        return {"INK": "#1e1b3a", "MUTED": "#6b6878", "LINE": "#d9d6e8", "PAGE": "#f4f3fb", "ACCENT": "#6b67ee",
                "SLIDE": "#ffffff", "CHIP": "rgba(30, 27, 58, .75)"}
    if p.theme == "dark":
        page = mix("#000000", p.bg, 0.45)
        return {"INK": p.ink, "MUTED": p.muted, "LINE": p.hair, "PAGE": page, "ACCENT": p.main, "SLIDE": p.bg,
                "CHIP": mix(p.band, "#000000", 0.85)}
    page = mix(p.band, p.bg, 0.35)
    chip = p.ink if contrast(p.ink, "#FFFFFF") >= 4.5 else "#222222"
    return {"INK": p.ink, "MUTED": p.muted, "LINE": p.hair, "PAGE": page, "ACCENT": p.main, "SLIDE": p.bg,
            "CHIP": chip}


def offline_html(src: str, out: str, palette=None, fonts: dict | None = None, max_mb: float | None = None,
                 language: str = "en", quiet: bool = False) -> str:
    """Writes the web deck built in ``src`` as one self-contained HTML file.

    ``src`` is a folder with ``manifest.json``, its SVGs and videos."""
    with open(os.path.join(src, "manifest.json")) as fh:
        m = json.load(fh)
    steps = _steps(m)
    aspect = float(m.get("aspect") or 16 / 9)
    MAX = float(max_mb if max_mb is not None else os.environ.get("OFFLINE_MAX_MB", "90")) * 1e6
    raw = {}
    for s in steps:
        for n in s["pages"] + ([s["video"]] if s.get("video") else []):
            if n not in raw:
                with open(os.path.join(src, n), "rb") as fh:
                    data = fh.read()
                raw[n] = gzip.compress(data, 9) if n.endswith(".svg") else data
    est = lambda: sum(len(d) for d in raw.values()) * 4 / 3 + 0.6e6   # noqa: E731  base64, plus the viewer
    for height in (1440, 1080):
        for n in sorted((n for n in raw if n.endswith(".mp4")), key=lambda n: -len(raw[n])):
            if est() <= MAX:
                break
            if height == 1080 or len(raw[n]) > 1.5e6:
                with open(os.path.join(src, n), "rb") as fh:
                    raw[n] = _smaller(fh.read(), height, aspect)
                if not quiet:
                    print(f"  {n}: embedded at {height}p", file=sys.stderr)
    assets = {}
    for s in steps:
        for n in s["pages"] + ([s["video"]] if s.get("video") else []):
            if n not in assets:
                t = "image/svg+xml" if n.endswith(".svg") else "video/mp4"
                assets[n] = {"t": t, "z": 1 if n.endswith(".svg") else 0, "d": base64.b64encode(raw[n]).decode()}
    esc = lambda t: str(t).replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")  # noqa: E731
    faces, serif, mono = [], SERIF, MONO
    for role, fam in (("serif", "Deck Serif"), ("mono", "Deck Mono")):
        f = (fonts or {}).get(role)
        if f:
            with open(os.path.expanduser(f), "rb") as fh:
                b = base64.b64encode(fh.read()).decode()
            faces.append(f"@font-face {{ font-family: '{fam}'; src: url(data:font/woff2;base64,{b}) format('woff2'); }}")
            if role == "serif":
                serif = f"'{fam}', {SERIF}"
            else:
                mono = f"'{fam}', {MONO}"
    ar = m.get("aspect_css") or "16 / 9"
    html = (_HTML.replace("__FONTFACES__", "\n".join(faces)).replace("__SERIF__", serif).replace("__MONO__", mono)
            .replace("__AR__", ar).replace("__ARF__", f"{aspect:.6f}").replace("__LANG__", esc(language))
            .replace("__TITLE__", esc(m["title"]))
            .replace("__SUB__", esc(" · ".join(x for x in (m.get("venue"), m.get("date")) if x))))
    for k, v in _colours(palette).items():
        html = html.replace(f"__{k}__", v)
    html = (html.replace("__STEPS__", json.dumps(steps, separators=(",", ":")))
            .replace("__ASSETS__", json.dumps(assets, separators=(",", ":"))))
    with open(out, "w", encoding="utf-8") as fh:
        fh.write(html)
    if not quiet:
        print(f"{len(steps)} steps, {len(assets)} files -> {out} ({os.path.getsize(out) / 1e6:.1f} MB)", file=sys.stderr)
    return out


_HTML = r"""<!doctype html>
<html lang="__LANG__"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>__TITLE__</title>
<style>
__FONTFACES__
:root { --ink: __INK__; --muted: __MUTED__; --line: __LINE__; --bg: __PAGE__; --violet: __ACCENT__; --slide: __SLIDE__; --chip: __CHIP__; }
* { box-sizing: border-box; }
html, body { margin: 0; height: 100%; background: var(--bg); color: var(--ink); }
body { display: grid; grid-template-rows: auto 1fr auto; grid-template-columns: minmax(0, 1fr); font-family: __SERIF__; }
.bar { display: flex; align-items: center; gap: 12px; padding: 12px 20px; border-bottom: 1px solid var(--line); }
.bar .title { flex: 1; min-width: 0; font-size: 17px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.bar .venue { color: var(--muted); }
.pill { font: 12px/1 __MONO__; letter-spacing: .04em; text-transform: uppercase; color: var(--ink);
        background: none; border: 1px solid var(--ink); border-radius: 999px; padding: 9px 18px; cursor: pointer; white-space: nowrap; }
.pill:hover, .pill:focus-visible { background: var(--ink); color: var(--bg); outline: none; }
.stage { position: relative; display: grid; place-items: center; padding: 24px; min-height: 0; }
.slide { position: relative; width: min(100%, calc((100dvh - 150px) * __ARF__)); aspect-ratio: __AR__; background: var(--slide);
         box-shadow: 0 30px 60px -25px rgba(30, 27, 58, .35), 0 0 0 1px rgba(30, 27, 58, .06); border-radius: 4px; overflow: hidden; }
.slide img, .slide video { position: absolute; inset: 0; width: 100%; height: 100%; display: block; user-select: none; }
.slide video { opacity: 0; background: var(--slide); }
.slide video.on { opacity: 1; }
.nav { position: absolute; inset: 0; display: flex; }
.nav button { flex: 1; background: none; border: 0; cursor: pointer; outline: none; -webkit-tap-highlight-color: transparent; }
.nav button:first-child { cursor: w-resize; } .nav button:last-child { cursor: e-resize; }
.hint { cursor: pointer; position: absolute; right: 14px; bottom: 12px; z-index: 3; pointer-events: none; padding: 6px 11px; border-radius: 999px;
        font: 11px/1 __MONO__; letter-spacing: .06em; text-transform: uppercase; color: #fff;
        background: var(--chip); opacity: 0; transform: translateY(4px); transition: opacity .25s, transform .25s; }
.hint.on { opacity: 1; transform: none; pointer-events: auto; }
.foot { display: flex; align-items: center; justify-content: center; gap: 16px; padding: 10px 20px 16px;
        font: 12px/1 __MONO__; color: var(--muted); letter-spacing: .04em; }
.progress { width: min(420px, 40vw); height: 2px; background: var(--line); }
.progress i { display: block; height: 100%; width: 0; background: var(--violet); transition: width .25s; }
.eschint { position: fixed; left: 50%; top: 18px; z-index: 5; transform: translate(-50%, -8px); pointer-events: none; padding: 8px 14px;
           border-radius: 999px; font: 11px/1 __MONO__; letter-spacing: .06em; text-transform: uppercase;
           color: #fff; background: var(--chip); opacity: 0; transition: opacity .3s, transform .3s; }
.eschint.on { opacity: 1; transform: translate(-50%, 0); }
body.presenting { background: #000; grid-template-rows: 1fr; }
body.presenting .bar, body.presenting .foot { display: none; }
body.presenting .stage { padding: 0; }
body.presenting .slide { width: min(100vw, calc(100dvh * __ARF__)); border-radius: 0; box-shadow: none; }
body.presenting.idle, body.presenting.idle * { cursor: none !important; }
@media (max-width: 640px) { .bar .venue { display: none; } .stage { padding: 10px; } }
</style></head>
<body>
<header class="bar"><div class="title">__TITLE__ <span class="venue">· __SUB__</span></div>
<button class="pill" id="present" type="button" title="Present (P)">Present</button></header>
<span class="eschint" id="eschint">Esc to exit</span>
<main class="stage"><div class="slide"><img id="img" alt="">
<span class="hint" id="hint">Play &#9656;</span>
<div class="nav"><button id="prev" tabindex="-1" aria-label="Previous slide"></button><button id="next" tabindex="-1" aria-label="Next slide"></button></div></div></main>
<footer class="foot"><span id="count"></span><span class="progress"><i id="bar"></i></span><span>&larr; &rarr; to navigate</span></footer>
<script>
const STEPS = __STEPS__;
const ASSETS = __ASSETS__;
const urls = new Map();
const url = (n) => {
  if (urls.has(n)) return urls.get(n);
  const a = ASSETS[n];
  const bytes = Uint8Array.from(atob(a.d), (c) => c.charCodeAt(0));
  const blob = a.z ? new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'))).blob().then((b) => new Blob([b], { type: a.t }))
                   : Promise.resolve(new Blob([bytes], { type: a.t }));
  const p = blob.then((b) => URL.createObjectURL(b));
  urls.set(n, p);
  return p;
};
const img = document.getElementById('img'), hint = document.getElementById('hint');
hint.addEventListener('click', (e) => { e.stopPropagation(); advance(); });
const slide = document.querySelector('.slide'), navEl = document.querySelector('.nav');
const count = document.getElementById('count'), bar = document.getElementById('bar');
const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
let i = Math.max(0, Math.min(STEPS.length - 1, (parseInt(location.hash.slice(1)) || 1) - 1));
let phase = 'done', timer = 0, token = 0, watcher = 0, stopIdx = 0;
const last = (s) => s.pages[s.pages.length - 1];
const setImg = async (n) => { const t = token; const u = await url(n); if (t === token) img.src = u; };
const setPhase = (p) => { phase = p; const s = STEPS[i], re = p === 'done' && s && s.kind === 'anim' && !s.autoplay && !reduce;
  const n = ((s && s.stops) || []).length + 1;
  hint.innerHTML = re ? 'Replay &#8635;' : p === 'paused' ? `Step ${stopIdx + 1} of ${n} &#9656;` : 'Play &#9656;';
  hint.classList.toggle('on', p === 'start' || p === 'paused' || re); };
// an animation's first frame, playback and last frame all come from its video: nothing switches renderer on a click
const vids = new Map();
const videoFor = (k) => {
  if (!vids.has(k)) {
    const v = document.createElement('video'); v.muted = true; v.playsInline = true; v.preload = 'auto';
    url(STEPS[k].video).then((u) => { v.src = u; v.load(); });
    vids.set(k, v);
  }
  return vids.get(k);
};
let active = null;
const detach = () => { clearInterval(watcher); if (!active) return; active.pause(); active.onended = null; active.classList.remove('on'); active.remove(); active = null; };
const finish = () => { clearInterval(timer); clearInterval(watcher);
  if (active) { active.pause(); if (isFinite(active.duration)) active.currentTime = Math.max(0, active.duration - 0.04); }
  else setImg(last(STEPS[i]));
  setPhase('done'); };
const stopsOf = () => STEPS[i].stops || [];
const startWatch = (v) => { clearInterval(watcher); watcher = setInterval(() => {
  if (active !== v || phase !== 'playing') return;
  const st = stopsOf()[stopIdx];
  if (st !== undefined && v.currentTime >= st - 0.02) { clearInterval(watcher); v.pause(); v.currentTime = st; stopIdx++; setPhase('paused'); }
}, 20); };
const resume = () => { const v = active; if (!v) return; setPhase('playing'); v.play().catch(finish); startWatch(v); };
const skip = () => { const v = active, st = stopsOf()[stopIdx]; if (!v || st === undefined) return finish();
  clearInterval(watcher); v.pause(); v.currentTime = st; stopIdx++; setPhase('paused'); };
const stepBack = () => { const v = active; clearInterval(watcher); v.pause();
  if (stopIdx >= 2) { v.currentTime = stopsOf()[stopIdx - 2]; stopIdx--; setPhase('paused'); }
  else { v.currentTime = 0; stopIdx = 0; setPhase('start'); } };
const advance = () => { if (phase === 'start') play(); else if (phase === 'paused') resume(); else if (phase === 'done') replay(); };
const play = () => {
  const s = STEPS[i]; stopIdx = 0; setPhase('playing');
  if (active) {
    const v = active;
    const run = () => { if (active !== v) return; if (v.ended || v.currentTime > 0.05) v.currentTime = 0;
      v.onended = () => { if (phase === 'playing') setPhase('done'); }; v.play().catch(finish); startWatch(v); };
    if (v.src) run(); else v.addEventListener('loadstart', run, { once: true });
  } else { let k = 0; timer = setInterval(() => { k++; if (k >= s.pages.length) return finish(); setImg(s.pages[k]); }, 650); }
};
const replay = () => {
  const s = STEPS[i]; if (s.kind !== 'anim' || s.autoplay || reduce) return;
  clearInterval(timer); token++; detach();
  if (!s.video) { setImg(s.pages[0]); return play(); }
  const v = videoFor(i); active = v; slide.insertBefore(v, navEl); setPhase('playing');
  const go = () => { if (active !== v) return; v.currentTime = 0; v.classList.add('on'); play(); };
  if (v.readyState >= 2) go(); else v.addEventListener('loadeddata', go, { once: true });
};
const show = (from) => {
  clearInterval(timer); token++; detach();
  const s = STEPS[i];
  count.textContent = `${i + 1} / ${STEPS.length}`;
  bar.style.width = `${((i + 1) / STEPS.length) * 100}%`;
  history.replaceState(null, '', `#${i + 1}`);
  if (s.kind === 'anim' && s.autoplay && s.video && !reduce) {   // plays on arrival and loops, no click
    const v = videoFor(i); active = v; v.loop = true;
    if (v.currentTime !== 0) v.currentTime = 0;
    slide.insertBefore(v, navEl);
    const on = () => { if (active === v) { v.classList.add('on'); v.play().catch(() => v.addEventListener('canplay', () => { if (active === v) v.play().catch(() => {}); }, { once: true })); } };
    if (v.readyState >= 2) on(); else { setImg(s.pages[0]); v.addEventListener('loadeddata', on, { once: true }); }
    setPhase('done');
  } else if (s.kind === 'anim' && !reduce && from <= i) {
    if (s.video) {
      const v = videoFor(i); active = v;
      if (v.currentTime !== 0) v.currentTime = 0;
      slide.insertBefore(v, navEl);
      if (v.readyState >= 2) v.classList.add('on');
      else { setImg(s.pages[0]); v.addEventListener('loadeddata', () => { if (active === v) v.classList.add('on'); }, { once: true }); }
    } else setImg(s.pages[0]);
    setPhase('start');
  } else { setImg(last(s)); setPhase('done'); }
  if (s.kind === 'anim' && s.video && !reduce) videoFor(i);
  for (const k of [i + 1, i + 2]) { const n = STEPS[k]; if (!n) continue; url(n.pages[0]); url(last(n)); if (n.kind === 'anim' && n.video && !reduce) videoFor(k); }
  for (const k of [...vids.keys()]) if (k < i - 1 || k > i + 2) { const v = vids.get(k); if (v !== active) { v.removeAttribute('src'); v.load(); vids.delete(k); } }
};
const go = (d) => {
  if (d > 0 && phase === 'start') return play();
  if (d > 0 && phase === 'paused') return resume();
  if (d > 0 && phase === 'playing') return skip();
  if (d < 0 && active && STEPS[i].stops && (phase === 'paused' || phase === 'playing')) return stepBack();
  const from = i; i = Math.max(0, Math.min(STEPS.length - 1, i + d)); if (i !== from) show(from);
};
document.getElementById('prev').addEventListener('click', (e) => { e.currentTarget.blur(); go(-1); });
document.getElementById('next').addEventListener('click', (e) => { e.currentTarget.blur(); go(1); });
addEventListener('keydown', (e) => {
  if (['ArrowRight', 'PageDown', ' '].includes(e.key)) { e.preventDefault(); go(1); }
  if (['ArrowLeft', 'PageUp'].includes(e.key)) { e.preventDefault(); go(-1); }
  if (e.key === 'r' || e.key === 'R' || e.key === 'ArrowUp') { if (phase === 'done') { e.preventDefault(); replay(); } }
  if (e.key === 'Home') { i = 0; show(-1); }
  if (e.key === 'End') { i = STEPS.length - 1; show(STEPS.length); }
  if (e.key === 'Escape' && document.body.classList.contains('presenting')) stopP();
  if ((e.key === 'p' || e.key === 'P') && !e.metaKey && !e.ctrlKey && !document.body.classList.contains('presenting')) startP();
});
slide.addEventListener('click', (e) => { if (navEl.contains(e.target)) return; advance(); });
let x0 = null;
addEventListener('touchstart', (e) => { x0 = e.touches[0].clientX; }, { passive: true });
addEventListener('touchend', (e) => { if (x0 === null) return; const dx = e.changedTouches[0].clientX - x0; if (Math.abs(dx) > 40) go(dx < 0 ? 1 : -1); x0 = null; });
const esch = document.getElementById('eschint'); let idle = 0;
const showCursor = () => { document.body.classList.remove('idle'); clearTimeout(idle);
  if (document.body.classList.contains('presenting')) idle = setTimeout(() => document.body.classList.add('idle'), 1800); };
const startP = async () => { document.body.classList.add('presenting'); esch.classList.add('on'); setTimeout(() => esch.classList.remove('on'), 2200);
  showCursor(); try { if (!document.fullscreenElement && document.documentElement.requestFullscreen) await document.documentElement.requestFullscreen(); } catch (e) {} };
const stopP = () => { document.body.classList.remove('presenting', 'idle'); esch.classList.remove('on'); if (document.fullscreenElement) document.exitFullscreen().catch(() => {}); };
document.getElementById('present').addEventListener('click', (e) => { e.currentTarget.blur(); startP(); });
document.addEventListener('fullscreenchange', () => { if (!document.fullscreenElement) stopP(); });
addEventListener('mousemove', showCursor);
show(-1);
</script></body></html>
"""

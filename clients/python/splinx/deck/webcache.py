"""Content fingerprints of PDF pages, so the deck build only redraws and re-encodes what changed.

A page's key hashes its drawing commands and everything they paint: embedded figures (form XObjects, recursively),
images, shadings, patterns and graphics states. Font programs are left out on purpose: the document's font subsets
change whenever any slide gains a new glyph, which would otherwise invalidate every page. A page whose text changes
still gets a new key, because its content stream changes.
"""
import hashlib
import os
import shutil

import pikepdf

SVG_VERSION = "svg-1"                      # bump to invalidate cached slide SVGs
VIDEO_VERSION = "video-4k-bt709-crf18-1"   # bump whenever the video encoding changes


def _plain(o, depth=0):
    """A stable text form of a small PDF object, ignoring object numbers."""
    if depth > 6:
        return "…"
    if isinstance(o, pikepdf.Dictionary):
        return "{" + ",".join(f"{k}:{_plain(o[k], depth + 1)}" for k in sorted(o.keys()) if k not in ("/Parent", "/Font")) + "}"
    if isinstance(o, pikepdf.Array):
        return "[" + ",".join(_plain(x, depth + 1) for x in o) + "]"
    if isinstance(o, pikepdf.Stream):
        return "stream"
    return str(o)


class Fingerprints:
    """Content fingerprints of the pages of one PDF, with shared resources hashed once."""

    def __init__(self, pdf_path):
        self.doc = pikepdf.open(pdf_path)
        self._memo = {}

    def _stream(self, h, s):
        og = s.objgen
        if og != (0, 0) and og in self._memo:
            h.update(self._memo[og])
            return
        hh = hashlib.sha256()
        try:
            hh.update(s.read_bytes())
        except Exception:
            hh.update(s.read_raw_bytes())
        hh.update(_plain(s.stream_dict).encode())
        if "/Resources" in s:
            self._resources(hh, s.Resources)
        if "/SMask" in s and isinstance(s.SMask, pikepdf.Stream):
            self._stream(hh, s.SMask)
        d = hh.digest()
        if og != (0, 0):
            self._memo[og] = d
        h.update(d)

    def _resources(self, h, res):
        for cat in sorted(res.keys()):
            if cat in ("/Font", "/ProcSet"):
                continue
            group = res[cat]
            if not isinstance(group, pikepdf.Dictionary):
                h.update(_plain(group).encode())
                continue
            for name in sorted(group.keys()):
                h.update(f"{cat}{name}".encode())
                v = group[name]
                if isinstance(v, pikepdf.Stream):
                    self._stream(h, v)
                else:
                    h.update(_plain(v).encode())
                    # shading/pattern dictionaries may point at function streams
                    if isinstance(v, pikepdf.Dictionary):
                        for k in sorted(v.keys()):
                            if isinstance(v[k], pikepdf.Stream):
                                self._stream(h, v[k])

    def page(self, n):
        """The key of page ``n``, counted from 1."""
        pg = self.doc.pages[n - 1].obj
        h = hashlib.sha256()
        h.update(_plain(pg.get("/MediaBox")).encode())
        c = pg.get("/Contents")
        for s in (c if isinstance(c, pikepdf.Array) else [c]):
            if s is not None:
                h.update(s.read_bytes())
        if "/Resources" in pg:
            self._resources(h, pg.Resources)
        return h.hexdigest()


def key(*parts):
    """A cache key hashed from the given parts."""
    return hashlib.sha256("|".join(map(str, parts)).encode()).hexdigest()


def fetch(cache_dir, k, ext, dest):
    """Copies a cached file to ``dest`` if present, and returns whether it was found."""
    p = os.path.join(cache_dir, k + ext)
    if os.path.exists(p):
        shutil.copyfile(p, dest)
        return True
    return False


def store(cache_dir, k, ext, src):
    """Stores a copy of ``src`` in the cache under key ``k``, replacing any earlier entry atomically."""
    os.makedirs(cache_dir, exist_ok=True)
    tmp = os.path.join(cache_dir, f".{k}{ext}.tmp")
    shutil.copyfile(src, tmp)
    os.replace(tmp, os.path.join(cache_dir, k + ext))

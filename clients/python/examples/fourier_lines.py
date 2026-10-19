"""A photo of a person as one closed curve: the line drawing behind examples/fourier_portrait.py.

    walk = one_walk(*line_drawing("photo.png"))      # (n, 2) points of a closed walk, in an S x S frame

The person is told from the background without assuming any colours: the background's colours are taken from the
picture's top edge and the upper half of its sides, every pixel is scored by how much nearer it is to a colour model
of the person (refined from the pixels surely theirs, as GrabCut does) than to the background, and the score is
smoothed along the image but not across its edges; with OpenCV installed, a graph cut (cv2.grabCut) settles the
doubtful pixels. The outline is traced with Splinx's Image Trace (the Silhouettes preset), the lines inside it (a
difference of Gaussians, finer on the face) with the Line Art preset, and the traced strokes are thinned to centre
lines; a pair of round lenses is found with a Hough transform and drawn as circles. Every line is joined into one
closed walk: the pieces are linked by their shortest connections and the walk goes over each line, retracing ink
rather than jumping wherever it can (a Chinese-postman tour).

A ``hint`` can help with a busy photo: the part of it to look in (a box) and a polygon the person lies within;
everything outside the polygon counts as background (the graph cut keeps it out), and inside it the score leans to
the person by ``HINT_LEAN``. With ``HAIRLINE``, the boundary between hair and skin is traced as a contour of its own
(the head's colours in three clusters: skin the reddest, hair the darkest of the other two), and ``HAIR_QUIET``
drops the short strands inside the hair.

Pass ``stages={}`` to :func:`line_drawing` and :func:`one_walk` to get the intermediate results too (the upscaled
crop, the background colours, the score maps, the mask, the line maps, the traced paths, the centre lines, the
pieces and how the walk joins them), e.g. to show how the curve came about.
"""
import base64
import heapq
import re
import sys
from collections import defaultdict

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

from splinx.client import Session

# ================================================================ a line drawing from a photo
S = 1024          # working size (px) of the square around the person
GRABCUT = True    # settle the doubtful pixels with OpenCV's graph cut, when OpenCV is installed
DARK, FINE = 9.0, 5.5   # line thresholds (grey levels): body and hair, face
HAIRLINE = False  # trace the boundary between hair and skin as a contour of its own
HINT_LEAN = 0.0   # inside a hint's polygon the score leans this much to the person
PARTS = 5         # the person's surest pixels in this many parts, each sampled for the person's model
HAIR_QUIET = 0.0  # > 0: inside the hair (this far from its edge, px of a 768 px view) only long strands are kept


def _odd(k):
    k = max(3, int(round(k)))
    return k if k % 2 else k + 1


def _box(m, k, outside=0):
    """How many pixels of m lie in the k x k box around each pixel (summed-area table)."""
    r = _odd(k) // 2
    c = np.pad(m.astype(np.int32), r + 1, constant_values=outside)[:-1, :-1].cumsum(0).cumsum(1)
    n = 2 * r + 1
    return c[n:, n:] - c[:-n, n:] - c[n:, :-n] + c[:-n, :-n]


def grow(m, k):
    return _box(m, k) > 0


def shrink(m, k):
    return _box(~m, k, outside=1) == 0


def fill_holes(m):
    t = Image.fromarray(np.pad(np.where(m, 255, 0).astype(np.uint8), 1)).copy()
    ImageDraw.floodfill(t, (0, 0), 128)
    return np.asarray(t)[1:-1, 1:-1] != 128


def soften(m, sigma):
    return np.asarray(Image.fromarray(np.where(m, 255, 0).astype(np.uint8)).filter(ImageFilter.GaussianBlur(sigma))) > 127


def png(m):
    """A mask as black on white PNG bytes (what Image Trace traces)."""
    import io
    buf = io.BytesIO()
    Image.fromarray(np.where(m, 0, 255).astype(np.uint8)).save(buf, "PNG")
    return buf.getvalue()


def lab(a):
    """sRGB in 0..1 → CIE Lab (D65)."""
    c = np.where(a > 0.04045, ((a + 0.055) / 1.055) ** 2.4, a / 12.92)
    xyz = c @ np.array([[0.4124, 0.2126, 0.0193], [0.3576, 0.7152, 0.1192], [0.1805, 0.0722, 0.9505]])
    xyz /= np.array([0.9505, 1.0, 1.089])
    f = np.where(xyz > 0.008856, np.cbrt(xyz), 7.787 * xyz + 16 / 116)
    return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], -1)


def kmeans(x, k, steps=12):
    """k colour centres of the rows of x (deterministic: started from quantiles of lightness)."""
    x = x[:: max(1, len(x) // 20000)]
    order = np.argsort(x[:, 0])
    c = x[order[((np.arange(k) + 0.5) / k * len(x)).astype(int)]].copy()
    for _ in range(steps):
        lbl = np.argmin(((x[:, None] - c[None]) ** 2).sum(-1), 1)
        c = np.array([x[lbl == j].mean(0) if np.any(lbl == j) else c[j] for j in range(k)])
    return c


def nearest(L, centres):
    return np.sqrt(np.min(((L[..., None, :] - centres) ** 2).sum(-1), -1))


def person_model(x, k=8, parts=None, n=20000, least=0.08):
    """The person's colours (rows of x, Lab): split into ``parts`` (k-means), sampled stratified (each part in
    proportion to its size, but at least ``least`` of the sample, so a small part such as hair is not drowned by a
    large one such as a coat), then the k centres of that sample. Returns (centres, the parts' centres)."""
    parts = PARTS if parts is None else parts
    x = x[:: max(1, len(x) // 60000)]
    if parts < 2 or len(x) < 4 * parts:
        return kmeans(x, k), kmeans(x, 1)
    pc = kmeans(x, parts)
    lbl = np.argmin(((x[:, None] - pc[None]) ** 2).sum(-1), 1)
    sample = []
    for j in range(parts):
        xj = x[lbl == j]
        if not len(xj):
            continue
        want = max(least * n, n * len(xj) / len(x))
        idx = np.linspace(0, len(xj) - 1, int(min(len(xj) * 4, want))).round().astype(int)   # repeated if few
        sample.append(xj[idx])
    return kmeans(np.concatenate(sample), k), pc


def background_colours(im, stages=None):
    """The background's colours: k-means centres of those along the picture's top edge and the upper half of its
    sides (lower down they are often the person's clothes). ``stages`` (a dict) gets the strips sampled (as boxes
    x0, y0, x1, y1 in im's pixels) and the centres."""
    L = lab(np.asarray(im.filter(ImageFilter.GaussianBlur(2)), float) / 255)
    h, w = L.shape[:2]
    e = max(2, int(0.04 * w))
    rim = np.concatenate([L[:e].reshape(-1, 3), L[:int(0.5 * h), :e].reshape(-1, 3),
                          L[:int(0.5 * h), -e:].reshape(-1, 3)])
    centres = kmeans(rim, 5)
    if stages is not None:
        stages.update(rim_boxes=[(0, 0, w, e), (0, 0, e, int(0.5 * h)), (w - e, 0, w, int(0.5 * h))],
                      rim_size=(w, h), bg_centres=centres)
    return centres


def diffuse(u, L, steps=400, alpha=0.04, sigma=3.0):
    """Edge-aware smoothing of a score u (random-walker style): each pixel becomes a blend of its own score and its
    neighbours', weighted by how alike their colours are, so a weak score is decided by its surroundings and
    strong edges keep the two sides apart."""
    w = []
    for axis, step in ((0, 1), (0, -1), (1, 1), (1, -1)):
        diff = np.sqrt(((np.roll(L, step, axis) - L) ** 2).sum(-1))
        wt = np.exp(-(diff / sigma) ** 2)
        if axis == 0:
            wt[0 if step == 1 else -1] = 0
        else:
            wt[:, 0 if step == 1 else -1] = 0
        w.append((axis, step, wt))
    total = alpha + sum(wt for _, _, wt in w)
    s = u.copy()
    for _ in range(steps):
        s = (alpha * u + sum(wt * np.roll(s, step, axis) for axis, step, wt in w)) / total
    return s


def regions(im, z, bg, stages=None, marked=None):
    """Skin and the whole person of an RGB image. Each pixel is scored by how much nearer its colour is to a
    model of the person than to the background colours ``bg`` (Lab centres; the person's model is refined a few
    times from the pixels surely theirs, as GrabCut does, sampled across their parts: :func:`person_model`), the
    score is smoothed along the image but not across its edges (:func:`diffuse`, at a quarter of the size), and what
    scores above zero is the person.
    z: pixels per pixel of a 768 px view; ``marked``: a mask of pixels a hint marks as background.
    ``stages`` (a dict) gets the maps along the way."""
    st = stages if stages is not None else {}
    a = np.asarray(im.filter(ImageFilter.GaussianBlur(2 * z)), float) / 255
    L = lab(a)
    d_bg = nearest(L, bg)
    no = marked if marked is not None else np.zeros(d_bg.shape, bool)
    fg = (d_bg > 12) & ~no
    score = d_bg - 12
    st.update(d_bg=d_bg, scores=[score], sures=[], person_centres=[])
    for _ in range(3):
        sure = shrink(fg, 9 * z)
        if not sure.any():
            break
        centres, parts = person_model(L[sure])
        score = d_bg - nearest(L, centres)       # > 0: closer to the person's colours
        fg = (score > 0) & ~no
        st["sures"].append(sure)
        st["person_centres"].append(centres)
        st.setdefault("person_parts", []).append(parts)
        st["scores"].append(score)
    # inside the outline around what is surely the person, colours near the background lean to the person
    ys, xs = np.nonzero(shrink(fg, 9 * z))
    if len(xs) > 2:
        pts = sorted(set(zip((xs // 4 * 4).tolist(), (ys // 4 * 4).tolist())))
        hull = []
        for seq in (pts, pts[::-1]):            # Andrew's monotone chain
            part = []
            for p in seq:
                while len(part) > 1 and ((part[-1][0] - part[-2][0]) * (p[1] - part[-2][1])
                                         - (part[-1][1] - part[-2][1]) * (p[0] - part[-2][0])) <= 0:
                    part.pop()
                part.append(p)
            hull += part[:-1]
        mask = Image.new("L", fg.shape[::-1], 0)
        ImageDraw.Draw(mask).polygon(hull, fill=255)
        score = score + 8.0 * (np.asarray(mask) > 0)
        st["hull"] = np.array(hull, float)
    if marked is not None:                # a hint: outside its polygon background, inside it leaning to the person
        score = np.where(no, -25.0, score + HINT_LEAN)
    k = max(1, int(round(3 * z)))
    small = lambda x: x[:x.shape[0] // k * k, :x.shape[1] // k * k].reshape(x.shape[0] // k, k, x.shape[1] // k, k,
                                                                           *x.shape[2:]).mean((1, 3))
    st.update(diffuse_in=(np.clip(small(score), -25, 25), small(L)), score=score)
    s = diffuse(np.clip(small(score), -25, 25), small(L))
    s = np.asarray(Image.fromarray(s.astype(np.float32)).resize(fg.shape[::-1], Image.BILINEAR))
    fg = s > 0
    st.update(smooth=s, fg_smooth=fg)
    try:                                  # OpenCV, when installed, settles the doubtful pixels with a graph cut
        if not GRABCUT:
            raise ImportError
        import cv2
        m = np.where(fg, cv2.GC_PR_FGD, cv2.GC_PR_BGD).astype(np.uint8)
        m[(s < -12) & (d_bg < 8)] = cv2.GC_BGD
        e, h = max(2, int(4 * z)), m.shape[0] // 2   # the top edge and the upper half of the sides
        m[:e], m[:h, :e], m[:h, -e:] = cv2.GC_BGD, cv2.GC_BGD, cv2.GC_BGD
        m[shrink(fg, 41 * z) & (s > 8)] = cv2.GC_FGD
        m[no] = cv2.GC_BGD
        if (m == cv2.GC_BGD).any() and (m == cv2.GC_FGD).any():
            rgb = np.ascontiguousarray(np.asarray(im)[..., ::-1])
            st["trimap"] = m.copy()                   # 0 sure background, 1 sure person, 2 / 3 probably
            cv2.grabCut(rgb, m, None, np.zeros((1, 65)), np.zeros((1, 65)), 5, cv2.GC_INIT_WITH_MASK)
            fg = (m == cv2.GC_FGD) | (m == cv2.GC_PR_FGD)
            st["fg_cut"] = fg
    except ImportError:
        pass
    person = soften(fill_holes(grow(shrink(grow(shrink(fg & ~no, 5 * z), 5 * z), 7 * z), 7 * z)), 2.5 * z) & ~no
    r, g, b = a[..., 0], a[..., 1], a[..., 2]
    v = a.max(-1)
    sat = (v - a.min(-1)) / (v + 1e-6)
    lum = 0.3 * r + 0.59 * g + 0.11 * b
    skin = (r > g) & (g > b) & (sat > 0.18) & (lum > 0.33) & (r - b > 0.12) & person
    st.update(person=person, skin=skin)
    return skin, person


def hair_and_skin(im, z, person, face, stages=None):
    """Hair and skin on the head: its colours (Lab, redness weighted three times) in three k-means clusters, skin the
    reddest and hair the darkest of the other two, each pixel scored by how much nearer it is to that cluster than to
    the others and the scores smoothed along the image (:func:`diffuse`). The head is the person above the face's
    lowest row. Returns the masks (hair, skin)."""
    st = stages if stages is not None else {}
    S = person.shape[0]
    a = np.asarray(im.filter(ImageFilter.GaussianBlur(1.5 * z)), float) / 255
    L = lab(a) * np.array([1.0, 3.0, 1.0])
    head = person.copy()
    rows = np.nonzero(face.any(1))[0]
    if len(rows):
        head[rows[-1]:] = False
    if head.sum() < 100:
        return np.zeros_like(person), np.zeros_like(person)
    c = kmeans(L[head], 3)
    i_skin = int(np.argmax(c[:, 1]))
    others = [i for i in range(3) if i != i_skin]
    i_hair = min(others, key=lambda i: c[i, 0])
    D = np.stack([np.sqrt(((L - ci) ** 2).sum(-1)) for ci in c])
    k = max(1, int(round(2 * z)))
    small = lambda x: x[:S // k * k, :S // k * k].reshape(S // k, k, S // k, k, *x.shape[2:]).mean((1, 3))
    big = lambda x: np.asarray(Image.fromarray(x.astype(np.float32)).resize((S, S), Image.BILINEAR))

    def score(i):
        u = np.clip(np.min(np.delete(D, i, 0), 0) - D[i], -25, 25)
        return big(diffuse(small(u), small(L), steps=200, alpha=0.08, sigma=4.0))
    s_skin, s_hair = score(i_skin), score(i_hair)
    skin = (s_skin > 0) & head
    skin = shrink(grow(grow(shrink(skin, 7 * z), 7 * z), 9 * z), 9 * z) & head
    skin = soften(fill_holes(_large(skin, 1500 * z * z)), 3 * z)
    hair = (s_hair > 0) & person
    st.update(head=head, head_centres=c / np.array([1.0, 3.0, 1.0]), skin_score=s_skin, hair_score=s_hair,
              hair=hair, head_skin=skin)
    return hair, skin


def _components(m):
    """The 8-connected components of a mask, as lists of (y, x)."""
    left = set(zip(*np.nonzero(m)))
    out = []
    while left:
        stack = [left.pop()]
        comp = []
        while stack:
            y, x = stack.pop()
            comp.append((y, x))
            for dy in (-1, 0, 1):
                for dx in (-1, 0, 1):
                    q = (y + dy, x + dx)
                    if q in left:
                        left.remove(q)
                        stack.append(q)
        out.append(comp)
    return out


def _large(m, area):
    """The mask's parts of at least ``area`` pixels (counted at a quarter of the size)."""
    sm = m[::4, ::4]
    keep = np.zeros_like(sm)
    for comp in _components(sm):
        if len(comp) * 16 >= area:
            ys, xs = zip(*comp)
            keep[list(ys), list(xs)] = True
    return np.repeat(np.repeat(keep, 4, 0), 4, 1)[:m.shape[0], :m.shape[1]] & m


def svg_polylines(svg):
    """Every subpath of every <path d=…> of an SVG as a polyline (Béziers flattened)."""
    out = []
    for d in re.findall(r'<path[^>]*\sd="([^"]+)"', svg):
        toks = re.findall(r"[MLCZHVQ]|-?\d*\.?\d+(?:e-?\d+)?", d)
        i, pts, cur, start, cmd = 0, [], (0.0, 0.0), (0.0, 0.0), "M"

        def num():
            nonlocal i
            i += 1
            return float(toks[i - 1])
        while i < len(toks):
            if toks[i].isalpha():
                cmd = toks[i]
                i += 1
                if cmd == "Z":
                    if pts:
                        out.append(np.array(pts + [start]))
                    pts, cur = [], start
                    continue
            if cmd == "M":
                if len(pts) > 1:
                    out.append(np.array(pts))
                cur = start = (num(), num())
                pts, cmd = [cur], "L"
            elif cmd in "LHV":
                cur = (num(), num()) if cmd == "L" else ((num(), cur[1]) if cmd == "H" else (cur[0], num()))
                pts.append(cur)
            else:
                ctrl = [np.array(cur)] + [np.array([num(), num()]) for _ in range(3 if cmd == "C" else 2)]
                for u in np.linspace(0, 1, 9)[1:]:
                    q = ctrl
                    while len(q) > 1:                       # de Casteljau
                        q = [(1 - u) * p0 + u * p1 for p0, p1 in zip(q, q[1:])]
                    pts.append(tuple(q[0]))
                cur = tuple(ctrl[-1])
        if len(pts) > 1:
            out.append(np.array(pts))
    return out


def thin(m):
    """Zhang–Suen thinning of a mask to one-pixel lines."""
    ys, xs = np.nonzero(m)
    out = np.zeros(m.shape, bool)
    if not len(ys):
        return out
    y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    P = np.pad(m[y0:y1, x0:x1].astype(np.uint8), 1)
    sh = lambda dy, dx: np.roll(np.roll(P, dy, 0), dx, 1)
    while True:
        changed = False
        for step in (0, 1):
            p2, p3, p4, p5 = sh(1, 0), sh(1, -1), sh(0, -1), sh(-1, -1)
            p6, p7, p8, p9 = sh(-1, 0), sh(-1, 1), sh(0, 1), sh(1, 1)
            nb = [p2, p3, p4, p5, p6, p7, p8, p9]
            B = sum(nb)
            A = sum(((nb[k] == 0) & (nb[(k + 1) % 8] == 1)).astype(np.uint8) for k in range(8))
            c = ((p2 * p4 * p6 == 0) & (p4 * p6 * p8 == 0)) if step == 0 else ((p2 * p4 * p8 == 0) & (p2 * p6 * p8 == 0))
            rm = (P == 1) & (B >= 2) & (B <= 6) & (A == 1) & c
            if rm.any():
                P = P.copy()
                P[rm] = 0
                changed = True
        if not changed:
            break
    out[y0:y1, x0:x1] = P[1:-1, 1:-1].astype(bool)
    return out


def round_frames(sk, region, count, rmin, rmax):
    """Up to ``count`` circles through the line pixels in region (a Hough transform, refined by least squares),
    kept when at least half of each is drawn: (cx, cy, r)."""
    ys, xs = np.nonzero(sk & region)
    pts = np.c_[xs, ys].astype(float)
    th = np.linspace(0, 2 * np.pi, 120, endpoint=False)
    G = S // 3 + 1
    found = []
    for _ in range(count):
        best = None
        for r in range(int(rmin), int(rmax) + 1, 2):
            cx = (pts[:, :1] - r * np.cos(th)).ravel()
            cy = (pts[:, 1:] - r * np.sin(th)).ravel()
            ok = (cx >= 0) & (cx < S) & (cy >= 0) & (cy < S)
            votes = np.bincount((cy[ok] // 3).astype(int) * G + (cx[ok] // 3).astype(int), minlength=G * G)
            k = int(np.argmax(votes))
            if best is None or votes[k] / r > best[0]:
                best = (votes[k] / r, (k % G) * 3 + 1.5, (k // G) * 3 + 1.5, r)
        _, cx, cy, r = best
        q = pts[np.abs(np.hypot(pts[:, 0] - cx, pts[:, 1] - cy) - r) < 5]
        if len(q) < 10:
            break
        sol = np.linalg.lstsq(np.c_[2 * q, np.ones(len(q))], (q ** 2).sum(1), rcond=None)[0]
        cx, cy = sol[0], sol[1]
        r = float(np.sqrt(sol[2] + cx * cx + cy * cy))
        drawn = len(np.unique((np.arctan2(q[:, 1] - cy, q[:, 0] - cx) // (np.pi / 36)).astype(int))) / 72
        if drawn < 0.5:
            break
        found.append((float(cx), float(cy), r))
        pts = pts[np.abs(np.hypot(pts[:, 0] - cx, pts[:, 1] - cy) - r) > 6]
    if count == 2:                        # a pair of lenses: alike, side by side
        if len(found) < 2:
            return []
        (ax, ay, ar), (bx, by, br) = found
        if abs(ar - br) > 0.25 * max(ar, br) or abs(ay - by) > 0.6 * ar or not 1.6 * ar < abs(bx - ax) < 3.5 * ar:
            return []
    return found


def square(src, hint=None):
    """The square of the photo (a PIL image) that is looked in: the hint's box, if any, then its centred top square;
    returns it, where its corner lies in the photo (x, y) and a mask of it (True: marked as background by the hint's
    polygon), or None."""
    ox = oy = 0
    if hint and hint.get("box"):
        ox, oy, x1, y1 = [int(round(v)) for v in hint["box"]]
        src = src.crop((ox, oy, x1, y1))
    side = min(src.size)
    x_sq = (src.width - side) // 2
    sq = src.crop((x_sq, 0, x_sq + side, side))
    ox += x_sq
    marked = None
    if hint and hint.get("person"):
        m = Image.new("L", sq.size, 0)
        ImageDraw.Draw(m).polygon([(x - ox, y - oy) for x, y in hint["person"]], fill=255)
        marked = np.asarray(m) == 0
    return sq, (ox, oy), marked


def _resized(mask, size):
    return np.asarray(Image.fromarray(np.where(mask, 255, 0).astype(np.uint8)).resize(size, Image.BILINEAR)) > 127


def line_drawing(path, stages=None, hint=None):
    """The photo's lines: (silhouette pieces, circles, extra polylines, line-pixel mask, face), in a S x S frame.
    ``hint`` (optional): ``{"box": [x0, y0, x1, y1], "person": [[x, y], ...]}`` in the photo's pixels, the part of
    the photo to look in (its edges count as the picture's) and a polygon the person lies within (outside it is
    background). ``stages`` (a dict) gets the intermediate results: ``crop`` (x0, y0, x1, y1: the square around the
    person in the photo's pixels, which becomes the S x S frame), ``image`` (that square, upscaled), the background
    model, the maps of :func:`regions`, the line maps, the traced paths and the centre lines before and after their
    cleanup."""
    st = stages if stages is not None else {}
    src = Image.open(path).convert("RGB")
    sq, (x_sq, y_sq), marked = square(src, hint)
    side = sq.width
    m768 = _resized(marked, (768, 768)) if marked is not None else None
    bg = background_colours(sq.resize((768, 768), Image.LANCZOS), st)
    st["rim_boxes"] = [tuple(v * side / 768 + (x_sq if i % 2 == 0 else y_sq) for i, v in enumerate(b))
                       for b in st["rim_boxes"]]           # in the photo's pixels
    st["hint"] = hint
    _, p0 = regions(sq.resize((768, 768), Image.LANCZOS), 1.0, bg, marked=m768)
    ys, xs = np.nonzero(p0)
    if not len(ys):
        sys.exit("no person found in the photo (nothing stands out from the colours along its top and sides)")
    half = max(xs.max() - xs.min(), ys.max() - ys.min()) * 0.52
    cx, cy, f = (xs.min() + xs.max()) / 2, (ys.min() + ys.max()) / 2, side / 768
    box = [int(round(c * f)) for c in (cx - half, cy - half, cx + half, cy + half)]
    pad = max(0, -box[0], -box[1], box[2] - side, box[3] - side)    # beyond the photo: its edge, repeated
    padded = Image.fromarray(np.pad(np.asarray(sq), ((pad, pad), (pad, pad), (0, 0)), mode="edge"))
    im = padded.crop([c + pad for c in box]).resize((S, S), Image.LANCZOS)
    z = float(S / (2 * half))
    st.update(photo_size=src.size, crop=(box[0] + x_sq, box[1] + y_sq, box[2] + x_sq, box[3] + y_sq),
              image=np.asarray(im), z=z)
    mk = None
    if marked is not None:
        mp = np.pad(marked, pad, mode="edge")[box[1] + pad:box[3] + pad, box[0] + pad:box[2] + pad]
        mk = _resized(mp, (S, S))
        st["marked"] = mk
    skin, person = regions(im, z, bg, st, marked=mk)
    k = S / (box[2] - box[0])             # the part of the crop that is photo (not padding)
    inside = np.zeros((S, S), bool)
    inside[int(max(0, -box[1]) * k) + 2:int(S - max(0, box[3] - side) * k) - 2,
           int(max(0, -box[0]) * k) + 2:int(S - max(0, box[2] - side) * k) - 2] = True
    person &= inside

    L = im.convert("L")

    def dog(s1, s2):
        blur = lambda s: np.asarray(L.filter(ImageFilter.GaussianBlur(s * z)), float)
        return blur(s1) - blur(s2)
    face = shrink(soften(fill_holes(grow(shrink(skin, 5 * z), 35 * z)), 4 * z), 35 * z) & person
    face = grow(face, 16 * z) & inside
    rows = np.nonzero(person.any(1))[0]
    if len(rows):                         # fine lines only on the head (not the clothes' texture)
        face[int(rows[0] + 0.68 * (rows[-1] - rows[0])):] = False
    st.update(face=face, dog_body=dog(2.5, 6.0), dog_face=dog(1.0, 3.0))
    lines = ((dog(2.5, 6.0) < -DARK) & ~face) | ((dog(1.0, 3.0) < -FINE) & face)
    lines &= (shrink(person, 9 * z) | face) & shrink(inside, 9)
    # small windows around the strongest dark features on the skin (an eye and its brow, a nostril, the corners of
    # the mouth) get finer lines, traced and thinned with less smoothing
    core = shrink(fill_holes(grow(skin, 9 * z)), 9 * z) & shrink(skin | ~person, 3)
    spots = grow((dog(1.0, 3.0) < -18) & shrink(core, 5 * z), 20 * z) & core
    detail = (dog(1.0, 4.0) < -10) & spots & shrink(inside, 9)
    st.update(lines=lines, spots=spots, detail=detail, inside=inside)
    hair = head_skin = None
    if HAIRLINE or HAIR_QUIET > 0:
        hair, head_skin = hair_and_skin(im, z, person, face, st)

    s = Session()

    def trace(mask, preset, params):
        s.ex("file.new", name="trace", width=S, height=S, units="Points", backgroundContents="white")
        r = s.ex("file.place", name="mask.png", dataBase64=base64.b64encode(png(mask)).decode(), link=False)
        ids = r.get("ids") or [r.get("id")]
        s.ex("select.set", ids=ids)
        s.ex("object.setBounds", x=0, y=0, width=S, height=S, proportional=False, reference=0)
        s.ex("imageTrace.makeAndExpand", id=ids[0], preset=preset, params=params)
        return svg_polylines(base64.b64decode(s.call("app.export", {"format": "svg"})["dataBase64"]).decode())
    try:
        area = lambda p: abs(np.sum(p[:-1, 0] * p[1:, 1] - p[1:, 0] * p[:-1, 1]))
        outline = max(trace(person, "Silhouettes", {"noise": int(40 * z * z), "corners": 20, "paths": 70}), key=area)
        strokes = [trace(lines & ~spots, "Line Art", {"noise": int(16 * z * z), "corners": 20, "paths": 80})]
        fine = trace(detail, "Line Art", {"noise": int(4 * z * z), "corners": 20, "paths": 90}) if detail.any() else []
        skin_paths = (trace(head_skin, "Silhouettes", {"noise": int(40 * z * z), "corners": 20, "paths": 70})
                      if HAIRLINE and head_skin is not None and head_skin.any() else [])
    finally:
        s.close()
    # the outline without its stretches along the picture's edge
    keep = shrink(inside, 9)
    on = np.array([keep[min(S - 1, max(0, int(y))), min(S - 1, max(0, int(x)))] for x, y in outline])
    pieces, cur = [], []
    for p, ok in zip(outline, on):
        if ok:
            cur.append(p)
        elif cur:
            pieces.append(np.array(cur))
            cur = []
    if cur:
        pieces.append(np.array(cur))
    if len(pieces) > 1 and on[0] and on[-1]:
        pieces[0] = np.vstack([pieces.pop(), pieces[0]])
    pieces = [p for p in pieces if len(p) > 1]
    hairline = []
    if skin_paths:                        # the skin's boundary where it meets the hair, inside the person
        near = grow(hair, 8 * z) & shrink(person, 10 * z)
        for path in skin_paths:
            on = np.array([near[min(S - 1, max(0, int(y))), min(S - 1, max(0, int(x)))] for x, y in path])
            cur = []
            for p, ok in zip(path, on):
                if ok:
                    cur.append(p)
                elif cur:
                    hairline.append(np.array(cur))
                    cur = []
            if cur:
                hairline.append(np.array(cur))
        hairline = [p for p in hairline if np.hypot(*np.diff(p, axis=0).T).sum() > 40 * z]
        st["hairline"] = hairline
        pieces = pieces + hairline
    # traced strokes, filled back (even-odd) and thinned to centre lines
    def fill(traced):
        out = np.zeros((S, S), bool)
        for p in traced:
            t = Image.new("L", (S, S), 0)
            ImageDraw.Draw(t).polygon([tuple(q) for q in p], fill=255)
            out ^= np.asarray(t) > 0
        return out
    filled = (shrink(grow(fill(strokes[0]), 7), 7), shrink(grow(fill(fine), 5), 5))
    sk = thin(filled[0]) | thin(filled[1])
    st.update(outline=outline, strokes=strokes[0] + fine, filled=filled[0] | filled[1], skeleton=sk.copy())
    circles = round_frames(sk, face, 2, 0.05 * S, 0.11 * S)
    yy, xx = np.mgrid[0:S, 0:S]
    for cx, cy, r in circles:
        sk &= np.abs(np.hypot(xx - cx, yy - cy) - r) > 6
    band = Image.new("L", (S, S), 0)
    for p in pieces:
        ImageDraw.Draw(band).line([tuple(q) for q in p], fill=255, width=int(14 * z))
    sk &= np.asarray(band) == 0           # no second line along the outline
    if HAIR_QUIET > 0 and hair is not None:   # inside the hair only its long strands
        inner = shrink(hair & ~grow(head_skin, 10 * z), HAIR_QUIET * z) & sk
        for comp in _components(inner):
            if len(comp) < 45 * z:
                ys, xs = zip(*comp)
                sk[list(ys), list(xs)] = False
    extra = []
    if len(circles) == 2:                 # a bridge between two round frames, arching up
        (ax, ay, ar), (bx, by, br) = sorted(circles)
        u = np.array([bx - ax, by - ay]) / np.hypot(bx - ax, by - ay)
        p0, p1 = np.array([ax, ay]) + ar * u, np.array([bx, by]) - br * u
        mid = (p0 + p1) / 2 + np.array([u[1], -u[0]]) * 0.25 * np.hypot(*(p1 - p0))
        t = np.linspace(0, 1, 24)[:, None]
        extra.append((1 - t) ** 2 * p0 + 2 * (1 - t) * t * mid + t ** 2 * p1)
    print(f"line drawing: {len(strokes[0]) + len(fine)} traced strokes, {len(circles)} round frames, {int(sk.sum())} line pixels")
    st.update(pieces=pieces, circles=circles, extra=extra, lines_left=sk)
    return pieces, circles, extra, sk, face


# ================================================================ one closed walk over every line
def one_walk(pieces, circles, extra, sk, face, min_len=6.0, min_len_body=30.0, spur=14, jump=2.5, stages=None):
    """A closed walk over every line (a Chinese-postman tour): line pixels and traced curves form a graph, pieces
    are joined by their shortest links (a minimum spanning tree), and odd vertices are paired along the drawing
    (retraced ink) or, when much shorter, by a straight link; Hierholzer's algorithm walks it.
    ``stages`` (a dict) gets what was left out (``spurs``, ``short`` and ``far`` lines, as lists of segments), the
    ``lines`` kept (each a list of segments), the ``links`` and ``pairs`` added (segments) and, along the walk, the
    ``kind`` of each step (0 a line drawn the first time, 1 retraced, 2 a link)."""
    st = stages if stages is not None else {}

    def segments(nodes):
        nodes = set(nodes)
        return np.array([(pos[u], pos[v]) for u in nodes for v in adj[u] if u < v and v in nodes]).reshape(-1, 2, 2)
    pix = list(zip(*np.nonzero(sk)))
    idx = {p: i for i, p in enumerate(pix)}
    pos = {i: np.array([x, y], float) for (y, x), i in idx.items()}
    st.update(spurs=[], short=[], far=[])
    adj = defaultdict(dict)
    for (y, x), i in idx.items():
        adj[i]
        for dy, dx in ((0, 1), (1, 0)):
            j = idx.get((y + dy, x + dx))
            if j is not None:
                adj[i][j] = adj[j][i] = 1.0
        for dy, dx in ((1, 1), (1, -1)):
            j = idx.get((y + dy, x + dx))
            if j is not None and (y + dy, x) not in idx and (y, x + dx) not in idx:
                adj[i][j] = adj[j][i] = 2 ** 0.5
    for _ in range(2):                    # prune short spurs off junctions
        for leaf in [i for i in list(adj) if len(adj[i]) == 1]:
            if leaf not in adj:
                continue
            chain, prev, cur = [leaf], None, leaf
            while len(adj[cur]) <= 2 and len(chain) <= spur:
                nxt = [v for v in adj[cur] if v != prev]
                if not nxt:
                    break
                prev, cur = cur, nxt[0]
                chain.append(cur)
            if len(chain) <= spur and len(adj[cur]) > 2:
                st["spurs"].append(segments(chain))
                for v in chain[:-1]:
                    for u in list(adj[v]):
                        del adj[u][v]
                    del adj[v]
    seen, comps = set(), []
    for i in list(adj):
        if i in seen:
            continue
        stack, comp = [i], []
        seen.add(i)
        while stack:
            u = stack.pop()
            comp.append(u)
            for v in adj[u]:
                if v not in seen:
                    seen.add(v)
                    stack.append(v)
        on_face = any(face[pix[u][0], pix[u][1]] for u in comp)
        if sum(w for u in comp for w in adj[u].values()) / 2 >= (min_len if on_face else min_len_body):
            comps.append(comp)
        else:
            st["short"].append(segments(comp))
            for u in comp:
                del adj[u]
    for _ in range(6):                    # smooth the pixel steps along lines
        pos = {i: (0.5 * pos[i] + 0.25 * sum(pos[j] for j in adj[i])) if len(adj[i]) == 2 else pos[i] for i in adj}
    nid = max(idx.values(), default=-1) + 1
    th = np.linspace(0, 2 * np.pi, 400)
    curves = [(np.asarray(p, float), False) for p in pieces] + \
             [(np.c_[cx + r * np.cos(th), cy + r * np.sin(th)], True) for cx, cy, r in circles] + \
             [(np.asarray(p, float), False) for p in extra]
    for k, (pc, closed) in enumerate(curves):
        d = np.r_[0, np.cumsum(np.hypot(*np.diff(pc, axis=0).T))]
        t = np.linspace(0, d[-1], max(3, int(d[-1] / 1.5) + 2))
        q = np.c_[np.interp(t, d, pc[:, 0]), np.interp(t, d, pc[:, 1])]
        if closed:
            q = q[:-1]
        ids = list(range(nid, nid + len(q)))
        nid += len(q)
        for i, p in zip(ids, q):
            pos[i] = p
            adj[i]
        for a, b in zip(ids, ids[1:] + ids[:1] if closed else ids[1:]):
            adj[a][b] = adj[b][a] = float(np.hypot(*(pos[b] - pos[a])))
        comps.insert(k, ids)              # the outline first
    length = lambda c: sum(w for u in c for w in adj[u].values()) / 2
    xy = [np.array([pos[u] for u in c]) for c in comps]

    def gap(k):
        return min(np.hypot(xy[k][:, None, 0] - xy[j][None, :, 0], xy[k][:, None, 1] - xy[j][None, :, 1]).min()
                   for j in range(len(comps)) if j != k)
    # lines far from the rest for their size would need long links: leave them out
    keep = [k for k in range(len(comps)) if k < len(curves) or gap(k) <= max(14.0, 0.6 * length(comps[k]))]
    for k in set(range(len(comps))) - set(keep):
        st["far"].append(segments(comps[k]))
        for u in comps[k]:
            del adj[u]
    comps, xy = [comps[k] for k in keep], [xy[k] for k in keep]
    st.update(lines=[segments(c) for c in comps], curves=len(curves))
    links = set()
    # candidate links between two lines: their closest points, and the nearest point to each loose end; a link
    # that would cross other lines costs more (so lines join at their ends rather than across a feature)
    ink = np.zeros((S, S), bool)
    for c in xy:
        q = np.clip(np.round(c).astype(int), 0, S - 1)
        ink[q[:, 1], q[:, 0]] = True
    ink = grow(ink, 3)

    def crossings(p, q):
        n = max(2, int(np.hypot(*(q - p)) / 1.5))
        t = np.linspace(0, 1, n)[2:-2, None]
        if not len(t):
            return 0
        x = np.clip(np.round(p + (q - p) * t).astype(int), 0, S - 1)
        on = ink[x[:, 1], x[:, 0]]
        return int(np.sum(on[1:] & ~on[:-1]) + on[0])
    ends = [[k for k, u in enumerate(c) if len(adj[u]) == 1] for c in comps]
    cand = []
    for i in range(len(comps)):
        for j in range(i + 1, len(comps)):
            D = np.hypot(xy[i][:, None, 0] - xy[j][None, :, 0], xy[i][:, None, 1] - xy[j][None, :, 1])
            pairs = {np.unravel_index(np.argmin(D), D.shape)}
            pairs |= {(k, int(np.argmin(D[k]))) for k in ends[i]} | {(int(np.argmin(D[:, k])), k) for k in ends[j]}
            for a, b in pairs:
                d = D[a, b]
                cand.append((d * (1 + 2 * crossings(xy[i][a], xy[j][b])), d, comps[i][a], comps[j][b], i, j))
    parent = list(range(len(comps)))

    def root(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x
    for _, d, a, b, i, j in sorted(cand, key=lambda c: c[0]):
        if root(i) != root(j):
            parent[root(i)] = root(j)
            adj[a][b] = adj[b][a] = max(d, 1e-3)
            links.add(frozenset((a, b)))
    cost = lambda u, v: adj[u][v] * (jump if frozenset((u, v)) in links else 1.0)
    count = defaultdict(int)
    for u in adj:
        for v in adj[u]:
            if u < v:
                count[(u, v)] = 1
    deg = defaultdict(int)
    for u, v in count:
        deg[u] += 1
        deg[v] += 1
    odd = {u for u in deg if deg[u] % 2}
    pairs = set()
    st["odd"] = np.array([pos[u] for u in sorted(odd)]).reshape(-1, 2)

    def nearest(src):
        dist, prev, h = {src: 0.0}, {}, [(0.0, src)]
        while h:
            d, u = heapq.heappop(h)
            if d > dist[u]:
                continue
            if u in odd:
                path = [u]
                while path[-1] != src:
                    path.append(prev[path[-1]])
                return d, path[::-1]
            for v in adj[u]:
                nd = d + cost(u, v)
                if nd < dist.get(v, 1e18):
                    dist[v], prev[v] = nd, u
                    heapq.heappush(h, (nd, v))
    while odd:
        u = min(odd)
        odd.remove(u)
        found = nearest(u)
        O = sorted(odd)
        D = np.array([np.hypot(*(pos[o] - pos[u])) for o in O])
        k = int(np.argmin(D))
        if found is None or (jump * D[k] < found[0] and D[k] < 30 and not crossings(pos[u], pos[O[k]])):
            v = O[k]
            odd.remove(v)
            count[(min(u, v), max(u, v))] += 1
            if v not in adj[u]:
                pairs.add(frozenset((u, v)))
                adj[u][v] = adj[v][u] = D[k]
        else:
            path = found[1]
            odd.remove(path[-1])
            for a, b in zip(path, path[1:]):
                count[(min(a, b), max(a, b))] += 1
    G = defaultdict(lambda: defaultdict(int))
    for (u, v), c in count.items():
        G[u][v] += c
        G[v][u] += c
    stack, walk = [comps[0][0]], []
    while stack:
        u = stack[-1]
        if G[u]:
            v = next(iter(G[u]))
            for a, b in ((u, v), (v, u)):
                G[a][b] -= 1
                if not G[a][b]:
                    del G[a][b]
            stack.append(v)
        else:
            walk.append(stack.pop())
    W = np.array([pos[u] for u in walk])
    seen, kind = set(), []
    for a, b in zip(walk, walk[1:]):
        e = frozenset((a, b))
        kind.append(2 if e in links or e in pairs else (1 if e in seen else 0))
        seen.add(e)
    st.update(links=np.array([[pos[a], pos[b]] for a, b in map(tuple, links)]).reshape(-1, 2, 2),
              pairs=np.array([[pos[a], pos[b]] for a, b in map(tuple, pairs)]).reshape(-1, 2, 2),
              walk=W, kind=np.array(kind, np.int8))
    print(f"one walk: {len(comps)} lines, {len(links)} links, {len(W)} points, "
          f"{np.sum(np.hypot(*np.diff(W, axis=0).T)):.0f} px long")
    return W

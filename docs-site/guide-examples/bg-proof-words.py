import os
import tempfile

import numpy as np
from PIL import Image
from splinx import draw as sx
from splinx.anim import markers
from splinx.anim import persist as p
import splinx.math as sm

# A proof's beats hang on words of its narration. Rows on one time axis: frames of the proof, the narration's words
# (estimated), the reveal keys of each step, then the same lines as voiced at their own pace and the keys after it.
DIM, FAINT = "#62667E", "#C9CCDA"
BLUE, ORANGE, PLUM = "#3B5BDB", "#E8590C", "#7048E8"


class TimeRows:
    def __init__(self, x0, x1, t0, t1, gutter=None):
        self.x0, self.x1, self.t0, self.t1 = x0, x1, t0, t1
        self.gutter = gutter if gutter is not None else x0 - 14

    def x(self, t):
        return self.x0 + (np.asarray(t, float) - self.t0) / (self.t1 - self.t0) * (self.x1 - self.x0)

    def label(self, y, text, col=DIM):
        sx.text(text.upper(), self.gutter, y + 4, 9.5, col, anchor="right", weight="bold", tracking=1.1)

    def axis(self, y, ticks, fmt="{:g} s"):
        sx.line(self.x0, y, self.x1, y, stroke=FAINT, width=1)
        for t in ticks:
            sx.line(self.x(t), y, self.x(t), y + 4, stroke=FAINT, width=1)
            sx.text(fmt.format(t), float(self.x(t)), y + 17, 10, DIM, anchor="center")


# ---------------------------------------------------------------- the proof (Thales), recorded in a persistent scene
t = sm.math_theme()
frames_dir = tempfile.mkdtemp(prefix="bg-proof-")
with p.Scene("bg-proof-scene", 960, 540, fps=30) as sc:
    sx.background(t.bg)
    P = sx.Plot(440, 40, 480, 460, (-2.6, 2.6), (-2.49, 2.49))
    G = sm.Construction(P)
    O = G.point(0, 0, "O", offset=(-6, 22), col=t.lilac)
    circ = G.circle(O, 2.2, col=t.violet, w=2.4)
    A, B = G.on(circ, np.pi, "A", offset=(-24, 6)), G.on(circ, 0.0, "B", offset=(10, 6))
    X = G.on(circ, 2.05, "P", offset=(-8, -12), col="#FFFFFF")
    ab = G.segment(A, B, col=t.soft, w=2.0)
    pa, pb = G.segment(X, A, col=t.sky, w=2.8), G.segment(X, B, col=t.sky, w=2.8)
    op = G.segment(O, X, col=t.lilac, w=2.0, dash=[5, 4])
    radii = [G.equal_ticks(O, 1, B=q, col=t.lilac, w=2.0) for q in (A, X, B)]
    alpha = [G.angle(X, A, O, radius=0.42, col=t.sky), G.angle(O, X, A, radius=0.42, col=t.sky)]
    beta = [G.angle(O, B, X, radius=0.42, arcs=2, col=t.lilac), G.angle(B, X, O, radius=0.55, arcs=2, col=t.lilac)]
    right = G.angle(A, X, B, radius=0.3, col="#FFFFFF", right=True)
    pf = sm.Proof(sc, x=48, y=46, width=340, size=19)
    pf.given(r"$AB$ a diameter, $P$ on the circle.", show=[circ, ab, O, A, B, X],
             say="Take a circle with centre O, a diameter A B, and any point P on it.")
    pf.claim(r"$\angle APB = 90^\circ$.", show=[pa, pb], say="We claim that the angle A P B is a right angle.",
             at="claim")
    pf.construct(r"Join $O$ to $P$.", show=[op], say="Join the centre to P.", at="Join")
    pf.step(r"$OA = OP = OB$.", mark=radii, say="O A, O P and O B are all radii, so they are equal.", at="radii")
    pf.step(r"Base angles $\alpha$, $\beta$.", mark=alpha + beta,
            say="Both triangles are isosceles, so their base angles are equal.", at="isosceles")
    pf.step(r"$2\alpha + 2\beta = 180^\circ$.", highlight=[pa, pb, ab],
            say="The angles of the large triangle add up to a straight angle.", at="angles")
    pf.step(r"$\alpha + \beta = 90^\circ$.", mark=[right], say="So the angle at P is ninety degrees.", at="ninety")
    pf.qed()
    pf.finish(1.0)
    anchors = [(seg[5], seg[0], seg[1]) for segs in sc._segs.values() for seg in segs if seg[5] is not None]
    sc.commit()
    end = sc.t
    words = [m for m in markers.listing(words=True) if m.get("word")]
    line_ids = [ln["id"] for ln in sx.session().ex("narration.list")["lines"]]
    steps = [(w, n, at) for (w, n, at) in sorted({a for a, _, _ in anchors}, key=lambda a: a[2])]
    first = {}
    for m in words:
        first.setdefault(m["name"].lower(), m["t"])
    shots = [first["take"] + 3.0, first["claim"] + 2.0, first["radii"] + 2.0, first["isosceles"] + 2.4, end - 0.5]
    for k, tt in enumerate(shots):
        d = os.path.join(frames_dir, str(k))
        os.makedirs(d)
        sc.render_frames(d, start=tt, end=tt + 0.02, fps=30, scale=0.5)
    # the lines as voiced: each at its own pace (recorded lengths, in seconds)
    voiced_len = {lid: L for lid, L in zip(line_ids, [5.2, 3.4, 1.9, 4.6, 3.4, 4.4, 3.4])}
    markers.from_narration(voiced_len)
    voiced = [m for m in markers.listing(words=True) if m.get("word")]


def onset(word, n, ws):
    hits = [m["t"] for m in ws if m["name"].lower() == word.lower()]
    return hits[n - 1]


# the lines: words split by the narration's order (each line's words follow the one before)
line_words, k = [], 0
for text in ["Take a circle with centre O, a diameter A B, and any point P on it.",
             "We claim that the angle A P B is a right angle.", "Join the centre to P.",
             "O A, O P and O B are all radii, so they are equal.",
             "Both triangles are isosceles, so their base angles are equal.",
             "The angles of the large triangle add up to a straight angle.", "So the angle at P is ninety degrees."]:
    n = len(text.replace(",", "").replace(".", "").split())
    line_words.append((k, k + n))
    k += n

W, H = 1180, 560
T = TimeRows(150, 1130, 0, 37)
with sx.doc("bg-proof-words", W, H):
    fy, fw, fh = 10, 104, 100
    T.label(fy + fh / 2, "frames")
    for k, tt in enumerate(shots):
        f = sorted(os.listdir(os.path.join(frames_dir, str(k))))[0]
        im = Image.open(os.path.join(frames_dir, str(k), f)).convert("RGB")
        arr = np.asarray(im.crop((int(im.width * 0.44), 0, im.width, im.height)))   # the figure, not the column
        cx = float(T.x(tt))
        sx.image(arr, cx - fw / 2, fy, fw, fh, smooth=True)
        sx.rect(cx - fw / 2, fy, fw, fh, radius=3, fill=None, stroke=FAINT, width=0.8)
        sx.line(cx, fy + fh + 3, cx, fy + fh + 12, stroke=FAINT, width=1)

    def narration_row(y, ws, col):
        for a, b in line_words:
            x0, x1 = float(T.x(ws[a]["t"])), float(T.x(ws[b - 1]["t"])) + 6
            sx.rect(x0 - 2, y - 7, x1 - x0 + 4, 14, radius=7, fill="#EEEEF4", stroke=None)
            for m in ws[a:b]:
                xx = float(T.x(m["t"]))
                sx.line(xx, y - 4, xx, y + 4, stroke=DIM, width=0.8)
        for w, n, _ in steps:
            xx = float(T.x(onset(w, n, ws)))
            sx.line(xx, y - 9, xx, y + 9, stroke=col, width=2.2)
            sx.text(w, xx, y - 13, 9.5, col, anchor="center", weight="bold")

    def keys_row(y, shift):
        lanes = {}
        for (w, n, at), t0, t1 in anchors:
            d = shift(w, n) - at
            lane = len(lanes.setdefault((w, n), []))
            lanes[(w, n)].append(1)
            yy = y - 8 + (lane % 4) * 5
            sx.line(float(T.x(t0 + d)), yy, float(T.x(max(t1, t0 + 0.12) + d)), yy, stroke=BLUE, width=2.6, cap="round")

    y1 = fy + fh + 44
    T.label(y1, "words")
    narration_row(y1, words, ORANGE)
    y2 = y1 + 50
    T.label(y2, "keys")
    keys_row(y2, lambda w, n: onset(w, n, words))
    y3 = y2 + 64
    T.label(y3, "voiced")
    narration_row(y3, voiced, PLUM)
    y4 = y3 + 50
    T.label(y4, "keys")
    keys_row(y4, lambda w, n: onset(w, n, voiced))
    T.axis(y4 + 26, range(0, 37, 5))

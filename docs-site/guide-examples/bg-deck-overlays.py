from splinx import draw as sx

# A five-page deck in which frame 2 holds an animation of 100 frames with keyframes 10, 40 and 100 (one sx.slide
# each). Beamer writes one page per overlay; each animation page shows its keyframe, and going on to it plays the
# frames from the previous stop (frame 1 for the first).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
KEYS, N = [10, 40, 100], 100
AX0, AX1, AY = 150.0, 600.0, 150.0
X = lambda f: AX0 + (f - 1) / (N - 1) * (AX1 - AX0)

pages = [(1, None), (2, 0), (2, 1), (2, 2), (3, None)]   # (frame, overlay of the animation)
PW, PH, PG, PY = 88.0, 46.0, 12.0, 34.0
with sx.doc("bg-deck-overlays", 640, 250):
    x0 = 640 - 10 - (len(pages) * PW + (len(pages) - 1) * PG)
    sx.text("PDF pages", x0 - 10, PY + 28, 13, DIM, anchor="right")
    for i, (fr, ov) in enumerate(pages):
        x = x0 + i * (PW + PG)
        anim = ov is not None
        sx.rect(x, PY, PW, PH, fill="#EEF1FB" if anim else "#FFFFFF", stroke=BLUE if anim else DIM, width=1.0)
        sx.text(f"page {i + 1}", x + PW / 2, PY + 19, 13, INK, anchor="center")
        sx.text(f"frame {fr}" + (f" · {ov + 1}/3" if anim else ""), x + PW / 2, PY + 36, 12, DIM, anchor="center")
        if anim:
            sx.arrow((x + PW / 2, PY + PH + 2), (X(KEYS[ov]), AY - 10), col=BLUE, w=1.0)
    # The animation's frames, its stops and the stretch each page plays.
    sx.text("animation frames", AX0 - 14, AY + 5, 13, DIM, anchor="right")
    sx.line(AX0, AY, AX1, AY, stroke=DIM, width=1.0)
    prev = 1
    for j, k in enumerate(KEYS):
        sx.rect(X(prev), AY + 30, X(k) - X(prev), 10, fill="#FDF0E7", stroke=ORANGE, width=0.8)
        sx.text(f"page {j + 2} plays {prev}–{k}", X(prev) if j == 0 else (X(prev) + X(k)) / 2, AY + 60 + (20 if j == 0 else 0), 13, ORANGE, anchor="left" if j == 0 else "center")
        prev = k
    for f in [1] + KEYS:
        sx.circle(X(f), AY, 4, fill=BLUE if f in KEYS else DIM, stroke=None)
        sx.text(str(f), X(f), AY + 22, 13, INK, anchor="center")

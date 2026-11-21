from splinx import draw as sx

# The Timeline's time axis and snapping, with the strip's own rules: zoom by f about the pointer keeps the time under
# it in place (view kept inside the timeline, at least four frames across); a dragged time snaps to the nearest
# target within 7 pt on screen, else to the nearest frame (30 fps).
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#4757D6", "#C4701F"
D, FPS, W, X0 = 10.0, 30.0, 560.0, 150.0
STEPS = [0.05, 0.1, 0.2, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0]


def clamp_view(start, span):
    span = min(max(span, min(4 / FPS, D)), D)
    return min(max(start, 0.0), max(D - span, 0.0)), span


def zoom(view, f, tp):
    start, span = view
    frac = (tp - start) / span
    return clamp_view(tp - span / f * frac, span / f)


def snap(t, targets, reach):
    near = [g for g in targets if abs(g - t) <= reach]
    return (min(near, key=lambda g: abs(g - t)), True) if near else (round(t * FPS) / FPS, False)


def diamond(x, y, r, col):
    sx.poly([(x, y - r), (x + r, y), (x, y + r), (x - r, y)], closed=True, fill=col, stroke=None)


with sx.doc("bg-timeline-zoom", 760, 470):
    # ---- a: three zoom levels about the pointer ----
    sx.text("a", 20, 24, 14, INK, weight="bold")
    TP = 6.2
    KEYS = [1.0, 2.5, 4.0, 5.6, 6.0, 6.5, 7.2, 8.8]
    views = [(0.0, D)]
    for _ in range(2):
        views.append(zoom(views[-1], 3.0, TP))
    rows = []
    for i, (start, span) in enumerate(views):
        y = 50 + 72 * i
        X = lambda t, s=start, w=span: X0 + (t - s) / w * W
        rows.append((y, X, start, span))
        sx.rect(X0, y, W, 16, fill="#F2F3F8", stroke=None)
        major = next(s for s in STEPS if s * W / span >= 60)
        k = 0
        while k * major <= D + 1e-9:
            t = k * major
            if start - 1e-9 <= t <= start + span + 1e-9:
                sx.line(X(t), y + 10, X(t), y + 16, stroke=DIM, width=0.7)
                if X(t) < X0 + W - 26:
                    sx.text(f"{t:.{0 if major >= 1 else 1}f} s", X(t) + 3, y + 8, 8, DIM, valign="middle")
            k += 1
        for t in KEYS:
            if start <= t <= start + span:
                diamond(X(t), y - 9, 5, BLUE)
        f = round(D / span)
        sx.text(f"{f}×" if f > 1 else "whole", X0 - 16, y + 10, 11, INK, anchor="right", valign="middle")
        sx.text(f"{start:.2f}–{start + span:.2f} s", X0 - 16, y + 26, 9, DIM, anchor="right", valign="middle")
    # the same keys from one zoom to the next: they spread out from the pointer
    for (y0, X0f, s0, w0), (y1, X1f, s1, w1) in zip(rows, rows[1:]):
        for t in KEYS:
            if s1 <= t <= s1 + w1:
                sx.line(X0f(t), y0 + 18, X1f(t), y1 - 16, stroke=FAINT, width=0.8, dash=[2, 2])
    xp = rows[0][1](TP)
    # the pointer: between the rulers (not over their labels), and a mark on each ruler's foot
    for i, (y, *_r) in enumerate(rows):
        sx.line(xp, y + 17, xp, (rows[i + 1][0] - 1) if i + 1 < len(rows) else y + 30, stroke=ORANGE, width=1.2)
    sx.line(xp, 24, xp, rows[0][0] - 1, stroke=ORANGE, width=1.2)
    sx.text("pointer at 6.2 s: the same place at every zoom", xp + 6, 22, 9.5, ORANGE)

    # ---- b: the snapping reach, in seconds, shrinks as the view zooms in ----
    sx.text("b", 20, 268, 14, INK, weight="bold")
    S0, S1 = 1.8, 2.8
    Xb = lambda t: X0 + (t - S0) / (S1 - S0) * W
    TARGETS = [(2.0, "key"), (2.15, "key"), (2.3, "marker"), (2.6, "playhead")]
    DRAG = 2.24
    for i, f in enumerate((1, 8)):
        y = 300 + 78 * i
        reach = 7.0 * (D / f) / W
        sx.line(X0, y + 20, X0 + W, y + 20, stroke=FAINT, width=0.8)
        for g, kind in TARGETS:
            sx.rect(Xb(g - reach), y + 8, Xb(g + reach) - Xb(g - reach), 24, fill="#FDF0E7", stroke=None)
            col = ORANGE if kind == "marker" else (BLUE if kind == "key" else INK)
            if kind == "key":
                diamond(Xb(g), y + 20, 5, col)
            else:
                sx.line(Xb(g), y + 10, Xb(g), y + 30, stroke=col, width=1.4)
        to, hit = snap(DRAG, [g for g, _ in TARGETS], reach)
        sx.line(Xb(DRAG), y + 2, Xb(DRAG), y + 38, stroke=INK, width=0.9, dash=[3, 2])
        sx.dot(Xb(to), y + 44, 3, col=INK)
        sx.line(Xb(DRAG), y + 44, Xb(to), y + 44, stroke=INK, width=0.9)
        what = "snaps to the marker" if hit else "no target in reach: the nearest frame"
        sx.text(f"{to:.3f} s, {what}", Xb(max(DRAG, to)) + 10, y + 44, 9, INK, valign="middle")
        sx.text(f"{f}×" if f > 1 else "whole", X0 - 16, y + 16, 11, INK, anchor="right", valign="middle")
        sx.tex(rf"$r = {reach * 1000:.0f}$ ms", X0 - 16, y + 32, 9, DIM, anchor="right")
    for g, kind in TARGETS:
        sx.text(kind, Xb(g), 298, 9, DIM, anchor="center")
    sx.text(f"dragged to {DRAG:.2f} s", Xb(DRAG), 280, 9, INK, anchor="center")
    for t in (1.8, 2.0, 2.2, 2.4, 2.6, 2.8):
        sx.text(f"{t:.1f} s", Xb(t), 458, 9, DIM, anchor="center")

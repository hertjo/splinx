import numpy as np
from splinx import draw as sx

# Why the Navigator's zoom slider is logarithmic. The slider (crates/ui-egui/src/panels/navigator.rs) maps a
# position t in [0, 1] to z = 3.13 (64000 / 3.13)^t percent; the ticks are the preset zoom steps of Zoom In and
# Zoom Out (ZOOM_STOPS in crates/ui-egui/src/state.rs), each at the position zoom_to_slider gives it.
# (a) The real slider: every doubling of the zoom takes the same length of track, ln 2 / ln(64000 / 3.13) of it.
# (b) The same range mapped linearly, z = 3.13 + t (64000 - 3.13): everything up to 100 % is squeezed into the
#     first sliver of the track.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
LIGHT, RULE = "#EEF1FB", "#C9CEE0"
STOPS = [3.13, 4.17, 6.25, 8.33, 12.5, 16.67, 25.0, 33.33, 50.0, 66.67, 100.0, 150.0, 200.0, 300.0, 400.0, 600.0,
         800.0, 1200.0, 1600.0, 2400.0, 3200.0, 4800.0, 6400.0, 12800.0, 25600.0, 64000.0]
CHAIN = [3.13, 6.25, 12.5, 25.0, 50.0, 100.0, 200.0, 400.0, 800.0, 1600.0, 3200.0, 6400.0, 12800.0, 25600.0, 64000.0]
LO, HI = np.log(3.13), np.log(64000.0)


def zoom_to_slider(z):
    return (np.log(np.clip(z, 3.13, 64000.0)) - LO) / (HI - LO)


def linear(z):
    return (z - 3.13) / (64000.0 - 3.13)


def pct(z):
    s = f"{z:,.2f}".rstrip("0").rstrip(".").replace(",", " ")
    return f"{s} %"


X0, L = 40.0, 630.0
X = lambda t: X0 + L * t  # noqa: E731


def track(y):
    sx.rect(X0 - 3, y - 3, L + 6, 6, radius=3, fill=LIGHT, stroke=RULE, width=0.7)


with sx.doc("bg-navigator-zoom", 710, 340):
    # (a) logarithmic
    ya = 62.0
    track(ya)
    for z in STOPS:
        if z not in CHAIN:
            sx.line(X(zoom_to_slider(z)), ya - 9, X(zoom_to_slider(z)), ya - 3, stroke=DIM, width=0.8)
    for i, z in enumerate(CHAIN):
        x = X(zoom_to_slider(z))
        col = ORANGE if z == 100.0 else INK
        up = i % 2 == 0
        sx.line(x, ya - (13 if up else 3), x, ya + (3 if up else 13), stroke=col, width=1.1)
        sx.text(pct(z), x, ya - 18 if up else ya + 27, 11, col, anchor="center")
    # one bracket per step of the chain, each as long as the step's share of the track
    yb = ya + 44
    for a, b in zip(CHAIN, CHAIN[1:]):
        xa, xb = X(zoom_to_slider(a)) + 1.5, X(zoom_to_slider(b)) - 1.5
        sx.poly([(xa, yb - 4), (xa, yb), (xb, yb), (xb, yb - 4)], stroke=BLUE, width=0.9)
        r = b / a
        lab = r"$\times 2$" if abs(r - 2) < 0.01 else f"$\\times {r:g}$"
        sx.tex(lab, (xa + xb) / 2, yb + 15, 11, BLUE, anchor="center")
    step = L * np.log(2) / (HI - LO)
    sx.text(f"(a) logarithmic, as in the Navigator: each doubling takes {step:.1f} pt; 100 % at t = {zoom_to_slider(100.0):.3f}",
            X0 + L / 2, 152, 13, DIM, anchor="center")

    # (b) linear
    yc = 210.0
    track(yc)
    t100 = linear(100.0)
    for z in STOPS:
        x = X(linear(z))
        big = z in (6400.0, 12800.0, 25600.0, 64000.0)
        sx.line(x, yc - (13 if big else 9), x, yc - 3, stroke=INK if big else DIM, width=1.1 if big else 0.6)
        if big:
            sx.text(pct(z), x, yc - 18, 11, INK, anchor="center")
    sx.rect(X(0) - 0.4, yc - 3, max(L * t100, 0.8), 6, fill=ORANGE, stroke=None)
    # the start of the track enlarged, up to 1 600 %
    t1600 = linear(1600.0)
    yi, wi = yc + 58, 300.0
    k = wi / (L * t1600)
    XI = lambda t: X0 + wi * t / t1600  # noqa: E731
    sx.line(X0, yc + 6, X0, yi - 6, stroke=DIM, width=0.6, dash=[2, 2])
    sx.line(X(t1600), yc + 6, XI(t1600), yi - 6, stroke=DIM, width=0.6, dash=[2, 2])
    sx.rect(X0 - 3, yi - 3, wi + 6, 6, radius=3, fill=LIGHT, stroke=RULE, width=0.7)
    sx.rect(X0, yi - 3, XI(t100) - X0, 6, fill=ORANGE, stroke=None)
    for z in STOPS:
        if z <= 1600.0:
            x = XI(linear(z))
            big = z in (100.0, 400.0, 800.0, 1600.0)
            col = ORANGE if z == 100.0 else (INK if big else DIM)
            sx.line(x, yi + 3, x, yi + (13 if big else 9), stroke=col, width=1.1 if big else 0.6)
            if big:
                sx.text(pct(z), x, yi + 27, 11, col, anchor="center")
    n1600 = sum(1 for z in STOPS if z <= 1600.0)
    tx = X0 + wi + 34
    sx.text(f"the first {L * t1600:.1f} pt, enlarged {k:.0f} times,", tx, yi - 12, 11, DIM)
    sx.text(f"holds {n1600} of the {len(STOPS)} preset steps;", tx, yi + 4, 11, DIM)
    sx.text(f"3.13 % to 100 % fill {L * t100:.2f} pt", tx, yi + 20, 11, ORANGE)
    sx.text(f"(b) linear: 100 % at t = {t100:.4f}", X0 + L / 2, 330, 13, DIM, anchor="center")

import re

import numpy as np
from splinx import draw as sx

# One figure drawn twice from the same data: the Fourier partial sums of a square wave and the Gibbs overshoot that
# never goes away. Its labels are engine objects (text objects and live equations), as in a document made by hand.
# Above, the labels sit where a first draft puts them; View › Check Layout (sx.check_layout) runs on the page, and
# each issue it returns is outlined with its number and listed. Below, each fault is fixed as a person would fix it,
# and the check finds nothing; the small numbers say which issue each change fixed.
INK, DIM, ORANGE = "#16143C", "#6B6F86", "#E8590C"
RAMP = {1: "#AEB9F2", 3: "#7488E6", 10: "#3B5BDB"}
W, H = 660, 654
x = np.linspace(-np.pi, np.pi, 4001)


def S(N, x):
    """The N-th partial sum (N odd harmonics) of the square wave sign(sin x)."""
    k = 2 * np.arange(1, N + 1)[:, None] - 1
    return 4 / np.pi * (np.sin(k * np.asarray(x)[None]) / k).sum(0)


def peak(N):
    """The first maximum of S_N, at x close to pi / 2N, refined on a fine grid."""
    t = np.linspace(1e-6, np.pi / N, 2001)
    v = S(N, t)
    return t[v.argmax()], v.max()


Ns = np.arange(1, 201)
peaks = np.array([peak(n)[1] for n in Ns])
MARKS = [1, 2, 3, 5, 10, 20, 50, 100, 200]
SI = 2 * np.trapezoid(np.sinc(np.linspace(0, 1, 20001)), dx=1 / 20000)  # (2/pi) Si(pi) = 2 * int_0^1 sinc
xg, yg = peak(10)

with sx.doc("science-figures-check-before-after", W, H):
    s = sx.session()

    box = {}  # object id -> its bounds, for the outlines
    plain = {}  # object id -> its text as read, for the list
    PLAIN = {"square": "square wave", "formula": "S_N(x) = …", "gibbs": "Gibbs overshoot",
             "asym": "(2/π) Si(π) = %.4f" % SI, "ntitle": "N, log scale"}

    def made(cmd, **kw):
        s.flush()  # keep the drawing order: queued lines first
        r = s.ex(cmd, **kw)
        b = r.get("bounds") or s.ex("document.node", id=r["id"], summary=True)["bounds"]
        box[r["id"]] = (b["x"], b["y"], b["x"] + b["width"], b["y"] + b["height"])
        return r["id"]

    def eq(latex, x, y, size, col=INK, anchor="left"):
        return made("equation.create", latex=latex, x=float(x), y=float(y), size=size, color=col, anchor=anchor)

    def label(text, x, y, size, col=INK):
        return made("text.create", x=float(x), y=float(y), text=text, size=size, color=col)

    def figure(oy, draft):
        """The figure with its top at oy; draft: the first draft with its faults. Returns {object id: role} and
        where each role's fix sits (for the after panel's numbers)."""
        roles, spot = {}, {}
        a = sx.Plot(64, oy + 30, 318, 168, (-np.pi, np.pi), (-1.45, 1.45))
        b = sx.Plot(470, oy + 30, 160, 168, (0, np.log10(200)), (1.16, 1.29))
        a.frame(xt=[(-np.pi, r"$-\pi$"), (-np.pi / 2, r"$-\pi/2$"), (0, "$0$"), (np.pi / 2, r"$\pi/2$"),
                    (np.pi, r"$\pi$")], yt=[(-1, "$-1$"), (0, "$0$"), (1, "$1$")], grid="y", size=9)
        b.frame(xt=[(0, "$1$"), (1, "$10$"), (2, "$100$")], yt=[(v, f"${v:.2f}$") for v in (1.18, 1.22, 1.26)],
                grid="y", size=9)
        sq = np.sign(np.sin(x))
        a.line(x[x < 0], sq[x < 0], col=DIM, w=0.8, dash=[3, 2.5])
        a.line(x[x > 0], sq[x > 0], col=DIM, w=0.8, dash=[3, 2.5])
        for N, col in RAMP.items():
            a.line(x, S(N, x), col=col, w=1.3)
        # (b) the height of the first maximum against N: it tends to (2/pi) Si(pi), not to 1
        b.line([0, b.xb], [SI, SI], col=DIM, w=0.8, dash=[3, 2.5])
        b.line(np.log10(Ns), peaks, col=INK, w=0.9)
        b.dots(np.log10(MARKS), peaks[np.array(MARKS) - 1], r=1.6, col=INK)
        for N, col in RAMP.items():
            b.dots([np.log10(N)], [peak(N)[1]], r=3.0, col=col)
        # axis names and panel tags
        eq("$x$", a.x0 + a.w + 6, a.Y(-1.45) + 4, 11)
        eq("$S_N(x)$", a.x0 - 4, a.y0 - 9, 11)
        eq(r"$\max_x S_N$", b.x0 - 4, b.y0 - 9, 11)
        label("(a)", 8, a.y0 - 9, 11, DIM)
        label("(b)", b.x0 - 50, b.y0 - 9, 11, DIM)

        # the legend: the square wave and the three partial sums
        entries = [("square wave", DIM, [3, 2.5])] + [(f"$N = {N}$", c, None) for N, c in RAMP.items()]
        if draft:
            # lint-ok: before panel shows deliberate faults (legend over the curves, labels on lines and on each
            # other, a label past the edge, a tiny axis name), drawn for the check to find
            lx, ly = a.X(1.05), a.Y(1.2)
            for i, (t, c, d) in enumerate(entries[1:]):
                sx.line(lx, ly + 15 * i - 3.5, lx + 16, ly + 15 * i - 3.5, stroke=c, width=1.3)
                k = eq(t, lx + 21, ly + 15 * i, 10)
                roles[k], plain[k] = "legend", t.strip("$")
            roles[label("square wave", a.X(-2.3), a.Y(0.8), 10, DIM)] = "square"
            roles[eq(r"$\displaystyle S_N(x) = \frac{4}{\pi}\sum_{k=1}^{N}\frac{\sin(2k-1)x}{2k-1}$",
                     a.X(-3.0), a.Y(0.55), 11)] = "formula"
            gx, gy = a.X(0.3), a.Y(0.42)
            roles[label("Gibbs overshoot", gx, gy, 10)] = "gibbs"
            sx.arrow((gx + 8, gy - 10), (a.X(xg) + 2, a.Y(yg) + 4), col=INK, w=0.7, head=4)
            roles[eq(r"$\tfrac{2}{\pi}\,\mathrm{Si}(\pi) = %.4f$" % SI, b.X(b.xb) + 4, b.Y(SI) + 3.5, 10)] = "asym"
            roles[eq(r"$N$, log scale", b.x0 + b.w / 2, b.Y(1.16) + 31, 3.6, anchor="center")] = "ntitle"
        else:
            # a row above the plot, out of the data, with the square wave in it
            lx, ly = a.x0 + 70, a.y0 - 9
            for t, c, d in entries:
                sx.line(lx, ly - 3.5, lx + 16, ly - 3.5, stroke=c, width=0.8 if d else 1.3, dash=d)
                eq(t, lx + 21, ly, 10) if t.startswith("$") else label(t, lx + 21, ly, 10, DIM)
                lx += 21 + (62 if d else 44)
            spot["legend"] = (a.x0 + 65, ly - 3.5)
            spot["square"] = None  # the overlap is fixed by moving the formula
            # the formula in the empty lower right, where no curve goes
            f = eq(r"$\displaystyle S_N(x) = \frac{4}{\pi}\sum_{k=1}^{N}\frac{\sin(2k-1)x}{2k-1}$",
                   a.X(np.pi / 2), a.Y(-0.5), 11, anchor="center")
            spot["formula"] = (box[f][0] - 5, (box[f][1] + box[f][3]) / 2)
            # the annotation in the empty upper left, its arrow to the peak of N = 10
            pct = (SI - 1) / 2 * 100
            gx, gy = a.X(-0.32), a.Y(1.16)
            g = label("Gibbs overshoot,", gx - 86, gy - 6, 10)
            label(f"{pct:.0f} % of the jump", gx - 86, gy + 7, 10, DIM)
            sx.arrow((gx + 2, gy - 4), (a.X(xg) - 3, a.Y(yg) + 1), col=INK, w=0.7, head=4)
            spot["gibbs"] = (box[g][0] - 5, gy - 9.5)
            k = eq(r"$\tfrac{2}{\pi}\,\mathrm{Si}(\pi) = %.4f$" % SI, b.X(b.xb) - 2, b.Y(SI) + 14, 10, DIM, anchor="right")
            spot["asym"] = (box[k][0] - 5, (box[k][1] + box[k][3]) / 2)
            k = eq(r"$N$, log scale", b.x0 + b.w / 2, b.Y(1.16) + 28, 10, anchor="center")
            spot["ntitle"] = (box[k][0] - 5, (box[k][1] + box[k][3]) / 2)
        return roles, spot

    # the first draft, above, and the fixed figure, below
    roles, _ = figure(30, True)
    issues = sx.check_layout()
    assert {i["kind"] for i in issues} == {"overlap", "off-canvas", "crossed", "tiny"}, issues
    last = max(box)  # the newest object of the first draft
    _, spot = figure(392, False)
    assert all(max(i["ids"]) <= last for i in sx.check_layout()), "the fixed figure has issues"

    # each issue outlined, as the app outlines it, around the labels it names, with its number
    for n, issue in enumerate(issues, 1):
        named = [box[i] for i in issue["ids"] if i in roles]
        x0, y0 = min(b[0] for b in named) - 2.5, min(b[1] for b in named) - 2.5
        x1, y1 = min(max(b[2] for b in named) + 2.5, W - 0.6), max(b[3] for b in named) + 2.5
        sx.rect(x0, y0, x1 - x0, y1 - y0, fill=None, stroke=ORANGE, width=0.9, dash=[3, 2])
        if any(roles[i] == "legend" for i in issue["ids"] if i in roles):
            sx.text(str(n), x1 + 3, (y0 + y1) / 2 + 2.8, 8, ORANGE)  # stacked entries: beside, right
        else:
            sx.text(str(n), x0, y0 - 3, 8, ORANGE)
    # the list under the panel: the check's own messages, the labels' LaTeX shown as read
    y = 270
    for n, issue in enumerate(issues, 1):
        names = iter(plain.get(i) or PLAIN[roles[i]] for i in issue["ids"] if i in roles)
        msg = re.sub(r"'[^']*'", lambda m: f"'{next(names)}'", issue["message"])
        sx.text(str(n), 70, y, 9.5, ORANGE, anchor="right")
        sx.text(issue["kind"], 78, y, 9.5, INK)
        sx.text(msg, 142, y, 9.5, DIM)
        y += 13.5
    sx.text("0 issues", 78, H - 8, 9.5, INK)
    sx.text("before", 8, 18, 12, INK)
    sx.text("after", 8, 380, 12, INK)

    # in the fixed figure, each issue's number by the change that fixed it
    by_spot: dict = {}
    for n, issue in enumerate(issues, 1):
        for r in dict.fromkeys(roles[i] for i in issue["ids"] if i in roles):
            if spot[r]:
                by_spot.setdefault(spot[r], []).append(n)
    for (px, py), ns in by_spot.items():
        sx.text(", ".join(map(str, sorted(set(ns)))), px, py + 2.8, 8, ORANGE, anchor="right")

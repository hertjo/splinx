import numpy as np
from scipy import stats
from scipy.ndimage import gaussian_filter1d
from splinx import draw as sx

# Welch's degrees of freedom for two groups of eight against the ratio of their variances, on a log axis. It equals
# the pooled n1 + n2 - 2 = 14 only when the variances are equal and falls towards n - 1 = 7 as one group dominates.
# Right: the p values of the same t statistics read with 14 and with Welch's nu degrees of freedom.
# The dots are the two comparisons of the tutorial's panel (b), from the tutorial's own data (same seed and order as its script).
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"

rng = np.random.default_rng(11)
t = np.arange(0, 30.01, 0.25)
peaks = {}
for name, amp in [("Vehicle", 0.0), ("Agonist", 38.0), ("Agonist + antagonist", 15.0)]:
    F = []
    for cell in range(8):
        on = np.clip(t - 2, 0, None)
        clean = rng.lognormal(0, 0.25) * amp * (1 - np.exp(-on / 0.6)) * np.exp(-on / 12)
        F.append(clean + gaussian_filter1d(rng.normal(0, 4, t.size), 1.5))
    peaks[name] = np.array(F)[:, t > 2].max(1)


def welch(a, b):
    va, vb = a.var(ddof=1) / a.size, b.var(ddof=1) / b.size
    return (va + vb) ** 2 / (va ** 2 / (a.size - 1) + vb ** 2 / (b.size - 1))


n = 8
r = np.logspace(-2.5, 2.5, 400)             # s1^2 / s2^2
nu = (n - 1) * (1 + r) ** 2 / (1 + r ** 2)
PAIRS = [("Agonist", "Vehicle", "agonist vs vehicle"), ("Agonist", "Agonist + antagonist", "agonist vs both")]

with sx.doc("bg-welch-df", 660, 268):
    P = sx.Plot(40, 34, 330, 172, (-2.5, 2.5), (5.5, 15.5))
    P.frame(xt=[(v, f"$10^{{{v}}}$" if v not in (0, 1) else f"${10 ** v}$") for v in (-2, -1, 0, 1, 2)],
            yt=[(v, f"${v}$") for v in (7, 10, 14)], grid=False, size=12)
    sx.line(P.x0, P.Y(14), P.x0 + P.w, P.Y(14), stroke=DIM, width=1.0, dash=[3, 2])
    sx.line(P.x0, P.Y(7), P.x0 + P.w, P.Y(7), stroke=DIM, width=1.0, dash=[1, 2])
    P.line(np.log10(r), nu, col=BLUE, w=1.6)
    sx.tex(r"pooled, $n_1 + n_2 - 2$", P.x0 + P.w, P.Y(14) - 7, 12, DIM, anchor="right")
    sx.tex(r"$n - 1$", P.x0 + P.w, P.Y(7) + 17, 12, DIM, anchor="right")
    sx.tex(r"$\nu$", P.x0 + 8, P.y0 + 6, 14, INK)
    sx.tex(r"$s_1^2 / s_2^2$", P.x0 + P.w + 8, P.y0 + P.h + 5, 13, DIM)
    sx.text("(a) degrees of freedom", P.x0 + P.w / 2, 258, 13, DIM, anchor="center")
    res = []
    for k, (a, b, lab) in enumerate(PAIRS):
        ra = np.log10(peaks[a].var(ddof=1) / peaks[b].var(ddof=1))
        v = welch(peaks[a], peaks[b])
        P.dots([ra], [v], r=3.4, col=ORANGE)
        sx.tex(f"${v:.1f}$", P.X(ra) + (7 if k == 1 else -7), P.Y(v) - 9, 12, ORANGE,
               anchor="left" if k == 1 else "right")
        res.append((lab, stats.ttest_ind(peaks[a], peaks[b]).pvalue,
                    stats.ttest_ind(peaks[a], peaks[b], equal_var=False).pvalue))

    # (b): the same t statistic read against 14 and against Welch's nu: the p values of the two comparisons
    Q = sx.Plot(440, 34, 190, 172, (-8.5, -3.5), (-0.6, 1.5))
    sx.line(Q.x0, Q.y0 + Q.h, Q.x0 + Q.w, Q.y0 + Q.h, stroke=INK, width=0.6)
    for v in (-8, -7, -6, -5, -4):
        sx.line(Q.X(v), Q.y0 + Q.h, Q.X(v), Q.y0 + Q.h + 4, stroke=INK, width=0.6)
        if v % 2 == 0:
            sx.tex(f"$10^{{{v}}}$", Q.X(v), Q.y0 + Q.h + 18, 12, DIM, anchor="center")
    for k, (lab, pp, pw) in enumerate(res):
        y = 1 - k
        sx.line(Q.X(np.log10(pp)), Q.Y(y), Q.X(np.log10(pw)), Q.Y(y), stroke=FAINT, width=1.2)
        sx.circle(Q.X(np.log10(pp)), Q.Y(y), 3.4, fill="#FFFFFF", stroke=DIM, width=1.2)
        Q.dots([np.log10(pw)], [y], r=3.4, col=ORANGE)
        sx.text(lab, Q.x0 + 4, Q.Y(y) - 16, 12, INK)
    sx.circle(Q.x0 + 8, 16, 3.4, fill="#FFFFFF", stroke=DIM, width=1.2)
    sx.text("pooled", Q.x0 + 16, 16, 12, DIM, valign="middle")
    sx.dot(Q.x0 + 80, 16, 3.4, col=ORANGE)
    sx.text("Welch", Q.x0 + 88, 16, 12, ORANGE, valign="middle")
    sx.tex(r"$p$", Q.x0 + Q.w + 8, Q.y0 + Q.h + 5, 13, DIM)
    sx.text("(b) two-sided p values", Q.x0 + Q.w / 2, 258, 13, DIM, anchor="center")

import numpy as np
from splinx import draw as sx
from splinx.anim import labels as L

# Three places over eight moments, the cost of each in its circle (0 clear, more as it gets crowded). Taking the
# cheapest place in every moment on its own (blue rings) hops from A to B and back for a one-moment dip. The best
# path through the whole trellis (orange), with a cost S = 3 for each change of place, stays at A through the dip
# and moves to C once, when staying would cost more than moving. Under each node: its best total so far, D.
U = np.array([[0, 1, 2], [0, 1, 2], [2, 0, 2], [0, 1, 2], [0, 2, 1], [4, 3, 0], [5, 3, 0], [5, 2, 0]], float)
S = 3.0
path, total = L._viterbi(U, switch=S, hide=99.0, show_cost=99.0)
greedy = U.argmin(1)
# the best totals so far, for the labels under each node
D = np.zeros_like(U)
D[0] = U[0]
for t in range(1, len(U)):
    D[t] = U[t] + np.minimum(D[t - 1], D[t - 1].min() + S)

T, P = U.shape
X0, Y0, DX, DY, R = 92, 58, 62, 78, 15
INK, MUTED, ORANGE, BLUE = "#1E1B18", "#7D746A", "#C8643F", "#2F7FD0"
xy = lambda t, s: (X0 + t * DX, Y0 + s * DY)      # noqa: E731
with sx.doc("bg-callout-viterbi", X0 + (T - 1) * DX + 70, Y0 + (P - 1) * DY + 92):
    for t in range(1, T):                        # every transition, faint
        for a in range(P):
            for b in range(P):
                (x1, y1), (x2, y2) = xy(t - 1, a), xy(t, b)
                sx.line(x1 + R, y1, x2 - R, y2, stroke="#E0D8CB", width=0.7)
    for t in range(1, T):                        # the best path
        (x1, y1), (x2, y2) = xy(t - 1, path[t - 1]), xy(t, path[t])
        sx.line(x1 + R, y1, x2 - R, y2, stroke=ORANGE, width=3)
        if path[t] != path[t - 1]:
            ym = Y0 + 0.5 * DY                       # half way down to the next row: clear of the nodes
            xm = x1 + (x2 - x1) * (ym - y1) / (y2 - y1)
            sx.text(f"change: S = {S:g}", xm - 12, ym, 9.5, ORANGE, anchor="right", valign="middle", weight="semibold",
                    bg="#FFFFFF")
    for t in range(T):
        for s in range(P):
            x, y = xy(t, s)
            on = path[t] == s
            v = min(1.0, U[t, s] / 5)
            g = int(round(250 - 90 * v))
            sx.circle(x, y, R, fill=f"#{g:02X}{int(g * 0.95):02X}{int(g * 0.88):02X}", stroke=ORANGE if on else "#CFC6B8",
                      width=2.4 if on else 0.9)
            if greedy[t] == s:
                sx.circle(x, y, R + 4, fill=None, stroke=BLUE, width=1.4, dash=[3, 2])
            sx.text(f"{U[t, s]:g}", x, y, 11, INK, anchor="center", valign="middle", weight="semibold" if on else "regular")
            sx.text(f"D {D[t, s]:g}", x, y + R + 10, 8, MUTED, anchor="center", valign="middle")
    for s, name in enumerate("ABC"):
        sx.text(f"place {name}", X0 - R - 12, Y0 + s * DY, 10, INK, anchor="right", valign="middle")
    for t in range(T):
        sx.text(f"{t + 1}", X0 + t * DX, Y0 - R - 14, 9, MUTED, anchor="center", valign="middle")
    sx.text("moment", X0 - R - 12, Y0 - R - 14, 9, MUTED, anchor="right", valign="middle")
    ly = Y0 + (P - 1) * DY + 56
    sx.line(X0 - 10, ly, X0 + 12, ly, stroke=ORANGE, width=3)
    sx.text(f"best path, total {total:g}", X0 + 18, ly, 9.5, INK, valign="middle")
    gt = U[np.arange(T), greedy].sum() + S * np.sum(greedy[1:] != greedy[:-1])
    sx.circle(X0 + 200, ly, 7, fill=None, stroke=BLUE, width=1.4, dash=[3, 2])
    sx.text(f"cheapest in each moment, total {gt:g} with its changes", X0 + 212, ly, 9.5, INK, valign="middle")

import math
from splinx import draw as sx

# Six calls to the desktop app: separately (top), each waiting for the next frame's turn at the request queue,
# and as one batch (bottom), run back to back in one frame. Simulated with the app's rule: at the start of each
# frame it runs every request waiting, replying to each at once. Frame time 16.7 ms; a call costs c = 1.2 ms here
# (drawn larger than a typical call so it can be seen); the client sends its next request 0.4 ms after a reply.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
D, C, RT, N = 1000 / 60, 1.2, 0.4, 6
X0, U = 150, 4.0   # page x of t = 0, pt per ms
TMAX = 115

def X(t):
    return X0 + U * t

def sim_separate():
    t, out = 2.0, []
    for _ in range(N):
        f = math.ceil(t / D) * D
        out.append((t, f))
        t = f + C + RT
    return out

with sx.doc("bg-batch-timeline", 680, 182):
    for k in range(int(TMAX / D) + 1):
        x = X(k * D)
        sx.line(x, 36, x, 119, stroke="#C9CCDA", width=0.8, dash=[2, 3])
    # separate
    y = 50
    sx.text("six requests", X0 - 14, y, 13, INK, anchor="right", valign="middle")
    for i, (sent, ran) in enumerate(sim_separate()):
        sx.line(X(sent), y, X(ran), y, stroke=DIM, width=1.0, dash=[2, 2])
        sx.dot(X(sent), y, 2.4, col=DIM)
        sx.rect(X(ran), y - 8, U * C, 16, fill=BLUE, stroke=None)
    t_sep = sim_separate()[-1][1] + C
    # batch
    y = 105
    sx.text("one batch", X0 - 14, y, 13, INK, anchor="right", valign="middle")
    sx.line(X(2), y, X(D), y, stroke=DIM, width=1.0, dash=[2, 2])
    sx.dot(X(2), y, 2.4, col=DIM)
    for i in range(N):
        sx.rect(X(D + i * C), y - 8, U * C - 0.6, 16, fill=ORANGE, stroke=None)
    t_bat = D + N * C
    # axis
    sx.line(X(0), 152, X(TMAX), 152, stroke=INK, width=0.9)
    for ms in (0, 25, 50, 75, 100):
        sx.line(X(ms), 152, X(ms), 156, stroke=INK, width=0.9)
        sx.text(str(ms), X(ms), 170, 13, DIM, anchor="center")
    sx.text("ms", X(TMAX) + 8, 156, 13, DIM, valign="middle")
    sx.text(f"last reply at {t_sep:.0f} ms", X(t_sep) + U * C, 50 - 22, 13, BLUE, anchor="right")
    sx.text(f"all replies at {t_bat:.0f} ms", X(D), 105 + 34, 13, ORANGE)
    sx.text("frame starts (dotted)", X0 - 14, 78, 13, DIM, anchor="right", valign="middle")

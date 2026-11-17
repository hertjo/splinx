from splinx import draw as sx
# lint-ok: the hold label sits on the hold band on purpose

# How the app reads the playback position, and how that becomes the frame on the canvas. The numbers are the app's:
# 48 kHz output, blocks of 512 samples, an output latency of 10 ms; frames at 10 fps in panel b so the steps read.
INK, DIM, FAINT, BLUE, AMBER = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#C4701F"
FS, BLOCK, LAT = 48_000, 512, 0.010
B = BLOCK / FS                                  # one block: 10.67 ms

with sx.doc("bg-audio-clock", 760, 600):
    # ---- a: wall-clock time, blocks as written and as heard ----
    sx.text("a", 20, 24, 14, INK, weight="bold")
    X0, U = 200, 8500                           # x of 0 ms, pt per second (0 to 60 ms)
    X = lambda s: X0 + U * s
    ROW_W, ROW_H = 48, 118                      # y of the written and heard rows
    sx.text("written by the audio thread", X0 - 12, ROW_W + 10, 11, BLUE, anchor="right", valign="middle")
    sx.text("heard at the speakers", X0 - 12, ROW_H + 10, 11, AMBER, anchor="right", valign="middle")
    for k in range(5):
        s = k * B
        sx.rect(X(s), ROW_W, U * B - 2, 20, fill="#EEF1FB", stroke=BLUE, width=0.7)
        sx.text(f"{k * BLOCK}", X(s) + 6, ROW_W + 14, 9, BLUE)
        sx.rect(X(s + LAT), ROW_H, U * B - 2, 20, fill="#FDF0E7", stroke=AMBER, width=0.7)
    # the same block, written then heard ℓ later
    k3 = 3 * B
    sx.line(X(k3), ROW_W + 20, X(k3), ROW_H - 6, stroke=DIM, width=0.8, dash=[2, 2])
    sx.line(X(k3 + LAT), ROW_W + 20, X(k3 + LAT), ROW_H - 6, stroke=DIM, width=0.8, dash=[2, 2])
    sx.line(X(k3), ROW_H - 6, X(k3 + LAT), ROW_H - 6, stroke=AMBER, width=1.0)
    sx.tex(r"latency $\ell = 10$ ms", X(k3 + LAT / 2), ROW_H - 12, 10, AMBER, anchor="center")
    # the moment the position is read, inside the block starting at sample 2048
    now = 4 * B + 0.0062
    blk = 4 * B
    sx.line(X(now), ROW_W - 14, X(now), ROW_H + 26, stroke=INK, width=1.1, dash=[3, 2])
    sx.tex(r"$t_\mathrm{now}$", X(now), ROW_W - 20, 11, INK, anchor="center")
    sx.line(X(blk), ROW_W + 30, X(now), ROW_W + 30, stroke=BLUE, width=1.0)
    for x in (X(blk), X(now)):
        sx.line(x, ROW_W + 26, x, ROW_W + 34, stroke=BLUE, width=1.0)
    sx.tex(r"$t_\mathrm{now} - t_\mathrm{block}$", X(now) + 8, ROW_W + 34, 10, BLUE)
    sx.dot(X(now), ROW_H + 10, 3, col=AMBER)
    sx.tex(r"$\tau$, the position heard now", X(now) + 8, ROW_H + 40, 10, AMBER)
    # time axis
    AX = 178
    sx.line(X(0), AX, X(0.060), AX, stroke=FAINT, width=0.8)
    for ms in range(0, 61, 10):
        sx.line(X(ms / 1000), AX - 3, X(ms / 1000), AX + 3, stroke=FAINT, width=0.8)
        sx.text(f"{ms} ms", X(ms / 1000), AX + 15, 9, DIM, anchor="center")
    sx.text("block numbers: the first sample of each block", X0, AX + 34, 9, DIM)
    sx.tex(r"$\tau = \dfrac{p_\mathrm{block} + (t_\mathrm{now} - t_\mathrm{block})\, f_s - \ell f_s}{f_s}$", 380, 250, 12, INK, anchor="center")

    # ---- b: output time τ to animation time t to frame k ----
    sx.text("b", 20, 300, 14, INK, weight="bold")
    GX, GY, GW, GH = 90, 560, 600, 220
    T, hold_at, held, fps = 2.0, 0.9, 0.5, 10
    ox = lambda tau: GX + GW * tau / (T + held)
    oy = lambda t: GY - GH * t / T
    def anim(tau):
        return tau if tau < hold_at else (hold_at if tau < hold_at + held else tau - held)
    sx.rect(ox(hold_at), GY - GH, ox(hold_at + held) - ox(hold_at), GH, fill="#F2F3F8", stroke=None)
    sx.text("hold: the segment's last frame stays", ox(hold_at + held / 2), GY - GH + 14, 10, DIM, anchor="center")
    sx.line(GX, GY, GX + GW, GY, stroke=INK, width=0.9)
    sx.line(GX, GY, GX, GY - GH, stroke=INK, width=0.9)
    for s in [0, 0.5, 1.0, 1.5, 2.0, 2.5]:
        sx.line(ox(s), GY, ox(s), GY + 4, stroke=INK, width=0.8)
        sx.text(f"{s:g} s", ox(s), GY + 16, 9, DIM, anchor="center")
    for s in [0, 0.5, 1.0, 1.5, 2.0]:
        sx.line(GX - 4, oy(s), GX, oy(s), stroke=INK, width=0.8)
        sx.text(f"{s:g} s", GX - 8, oy(s), 9, DIM, anchor="right", valign="middle")
    sx.tex(r"output time $\tau$", GX + GW, GY + 32, 11, INK, anchor="right")
    sx.tex(r"animation time $t$", GX, GY - GH - 12, 11, INK)
    # the frame shown: a staircase under the line
    prev = None
    for s in range(0, int((T + held) * 400) + 1):
        tau = s / 400
        y = oy(int(anim(tau) * fps + 1e-6) / fps)
        if prev is None:
            prev = (ox(tau), y)
        elif abs(prev[1] - y) > 0.01:
            sx.line(prev[0], prev[1], ox(tau), prev[1], stroke=AMBER, width=1.1)
            sx.line(ox(tau), prev[1], ox(tau), y, stroke=AMBER, width=1.1)
            prev = (ox(tau), y)
    sx.line(prev[0], prev[1], ox(T + held), prev[1], stroke=AMBER, width=1.1)
    pts = [(ox(s / 100), oy(anim(s / 100))) for s in range(0, int((T + held) * 100) + 1)]
    sx.polyline(pts, stroke=BLUE, width=1.6)
    sx.tex(r"$t = \operatorname{anim}(\tau)$", ox(0.42), oy(0.62), 11, BLUE, anchor="right")
    sx.tex(r"frame shown, $k = \lfloor t \cdot \mathrm{fps} \rfloor$", ox(1.98), oy(1.12), 11, AMBER)

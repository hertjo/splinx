from splinx import draw as sx
from splinx.client import Session

# loop() after keys at 0, 1 and 1.5 s, each mode evaluated by the engine (anim.valueAt) up to 6 s
INK, DIM, BLUE = "#16143C", "#6B6F86", "#3B5BDB"
KEYS = [(0.0, 0.0, "smooth"), (1.0, 60.0, "linear"), (1.5, 40.0, "linear")]
MODES = ["cycle", "pingpong", "offset", "continue"]
T1, N = 6.0, 360


def samples(mode):
    s = Session()
    try:
        s.ex("file.new", width=100, height=100)
        dot = s.ex("shape.ellipse", x=0, y=0, width=10, height=10)["id"]
        for t, v, e in KEYS:
            s.ex("anim.setKey", ids=[dot], prop="x", t=t, value=v, ease=e)
        s.ex("anim.settings", duration=T1)
        s.ex("anim.setExpression", ids=[dot], prop="x", expr=f"loop('{mode}')")
        return [(k * T1 / N, s.ex("anim.valueAt", id=dot, prop="x", t=k * T1 / N)) for k in range(N + 1)]
    finally:
        s.close()


W, H, UX = 300, 120, 46
with sx.doc("bg-expr-loop", 720, 360):
    for i, mode in enumerate(MODES):
        ox, oy = 60 + 350 * (i % 2), 44 + 172 * (i // 2)
        pts = samples(mode)
        lo, hi = min(min(v for _, v in pts), 0.0), max(v for _, v in pts)
        Y = lambda v: oy + H - (v - lo) / (hi - lo) * H
        X = lambda t: ox + UX * t
        base = Y(0.0)
        sx.line(X(0), oy + H, X(T1), oy + H, stroke=INK, width=0.8)
        sx.line(X(1.5), oy - 4, X(1.5), oy + H, stroke="#D9D7E2", width=0.8, dash=[2, 2])
        sx.poly([(X(t), Y(v)) for t, v in pts if t <= 1.5], stroke=INK, width=1.6)
        sx.poly([(X(t), Y(v)) for t, v in pts if t >= 1.5], stroke=BLUE, width=1.6)
        for t, v, _ in KEYS:
            sx.poly([(X(t), Y(v) - 4.5), (X(t) + 4.5, Y(v)), (X(t), Y(v) + 4.5), (X(t) - 4.5, Y(v))], closed=True,
                    fill=INK, stroke="#FFFFFF", width=1)
        sx.text(f"({'abcd'[i]}) {mode}", ox - 40, oy - 22, 12, INK)
        for s_ in (0, 2, 4, 6):
            sx.text(f"{s_} s", X(s_), oy + H + 15, 10, DIM, anchor="center")

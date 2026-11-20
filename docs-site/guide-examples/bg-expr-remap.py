from splinx import draw as sx
from splinx.client import Session

# linear, ease, easeIn and easeOut remaps evaluated by the engine (anim.valueAt of an expression on t), then their
# speed as a finite difference of the same samples
INK, DIM, BLUE, ORANGE, GREEN = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#2F9E44"
FNS = [("linear", INK, None), ("ease", BLUE, None), ("easeIn", ORANGE, [5, 3]), ("easeOut", GREEN, [1.5, 2.5])]
N = 200

s = Session()
try:
    s.ex("file.new", width=100, height=100)
    curves = {}
    for name, _, _ in FNS:
        dot = s.ex("shape.ellipse", x=0, y=0, width=10, height=10)["id"]
        s.ex("anim.setExpression", ids=[dot], prop="x", expr=f"{name}(t, 0, 1, 0, 1)")
        pend = [s.queue("anim.valueAt", id=dot, prop="x", t=k / N) for k in range(N + 1)]
        s.flush()
        curves[name] = [p.result for p in pend]
finally:
    s.close()

speed = {n: [(v[min(k + 1, N)] - v[max(k - 1, 0)]) * N / (min(k + 1, N) - max(k - 1, 0)) for k in range(N + 1)] for n, v in curves.items()}
assert abs(max(speed["ease"]) - 1.5) < 0.01


def panel(ox, oy, w, h, ys, top, label, tag, ticks):
    X = lambda u: ox + w * u
    Y = lambda v: oy + h - h * v / top
    sx.line(ox, oy + h, ox + w, oy + h, stroke=INK, width=0.9)
    sx.line(ox, oy + h, ox, oy - 6, stroke=INK, width=0.9)
    for v in ticks:
        sx.line(ox - 4, Y(v), ox, Y(v), stroke=INK, width=0.9)
        sx.text(f"{v:g}", ox - 8, Y(v), 11, DIM, anchor="right", valign="middle")
    for u in (0, 0.5, 1):
        sx.line(X(u), oy + h, X(u), oy + h + 4, stroke=INK, width=0.9)
        sx.text(f"{u:g}", X(u), oy + h + 18, 11, DIM, anchor="center")
    for name, col, dash in FNS:
        sx.poly([(X(k / N), Y(v)) for k, v in enumerate(ys[name])], stroke=col, width=1.7, dash=dash)
    sx.text(tag, ox - 30, oy - 18, 13, INK)
    sx.text(label, ox, oy - 18, 12, DIM)
    sx.text("u", ox + w + 10, oy + h, 12, DIM, valign="middle")


with sx.doc("bg-expr-remap", 700, 300):
    panel(70, 50, 230, 190, curves, 1.0, "progress f(u)", "(a)", (0, 0.5, 1))
    panel(420, 50, 230, 190, speed, 1.5, "speed f′(u)", "(b)", (0, 0.5, 1, 1.5))
    for i, (name, col, dash) in enumerate(FNS):
        x = 150 + 120 * i
        sx.line(x, 288, x + 26, 288, stroke=col, width=1.7, dash=dash)
        sx.text(name, x + 32, 288, 12, INK, valign="middle")

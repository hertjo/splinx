from splinx import draw as sx
from splinx.client import Session

# Four arms, each a null object parented to the one before, turning at f_k - f_(k-1) turns per period so that arm k
# points at f_k turns: the tip traces sum_k r_k e^(i f_k 2π t / T) (f = 1, -3, 5, -7; r = R / |f|), a sum of rotating
# vectors as in a Fourier series. The engine evaluates every position through the parent chain.
INK, DIM, BLUE, ORANGE, PALE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#D9D7E2"
F = [1, -3, 5, -7]
R, T, C = 70.0, 4.0, (0.0, 0.0)

s = Session()
try:
    s.ex("file.new", width=400, height=400)
    pts = [(200.0, 200.0)]
    for f in F:
        x, y = pts[-1]
        pts.append((x + R / abs(f), y))
    nulls, prev = [], None
    for k, f in enumerate(F):
        n = s.ex("anim.null", x=pts[k][0], y=pts[k][1])["id"]
        rate = f - (F[k - 1] if k else 0)
        s.ex("anim.setExpression", ids=[n], prop="rotation", expr=f"360 * {rate} * t / {T}")
        if prev is not None:
            s.ex("anim.parent", ids=[n], parent=prev)
        nulls.append(n)
        prev = n
    tip = s.ex("shape.ellipse", x=pts[-1][0] - 3, y=pts[-1][1] - 3, width=6, height=6)["id"]
    s.ex("anim.parent", ids=[tip], parent=prev)
    s.ex("anim.settings", duration=T)
    centre = lambda i, t: tuple(s.ex("anim.boundsAt", id=i, t=t)["center"])
    trace = [centre(tip, T * k / 480) for k in range(481)]
    t0 = 0.6
    arms = [centre(n, t0) for n in nulls] + [centre(tip, t0)]
finally:
    s.close()

with sx.doc("bg-parent-epicycles", 700, 300):
    # (a) the rig at one moment: the arms (null to null) and their circles
    sx.text("(a)", 20, 24, 13, INK)
    ox, oy = 170 - 200, 150 - 200
    P = lambda p: (p[0] + ox, p[1] + oy)
    for k in range(len(F)):
        c = P(arms[k])
        sx.circle(*c, R / abs(F[k]), fill=None, stroke=PALE, width=0.8)
        sx.line(*c, *P(arms[k + 1]), stroke=INK, width=1.4)
        sx.circle(*c, 2.6, fill=INK, stroke=None)
    sx.poly([P(p) for p in trace], stroke=BLUE, width=1, opacity=35)
    sx.circle(*P(arms[-1]), 4, fill=ORANGE, stroke=None)
    # (b) the whole trace
    sx.text("(b)", 380, 24, 13, INK)
    qx, qy = 530 - 200, 150 - 200
    Q = lambda p: (p[0] + qx, p[1] + qy)
    sx.poly([Q(p) for p in trace], stroke=BLUE, width=1.6)
    sx.text("four arms: f = 1, −3, 5, −7", 530, 280, 11, DIM, anchor="center")

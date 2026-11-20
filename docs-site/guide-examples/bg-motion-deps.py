from splinx import draw as sx
from splinx.client import Session

# A small rig built in a headless engine, its dependency graph read back with anim.list (keys) and
# anim.checkExpression (the properties each expression reads), then laid out in columns by depth.
INK, DIM, BLUE, ORANGE, PALE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#F1F3FA"

s = Session()
try:
    s.ex("file.new", width=400, height=300)
    mk = lambda: s.ex("shape.ellipse", x=0, y=0, width=10, height=10)["id"]
    knob, disc, pend, label, hand = mk(), mk(), mk(), mk(), mk()
    names = {knob: "knob", disc: "disc", pend: "pendulum", label: "label", hand: "hand"}
    s.ex("anim.setKey", ids=[knob], prop="x", t=0, value=0)
    s.ex("anim.setKey", ids=[knob], prop="x", t=2, value=200)
    s.ex("anim.setKey", ids=[hand], prop="rotation", t=0, value=0)
    s.ex("anim.setKey", ids=[hand], prop="rotation", t=4, value=360)
    rig = [(disc, "scale", f"0.4 + prop({knob}, 'x') / 160"),
           (disc, "opacity", f"linear(prop({knob}, 'x'), 0, 200, 40, 100)"),
           (pend, "rotation", f"35 * sin(tau * t / 2) + propAt({hand}, 'rotation', t - 0.3) / 10"),
           (label, "x", f"prop({disc}, 'scale') * 40 + wiggle(2, 3)"),
           (label, "y", f"prop({pend}, 'rotation') / 2")]
    for i, p, e in rig:
        s.ex("anim.setExpression", ids=[i], prop=p, expr=e)
    tracks = s.ex("anim.list")["tracks"]
    edges = []
    for tr in tracks:
        if tr.get("expr"):
            for r in s.ex("anim.checkExpression", expr=tr["expr"])["reads"]:
                edges.append(((r["id"] if r["id"] is not None else tr["id"], r["prop"]), (tr["id"], tr["prop"])))
    # the refused edge: the pendulum's rotation reading the label's y
    refused = s.ex("anim.checkExpression", expr=f"prop({label}, 'y')", id=pend, prop="rotation")
finally:
    s.close()

keyed = {(tr["id"], tr["prop"]) for tr in tracks if not tr.get("expr")}
assert len(tracks) == 7 and len(edges) == 5
# columns follow the longest chain of reads (sources left); rows are placed so that no two edges cross
BW, BH = 150, 34
pos = {(knob, "x"): (20, 61), (hand, "rotation"): (20, 154),
       (disc, "opacity"): (235, 30), (disc, "scale"): (235, 92), (pend, "rotation"): (235, 154),
       (label, "x"): (450, 92), (label, "y"): (450, 154)}
assert {n for e in edges for n in e} <= set(pos)

with sx.doc("bg-motion-deps", 620, 250):
    for a, b in edges:
        (ax, ay), (bx, by) = pos[a], pos[b]
        sx.arrow((ax + BW + 2, ay + BH / 2), (bx - 3, by + BH / 2), col=DIM, w=1.1, head=6)
    # the refused read: the pendulum's rotation reading the label's y, which already reads the pendulum
    (lx, ly), (px, py) = pos[(label, "y")], pos[(pend, "rotation")]
    a, b, c = (lx + BW / 2, ly + BH + 4), ((lx + px + BW) / 2, ly + BH + 64), (px + BW / 2, py + BH + 6)
    q = lambda u: tuple((1 - u) ** 2 * a[k] + 2 * u * (1 - u) * b[k] + u * u * c[k] for k in (0, 1))
    sx.poly([q(k / 40) for k in range(39)], stroke=ORANGE, width=1.2, dash=[4, 3])
    tip, back = c, q(0.93)
    dx, dy = tip[0] - back[0], tip[1] - back[1]
    n = (dx * dx + dy * dy) ** 0.5
    ux, uy = dx / n, dy / n
    sx.poly([tip, (tip[0] - 7 * ux - 3 * uy, tip[1] - 7 * uy + 3 * ux), (tip[0] - 7 * ux + 3 * uy, tip[1] - 7 * uy - 3 * ux)],
            closed=True, fill=ORANGE, stroke=None)
    for n, (x, y) in pos.items():
        dark = n in keyed
        sx.rect(x, y, BW, BH, fill=INK if dark else PALE, stroke=None if dark else "#C9CCE0", width=1, radius=6)
        sx.text(f"{names[n[0]]} · {n[1]}", x + BW / 2, y + BH / 2, 12, "#FFFFFF" if dark else INK, anchor="center",
                valign="middle")
    sx.text("would close a circle: refused", (lx + px + BW) / 2, ly + BH + 50, 10.5, ORANGE, anchor="center")
    assert refused["ok"] is False and "circle" in refused["error"]

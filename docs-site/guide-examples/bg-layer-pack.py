from splinx import draw as sx

# One layer packed as Splinx's layout packs it (the pool-adjacent-violators step of crates/doc/src/autolayout.rs):
# each box wants its centre at a dot (its neighbours' mean); in order and with the gap kept, the boxes that would
# collide are pooled and the pool is placed where the mean of their wishes puts it.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"

def pack(w, want, gap):
    off = [0.0] * len(w)
    for i in range(1, len(w)):
        off[i] = off[i - 1] + w[i - 1] / 2 + gap + w[i] / 2
    pools = []
    for i in range(len(w)):
        pools.append([want[i] - off[i], 1.0, [i]])
        while len(pools) >= 2 and pools[-2][0] / pools[-2][1] > pools[-1][0] / pools[-1][1]:
            s1, k1, c1 = pools.pop()
            s0, k0, c0 = pools.pop()
            pools.append([s0 + s1, k0 + k1, c0 + c1])
    x = [0.0] * len(w)
    for s, k, members in pools:
        for i in members:
            x[i] = s / k + off[i]
    return x, [p[2] for p in pools]

W = [40, 60, 40, 50, 40, 40]
WANT = [60, 90, 100, 300, 330, 520]
x, pools = pack(W, WANT, 16)
X0, YW, YB, BH = 60, 40, 112, 24
names = "abcdef"

with sx.doc("bg-layer-pack", 660, 200):
    sx.line(X0 - 30, YW, X0 + 560, YW, stroke=DIM, width=0.8)
    sx.text("wanted centres", X0 - 30, YW - 14, 13, DIM)
    for i in range(6):
        cx = X0 + WANT[i]
        sx.line(cx, YW, X0 + x[i], YB - BH / 2, stroke=DIM, width=0.8, dash=[2, 2])
        sx.dot(cx, YW, 3.2, col=ORANGE)
        sx.rect(X0 + x[i] - W[i] / 2, YB - BH / 2, W[i], BH, radius=3, fill="#EEF1FB", stroke=BLUE, width=1.0)
        sx.text(names[i], X0 + x[i], YB + 4.5, 13, INK, anchor="center")
    for members in pools:
        if len(members) < 2:
            continue
        a, b = members[0], members[-1]
        xa, xb = X0 + x[a] - W[a] / 2, X0 + x[b] + W[b] / 2
        yb = YB + BH / 2 + 10
        sx.poly([(xa, yb - 4), (xa, yb), (xb, yb), (xb, yb - 4)], stroke=INK, width=0.9)
        sx.text(f"one pool of {len(members)}", (xa + xb) / 2, yb + 18, 13, INK, anchor="center")
    sx.text("alone, where it wants", X0 + 520, YB + 40, 13, DIM, anchor="center")

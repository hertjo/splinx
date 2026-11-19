import numpy as np
from splinx import draw as sx
from splinx.anim import labels as L
from splinx import check as _check

# A callout's places round its anchor (the black dot on the green box's top edge), at twice the size: two rings of
# ten directions, above first, then the diagonals, the sides and below. Each dot is a place's centre, coloured by
# what that place costs in this moment: clear (green), within the gap of something (amber), overlapping (red).
# The outline shows the label's box at the cheapest place, and at one of each other kind.
COLS = ["#6C9877", "#56789F", "#C8643F", "#8C8378"]
BOXES = [(150, 118), (212, 86), (204, 150), (92, 142)]      # box centres (the first is the callout's)
S = 2.0                                                    # the zoom
W, H = 520, 360
CX, CY = 150, 108                                          # the neighbourhood's centre, drawn at the figure's middle
tr = lambda x, y: (W / 2 + S * (x - CX), H / 2 - 10 + S * (y - CY))   # noqa: E731
with sx.doc("bg-callout-places", W, H):
    sx.rect(12, 12, W - 24, H - 58, radius=12, fill="#FBF8F3", stroke="#E4DACB", width=0.8)
    _check.begin(W, H)
    for (bx, by), col in zip(BOXES, COLS):
        x0, y0 = tr(bx - 26, by - 15)
        sx.rect(x0, y0, 52 * S, 30 * S, radius=7 * S, fill=col, stroke=None)
    obs = L._obstacles(_check.items(), [], (W, H))
    obs.boxes = obs.boxes[[k for k in range(len(obs.boxes)) if (obs.boxes[k][2] - obs.boxes[k][0]) < 200]]
    ax, ay = tr(BOXES[0][0], BOXES[0][1] - 15)
    w, h = L._pill_size("HR", 10 * S, None, "semibold")
    req = L._Request("HR", "HR", ax, ay, w, h, 10 * S, L._candidates(w, h, 16 * S, "above", rings=2), "above", 0, 6 * S)
    costs = [L._cost(req, i, obs, (W, H), []) for i in range(len(req.cands))]
    best = int(np.argmin(costs))
    kind = lambda c: 0 if c < 0.3 else (1 if c < L.HARD else 2)                            # noqa: E731
    CK = ["#3F8A5A", "#D49A3A", "#C0412B"]
    shown = {best}
    for want in (1, 2):
        shown |= {next((i for i, c in enumerate(costs) if kind(c) == want), best)}
    for i, (dx, dy) in enumerate(req.cands):
        col = CK[kind(costs[i])]
        sx.line(ax, ay, ax + dx, ay + dy, stroke=col, width=0.5, opacity=35)
    for i in sorted(shown):
        dx, dy = req.cands[i]
        col = CK[kind(costs[i])] if i != best else "#1E1B18"
        sx.rect(ax + dx - w / 2, ay + dy - h / 2, w, h, radius=h / 2, fill="#FFFFFF" if i == best else None, stroke=col,
                width=1.4 if i == best else 1.0, dash=None if i == best else [3, 2])
    for i, (dx, dy) in enumerate(req.cands):
        if i != best:
            sx.circle(ax + dx, ay + dy, 3.2, fill=CK[kind(costs[i])], stroke="#FFFFFF", width=0.8)
    dx, dy = req.cands[best]
    sx.rect(ax + dx - w / 2, ay + dy - h / 2, w, h, radius=h / 2, fill="#FFFFFF", stroke="#1E1B18", width=1.4)
    sx.text("HR", ax + dx, ay + dy, 10 * S, "#1E1B18", anchor="center", valign="middle", weight="semibold")
    sx.circle(ax, ay, 3.6, fill="#1E1B18", stroke="#FFFFFF", width=1)
    ky = H - 22
    for k, name in enumerate(("clear", "within the gap", "overlapping")):
        x0 = 120 + 120 * k
        sx.circle(x0, ky, 4, fill=CK[k], stroke=None)
        sx.text(name, x0 + 10, ky, 10, "#3A342E", valign="middle")

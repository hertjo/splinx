import numpy as np
from splinx import chem
from splinx import draw as sx
from splinx.chem.cartoon import Ribbon

# Ubiquitin's cartoon mesh in the tutorial's view (azimuth 75, elevation 30). (a) The map from Å to the page: the
# mesh's x-y extent scaled by s = min(W / (h_x - l_x), H / (h_y - l_y)) into a box W x H, centred on the middle m
# of the extent; here the height binds. The Calpha trace is drawn through that map, with a 10 Å bar of 10 s pt.
# (b) The blur across the depth: a point Delta pt from the focus spreads over a disc A |Delta| / L wide (aperture A,
# L the diameter of the mesh's bounding sphere about m, as the ray tracer sets its lens), focused on the Ile44
# patch; below, the depth of every Calpha atom and, in green, of the patch's side-chain atoms.
INK, DIM, FAINT, BLUE, ORANGE, GREEN = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C", "#2B8A3E"
p = chem.protein("1ubq.cif.gz")
AZ, EL = 75, 30
SS = {"H": ORANGE, "G": ORANGE, "E": BLUE, "C": "#ADB5BD"}


def turn(P):
    a, e = np.radians(AZ), np.radians(EL)
    Ry = np.array([[np.cos(a), 0, np.sin(a)], [0, 1, 0], [-np.sin(a), 0, np.cos(a)]])
    Rx = np.array([[1, 0, 0], [0, np.cos(e), -np.sin(e)], [0, np.sin(e), np.cos(e)]])
    return (P - p.ca.mean(0)) @ (Rx @ Ry).T


V = turn(Ribbon(p, S=10, K=16).V)
lo, hi = V.min(0), V.max(0)
m = (lo + hi) / 2
ca = turn(p.ca)
patch = turn(np.array([p.coords[i] for k in (7, 43, 69) for i in range(p.res_atoms[k].start, p.res_atoms[k].stop)
                       if p.names[i] not in ("N", "C", "O", "CA")]))

with sx.doc("bg-molecule-map", 660, 292):
    X, Y, W, H = 50, 34, 230, 170
    s = min(W / (hi[0] - lo[0]), H / (hi[1] - lo[1]))
    w, h = s * (hi[0] - lo[0]), s * (hi[1] - lo[1])
    page = lambda q: (X + W / 2 + s * (q[..., 0] - m[0]), Y + H / 2 - s * (q[..., 1] - m[1]))
    sx.rect(X, Y, W, H, fill=None, stroke=DIM, width=0.8, dash=[3, 2])
    sx.rect(X + (W - w) / 2, Y + (H - h) / 2, w, h, fill="#F3F4F8", stroke=None)
    px, py = page(ca)
    for k in np.argsort(ca[:-1, 2] + ca[1:, 2]):
        sx.line(px[k], py[k], px[k + 1], py[k + 1], stroke=SS[p.ss[k]], width=1.6, cap="round")
    cx, cy = X + W / 2, Y + H / 2
    sx.line(cx - 5, cy, cx + 5, cy, stroke=INK, width=0.9)
    sx.line(cx, cy - 5, cx, cy + 5, stroke=INK, width=0.9)
    sx.tex(r"$\mathbf{m}$", cx + 5, cy + 14, 12, INK)
    sx.arrow((X, Y + H + 14), (X + W, Y + H + 14), col=DIM, w=0.8, both=True)
    sx.tex("$W$", X + W / 2, Y + H + 30, 12, DIM, anchor="center")
    sx.arrow((X - 14, Y), (X - 14, Y + H), col=DIM, w=0.8, both=True)
    sx.tex("$H$", X - 20, Y + H / 2, 12, DIM, anchor="right", valign="middle")
    bx = X + (W - w) / 2
    sx.line(bx, Y - 8, bx + 10 * s, Y - 8, stroke=INK, width=2.0)
    sx.text(f"10 Å = {10 * s:.1f} pt", bx + 10 * s + 6, Y - 8, 12, INK, valign="middle")
    sx.text("(a) the box and the scale", X + W / 2, 284, 13, DIM, anchor="center")

    # (b) blur against depth, in pt from the centre (+ towards the viewer)
    L = 2 * s * np.sqrt(((V - m) ** 2).sum(1)).max()
    z = s * (ca[:, 2] - m[2])
    zp = s * (patch[:, 2] - m[2])
    focus = zp.mean()
    zr = s * (hi[2] - lo[2]) / 2
    P = sx.Plot(370, 34, 260, 170, (-zr * 1.05, zr * 1.05), (0, 32 * 2 * zr / L * 1.05))
    P.frame(xt=[(v, f"${v}$") for v in range(-120, 121, 40) if abs(v) < zr], yt="auto", grid=False, size=12)
    g = np.linspace(-zr, zr, 200)
    for A, col in ((32, DIM), (16, BLUE)):
        P.line(g, A * np.abs(g - focus) / L, col=col, w=1.6)
        sx.text(f"aperture {A}", P.X(-zr) + 4, P.Y(A * (zr + focus) / L) - 8 + (0 if A == 32 else 0), 12, col)
    sx.line(P.X(focus), P.y0 + P.h, P.X(focus), P.y0 + 8, stroke=GREEN, width=0.9, dash=[3, 2])
    sx.text("focus", P.X(focus) + 5, P.y0 + 14, 12, GREEN)
    base = P.y0 + P.h + 32
    sx.multi([[(float(P.X(v)), base - 7), (float(P.X(v)), base + 7)] for v in z], stroke=FAINT, width=0.8)
    sx.multi([[(float(P.X(v)), base - 7), (float(P.X(v)), base + 7)] for v in zp], stroke=GREEN, width=1.0)
    sx.text("blur (pt)", P.x0 + 6, P.y0 - 8, 12, INK)
    sx.text("depth (pt), towards the viewer →", P.x0 + P.w, base + 24, 12, DIM, anchor="right")
    sx.text("(b) the blur across the depth", P.x0 + P.w / 2, 284, 13, DIM, anchor="center")
    print(f"s {s:.2f} pt/Å, L {L:.0f} pt, focus {focus:.1f} pt, depth ±{zr:.0f} pt")

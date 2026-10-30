"""Curvature on the Stanford bunny: Gaussian curvature as the angle defect, mean curvature, the principal directions,
Gauss–Bonnet holding to the last digit, and developability: a flow bends the bunny towards a piecewise developable
shape (Σ K stays 2πχ), then it is cut along its creases into pieces that each flatten with little stretch, laid
out on a cutting sheet, and folded and glued back together.

The bunny is the Stanford 3D Scanning Repository's scan, downloaded once on first run.
Run from the app's Script panel to watch it on the timeline, or: python examples/math/bunny_curvature.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
th = sm.math_theme()
V, F = sm.stanford_bunny()
R = np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float)  # the scan is y-up; the scene is z-up
V = V @ R.T
K = sm.gaussian_curvature(V, F)
Hm = sm.mean_curvature(V, F)
GB, TWO_PI_CHI = sm.gauss_bonnet(V, F)
CHI = sm.euler_characteristic(V, F)

# the four colourings the bunny fades between: plain, K, H, developability
DEV = dict(stops=(th.violet, "#5D59D6", "#9FF0FF"))
COLORS = [np.tile(np.array([201, 198, 255], float), (len(V), 1)),
          sm.curvature_colors(sm.smooth_values(V, F, K, 6)),
          sm.curvature_colors(sm.smooth_values(V, F, Hm, 6)),
          sm.curvature_colors(sm.smooth_values(V, F, sm.developability(V, F), 4), **DEV)]

# principal directions at a sample of vertices
rng = np.random.default_rng(3)
PICK = rng.choice(len(V), 2600, replace=False)
D1, D2 = (d[PICK] for d in sm.principal_directions(V, F))
NRM = sm.vertex_normals(V, F)[PICK]



@sx.cached   # the flow, its measurements and the cutting take about 40 s: kept between runs, read back in a moment
def flow_and_pieces(V, F):
    """The developable flow's snapshots with their energy, colours and Gauss–Bonnet sums, and its last shape cut
    into pieces that flatten."""
    snaps = sm.developable_flow(V, F, iterations=300, step=0.008, keep=24)
    dev = [sm.developability(S_, F) for S_ in snaps]
    scale = np.percentile(dev[0], 95)
    colors = [sm.curvature_colors(sm.smooth_values(S_, F, d, 4), scale=scale, **DEV) for S_, d in zip(snaps, dev)]
    sums = np.array([sm.gauss_bonnet(S_, F)[0] for S_ in snaps])
    return snaps, np.array([d.sum() for d in dev]), colors, sums, sm.papercraft(snaps[-1], F, tolerance=0.15)


SNAPS, ENERGY, SNAP_COLORS, SNAP_GB, PC = flow_and_pieces(V, F)

# papercraft: the flowed bunny cut into pieces; each unfolds by hinges, is pressed flat, and goes onto a sheet
NP = len(PC)
MAX_STRETCH = 100 * (np.exp(max(p["stretch"] for p in PC.pieces)) - 1)
SPIN_FLAT = 1.25
cam = sx.Scene3D(600, 540, camera=sx.orbit(SPIN_FLAT, az0=-100, el=12, zoom=1.3), box=((-1, 1),) * 3,
                 aspect=(1, 1, 1), fit="sphere")
SHEET_ROT = np.c_[cam.R, cam.U, cam.D]             # the sheet faces the camera
SC = min(2.9 / PC.sheet_size[0], 2.6 / PC.sheet_size[1])
UNFOLDS, X3, UVC, CP, OUTLINE, DEVC = [], [], [], [], [], []
ROTP, TRP, SHEET_POS = np.zeros((NP, 3, 3)), np.zeros((NP, 3)), np.zeros((NP, 3))
corner0 = 0
for k, pc in enumerate(PC.pieces):
    Vk, Fk = SNAPS[-1][pc["verts"]], pc["F"]
    U = sm.unfold(Vk, Fk, wave=0.75)
    UNFOLDS.append(U)
    # the root face's plane, where the hinge net lies
    r = Fk[U.root]
    o, e1 = Vk[r[0]], Vk[r[1]] - Vk[r[0]]
    e1 /= np.linalg.norm(e1)
    n = np.cross(Vk[r[1]] - o, Vk[r[2]] - o)
    n /= np.linalg.norm(n)
    e2 = np.cross(n, e1)
    H2 = U.flat()
    # the cutting pattern (ARAP layout) turned to fit the hinge net best: pressing the net flat ends on it
    A = pc["uv"][Fk].reshape(-1, 2)
    Am = A.mean(0)
    Hm = H2.mean(0)
    u_, _, vt = np.linalg.svd((A - Am).T @ (H2 - Hm))
    R2 = (u_ @ np.diag([1.0, np.sign(np.linalg.det(u_ @ vt))]) @ vt).T
    ROTP[k] = np.c_[e1, e2, n] @ np.block([[R2, np.zeros((2, 1))], [np.zeros((1, 2)), np.ones((1, 1))]])
    TRP[k] = o + e1 * Hm[0] + e2 * Hm[1]
    SHEET_POS[k] = (PC.sheet[k][0] + Am[0]) * SC * cam.R + (PC.sheet[k][1] + Am[1]) * SC * cam.U
    X3.append(Vk[Fk].reshape(-1, 3))
    UVC.append(np.c_[A - Am, np.zeros(len(A))])
    CP.append(np.full(len(A), k))
    DEVC.append(SNAP_COLORS[-1][pc["verts"]][Fk].reshape(-1, 3))
    # the piece's boundary as corner pairs (each boundary edge lies in one face)
    E = np.sort(np.stack([Fk[:, [0, 1]], Fk[:, [1, 2]], Fk[:, [2, 0]]], 1), 2)      # (m, 3 edges, 2)
    keys, inv, cnt = np.unique(E.reshape(-1, 2), axis=0, return_inverse=True, return_counts=True)
    edge = np.flatnonzero(cnt[inv.ravel()] == 1)                                     # boundary edges: face*3 + j
    f, j = edge // 3, edge % 3
    OUTLINE.append(corner0 + np.c_[3 * f + j, 3 * f + (j + 1) % 3])
    corner0 += len(A)
X3, UVC, CP, DEVC, OUTLINE = (np.concatenate(a) for a in (X3, UVC, CP, DEVC, OUTLINE))
FC = np.arange(len(X3)).reshape(-1, 3)
PIECE_COLORS = PC.colors()[CP]
centre = SNAPS[-1].mean(0)
cent = np.array([X3[CP == k].mean(0) for k in range(NP)])
OFF = 0.45 * (cent - centre)                       # how far each piece flies out
SHRINK = 1 / 1.45                                  # the view pulled back while they are apart


def rot_between(A, B, t):
    """Per piece, the rotation a fraction t of the way from A to B (along the shortest turn)."""
    Rr = B @ np.transpose(A, (0, 2, 1))
    ang = np.arccos(np.clip((np.trace(Rr, axis1=1, axis2=2) - 1) / 2, -1, 1))
    ax = np.stack([Rr[:, 2, 1] - Rr[:, 1, 2], Rr[:, 0, 2] - Rr[:, 2, 0], Rr[:, 1, 0] - Rr[:, 0, 1]], 1)
    ax /= np.linalg.norm(ax, axis=1, keepdims=True) + 1e-12
    a = (t * ang)[:, None, None]
    Kx = np.zeros_like(Rr)
    Kx[:, 0, 1], Kx[:, 0, 2], Kx[:, 1, 2] = -ax[:, 2], ax[:, 1], -ax[:, 0]
    Kx -= np.transpose(Kx, (0, 2, 1))
    return (np.eye(3) + np.sin(a) * Kx + (1 - np.cos(a)) * Kx @ Kx) @ A


spin = sx.Value(0.0)
mode = sx.Value(0.0)    # 0 plain → 1 K → 2 H → 3 developability
dirs = sx.Value(0.0)    # principal directions shown
flow = sx.Value(0.0)    # 0 → 1 along the flow's snapshots
craft = sx.Value(0.0)   # 0 → 1 cut, 2 apart, 3 unfolded, 4 on the sheet; then back: 5 lifted, 6 folded, 7 glued
TITLES = ["the Stanford bunny", "Gaussian curvature", "mean curvature", "developability"]


def craft_geometry(p):
    """Every piece's corners at craft stage p (cut, apart, unfold by hinges then press flat, onto the sheet; and back)."""
    g = p if p <= 4 else 8 - p
    e, u, l = (float(np.clip(g - k, 0, 1)) for k in (1, 2, 3))
    if l > 0:
        Rt = rot_between(ROTP, SHEET_ROT, l)
        s = (1 - l) * SHRINK + l * SC
        t = (1 - l) * (centre + (TRP + OFF - centre) * SHRINK) + l * SHEET_POS
        return s * np.einsum("nij,nj->ni", Rt[CP], UVC) + t[CP]
    hinge, press = min(u / 0.7, 1.0), max(u - 0.7, 0.0) / 0.3
    X = X3 if hinge <= 0 else np.concatenate([U.at(hinge) for U in UNFOLDS])
    if press > 0:
        X = (1 - press) * X + press * (np.einsum("nij,nj->ni", ROTP[CP], UVC) + TRP[CP])
    return centre + (X + e * OFF[CP] - centre) / (1 + 0.45 * e)   # pulled back so the pieces stay in frame


def bunny():
    S = sx.Scene3D(600, 540, camera=sx.orbit(spin(), az0=-100, el=12, zoom=1.3), box=((-1, 1),) * 3,
                   aspect=(1, 1, 1), fit="sphere")
    p = craft()
    if p > 0:
        Xp = craft_geometry(p)
        a = min(p, 1.0)
        sm.draw_mesh(S, Xp, FC, colors=(1 - a) * DEVC + a * PIECE_COLORS, material="paper", name="bunny", place=False)
        S.place("bunny")
        # cut lines: glowing while cutting and gluing, thin outlines while apart
        glow = a if p < 1.5 else max(0.0, (p - 6.0)) * (1 - max(0.0, p - 6.8) / 0.2 * 0.6)
        mid = Xp[OUTLINE].mean(1)
        keep = S.visible(*mid.T, eps=0.02) if p < 3.5 or p > 4.5 else np.ones(len(mid), bool)
        A, B = Xp[OUTLINE[keep, 0]], Xp[OUTLINE[keep, 1]]
        ax, ay, _ = S.proj(*A.T)
        bx, by, _ = S.proj(*B.T)
        segs = [np.array([[x0, y0], [x1, y1]]) for x0, y0, x1, y1 in zip(ax, ay, bx, by)]
        if glow > 0.02:
            sx.multi(segs, stroke=th.sky, width=0.4 + 0.9 * glow, fill=None, glow=True)
        elif 1.5 <= p <= 6.0:
            sx.multi(segs, stroke=th.bg, width=0.5, fill=None)
        return
    Vt, C = frame_state()
    sm.draw_mesh(S, Vt, F, colors=C, shade=0.55 + 0.25 * flow(), name="bunny", place=False)
    S.place("bunny")
    if dirs() > 0.01:
        P = V[PICK]
        keep = S.visible(*(P + 0.01 * NRM).T)
        L = 0.028 * dirs()
        for d, col in ((D1, th.sky), (D2, th.ink)):
            a, b = P[keep] - L * d[keep], P[keep] + L * d[keep]
            ax, ay, _ = S.proj(*a.T)
            bx, by, _ = S.proj(*b.T)
            sx.multi([np.array([[x0, y0], [x1, y1]]) for x0, y0, x1, y1 in zip(ax, ay, bx, by)], stroke=col,
                     width=0.7, fill=None)


def frame_state():
    """The mesh and its colours at this moment."""
    f = flow() * (len(SNAPS) - 1)
    if f > 0:
        i = min(int(f), len(SNAPS) - 2)
        a = f - i
        return (1 - a) * SNAPS[i] + a * SNAPS[i + 1], (1 - a) * SNAP_COLORS[i] + a * SNAP_COLORS[i + 1]
    m = mode()
    i = min(int(m), len(COLORS) - 2)
    a = m - i
    return V, (1 - a) * COLORS[i] + a * COLORS[i + 1]


def craft_panel(x, p):
    if p < 2:
        sx.text("cut along the creases", x, 70, 26, th.ink)
        sx.text(f"{NP} pieces, each nearly developable", x, 108, 15, th.soft)
        sx.text("the cuts run where the normals turn sharply", x, 132, 14, th.soft)
    elif p < 3:
        sx.text("unfold each piece", x, 70, 26, th.ink)
        sx.text("hinge by hinge, each triangle rigid: gaps open", x, 108, 15, th.soft)
        sx.text("where it was curved; pressed flat they close", x, 128, 15, th.soft)
        sx.text(f"(areas change by at most {MAX_STRETCH:.0f} %)", x, 152, 15, th.sky)
    elif p < 4.5:
        sx.text("the cutting sheet", x, 70, 26, th.ink)
        sx.text(f"{NP} flat pieces, packed in rows", x, 108, 15, th.soft)
        sx.text("print, cut out, fold", x, 132, 15, th.sky)
    elif p < 6.5:
        sx.text("fold and glue", x, 70, 26, th.ink)
        sx.text("each piece bends back without stretching", x, 108, 15, th.soft)
        sx.text("and meets its neighbours along the seams", x, 132, 15, th.soft)
    else:
        sx.text("glued back together", x, 70, 26, th.ink)
        sx.text(f"{len(PC.seams):,} seam edges joined", x, 108, 15, th.soft)
        sx.decimal(SNAP_GB[-1], x, 146, 16, digits=10, color=th.sky, prefix=r"$\Sigma\ \text{defects} = $")
        sx.text("the same total: 2πχ", x, 176, 14, th.soft)


def panel():
    x = 620
    if craft() > 0:
        return craft_panel(x, craft())
    m = mode()
    k = int(round(min(m, 3)))
    sx.text(TITLES[k], x, 70, 26, th.ink)
    if k == 0:
        sx.text(f"{len(V):,} vertices · {len(F):,} triangles", x, 108, 15, th.soft)
        sx.tex(r"$\chi = V - E + F = %d$" % CHI, x, 140, 16, th.lilac)
        sx.text("five holes in the scan's base", x, 168, 14, th.soft)
    elif k == 1:
        sx.tex(r"$K_i = \dfrac{2\pi - \sum_j \theta_j}{A_i}$", x, 120, 18, th.lilac)
        sx.text("the angle defect: how much the triangles", x, 168, 14, th.soft)
        sx.text("round a vertex fail to lie flat", x, 188, 14, th.soft)
        sx.text("K > 0  dome", x, 226, 15, th.sky)
        sx.text("K < 0  saddle", x, 250, 15, th.violet)
        sx.tex(r"$\textstyle\sum_i K_i A_i = 2\pi\chi$", x, 300, 17, th.ink)
        sx.decimal(GB, x, 336, 16, digits=10, color=th.sky, prefix=r"$\Sigma\ \text{defects} = $")
        sx.decimal(TWO_PI_CHI, x, 362, 16, digits=10, color=th.lilac, prefix=r"$2\pi\chi = $")
    elif k == 2:
        sx.tex(r"$\Delta \mathbf{x} = -2H\,\mathbf{n}$", x, 120, 18, th.lilac)
        sx.text("the cotangent Laplacian of the positions", x, 168, 14, th.soft)
        sx.text("H > 0  bulging out", x, 206, 15, th.sky)
        sx.text("H < 0  creases and hollows", x, 230, 15, th.violet)
        if dirs() > 0.01:
            sx.tex(r"$\kappa_{1,2} = H \pm \sqrt{H^2 - K}$", x, 290, 17, th.ink)
            sx.text("principal directions:", x, 330, 14, th.soft)
            sx.text("— most bent (κ₁)", x, 354, 14, th.sky)
            sx.text("— least bent (κ₂)", x, 376, 14, th.ink)
    else:
        sx.tex(r"$\lambda_{\min}\!\Big(\sum_{f \ni i} \theta_f\, N_f N_f^{\top}\Big)$", x, 122, 17, th.lilac)
        sx.text("zero where the normals round a vertex", x, 172, 14, th.soft)
        sx.text("lie on one great circle: paper bends there", x, 192, 14, th.soft)
        if flow() > 0:
            f = flow() * (len(SNAPS) - 1)
            i = min(int(f), len(SNAPS) - 2)
            a = f - i
            sx.text("flow towards developable", x, 240, 15, th.ink)
            sx.decimal((1 - a) * ENERGY[i] + a * ENERGY[i + 1], x, 272, 16, digits=1, color=th.sky,
                       prefix=r"$\Sigma\,\lambda_{\min} = $")
            sx.decimal((1 - a) * SNAP_GB[i] + a * SNAP_GB[i + 1], x, 300, 16, digits=10, color=th.lilac,
                       prefix=r"$\Sigma\ \text{defects} = $")
            sx.text("bending changes K everywhere,", x, 336, 14, th.soft)
            sx.text("but never its total: 2πχ", x, 356, 14, th.soft)


sx.background(th.bg)
sx.add(bunny, panel)
sx.play(spin.to(0.12), duration=4, ease="smooth", label="the bunny")
sx.play(mode.to(1.0), spin.to(0.2), duration=2, ease="smooth", label="Gaussian curvature")
sx.play(spin.to(0.4), duration=5, ease="smooth", label="Gauss–Bonnet")
sx.play(mode.to(2.0), spin.to(0.48), duration=2, ease="smooth", label="mean curvature")
sx.play(spin.to(0.56), duration=2, ease="smooth")
sx.play(dirs.to(1.0), spin.to(0.64), duration=3, ease="smooth", label="principal directions")
sx.play(spin.to(0.72), duration=2, ease="smooth")
sx.play(dirs.to(0.0), mode.to(3.0), spin.to(0.8), duration=2, ease="smooth", label="developability")
sx.play(flow.to(1.0), spin.to(1.08), duration=8, ease="smooth", label="developable flow")
sx.play(craft.to(1.0), spin.to(1.16), duration=3, ease="smooth", label="cut along the creases")
sx.play(craft.to(2.0), spin.to(SPIN_FLAT), duration=3, ease="smooth", label="pieces apart")
sx.play(craft.to(3.0), duration=3, ease="smooth", label="unfold")
sx.play(craft.to(4.0), duration=3, ease="smooth", label="cutting sheet")
sx.wait(2)
sx.play(craft.to(5.0), duration=2.5, ease="smooth", label="fold and glue")
sx.play(craft.to(6.0), duration=2.5, ease="smooth")
sx.play(craft.to(7.0), spin.to(1.42), duration=3, ease="smooth", label="glued")
sx.play(spin.to(1.6), duration=3, ease="smooth")
sx.Anim("bunny_curvature", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline

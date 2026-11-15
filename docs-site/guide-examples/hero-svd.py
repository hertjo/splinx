import numpy as np
from splinx import draw as sx
# lint-ok: labels follow the moving vectors and the panel sits over the scene's free side on purpose

# The singular value decomposition A = U Σ Vᵀ of a fixed 3×3 matrix, acting on the unit sphere one factor at a time:
# Vᵀ turns the right singular vectors v_i onto the axes, Σ stretches along them, U turns the ellipsoid into place.
# Then the smallest singular values go to zero (rank 2, rank 1) while a picture is rebuilt from its own SVD, and the
# segment opens back into the sphere, so the clip loops. Every number shown is computed here with numpy.
W, H, FPS, SECONDS = 960, 540, 30, 24.0
BG, INK, DIM, FAINT = "#080A12", "#ECE7DC", "#8A90A8", "#3A4058"
WIRE, BODY = "#9FB6DD", (26, 40, 74)
GOLD, TEAL, IVORY = "#F2A65A", "#55D0C4", "#D9D3C4"
VEC = [GOLD, TEAL, IVORY]
GLASS = dict(kd=0.3, ks=0.35, shine=90, fresnel=0.9, rim=0.5, wrap=0.0, ambient=0.2)

A = np.array([[2.0, 0, 1], [0, 0, -1], [0, 1, 1]])


def rot_log(R):
    """Axis times angle of a rotation matrix."""
    th = np.arccos(np.clip((np.trace(R) - 1) / 2, -1, 1))
    if th < 1e-9:
        return np.zeros(3)
    w = np.array([R[2, 1] - R[1, 2], R[0, 2] - R[2, 0], R[1, 0] - R[0, 1]])
    if np.pi - th < 1e-6:                       # half a turn: the axis from R + I
        k = np.argmax(np.diag(R))
        a = (R[:, k] + np.eye(3)[k]) / np.sqrt(2 * (1 + R[k, k]))
        return a * th
    return w / (2 * np.sin(th)) * th


def rot_exp(w):
    th = np.linalg.norm(w)
    if th < 1e-12:
        return np.eye(3)
    k = w / th
    K = np.array([[0, -k[2], k[1]], [k[2], 0, -k[0]], [-k[1], k[0], 0]])
    return np.eye(3) + np.sin(th) * K + (1 - np.cos(th)) * K @ K


def svd_rotations(M):
    """U, σ, V with U and V proper rotations, the signs of the pairs (u_i, v_i) chosen for the shortest turns."""
    U, s, Vt = np.linalg.svd(M)
    if np.linalg.det(U) < 0:
        U[:, 2] *= -1
        Vt[2] *= -1
    best = None
    for f in ([1, 1, 1], [-1, -1, 1], [-1, 1, -1], [1, -1, -1]):
        Uf, Vf = U * f, Vt.T * f
        cost = max(np.linalg.norm(rot_log(Uf)), np.linalg.norm(rot_log(Vf.T)))
        if best is None or cost < best[0]:
            best = (cost, Uf, Vf)
    return best[1], s, best[2]


U, SIG, V = svd_rotations(A)
assert np.allclose(U @ np.diag(SIG) @ V.T, A)
LOG_VT, LOG_U, LOG_BACK = rot_log(V.T), rot_log(U), rot_log(U.T @ V)


# ---------------------------------------------------------------- a picture and its SVD, for the side panel
def mandelbrot(n=192, cx=-0.7453, cy=0.1127, w=0.0065, its=800):
    """A view of the Mandelbrot set's seahorse valley: the smoothed escape time, on a log scale, in [0, 1]."""
    x = np.linspace(cx - w / 2, cx + w / 2, n)
    y = np.linspace(cy + w / 2, cy - w / 2, n)
    c = x[None, :] + 1j * y[:, None]
    z, it = np.zeros_like(c), np.zeros(c.shape)
    alive = np.ones(c.shape, bool)
    for k in range(its):
        z[alive] = z[alive] ** 2 + c[alive]
        out = alive & (np.abs(z) > 4)
        it[out] = k + 1 - np.log2(np.log(np.abs(z[out])))
        alive &= ~out
    it[alive] = it[~alive].max()
    v = np.log1p(it)
    return (v - v.min()) / (v.max() - v.min())


IMG = mandelbrot()
IU, IS, IVt = np.linalg.svd(IMG)
K_FULL = 48
STOPS = [(0.0, "#0B1022"), (0.35, "#1F4E6E"), (0.62, "#3FB3A8"), (0.85, "#F2A65A"), (1.0, "#FFF2DC")]


def rank_k(k):
    return (IU[:, :k] * IS[:k]) @ IVt[:k]


# ---------------------------------------------------------------- timeline (seconds)
def ease(x):
    x = np.clip(x, 0.0, 1.0)
    return x * x * x * (x * (6 * x - 15) + 10)


def span(t, a, b):
    return float(ease((t - a) / (b - a)))


T_V, T_S, T_U = (2.4, 5.4), (6.6, 9.6), (10.8, 13.8)
T_R2, T_R1, T_BACK = (15.6, 17.6), (18.8, 20.8), (21.4, 24.0)
PANEL_IN, PANEL_OUT = (14.6, 15.8), (21.4, 22.6)


def state(t):
    """The matrix applied to the sphere at time t, and the factor being applied."""
    a = span(t, *T_V)
    if t < T_S[0]:
        return rot_exp(a * LOG_VT), ("V" if a > 0 else None)
    s = span(t, *T_S)
    if t < T_U[0]:
        return np.diag(1 + (SIG - 1) * s) @ V.T, "S"
    u = span(t, *T_U)
    if t < T_R2[0]:
        return rot_exp(u * LOG_U) @ np.diag(SIG) @ V.T, "U"
    if t < T_BACK[0]:
        d = SIG * [1, 1 - span(t, *T_R1), 1 - span(t, *T_R2)]
        return U @ np.diag(d) @ V.T, "S"
    b = span(t, *T_BACK)
    d = np.array([SIG[0], 0, 0]) * (1 - b) + b
    return U @ rot_exp(b * LOG_BACK) @ np.diag(d) @ V.T, None


# ---------------------------------------------------------------- the camera
L = 2.6                                          # the box is [-L, L]^3
BOX = ((-L, L),) * 3


def ppu(t):
    """Points per unit length: the sphere close up, the ellipsoid further away."""
    grow = span(t, *T_S) - span(t, T_BACK[0], T_BACK[1])
    return 168 - 76 * grow


def camera(t):
    az = -58 + 360 * t / SECONDS
    el = 22 + 6 * np.sin(2 * np.pi * t / SECONDS)
    zoom = ppu(t) * 2 * L * 2 * 0.8660254 / (H - 24)
    side = span(t, *PANEL_IN) - span(t, *PANEL_OUT)
    return sx.Camera(az, el, zoom, (-150 * side, 22))


# ---------------------------------------------------------------- drawing
TH = np.linspace(0, 2 * np.pi, 241)
LATS = [np.radians(a) for a in range(-75, 76, 15)]
LONS = [np.radians(a) for a in range(0, 180, 15)]


def sphere_curves():
    out = []
    for la in LATS:
        out.append(np.c_[np.cos(la) * np.cos(TH), np.cos(la) * np.sin(TH), np.full_like(TH, np.sin(la))])
    for lo in LONS:
        out.append(np.c_[np.cos(TH) * np.cos(lo), np.cos(TH) * np.sin(lo), np.sin(TH)])
    return out


CURVES = sphere_curves()
GU, GV = np.meshgrid(np.linspace(0, 2 * np.pi, 97), np.linspace(-np.pi / 2, np.pi / 2, 49))
GRID = np.stack([np.cos(GV) * np.cos(GU), np.cos(GV) * np.sin(GU), np.sin(GV)], -1)


def hexrgb(c):
    return np.array([int(c[i:i + 2], 16) for i in (1, 3, 5)], float)


def mix(a, b, u):
    r = hexrgb(a) + (hexrgb(b) - hexrgb(a)) * u
    return "#%02X%02X%02X" % tuple(int(round(v)) for v in r)


# the arrows' names: v_i, then e_i after Vᵀ, σ_i e_i after Σ, σ_i u_i after U, back to v_i (time each is reached)
NAMES = [(T_V[1] - 0.2, r"\mathbf{e}_%d"), (T_S[0] + 1.2, r"\sigma_%d\mathbf{e}_%d"),
         (T_U[1] - 0.2, r"\sigma_%d\mathbf{u}_%d"), (T_BACK[1] - 0.3, r"\mathbf{v}_%d")]


def label_at(t):
    """(previous name, next name, how far the cross-fade between them is)."""
    prev = NAMES[-1][1]
    for at, name in NAMES:
        if t < at:
            return prev, name, span(t, at - 0.7, at)
        prev = name
    return prev, prev, 0.0


def arrow2d(p, q, col, w=2.0, op=100):
    d = q - p
    n = np.hypot(*d)
    if n < 3:
        return
    u = d / n
    head = min(11.0, 0.45 * n)
    base = q - u * head
    perp = np.array([-u[1], u[0]])
    h = sx.line(*p, *base, stroke=col, width=w, cap="round")
    sx.opacity(h, op)
    h = sx.poly(np.array([q, base + perp * head * 0.36, base - perp * head * 0.36]), closed=True, fill=col, stroke=None)
    sx.opacity(h, op)


def scene3d(t):
    M, active = state(t)
    S = sx.Scene3D(W, H, camera=camera(t), box=BOX, aspect=(1, 1, 1), fit="sphere", res=2.0)
    sv = np.linalg.svd(M, compute_uv=False)
    thick = min(1.0, sv[2] / 0.3)                        # 0 once the ellipsoid is flat (rank 2 or less)
    # the body: a dark glassy ellipsoid into the z-buffer (it hides the far lines), placed faint; flat, it hides nothing
    P = GRID @ M.T
    S.surface(P[..., 0], P[..., 1], P[..., 2], colors=np.broadcast_to(BODY, P.shape), material=GLASS)
    S.img[..., 3] = (S.img[..., 3] * 0.55 * thick).astype(np.uint8)
    # the unit circle for scale, once the sphere is stretched
    ghost = span(t, T_S[0], T_S[0] + 1.2) - span(t, T_BACK[0], T_BACK[0] + 1.2)
    o = S.proj(0, 0, 0)
    if ghost > 0.01:
        h = sx.circle(o[0], o[1], ppu(t), fill=None, stroke=DIM, width=0.7, dash=[3, 4])
        sx.opacity(h, 45 * ghost)
    # world axes, faint
    reach = 190 / ppu(t)                                # the same length on screen at every zoom
    for k in range(3):
        e = np.eye(3)[k] * reach
        a, b = S.proj(*(-e)), S.proj(*e)
        h = sx.line(a[0], a[1], b[0], b[1], stroke=FAINT, width=0.7)
        sx.opacity(h, 70)
    curves = [c @ M.T for c in CURVES]
    as_xyz = [(c[:, 0], c[:, 1], c[:, 2]) for c in curves]
    back = S.lines(as_xyz, WIRE, 0.5, hidden=False)
    sx.opacity(back, 18)
    S.place()
    # the singular vectors: M v_i
    tips = (M @ V).T
    fade = [1.0, 1 - span(t, T_R1[0], T_R1[0] + 0.8), 1 - span(t, T_R2[0], T_R2[0] + 0.8)]
    if t >= T_BACK[0]:
        fade = [max(f, span(t, T_BACK[1] - 1.4, T_BACK[1])) for f in fade]
    order = np.argsort([S.proj(*q)[2] for q in tips])
    for i in order:
        if fade[i] < 0.02:
            continue
        p2, q2 = np.array(o[:2]), np.array(S.proj(*tips[i])[:2])
        arrow2d(p2, q2, VEC[i], 2.2, 100 * fade[i])
    # the front lines, bright, with a soft halo
    h = S.lines(as_xyz, WIRE, 2.4, eps=0.02)
    sx.opacity(h, 10)
    h = S.lines(as_xyz, WIRE, 0.75, eps=0.02)
    sx.opacity(h, 80)
    # labels at the tips
    a_name, b_name, u = label_at(t)
    for i in range(3):
        if fade[i] < 0.05:
            continue
        q = np.array(S.proj(*tips[i])[:2])
        d = q - np.array(o[:2])
        n = np.hypot(*d)
        off = d / n * 22 if n > 1 else np.array([0, -22])
        for name, op in ((a_name, 1 - u), (b_name, u)):
            if op > 0.02:
                s = name % ((i + 1,) * name.count("%d"))
                sx.tex(f"${s}$", q[0] + off[0], q[1] + off[1] + 6, 18, VEC[i], "center", opacity=100 * op * fade[i])
    return active


# ---------------------------------------------------------------- the equation strip
EQ = r"$A = U\,\Sigma\,V^{\top}$"
PARTS = {"V": r"V^{\top}", "S": r"\Sigma", "U": "U"}
SIGS = ", ".join(f"{s:.2f}" for s in SIG)
SUBS = [
    (0.0, r"$\lVert \mathbf{x} \rVert = 1$"),
    (T_V[0], r"$V^{\top}\mathbf{v}_i = \mathbf{e}_i$"),
    (T_S[0], rf"$\Sigma = \operatorname{{diag}}({SIGS})$"),
    (T_U[0], r"$A\mathbf{v}_i = \sigma_i\,\mathbf{u}_i$"),
    (T_R2[0], r"$A_2 = \sigma_1\mathbf{u}_1\mathbf{v}_1^{\top} + \sigma_2\mathbf{u}_2\mathbf{v}_2^{\top}$"),
    (T_R1[0], r"$A_1 = \sigma_1\mathbf{u}_1\mathbf{v}_1^{\top}$"),
    (T_BACK[0] + 0.4, r"$\lVert \mathbf{x} \rVert = 1$"),
]


def sub_at(t):
    k = max(i for i, (at, _) in enumerate(SUBS) if t >= at)
    return k, span(t, SUBS[k][0], SUBS[k][0] + 1.0) if k else 1.0


def strip(t, active):
    glow = {k: 0.0 for k in PARTS}
    for key, (a, b) in (("V", T_V), ("S", T_S), ("U", T_U), ("S", (T_R2[0], T_R1[1]))):
        glow[key] = max(glow[key], span(t, a - 0.5, a) - span(t, b + 0.4, b + 0.9))
    cols = {PARTS[k]: mix(DIM, GOLD, glow[k]) for k in PARTS}
    sx.tex(EQ, W / 2, 62, 34, INK, "center", colors=cols)
    k, u = sub_at(t)
    y = 100
    if u < 0.5:                                         # the old line out, then the new one in
        sx.tex(SUBS[k - 1][1], W / 2, y, 18, DIM, "center", opacity=100 * (1 - 2 * u))
    else:
        sx.tex(SUBS[k][1], W / 2, y, 18, DIM, "center", opacity=100 * min(1.0, 2 * u - 1))


def matrix_label():
    rows = r"\\".join(" & ".join(f"{int(v)}" for v in r) for r in A)
    sx.tex(rf"$A = \begin{{pmatrix}} {rows} \end{{pmatrix}}$", 40, 498, 15, DIM)


# ---------------------------------------------------------------- the side panel: a picture at rank k
def k_at(t):
    down = span(t, T_R2[0], T_R1[1])
    up = span(t, T_BACK[0], T_BACK[1])
    x = (1 - down) + up * down
    return int(round(np.exp(np.log(K_FULL) * min(1.0, x))))


def panel(t):
    a = span(t, *PANEL_IN) - span(t, *PANEL_OUT)
    if a < 0.01:
        return
    x0, y0, s = 640, 152, 236
    k = k_at(t)
    img = rank_k(k)
    rgb = sx.cmap(np.clip(img, 0, 1), 0, 1, STOPS).astype(np.uint8)
    rgba = np.dstack([rgb, np.full(img.shape, int(255 * a), np.uint8)])
    sx.image(rgba, x0, y0, s, s, "panel", smooth=True)
    h = sx.rect(x0, y0, s, s, fill=None, stroke=FAINT, width=0.6)
    sx.opacity(h, 100 * a)
    sx.tex(r"$A_k = \sum_{i \le k} \sigma_i\,\mathbf{u}_i\mathbf{v}_i^{\top}$", x0, y0 - 14, 16, DIM, opacity=100 * a)
    sx.tex(rf"$k = {k}$", x0 + s, y0 - 14, 16, GOLD, "right", opacity=100 * a)
    # the singular values of the picture, log scale, the first k lit
    n, bw, by, bh = K_FULL, s / K_FULL, y0 + s + 66, 46
    lv = np.log10(IS[:n])
    hgt = (lv - lv.min() + 0.15) / (lv.max() - lv.min() + 0.15) * bh
    for i in range(n):
        h = sx.rect(x0 + i * bw + 0.6, by - hgt[i], bw - 1.2, hgt[i], fill=GOLD if i < k else FAINT, stroke=None)
        sx.opacity(h, 100 * a)
    sx.tex(r"$\sigma_i$", x0 - 6, by - bh / 2, 14, DIM, "right", opacity=100 * a)


def scene(t):
    t = t * SECONDS
    sx.rect(0, 0, W, H, fill=BG, stroke=None)
    active = scene3d(t)
    strip(t, active)
    matrix_label()
    panel(t)


sx.finish("glow", bloom=0.55, bloom_threshold=0.6, bloom_radius=18, vignette=0.35)
sx.Anim("hero-svd", W, H, scene=scene, duration=SECONDS, fps=FPS, motion_blur=0.5, blur_samples=4).mp4(bg=BG, workers=8, crf=16)

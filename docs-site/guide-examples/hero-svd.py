import re
from pathlib import Path

import numpy as np
from splinx import draw as sx
# lint-ok: the grid, the logo and the moving labels cross each other on purpose; text sits on its own plates

# The singular value decomposition of a 2×2 matrix, shown on the plane: a dense grid, the basis vectors, the unit
# circle and the Splinx sphinx (the app's own logo line). A acts in one go; then the plane is rewound and A = U Σ Vᵀ is
# applied one factor at a time (each matrix written out, the active one lit), the result is lifted off in 3D and lands
# exactly on A's, a few facts follow (σ_i from AᵀA, the determinant as an area), the smallest σ goes to zero (rank 1)
# and the plane unwinds to where it began, so the clip loops. Every number is computed here with numpy.
W, H, FPS, SECONDS = 960, 540, 30, 40.0
# Splinx's own colours (the app's dark theme and the docs): ink-blue ground, muted ink grid, lavender-blue accents
BG, PANEL, INK, DIM, SOFT = "#0B0A1F", "#141938", "#E8EAF6", "#9AA0C0", "#5A6190"
GRID_MAJOR, GRID_MINOR, AXIS, REF = "#2A3262", "#1B2046", "#6B7299", "#17193A"
LOGO_DEEP, LOGO_LIGHT = "#3F61EE", "#5EC3F9"             # the app icon's blues
CYAN, PALE, BLUE = "#4AE0FF", "#C3CBFF", "#5366E0"        # v1 → σ1 u1, v2 → σ2 u2, the unit square
COL = {"A": INK, "U": "#7C8CFF", "S": "#E8590C", "V": "#1EAAF3"}   # each factor its own hue

A = np.array([[1.0, 0.0], [1.0, 1.5]])


def rot(th):
    c, s = np.cos(th), np.sin(th)
    return np.array([[c, -s], [s, c]])


def svd2(M):
    """U, σ, V as proper rotations (det +1), the sign of the pair (u_i, v_i) chosen for the smaller turns."""
    U, s, Vt = np.linalg.svd(M)
    if np.linalg.det(U) < 0:
        U[:, 1] *= -1
        Vt[1] *= -1
    ang = lambda R: np.arctan2(R[1, 0], R[0, 0])  # noqa: E731
    flips = [(U * f, Vt.T * f) for f in (1, -1)]
    U, V = min(flips, key=lambda uv: max(abs(ang(uv[0])), abs(ang(uv[1]))))
    return U, s, V, ang(U), ang(V.T)


U, SIG, V, TH_U, TH_VT = svd2(A)
assert np.allclose(U @ np.diag(SIG) @ V.T, A) and np.allclose(rot(TH_U), U) and np.allclose(rot(TH_VT), V.T)
LAM = np.linalg.eigvalsh(A.T @ A)[::-1]
assert np.allclose(np.sqrt(LAM), SIG)


# ---------------------------------------------------------------- the Splinx logo: the sphinx head as one line
def logo_line():
    """The app's logo line (crates/ui-egui/src/home.rs, LOGO), centred and scaled to fit inside the unit circle."""
    src = (Path(sx.__file__).resolve().parents[3] / "crates" / "ui-egui" / "src" / "home.rs").read_text()
    i = src.index("= [", src.index("const LOGO"))
    P = np.array(re.findall(r"\[\s*(-?[\d.]+)\s*,\s*(-?[\d.]+)\s*\]", src[i:src.index("\n];", i)]), float)
    P[:, 1] *= -1                                         # y up
    P -= (P.min(0) + P.max(0)) / 2
    return P * 0.86 / np.linalg.norm(P, axis=1).max()


LOGO = logo_line()
CIRCLE = np.c_[np.cos(np.linspace(0, 2 * np.pi, 241)), np.sin(np.linspace(0, 2 * np.pi, 241))]
SQUARE = np.array([[0, 0], [1, 0], [1, 1], [0, 1.0]])


# ---------------------------------------------------------------- timeline (seconds)
def ease(x):
    x = np.clip(x, 0.0, 1.0)
    return x * x * x * (x * (6 * x - 15) + 10)


def span(t, a, b):
    return float(ease((t - a) / (b - a)))


def window(t, a, b, fade=0.6):
    """1 between a and b, eased in and out over ``fade`` s."""
    return span(t, a - fade, a) - span(t, b, b + fade)


T_A, T_REW = (2.5, 5.5), (7.4, 9.4)
T_V, T_S, T_U = (10.0, 13.0), (13.8, 16.8), (17.6, 20.6)
T_LIFT, T_LAND, T_TILT_BACK = (21.6, 23.0), (23.6, 24.8), (25.4, 26.9)
T_R1, T_BACK = (31.0, 33.4), (34.4, 37.6)
PANEL_IN, PANEL_OUT = (29.6, 30.8), (37.6, 38.8)


def plane_matrix(t):
    """The matrix acting on the plane at time t."""
    if t < T_REW[0]:
        s = span(t, *T_A)
        return (1 - s) * np.eye(2) + s * A                # A in one go: the straight blend keeps grid lines even
    if t < T_V[0]:
        s = span(t, *T_REW)
        return (1 - s) * A + s * np.eye(2)
    if t < T_S[0]:
        return rot(span(t, *T_V) * TH_VT)
    if t < T_U[0]:
        return np.diag(1 + (SIG - 1) * span(t, *T_S)) @ V.T
    if t < T_R1[0]:
        return rot(span(t, *T_U) * TH_U) @ np.diag(SIG) @ V.T
    if t < T_BACK[0]:
        return U @ np.diag(SIG * [1, 1 - span(t, *T_R1)]) @ V.T
    s = span(t, *T_BACK)                                  # unwind: both turns undone while σ return to 1
    d = np.array([SIG[0], 0.0]) * (1 - s) + s
    return rot((1 - s) * TH_U) @ np.diag(d) @ rot((1 - s) * TH_VT)


# ---------------------------------------------------------------- the camera: a flat plane, tilted into 3D once
CX, CY, PPU = W / 2, 308.0, 80.0


def camera(t):
    tilt = span(t, T_LIFT[0] - 0.4, T_LIFT[1]) - span(t, *T_TILT_BACK)
    side = span(t, *PANEL_IN) - span(t, *PANEL_OUT)       # the plane moves left while the image panel is out
    return np.radians(56 * tilt), np.radians(-24 * tilt), 1 - 0.12 * tilt, -150 * side


def project(P, cam, z=0.0):
    """Plane points (n, 2) at height z to the page: turned by the yaw, tilted back, orthographic."""
    tilt, yaw, k, dx = cam
    Q = np.asarray(P, float) @ rot(yaw).T
    y = Q[:, 1] * np.cos(tilt) + z * np.sin(tilt)
    return np.c_[CX + dx + PPU * k * Q[:, 0], CY - PPU * k * y]


# ---------------------------------------------------------------- drawing helpers
def hexrgb(c):
    return np.array([int(c[i:i + 2], 16) for i in (1, 3, 5)], float)


def mix(a, b, u):
    r = hexrgb(a) + (hexrgb(b) - hexrgb(a)) * float(np.clip(u, 0, 1))
    return "#%02X%02X%02X" % tuple(int(round(v)) for v in r)


def grid_segments(M, cam, step, R=16.0, skip=None):
    segs = []
    for k in np.arange(-R, R + 1e-9, step):
        if skip is not None and abs(k / skip - round(k / skip)) < 1e-9:
            continue
        for P in (np.array([[k, -R], [k, R]]), np.array([[-R, k], [R, k]])):
            segs.append(project(P @ M.T, cam))
    return segs


def arrow(p, q, col, w=2.2, op=100, glow=False):
    d = q - p
    n = np.hypot(*d)
    if n < 2:
        return
    u = d / n
    head = min(12.0, 0.4 * n)
    base = q - u * head * 0.85
    perp = np.array([-u[1], u[0]])
    sx.line(*p, *base, stroke=col, width=w, cap="round", opacity=op, glow=glow and {"size": 6, "opacity": 60})
    sx.poly(np.array([q, q - u * head + perp * head * 0.38, q - u * head - perp * head * 0.38]), closed=True,
            fill=col, stroke=None, opacity=op)


def label_at(p, q, s, col, op, size=17, gap=20):
    if op < 0.02:
        return
    d = q - p
    n = np.hypot(*d)
    off = d / n * gap if n > 1 else np.array([0.0, -gap])
    sx.tex(s, q[0] + off[0], q[1] + off[1] + size * 0.33, size, col, "center", opacity=100 * min(1.0, op))


def plate(x, y, w, h, op=88):
    sx.rect(x, y, w, h, radius=14, fill=PANEL, stroke=None, opacity=op, blur=10)


# ---------------------------------------------------------------- the plane
NAMES = [(T_V[1] - 0.2, r"\mathbf{e}_%d"), (T_S[1] - 0.2, r"\sigma_%d\mathbf{e}_%d"),
         (T_U[1] - 0.2, r"\sigma_%d\mathbf{u}_%d"), (1e9, None)]


def vec_name(t):
    prev = r"\mathbf{v}_%d"
    for at, name in NAMES:
        if t < at:
            return prev, name, span(t, at - 0.6, at) if name else 0.0
        prev = name
    return prev, prev, 0.0


def plane(t):
    M = plane_matrix(t)
    cam = camera(t)
    I = np.eye(2)
    # the faint copy of the original grid, for reference
    sx.multi(grid_segments(I, cam, 1.0), stroke=REF, width=0.6)
    # the unit square and its image: area |det M|
    sq = window(t, -1.0, T_REW[0] + 0.4) + window(t, 28.6, 30.8) + span(t, T_BACK[1] - 1.0, T_BACK[1] + 0.2)
    if sq > 0.01:
        sx.poly(project(SQUARE @ M.T, cam), closed=True, fill=BLUE, stroke=BLUE, width=0.8, opacity=22 * sq)
    # the moving grid: minor lines, major lines, the axes
    # a plane squeezed towards a line packs its grid lines into a bright band: they thin out as it collapses
    thin = 0.25 + 0.75 * min(1.0, np.linalg.svd(M, compute_uv=False)[1] / 0.35)
    sx.multi(grid_segments(M, cam, 0.5, skip=1.0), stroke=GRID_MINOR, width=0.6, opacity=100 * thin)
    sx.multi(grid_segments(M, cam, 1.0, skip=None), stroke=GRID_MAJOR, width=0.9, opacity=100 * thin)
    for e in I:
        P = project(np.array([-16 * e, 16 * e]) @ M.T, cam)
        sx.line(*P[0], *P[1], stroke=AXIS, width=1.2)
    # A's result, kept from the first pass as a target the factors must reach; lifted off and landed in 3D
    target = window(t, T_REW[0], T_BACK[0] - 0.4, 0.8)
    lift = 1.5 * (span(t, *T_LIFT) - span(t, *T_LAND))
    if target > 0.01:
        up = lift / 1.5                                  # 0 on the plane, 1 at the top of the lift
        sx.poly(project(LOGO @ A.T, cam, lift), stroke=INK, width=1.0 + 0.4 * up, dash=[4, 3],
                opacity=(32 + 63 * up) * target, glow=up > 0.05 and {"size": 6, "opacity": 60 * up})
        sx.poly(project(CIRCLE @ A.T, cam, lift), stroke=INK, width=0.8 + 0.4 * up, dash=[4, 3],
                opacity=(30 + 60 * up) * target)
    # the unit circle and the logo, carried by M
    flash = window(t, T_LAND[1] - 0.1, T_LAND[1] + 0.3, 0.4)
    sx.poly(project(CIRCLE @ M.T, cam), stroke=INK, width=1.1, opacity=85)
    logo = project(LOGO @ M.T, cam)
    sx.poly(logo, stroke=LOGO_DEEP, width=3.2 + 1.2 * flash, glow={"size": 10 + 10 * flash, "opacity": 80})
    sx.poly(logo, stroke=mix(LOGO_LIGHT, "#FFFFFF", 0.6 * flash), width=1.1)
    o = project(np.zeros((1, 2)), cam)[0]
    # the basis vectors, quieter while the singular vectors are out
    vecs = window(t, T_REW[0] + 0.6, T_BACK[0] + 1.2, 0.8)
    basis_op = 100 - 65 * vecs
    hat_op = 1 - window(t, T_REW[1], T_BACK[1] - 0.6, 0.6)
    for k, name in ((0, r"$\hat{\imath}$"), (1, r"$\hat{\jmath}$")):
        q = project((M @ I[k])[None], cam)[0]
        arrow(o, q, INK, 2.0, basis_op)
        label_at(o, q, name, INK, hat_op * basis_op / 100, 18, 17)
    # the singular vectors: v_i, carried to σ_i u_i
    if vecs > 0.01:
        fade = [1.0, 1 - span(t, T_R1[0], T_R1[0] + 1.0)]
        a_name, b_name, u = vec_name(t)
        for i, col in ((0, CYAN), (1, PALE)):
            op = vecs * fade[i]
            if op < 0.01:
                continue
            q = project((M @ V[:, i])[None], cam)[0]
            arrow(o, q, col, 2.6, 100 * op, glow=True)
            label_at(o, q, "$" + a_name % ((i + 1,) * a_name.count("%d")) + "$", col, op * (1 - u))
            if b_name:
                label_at(o, q, "$" + b_name % ((i + 1,) * b_name.count("%d")) + "$", col, op * u)
    # the two layers named while they are apart
    tag = window(t, T_LIFT[0] + 1.1, T_LAND[0], 0.35)       # only while the layers are well apart
    if tag > 0.01:
        far = np.array([[np.cos(0.35), np.sin(0.35)]])     # a point of the unit circle, right of the logo
        p = project(far @ A.T, cam, lift)[0]
        sx.tex(r"$A\mathbf{x}$", p[0] + 22, p[1], 19, INK, opacity=100 * tag)
        q = project(far @ M.T, cam)[0]
        sx.tex(r"$U\Sigma V^{\top}\mathbf{x}$", q[0] + 22, q[1] + 8, 19, LOGO_LIGHT, opacity=100 * tag)


# ---------------------------------------------------------------- the equation strip: A = U Σ Vᵀ, written out
def bmat(M, fmt="{:.2f}"):
    rows = r" \\ ".join(" & ".join(fmt.format(v + 0.0) for v in r) for r in np.round(M, 2))
    return r"$\begin{bmatrix} " + rows + r" \end{bmatrix}$"


def num(v):
    return f"{v:g}"


MATS = [("A", bmat(A, "{:g}"), "$A$"), ("=", "$=$", None), ("U", bmat(U), "$U$"),
        ("S", bmat(np.diag(SIG)), r"$\Sigma$"), ("V", bmat(V.T), r"$V^{\top}$")]
SIZE, GAP = 21, 14


def strip(t):
    # how far the factorisation is written out (it arrives with the rewind and leaves as the plane unwinds)
    shown = span(t, T_REW[0] - 0.4, T_REW[0] + 1.0) - span(t, T_BACK[0] + 0.6, T_BACK[0] + 2.0)
    lit = {"A": window(t, T_A[0], T_A[1] + 0.3, 0.5) + window(t, T_LAND[0], T_LAND[1] + 0.6, 0.4),
           "V": window(t, *T_V, 0.5), "S": window(t, *T_S, 0.5) + window(t, T_R1[0], T_R1[1] + 0.4, 0.5),
           "U": window(t, *T_U, 0.5)}
    widths = [sx.texw(m, SIZE) for _, m, _ in MATS]
    full = sum(widths) + GAP * (len(MATS) - 1)
    x_full = W / 2 - full / 2
    x_alone = W / 2 - widths[0] / 2
    x = x_alone + (x_full - x_alone) * shown
    plate(x - 26, 12, widths[0] + 52 + (full - widths[0]) * shown, 110, 80)
    y = 60
    for (key, m, name), w in zip(MATS, widths):
        op = 1.0 if key == "A" else float(np.clip((shown - 0.45) / 0.55, 0, 1)) ** 1.5
        if op > 0.01:
            glow = min(1.0, lit.get(key, 0.0))
            hue = COL.get(key, INK)
            base = INK if key in ("A", "=") else mix(SOFT, hue, 0.55)
            col = mix(base, hue if key != "A" else "#FFFFFF", glow)
            sx.tex(m, x + w / 2, y, SIZE, col, "center", valign="middle", opacity=100 * op)
            if name:
                sx.tex(name, x + w / 2, y + 43, 17, mix(DIM, COL[key], 0.5 + 0.5 * glow), "center", opacity=100 * op)
                if glow > 0.02:
                    sx.line(x + 8, y + 51, x + w - 8, y + 51, stroke=COL[key], width=2.0, cap="round",
                            opacity=100 * glow * op, glow={"size": 8, "opacity": 80})
        x += (w + GAP) * (1.0 if key == "A" else shown)


# ---------------------------------------------------------------- one line of maths at a time
S1, S2 = SIG
LINES = [
    (0.0, r"$\mathbf{x} \mapsto A\mathbf{x}$"),
    (T_A[0], r"$A\hat{\imath} = \begin{bmatrix} 1 \\ 1 \end{bmatrix}, \quad A\hat{\jmath} = \begin{bmatrix} 0 \\ 1.5 \end{bmatrix}$"),
    (T_A[1], r"$\text{area of the square} = \lvert \det A \rvert = 1.5$"),
    (T_REW[0], r"$A = U\,\Sigma\,V^{\top}, \qquad U^{\top}U = V^{\top}V = I$"),
    (T_V[0], r"$V^{\top}\ \text{turns}\ \mathbf{v}_i\ \text{onto the axes and keeps every length}$"),
    (T_S[0], rf"$\Sigma\ \text{{only stretches along the axes:}}\ \ \sigma_1 = {S1:.3f},\ \ \sigma_2 = {S2:.3f}$"),
    (T_U[0], r"$U\ \text{turns the axes onto}\ \mathbf{u}_i: \qquad A\mathbf{v}_i = \sigma_i\,\mathbf{u}_i$"),
    (T_LIFT[0], r"$U\,\Sigma\,V^{\top}\mathbf{x} = A\mathbf{x}\ \ \text{for every}\ \mathbf{x}$"),
    (26.9, rf"$\sigma_i = \sqrt{{\lambda_i(A^{{\top}}A)}}, \qquad \lambda_1 = {LAM[0]:.3f},\ \ \lambda_2 = {LAM[1]:.3f}$"),
    (28.6, r"$\lvert \det A \rvert = \sigma_1\sigma_2 = 1.5 = \text{area of the image of the square}$"),
    (T_R1[0], r"$A_1 = \sigma_1\mathbf{u}_1\mathbf{v}_1^{\top}: \ \text{the closest rank-1 matrix}, \ \det A_1 = 0$"),
    (T_BACK[0] + 1.4, r"$\mathbf{x} \mapsto A\mathbf{x}$"),
]
LINE_SIZE, LINE_Y = 19, 494


def line_at(t):
    k = max(i for i, (at, _) in enumerate(LINES) if t >= at)
    return k, span(t, LINES[k][0], LINES[k][0] + 1.0) if k else 1.0


def caption(t):
    k, u = line_at(t)
    old, new = LINES[k - 1][1], LINES[k][1]
    w = max(sx.texw(old, LINE_SIZE) if u < 0.5 else 0, sx.texw(new, LINE_SIZE) if u >= 0.5 else 0)
    w_old, w_new = sx.texw(old, LINE_SIZE), sx.texw(new, LINE_SIZE)
    w = w_old + (w_new - w_old) * u
    plate(W / 2 - w / 2 - 24, LINE_Y - 36, w + 48, 62, 82)
    if u < 0.5:                                           # the old line out, then the new one in
        sx.tex(old, W / 2, LINE_Y, LINE_SIZE, INK, "center", valign="middle", opacity=100 * (1 - 2 * u))
    else:
        sx.tex(new, W / 2, LINE_Y, LINE_SIZE, INK, "center", valign="middle", opacity=100 * min(1.0, 2 * u - 1))


# ---------------------------------------------------------------- the image panel: the app icon at rank k
def icon_svd(n=256):
    """The full-colour app icon (assets/app-icon/splinx-1024.png) over the panel colour, at n × n, and the SVD of
    each of its three channels."""
    from PIL import Image
    f = Path(sx.__file__).resolve().parents[3] / "assets" / "app-icon" / "splinx-1024.png"
    im = Image.open(f).convert("RGBA").resize((n, n), Image.LANCZOS)
    back = Image.new("RGBA", im.size, PANEL)
    back.alpha_composite(im)
    rgb = np.asarray(back.convert("RGB"), float) / 255
    return [np.linalg.svd(rgb[..., c]) for c in range(3)]


ICON = icon_svd()
K_STEPS = [1, 2, 4, 8, 16, 32, 64, 256]                      # 256: the full rank, the icon itself
ENERGY = np.sum([s ** 2 for _, s, _ in ICON], axis=0)       # σ_i² summed over the channels
SHARE = np.cumsum(ENERGY) / ENERGY.sum()
BARS = np.sqrt(ENERGY[:64])
_CACHE = {}


def icon_at(k):
    if k not in _CACHE:
        ch = [(u[:, :k] * s[:k]) @ vt[:k] for u, s, vt in ICON]
        _CACHE[k] = (np.clip(np.dstack(ch), 0, 1) * 255).astype(np.uint8)
    return _CACHE[k]


def k_at(t):
    """Full rank, down to k = 1 as the plane collapses to rank 1, back up as it unwinds."""
    x = 1 - span(t, T_R1[0], T_R1[1] - 0.3) + span(t, T_BACK[0], T_BACK[1] - 0.3)
    return K_STEPS[int(round(np.clip(x, 0, 1) * (len(K_STEPS) - 1)))]


def panel(t):
    a = span(t, *PANEL_IN) - span(t, *PANEL_OUT)
    if a < 0.01:
        return
    x0, y0, s = 688, 196, 212
    plate(x0 - 22, 136, s + 44, 316, 86 * a)
    sx.tex(r"$A_k = \sum_{i \le k} \sigma_i\,\mathbf{u}_i\mathbf{v}_i^{\top}$", x0 + s / 2, 160, 17, INK, "center",
           valign="middle", opacity=100 * a)
    k = k_at(t)
    sx.tex(rf"$k = {k}$", x0, 184, 16, CYAN, valign="middle", opacity=100 * a)
    sx.tex(rf"$\textstyle\sum_{{i \le k}}\sigma_i^2 \big/ \sum_i \sigma_i^2 = {100 * SHARE[k - 1]:.1f}\%$", x0 + s, 184, 13,
           DIM, "right", valign="middle", opacity=100 * a)
    img = icon_at(k)
    sx.image(np.dstack([img, np.full(img.shape[:2], int(255 * a), np.uint8)]), x0, y0, s, s, "icon", smooth=True)
    # the singular values (all three channels), log scale, the first k lit
    n, by, bh = len(BARS), y0 + s + 38, 26
    lv = np.log10(BARS)
    hgt = (lv - lv.min() + 0.12) / (lv.max() - lv.min() + 0.12) * bh
    bw = s / n
    for i in range(n):
        sx.rect(x0 + i * bw + 0.4, by - hgt[i], bw - 0.8, hgt[i], fill=COL["V"] if i < k else GRID_MAJOR, stroke=None,
                opacity=100 * a)
    sx.tex(r"$\sigma_i$", x0 - 6, by - bh / 2, 13, DIM, "right", valign="middle", opacity=100 * a)



def scene(t):
    t = t * SECONDS
    sx.rect(0, 0, W, H, fill=BG, stroke=None)
    plane(t)
    panel(t)
    strip(t)
    caption(t)


sx.finish("glow", bloom=0.5, bloom_threshold=0.62, bloom_radius=16, vignette=0.4)
sx.Anim("hero-svd", W, H, scene=scene, duration=SECONDS, fps=FPS, motion_blur=0.5, blur_samples=4).mp4(bg=BG, workers=8, crf=16)

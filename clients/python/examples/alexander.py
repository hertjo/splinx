"""The Alexander horned sphere, grown level by level: a wireframe that fills in as the camera dives into the clasps.

Run:  python alexander.py [out_dir]      PDF frames out_dir/alexander-1.pdf ... -300.pdf (default ./alexander)
      FRAMES=1,150,300 python alexander.py [out_dir]   only these frames, with a layout check
      RES=3.2 python alexander.py [out_dir]          sharper shading (raster pixels per pt; default 2)

An animated WebP (what the README uses: 1440 px, full colour), from frames rendered with RES=3.2:
      for f in out_dir/alexander-*.pdf; do pdftoppm -r 216 -png -singlefile "$f" "${f%.pdf}"; done
      img2webp -loop 0 -lossy -q 85 -m 6 $(for k in $(seq 1 299); do echo -d 40 out_dir/alexander-$k.png; done) \
        -d 1500 out_dir/alexander-300.png -o alexander.webp

A GIF from the frames (720 px wide, 25 fps, the last frame held):
      for f in out_dir/alexander-*.pdf; do pdftoppm -r 108 -png -singlefile "$f" "${f%.pdf}"; done
      ffmpeg -framerate 25 -i out_dir/alexander-%d.png -vf "tpad=stop_mode=clone:stop_duration=1.2,split[a][b];\
        [a]palettegen=max_colors=64[p];[b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle" \
        -loop 0 alexander.gif && gifsicle -O3 -b alexander.gif

The construction
----------------
Alexander's sphere starts as a ball from which two horns grow and curl towards each other, so together they form
a near-loop with a small *gap* between their tips. Inside the gap each tip sprouts two smaller horns, which again
curl round into a near-loop, and the two new near-loops are *linked* like the links of a chain (a clasp). Each of
those loops has a gap of its own, at the centre of the loop it is linked with, and the process repeats forever.
The limit S is a topological sphere, but its outside is not simply connected: a loop around the base of a horn
can't be pulled off, because every clasp holds it.

Here the horns are drawn to depth 8 (levels 0-7). A clasp of size r around a gap at g with axis e is a Hopf pair
of circles

    A: centre g - r/2 e, radius r, in the plane (e, n)
    B: centre g + r/2 e, radius r, in the plane (e, e x n)

Each circle passes through the other's centre and every point of one is at distance r from the other, so tubes
thinner than r/2 never touch. Loop A's gap sits at B's centre (threaded through B) and vice versa; near a gap the
horns straighten onto the gap's axis. The child clasps, of size r' = 0.45 r, live in those gaps, turned by 45
degrees about their axis. Horns are tubes around these centrelines with rotation-minimising (parallel transport)
frames; their radius tapers from 0.22 r to the child's 0.22 r'.

Drawing: every tube goes through sx.Scene3D's z-buffer, so the mesh lines are cut where hidden. The shaded image
fades in (its alpha channel is scaled) while the mesh lines thin out and turn from navy to fine white lines.
"""
from __future__ import annotations

import os
import sys

import numpy as np

from splinx import draw as sx

# ---------------------------------------------------------------- parameters
W, H = 480, 320                 # pt; rasterised at 108 dpi this is 720 x 480 px
N_FRAMES = 300                  # 12 s at 25 fps
DEPTH = 8                       # horn levels 0..7
SCALE = 0.45                    # child clasp size / parent clasp size
THICK = 0.22                    # tube radius / loop radius
R0 = 2.0                        # radius of the first near-loop
BALL = 1.05                     # radius of the ball the first horns grow from

NAVY, BLUE = "#1B2A4A", "#3B5BDB"
STOPS = [(0.0, "#2A3F82"), (0.3, "#3B5BDB"), (0.65, "#8E9EF0"), (0.85, "#C9D0F8"), (1.0, "#F2F4FC")]
TEXT, SOFT = "#2A3350", "#6E7590"
SHADE = 0.55


# ---------------------------------------------------------------- small helpers
def unit(v):
    v = np.asarray(v, float)
    return v / np.linalg.norm(v, axis=-1, keepdims=True)


def smooth(x):
    """Smoothstep on [0, 1], clamped."""
    x = np.clip(x, 0.0, 1.0)
    return x * x * (3 - 2 * x)


def ramp(t, a, b):
    return smooth((t - a) / (b - a))


def mix(c0, c1, u):
    a = np.array([int(c0[i:i + 2], 16) for i in (1, 3, 5)], float)
    b = np.array([int(c1[i:i + 2], 16) for i in (1, 3, 5)], float)
    r, g, bl = (a + (b - a) * u).round().astype(int)
    return f"#{r:02X}{g:02X}{bl:02X}"


# ---------------------------------------------------------------- tubes
class Horn:
    """A tube around a centreline c(sigma), sigma in [0, 1], with radius rho(sigma) and parallel-transport frames.

    ``grid(p)`` returns the tube grown up to sigma = p, closed by a round cap: arrays X, Y, Z of shape
    (n_s + cap, n_theta + 1) and the colour parameter of every row.
    """

    def __init__(self, curve, radius, level, n_s, n_t, start_normal=None):
        self.curve, self.radius, self.level = curve, radius, level
        self.n_s, self.n_t = n_s, n_t
        # frames on a fine sampling, transported along the curve (double-reflection method)
        s = np.linspace(0, 1, 400)
        C = curve(s)
        T = unit(np.gradient(C, axis=0))
        N = np.zeros_like(C)
        n0 = np.cross(T[0], start_normal if start_normal is not None else [0.3, 0.5, 0.8])
        N[0] = unit(np.cross(n0, T[0]))
        for i in range(len(s) - 1):
            v1 = C[i + 1] - C[i]
            c1 = v1 @ v1
            rL = N[i] - (2 / c1) * (v1 @ N[i]) * v1
            tL = T[i] - (2 / c1) * (v1 @ T[i]) * v1
            v2 = T[i + 1] - tL
            c2 = v2 @ v2
            N[i + 1] = rL - (2 / c2) * (v2 @ rL) * v2 if c2 > 1e-18 else rL
        self._s, self._T, self._N = s, T, N

    def frame(self, sig):
        T = unit(np.stack([np.interp(sig, self._s, self._T[:, i]) for i in range(3)], -1))
        N = np.stack([np.interp(sig, self._s, self._N[:, i]) for i in range(3)], -1)
        N = unit(N - (N * T).sum(-1, keepdims=True) * T)
        return T, N, np.cross(T, N)

    def rings(self, sig, th):
        """Points (len(sig), len(th), 3) on the tube."""
        C = self.curve(sig)
        T, N, B = self.frame(sig)
        rho = self.radius(sig)[:, None, None]
        ct, st = np.cos(th)[None, :, None], np.sin(th)[None, :, None]
        return C[:, None, :] + rho * (ct * N[:, None, :] + st * B[:, None, :])

    def grid(self, p, cap=5):
        th = np.linspace(0, 2 * np.pi, self.n_t + 1)
        sig = np.linspace(0, p, max(3, int(np.ceil(self.n_s * p)) + 1))
        P = self.rings(sig, th)
        # the cap: a hemisphere of the end radius, along the end tangent
        T, N, B = self.frame(np.array([p]))
        c, rho = self.curve(np.array([p]))[0], self.radius(np.array([p]))[0]
        a = np.linspace(0, np.pi / 2, cap + 1)[1:]
        cs = c + rho * np.sin(a)[:, None] * T[0]
        rr = rho * np.cos(a)
        Pc = cs[:, None, :] + rr[:, None, None] * (np.cos(th)[None, :, None] * N[0] + np.sin(th)[None, :, None] * B[0])
        P = np.concatenate([P, Pc], 0)
        sig_all = np.r_[sig, np.full(cap, p)]
        return P[..., 0], P[..., 1], P[..., 2], sig_all


def loop_horns(c, r, u, v, h_tip, level, rho0, rho1, n_s, n_t, root=False):
    """The two horns of a near-loop: the circle c + r (cos phi u + sin phi v), from phi = pi (where they start)
    round both sides towards the gap at c + r u. Near the gap the curve straightens onto the gap's tangent line, so
    the tips end at c + r u -/+ h_tip v, pointing along -/+ v into the gap."""
    phi_end = np.arcsin(min(h_tip / r, 0.98))
    horns = []
    for sgn in (1.0, -1.0):
        def curve(s, sgn=sgn):
            s = np.atleast_1d(s)
            phi = np.pi + (phi_end - np.pi) * s
            w = smooth((1.0 - (phi - phi_end) / 1.1))             # 0 far from the gap, 1 at the tip
            x = r * np.cos(phi) + w * r * (1 - np.cos(phi))        # x = r on the tangent line
            y = sgn * r * np.sin(phi)
            return c + x[:, None] * u + y[:, None] * v

        def radius(s):
            s = np.atleast_1d(s)
            rho = rho0 + (rho1 - rho0) * smooth(s * 1.05)
            if root:  # flare into the ball
                rho = rho + (0.62 * BALL - rho0) * np.exp(-s / 0.07)
            return rho

        horns.append(Horn(curve, radius, level, n_s, n_t, start_normal=np.cross(u, v)))
    return horns


# grid sizes per level: (rows along, columns around)
SIZES = [(90, 30), (64, 26), (48, 22), (40, 20), (34, 18), (28, 16), (24, 14), (22, 12)]


def build():
    """All horns, as (level, parent index or -1, Horn), the clasp centres per level, and the bounding box."""
    out, clasps = [], []
    z = np.array([0, 0, 1.0])
    x = np.array([1.0, 0, 0])
    y = np.array([0, 1.0, 0])
    c0 = np.zeros(3)
    r1 = SCALE * R0
    # the ball sits at the bottom of the first loop
    root = loop_horns(c0, R0, z, x, 1.5 * r1, 0, THICK * R0, THICK * r1, *SIZES[0], root=True)
    for hrn in root:
        out.append((0, -1, hrn))

    def clasp(g, e, n, r, level, parents):
        """Two linked near-loops of size r around the gap at g with axis e (from parents[0]'s tip to
        parents[1]'s tip); loop A lies in the plane (e, n)."""
        clasps.append((level, g, r))
        m = np.cross(e, n)
        rc = SCALE * r
        for cen, u, v, par in ((g - r / 2 * e, e, n, parents[0]), (g + r / 2 * e, -e, m, parents[1])):
            hs = loop_horns(cen, r, u, v, 1.5 * rc, level, THICK * r, THICK * rc, *SIZES[level])
            idx = []
            for hrn in hs:
                out.append((level, par, hrn))
                idx.append(len(out) - 1)
            if level + 1 < DEPTH:
                gap = cen + r * u
                # the tips: idx[1] is at gap - h v, idx[0] at gap + h v; child axis from the first to the second
                k_ = np.cross(u, v)
                n2 = unit(np.cos(np.pi / 4) * u + np.sin(np.pi / 4) * k_)
                clasp(gap, v, n2, rc, level + 1, (idx[1], idx[0]))

    clasp(c0 + R0 * z, x, unit(y + z), r1, 1, (1, 0))
    pts = np.concatenate([h.curve(np.linspace(0, 1, 50)) for _, _, h in out])
    lo, hi = pts.min(0) - 0.5, pts.max(0) + 0.5
    mid, half = (lo + hi) / 2, (hi - lo).max() / 2
    box = tuple((mid[i] - half, mid[i] + half) for i in range(3))
    return out, clasps, box


HORNS, CLASPS, BOX = build()
CENTRE = np.array([0.0, 0.0, 0.25])
BALL_C = np.array([0, 0, -R0 + 0.15])

# ---------------------------------------------------------------- timeline
GROW = [(0.025 + 0.1083 * k, 0.15 + 0.1083 * k) for k in range(DEPTH)]          # level -> (start, end) of growth
FILL = (0.17, 0.85)                                                             # surface alpha 0 -> 1


def growth(level, t):
    a, b = GROW[level]
    return float(ramp(t, a, b))


def level_shown(t):
    return int(sum(growth(k, t) > 0.02 for k in range(DEPTH)))


# the dive: towards a clasp of the last level
def pick_target():
    deep = [(g, r) for lv, g, r in CLASPS if lv == DEPTH - 1]
    # the one nearest the viewer of the final camera
    a, e = np.radians(CAM_END[0]), np.radians(CAM_END[1])
    D = np.array([np.cos(e) * np.cos(a), np.cos(e) * np.sin(a), np.sin(e)])
    return max(deep, key=lambda gr: gr[0] @ D)[0]


# camera keys (t, azimuth, elevation, zoom); the zoom is interpolated on a log scale so the dive feels steady
CAM_KEYS = [(0.0, -72, 16, 1.9), (0.15, -40, 24, 1.0), (0.45, 0, 32, 5.4), (0.75, 40, 40, 29.0), (1.0, 70, 46, 120.0)]
CAM_END = CAM_KEYS[-1][1:]
T_DIVE = 0.15                   # the camera frames the whole loop here, then dives
TARGET = pick_target()
ANCHOR = (0.36 * W, 0.52 * H)   # where the art is centred on the page (keeps the top right free for the formulas)


def camera(t):
    """The camera at time t, shifted so that its look point lands on ANCHOR. The look point moves from the ball to
    the middle of the first loop, then dives: look = T + (base - T) z_dive / z keeps the target T fixed on screen
    while the zoom z grows (a zoom about T)."""
    keys = [(tk, sx.Camera(az, el, np.log(zm))) for tk, az, el, zm in CAM_KEYS]
    c = sx.camera_path(keys, t)
    zoom = float(np.exp(c.zoom))
    base = BALL_C + (CENTRE - BALL_C) * float(ramp(t, 0.04, T_DIVE))
    z_dive = CAM_KEYS[1][3]
    look = base if t <= T_DIVE else TARGET + (base - TARGET) * min(1.0, z_dive / zoom)
    cam = sx.Camera(c.az, c.el, zoom)
    probe = sx.Scene3D(W, H, camera=cam, box=BOX, aspect=(1, 1, 1), fit="sphere", res=0.05)
    qx, qy, _ = probe.proj_local(*look)
    return sx.Camera(c.az, c.el, zoom, (ANCHOR[0] - qx, ANCHOR[1] - qy))


# the right column belongs to the formulas: the art fades out towards it
FADE = (W - 215, W - 140)


def corner_fade(x, y):
    """1 on the art's side of the page, 0 in the formula column, with a soft edge between."""
    return smooth((FADE[1] - np.asarray(x, float)) / (FADE[1] - FADE[0])) + 0 * np.asarray(y, float)


# ---------------------------------------------------------------- drawing
def sphere_grid(n=36, m=48):
    u, v = np.meshgrid(np.linspace(0, np.pi, n), np.linspace(0, 2 * np.pi, m + 1), indexing="ij")
    return (BALL_C[0] + BALL * np.sin(u) * np.cos(v), BALL_C[1] + BALL * np.sin(u) * np.sin(v),
            BALL_C[2] + BALL * np.cos(u))


def colours(level, sig_rows, ncols):
    val = (level + np.asarray(sig_rows)) / DEPTH
    return np.repeat(sx.cmap(val, 0, 1, STOPS)[:, None, :], ncols, 1)


def grid_lines(X, Y, Z, rows, cols, dense=3):
    """Curves along chosen rows (rings) and columns of a grid, densified for clean hidden-line cuts."""
    def dens(a):
        t = np.linspace(0, len(a) - 1, (len(a) - 1) * dense + 1)
        return np.interp(t, np.arange(len(a)), a)
    out = []
    for i in rows:
        out.append((dens(X[i]), dens(Y[i]), dens(Z[i])))
    for j in cols:
        out.append((dens(X[:, j]), dens(Y[:, j]), dens(Z[:, j])))
    return out


def draw_lines(S, curves, col, w, eps, hidden=True, keep=0.6):
    """Curves cut where hidden (``eps``: depth tolerance in box units) and where the corner fade is below ``keep``."""
    segs = []
    for xs, ys, zs in curves:
        if hidden:
            runs = S.visible_runs(xs, ys, zs, eps)
        else:
            qx, qy, _ = S.proj(xs, ys, zs)
            runs = [np.c_[qx, qy]]
        for P in runs:
            ok = np.r_[corner_fade(P[:, 0], P[:, 1]) >= keep, False]
            start = None
            for i, v in enumerate(ok):
                if v and start is None:
                    start = i
                elif not v and start is not None:
                    if i - start > 1:
                        segs.append(P[start:i])
                    start = None
    return sx.multi(segs, stroke=col, width=w, fill=None) if segs else None


def split_mesh(X, Y, Z, rows, cols, radius):
    """Grid lines in two sets, every other ring and column ("major") and the rest ("minor")."""
    return (grid_lines(X, Y, Z, rows[1::2], cols[::2]), grid_lines(X, Y, Z, rows[::2], cols[1::2]), radius)


def scene(t, check=False):
    S = sx.Scene3D(W, H, camera=camera(t), box=BOX, aspect=(1, 1, 1), fit="sphere", res=float(os.environ.get("RES", 2.0)), margin=10)
    fill = float(ramp(t, *FILL))
    span = BOX[0][1] - BOX[0][0]               # world units per box unit (the box has aspect 1)
    pixel = 1.0 / (S.s * S.res)                # one z-buffer pixel in box units

    # 1. every surface into the z-buffer (opaque), keeping the mesh lines of each
    meshes = []
    X, Y, Z = sphere_grid()
    S.surface(X, Y, Z, colors=colours(0, np.zeros(X.shape[0]), X.shape[1]), shade=SHADE, smooth=(1, 1))
    meshes.append(split_mesh(X, Y, Z, list(range(3, X.shape[0] - 1, 3)), list(range(0, X.shape[1] - 1, 3)), BALL))
    for level, _, hrn in HORNS:
        p = growth(level, t)
        if p <= 0.004:
            continue
        X, Y, Z, sig = hrn.grid(p)
        S.surface(X, Y, Z, colors=colours(level, sig, X.shape[1]), shade=SHADE, smooth=(1, 1))
        step = max(1, int(round(hrn.n_s / 12)))
        rows = [i for i in range(X.shape[0] - 5) if i % step == 0][1:]
        cols = list(range(0, X.shape[1] - 1, 2 if level < 3 else 3))
        meshes.append(split_mesh(X, Y, Z, rows, cols, THICK * R0 * SCALE ** level))

    # 2. the hidden half of the wireframe, faint, under the (fading-in) image
    back = (1 - fill) ** 1.5
    if back > 0.02:
        h = draw_lines(S, [c for a, b, _ in meshes for c in a + b], mix(NAVY, "#FFFFFF", 0.8), 0.3, 0, hidden=False)
        if h is not None:
            sx.opacity(h, 100 * back)

    # 3. the shaded surface, fading in (and fading out around the formulas)
    if fill > 0.003:
        yy, xx = np.mgrid[0:S.img.shape[0], 0:S.img.shape[1]]
        a = S.img[..., 3] * fill * corner_fade((xx + 0.5) / S.res, (yy + 0.5) / S.res)
        S.img[..., 3] = a.astype(np.uint8)
        S.place()

    # 4. the visible mesh lines: navy and firm at first, then fine white lines on the glossy surface
    col = mix(NAVY, "#FFFFFF", float(ramp(t, 0.45, 0.85)))
    w = 0.5 - 0.25 * float(ramp(t, 0.4, 0.9))
    # every other grid line fades out as the surface fills in, leaving a sparse, fine net
    minor = 100 * (1 - float(ramp(t, 0.55, 0.95)))
    major = 100 - 40 * float(ramp(t, 0.6, 0.95))
    for major_curves, minor_curves, radius in meshes:
        # depth tolerance: a fraction of the tube's thickness, but at least a few pixels
        eps = min(0.012, max(0.3 * radius / span, 2.5 * pixel))
        for curves, op in ((major_curves, major), (minor_curves, minor)):
            if op > 1:
                h = draw_lines(S, curves, col, w, eps)
                if h is not None and op < 100:
                    sx.opacity(h, op)

    formulas(t)
    if check:
        for msg in sx.check():
            print(f"  t={t:.2f}: {msg}")


TITLE = r"\textsc{Alexander horned sphere}"
FACTS = (r"$S=\bigcap_{n} S_n,\quad S\cong S^2$",
         r"$\pi_1\!\left(\mathbb{R}^3\setminus \overline{\mathrm{int}\,S}\right)\neq 1$",
         r"$r_{n+1} = 0.45\, r_n$")


def stage(n):
    return r"$S_0 = \partial B^3$" if n == 0 else rf"$S_{{{n}}}:\ 2^{{{n}}}$ horns"


def formulas(t):
    """The formula block, right-aligned at the top right."""
    x, y = W - 16, 22
    sx.tex(TITLE, x, y, 8.5, TEXT, "right")
    y += 15
    for s in FACTS:
        sx.tex(s, x, y, 7.5, SOFT, "right")
        y += 13
    sx.tex(stage(level_shown(t)), x, y + 3, 7.5, BLUE, "right")


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "alexander"
    os.makedirs(out, exist_ok=True)
    sx.OUT = out
    only = os.environ.get("FRAMES")  # e.g. FRAMES=1,150,300 for a quick look
    n = N_FRAMES
    # typeset every label once up front, so parallel workers find them in the cache
    for s in (TITLE, *FACTS, *(stage(k) for k in range(DEPTH + 1))):
        sx.texw(s, 8.5 if s == TITLE else 7.5)
    if only:
        ks = [int(k) for k in only.split(",")]
        for k in ks:
            sx.single(f"alexander-{k}", W, H, lambda k=k: scene((k - 1) / (n - 1), check=True))
        return
    sx.frames("alexander", n, W, H, lambda k: scene((k - 1) / (n - 1)), workers=int(os.environ.get("WORKERS", 8)))


if __name__ == "__main__":
    main()

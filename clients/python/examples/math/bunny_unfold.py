"""The Stanford bunny as papercraft: bent by the developable flow, cut along its creases into pieces that each lie
flat with little stretch, every piece rolls flat onto its cutting pattern in one smooth motion (sm.unroll: each
triangle turns rigidly, neighbours agree, nothing tears), the patterns glide onto a sheet, and the sheet folds back
up into the bunny.

The bunny is the Stanford 3D Scanning Repository's scan, downloaded once on first run; the flow and the cutting are
kept between runs (@sx.cached).
Run from the app's Script panel to watch it on the timeline, or: python examples/math/bunny_unfold.py (writes figs/*.mp4).
"""
import numpy as np
from splinx import draw as sx
import splinx.math as sm

W, H = 960, 540
th = sm.math_theme()
V0, F = sm.stanford_bunny()
V0 = V0 @ np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float).T   # the scan is y-up; the scene is z-up


@sx.cached
def pieces(V, F):
    """The developable flow's last shape, cut into pieces that flatten with at most 15 % stretch."""
    snaps = sm.developable_flow(V, F, iterations=300, step=0.008, keep=4)
    return snaps[-1], sm.papercraft(snaps[-1], F, tolerance=0.15)


VD, PC = pieces(V0, F)
NP = len(PC)
SPIN_FLAT = 0.62
cam = sx.Scene3D(W, H, camera=sx.orbit(SPIN_FLAT, az0=-100, el=12, zoom=1.15), box=((-1, 1),) * 3, aspect=(1, 1, 1),
                 fit="sphere")
SHEET_ROT = np.c_[cam.R, cam.U, cam.D]                       # the sheet faces the camera
SC = min(4.0 / PC.sheet_size[0], 2.2 / PC.sheet_size[1])

ROLLS, VERTS, FACES, PIECE, OUTLINE = [], [], [], [], []
FRAME, CENT, SHEET_POS = np.zeros((NP, 3, 3)), np.zeros((NP, 3)), np.zeros((NP, 3))
start = 0
for k, pc in enumerate(PC.pieces):
    Vk, Fk, uv = VD[pc["verts"]], pc["F"], pc["uv"]
    U3 = np.c_[uv - uv.mean(0), np.zeros(len(uv))]
    u, _, vt = np.linalg.svd(U3.T @ (Vk - Vk.mean(0)))
    FRAME[k] = (u @ np.diag([1, 1, np.sign(np.linalg.det(u @ vt))]) @ vt).T   # pattern plane fitted to the piece
    CENT[k] = Vk.mean(0)
    ROLLS.append(sm.unroll(Vk, Fk, uv, frame=FRAME[k]))
    m = uv.mean(0)
    SHEET_POS[k] = (PC.sheet[k][0] + m[0]) * SC * cam.R + (PC.sheet[k][1] + m[1]) * SC * cam.U - 0.22 * cam.U
    VERTS.append(Vk)
    FACES.append(Fk + start)
    PIECE.append(np.full(len(Vk), k))
    E = np.sort(np.r_[Fk[:, [0, 1]], Fk[:, [1, 2]], Fk[:, [2, 0]]], 1)
    e, c = np.unique(E, axis=0, return_counts=True)
    OUTLINE.append(e[c == 1] + start)
    start += len(Vk)
VERTS, FACES, PIECE, OUTLINE = (np.concatenate(a) for a in (VERTS, FACES, PIECE, OUTLINE))
UVC = np.concatenate([np.c_[pc["uv"] - pc["uv"].mean(0), np.zeros(len(pc["uv"]))] for pc in PC.pieces])
COLORS = PC.colors()[PIECE]
CENTRE = VD.mean(0)
OFF = 0.35 * (CENT - CENTRE)
ORDER = np.argsort(np.argsort(-CENT[:, 2])) / max(NP - 1, 1)   # top pieces unroll first


def rot_between(A, B, t):
    """Per piece, the rotation a fraction t of the way from A to B."""
    Rr = B @ np.transpose(A, (0, 2, 1))
    ang = np.arccos(np.clip((np.trace(Rr, axis1=1, axis2=2) - 1) / 2, -1, 1))
    ax = np.stack([Rr[:, 2, 1] - Rr[:, 1, 2], Rr[:, 0, 2] - Rr[:, 2, 0], Rr[:, 1, 0] - Rr[:, 0, 1]], 1)
    ax /= np.linalg.norm(ax, axis=1, keepdims=True) + 1e-12
    a = (t * ang)[:, None, None]
    Kx = np.zeros_like(Rr)
    Kx[:, 0, 1], Kx[:, 0, 2], Kx[:, 1, 2] = -ax[:, 2], ax[:, 1], -ax[:, 0]
    Kx -= np.transpose(Kx, (0, 2, 1))
    return (np.eye(3) + np.sin(a) * Kx + (1 - np.cos(a)) * Kx @ Kx) @ A


def ease(x):
    x = np.clip(x, 0, 1)
    return x * x * (3 - 2 * x)


spin = sx.Value(0.0)
apart = sx.Value(0.0)   # pieces drift apart
roll = sx.Value(0.0)    # pieces roll flat (0 → 1, a wave from the top)
sheet = sx.Value(0.0)   # flat pieces glide onto the sheet
seams = sx.Value(1.0)   # the cut lines glow


def geometry():
    e, r, s = apart(), roll(), sheet()
    shrink = 1 / (1 + 0.5 * e)
    if s > 0:
        Rt = rot_between(FRAME, SHEET_ROT, s)
        scale = (1 - s) * shrink + s * SC
        tr = (1 - s) * (CENTRE + (CENT + OFF * e - CENTRE) * shrink) + s * SHEET_POS
        return scale * np.einsum("nij,nj->ni", Rt[PIECE], UVC) + tr[PIECE]
    amount = ease(r * 1.6 - ORDER * 0.6)
    X = np.concatenate([R.at(a) for R, a in zip(ROLLS, amount)]) if r > 0 else VERTS
    return CENTRE + (X + (OFF * e)[PIECE] - CENTRE) * shrink


def scene():
    S = sx.Scene3D(W, H, camera=sx.orbit(spin(), az0=-100, el=12, zoom=1.15), box=((-1, 1),) * 3, aspect=(1, 1, 1),
                   fit="sphere", res=1.5)
    X = geometry()
    sm.draw_mesh(S, X, FACES, colors=COLORS, material="paper", place=False)
    if sheet() < 0.5:
        S.ambient_occlusion(radius=8, reach=0.08, strength=0.45)
    S.place("bunny")
    g = seams()
    if g > 0.02:
        mid = X[OUTLINE].mean(1)
        keep = S.visible(*mid.T, eps=0.02) if sheet() < 0.5 else np.ones(len(mid), bool)
        A, B = X[OUTLINE[keep, 0]], X[OUTLINE[keep, 1]]
        ax, ay, _ = S.proj(*A.T)
        bx, by, _ = S.proj(*B.T)
        sx.multi([np.array([[x0, y0], [x1, y1]]) for x0, y0, x1, y1 in zip(ax, ay, bx, by)], stroke=th.sky,
                 width=0.5 + 0.8 * g, fill=None, glow=True)


def caption():
    r, s = roll(), sheet()
    title = "cut along the creases" if r == 0 and s == 0 else ("rolled flat" if s < 0.5 else "the cutting sheet")
    sx.text(title, 40, 60, 22, th.ink)
    sx.text(f"{NP} pieces, each nearly developable · sm.unroll", 40, 88, 13, th.soft)


sx.background(th.bg)
sx.finish("film", grain=0.1, vignette=0.35, bloom=0.25)
sx.add(scene, caption)
sx.play(spin.to(0.32), duration=4, ease="smooth", label="the pieces")
sx.play(apart.to(1.0), spin.to(0.48), seams.to(0.0), duration=2.5, ease="smooth", label="apart")
sx.play(roll.to(1.0), spin.to(SPIN_FLAT), duration=7, ease="linear", label="roll flat")
sx.play(sheet.to(1.0), duration=3, ease="smooth", label="onto the sheet")
sx.wait(2)
sx.play(sheet.to(0.0), duration=2.5, ease="smooth", label="lift off")
sx.play(roll.to(0.0), duration=5, ease="linear", label="fold up")
sx.play(apart.to(0.0), seams.to(1.0), spin.to(1.0), duration=3, ease="smooth", label="glued")
sx.play(seams.to(0.25), spin.to(1.32), duration=3, ease="smooth")
sx.Anim("bunny_unfold", W, H, fps=30).mp4()   # from the app's Script panel: also its timeline

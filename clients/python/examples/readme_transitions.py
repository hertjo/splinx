"""The README's transitions animation: python examples/readme_transitions.py [out_dir] [mp4_path]
(default docs/images; the MP4 only when its path is given).

Euler's formula, built up with the transitions API: the formula is written with its parts coloured and braced, a
point turns around the unit circle while its sine is traced, the view zooms in and out, the formula morphs glyph by
glyph down to e^{iπ} + 1 = 0, and the plane turns. Frames are rendered by the engine at 2x and encoded as an
animated WebP (cwebp and webpmux), frames that repeat the one before only lengthening it.
"""
import multiprocessing as mp
import os
import shutil
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image

from splinx import draw as sx

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
OUT = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else os.path.join(ROOT, "docs", "images")
MP4 = os.path.abspath(sys.argv[2]) if len(sys.argv) > 2 else None
W, H, FPS, SCALE = 720, 405, 25, 2.0
INK, BLUE, ORANGE, MUTED, GRID = sx.INK, "#0500b5", "#E8862A", sx.MUTED, "#C9CCDA"

# ---------------------------------------------------------------- the stage
P = sx.Plot(48, 112, 250, 250, (-1.5, 1.5), (-1.5, 1.5))          # the complex plane
S = sx.Plot(372, 172, 300, 130, (0, 2 * np.pi), (-1.25, 1.25))    # the sine of the angle
theta = sx.Value(0.0)
# the view zooms in towards the circle as far as keeps every label (formula, braces, ticks, θ) in the frame
ZOOM_CENTER = (381.0, 193.5)
parts = {r"\cos\theta": BLUE, r"i\sin\theta": ORANGE}


def eq(latex, colors=None):
    return lambda: sx.tex(latex, W / 2, 58, 30, anchor="center", colors=colors)


euler = eq(r"$e^{i\theta} = \cos\theta + i\sin\theta$", parts)
at_pi = eq(r"$e^{i\pi} = \cos\pi + i\sin\pi$", {r"\cos\pi": BLUE, r"i\sin\pi": ORANGE})
minus_one = eq(r"$e^{i\pi} = -1$", {"-1": BLUE})
identity = eq(r"$e^{i\pi} + 1 = 0$", {"+ 1": BLUE})
t = np.linspace(0, 2 * np.pi, 240)


def plane():
    P.plane(0.5, 0.5, col=GRID, w=0.6, axes=MUTED, density=90)
    P.line(np.cos(t), np.sin(t), INK, 1.3)


def sine_axes():
    S.frame(xt=[(0, "$0$"), (np.pi, r"$\pi$"), (2 * np.pi, r"$2\pi$")], yt=[(-1, "$-1$"), (1, "$1$")], grid="y",
            xl=r"$\theta$")
    S.line(t, np.sin(t), GRID, 0.9, dash=[2, 2.5])


def turning_point():
    a = theta()
    c, s = np.cos(a), np.sin(a)
    sx.poly(P.P([0, c], [0, s]), stroke=INK, width=1.1, fill=None)
    sx.poly(P.P([0, c], [0, 0]), stroke=BLUE, width=2.4, fill=None)
    sx.poly(P.P([c, c], [0, s]), stroke=ORANGE, width=2.4, fill=None)
    sx.poly([P.P([c], [s])[0], S.P([a], [s])[0]], stroke=GRID, width=0.6, fill=None, dash=[1.5, 2])
    P.dots([c], [s], 4.0, INK)
    S.dots([a], [s], 3.2, ORANGE)
    sx.decimal(a, 672, 140, 13, digits=2, prefix=r"$\theta =$", anchor="right")


def scene():
    sx.sequence(reset=True)
    sx.play(sx.Write(euler), duration=2.2, label="write")
    real = lambda: sx.brace(sx.part(euler, r"\cos\theta"), "bottom", r"\textit{real part}", 11, BLUE, gap=4)
    imag = lambda: sx.brace(sx.part(euler, r"i\sin\theta"), "bottom", r"\textit{imaginary part}", 11, ORANGE, gap=4)
    sx.play(sx.Lagged(sx.Write(real), sx.Write(imag), lag=0.4),
            sx.Lagged(sx.FadeIn(plane, shift=(0, 12)), sx.FadeIn(sine_axes, shift=(0, 12)), lag=0.3), duration=1.8,
            label="parts")
    sx.add(turning_point)
    trace = sx.TracedPath(lambda: S.P([theta()], [np.sin(theta())])[0], ORANGE, width=2.2)
    sx.play(theta.to(2 * np.pi), trace,
            sx.Chain(sx.CameraMove(center=ZOOM_CENTER, zoom=1.18),
                     sx.CameraMove(center="canvas", zoom=1.0)), duration=6.0, ease="in_out", label="turn")
    sx.wait(0.4)
    sx.play(theta.to(np.pi), sx.FadeOut(real, shift=(0, 6)), sx.FadeOut(imag, shift=(0, 6)), duration=1.4,
            label="to pi")
    sx.play(sx.Transform(euler, at_pi, match={r"e^{i\theta}": r"e^{i\pi}", r"\cos\theta": r"\cos\pi",
                                              r"i\sin\theta": r"i\sin\pi"}), duration=1.6, label="theta = pi")
    sx.wait(0.4)
    sx.play(sx.Transform(at_pi, minus_one, unmatched="fade"), duration=1.6, label="cos pi = -1")
    sx.wait(0.3)
    sx.play(sx.Transform(minus_one, identity, match={"-1": "+ 1"}, arc={"-1": 170, "*": 0}), duration=1.8,
            label="identity")
    sx.play(sx.Circumscribe(identity, BLUE, pad=7), duration=1.4, label="highlight")

    def turn(x, y, s):
        a = 2 * np.pi * s
        return x * np.cos(a) - y * np.sin(a), x * np.sin(a) + y * np.cos(a)
    sx.play(sx.Homotopy(plane, turn, P), sx.Indicate(identity, scale=1.08, color=BLUE), duration=2.6,
            label="the plane turns")
    sx.wait(1.2)
    return sx.Anim("fig-transitions", W, H, fps=FPS)


# ---------------------------------------------------------------- frames → WebP and MP4
_JOB = None


def _render(ks):
    anim, n, folder = _JOB
    sx._S = None
    s = sx.session()
    try:
        for k in ks:
            r = s.ex("file.new", name=f"f{k}", width=W, height=H, units="Points", backgroundContents="white")
            sx._check.begin(W, H)
            anim.scene(anim.t(k, n))
            s.flush()
            s.call("ui.render", {"path": os.path.join(folder, f"f-{k:05d}.png"), "scale": SCALE})
            s.ex("file.close", index=r["index"])
    finally:
        s.close()
        sx._S = None


def main():
    global _JOB
    for tool in ("cwebp", "webpmux") + (("ffmpeg",) if MP4 else ()):
        if not shutil.which(tool):
            sys.exit(f"needs {tool}")
    anim = scene()
    anim._prepare()
    n = anim.n_frames()
    os.makedirs(OUT, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        _JOB = (anim, n, tmp)
        workers = max(1, min(8, os.cpu_count() or 1))
        with mp.get_context("fork").Pool(workers) as pool:
            pool.map(_render, [list(range(1 + i, n + 1, workers)) for i in range(workers)])
        _JOB = None
        frames = [os.path.join(tmp, f"f-{k:05d}.png") for k in range(1, n + 1)]
        # a frame like the one before only lengthens it (the holds cost nothing)
        runs = []
        for f in frames:
            with open(f, "rb") as fh:
                data = fh.read()
            if runs and runs[-1][1] == data:
                runs[-1][2] += 1
            else:
                runs.append([f, data, 1])
        cmd = ["webpmux"]
        for f, _, count in runs:
            w = f[:-4] + ".webp"
            Image.open(f).convert("RGB").save(f)  # opaque: no alpha channel in the WebP
            subprocess.run(["cwebp", "-quiet", "-q", "76", "-m", "6", f, "-o", w], check=True)
            cmd += ["-frame", w, f"+{round(1000 * count / FPS)}+0+0+0-b"]
        out = os.path.join(OUT, "fig-transitions.webp")
        subprocess.run(cmd + ["-loop", "0", "-o", out], check=True)
        if MP4:
            subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-framerate", str(FPS), "-i",
                            os.path.join(tmp, "f-%05d.png"), "-vf", "format=yuv420p", "-c:v", "libx264", "-crf", "16",
                            "-preset", "slow", "-movflags", "+faststart", MP4], check=True)
    print(f"wrote {out} ({os.path.getsize(out) / 1e6:.1f} MB, {n} frames, {n / FPS:.1f} s)")


if __name__ == "__main__":
    main()

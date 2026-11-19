import os
import numpy as np
from PIL import Image
from splinx import draw as sx
from splinx import scratch

# A smooth-shaded ball spinning about its own axis looks the same in every frame, so anything that changes from
# frame to frame is the drawing's own. A 48-segment ball is rendered here for 30 frames of a quarter turn, as an
# export renders it, and each pixel's spread over time is shown (amplified; black: no change).
spin = sx.Value(0.0)


def ball():
    a = np.linspace(-90, 90, 23)
    prof = np.c_[60 * np.cos(np.radians(a)), 60 * np.sin(np.radians(a))]
    sx.revolve(prof, x=120, y=90, fill="#56789F", turn=(-20, 0, 0), spin=spin(), lights="soft", segments=48)


seq = sx.sequence(reset=True)
seq.add(ball)
seq.play(spin.to(90), duration=1.0, ease="linear")
a = sx.Anim("spin", 240, 180, scene=seq, fps=30)
n = a.n_frames(30)
a._prepare()
with scratch.tempdir() as tmp:
    a._render(n, 2.0, tmp, 1, list(range(1, n + 1)))
    frames = []
    for k in range(1, n + 1):
        im = Image.open(os.path.join(tmp, f"f-{k:05d}.png")).convert("RGBA")
        back = Image.new("RGBA", im.size, "#ffffff")
        back.alpha_composite(im)
        frames.append(np.asarray(back.convert("L"), float))
G = np.stack(frames)
H, W = G.shape[1:]
yy, xx = np.mgrid[0:H, 0:W]
inside = (xx - 240) ** 2 + (yy - 180) ** 2 < (120 * 0.9) ** 2
spread = G.std(0)
change = np.abs(np.diff(G, axis=0)).mean(0)
heat = np.clip(spread * 40, 0, 255).astype(np.uint8)
mid = G[n // 2].astype(np.uint8)
with sx.doc("bg-shade-spin", 520, 230):
    sx.image(np.stack([mid] * 3, -1), 10, 30, 240, 180, name="ball", smooth=True)
    sx.image(np.stack([heat] * 3, -1), 270, 30, 240, 180, name="spread", smooth=True)
    sx.text("one frame", 130, 16, 10.5, "#1E1B18", anchor="center", valign="middle", weight="semibold")
    sx.text("change over 30 frames (×40)", 390, 16, 10.5, "#1E1B18", anchor="center", valign="middle", weight="semibold")
    sx.text(f"inside the ball: mean change {change[inside].mean():.2f} levels a frame, "
            f"spread {spread[inside].mean():.2f} on average, {spread[inside].max():.1f} at most (of 255)",
            10, 222, 9, "#3A342E", valign="middle")

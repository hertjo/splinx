"""The Equation steps page's clips (Guide › Animation › Equation steps), made headlessly through equation.steps and
anim.export, with a contact sheet of every third frame of each to look at before publishing.

    SPLINX_CLI=target/release/splinx-cli PYTHONPATH=clients/python python docs-site/scripts/equation_clips.py \
        [linear|cancel|square …] [--export] [--frames <folder>]

Without --export it only renders frames and sheets (into --frames, default a temporary folder).
"""
import glob
import os
import shutil
import subprocess
import sys

from PIL import Image

from splinx import Session

import tempfile

SITE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MEDIA = os.path.join(SITE, "public", "media")
W, H = 960, 400
INK = "#16143C"
ORANGE = "#E8590C"

CLIPS = {
    # solve a linear equation
    "linear": dict(size=46, steps=[
        ("3x + 5 = 20", 0.0, {}),
        ("3x = 20 - 5", 2.0, {}),
        ("3x = 15", 4.0, {}),
        (r"x = \frac{15}{3}", 6.0, {}),
        ("x = 5", 8.0, {}),
    ], end=10.0),
    # cancel a common factor
    "cancel": dict(size=50, steps=[
        (r"\frac{\cancel{3}(x + 2)}{\cancel{3}y}", 0.0, {}),
        (r"\frac{x + 2}{y}", 2.6, {"duration": 1.8, "strikeColor": ORANGE}),
    ], end=4.6),
    # complete the square
    "square": dict(size=44, steps=[
        ("x^2 + 6x = 7", 0.0, {}),
        (r"\morphid{x}{x}^{\morphid{s}{2}} \morphid{p}{+} 6x + 9 = 7 + 9", 2.0, {}),
        (r"(\morphid{x}{x} \morphid{p}{+} 3)^{\morphid{s}{2}} = 16", 4.4, {"duration": 1.4}),
        (r"x + 3 = \pm 4", 6.6, {}),
        (r"x = -3 \pm 4", 8.6, {}),
    ], end=10.6),
}


def build(s, name):
    c = CLIPS[name]
    s.ex("file.new", width=W, height=H)
    s.ex("anim.settings", duration=c["end"], fps=30)
    # the equation's own source: the first step without its marks (\cancel needs no package that way)
    first = c["steps"][0][0].replace("\\cancel", "")
    eq = s.ex("equation.create", latex=first, x=W / 2, y=H / 2 + c["size"] * 0.3, size=c["size"], anchor="center", color=INK)["id"]
    steps = []
    for latex, t, opts in c["steps"]:
        st = {"latex": latex, "t": t}
        st.update(opts)
        steps.append(st)
    r = s.ex("equation.steps", id=eq, steps=steps)
    return eq, r


# The same derivation on narration words, voiced at two paces: each step starts on its word.
WORDS = [("subtract", 1.0), ("simplify", 3.2), ("divide", 5.0), ("solve", 7.4)]
REVOICE = [
    ("3x + 5 = 20", None),
    ("3x = 20 - 5", "subtract"),
    ("3x = 15", "simplify"),
    (r"x = \frac{15}{3}", "divide"),
    ("x = 5", "solve"),
]


def revoice(s, pace, path):
    """The derivation with its words at `pace` times their first timing, exported to `path`."""
    s.ex("file.new", width=W, height=H // 2)
    end = WORDS[-1][1] * pace + 2.4
    s.ex("anim.settings", duration=end, fps=30)
    for word, t in WORDS:
        s.ex("anim.marker.set", name=word, t=round(t * pace, 3))
    eq = s.ex("equation.create", latex=REVOICE[0][0], x=W / 2, y=H / 4 + 14, size=40, anchor="center", color=INK)["id"]
    steps = [{"latex": REVOICE[0][0], "t": 0}] + [{"latex": l, "word": w} for l, w in REVOICE[1:]]
    s.ex("equation.steps", id=eq, steps=steps)
    s.ex("anim.export", path=path)


def sheet(name, frames_dir, out, cols=6, every=3):
    files = sorted(glob.glob(os.path.join(frames_dir, "f-*.png")))[::every]
    ims = [Image.open(f).convert("RGB") for f in files]
    if not ims:
        return
    w, h = ims[0].size
    tw, th = w // 3, h // 3
    rows = (len(ims) + cols - 1) // cols
    canvas = Image.new("RGB", (cols * tw, rows * th), "white")
    for k, im in enumerate(ims):
        im = im.resize((tw, th))
        canvas.paste(im, ((k % cols) * tw, (k // cols) * th))
    canvas.save(out)


def main():
    args = sys.argv[1:]
    out = tempfile.mkdtemp(prefix="eq-clips-")
    if "--frames" in args:
        k = args.index("--frames")
        out = args[k + 1]
        del args[k:k + 2]
        os.makedirs(out, exist_ok=True)
    if "revoice" in args:
        # one clip: the first voicing above, a slower one below, both following their words
        s = Session()
        a, b = os.path.join(out, "pace-a.mp4"), os.path.join(out, "pace-b.mp4")
        revoice(s, 1.0, a)
        revoice(s, 1.45, b)
        dest = os.path.join(MEDIA, "guide-animation-equation-steps-revoice.mp4")
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", a, "-i", b, "-filter_complex",
                        "[0:v]tpad=stop_mode=clone:stop_duration=4[a];[a][1:v]vstack=shortest=1", "-pix_fmt", "yuv420p",
                        "-c:v", "libx264", "-crf", "20", dest], check=True)
        print("exported", dest)
        return
    names = [a for a in args if not a.startswith("--")] or list(CLIPS)
    export = "--export" in args
    s = Session()
    for name in names:
        eq, r = build(s, name)
        print(name, r)
        d = os.path.join(out, "frames", name)
        shutil.rmtree(d, ignore_errors=True)
        os.makedirs(d)
        s.ex("anim.renderFrames", dir=d, fps=30, width=W, height=H)
        sheet(name, d, os.path.join(out, f"sheet-{name}.png"))
        print("sheet", os.path.join(out, f"sheet-{name}.png"))
        if export:
            mp4 = os.path.join(MEDIA, f"guide-animation-equation-steps-{name}.mp4")
            s.ex("anim.export", path=mp4)
            print("exported", mp4)


if __name__ == "__main__":
    main()

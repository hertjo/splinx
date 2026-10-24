"""Transparent video: ProRes 4444 .mov and VP9 .webm with an alpha channel, RGBA PNG sequences; sx.background left out
of transparent exports unless kept. The alpha is checked in the files themselves (ffprobe and decoded pixels)."""
import json
import os
import shutil
import subprocess

import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx

pytestmark = pytest.mark.skipif(not (shutil.which("ffmpeg") and shutil.which("ffprobe")), reason="needs ffmpeg")

BG = "#08072A"


@pytest.fixture(autouse=True)
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def anim(background=True):
    seq = sx.Sequence()
    if background:
        seq.background(BG)
    dot = lambda: sx.circle(40, 25, 14, fill="#1EAAF3", stroke=None)  # noqa: E731
    seq.add(dot)
    seq.play(sx.MoveTo(dot, by=(20, 0)), duration=0.5)
    return sx.Anim("clip", 100, 50, seq, fps=8)


def probe(path):
    out = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
                          "stream=codec_name,profile,pix_fmt,width,height:stream_tags", "-of", "json", path],
                         capture_output=True, text=True, check=True).stdout
    return json.loads(out)["streams"][0]


def frame(path, k, tmp, decoder=()):
    """Frame k (0-based) decoded to RGBA."""
    from PIL import Image
    png = os.path.join(tmp, f"dec-{os.path.basename(path)}-{k}.png")
    subprocess.run(["ffmpeg", "-v", "error", "-y", *decoder, "-i", path, "-vf", f"select=eq(n\\,{k})", "-frames:v", "1",
                    "-pix_fmt", "rgba", png], check=True)
    return np.asarray(Image.open(png).convert("RGBA"))


def test_mov_is_prores_4444_with_alpha_and_leaves_the_background_out(engine):
    path = anim().mov(str(engine / "clip.mov"), scale=2)
    st = probe(path)
    assert st["codec_name"] == "prores" and st["profile"] == "4444"
    assert st["pix_fmt"].startswith("yuva444"), st["pix_fmt"]
    assert (st["width"], st["height"]) == (200, 100)
    px = frame(path, 0, engine)
    assert px[2, 2, 3] == 0, "transparent where there is no art: the backdrop is left out"
    assert px[50, 80, 3] == 255 and px[50, 80, 2] > 200, "the dot is opaque and blue"
    assert 0.05 < (px[..., 3] > 250).mean() < 0.3
    edge = px[..., 3][(px[..., 3] > 0) & (px[..., 3] < 255)]
    assert len(edge) > 10, "antialiased edges keep partial alpha"


def test_backdrops_can_be_kept_and_a_colour_makes_it_opaque(engine):
    kept = anim().mov(str(engine / "kept.mov"), scale=1, keep_background=True)
    px = frame(kept, 0, engine)
    assert px[2, 2, 3] == 255 and abs(int(px[2, 2, 2]) - 0x2A) < 6, "the sx.background backdrop stays"
    over = anim(background=False).mov(str(engine / "over.mov"), scale=1, bg="#ECE9FF")
    assert frame(over, 0, engine)[..., 3].min() == 255


def test_webm_is_vp9_with_alpha(engine):
    path = anim().webm(str(engine / "clip.webm"), scale=2)
    st = probe(path)
    assert st["codec_name"] == "vp9"
    assert st.get("tags", {}).get("alpha_mode") == "1", st
    px = frame(path, 3, engine, decoder=("-c:v", "libvpx-vp9"))  # the native decoder drops the alpha plane
    assert px[2, 2, 3] == 0 and px[50, 100, 3] == 255


def test_png_sequence_is_rgba(engine):
    from PIL import Image
    folder = anim().pngs(scale=1)
    files = sorted(os.listdir(folder))
    assert len(files) == 4 and files[0] == "clip-00001.png"
    im = Image.open(os.path.join(folder, files[0]))
    assert im.mode == "RGBA"
    a = np.asarray(im)
    assert a[1, 1, 3] == 0 and a[25, 40, 3] == 255


def test_export_mode_mov_defaults_to_transparent(engine, monkeypatch, capsys):
    path = str(engine / "app.mov")
    monkeypatch.setenv("SPLINX_EXPORT", json.dumps({"format": "mov", "width": 200, "fps": 4, "path": path,
                                                   "name": "clip", "workers": 1}))
    a = anim()
    assert a.preview() is None
    assert a.mp4() == "" and a.mov() == "", "the script's own exports write nothing"
    st = probe(path)
    assert st["pix_fmt"].startswith("yuva444") and (st["width"], st["height"]) == (200, 100)
    assert frame(path, 0, engine)[2, 2, 3] == 0
    done = [json.loads(x.split(" ", 1)[1]) for x in capsys.readouterr().out.splitlines() if x.startswith("@@splinx-export ")][-1]
    assert done["done"]["path"] == path and done["done"]["frames"] == 2

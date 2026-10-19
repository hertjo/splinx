"""Export mode: with $SPLINX_EXPORT set (the app's Export… button, the timeline_export tool), Anim.preview()
renders the export the spec asks for instead of previewing, and the script's own exports write nothing."""
import json
import math
import os
import shutil
import subprocess

import pytest

from splinx import Session, SplinxError
from splinx import draw as sx


@pytest.fixture(autouse=True)
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def scene(t):
    sx.circle(20 + 60 * t, 25, 8, fill="#6b67ee", stroke=None)
    sx.rect(5, 40, 30, 8, fill="#2fbf8f", stroke=None)


def progress(out):
    return [json.loads(line.split(" ", 1)[1]) for line in out.splitlines() if line.startswith("@@splinx-export ")]


def test_preview_exports_instead_and_the_scripts_own_exports_write_nothing(engine, monkeypatch, capsys):
    from PIL import Image
    path = str(engine / "out" / "clip.webp")
    monkeypatch.setenv("SPLINX_EXPORT", json.dumps({"format": "webp", "width": 400, "fps": 5, "path": path, "bg": "transparent",
                                                   "name": "clip", "workers": 1}))
    a = sx.Anim("clip", 100, 50, scene, duration=1, fps=30)
    other = sx.Anim("other", 100, 50, scene, duration=1)
    assert a.preview() is None
    assert other.preview() is None, "another animation than the one asked for does nothing"
    # The script goes on to export on its own: nothing is written.
    assert a.mp4() == "" and a.gif() == "" and other.webp() == "" and a.frames() == []
    assert sorted(os.listdir(engine)) == ["out"]
    im = Image.open(path)
    assert im.size == (400, 200), "scale = width / the animation's width"
    assert im.n_frames == 5, "the export's fps, not the animation's"
    assert im.convert("RGBA").getpixel((0, 0))[3] == 0, "transparent where the format allows"
    lines = progress(capsys.readouterr().out)
    assert lines[0] == {"total": 5, "name": "clip", "format": "webp", "width": 400, "height": 200, "fps": 5, "path": path}
    assert sorted(x["frame"] for x in lines if "frame" in x) == [1, 2, 3, 4, 5]
    done = lines[-1]["done"]
    assert (done["path"], done["frames"], done["width"], done["height"]) == (path, 5, 400, 200)
    assert done["size"] == os.path.getsize(path) and done["duration"] == 1


def test_png_frames_and_defaults(engine, monkeypatch, capsys):
    from PIL import Image
    folder = str(engine / "frames")
    monkeypatch.setenv("SPLINX_EXPORT", json.dumps({"format": "frames", "scale": 2, "fps": 4, "path": folder, "bg": "#ff0000"}))
    sx.Anim("f", 50, 20, scene, duration=0.5).preview()
    files = sorted(os.listdir(folder))
    assert files == ["f-00001.png", "f-00002.png"]
    assert Image.open(os.path.join(folder, files[0])).convert("RGB").getpixel((99, 0)) == (255, 0, 0), "the custom background"
    assert progress(capsys.readouterr().out)[-1]["done"]["path"] == folder


def test_bad_specs_are_refused(monkeypatch):
    a = sx.Anim("a", 50, 20, scene, duration=0.5)
    monkeypatch.setenv("SPLINX_EXPORT", "not json")
    with pytest.raises(SplinxError, match="JSON"):
        a.preview()
    for spec, msg in [({"format": "avi"}, "format"), ({"fps": 0}, "fps"), ({"scale": -1}, "scale")]:
        monkeypatch.setenv("SPLINX_EXPORT", json.dumps(spec))
        with pytest.raises(SplinxError, match=msg):
            sx.Anim("b", 50, 20, scene, duration=0.5).preview()
    monkeypatch.delenv("SPLINX_EXPORT")
    assert sx.Anim("c", 50, 20, scene).preview() is None, "outside live and export mode: nothing"


@pytest.mark.skipif(not shutil.which("ffmpeg"), reason="needs ffmpeg")
def test_a_4k_mp4(engine, monkeypatch):
    path = str(engine / "four-k.mp4")
    monkeypatch.setenv("SPLINX_EXPORT", json.dumps({"format": "mp4", "width": 3840, "fps": 24, "path": path, "workers": 2}))
    sx.Anim("k", 160, 90, scene, duration=0.25).preview()
    probe = subprocess.run(["ffprobe", "-v", "error", "-count_frames", "-show_entries", "stream=width,height,r_frame_rate,nb_read_frames",
                            "-of", "json", path], capture_output=True, text=True, check=True)
    st = json.loads(probe.stdout)["streams"][0]
    assert (st["width"], st["height"], st["r_frame_rate"], int(st["nb_read_frames"])) == (3840, 2160, "24/1", 6)
    assert math.isclose(3840 / 160, 24)


def test_stills_render_only_the_chosen_frames_and_a_contact_sheet(engine, monkeypatch, capsys):
    from PIL import Image
    folder, sheet = str(engine / "stills"), str(engine / "sheet.png")
    monkeypatch.setenv("SPLINX_EXPORT", json.dumps({"format": "stills", "frames": "1,3-5:2,last", "path": folder,
                                                   "sheet": sheet, "cols": 2, "workers": 2}))
    a = sx.Anim("s", 100, 50, scene, duration=1, fps=10)
    assert a.mp4() == "", "the script's own export writes nothing"
    assert sorted(os.listdir(folder)) == ["s-00001.png", "s-00003.png", "s-00005.png", "s-00010.png"]
    assert Image.open(os.path.join(folder, "s-00001.png")).size == (100, 50), "scale 1 by default"
    w, h = Image.open(sheet).size
    assert w > 200 and h > 100, "two columns, two rows"
    done = progress(capsys.readouterr().out)[-1]["done"]
    assert done["frames"] == [1, 3, 5, 10] and done["of"] == 10 and done["sheet"] == sheet and len(done["files"]) == 4


def test_stills_pick_frames_and_refuse_bad_ones():
    from splinx.anim.export import _pick_frames, parse_frames
    assert parse_frames("1, 2-6:2, last, -2", 10) == [1, 2, 4, 6, 10, 9]
    assert _pick_frames({"count": 3}, 9) == [1, 5, 9]
    assert _pick_frames({}, 5) == [1, 2, 3, 4, 5], "at most every frame"
    for bad in ("0", "11", "x", [1.5]):
        with pytest.raises(SplinxError, match="frame"):
            _pick_frames({"frames": bad}, 10)


def test_headless_env_writes_a_sheet_instead_of_previewing(engine, monkeypatch):
    monkeypatch.setenv("SPLINX_HEADLESS", "1")
    sx.Anim("h", 60, 30, scene, duration=1, fps=6).preview()
    assert os.listdir(engine) == ["h-sheet.png"]


def test_render_command_runs_a_script_without_the_app(tmp_path):
    from PIL import Image
    script = tmp_path / "clip.py"
    script.write_text("from splinx import draw as sx\n"
                      "def scene(t):\n    sx.circle(10 + 80 * t, 25, 8, fill='#6b67ee', stroke=None)\n"
                      "print('script output')\n"
                      "sx.Anim('clip', 100, 50, scene, duration=2, fps=10).mp4()\n")
    env = dict(os.environ, SPLINX_PORT="1", SPLINX_LIVE="1")  # dropped: the render never looks for an app
    env["PYTHONPATH"] = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    r = subprocess.run([__import__("sys").executable, "-m", "splinx", "render", str(script), "--frames", "1,20",
                        "--out", str(tmp_path / "st"), "--sheet", str(tmp_path / "sheet.png")],
                       capture_output=True, text=True, env=env, cwd=tmp_path)
    assert r.returncode == 0, r.stderr
    assert "script output" in r.stdout and "@@splinx" not in r.stdout and "frames 1, 20 of 20" in r.stdout
    assert sorted(os.listdir(tmp_path / "st")) == ["clip-00001.png", "clip-00020.png"]
    assert Image.open(tmp_path / "sheet.png").height > 100, "two frames stacked"
    assert not (tmp_path / "figs").exists(), "no mp4 written"
    script.write_text("print('no animation')\n")
    r = subprocess.run([__import__("sys").executable, "-m", "splinx", "render", str(script)], capture_output=True,
                       text=True, env=env, cwd=tmp_path)
    assert r.returncode != 0 and "rendered nothing" in r.stderr

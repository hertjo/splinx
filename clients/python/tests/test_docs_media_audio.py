"""docs-site/scripts/media_audio.py: the list of clips with sound changes only for the clips given, and the committed
list covers every clip the repository has."""
import importlib.util
import json
import subprocess
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parents[3] / "docs-site" / "scripts" / "media_audio.py"


@pytest.fixture(scope="module")
def ma():
    if not SCRIPT.exists():
        pytest.skip("no docs site in this checkout")
    spec = importlib.util.spec_from_file_location("docs_media_audio", SCRIPT)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def test_given_clips_change_only_their_entries(ma, tmp_path):
    media, data = tmp_path / "media", tmp_path / "media-audio.json"
    (media / "guide").mkdir(parents=True)
    for n in ("new.mp4", "guide/talk.mp4", "quiet.mp4"):
        (media / n).write_bytes(b"")
    # entries the run is not about: kept as they are, even for a clip this folder doesn't have
    data.write_text(json.dumps({"checked": ["elsewhere.mp4", "quiet.mp4"], "sound": ["elsewhere.mp4", "quiet.mp4"]}))
    loud = {"guide/talk.mp4"}
    probe = lambda p: p.relative_to(media).as_posix() in loud  # noqa: E731
    out = ma.update([media / "guide" / "talk.mp4", "quiet.mp4", "gone.mp4"], media, data, probe)
    assert out == {"checked": ["elsewhere.mp4", "guide/talk.mp4", "quiet.mp4"], "sound": ["elsewhere.mp4", "guide/talk.mp4"]}
    assert json.loads(data.read_text()) == out
    # run again: nothing to write
    stamp = data.stat().st_mtime_ns
    ma.update(["quiet.mp4"], media, data, probe)
    assert data.stat().st_mtime_ns == stamp


def test_the_committed_list_covers_every_tracked_clip(ma):
    names = ma.tracked()
    if names is None:
        pytest.skip("not a git checkout")
    data = json.loads(ma.DATA.read_text())
    missing = sorted(set(names) - set(data["checked"]))
    stray = sorted(set(data["checked"]) - set(names))
    assert not missing, f"clips not in {ma.DATA.name} (run scripts/media_audio.py): {missing[:10]}"
    assert not stray, f"{ma.DATA.name} lists clips the repository doesn't have: {stray[:10]}"
    assert set(data["sound"]) <= set(data["checked"])
    # a tracked clip with sound is listed with it (one probe, so the test stays quick)
    talk = next((n for n in names if n in data["sound"]), None)
    if talk and subprocess.run(["which", "ffprobe"], capture_output=True).returncode == 0:
        assert ma.has_audio(ma.MEDIA / talk)

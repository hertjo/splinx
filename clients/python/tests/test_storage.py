"""The cache folder per platform (the app's rules, crates/engine/src/storage.rs) and the move from ~/.cache/splinx."""
import os

from splinx import storage


def test_macos_uses_library_caches():
    env = {"HOME": "/Users/me", "XDG_CACHE_HOME": "/x"}
    assert storage.cache_root("darwin", env) == "/Users/me/Library/Caches/Splinx"
    assert storage.cache_dir_for("tex", "darwin", env) == "/Users/me/Library/Caches/Splinx/tex"
    assert storage.legacy_root("darwin", env) == "/Users/me/.cache/splinx"


def test_windows_uses_local_app_data():
    env = {"LOCALAPPDATA": r"C:\Users\me\AppData\Local", "USERPROFILE": r"C:\Users\me"}
    assert storage.cache_root("win32", env) == r"C:\Users\me\AppData\Local\Splinx\cache"
    assert storage.cache_dir_for("chem", "win32", env) == r"C:\Users\me\AppData\Local\Splinx\cache\chem"
    assert storage.legacy_root("win32", env) == r"C:\Users\me\.cache\splinx"
    assert storage.cache_root("win32", {"USERPROFILE": r"C:\Users\me"}) == r"C:\Users\me\AppData\Local\Splinx\cache"


def test_linux_follows_xdg():
    assert storage.cache_root("linux", {"HOME": "/home/me", "XDG_CACHE_HOME": "/home/me/.xc"}) == "/home/me/.xc/splinx"
    assert storage.cache_root("linux", {"HOME": "/home/me"}) == "/home/me/.cache/splinx"
    assert storage.cache_root("linux", {"HOME": "/home/me", "XDG_CACHE_HOME": "rel"}) == "/home/me/.cache/splinx"
    assert storage.legacy_root("linux", {"HOME": "/home/me"}) == storage.cache_root("linux", {"HOME": "/home/me"})


def test_overrides_win_and_never_migrate():
    env = {"HOME": "/Users/me", "SPLINX_CACHE_DIR": "/tmp/c"}
    for p in ("darwin", "win32", "linux"):
        assert storage.cache_root(p, env) == "/tmp/c"
        assert storage.legacy_root(p, env) is None
    env = {"HOME": "/Users/me", "SPLINX_TEX_CACHE": "/t", "SPLINX_CHEM_CACHE": "/c"}
    assert storage.cache_dir_for("tex", "darwin", env) == "/t"
    assert storage.cache_dir_for("chem", "darwin", env) == "/c"
    assert storage.cache_root("darwin", {}) is None


def test_the_old_cache_moves_and_merges(tmp_path):
    old, new = tmp_path / "old" / "tex", tmp_path / "Caches" / "Splinx" / "tex"
    old.mkdir(parents=True)
    (old / "a.svg").write_text("a")
    assert storage.migrate(str(old), str(new)) == str(new)
    assert (new / "a.svg").read_text() == "a" and not old.exists()
    # Both exist (an older version wrote to the old place since): only what's missing moves over.
    old.mkdir(parents=True)
    (old / "a.svg").write_text("old")
    (old / "b.svg").write_text("b")
    assert storage.migrate(str(old), str(new)) == str(new)
    assert (new / "a.svg").read_text() == "a" and (new / "b.svg").read_text() == "b" and not old.exists()


def test_a_folder_that_cant_move_stays_in_use(tmp_path, monkeypatch):
    old = tmp_path / "old"
    old.mkdir()
    (old / "a.svg").write_text("a")

    def fail(*a, **k):
        raise OSError("another volume")

    monkeypatch.setattr(os, "rename", fail)
    assert storage.migrate(str(old), str(tmp_path / "new" / "tex")) == str(old)
    assert (old / "a.svg").is_file()


def test_cache_dir_migrates_once_per_process(tmp_path, monkeypatch):
    home = tmp_path / "home"
    (home / ".cache" / "splinx" / "chem").mkdir(parents=True)
    (home / ".cache" / "splinx" / "chem" / "name-water.sdf").write_text("w")
    monkeypatch.setenv("HOME", str(home))
    monkeypatch.setenv("USERPROFILE", str(home))
    monkeypatch.setenv("XDG_CACHE_HOME", str(home / "xdg"))
    monkeypatch.setenv("LOCALAPPDATA", str(home / "local"))
    for k in ("SPLINX_CACHE_DIR", "SPLINX_CHEM_CACHE"):
        monkeypatch.delenv(k, raising=False)
    monkeypatch.setattr(storage, "_RESOLVED", {})
    d = storage.cache_dir("chem")
    assert d == storage.cache_dir_for("chem")
    assert os.path.isfile(os.path.join(d, "name-water.sdf"))
    assert not (home / ".cache" / "splinx").exists(), "the emptied old folder goes"
    assert storage.cache_dir("chem") == d


# ---------------------------------------------------------------- size caps
import threading
import time


def _entry(d, name, size, age_h):
    p = d / name
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_bytes(b"x" * size)
    t = time.time() - age_h * 3600
    os.utime(p, (t, t))
    return p


def test_filling_past_the_cap_evicts_the_oldest(tmp_path):
    for i in range(10):
        _entry(tmp_path, f"{i}.svg", 1000, 100 - i)
    _entry(tmp_path, "pdb/1ABC.cif", 1000, 200)
    e = storage.evict(tmp_path, 6000)
    assert e == {"total": 11000, "removed": 6, "freed": 6000}
    assert not (tmp_path / "pdb" / "1ABC.cif").exists()
    assert [(tmp_path / f"{i}.svg").exists() for i in range(10)] == [False] * 5 + [True] * 5
    assert storage.evict(tmp_path, 6000)["removed"] == 0


def test_a_hit_refreshes_recency(tmp_path):
    old = _entry(tmp_path, "old.svg", 1000, 72)
    _entry(tmp_path, "newer.svg", 1000, 48)
    storage.touch(old)
    assert time.time() - old.stat().st_mtime < 60
    storage.evict(tmp_path, 1500)
    assert old.exists() and not (tmp_path / "newer.svg").exists()
    recent = _entry(tmp_path, "recent.svg", 10, 2)
    before = recent.stat().st_mtime
    storage.touch(recent)
    assert recent.stat().st_mtime == before, "no write per hit"


def test_files_being_written_are_never_evicted(tmp_path):
    _entry(tmp_path, "old.svg", 1000, 30)
    writing = _entry(tmp_path, "abc-1-2.tex", 1000, 0)
    assert storage.evict(tmp_path, 100)["removed"] == 1
    assert writing.exists()


def test_concurrent_writers_and_eviction_leave_only_whole_entries(tmp_path):
    page = b"p" * 4096

    def writer(w):
        for i in range(50):
            part = tmp_path / f"e{w}-{i}.svg.part"
            part.write_bytes(page)
            os.replace(part, tmp_path / f"e{w}-{i}.svg")
            t = time.time() - 7200
            try:
                os.utime(tmp_path / f"e{w}-{i}.svg", (t, t))
            except OSError:
                pass  # evicted already

    threads = [threading.Thread(target=writer, args=(w,)) for w in range(4)]
    sweeper = threading.Thread(target=lambda: [storage.evict(tmp_path, 64 * 1024) for _ in range(20)])
    for t in threads + [sweeper]:
        t.start()
    for t in threads + [sweeper]:
        t.join()
    for p in tmp_path.iterdir():
        assert p.read_bytes() == page


def test_hits_never_scan_the_folder(tmp_path, monkeypatch):
    from splinx import tex
    from splinx.chem import sources
    cache = tmp_path / "tex"
    cache.mkdir()
    monkeypatch.setattr(tex, "CACHE", cache)
    key = tex._cache_key("$x$", 10)
    (cache / f"{key}.svg").write_text('<svg data-baseline="8" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"></svg>')
    for _ in range(100):
        tex._MEMO.clear()
        assert tex._svg_root("$x$", 10) is not None
    from splinx.chem.bundled import MOLS, MOLS2D
    chem = tmp_path / "chem"
    chem.mkdir()
    monkeypatch.setenv("SPLINX_CHEM_CACHE", str(chem))
    (chem / "name-thing.sdf").write_text(MOLS["water"])
    (chem / "name-thing-2d.sdf").write_text(MOLS2D["water"])
    for _ in range(50):
        assert len(sources.molecule("thing")) == 3
    assert storage.SCANS.get(str(cache), 0) == 0 and storage.SCANS.get(str(chem), 0) == 0


def test_writes_sweep_the_first_time_and_every_nth(tmp_path, monkeypatch):
    monkeypatch.setattr(storage, "_WRITES", {})
    for i in range(10):
        _entry(tmp_path, f"{i}.svg", 1000, 30)
    storage.note_write(tmp_path, 5000)
    t0 = time.time()
    while (storage.SCANS.get(str(tmp_path), 0) == 0 or str(tmp_path) in storage._SWEEPING) and time.time() - t0 < 10:
        time.sleep(0.005)
    assert storage.SCANS[str(tmp_path)] == 1
    assert storage.folder_size(tmp_path) <= 4500
    for _ in range(2, storage.SWEEP_EVERY):
        storage.note_write(tmp_path, 5000)
    assert storage.SCANS[str(tmp_path)] == 2, "no sweep in between (folder_size was the second listing)"


def test_caps(monkeypatch):
    assert storage.TEX_CAP == 256 * 2**20 and storage.CHEM_CAP == 512 * 2**20
    monkeypatch.setenv("SPLINX_TEX_CACHE_MB", "10")
    monkeypatch.setenv("SPLINX_CHEM_CACHE_MB", "nonsense")
    assert storage.cap("tex") == 10 * 2**20 and storage.cap("chem") == storage.CHEM_CAP

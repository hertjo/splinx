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

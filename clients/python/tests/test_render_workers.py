"""Parallel frame rendering: a script killed outright (the Script panel's Stop, a terminal's kill) leaves no render
worker behind, still rendering, orphaned."""
import os
import signal
import subprocess
import sys
import textwrap
import time

import pytest

# the package the script imports: the child doesn't inherit this test's sys.path
PACKAGE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

SCRIPT = textwrap.dedent("""
    import multiprocessing as mp, os, time
    from splinx.anim.export import _watch_parent

    def work(_):
        print(os.getpid(), flush=True)
        time.sleep(60)

    if __name__ == "__main__":
        with mp.get_context("fork").Pool(2, initializer=_watch_parent, initargs=(os.getpid(),)) as pool:
            pool.map(work, [0, 1])
""")


def alive(pid):
    """Running: a worker that exited but isn't reaped yet (a zombie) counts as gone."""
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    st = subprocess.run(["ps", "-o", "stat=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    return bool(st) and not st.startswith("Z")


@pytest.mark.skipif(not hasattr(os, "fork"), reason="the frame workers fork")
def test_workers_exit_when_their_script_is_killed(tmp_path):
    script = tmp_path / "render.py"
    script.write_text(SCRIPT)
    env = {**os.environ, "PYTHONPATH": PACKAGE}
    parent = subprocess.Popen([sys.executable, str(script)], stdout=subprocess.PIPE, text=True, env=env)
    lines = [parent.stdout.readline() for _ in range(2)]
    assert all(lines), f"the script ended before its workers started (exit {parent.poll()})"
    workers = [int(line) for line in lines]
    assert all(alive(w) for w in workers)
    # killed with no chance to close its pool
    parent.send_signal(signal.SIGKILL)
    parent.wait()
    # each worker looks twice a second; a loaded machine may take longer to schedule it
    deadline = time.time() + 15
    while time.time() < deadline and any(alive(w) for w in workers):
        time.sleep(0.1)
    assert not any(alive(w) for w in workers), "render workers outlived their script"

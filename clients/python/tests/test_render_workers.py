"""Parallel frame rendering: a script killed outright (the Script panel's Stop, a terminal's kill) leaves no render
worker behind, still rendering, orphaned."""
import os
import signal
import subprocess
import sys
import textwrap
import time

import pytest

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
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    return True


@pytest.mark.skipif(not hasattr(os, "fork"), reason="the frame workers fork")
def test_workers_exit_when_their_script_is_killed(tmp_path):
    script = tmp_path / "render.py"
    script.write_text(SCRIPT)
    parent = subprocess.Popen([sys.executable, str(script)], stdout=subprocess.PIPE, text=True)
    workers = [int(parent.stdout.readline()) for _ in range(2)]
    assert all(alive(w) for w in workers)
    # killed with no chance to close its pool
    parent.send_signal(signal.SIGKILL)
    parent.wait()
    deadline = time.time() + 5
    while time.time() < deadline and any(alive(w) for w in workers):
        time.sleep(0.1)
    assert not any(alive(w) for w in workers), "render workers outlived their script"

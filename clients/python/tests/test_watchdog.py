"""A script the app started ends when the process that started it is gone (no orphan left busy)."""
import os
import signal
import subprocess
import sys
import time

import pytest

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

pytestmark = pytest.mark.skipif(os.name != "posix", reason="POSIX re-parenting")

# a stand-in for uv: starts the script as its child, prints the child's pid, then waits
LAUNCHER = """
import subprocess, sys, time
p = subprocess.Popen([sys.executable, "-c", sys.argv[1]])
print(p.pid, flush=True)
time.sleep(60)
"""
BUSY = "import splinx\nwhile True:\n    pass\n"


def alive(pid):
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    # a zombie (ended, not reaped yet) counts as gone
    st = subprocess.run(["ps", "-o", "stat=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    return bool(st) and not st.startswith("Z")


def run(env):
    # the test's own environment without any Splinx variables, plus `env`
    base = {k: v for k, v in os.environ.items() if not k.startswith("SPLINX_")}
    env = {**base, "PYTHONPATH": HERE, **env}
    launcher = subprocess.Popen([sys.executable, "-c", LAUNCHER, BUSY], stdout=subprocess.PIPE, text=True, env=env)
    child = int(launcher.stdout.readline())
    time.sleep(0.5)
    launcher.send_signal(signal.SIGKILL)
    launcher.wait()
    return child


def test_a_script_ends_when_its_parent_is_killed():
    child = run({"SPLINX_LIVE": "1", "SPLINX_PORT": "1"})
    deadline = time.time() + 5
    while alive(child) and time.time() < deadline:
        time.sleep(0.1)
    gone = not alive(child)
    if not gone:
        os.kill(child, signal.SIGKILL)
    assert gone, "the script kept running after its parent was killed"


def test_a_script_run_by_hand_is_left_alone():
    # no SPLINX_LIVE / SPLINX_EXPORT: not started by the app, no watchdog
    child = run({})
    time.sleep(1.5)
    still = alive(child)
    if still:
        os.kill(child, signal.SIGKILL)
    assert still, "a script not started by the app was ended"

"""A script the app started never outlives what started it.

The app's Script panel runs a script as its own child, or through ``uv run`` (uv mode), with ``$SPLINX_LIVE=1`` (or
``$SPLINX_EXPORT`` for an export). Stop ends the whole process group; but an app that only ends its direct child (an
old build, a crash, a force quit) would leave the script running on its own, and a script stuck in a loop then keeps
a core busy for hours. So such a script watches its parent: once the parent is gone (the script is re-parented), it
exits at once. A thread checks twice a second (the interpreter switches to it even inside a busy loop).

POSIX only (Windows' Stop ends the process tree, and a lost parent isn't seen there the same way). Set
``$SPLINX_NO_WATCHDOG=1`` to turn it off.
"""
import os
import threading
import time

_started = False


def start():
    """Watch the parent, when the app started this process; idempotent."""
    global _started
    if _started or os.name != "posix" or os.environ.get("SPLINX_NO_WATCHDOG"):
        return
    if not (os.environ.get("SPLINX_LIVE") == "1" or os.environ.get("SPLINX_EXPORT")):
        return
    parent = os.getppid()
    if parent <= 1:
        return
    _started = True

    def watch():
        while True:
            time.sleep(0.5)
            if os.getppid() != parent:
                # the app (or uv) is gone: end now, without cleanup that could hang
                os._exit(143)

    threading.Thread(target=watch, name="splinx-watchdog", daemon=True).start()

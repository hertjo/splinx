"""Scratch folders for exports, such as frame images before encoding, contact sheets and profiles.

Exports in :mod:`splinx.anim` write intermediate files that are not wanted afterwards. This module gives them a
temporary folder that is removed when the export ends, and names it so that the app can clean up after an export
that was killed.

Named ``splinx-export-<pid>-…`` so the app can tell its own leftovers from anything else in the temporary folder:
an export that is killed (the Script panel's Stop or Cancel, a timeout) can't clean up after itself, and the app
removes such folders at its next launch once their process is gone. Inside a Script panel run they go in the run's
own folder (``$SPLINX_TMP``), which the app removes as soon as the run ends, killed or not.
"""
from __future__ import annotations

import os
import tempfile

__all__ = ["tempdir", "PREFIX"]

PREFIX = "splinx-export-"


def tempdir() -> tempfile.TemporaryDirectory:
    """Make a temporary folder that is removed when the ``with`` block ends (see the module docs)."""
    run = os.environ.get("SPLINX_TMP")
    if run:
        try:
            os.makedirs(run, exist_ok=True)
        except OSError:
            run = None
    return tempfile.TemporaryDirectory(prefix=f"{PREFIX}{os.getpid()}-", dir=run or None)

"""Per-frame cost of animation scripts on a headless engine: python, total and p95 ms, and bytes sent.

Each script runs as ``python -m splinx profile`` runs it (its own process, a headless engine, export mode
``profile``), with the requests it sends counted: only the frames' own (the profiler's bookkeeping, ``file.new``,
``document.info`` and ``file.close``, is left out).

Run from the repository root after ``cargo build --release -p splinx-cli``::

    python clients/python/benchmarks/frame_bench.py                      # the default examples, 60 frames each
    python clients/python/benchmarks/frame_bench.py path/to/script.py --count 30 --no-raster
    python clients/python/benchmarks/frame_bench.py --json out.json       # machine-readable

``$SPLINX_CLI`` picks the engine binary (default: this checkout's ``target/release/splinx-cli``).
"""
from __future__ import annotations

import argparse
import io
import json
import os
import runpy
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PKG = HERE.parent
EXAMPLES = PKG / "examples"
DEFAULT = ["chem/diels_alder_world_reactions.py", "chem/diels_alder_orbitals.py", "chem/butane_md.py",
           "plot/number_line_polar_implicit.py"]
_SKIP = {"file.new", "document.info", "file.close", "document.list"}
_TAG = "@@frame-bench "


def _child(script: str, count: int, raster: bool):
    """In the script's process: profile it and print one result line."""
    os.environ["SPLINX_EXPORT"] = json.dumps({"format": "profile", "count": count, "raster": raster})
    for k in ("SPLINX_PORT", "SPLINX_LIVE"):
        os.environ.pop(k, None)
    sys.path.insert(0, str(PKG))
    from splinx import client
    from splinx.anim import profiler

    sent = [0]
    send = client.Session._send

    def counted(self, method, params):
        if method == "batch" or (method == "engine.execute" and params.get("command") not in _SKIP):
            w = self._w

            class Count:
                def write(_, b):
                    sent[0] += len(b)
                    return w.write(b)

                def flush(_):
                    return w.flush()
            self._w = Count()
            try:
                return send(self, method, params)
            finally:
                self._w = w
        return send(self, method, params)
    client.Session._send = counted
    profile_anim = profiler.profile_anim
    out = {}

    def measured(anim, *a, **k):
        sent[0] = 0
        prof = profile_anim(anim, *a, **k)
        n = max(1, len(prof.frames))
        out.update(name=anim.name, frames=len(prof.frames), bytes=sent[0] / n,
                   shapes=prof.stats("shapes")["mean"],
                   **{f"{key}_{q}": prof.stats(key)[q] * 1000 for key in ("total", "python", "engine", "raster")
                      for q in ("mean", "p50", "p95")})
        return prof
    profiler.profile_anim = measured
    sys.argv = [script]
    sys.path.insert(0, os.path.dirname(script))
    real, sys.stdout = sys.stdout, io.StringIO()
    try:
        runpy.run_path(script, run_name="__main__")
    finally:
        sys.stdout = real
    print(_TAG + json.dumps(out), flush=True)


def run(script: str, count: int = 60, raster: bool = True) -> dict:
    script = str(Path(script).resolve())
    env = dict(os.environ)
    env["PYTHONPATH"] = str(PKG) + (os.pathsep + env["PYTHONPATH"] if env.get("PYTHONPATH") else "")
    if "SPLINX_CLI" not in env:
        exe = PKG.parents[1] / "target" / "release" / "splinx-cli"
        if exe.is_file():
            env["SPLINX_CLI"] = str(exe)
    r = subprocess.run([sys.executable, __file__, "--child", script, "--count", str(count)]
                       + ([] if raster else ["--no-raster"]), env=env, cwd=os.path.dirname(script),
                       capture_output=True, text=True)
    for line in r.stdout.splitlines():
        if line.startswith(_TAG):
            return json.loads(line[len(_TAG):])
    raise RuntimeError(f"{script} failed:\n{r.stderr[-2000:]}")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("scripts", nargs="*", help="animation scripts (default: four examples)")
    ap.add_argument("--count", type=int, default=60, help="frames per script, spread evenly")
    ap.add_argument("--no-raster", action="store_true", help="don't render pixels")
    ap.add_argument("--json", help="write the results here")
    ap.add_argument("--child", help=argparse.SUPPRESS)
    a = ap.parse_args()
    if a.child:
        return _child(a.child, a.count, not a.no_raster)
    scripts = a.scripts or [str(EXAMPLES / s) for s in DEFAULT]
    rows = [run(s, a.count, not a.no_raster) for s in scripts]
    print(f"{'script':<30}{'python':>9}{'(p50)':>8}{'total':>9}{'(p50)':>8}{'p95':>8}{'shapes':>8}{'KB/frame':>10}")
    for r in rows:
        print(f"{r['name']:<30}{r['python_mean']:>9.1f}{r['python_p50']:>8.1f}{r['total_mean']:>9.1f}"
              f"{r['total_p50']:>8.1f}{r['total_p95']:>8.1f}{r['shapes']:>8.0f}{r['bytes'] / 1024:>10.1f}")
    print("(ms per frame; python and total: mean and median)")
    if a.json:
        Path(a.json).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main()

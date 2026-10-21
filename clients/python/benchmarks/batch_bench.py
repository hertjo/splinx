"""Time ``batch`` requests against a headless engine (``splinx-cli serve --stdio``).

Two cases, each in a fresh engine:

* **bulk**: one batch creating N paths into a document that already holds ``--base`` paths (N = 1k, 4k, 8k);
* **frame**: a live animation frame: one batch that selects and clears the previous frame's ``--frame`` paths and
  draws as many new ones, into a document that already holds ``--base`` paths (the median of ``--frames`` frames).

Run from the repository root after ``cargo build --release -p splinx-cli``::

    python clients/python/benchmarks/batch_bench.py            # the table
    python clients/python/benchmarks/batch_bench.py --json     # machine-readable

``$SPLINX_CLI`` picks the engine binary (default: this checkout's ``target/release/splinx-cli``).
"""
from __future__ import annotations

import argparse
import json
import statistics
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from splinx.client import Session  # noqa: E402


def _path(i: int) -> dict:
    """A small closed four-anchor path, laid out on a grid (an ordinary figure's mark)."""
    x, y = (i % 100) * 9.0 + 4.0, (i // 100 % 100) * 9.0 + 4.0
    r = 3.0 + (i % 7) * 0.2
    d = f"M{x - r:.2f} {y:.2f} L{x:.2f} {y - r:.2f} L{x + r:.2f} {y:.2f} L{x:.2f} {y + r:.2f} Z"
    return {"method": "engine.execute", "params": {"command": "path.create", "params": {
        "d": d, "closed": True, "appearance": {"fill": "#2F6690", "stroke": None}}}}


def _batch(s: Session, calls: list) -> list:
    r = s._send("batch", {"calls": calls})
    if not r.get("ok"):
        raise RuntimeError(r.get("error"))
    res = r["result"]
    bad = [x for x in res["results"] if not x.get("ok")]
    if bad:
        raise RuntimeError(bad[0].get("error"))
    return res["results"]


def _fresh(base: int) -> Session:
    s = Session()
    s.call("engine.execute", {"command": "file.new", "params": {"width": 900, "height": 900}})
    for start in range(0, base, 2000):
        _batch(s, [_path(i) for i in range(start, min(base, start + 2000))])
    return s


def bulk(n: int, base: int) -> float:
    s = _fresh(base)
    try:
        calls = [_path(base + i) for i in range(n)]
        t = time.perf_counter()
        _batch(s, calls)
        return time.perf_counter() - t
    finally:
        s.close()


def frame(size: int, base: int, frames: int) -> float:
    s = _fresh(base)
    try:
        prev = [r["result"]["id"] for r in _batch(s, [_path(base + i) for i in range(size)])]
        times = []
        for k in range(frames):
            calls = [{"method": "engine.execute", "params": {"command": "select.set", "params": {"ids": prev}}},
                     {"method": "engine.execute", "params": {"command": "edit.clear", "params": {}}}]
            calls += [_path(base + i + k) for i in range(size)]
            t = time.perf_counter()
            res = _batch(s, calls)
            times.append(time.perf_counter() - t)
            prev = [r["result"]["id"] for r in res[2:]]
        return statistics.median(times)
    finally:
        s.close()


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--sizes", default="1000,4000,8000", help="paths per bulk batch (comma-separated)")
    ap.add_argument("--base", type=int, default=2000, help="paths already in the document")
    ap.add_argument("--frame", type=int, default=1000, help="paths redrawn per animation frame")
    ap.add_argument("--frame-base", type=int, default=4000, help="paths already in the document (frame case)")
    ap.add_argument("--frames", type=int, default=5, help="animation frames timed (median)")
    ap.add_argument("--json", action="store_true")
    a = ap.parse_args()
    rows = []
    for n in [int(x) for x in a.sizes.split(",") if x]:
        sec = bulk(n, a.base)
        rows.append({"case": f"bulk {n} paths (+{a.base} in doc)", "seconds": sec, "us_per_call": sec / n * 1e6})
    sec = frame(a.frame, a.frame_base, a.frames)
    rows.append({"case": f"frame: clear + {a.frame} paths (+{a.frame_base} in doc)", "seconds": sec,
                 "us_per_call": sec / (a.frame + 2) * 1e6})
    if a.json:
        print(json.dumps(rows, indent=1))
        return
    w = max(len(r["case"]) for r in rows)
    print(f"{'case':<{w}}  {'seconds':>9}  {'µs/call':>9}")
    for r in rows:
        print(f"{r['case']:<{w}}  {r['seconds']:>9.3f}  {r['us_per_call']:>9.1f}")


if __name__ == "__main__":
    main()

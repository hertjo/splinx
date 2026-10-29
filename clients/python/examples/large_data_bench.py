"""Large-data benchmark: plots of realistic scientific size, timed stage by stage in a headless engine.

    python large_data_bench.py scatter 1000000
    python large_data_bench.py line 1000000
    python large_data_bench.py heat 2000

Prints the time to build the plot in Python, send it, render it (1× and 2×), export SVG and PDF and save the
native file, the engine's memory and the files' sizes. On 2026-10-29 (10 cores): a million-point scatter builds in
0.6 s, renders in 12–29 ms and exports PDF in 0.1 s (1.5 MB); a million-sample line renders in about 10 ms.
"""
import os
import subprocess
import sys
import tempfile
import time

import numpy as np

from splinx import Session
from splinx import draw as sx


def main(case: str, n: int):
    rng = np.random.default_rng(1)
    out = tempfile.mkdtemp(prefix="splinx-bench-")
    times, t0 = {}, time.time()

    def lap(name):
        nonlocal t0
        now = time.time()
        times[name], t0 = now - t0, now

    with Session() as s:
        s.call("engine.execute", {"command": "file.new", "params": {"width": 800, "height": 600}})
        sx.use(s)
        P = sx.Plot(60, 40, 700, 500, (-4, 4), (-4, 4))
        lap("setup")
        if case == "scatter":
            P.dots(rng.normal(0, 1, n), rng.normal(0, 1, n), r=0.6, col="#3B5BDB")
        elif case == "line":
            x = np.linspace(-4, 4, n)
            P.line(x, np.sin(3 * x) * np.exp(-x * x / 8) + 0.05 * rng.normal(size=n), col="#3B5BDB", w=0.6)
        elif case == "heat":
            g = np.linspace(-4, 4, n)
            X, Y = np.meshgrid(g, g)
            P.heat(np.sin(X * Y), -1, 1)
        else:
            sys.exit(f"case must be scatter, line or heat, not {case!r}")
        lap("build in Python")
        s.flush()
        lap("send to the engine")
        for name, scale in (("render 1x", 1.0), ("render 2x", 2.0)):
            s.call("ui.render", {"path": os.path.join(out, "r.png"), "scale": scale})
            lap(name)
        for fmt in ("svg", "pdf"):
            s.call("engine.execute", {"command": "document.export", "params": {"path": os.path.join(out, f"out.{fmt}"), "format": fmt}})
            lap(f"export {fmt.upper()}")
        s.call("engine.execute", {"command": "file.saveAs", "params": {"path": os.path.join(out, "out.splinx")}})
        lap("save .splinx")
        rss = subprocess.run(["ps", "-o", "rss=", "-p", str(s._proc.pid)], capture_output=True, text=True).stdout.strip()
    print(f"{case}, n = {n:,}")
    for k, v in times.items():
        print(f"  {k:<20} {v * 1000:8.0f} ms")
    if rss:
        print(f"  engine memory        {int(rss) / 1024:8.0f} MB")
    sizes = {f: os.path.getsize(os.path.join(out, f"out.{f}")) / 1e6 for f in ("svg", "pdf", "splinx")}
    print("  files: " + ", ".join(f"{k} {v:.1f} MB" for k, v in sizes.items()))


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "scatter", int(sys.argv[2]) if len(sys.argv) > 2 else 1_000_000)

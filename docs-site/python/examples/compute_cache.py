# Examples for splinx.compute_cache. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% cached
import os
import time
import numpy as np
os.environ["SPLINX_COMPUTE_CACHE"] = os.path.abspath("compute")   # keep this example's cache here
from splinx import draw as sx

@sx.cached
def logistic(r_steps=200, n=400):
    """A slow-ish computation: the logistic map's long-run values for each r."""
    rs = np.linspace(2.8, 4.0, r_steps)
    x = np.full(r_steps, 0.5)
    for _ in range(600):
        x = rs * x * (1 - x)
    out = []
    for _ in range(n):
        x = rs * x * (1 - x)
        out.append(x.copy())
    time.sleep(0.5)
    return rs, np.array(out)

t = time.time(); rs, xs = logistic(); first = time.time() - t
t = time.time(); rs, xs = logistic(); second = time.time() - t     # read back from disk
with sx.doc("compute-cache-cached", 340, 200):
    P = sx.Plot(40, 15, 280, 140, (2.8, 4.0), (0, 1))
    P.frame(xt="auto", yt="auto", xl="$r$")
    P.dots(np.repeat(rs, 40), xs[-40:].T.ravel(), r=0.5, col="#3B5BDB")
    sx.text(f"first call {first * 1000:.0f} ms, second call {second * 1000:.1f} ms", 170, 190, 9, anchor="center",
            color="#6C6A8E")

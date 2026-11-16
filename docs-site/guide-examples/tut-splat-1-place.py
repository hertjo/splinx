import numpy as np
from splinx import draw as sx

# A cluster fly (Pollenia) captured as 25,627 Gaussian splats by Dany Bittel (www.danybittel.ch), CC BY 4.0.
# First look: the file's own numbers, then the capture placed with a camera fitted to it.
raw = open("cluster-fly.ply", "rb").read()
end = raw.index(b"end_header\n") + len(b"end_header\n")
names = [line.split()[-1] for line in raw[:end].decode().splitlines() if line.startswith("property")]
d = dict(zip(names, np.frombuffer(raw[end:], "<f4").reshape(-1, len(names)).T))
P = np.c_[d["x"], d["y"], d["z"]]
opacity = 1 / (1 + np.exp(-d["opacity"]))                  # stored as a logit
print(len(P), "splats;", f"{(opacity < 0.1).mean():.0%} fainter than 10 %")
print("extent (scene units):", np.ptp(np.percentile(P, [1, 99], axis=0), axis=0).round(3))

with sx.doc("tut-splat-1-place", 360, 250):
    sx.splat_scene("cluster-fly.ply", 10, 10, 340, 230, camera={"azimuth": 30, "elevation": 15, "distance": 0.42})

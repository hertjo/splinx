# Examples for splinx.math.series. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% PartialSums
import numpy as np
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-series-PartialSums", 480, 220):
    sx.background(t.bg)
    L1 = sx.NumberLine(40, 80, 400, (0, 1.0), step=0.25, numbers=[0, 0.25, 0.5, 0.75], col=t.soft, size=8)
    L2 = sx.NumberLine(40, 180, 400, (0, 1.0), step=0.25, numbers=[0, 0.25, 0.5, 1], col=t.soft, size=8)
    sm.PartialSums(L1, lambda k: 0.5 ** k, limit=1, limit_label=r"$1$", n=8)()   # 1/2 + 1/4 + … creeping up to 1
    sm.PartialSums(L2, lambda k: (-1) ** (k + 1) / k, limit=np.log(2), limit_label=r"$\ln 2$", n=12, hop=16)()   # swinging round ln 2

# %% GeometricSquares
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
with sx.doc("math-series-GeometricSquares", 480, 270):
    sx.background(t.bg)
    sm.GeometricSquares(30, 20, 200, ratio=0.5, n=8)()     # each piece half of what is left: the sum is 1
    sm.GeometricSquares(260, 20, 200, ratio=0.25, n=5)()   # three colours, each getting 1/4 + 1/16 + … = 1/3

# %% PowerSeriesDisc
from splinx import draw as sx
import splinx.math as sm

t = sm.math_theme()
f = lambda z: 1 / (1 + z**2)
with sx.doc("math-series-PowerSeriesDisc", 480, 270):
    sx.background(t.bg)
    P = sx.Plot(14, 30, 292, 200, (-2.2, 2.2), (-0.6, 1.6))
    Q = sx.Plot(322, 58, 146, 146, (-2.0, 2.0), (-2.0, 2.0))
    ts = sm.TaylorSeries(P, f, order=12, poles=[1j, -1j])
    sx.multi([[(P.X(-2.2), P.Y(0)), (P.X(2.2), P.Y(0))]], stroke=t.major, width=0.8)
    ts()
    # the disc |z| < 1 in the complex plane: the poles ±i on its rim explain the real interval
    sm.PowerSeriesDisc(Q, f, series=ts, poles=[1j, -1j], domain=True)()

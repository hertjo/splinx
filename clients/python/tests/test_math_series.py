"""Series: partial sums on a number line (geometric → 1, alternating harmonic → ln 2), the geometric series as
squares (pieces tile what they claim: 1 for ratio 1/2, a third per colour for 1/4)."""
import numpy as np
import pytest

from splinx import draw as sx
import splinx.math as sm


def _L():
    return sx.NumberLine(40, 200, 400, (0, 1.2), step=0.25, col="#9C9AE8")


def test_partial_sums_converge_and_hop():
    geo = sm.PartialSums(_L(), lambda k: 0.5 ** k, limit=1)
    assert geo.S[0] == 0 and geo.S[3] == pytest.approx(0.875) and geo.S[60] == pytest.approx(1.0, abs=1e-15)
    alt = sm.PartialSums(_L(), lambda k: (-1) ** (k + 1) / k, count=2000)
    assert alt.S[-1] == pytest.approx(np.log(2), abs=1e-3)
    # the error of the alternating series is below the next term, and the sums straddle the limit
    assert all(abs(alt.S[n] - np.log(2)) < 1 / (n + 1) for n in range(1, 200))
    assert alt.S[1] > np.log(2) > alt.S[2]
    assert geo.value(2.5) == pytest.approx(0.75 + 0.5 * 0.125), "half way through the third hop"
    seq = sx.Sequence()
    seq.add(geo)
    seq.play(geo.to(6), duration=1)
    seq._update_values(1.0)
    assert geo.value() == pytest.approx(1 - 0.5 ** 6)
    assert len(sx.capture(geo).items) <= 32
    with pytest.raises(ValueError):
        geo.to(10_000)
    assert sm.PartialSums(_L(), [0.5, -0.25, 0.125]).S.tolist() == [0, 0.5, 0.25, 0.375]


def _area(polys):
    return sum(abs(w * h) for _, _, w, h, *_ in polys)


def test_geometric_squares_tile_their_sums():
    gs = sm.GeometricSquares(0, 0, 100, ratio=0.5)
    for n in (1, 2, 5, 12):
        pieces = gs.pieces(n)
        assert _area(pieces) / 100**2 == pytest.approx(1 - 0.5 ** n) == pytest.approx(gs.sum(n))
    # no two pieces overlap: their areas add up to the area of their union's bounding pieces
    P = gs.pieces(8)
    for i, a in enumerate(P):
        for b in P[i + 1:]:
            ox = min(a[0] + a[2], b[0] + b[2]) - max(a[0], b[0])
            oy = min(a[1] + a[3], b[1] + b[3]) - max(a[1], b[1])
            assert ox <= 1e-9 or oy <= 1e-9
    q = sm.GeometricSquares(0, 0, 100, ratio=0.25)
    pieces = q.pieces(6)
    for c in range(3):
        share = _area([p for p in pieces if p[6] == c]) / 100**2
        assert share == pytest.approx(q.sum(6)) and share == pytest.approx(1 / 3, abs=1e-3)
    assert q.sum(40) == pytest.approx(1 / 3)
    seq = sx.Sequence()
    seq.add(gs)
    seq.play(gs.to(4), duration=1)
    seq._update_values(0.5)
    assert 0 < gs.sum() < 1 - 0.5 ** 4
    assert len(sx.capture(gs).items) <= 20
    with pytest.raises(ValueError):
        sm.GeometricSquares(0, 0, 100, ratio=0.3)

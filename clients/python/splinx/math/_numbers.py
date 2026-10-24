"""Numbers as LaTeX: integers as integers, fractions as \\frac, other floats as short decimals."""
from __future__ import annotations

from fractions import Fraction

import numpy as np

__all__: list = []


def as_fraction(x, max_den: int = 12, tol: float = 1e-9):
    """``x`` as an exact Fraction when it is one (an int, a Fraction, or a float within ``tol`` of p/q with
    q ≤ ``max_den``); else None."""
    if isinstance(x, (bool, np.bool_)):
        return Fraction(int(x))
    if isinstance(x, (int, np.integer)):
        return Fraction(int(x))
    if isinstance(x, Fraction):
        return x
    try:
        f = float(x)
    except (TypeError, ValueError):
        return None
    if not np.isfinite(f):
        return None
    q = Fraction(f).limit_denominator(max_den)
    return q if abs(float(q) - f) <= tol * max(1.0, abs(f)) else None


def latex(x, digits: int = 2, fractions: bool = True, max_den: int = 12) -> str:
    """LaTeX (math, no $) of a number: ``3``, ``-\\frac{1}{2}``, ``0.25``, ``1.41``; strings pass through."""
    if isinstance(x, str):
        return x
    if isinstance(x, complex):
        re, im = latex(x.real, digits, fractions, max_den), latex(abs(x.imag), digits, fractions, max_den)
        return f"{re} {'+' if x.imag >= 0 else '-'} {im}i"
    q = as_fraction(x, max_den) if fractions else None
    if q is not None and (q.denominator == 1 or fractions):
        if q.denominator == 1:
            return str(q.numerator)
        sign = "-" if q < 0 else ""
        return rf"{sign}\frac{{{abs(q.numerator)}}}{{{q.denominator}}}"
    f = float(x)
    if abs(f - round(f)) < 0.5 * 10 ** -digits:
        return str(int(round(f))) if round(f) != 0 else "0"
    s = f"{f:.{digits}f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s

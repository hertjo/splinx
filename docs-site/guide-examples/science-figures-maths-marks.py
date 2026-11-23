from splinx import draw as sx
import splinx.math as sm

INK, DIM, BLUE, ORANGE, PLUM = "#16143C", "#62667E", "#3B5BDB", "#E8590C", "#7048E8"
pt = dict(col=INK, r=2.6, size=15, label_col=INK)

with sx.doc("science-figures-maths-marks", 560, 250):
    # a: an isosceles triangle and the bisector of its apex angle. The marks say what the proof shows:
    #    equal legs give equal base angles, and the bisector halves the base at right angles
    G = sm.Construction(scale=0.62)
    A = G.point(140, 36, "A", offset=(-4, -9), **pt)
    B = G.point(40, 206, "B", offset=(-13, 12), **pt)
    C = G.point(240, 206, "C", offset=(5, 12), **pt)
    D = G.foot(A, G.line(B, C), "D", offset=(-3, 15), **pt)
    marks_a = [
        G.polygon(A, B, C, col=INK, w=1.2),
        G.segment(A, D, col=DIM, w=0.9, dash=[3, 2]),
        G.equal_ticks(G.segment(A, B), 1, col=BLUE), G.equal_ticks(A, 1, B=C, col=BLUE),
        G.equal_ticks(B, 2, B=D, col=ORANGE), G.equal_ticks(D, 2, B=C, col=ORANGE),
        G.angle(A, B, C, arcs=2, radius=22, col=PLUM, opacity=16), G.angle(B, C, A, arcs=2, radius=22, col=PLUM, opacity=16),
        G.angle(B, A, D, radius=30, col=BLUE, opacity=16), G.angle(D, A, C, radius=30, col=BLUE, opacity=16),
        G.angle(A, D, C, radius=11, col=DIM, opacity=16),
    ]

    # b: a parallelogram. Opposite sides are parallel and equal, and the diagonals cut each other in half;
    #    each class of equal segments has its own number of ticks
    H = sm.Construction(scale=0.62)
    P = H.point(320, 206, "A", offset=(-13, 12), **pt)
    Q = H.point(490, 206, "B", offset=(5, 12), **pt)
    S = H.point(370, 56, "D", offset=(-13, -6), **pt)
    R = H.point(lambda: Q.value() + S.value() - P.value(), "C", offset=(5, -6), **pt)
    M = H.intersect(H.line(P, R), H.line(Q, S), 0, "M", offset=(0, 20), anchor="center", **pt)
    marks_b = [
        H.segment(P, R, col=DIM, w=0.9, dash=[3, 2]), H.segment(Q, S, col=DIM, w=0.9, dash=[3, 2]),
        H.polygon(P, Q, R, S, col=INK, w=1.2),
        H.parallel_marks(P, 1, B=Q, col=BLUE, at=0.32), H.parallel_marks(S, 1, B=R, col=BLUE, at=0.32),
        H.equal_ticks(P, 1, B=Q, col=BLUE, at=0.68), H.equal_ticks(S, 1, B=R, col=BLUE, at=0.68),
        H.parallel_marks(P, 2, B=S, col=ORANGE, at=0.34), H.parallel_marks(Q, 2, B=R, col=ORANGE, at=0.34),
        H.equal_ticks(P, 2, B=S, col=ORANGE, at=0.7), H.equal_ticks(Q, 2, B=R, col=ORANGE, at=0.7),
        H.equal_ticks(P, 3, B=M, col=PLUM), H.equal_ticks(M, 3, B=R, col=PLUM),
        H.equal_ticks(Q, 4, B=M, col=PLUM), H.equal_ticks(M, 4, B=S, col=PLUM),
    ]
    for obj in marks_a + [A, B, C, D] + marks_b + [P, Q, R, S, M]:
        obj()
    sx.text("a", 14, 24, 11, INK, weight="bold")
    sx.text("b", 300, 24, 11, INK, weight="bold")

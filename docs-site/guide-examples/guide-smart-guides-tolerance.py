from splinx import draw as sx

# Preferences › Smart Guides › Snapping Tolerance (crates/tools/src/guides.rs, `snap_point`): a drawn point within
# the tolerance of an anchor lands on it. Here the pointer is 6 points right of a corner: with the default 4 it
# stays where it is; with 8 it snaps onto the corner, which is labelled.
INK, DIM, MAG, BLUE = "#16143C", "#6B6F86", "#E6399B", "#3B5BDB"

with sx.doc("guide-smart-guides-tolerance", 560, 270):
    for k, (tol, snaps) in enumerate(((4, False), (8, True))):
        x0 = 30 + 270 * k
        sx.text(f"Snapping Tolerance {tol} pt", x0 + 110, 24, 13, INK, anchor="center")
        sx.rect(x0 + 10, 60, 110, 110, fill="#DCE3FA", stroke=BLUE, width=1.2)
        corner = (x0 + 120, 170)
        # the reach around the corner
        sx.circle(corner[0], corner[1], tol * 6, fill=None, stroke=DIM, width=0.8, dash=[3, 3])
        p = (corner[0] + 36, corner[1])
        sx.line(p[0] - 7, p[1], p[0] + 7, p[1], stroke=INK, width=1.2)
        sx.line(p[0], p[1] - 7, p[0], p[1] + 7, stroke=INK, width=1.2)
        if snaps:
            sx.rect(corner[0] - 4, corner[1] - 4, 8, 8, fill=MAG, stroke=None)
            sx.text("anchor", corner[0] - 10, corner[1] - 12, 12, MAG, anchor="right")
            sx.arrow((p[0] - 9, p[1] + 14), (corner[0] + 3, corner[1] + 10), col=MAG, w=1.0, bend=0.3)
        sx.text("6 pt from the corner (shown 6× larger)", x0 + 110, 256, 11, DIM, anchor="center")

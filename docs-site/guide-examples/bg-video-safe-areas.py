from splinx import draw as sx

# Safe areas of a 1920 x 1080 frame, computed as the frame scaled about its centre to a share s of its width and
# height: (a) the classic 90 % action-safe and 80 % title-safe areas with their insets in pixels; (b) the HD
# recommendation, 93 % and 90 %, against the classic title-safe area (dotted).
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
W, H = 1920, 1080
K = 0.15                      # points per pixel in the figure
FW, FH = W * K, H * K

def inset(s):
    return (1 - s) * W / 2, (1 - s) * H / 2

def frame(ox, oy, shares, letter):
    sx.rect(ox, oy, FW, FH, fill="#F4F5FA", stroke=INK, width=1.0)
    for s, colour, dash in shares:
        dx, dy = inset(s)
        sx.rect(ox + dx * K, oy + dy * K, (W - 2 * dx) * K, (H - 2 * dy) * K, fill=None, stroke=colour, width=1.2,
                dash=dash)
    cx, cy = ox + FW / 2, oy + FH / 2
    sx.line((cx - 6, cy), (cx + 6, cy), stroke=DIM, width=0.8)
    sx.line((cx, cy - 6), (cx, cy + 6), stroke=DIM, width=0.8)
    sx.text(letter, ox, oy - 10, 13, INK)

with sx.doc("bg-video-safe-areas", 660, 250):
    oy = 30
    frame(20, oy, [(0.90, BLUE, [5, 3]), (0.80, ORANGE, None)], "(a)")
    frame(350, oy, [(0.93, BLUE, [5, 3]), (0.90, ORANGE, None), (0.80, DIM, [1, 2])], "(b)")
    # (a) the insets, measured on the left and top edges
    for x0, rows in ((20, ((0.90, BLUE, "action-safe"), (0.80, ORANGE, "title-safe"))),
                     (350, ((0.93, BLUE, "action-safe"), (0.90, ORANGE, "title-safe")))):
        for row, (s, colour, name) in enumerate(rows):
            dx, dy = inset(s)
            y = oy + FH + 22 + row * 18
            sx.text(f"{name}, s = {round(s * 100)} %:  insets {dx:g} px and {dy:g} px", x0, y, 11, colour)

from splinx import draw as sx

# Clean-up of copies left behind, with the default limits (7 days, 2048 MB): copies are sorted oldest first, those
# older than the day limit are removed, then the oldest go while the rest take more than the size limit. Each bar
# is one copy, its height its size.
INK, DIM, BLUE, ORANGE = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C"
copies = [(12, 300), (9, 150), (6, 900), (5, 400), (3, 700), (2, 350), (1, 250), (0.5, 200)]   # (age in days, MB)
DAYS, LIMIT = 7, 2048
gone_age = [c for c in copies if c[0] > DAYS]
rest = [c for c in copies if c[0] <= DAYS]
gone_size = []
while sum(m for _, m in rest) > LIMIT:
    gone_size.append(rest.pop(0))

X0, BW, GAP, BASE, K = 60.0, 50.0, 18.0, 190.0, 0.13
with sx.doc("bg-recovery-cleanup", 640, 260):
    sx.line(X0 - 10, BASE, X0 + len(copies) * (BW + GAP), BASE, stroke=DIM, width=1.0)
    for i, (age, mb) in enumerate(copies):
        x = X0 + i * (BW + GAP)
        h = mb * K
        if (age, mb) in gone_age:
            sx.rect(x, BASE - h, BW, h, fill="#FFFFFF", stroke=ORANGE, width=1.2, dash=[3, 2])
        elif (age, mb) in gone_size:
            sx.rect(x, BASE - h, BW, h, fill="#FDF0E7", stroke=ORANGE, width=1.2)
        else:
            sx.rect(x, BASE - h, BW, h, fill="#EEF1FB", stroke=BLUE, width=1.2)
        sx.text(f"{mb} MB", x + BW / 2, BASE - h - 8, 13, INK, anchor="center")
        sx.text(f"{age:g} d", x + BW / 2, BASE + 20, 13, DIM, anchor="center")
    x_age = X0 + 2 * (BW + GAP) - GAP / 2
    sx.line(x_age, 20, x_age, BASE + 6, stroke=ORANGE, width=1.0, dash=[4, 3])
    sx.text("1. older than 7 days", X0 + (BW + GAP) - GAP / 2, 30, 13, ORANGE, anchor="center")
    kept = sum(m for _, m in rest)
    sx.text("2. oldest while over 2048 MB", x_age + 10, 30, 13, ORANGE)
    sx.text(f"kept: {kept} MB", X0 + len(copies) * (BW + GAP) - GAP, 30, 13, BLUE, anchor="right")
    sx.text("age of the copy", X0 + 4 * (BW + GAP) - GAP / 2, BASE + 46, 13, DIM, anchor="center")

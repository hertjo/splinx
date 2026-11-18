from splinx import draw as sx

# The Damerau–Levenshtein table between "recieve" (rows) and "receive" (columns), computed here, with the cheapest
# path traced back through it. The swap of i and e is one step.
INK, DIM, BLUE, ORANGE, PALE, PALE2 = "#16143C", "#6B6F86", "#3B5BDB", "#E8590C", "#E7ECFF", "#FFE8D9"
A, B = "recieve", "receive"
m, n = len(A), len(B)
d = [[0] * (n + 1) for _ in range(m + 1)]
for i in range(m + 1):
    d[i][0] = i
for j in range(n + 1):
    d[0][j] = j
for i in range(1, m + 1):
    for j in range(1, n + 1):
        d[i][j] = min(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + (A[i - 1] != B[j - 1]))
        if i > 1 and j > 1 and A[i - 1] == B[j - 2] and A[i - 2] == B[j - 1]:
            d[i][j] = min(d[i][j], d[i - 2][j - 2] + 1)

# trace the path back from the corner, preferring matches, then swaps
path, swaps = {(m, n)}, set()
i, j = m, n
while i > 0 or j > 0:
    if i > 0 and j > 0 and A[i - 1] == B[j - 1] and d[i][j] == d[i - 1][j - 1]:
        i, j = i - 1, j - 1
    elif i > 1 and j > 1 and A[i - 1] == B[j - 2] and A[i - 2] == B[j - 1] and d[i][j] == d[i - 2][j - 2] + 1:
        swaps |= {(i, j), (i - 1, j - 1)}
        i, j = i - 2, j - 2
    elif i > 0 and j > 0 and d[i][j] == d[i - 1][j - 1] + 1:
        i, j = i - 1, j - 1
    elif i > 0 and d[i][j] == d[i - 1][j] + 1:
        i -= 1
    else:
        j -= 1
    path.add((i, j))

C, X0, Y0 = 34, 70, 46        # cell size, table origin (cell (0, 0))
with sx.doc("bg-spell-distance", X0 + (n + 1) * C + 20, Y0 + (m + 1) * C + 16):
    for j, ch in enumerate(B):
        sx.text(ch, X0 + (j + 1.5) * C, Y0 - 12, 15, INK, anchor="center", font="JetBrains Mono")
    for i, ch in enumerate(A):
        sx.text(ch, X0 - 18, Y0 + (i + 1.5) * C + 5, 15, INK, anchor="center", font="JetBrains Mono")
    for i in range(m + 1):
        for j in range(n + 1):
            x, y = X0 + j * C, Y0 + i * C
            on = (i, j) in path
            fill = PALE2 if (i, j) in swaps else PALE if on else None
            sx.rect(x, y, C, C, fill=fill, stroke="#C9CCD8", width=0.5)
            col = ORANGE if (i, j) in swaps else BLUE if on else DIM
            sx.text(str(d[i][j]), x + C / 2, y + C / 2 + 4.5, 12.5, col, anchor="center")

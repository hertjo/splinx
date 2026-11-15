from splinx import draw as sx

# The five looks' colours (crates/engine/src/cmd/templates.rs) on their page: ink, the three accents and the muted
# grey, each with its contrast ratio against the page, (L1 + 0.05) / (L2 + 0.05) on relative luminance; on the right
# the three accents as the greys of the same luminance, which is how they print in black and white.
INK, DIM = "#16143C", "#6B6F86"
LOOKS = [
    ("Splinx", "#FFFFFF", ["#1B1E3C", "#3B5BDB", "#7FA4E6", "#B3AEEA", "#6E7191"]),
    ("Nature", "#FFFFFF", ["#1F2A2E", "#C0392B", "#2E86AB", "#E1A23A", "#6B7478"]),
    ("Ink", "#FFFFFF", ["#111111", "#111111", "#6B6B6B", "#A8A8A8", "#6B6B6B"]),
    ("Night", "#0B0A1F", ["#E8E7FF", "#7C8CFF", "#3CC8F5", "#C9A7FF", "#9C99C8"]),
    ("Pastel", "#FFFFFF", ["#2D2A3E", "#E07A9A", "#6CB4C8", "#B79CE0", "#7B778F"]),
]
ROLES = ["ink", "accent", "second", "third", "muted"]

def lin(v):
    return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4

def lum(h):
    r, g, b = (lin(int(h[i:i + 2], 16) / 255) for i in (1, 3, 5))
    return 0.2126 * r + 0.7152 * g + 0.0722 * b

def contrast(a, b):
    x, y = sorted((lum(a), lum(b)))
    return (y + 0.05) / (x + 0.05)

def grey(h):
    L = lum(h)
    v = 12.92 * L if L <= 0.0031308 else 1.055 * L ** (1 / 2.4) - 0.055
    k = round(255 * v)
    return f"#{k:02X}{k:02X}{k:02X}"

RH, X0, SW = 56, 92, 62
with sx.doc("bg-look-contrast", 660, 318):
    for j, role in enumerate(ROLES):
        sx.text(role, X0 + 10 + SW * j + 20, 18, 15.5, DIM, anchor="center")
    sx.text("accents in grey", 530, 18, 15.5, DIM, anchor="center")
    for i, (name, page, cols) in enumerate(LOOKS):
        y = 30 + RH * i
        sx.text(name, X0 - 12, y + 30, 16, INK, anchor="right")
        sx.rect(X0, y, SW * 5 + 20, RH - 6, radius=3, fill=page, stroke="#D8DBE6", width=0.6)
        on_page = "#FFFFFF" if page != "#FFFFFF" else INK
        for j, c in enumerate(cols):
            x = X0 + 10 + SW * j
            sx.rect(x, y + 7, 40, 14, radius=2, fill=c, stroke=None)
            sx.text("%.1f" % contrast(c, page), x + 20, y + 42, 15.5, on_page, anchor="center")
        for j, c in enumerate(cols[1:4]):
            sx.rect(470 + 42 * j, y + 7, 36, 34, radius=2, fill=grey(c), stroke="#D8DBE6", width=0.5)

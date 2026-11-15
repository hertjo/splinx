# Examples for splinx.plaintext. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% text
from splinx import draw as sx

with sx.doc("plaintext-text", 320, 170):
    sx.text("Gradient flow", 20, 40, 22, weight="semibold")
    sx.text("Gradient flow", 20, 70, 16, italic=True, color="#3B5BDB")
    sx.text("SMALL CAPS TRACKED", 20, 95, 10, tracking=120, color="#6C6A8E")
    sx.text("energy decreases along the flow", 20, 125, 12, colors={"energy": "#E8862A"})
    sx.text("two lines\ncentred", 250, 140, 10, anchor="center", bg="#DDEFFA")

# %% textbox
from splinx import draw as sx

with sx.doc("plaintext-textbox", 320, 120):
    s, size, x, y = "Typography", 30, 30, 70
    b = sx.textbox(s, size, weight="bold")     # w, h, ascent, descent in pt
    sx.rect(x, y - b["ascent"], b["w"], b["h"], fill="#DDEFFA", stroke=None)
    sx.line(x - 8, y, x + b["w"] + 8, y, color="#E8862A", width=0.8, dash=[3, 2])  # lint-ok: shows the baseline
    sx.text(s, x, y, size, weight="bold")
    sx.text(f"w {b['w']:.1f}  ascent {b['ascent']:.1f}  descent {b['descent']:.1f}", 30, 108, 9, color="#6C6A8E")

# %% textw
from splinx import draw as sx

words = ["fast", "fourier", "transform"]
with sx.doc("plaintext-textw", 320, 90):
    x = 20
    for i, w in enumerate(words):
        width = sx.textw(w, 18)                # measure, then place the next word after it
        sx.rect(x, 25, width, 30, fill=["#DDEFFA", "#FDEBD3", "#DFF3E6"][i], stroke=None)
        sx.text(w, x, 47, 18)
        x += width + 12

# %% fonts
from splinx import draw as sx

families = sx.fonts()                          # the families text can use
show = [f for f in families if f in ("Inter", "Helvetica", "Georgia", "Times New Roman", "Menlo", "Courier New")] or families[:5]
with sx.doc("plaintext-fonts", 320, 40 + 26 * len(show)):
    sx.text(f"{len(families)} families; a few of them:", 20, 24, 9, color="#6C6A8E")
    for i, f in enumerate(show):
        sx.text(f"{f}: the quick brown fox", 20, 50 + 26 * i, 14, font=f)

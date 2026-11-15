# Examples for splinx.deck.palettes: the colour roles of a slide deck, derived in OKLab and checked for contrast.

# %% DeckPalette
from splinx import draw as sx
from splinx.deck.palettes import DeckPalette

# the nine roles by hand; check() measures the WCAG contrast of each pair a deck stacks
p = DeckPalette(bg="#FFFFFF", ink="#1E1B26", muted="#6B6878", hair="#D9D6E0", main="#0E7A6D", title="#0B2E2A",
                accent="#C0582E", band="#CFE4E1", header="#1E1B26", theme="light", name="hand-made")
with sx.doc("deck-palettes-deckpalette", 520, 230):
    # a slide drawn with the roles
    sx.rect(20, 20, 260, 160, fill=p.bg, stroke=p.hair, width=1)
    sx.rect(20, 20, 260, 30, fill=p.band, stroke=None)
    sx.text("A frame title", 32, 40, 12, color=p.header, italic=True)
    sx.text("Body text with a", 32, 74, 10, color=p.ink)
    sx.text("key word", 112, 74, 10, color=p.main, weight="bold")
    sx.rect(32, 88, 4, 40, fill=p.main, stroke=None)
    sx.text("Theorem 1", 42, 100, 9, color=p.main, weight="bold")
    sx.rect(150, 88, 4, 40, fill=p.accent, stroke=None)
    sx.text("Definition 2", 160, 100, 9, color=p.accent, weight="bold")
    sx.text("Presenter • Title", 32, 170, 7, color=p.muted)
    # the contrast checks
    for i, c in enumerate(p.check()):
        y = 34 + i * 26
        sx.text(c["pair"], 300, y, 10)
        sx.text(f'{c["ratio"]:.1f} : 1', 410, y, 10, color="#2F9E44" if c["ok"] else "#C92A2A", weight="bold")
        sx.text(f'needs {c["needed"]}', 460, y, 8, color="#6B6878")

# %% derive
from splinx import draw as sx
from splinx.deck.palettes import ROLES, derive

# a whole palette from one colour, light and dark; text roles are pushed until they pass WCAG contrast
mains = ["#B94700", "#2F9E44", "#5753D8"]
with sx.doc("deck-palettes-derive", 500, 300):
    for j, r in enumerate(ROLES):
        sx.text(r, 110 + j * 42 + 18, 22, 7, anchor="center", color="#6B6878")
    for i, (m, th) in enumerate([(m, th) for m in mains for th in ("light", "dark")]):
        y = 32 + i * 44
        p = derive(m, th)
        sx.rect(20, y, 30, 34, radius=4, fill=m, stroke=None)
        sx.text(th, 58, y + 21, 9, color="#6B6878")
        for j, r in enumerate(ROLES):
            sx.rect(110 + j * 42, y, 38, 34, radius=3, fill=getattr(p, r), stroke="#D9D6E0", width=0.5)

# %% infer
import numpy as np
from PIL import Image, ImageDraw
from splinx import draw as sx
from splinx.deck.palettes import infer

# a logo drawn here (an orange ring and a blue bar), then a palette inferred from its colours
logo = Image.new("RGBA", (240, 120), (255, 255, 255, 0))
d = ImageDraw.Draw(logo)
d.ellipse([10, 10, 110, 110], outline=(232, 106, 22, 255), width=22)
d.rectangle([130, 40, 230, 80], fill=(29, 79, 145, 255))
logo.save("logo.png")
p = infer(["logo.png"])
with sx.doc("deck-palettes-infer", 480, 200):
    sx.image(np.asarray(logo.convert("RGB")), 20, 30, 160, 80, smooth=True)
    sx.text("logo.png", 100, 130, 10, anchor="center", color="#6B6878")
    sx.text("→", 205, 75, 18, anchor="center")
    for j, r in enumerate(["main", "accent", "title", "band", "ink", "muted"]):
        x, y = 235 + (j % 3) * 80, 30 + (j // 3) * 70
        sx.rect(x, y, 70, 40, radius=4, fill=getattr(p, r), stroke="#D9D6E0", width=0.5)
        sx.text(r, x, y + 52, 9)
        sx.text(getattr(p, r), x + 70, y + 52, 7, anchor="right", color="#6B6878")
    sx.text(f"{p.theme} theme, main from the logo's strongest colour", 20, 185, 9, color="#6B6878")

# %% logo_colors
import numpy as np
from PIL import Image, ImageDraw
from splinx import draw as sx
from splinx.deck.palettes import logo_colors

# the dominant colours of a logo, white paper left out, by weighted k-means in OKLab
logo = Image.new("RGB", (240, 160), "white")
d = ImageDraw.Draw(logo)
d.rectangle([10, 10, 150, 150], fill="#0E7A6D")
d.ellipse([110, 30, 230, 150], fill="#F2B134")
d.rectangle([20, 120, 100, 140], fill="#16143C")
logo.save("logo.png")
cols = logo_colors("logo.png", k=5)
with sx.doc("deck-palettes-logo-colors", 460, 190):
    sx.image(np.asarray(logo), 20, 20, 150, 100, smooth=True)
    for i, (h, w) in enumerate(cols):
        y = 24 + i * 34
        sx.rect(200, y, 26, 26, radius=4, fill=h, stroke="#D9D6E0", width=0.5)
        sx.rect(236, y + 6, 180 * w, 14, fill=h, stroke=None)
        sx.text(f"{h}  {w:.0%}", 236 + 180 * w + 8, y + 17, 9, color="#6B6878")

# %% named
from splinx import draw as sx
from splinx.deck.palettes import PALETTES, ROLES, named

# the named palettes (sx.deck.PALETTES): a copy of each, safe to change
with sx.doc("deck-palettes-named", 480, 330):
    for i, name in enumerate(PALETTES):
        p = named(name)
        y = 16 + i * 31
        sx.text(name, 20, y + 17, 10, weight="bold")
        sx.text(p.theme, 80, y + 17, 8, color="#6B6878")
        for j, r in enumerate(ROLES):
            sx.rect(120 + j * 38, y, 34, 25, radius=3, fill=getattr(p, r), stroke="#D9D6E0", width=0.5)

# %% palette
from splinx import draw as sx

# the one entry point: a name, a colour, a list, a dict of roles, or the default
specs = [("palette()", sx.deck.palette()),
         ('palette("ember")', sx.deck.palette("ember")),
         ('palette(main="#0E7A6D")', sx.deck.palette(main="#0E7A6D")),
         ('palette(["#A51C30", "#1D4F91"])', sx.deck.palette(["#A51C30", "#1D4F91"])),
         ('palette({"main": "#E39AF0", "theme": "dark"})', sx.deck.palette({"main": "#E39AF0", "theme": "dark"})),
         ('palette("navy", accent="#F2B134")', sx.deck.palette("navy", accent="#F2B134"))]
roles = ["bg", "ink", "main", "accent", "title", "band", "muted"]
with sx.doc("deck-palettes-palette", 560, 240):
    for i, (code, p) in enumerate(specs):
        y = 18 + i * 36
        sx.text(code, 20, y + 18, 9)
        for j, r in enumerate(roles):
            sx.rect(290 + j * 37, y, 33, 28, radius=3, fill=getattr(p, r), stroke="#D9D6E0", width=0.5)

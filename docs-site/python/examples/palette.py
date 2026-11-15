# Examples for splinx.palette. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% Palette
from splinx import draw as sx

pal = sx.Palette({"navy": "#1B2A4A", "blue": "#3B5BDB", "sky": "#9FD3F5", "amber": "#E8862A"},
                 dark={"navy": "#C9D4F0", "blue": "#7D95F0"}, ink="#1B2A4A")
with sx.doc("palette-class", 340, 170):
    for row, (p, name) in enumerate(((pal, "pal"), (pal.dark(), "pal.dark()"))):
        sx.text(name, 20, 40 + 70 * row, 10, color="#6C6A8E")
        for i, c in enumerate(p.names()):
            sx.rect(100 + 58 * i, 15 + 70 * row, 50, 40, radius=5, fill=p[c], stroke=None)
            sx.text(c, 125 + 58 * i, 68 + 70 * row, 8, anchor="center")

# %% StyleProfile
from splinx import draw as sx
from splinx.palette import StyleProfile

house = StyleProfile(palette={"ink": "#16143C", "accent": "#C2410C"}, backgrounds={"paper": "#FAF7F2"},
                     rules=["one accent colour per figure"])
pal = house.colors()                             # palette and backgrounds as one Palette
with sx.doc("palette-style-profile", 320, 130):
    sx.rect(10, 10, 300, 110, radius=8, fill=pal.paper, stroke=None)
    sx.text("Title in ink", 30, 50, 16, color=pal.ink)
    sx.rect(30, 62, 120, 4, fill=pal.accent, stroke=None)
    sx.text(house.rules[0], 30, 98, 9, color=pal.ink)

# %% style_profile
import json
from splinx import draw as sx
from splinx.palette import style_profile

with open("style.json", "w") as f:
    json.dump({"palette": {"teal": "#0F766E", "rose": "#BE123C", "gold": "#CA8A04"},
               "backgrounds": {"night": "#0B1020"}, "fonts": {"body": "Inter"},
               "avoid": ["pure black"], "rules": ["labels sit beside lines, not on them"]}, f)
p = style_profile("style.json")                  # a missing file gives an empty profile
with sx.doc("palette-style-profile-file", 320, 150):
    sx.rect(0, 0, 320, 150, fill=p.backgrounds["night"], stroke=None)
    for i, (name, c) in enumerate(p.palette.items()):
        sx.circle(50 + 60 * i, 55, 22, fill=c, stroke=None)
        sx.text(name, 50 + 60 * i, 98, 9, anchor="center", color="#E5E7EB")
    sx.text(f"fonts: {p.fonts}   avoid: {p.avoid}", 20, 130, 8, color="#9CA3AF")

# %% profile_path
from splinx import draw as sx
from splinx.palette import profile_path

path = profile_path()                            # where the house style is read from
with sx.doc("palette-profile-path", 560, 90):
    sx.text("the house style lives at", 20, 35, 10, color="#6C6A8E")
    sx.text(str(path), 20, 60, 10, maxw=520)

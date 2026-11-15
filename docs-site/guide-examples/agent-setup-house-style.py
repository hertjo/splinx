import json
import tempfile
from pathlib import Path

from splinx import draw as sx

# A house style as Preferences › Agent Style writes it (style.json in Splinx's support folder)
style = {
    "palette": {"navy": "#0500B5", "violet": "#6B67EE", "sky": "#5D9CEC", "lilac": "#C9C6FF"},
    "backgrounds": {"night": "#0B0A1F"},
    "fonts": {"labels": "LaTeX (Computer Modern) through sx.tex"},
    "avoid": ["orange, unless asked for"],
    "rules": ["No titles or captions drawn into a figure unless asked"],
}
path = Path(tempfile.mkdtemp()) / "style.json"
path.write_text(json.dumps(style))

house = sx.style_profile(path)          # without a path: the one the agent works with
with sx.doc("agent-setup-house-style", 420, 120):
    for k, (name, colour) in enumerate(house.palette.items()):
        x = 20 + 100 * k
        sx.rect(x, 20, 80, 50, radius=8, fill=colour, stroke=None)
        sx.text(name, x + 40, 88, 11, "#16143C", anchor="center")
        sx.text(colour, x + 40, 104, 9, "#6B6A80", anchor="center")

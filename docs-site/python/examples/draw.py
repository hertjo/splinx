# Examples for splinx.draw. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% doc
from splinx import draw as sx

with sx.doc("a-document", 320, 200):  # written to figs/a-document.pdf when the block ends
    sx.rect(20, 20, 280, 160, radius=12, fill="#F5F5FA", stroke="#3B5BDB", width=1.5)
    sx.text("A 320 × 200 pt document", 160, 106, 16, anchor="center", color="#16143C")

# %% circle
from splinx import draw as sx

with sx.doc("circles", 320, 200):
    for i, r in enumerate([70, 50, 30]):
        sx.circle(160, 100, r, fill=["#DDEFFA", "#9FD3F5", "#3B5BDB"][i], stroke="#16143C", width=1)

# %% rect
from splinx import draw as sx

with sx.doc("rects", 320, 200):
    sx.rect(30, 50, 110, 100, fill="#DDEFFA", stroke="#3B5BDB", width=2)
    sx.rect(180, 50, 110, 100, radius=18, fill="#3B5BDB")

# %% line
from splinx import draw as sx

with sx.doc("lines", 320, 200):
    for i in range(6):
        sx.line(40, 40 + 24 * i, 280, 40 + 24 * i, stroke="#3B5BDB", width=0.5 + i, dash=[6, 4] if i % 2 else None)

# %% tex
from splinx import draw as sx

with sx.doc("tex", 320, 120):
    sx.tex(r"$\displaystyle \int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}$", 160, 70, 16, anchor="center")

# %% arrow
from splinx import draw as sx

with sx.doc("arrows", 320, 200):
    sx.circle(70, 100, 26, fill="#DDEFFA", stroke="#3B5BDB")
    sx.circle(250, 100, 26, fill="#3B5BDB")
    sx.arrow((100, 92), (220, 92), col="#16143C", w=1.4, bend=0.25)
    sx.arrow((220, 112), (100, 112), col="#6C6A8E", w=1.0, dash=[4, 3])

# %% paint
from splinx import draw as sx

with sx.doc("paint", 320, 160):
    sx.paint(fill="#DDEFFA", stroke="#3B5BDB", weight=2)          # the default look from here on
    for i in range(4):
        sx.circle(55 + 70 * i, 70, 26)
    sx.paint(fill=None, stroke="#16143C", weight=1, dash=[4, 3])
    sx.line(25, 125, 295, 125)
    sx.text("sx.paint sets the look of the shapes that follow", 160, 148, 9, anchor="center", color="#6C6A8E")

# %% style
from splinx import draw as sx

with sx.doc("style", 320, 150):
    sx.rect(20, 30, 80, 70)                                       # the default look
    with sx.style(stroke="#3B5BDB", width=3, fill="#DDEFFA"):     # only inside the block
        sx.rect(120, 30, 80, 70, radius=10)
    sx.rect(220, 30, 80, 70)                                      # back to the default
    for x, s in ((60, "default"), (160, "with sx.style(…)"), (260, "default again")):
        sx.text(s, x, 125, 9, anchor="center", color="#6C6A8E")

# %% poly
import numpy as np
from splinx import draw as sx

with sx.doc("poly", 320, 180):
    t = np.linspace(0, 2 * np.pi, 6)[:-1] - np.pi / 2
    sx.poly(np.c_[90 + 60 * np.cos(t), 95 + 60 * np.sin(t)], closed=True, fill="#DDEFFA", stroke="#3B5BDB", width=1.5)
    x = np.linspace(170, 300, 80)
    sx.poly(np.c_[x, 95 - 45 * np.sin((x - 170) / 20)], stroke="#E8862A", width=2)

# %% multi
import numpy as np
from splinx import draw as sx

with sx.doc("multi", 320, 180):
    x = np.linspace(20, 300, 120)
    waves = [np.c_[x, 40 + 25 * k + 10 * np.sin(x / 15 + k)] for k in range(5)]
    sx.multi(waves, stroke="#3B5BDB", width=1.2)      # five polylines, one path

# %% polyline
import numpy as np
from splinx import draw as sx

with sx.doc("polyline", 320, 160):
    rng = np.random.default_rng(3)
    y = 80 + np.cumsum(rng.normal(0, 6, 40))
    sx.polyline(np.c_[np.linspace(20, 300, 40), y], color="#3B5BDB", width=1.5)

# %% dot
from splinx import draw as sx

with sx.doc("dot", 320, 120):
    sx.line(30, 60, 290, 60, color="#9AA0B5")
    for i, x in enumerate(range(50, 291, 60)):
        sx.dot(x, 60, 3 + 2 * i, fill="#3B5BDB" if i % 2 else "#E8862A", stroke="#16143C" if i == 2 else None)

# %% dots
import numpy as np
from splinx import draw as sx

with sx.doc("dots", 320, 200):
    rng = np.random.default_rng(1)
    P = rng.normal(0, 1, (2000, 2)) * [55, 30] + [160, 100]
    sx.dots(P, r=1.2, col="#3B5BDB", opacity=45)      # 2000 dots, sent as a few compound paths

# %% opacity
from splinx import draw as sx

with sx.doc("opacity", 320, 170):
    for i, pct in enumerate([100, 70, 40, 15]):
        h = sx.circle(60 + 65 * i, 80, 40, fill="#3B5BDB", stroke=None)
        sx.opacity(h, pct)
        sx.text(f"{pct} %", 60 + 65 * i, 150, 9, anchor="center", color="#6C6A8E")

# %% effect
from splinx import draw as sx

with sx.doc("effect", 340, 160):
    looks = [("distort.roughen", {"size": 5}), ("stylize.feather", {}), ("warp.flag", {})]
    for i, (fx, params) in enumerate(looks):
        sx.rect(25 + 105 * i, 25, 85, 85, radius=6, fill="#3B5BDB", stroke=None, effects=[sx.effect(fx, **params)])
        sx.text(fx, 67 + 105 * i, 140, 8, anchor="center", color="#6C6A8E")

# %% glow_effects
from splinx import draw as sx

with sx.doc("glow-effects", 320, 160):
    sx.background("#16143C")
    sx.circle(90, 80, 30, fill=None, stroke="#56C2FF", width=2, effects=sx.glow_effects("#56C2FF"))
    sx.poly([(170, 110), (210, 50), (250, 110), (290, 50)], stroke="#FFB347", width=2,
            effects=sx.glow_effects(True, {"stroke": "#FFB347", "width": 2}))

# %% glow_effect
from splinx import draw as sx

with sx.doc("glow-effect", 320, 160):
    sx.background("#16143C")
    sx.circle(90, 80, 30, fill=None, stroke="#56C2FF", width=2, effects=[sx.glow_effect({"color": "#56C2FF", "size": 14})])
    sx.circle(230, 80, 30, fill=None, stroke="#56C2FF", width=2)
    sx.text("one wide halo", 90, 140, 9, anchor="center", color="#ECEAF6")
    sx.text("no glow", 230, 140, 9, anchor="center", color="#ECEAF6")

# %% ink
from splinx import draw as sx

with sx.doc("ink", 320, 150):
    sx.background("#16143C")
    ink, muted, hair = sx.ink()          # light ink on a dark background
    for i, (c, name) in enumerate(((ink, "ink"), (muted, "muted"), (hair, "hairline"))):
        sx.rect(30 + 95 * i, 30, 70, 50, radius=6, fill=c, stroke=None)
        sx.text(f"{name} {c}", 65 + 95 * i, 105, 8, anchor="center", color=ink)

# %% type_scale
from splinx import draw as sx

with sx.doc("type-scale", 640, 220):
    k = sx.type_scale()                  # 640 × 220: the short side is under 300 pt, so 1.0
    sx.text(f"type_scale() = {k:g} on a 640 × 220 pt canvas", 320, 90, 16, anchor="center")
    sx.text("on a 960 × 540 video it is 1.8, and default label sizes grow with it", 320, 130, 11, anchor="center",
            color="#6C6A8E")

# %% label_size
from splinx import draw as sx

with sx.doc("label-size", 320, 130):
    s = sx.label_size()                  # the default size of axis numbers here
    sx.text(f"label_size() = {s:g} pt", 160, 50, s, anchor="center")
    sx.text(f"label_size(base=11) = {sx.label_size(base=11):g} pt", 160, 90, sx.label_size(base=11), anchor="center")

# %% texbox
from splinx import draw as sx

with sx.doc("texbox", 320, 120):
    s = r"$g(x) = x^2 + \sqrt{x}$"
    b = sx.texbox(s, 18)                 # measure first: w, h, ascent, descent
    x, y = 160 - b["w"] / 2, 75
    sx.rect(x, y - b["ascent"], b["w"], b["h"], fill="#DDEFFA", stroke="#3B5BDB", width=0.6)
    sx.line(x - 10, y, x + b["w"] + 10, y, color="#E8862A", width=0.8, dash=[3, 2])  # lint-ok: shows the baseline
    sx.tex(s, x, y, 18)
    sx.text(f"w = {b['w']:.1f} pt, h = {b['h']:.1f} pt (dashed: the baseline)", 160, 108, 8, anchor="center", color="#6C6A8E")

# %% texw
from splinx import draw as sx

with sx.doc("texw", 320, 110):
    x = 30
    for s in (r"$a$", r"$a+b$", r"$a+b+c$"):
        w = sx.texw(s, 16)                # the width before drawing
        sx.rect(x, 30, w, 24, fill="#DDEFFA", stroke=None)
        sx.tex(s, x, 48, 16)
        sx.text(f"{w:.1f} pt", x + w / 2, 80, 8, anchor="center", color="#6C6A8E")
        x += w + 40

# %% tex_row
from splinx import draw as sx

with sx.doc("tex-row", 320, 80):
    end = sx.tex_row([r"$x$", r"$\to$", r"$x^2$", r"$\to$", r"$\sin(x^2)$"], 30, 45, 16, gap=10)
    sx.line(30, 58, end, 58, color="#3B5BDB")

# %% image
import numpy as np
from splinx import draw as sx

with sx.doc("image", 320, 170):
    y, x = np.mgrid[0:24, 0:24]
    checker = (((x // 4 + y // 4) % 2) * 200 + 30).astype(np.uint8)
    sx.image(np.dstack([checker] * 3), 20, 20, 130, 130)                       # crisp pixels
    v = np.sin(x / 3.0) * np.cos(y / 4.0)
    sx.image(sx.cmap(v, -1, 1, sx.DIV), 170, 20, 130, 130, smooth=True)        # blended

# %% gradient
from splinx import draw as sx

WHEEL = ["#ff0000", "#00ff00", "#0000ff", "#ff0000"]
with sx.doc("gradient", 480, 160):
    # a colour wheel: conic, mixed around the hue wheel
    sx.circle(80, 80, 60, fill=sx.gradient(WHEEL, kind="conic", center=(80, 80), radius=60, method="hue-counterclockwise"))
    # stripes: a linear gradient that reflects four times along its vector
    sx.rect(160, 20, 140, 120, fill=sx.gradient(["#1f2a5c", "#F08C00"], angle=30, spread="reflect", repeats=4))
    # a diamond, mixed perceptually (OKLab)
    sx.rect(330, 20, 120, 120, fill=sx.gradient(["#F3F0FF", "#3B5BDB"], kind="diamond", method="perceptual"))

# %% cmap
import numpy as np
from splinx import draw as sx

with sx.doc("cmap", 320, 140):
    vals = np.linspace(0, 1, 200)[None, :].repeat(10, 0)
    sx.image(sx.cmap(vals, 0, 1, sx.SEQ), 20, 30, 280, 30, smooth=True)
    stops = [(0, "#2F6690"), (0.5, "#FFFFFF"), (1, "#C0392B")]
    sx.image(sx.cmap(vals, 0, 1, stops), 20, 85, 280, 30, smooth=True)
    sx.text("sx.SEQ", 20, 22, 8, color="#6C6A8E")
    sx.text("three custom stops", 20, 77, 8, color="#6C6A8E")

# %% Plot
import numpy as np
from splinx import draw as sx

with sx.doc("plot-class", 340, 220):
    P = sx.Plot(45, 25, 270, 160, (0, 2 * np.pi), (-1.2, 1.2))
    P.frame(xt=[(0, "$0$"), (np.pi, r"$\pi$"), (2 * np.pi, r"$2\pi$")], yt=[(-1, "$-1$"), (0, "$0$"), (1, "$1$")],
            xl="$x$", yl="$y$")
    x = np.linspace(0, 2 * np.pi, 200)
    P.area(x, 0 * x, np.sin(x), "#3B5BDB", op=15)
    P.line(x, np.sin(x), col="#3B5BDB", w=1.5)
    P.line(x, np.cos(x), col="#E8862A", w=1.5, dash=[4, 3])

# %% legend
import numpy as np
from splinx import draw as sx

with sx.doc("legend", 320, 200):
    P = sx.Plot(40, 20, 180, 150, (0, 1), (0, 1))
    P.frame(xt="auto", yt="auto")
    x = np.linspace(0, 1, 50)
    P.line(x, x ** 2, col="#3B5BDB")
    P.line(x, np.sqrt(x), col="#E8862A", dash=[3, 2])
    P.dots(x[::5], x[::5], col="#16143C")
    sx.legend([("$x^2$", "#3B5BDB", "line"), (r"$\sqrt{x}$", "#E8862A", "dash"), ("$x$", "#16143C", "dot")], 235, 40, size=9, gap=20)

# %% check
from splinx import draw as sx

with sx.doc("check", 340, 170):
    sx.line(20, 40, 320, 40, color="#3B5BDB")
    sx.text("a label on a line", 120, 44, 12)
    sx.text("overlapping", 30, 75, 12)
    sx.text("labels", 90, 78, 12)
    msgs = sx.check()                     # what the layout check finds, without rendering
    # lint-ok: the clashes above are drawn on purpose, to show the check reporting them
    sx.text("sx.check() finds:", 20, 96, 8, color="#6C6A8E")
    for i, m in enumerate(msgs):
        sx.text(m.split(" (")[0], 20, 110 + 16 * i, 8, color="#C0392B", maxw=300)

# %% check_layout
from splinx import draw as sx

with sx.doc("check-layout", 340, 170):
    s = sx.session()                       # objects made by engine commands count as much as drawn ones
    s.ex("text.create", x=30, y=50, text="Alpha", size=14)
    s.ex("text.create", x=36, y=53, text="Beta", size=14)
    s.ex("text.create", x=150, y=50, text="fine print", size=3)
    issues = sx.check_layout()             # View › Check Layout: the document's own objects, by their glyphs
    # lint-ok: the clashes above are drawn on purpose, to show the check reporting them
    for i, issue in enumerate(issues):
        x0, y0, x1, y1 = issue["bounds"]
        sx.rect(x0 - 2, y0 - 2, x1 - x0 + 4, y1 - y0 + 4, fill=None, stroke="#C0392B", width=0.8, dash=[2, 2])
        sx.text(f"{issue['kind']}: {issue['message']}", 20, 100 + 16 * i, 8, color="#C0392B", maxw=300)

# %% single
from splinx import draw as sx

def figure():
    sx.circle(80, 70, 40, fill="#DDEFFA", stroke="#3B5BDB")
    sx.tex(r"$r = 40$", 140, 75, 14)

sx.single("single-figure", 240, 140, figure)   # draws it and writes single-figure.pdf

# %% frames
import numpy as np
from splinx import draw as sx

def frame(k):                          # frame k of 6, drawn from scratch
    t = (k - 1) / 5
    sx.rect(0, 0, 200, 120, fill="#F5F5FA", stroke=None)
    sx.circle(30 + 140 * t, 60 - 35 * np.sin(np.pi * t), 12, fill="#3B5BDB", stroke=None)

sx.frames("bounce", 6, 200, 120, frame)        # bounce-1.pdf … bounce-6.pdf
sheet = sx.sheet("bounce", [1, 3, 6], out=sx.OUT, dpi=72)
from PIL import Image
im = np.asarray(Image.open(sheet).convert("RGB"))
with sx.doc("frames-sheet", 360, 360 * im.shape[0] / im.shape[1]):
    sx.image(im, 0, 0, 360, 360 * im.shape[0] / im.shape[1], smooth=True)

# %% sheet
import numpy as np
from PIL import Image
from splinx import draw as sx

sx.frames("spin", 9, 120, 120, lambda k: sx.poly(
    [(60 + 45 * np.cos(a + k / 3), 60 + 45 * np.sin(a + k / 3)) for a in np.linspace(0, 2 * np.pi, 4)[:-1]],
    closed=True, fill="#3B5BDB", stroke=None))
path = sx.sheet("spin", [1, 3, 5, 7, 9], cols=5, dpi=60)   # one PNG of chosen frames, each labelled
im = np.asarray(Image.open(path).convert("RGB"))
with sx.doc("sheet", 400, 400 * im.shape[0] / im.shape[1]):
    sx.image(im, 0, 0, 400, 400 * im.shape[0] / im.shape[1], smooth=True)

# %% session
from splinx import draw as sx

with sx.doc("session", 320, 130):
    s = sx.session()                       # this process's engine (a headless one here)
    h = sx.rect(30, 30, 80, 60, fill="#DDEFFA", stroke="#3B5BDB")
    s.flush()                              # send what is queued
    sx.text(f"the rectangle is object {h.id}", 130, 55, 11)
    sx.text(f"engine: {type(s).__name__}, queued now: {len(s._queue)}", 130, 75, 9, color="#6C6A8E")

# %% use
from splinx import draw as sx
from splinx.client import Session

with Session() as s:                       # an engine of our own (Session.connect(port) for the app)
    sx.use(s)                              # draw with it from now on
    with sx.doc("use", 280, 110):
        sx.circle(60, 55, 30, fill="#3B5BDB", stroke=None)
        sx.text("drawn with sx.use(s)", 110, 60, 12)

# %% live
from splinx import draw as sx

with sx.doc("live", 320, 110):
    on = sx.live()                         # True only when the app's Script panel runs the script
    sx.rect(20, 25, 60, 60, radius=30, fill="#2E9E5B" if on else "#9AA0B5", stroke=None)
    sx.text(f"sx.live() = {on}", 100, 52, 13)
    sx.text("from the Script panel figures redraw in place in the app", 100, 72, 8, color="#6C6A8E")

# %% quick
from splinx import draw as sx

with sx.doc("quick", 320, 120):
    before = sx.quick_settings()
    now = sx.quick(4, scale=0.25)          # previews: every 4th frame, rasters at a quarter resolution
    sx.text(f"before: {before}", 20, 45, 11)
    sx.text(f"after sx.quick(4, scale=0.25): {now}", 20, 70, 11)
    sx.quick(False)
    sx.text(f"after sx.quick(False): {sx.quick_settings()}", 20, 95, 11)

# %% use_palette
from splinx import draw as sx

pal = sx.Palette({"blue": "#3B5BDB", "orange": "#E8862A"}, ink="#1F1F1F")
sx.use_palette(pal)
with sx.doc("use-palette", 300, 120, svg=True):        # also writes use-palette.svg, themed
    sx.circle(70, 60, 35, fill=pal.blue, stroke=None)
    sx.rect(140, 25, 70, 70, fill=pal.orange, stroke="#1F1F1F")
import os, re
svg = open(os.path.join(sx.OUT, "use-palette.svg")).read()
found = sorted(set(re.findall(r"var\(--c-\w+\)|currentColor", svg)))
with sx.doc("use-palette-svg", 300, 150):
    sx.circle(70, 60, 35, fill=pal.blue, stroke=None)
    sx.rect(140, 25, 70, 70, fill=pal.orange, stroke="#1F1F1F")
    sx.text("the SVG's colours: " + ", ".join(found), 150, 130, 8, anchor="center", color="#6C6A8E")

# %% raster_scale
from splinx import draw as sx

with sx.doc("raster-scale", 320, 100):
    sx.text(f"sx.raster_scale() = {sx.raster_scale()}", 20, 45, 12)
    sx.text("1 for full previews; the quick preview's scale while it records", 20, 70, 9, color="#6C6A8E")

# %% connect
from splinx import draw as sx

with sx.doc("connect", 320, 140):
    a = sx.rect(20, 45, 80, 50, fill="#DDEFFA", stroke="#3B5BDB")
    b = sx.rect(220, 20, 80, 50, fill="#FCE8D4", stroke="#E8862A")
    c = sx.rect(220, 80, 80, 50, fill="#FCE8D4", stroke="#E8862A")
    sx.connect(a, b, route="elbow", label="yes")        # stays joined when either box moves
    sx.connect(a, c, route="curved", label="no")

# %% layout
from splinx import draw as sx

with sx.doc("layout", 320, 260):
    boxes = [sx.rect(20 + 30 * k, 20, 60, 34, fill="#DDEFFA", stroke="#3B5BDB") for k in range(4)]
    for a, b in [(0, 1), (0, 2), (1, 3), (2, 3)]:
        sx.connect(boxes[a], boxes[b])
    sx.layout(boxes, kind="layered", direction="down", gap=40, layer_gap=50)   # laid out by their connectors

# %% quick_settings
from splinx import draw as sx

with sx.doc("quick-settings", 320, 100):
    sx.quick(3, scale=0.5)
    sx.text(f"sx.quick_settings() = {sx.quick_settings()}", 20, 45, 11)
    sx.quick(False)
    sx.text(f"after sx.quick(False): {sx.quick_settings()}", 20, 70, 11)

# %% svg_filter
from splinx import draw as sx

with sx.doc("svg-filter", 320, 160):
    sx.rect(30, 40, 110, 80, radius=14, fill="#3B5BDB", stroke=None, effects=[sx.svg_filter("Bevel", scale=2)])
    wobble = ('<filter id="Wobble" x="-10%" y="-10%" width="120%" height="120%" color-interpolation-filters="sRGB">'
              '<feTurbulence type="fractalNoise" baseFrequency="0.04" numOctaves="2" seed="4"/>'
              '<feDisplacementMap in="SourceGraphic" scale="12" xChannelSelector="R" yChannelSelector="G"/></filter>')
    sx.circle(230, 80, 42, fill="#E8590C", stroke=None, effects=[sx.svg_filter("Wobble", xml=wobble)])

# %% safe_areas
from splinx import draw as sx

with sx.doc("safe-areas", 320, 180):                       # a 16:9 frame
    a = sx.safe_areas()                                    # action-safe 90 %, title-safe 80 %
    for key, colour in (("action", "#3B5BDB"), ("title", "#E8590C")):
        x, y, w, h = a[key]
        sx.rect(x, y, w, h, fill=None, stroke=colour, width=1)
    x, y, w, h = a["title"]
    sx.text("A title kept inside title-safe", x + 6, y + 20, 12, "#16143C")

# %% svg_filters
from splinx import draw as sx

names = [f["name"] for f in sx.svg_filters()]               # the SVG filters an object can take, by name
rows = (len(names) + 2) // 3
with sx.doc("svg-filters", 360, 46 + 16 * rows):
    sx.text(f"{len(names)} SVG filters", 20, 24, 11, "#16143C")
    for k, n in enumerate(names):
        sx.text(n, 20 + 130 * (k // rows), 48 + 16 * (k % rows), 10, "#3B5BDB", maxw=120)

# %% interactive  [no picture]
from splinx import draw as sx

with sx.doc("interactive", 240, 120, svg=True):
    bar = sx.rect(90, 30, 60, 70, fill="#3B5BDB", stroke=None)
    sx.interactive(bar, title="Thursday: 22 samples", onclick="show('Thu', 22)")   # written by SVG export

svg = open(f"{sx.OUT}/interactive.svg").read().splitlines()
start = next(i for i, l in enumerate(svg) if "onclick" in l)
print("\n".join(svg[start:start + 4]))            # the bar, wrapped in a group with its handler and tooltip

# %% svg_scripts  [no picture]
from splinx import draw as sx

with sx.doc("svg-scripts", 240, 120, svg=True):
    sx.svg_scripts("bars.js")
    sx.rect(90, 30, 60, 70, fill="#3B5BDB", stroke=None)

print(next(l.strip() for l in open(f"{sx.OUT}/svg-scripts.svg") if "<script" in l))

# %% attach_to_path
import numpy as np

from splinx import draw as sx

with sx.doc("attach-to-path", 300, 130):
    xs = np.linspace(20, 280, 80)
    wave = sx.poly(np.c_[xs, 70 - 35 * np.sin((xs - 20) / 260 * 2 * np.pi)], stroke="#C9CCDA", width=1.2)
    cars = [sx.rect(0, 0, 18, 9, radius=2, fill=c, stroke=None) for c in ("#4757D6", "#C4701F", "#4757D6", "#C4701F")]
    sx.attach_to_path(wave, cars, positions=[0.08, 0.36, 0.64, 0.92], fractions=True, offset=6)  # turned to the tangent, 6 pt above

# %% markers_along
import numpy as np

from splinx import draw as sx

with sx.doc("markers-along", 300, 130):
    th = np.linspace(0, np.pi, 120)
    arc = sx.poly(np.c_[150 - 120 * np.cos(th), 115 - 95 * np.sin(th)], stroke="#4757D6", width=1.2)
    sx.markers_along(arc, positions=[0.25, 0.75], fractions=True, size=8, color="#4757D6")  # arrowheads along it
    sx.markers_along(arc, n=11, shape="tick", size=5, color="#6B6F86")    # ticks across it, at equal arc length

# %% path_info  [no picture]
from splinx import draw as sx

with sx.doc("path-info", 300, 100):
    track = sx.line(20, 50, 280, 50, stroke="#C9CCDA")
    group = sx.markers_along(track, n=3, shape="dot", size=5)
    info = sx.path_info(group)
    print(round(info["length"], 1), [round(m["at"], 1) for m in info["members"]])   # 260.0 [0.0, 130.0, 260.0]

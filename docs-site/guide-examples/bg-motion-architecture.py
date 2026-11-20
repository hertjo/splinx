import math

from splinx import draw as sx

# The motion engine end to end: who writes the animation, what the document holds, how one frame is made, and
# where frames go. Each card names the real types and functions; the bands read top to bottom in the order data
# flows. Every card carries a small drawn icon for what its stage does.
INK, DIM, FAINT = "#16143C", "#62667E", "#D9DBE6"
BLUE, ORANGE, GREEN, PLUM, TEAL = "#3B5BDB", "#E8590C", "#2B8A3E", "#7048E8", "#0C8599"
TINT = {BLUE: "#EEF1FD", ORANGE: "#FDF0E8", GREEN: "#EAF5EC", PLUM: "#F2EEFD", INK: "#EEEEF4", TEAL: "#E6F6F8"}
PAGE, CARD, WHITE = "#F7F7FA", "#FFFFFF", "#FFFFFF"
MONO, SANS = "JetBrains Mono", None
W, H = 1240, 1036
L, R = 44, W - 24
SHADOW = {"x": 0, "y": 2, "blur": 7, "opacity": 16, "color": "#1B1A40"}


# ---------------------------------------------------------------------------------------------------- icons
# Each icon is drawn in white inside a coloured badge of radius 11 centred at (cx, cy); coordinates are offsets.
def _p(cx, cy, pts):
    return [(cx + a, cy + b) for a, b in pts]


def ic_line(cx, cy, pts, w=1.5, closed=False, fill=None):
    sx.poly(_p(cx, cy, pts), closed=closed, stroke=WHITE, width=w, fill=fill)


def ic_fill(cx, cy, pts):
    sx.poly(_p(cx, cy, pts), closed=True, fill=WHITE, stroke=None)


def ic_arc(cx, cy, r, a0, a1, n=18, w=1.5):
    pts = [(r * math.cos(a0 + (a1 - a0) * k / n), -r * math.sin(a0 + (a1 - a0) * k / n)) for k in range(n + 1)]
    ic_line(cx, cy, pts, w)
    return pts


def icon(kind, cx, cy):
    if kind == "timeline":
        for dy, a, b in ((-4, -6, 3), (0, -6, 6), (4, -6, 0)):
            ic_line(cx, cy, [(a, dy), (b, dy)])
        ic_line(cx, cy, [(1.5, -7), (1.5, 7)], w=1.2)
    elif kind == "code":
        ic_line(cx, cy, [(-2.5, -5), (-6.5, 0), (-2.5, 5)])
        ic_line(cx, cy, [(2.5, -5), (6.5, 0), (2.5, 5)])
    elif kind == "spark":
        ic_fill(cx, cy, [(0, -7), (1.6, -1.6), (7, 0), (1.6, 1.6), (0, 7), (-1.6, 1.6), (-7, 0), (-1.6, -1.6)])
    elif kind == "wave":
        for i, hh in enumerate((2, 5, 7, 4, 6, 2.5)):
            x = -6.25 + i * 2.5
            ic_line(cx, cy, [(x, -hh), (x, hh)], w=1.4)
    elif kind == "terminal":
        ic_line(cx, cy, [(-6, -4), (-2, 0), (-6, 4)])
        ic_line(cx, cy, [(0, 4.5), (6, 4.5)])
    elif kind == "layers":
        ic_line(cx, cy, [(0, -6.5), (7, -3), (0, 0.5), (-7, -3)], closed=True, w=1.3)
        ic_line(cx, cy, [(-7, 0.5), (0, 4), (7, 0.5)], w=1.3)
        ic_line(cx, cy, [(-7, 3.8), (0, 7.3), (7, 3.8)], w=1.3)
    elif kind == "keys":
        ic_line(cx, cy, [(-7, 3), (7, 3)], w=1.1)
        for x in (-4.5, 0.5, 5):
            ic_fill(cx, cy, [(x, -1.2), (x + 2.6, 1.4 - 0.2), (x, 4), (x - 2.6, 1.4 - 0.2)])
        ic_line(cx, cy, [(-6, -5), (-2, -1), (3, -6), (7, -3)], w=1.2)
    elif kind == "wand":
        ic_line(cx, cy, [(-6, 6), (2, -2)], w=1.8)
        ic_fill(cx, cy, [(4, -7.5), (5, -5), (7.5, -4), (5, -3), (4, -0.5), (3, -3), (0.5, -4), (3, -5)])
    elif kind == "ease":
        pts = []
        for k in range(17):
            u = k / 16
            x = 3 * (1 - u) * u * u * 1 + u ** 3       # control points (0.6,0),(0.4,1): a smooth S
            x = 3 * (1 - u) ** 2 * u * 0.6 + 3 * (1 - u) * u * u * 0.4 + u ** 3
            y = 3 * (1 - u) * u * u + u ** 3
            pts.append((-6.5 + 13 * x, 6 - 12 * y))
        ic_line(cx, cy, pts, w=1.5)
    elif kind == "rotate":
        pts = ic_arc(cx, cy, 5.5, math.radians(110), math.radians(400))
        ex, ey = pts[-1]
        ic_fill(cx, cy, [(ex + 3.2, ey - 1.0), (ex - 1.0, ey - 3.2), (ex - 0.6, ey + 2.2)])
    elif kind == "pencil":
        ic_line(cx, cy, [(-5, 5), (4, -4)], w=3.2)
        ic_fill(cx, cy, [(-6.8, 6.8), (-6.2, 3.6), (-3.6, 6.2)])
    elif kind == "clips":
        ic_line(cx, cy, [(-7, -6), (7, -6), (7, 6), (-7, 6)], closed=True, w=1.3)
        ic_line(cx, cy, [(-3.5, -2.5), (3.5, -2.5), (3.5, 2.5), (-3.5, 2.5)], closed=True, w=1.3)
    elif kind == "share":
        for dx in (-2.6, 2.6):
            pts = [(dx + 4 * math.cos(2 * math.pi * k / 20), 4 * math.sin(2 * math.pi * k / 20)) for k in range(21)]
            ic_line(cx, cy, pts, w=1.4)
    elif kind == "grid":
        for gx in (-6, 1):
            for gy in (-6, 1):
                ic_line(cx, cy, [(gx, gy), (gx + 5, gy), (gx + 5, gy + 5), (gx, gy + 5)], closed=True, w=1.3)
    elif kind == "monitor":
        ic_line(cx, cy, [(-7, -5.5), (7, -5.5), (7, 3.5), (-7, 3.5)], closed=True, w=1.3)
        ic_line(cx, cy, [(0, 3.5), (0, 6.5)], w=1.3)
        ic_line(cx, cy, [(-3.5, 6.5), (3.5, 6.5)], w=1.3)
    elif kind == "film":
        ic_line(cx, cy, [(-5.5, -7), (5.5, -7), (5.5, 7), (-5.5, 7)], closed=True, w=1.3)
        for y in (-4, 0, 4):
            ic_line(cx, cy, [(-3.6, y), (-2.4, y)], w=1.3)
            ic_line(cx, cy, [(2.4, y), (3.6, y)], w=1.3)
    elif kind == "export":
        ic_line(cx, cy, [(-1, -6), (-6, -6), (-6, 6), (6, 6), (6, 1)], w=1.3)
        ic_line(cx, cy, [(-1, 1), (6, -6)], w=1.5)
        ic_line(cx, cy, [(1.5, -6), (6, -6), (6, -1.5)], w=1.5)
    elif kind == "play":
        ic_fill(cx, cy, [(-3.5, -6), (6, 0), (-3.5, 6)])
    elif kind == "check":
        ic_line(cx, cy, [(-6, 0.5), (-2, 4.5), (6, -4.5)], w=2.0)
    elif kind == "tokens":
        for x in (-7, -2, 3):
            ic_line(cx, cy, [(x, -2.5), (x + 4, -2.5), (x + 4, 2.5), (x, 2.5)], closed=True, w=1.2)
    elif kind == "tree":
        ic_line(cx, cy, [(-4.5, 5), (0, -4), (4.5, 5)], w=1.3)
        for x, y in ((0, -4.5), (-4.5, 5), (4.5, 5)):
            sx.circle(cx + x, cy + y, 2.0, fill=WHITE, stroke=None)
    elif kind == "stack":
        for y in (-5, 0, 5):
            ic_line(cx, cy, [(-6, y), (6, y)], w=2.2)
    elif kind == "fold":
        ic_line(cx, cy, [(-7, -5), (-1, 0), (-7, 5)], w=1.4)
        ic_line(cx, cy, [(7, -5), (1, 0), (7, 5)], w=1.4)
    elif kind == "link":
        ic_line(cx, cy, [(-6.5, 3), (-3, 6.5), (0.5, 3), (-3, -0.5)], closed=True, w=1.4)
        ic_line(cx, cy, [(6.5, -3), (3, -6.5), (-0.5, -3), (3, 0.5)], closed=True, w=1.4)
    elif kind == "cycle":
        pts = ic_arc(cx, cy, 5.5, math.radians(60), math.radians(360))
        ex, ey = pts[-1]
        ic_fill(cx, cy, [(ex - 3, ey - 0.5), (ex + 3, ey - 0.5), (ex, ey + 3.5)])
        ic_line(cx, cy, [(-1.8, -1.8), (1.8, 1.8)], w=1.4)
        ic_line(cx, cy, [(-1.8, 1.8), (1.8, -1.8)], w=1.4)


def badge(kind, cx, cy, col, r=11):
    sx.circle(cx, cy, r, fill=sx.gradient([col, _shade(col)], angle=-90), stroke=None)
    icon(kind, cx, cy)


def _shade(col, f=0.78):
    r, g, b = (int(col[i:i + 2], 16) for i in (1, 3, 5))
    return "#%02X%02X%02X" % (int(r * f), int(g * f), int(b * f))


# ---------------------------------------------------------------------------------------------------- pieces
def band(y, n, title, col):
    sx.circle(L + 9, y - 4, 9, fill=col, stroke=None)
    sx.text(str(n), L + 9, y - 0.5, 10.5, WHITE, anchor="center", weight="bold")
    sx.text(title.upper(), L + 25, y, 10.5, col, font=SANS, weight="bold", tracking=1.3)


def card(x, y, w, h, col, title, lines=(), kind=None, mono=True, size=10.5, step=15.5, top=44):
    sx.rect(x, y, w, h, radius=9, fill=CARD, stroke=FAINT, width=0.9, shadow=SHADOW)
    sx.rect(x, y + 10, 3.5, h - 20, radius=1.75, fill=col, stroke=None)
    tx = x + 14
    if kind:
        badge(kind, x + 26, y + 21, col)
        tx = x + 44
    sx.text(title, tx, y + 25.5, 12.5, INK, weight="bold")
    for i, s in enumerate(lines):
        dim = s.startswith("·")
        sx.text(s, x + 14, y + top + i * step, size, DIM if dim else INK, font=MONO if mono else SANS)


def down(x, y0, y1, col=DIM):
    sx.arrow((x, y0), (x, y1), col=col, w=1.4, head=6.5)


def right(x0, x1, y, col=DIM):
    sx.arrow((x0, y), (x1, y), col=col, w=1.4, head=6.5)


def pill(x, y, s, col):
    w = 8.2 + 6.1 * len(s)
    sx.rect(x, y - 11, w, 16, radius=8, fill=TINT[col], stroke=col, width=0.8)
    sx.text(s, x + w / 2, y + 0.5, 9.5, col, anchor="center", weight="bold")


with sx.doc("bg-motion-architecture", W, H):
    sx.rect(0, 0, W, H, fill=PAGE, stroke=None)

    # ------------------------------------------------------------------------------------------- 1. authoring
    band(26, 1, "Who writes the animation", INK)
    srcs = [("Timeline and canvas", "timeline", ["Record, + Key, Expression ▾", "Parent ▾, Markers ▾, drags"]),
            ("Python  splinx.anim.*", "code", ["keys, markers, rig, clips,", "space, repeaters, textanim"]),
            ("Agent and MCP", "spark", ["run_command anim.*", "check_layout, check_motion"]),
            ("Narration", "wave", ["word times from the voice", "→ markers.fromNarration"])]
    srccol = [BLUE, ORANGE, PLUM, TEAL]
    sw = (R - L - 3 * 16) / 4
    for i, (t, k, ls) in enumerate(srcs):
        x = L + i * (sw + 16)
        card(x, 38, sw, 78, srccol[i], t, ls, kind=k, mono=False, size=11, top=48)
        down(x + sw / 2, 117, 140, srccol[i])

    # ------------------------------------------------------------------------------------------- 2. commands
    sx.rect(L, 142, R - L, 50, radius=9, fill=sx.gradient(["#1B1846", "#2D2A78"], angle=0), stroke=None,
            shadow=SHADOW)
    badge("terminal", L + 24, 167, "#4C6EF5")
    sx.text("anim.* and effect commands", L + 44, 162, 12.5, WHITE, weight="bold")
    sx.text("one undo step each", L + 232, 162, 11, "#AEB4E8")
    sx.text("setKey · setExpression · marker.* · parent · null · clip.make/clock · place3d · followPath · "
            "type.animate · repeat · renderFrames · export · exportLottie", L + 44, 180, 10.5, "#D8DBF0", font=MONO)
    down(L + 330, 192, 226, BLUE)
    down(R - 250, 192, 226, BLUE)

    # ------------------------------------------------------------------------------------------- 3. the document
    band(220, 2, "What the document holds", BLUE)
    DY, DH = 230, 124
    card(L, DY, 300, DH, BLUE, "Rest pose", ["layers: Vec<Arc<Node>>", "every object as drawn,", "unanimated",
                                              "· undo: whole-document", "·   snapshots, shared Arcs"],
         kind="layers", step=15)
    card(L + 316, DY, 430, DH, BLUE, "Animation  (doc.animation)",
         ["duration, fps, looping", "tracks: Track { node, prop, keys, expr }",
          "  keys: Key { t, value, ease } in time order", "  prop: X Y Rotation Scale Opacity Fill …",
          "        Along · Effect { effect, pointer }", "markers · parents · follows · clip clocks"],
         kind="keys", step=14.5)
    card(L + 762, DY, R - L - 762, DH, PLUM, "Live effects with keyable numbers",
         ["Trim Path        start end offset", "Repeat           copies offset step",
          "Animate Text     range selectors", "3D Scene         camera, depth z",
          "· read through Prop::Effect by", "·   JSON pointer, keyed like any prop"],
         kind="wand", step=14.5)

    # ------------------------------------------------------------------------------------------- expressions
    band(404, 3, "Expressions, compiled once when set", ORANGE)
    pill(L + 330, 404, "once per edit", ORANGE)
    stages = [("lex", "tokens", "numbers, names,", "strings, ops"),
              ("parse", "tree", "precedence", "climbing"),
              ("stack code", "stack", "Vec<Op>, locals", "sized up front"),
              ("fold", "fold", "constants", "evaluated now"),
              ("resolve refs", "link", "prop(id,'x') →", "slots, edges"),
              ("cycle check", "cycle", "DFS from inputs;", "refuse a circle")]
    cw = (R - L - 5 * 22) / 6
    CY = 416
    for i, (t, k, a, b) in enumerate(stages):
        x = L + i * (cw + 22)
        card(x, CY, cw, 70, ORANGE, t, [a, b], kind=k, mono=False, size=10.5, step=14, top=46)
        if i < 5:
            right(x + cw + 3, x + cw + 20, CY + 35, ORANGE)
    ex = L + 330 + 120
    down(ex, DY + DH, CY - 2, ORANGE)
    sx.text("expr source", ex + 8, 386, 10, ORANGE, weight="bold")

    # ------------------------------------------------------------------------------------------- 4. one frame
    FY = 538
    band(FY - 8, 4, "One frame at time t", BLUE)
    sx.text("Animation::frame(doc, t)", L + 172, FY - 8, 11, BLUE, font=MONO, weight="bold")
    pill(L + 470, FY - 8, "every frame", BLUE)
    # a small timeline: keys on a track and the playhead at t
    tx0, tx1, ty = L + 560, R - 8, FY - 13
    sx.line(tx0, ty, tx1, ty, stroke=FAINT, width=2.2, cap="round")
    sx.line(tx0, ty, tx0 + 0.52 * (tx1 - tx0), ty, stroke=BLUE, width=2.2, cap="round")
    for f in (0.06, 0.24, 0.41, 0.70, 0.88):
        kx = tx0 + f * (tx1 - tx0)
        on = f < 0.52
        sx.poly([(kx, ty - 5), (kx + 5, ty), (kx, ty + 5), (kx - 5, ty)], closed=True,
                fill=BLUE if on else CARD, stroke=BLUE, width=1.2)
    px = tx0 + 0.52 * (tx1 - tx0)
    sx.line(px, ty - 11, px, ty + 11, stroke=ORANGE, width=2.0)
    sx.poly([(px - 5, ty - 15), (px + 5, ty - 15), (px, ty - 9)], closed=True, fill=ORANGE, stroke=None)
    sx.text("t", px + 8, ty - 7, 11, ORANGE, weight="bold")

    fw = (R - L - 4 * 22) / 5
    frame = [("Evaluate", "ease", ["Evaluator per frame", "keys → ease(x)", "expr: stack VM,", "seeded noise, pure"]),
             ("Transform", "rotate", ["T = M·C·R·S·C⁻¹", "parents: ∏ up chain", "follow: point and",
                                      "heading at s·L"]),
             ("Write", "pencil", ["only animated nodes", "Arc::make_mut:", "copy node + its", "ancestors, rest shared"]),
             ("Expand clips", "clips", ["instance clock:", "τ = (t − t₀)·r", "loop: τ mod D", "nest ≤ 8 deep"]),
             ("Share", "share", ["PoseCache: equal →", "previous Arc", "all layers equal →", "frame unchanged"])]
    for i, (t, k, ls) in enumerate(frame):
        x = L + i * (fw + 22)
        card(x, FY, fw, 108, BLUE, t, ls, kind=k, step=15)
        if i < 4:
            right(x + fw + 3, x + fw + 20, FY + 54, BLUE)
    down(ex, CY + 70, FY - 2, ORANGE)
    sx.text("compiled Program", ex + 8, FY - 26, 10, ORANGE, weight="bold")
    sx.poly([(L, DY + 80), (L - 22, DY + 80), (L - 22, FY + 54)], stroke=BLUE, width=1.4)
    right(L - 22, L - 2, FY + 54, BLUE)

    # ------------------------------------------------------------------------------------------- 5. drawing
    EY = FY + 164
    band(EY - 8, 5, "Drawing the posed document", PLUM)
    card(L, EY, 560, 120, PLUM, "Live effects evaluate on the posed nodes",
         ["Trim Path: window [s, e] by arc length, sₖ⁻¹ by Newton",
          "Repeat step: copy k = f + aᵏ(z − f), a = λ·e^(iθ)",
          "Animate Text: per glyph amount = ease(shape(c))",
          "3D Scene: project, order labels by ray–box test",
          "Motion paths, shape keys: path at t"], kind="wand", step=14.5)
    card(L + 580, EY, R - L - 580, 120, TEAL, "Renderer caches keyed by node pointer",
         ["geometry · expanded strokes · text layout", "clip paths · effect art · filtered pixels",
          "an unchanged Arc hits every cache, so a", "frame costs about its moving objects"],
         kind="grid", step=15)
    right(L + 562, L + 578, EY + 60, PLUM)
    sx_share = L + 4 * (fw + 22) + fw / 2
    sx.poly([(sx_share, FY + 108), (sx_share, FY + 130), (L + 280, FY + 130), (L + 280, EY - 26)],
            stroke=BLUE, width=1.4)
    down(L + 280, EY - 26, EY - 2, BLUE)
    sx.text("posed document", sx_share + 8, FY + 127, 10, BLUE, weight="bold")

    # ------------------------------------------------------------------------------------------- 6. outputs
    OY = EY + 174
    band(OY - 8, 6, "Outputs", GREEN)
    outs = [("Canvas and Timeline", "monitor", ["playback poses through", "one PoseCache; a still",
                                                "stretch is drawn once"]),
            ("renderFrames", "film", ["threads, own caches;", "repeats written, not", "drawn; blur: m moments"]),
            ("export → ffmpeg", "export", ["raw frames piped in", "order: mp4 webm", "gif mov, no files"]),
            ("exportLottie", "play", ["sample every frame,", "fit fewest cubic keys,", "check every frame"]),
            ("Checks", "check", ["check_layout per frame", "check_motion: hops,", "blinks; layering"])]
    ow = (R - L - 4 * 16) / 5
    for i, (t, k, ls) in enumerate(outs):
        x = L + i * (ow + 16)
        card(x, OY, ow, 94, GREEN, t, ls, kind=k, mono=False, size=11, step=15)
    bus = OY - 34
    down(R - 330, EY + 120, bus, PLUM)
    sx.line(L + ow / 2, bus, L + 4 * (ow + 16) + ow / 2, bus, stroke=PLUM, width=1.4)
    sx.circle(R - 330, bus, 3.2, fill=PLUM, stroke=None)
    for i in range(5):
        down(L + i * (ow + 16) + ow / 2, bus, OY - 2, PLUM)

    sx.text("Every stage is a pure function of the document and t: the same frame in the app, a headless export, "
            "the web build, and on any thread.", L, H - 34, 11, DIM)
    sx.text("Data flows top to bottom; orange is compile time (once per edit), blue and plum run per frame, "
            "green consumes frames.", L, H - 16, 11, DIM)

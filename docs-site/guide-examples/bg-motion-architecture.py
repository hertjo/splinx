from splinx import draw as sx

# The motion engine end to end: who writes the animation, what the document holds, how one frame is made, and
# where frames go. Each box names the real types and functions; the bands read top to bottom in the order data flows.
INK, DIM, FAINT = "#16143C", "#6B6F86", "#C9CCDA"
BLUE, ORANGE, GREEN, PLUM = "#3B5BDB", "#E8590C", "#2B8A3E", "#7048E8"
TINT = {BLUE: "#EEF1FD", ORANGE: "#FDF0E8", GREEN: "#EAF5EC", PLUM: "#F2EEFD", INK: "#F3F3F7"}
MONO, SANS = "JetBrains Mono", None
W, H = 1240, 1030
L, R = 44, W - 24


def band(y, title, col):
    sx.text(title.upper(), L, y, 10.5, col, font=SANS, weight="bold", tracking=1.2)


def box(x, y, w, h, title, lines, col, mono=True, size=10.5):
    sx.rect(x, y, w, h, radius=7, fill=TINT[col], stroke=col, width=1.1)
    sx.text(title, x + 10, y + 19, 12.5, INK, weight="bold")
    for i, s in enumerate(lines):
        sx.text(s, x + 10, y + 38 + i * 15.5, size, INK if not s.startswith("·") else DIM, font=MONO if mono else SANS)


def down(x, y0, y1, col=DIM):
    sx.arrow((x, y0), (x, y1), col=col, w=1.2, head=6)


def right(x0, x1, y, col=DIM):
    sx.arrow((x0, y), (x1, y), col=col, w=1.2, head=6)


with sx.doc("bg-motion-architecture", W, H):
    # ---------------------------------------------------------------- 1. authoring
    band(26, "1  Who writes the animation", DIM)
    srcs = [("Timeline and canvas", ["Record, + Key, Expression ▾", "Parent ▾, Markers ▾, drags"]),
            ("Python  splinx.anim.*", ["keys, markers, rig, clips,", "space, repeaters, textanim"]),
            ("Agent and MCP", ["run_command anim.*", "check_layout, check_motion"]),
            ("Narration", ["word times from the voice", "→ markers.fromNarration"])]
    sw = (R - L - 3 * 16) / 4
    for i, (t, ls) in enumerate(srcs):
        x = L + i * (sw + 16)
        box(x, 38, sw, 74, t, ls, INK, mono=False, size=11)
        down(x + sw / 2, 112, 136)

    # ---------------------------------------------------------------- 2. commands
    sx.rect(L, 138, R - L, 46, radius=7, fill=INK, stroke=None)
    sx.text("anim.* and effect commands: one undo step each", L + 12, 157, 12, "#FFFFFF", weight="bold")
    sx.text("setKey · setExpression · marker.* · parent · null · clip.make/clock · place3d · followPath · "
            "type.animate · repeat · renderFrames · export · exportLottie", L + 12, 175, 10.5, "#D8DBF0", font=MONO)
    down(L + 330, 184, 216)
    down(R - 250, 184, 216)

    # ---------------------------------------------------------------- 3. the document
    band(210, "2  What the document holds", BLUE)
    box(L, 218, 300, 128, "Rest pose", ["layers: Vec<Arc<Node>>",
                                       "every object as drawn,",
                                       "unanimated",
                                       "· undo: whole-document",
                                       "·   snapshots, shared Arcs"], BLUE)
    box(L + 316, 218, 430, 128, "Animation  (doc.animation)",
        ["duration, fps, looping",
         "tracks: Track { node, prop, keys, expr }",
         "  keys: Key { t, value, ease } in time order",
         "  prop: X Y Rotation Scale Opacity Fill …",
         "        Along · Effect { effect, pointer }",
         "markers · parents · follows · clip clocks"], BLUE)
    box(L + 762, 218, R - L - 762, 128, "Live effects with keyable numbers",
        ["Trim Path        start end offset",
         "Repeat           copies offset step",
         "Animate Text     range selectors",
         "3D Scene         camera, depth z",
         "· read through Prop::Effect by",
         "·   JSON pointer, keyed like any prop"], BLUE)

    # ---------------------------------------------------------------- expression compiler (side)
    band(420, "3  Expressions, compiled once when set", ORANGE)
    stages = [("lex", "numbers, names,\nstrings, ops"), ("parse", "precedence\nclimbing"),
              ("stack code", "Vec<Op>, locals\nsized up front"), ("fold", "constants\nevaluated now"),
              ("resolve refs", "prop(id,'x') →\nslots, edges"), ("cycle check", "DFS from inputs;\nrefuse a circle")]
    cw = (R - L - 5 * 22) / 6
    for i, (t, d) in enumerate(stages):
        x = L + i * (cw + 22)
        sx.rect(x, 430, cw, 62, radius=7, fill=TINT[ORANGE], stroke=ORANGE, width=1.1)
        sx.text(t, x + cw / 2, 449, 12, INK, anchor="center", weight="bold")
        for j, s in enumerate(d.split("\n")):
            sx.text(s, x + cw / 2, 466 + j * 14, 10.5, DIM, anchor="center")
        if i < 5:
            right(x + cw + 2, x + cw + 20, 461, ORANGE)
    down(L + 330 + 120, 346, 428, ORANGE)
    sx.text("expr source", L + 330 + 128, 390, 10, ORANGE)

    # ---------------------------------------------------------------- 4. one frame
    band(522, "4  One frame at time t:  Animation::frame(doc, t)", BLUE)
    fw = (R - L - 4 * 22) / 5
    frame = [("Evaluate", ["Evaluator per frame", "keys → ease(x)", "expr: stack VM,", "seeded noise, pure"]),
             ("Transform", ["T = M·C·R·S·C⁻¹", "parents: ∏ up chain", "follow: point and", "heading at s·L"]),
             ("Write", ["only animated nodes", "Arc::make_mut:", "copy node + its", "ancestors, rest shared"]),
             ("Expand clips", ["instance clock:", "τ = (t − t₀)·r", "loop: τ mod D", "nest ≤ 8 deep"]),
             ("Share", ["PoseCache: equal →", "previous Arc", "all layers equal →", "frame unchanged"])]
    for i, (t, ls) in enumerate(frame):
        x = L + i * (fw + 22)
        box(x, 532, fw, 104, t, ls, BLUE)
        if i < 4:
            right(x + fw + 2, x + fw + 20, 584, BLUE)
    down(L + 330 + 120, 492, 530, ORANGE)
    sx.text("compiled Program", L + 330 + 128, 516, 10, ORANGE)
    sx.poly([(L, 300), (L - 22, 300), (L - 22, 584)], stroke=BLUE, width=1.2)
    right(L - 22, L - 2, 584, BLUE)

    # ---------------------------------------------------------------- 5. drawing the frame
    band(668, "5  Drawing the posed document", PLUM)
    box(L, 678, 560, 118, "Live effects evaluate on the posed nodes",
        ["Trim Path: window [s, e] by arc length, sₖ⁻¹ by Newton",
         "Repeat step: copy k = f + aᵏ(z − f), a = λ·e^(iθ)",
         "Animate Text: per glyph amount = ease(shape(c))",
         "3D Scene: project, order labels by ray–box test",
         "Motion paths, shape keys: path at t"], PLUM)
    box(L + 580, 678, R - L - 580, 118, "Renderer caches keyed by node pointer",
        ["geometry · expanded strokes · text layout",
         "clip paths · effect art · filtered pixels",
         "an unchanged Arc hits every cache, so a",
         "frame costs about its moving objects"], PLUM)
    right(L + 562, L + 578, 737, PLUM)
    sx_share = L + 4 * (fw + 22) + fw / 2
    sx.poly([(sx_share, 636), (sx_share, 652), (L + 280, 652), (L + 280, 662)], stroke=BLUE, width=1.2)
    down(L + 280, 662, 676, BLUE)
    sx.text("posed document", sx_share + 8, 649, 10, BLUE)

    # ---------------------------------------------------------------- 6. where frames go
    band(846, "6  Outputs", GREEN)
    outs = [("Canvas and Timeline", ["playback poses through", "one PoseCache; a still", "stretch is drawn once"]),
            ("renderFrames", ["threads, own caches;", "repeats written, not", "drawn; blur: m moments"]),
            ("export → ffmpeg", ["raw frames piped in", "order: mp4 webm", "gif mov, no files"]),
            ("exportLottie", ["sample every frame,", "fit fewest cubic keys,", "check every frame"]),
            ("Checks", ["check_layout per frame", "check_motion: hops,", "blinks; layering"])]
    ow = (R - L - 4 * 16) / 5
    for i, (t, ls) in enumerate(outs):
        x = L + i * (ow + 16)
        box(x, 856, ow, 92, t, ls, GREEN, mono=False, size=11)
    bus = 810
    down(R - 330, 796, bus, PLUM)
    sx.line(L + ow / 2, bus, L + 4 * (ow + 16) + ow / 2, bus, stroke=PLUM, width=1.2)
    for i in range(5):
        down(L + i * (ow + 16) + ow / 2, bus, 854, PLUM)

    sx.text("Every stage is a pure function of the document and t: the same frame in the app, a headless export, "
            "the web build, and on any thread.", L, H - 34, 11, DIM)
    sx.text("Data flows top to bottom; orange is compile time (once per edit), blue and plum run per frame, "
            "green consumes frames.", L, H - 16, 11, DIM)

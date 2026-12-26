"""The drawing API on one screen, for people and for agents, printed by ``sx.help()``.

The help sheets summarise the core drawing calls of :mod:`splinx.draw` and each pack's public names in compact
lines, so that a reader or an agent writing a script can find a call without opening the full reference.
``sx.help(obj)`` also prints one object's signature and docstring, finding a name in whichever pack defines it.
"""
from __future__ import annotations

import inspect

SHEET = r"""splinx.draw as sx: figures as vector PDFs (units: pt, origin top-left, y down); sx.help(obj | "Name"): one signature, any pack

DOCUMENTS
  sx.single(name, W, H, draw, check=False)            draw() → OUT/name.pdf
  sx.frames(name, n, W, H, draw, workers=1, check=False)  draw(k), k = 1..n → OUT/name-k.pdf
  with sx.doc(name, W, H): ...            the same by hand   sx.OUT = "figs": the output folder
  sx.INCREMENTAL = True   unchanged frames are skipped (images / read-backs always redraw)   sx.QUIET = False: "wrote …"
  sx.quick(stride=3, scale=0.5) or $SPLINX_QUICK=1: preview() keeps every 3rd frame, rasters at half resolution,
    exports skipped, timeline labelled "quick": check layout, then run without it; sx.quick_settings(), sx.raster_scale()

LOOK  (every shape takes fill=, stroke=, width=, dash=[on, off], cap=, opacity=0..100)
  sx.paint(fill, stroke, weight, dash, cap)   default look for the shapes that follow
  with sx.style(stroke="#0500b5", width=2): ...
  sx.opacity(handle, pct)                 free while the shape is queued
  sx.finish("film"|"glow"|"dream"|"noir"|"teal_orange"|"lens", bloom=, vignette=, grain=, exposure=, contrast=, tone=…)
    the frame's finish pass (app-side, canvas = export); settings may be sx.Values; sx.FINISH_PRESETS; None removes

SHAPES  (return a Pending handle; handle.id sends the queue and gives the object id)
  sx.poly(P, closed=False)   sx.multi([P1, P2, …])   sx.circle(x, y, r)   sx.rect(x, y, w, h, radius=0)
  sx.line(x1, y1, x2, y2) | sx.line(a, b)   sx.polyline(P) (open)   sx.dot(x, y, r)   color= is the stroke
  sx.dots(P, r=1.6, col)     sx.image(rgb_uint8, x, y, w, h, smooth=False, opacity=None)   sx.svg("art.svg" | "<svg…>", x, y, w=None, h=None) → drawing fn   sx.tikz(code, x, y, w=None, labels="text", replace=None) → TikzFigure (fig.code = … recompiles in place; sx.tikz_examples()); sx.export_tikz("fig.tex", units="cm", standalone=True) writes the figure as TikZ
  sx.arrow(a, b, col, w=0.9, head=4.5, both=False, bend=0 (°, arc), tip="triangle"|"stealth"|"dot"|"bar")
  sx.connect(a, b, route="straight"|"elbow"|"curved", label=None, at=0.5, arrow="end"|"both"|"none") stays joined
  sx.layout(objects=None, kind="layered"|"tree"|"force", direction="down"|"right"|…) places shapes by connectors
  sx.brace(target, "bottom"|"top"|"left"|"right", label, size) → tip   sx.surround(target, pad=3, color)
  sx.link(eq, "part", target, amount=1, color) a term (colors={part: …}) and what it means lit together, a connector between
  B = sx.Brace(target, side, label, text=None, style="taper"|"line")  sx.BraceBetweenPoints(a, b, label, direction)
    drawing functions (follow their target): B.brace / B.label alone, B.tip(), B.with_label("$y$") to Transform to
  sx.underline(target, gap=2)  sx.cross(target)  sx.backdrop(target, pad=3, color="#fff")
    target: (x0, y0, x1, y1), a Drawing or a drawing function   sx.tex(..., colors={"x": "#0500b5"}); sx.part(fn, "x")
TEXT  (LaTeX, glyph outlines; % and # are escaped for you)
  sx.tex(s, x, y, size, color, anchor="left"|"center"|"right", bg=None) → width; y is the BASELINE
  sx.tex(..., valign="baseline"|"top"|"middle"|"bottom", maxw=None, min_size=None)   maxw shrinks to fit
  sx.texw(s, size) → width   sx.texbox(s, size) → {w, h, ascent, descent}   sx.tex_row([labels], x, y, size, gap=6) → x after the last
  splinx.tex.set_preamble(r"\documentclass…\begin{document}")
PLAIN TEXT  (ordinary fonts, as glyph outlines: Write, Transform and FadeIn(lag=) work glyph by glyph like LaTeX)
  sx.text(s, x, y, size=12, color, anchor, valign, font="Inter", weight="regular"|"semibold"|100–900, italic=False,
    style=None, tracking=0 (1/1000 em), features=["smcp"], bg=None, maxw=None, colors={"part": col}) → width
  sx.textbox(s, size) → {w, h, ascent, descent}  sx.textw  sx.fonts()  sx.bibliography(f) sx.cite(k) → [1] sx.citations()

PLOTS  P = sx.Plot(x0, y0, w, h, (xa, xb), (ya, yb))   data coords, y UP inside the box
  P.X(x) P.Y(y) P.P(xs, ys) → pt     P.frame(xt=[(v, "$v$")], yt=[…], xl=, yl=, grid=True, box=False)
  P.line(xs, ys, col, w, dash)   P.lines([(xs, ys), …])   P.steps(edges, vals)   P.area(xs, lo, hi, col, op)
  P.dots(xs, ys, r, col)   P.heat(arr, lo, hi, stops)   P.text(s, x, y, size, col, anchor, dx, dy)
  sx.legend([(label, col, "line"|"dash"|"dot"|"step"|"box")], x, y, size=None (label_size(): 6.5 on paper, larger on bigger canvases), gap=None, row=False) → (w, h)
  sx.label_size(size=None, base=6.5) default label size: base × sx.type_scale() (1 up to a 300 pt canvas, in proportion beyond)
  glow=True | "#hex" | size | {color, size, opacity, mode} on any shape, P.line, sx.arrow: a halo in its colour (screen on
    dark backgrounds)   shadow=True | {x, y, blur, opacity, color}   blur=radius   sx.glow_effects(glow, appearance)
  effects=[sx.effect("distort.roughen", size=4), ("warp.flag", {"bend": 40}), sx.svg_filter("Glow", xml=None, scale=None)]
    live effects on any shape (roughen, zigZag, puckerBloat, twist, tweak, warp.*, stylize.scribble, roundCorners,
    feather…: effect.list) and SVG filters on its pixels ("Bevel", "Rough Edges"…: sx.svg_filters(); xml: your <filter>)
  sx.ink(col=None) → (ink, muted, hairline) for axes and labels: light on a dark sx.background (sx.INK, sx.MUTED, sx.HAIR)
  sx.cmap(vals, lo, hi, [(0, "#fff"), (1, "#000")]) → uint8 RGB      sx.SEQ, sx.DIV: default colour maps
  sx.gradient(stops, kind="linear"|"radial"|"conic"|"diamond", angle=, center=, radius=, start=, end=, aspect=, repeats=,
    method="classic"|"perceptual"|"hue-clockwise"|"hue-counterclockwise", spread="pad"|"repeat"|"reflect", mirror=False) → a fill= / stroke= paint
LAYOUT  (take drawing functions, return placed ones, worked out when drawn: they follow what moves)
  sx.group(*fns)  sx.shift(fn, dx, dy)  sx.scale(fn, k, about)  sx.rotate(fn, deg, about)  sx.move_to(fn, (x, y), anchor)
  sx.next_to(fn, target, "right"|"left"|"above"|"below", buff=6, align="center"|"top"|…)  sx.align_to(fn, target, "left")
  sx.to_edge(fn, "top"|…, buff=10)  sx.arrange(*fns, direction="right", buff=8, at=None)  sx.grid(fns, cols, buff=8, cell=None)
PALETTES
  pal = sx.Palette.load("design/palette.json")   pal.navy, pal.ink, pal.dark(), pal.names()
  sx.use_palette(pal); with sx.doc(name, W, H, svg=True)   SVG colours → var(--c-name), ink → currentColor
  sx.style_profile() → .palette .backgrounds .fonts .avoid .rules: the house style (Preferences › Agent Style)
  sx.Palette.profile() its colours by name (pal.navy, pal.night); $SPLINX_STYLE or $SPLINX_SUPPORT_DIR pick the file

LOOKING WITHOUT RENDERING
  sx.check(scale=1, min_pt=4.5, lines=True) → ["overlap: …", "off-canvas: …", "crossed: …", "tiny: …"]
  sx.check_layout(ids=None, artboard=None) → [{kind, message, ids, bounds}]: the engine's View › Check Layout
  sx.sheet(name, frames=None, dpi=60) → one PNG of first/middle/last frame

PARAMETERS  (Script panel: a control each, moving it re-runs; else the default or $SPLINX_PARAMS {name: value})
  sx.slider(name, lo, hi, default=lo, step=None) → float (int slider when step is an int)   sx.checkbox(name, False)
  sx.param(name, default, lo, hi, step): kind from default (slider, bool, [options] dropdown)   sx.color(name, hex)

ENGINE
  sx.session() → Session (headless splinx-cli serve; one per process)   sx.use(Session.connect(7980))
  $SPLINX_PORT: session() is that app; with $SPLINX_LIVE=1 (the app's Script panel) sx.live() is True and
    single()/doc() redraw the app's document of that name in place
  s.queue(command, **params) / s.flush() / s.ex(command, **params) / s.call(method, params)

GOTCHAS
  P.heat(arr): arr[0] is the BOTTOM row (y up); don't flip it yourself.
  legend() stacks items DOWNWARD by gap (row=True: left to right, measured); gap=0 stacks them on one spot.
  tex() places the baseline at y, not the top; texw() measures before placing.
  A failing call raises SplinxError naming the command and your script line; LaTeX errors raise LatexError.
  workers > 1 forks: draw may be a closure, but must not rely on state changed inside other frames.

PACKS  (all their names are sx.<name> too; each loads when first used; sx.help("anim") etc. lists one)
  anim     timeline, transitions, morphs, camera, values; exports (frames, mp4, gif, webp, mov / webm with alpha, web)
  plot     charts, number lines, polar / complex planes, implicit curves, matrices and tables
  geo      polygons, stars, arcs, sectors, rings, angle marks, exact booleans
  three    live solids (extrude, revolve, models, UV maps); Scene3D: shaded surfaces, hidden lines, orbits; splats
  cs       syntax-coloured code blocks, graphs with layouts
  diagram  sx.Penrose: declare shapes and relations (contains, disjoint, near…); an optimiser finds the layout
  physics  vector fields, stream lines, flows
  chem     molecules by name / CID / SMILES (PubChem, cached), XYZ / SDF / PDB, 3D ball and stick
           proteins, cartoons and folding: sx.help("protein")
  math     import splinx.math as sm (or sx.math): adaptive plots, linear maps, matrices, complex analysis
  deck     sx.deck: slide-deck palettes (OKLab, WCAG, inferred from logos), figures matching the deck
"""

PACK_SHEETS = {
    "diagram": r"""DIAGRAM  (sx.Penrose: Penrose-style declarative diagrams; page points, y down)
  D = sx.Penrose(W, H, x=0, y=0, padding=8, seed=0)
  shapes (each parameter a number, "?" free, or a function of other shapes: lambda: A.center + [0, -A.r - 12]):
    D.circle(center, r)  D.rect(center, width, height, radius=)  D.ellipse(center, rx, ry)  D.line(start, end)
    D.arrow(start, end, head=, bend=)  D.polygon(points, center, scale)  D.text(s, center, size)  D.equation(tex, ...)
    D.polyline([p0, p1, …] or lambda: PathData, closed=, arrow="end"|"start"|"both"|"mid"): points fixed / "?" /
      lambda: A.center (a triangle on its vertices), or curves from splinx.diagram.paths (arc, circularArc, wedge…)
    style: fill=, stroke=, stroke_width=, opacity=, glow=, dash=, color= (text), hidden=True
  D.ensure(name, *args)  must hold: contains, disjoint, overlapping, touching, atDist, equal, lessThan, greaterThan,
    inRange, smallerThan, minSize, maxSize, onCanvas, perpendicular, parallel, collinear, notCrossing, outsideOf,
    above, below, leftOf, rightOf (or a function returning violations, ≤ 0 when it holds)
  D.encourage(name, *args, weight=1)  made small: near, nearPt, sameCenter, repel, repelPt, notTooClose, centerArrow,
    centerLabel, labelNear, above, below, leftOf, rightOf, minimal, maximal, equal, horizontal, vertical
  every shape stays on the canvas; free sizes stay positive
  D.solve(seed) → Solution (.ok, .violation pt, .x, .history)   D.variations(n, seed)   D.use(solution)
  D() / sx.add(D) draws it   D.settle(t) the optimiser's path played (t 0…1)   D.between(a, b, t) glides from layout
    a to b keeping the constraints (D.path(a, b, steps))   shape.num("center") the solved values
  PENROSE'S LANGUAGES  D = sx.penrose(domain, substance, style, x=0, y=0, seed=0) → solved sx.Penrose (PenroseError: line)
    Domain: type Set / type V <: Point / predicate P(Set a, Set b) / function F(Set a) -> Set
    Substance: Set A, B / Subset(B, A) / C := F(A) / Label A $A$ / AutoLabel All / Weight(a, 3) (literals) /
      Vertex v_i for i in [0, 5] / Face f_i := MkFace(c, v_i, v_j) for i in [0, 5], j in [0, 5] where j == (i+1) % 6
    Domain extras: symmetric predicate Edge(Vertex a, Vertex b); notation "{ a, b }" ~ "MkEdge(a, b)"
    Style: canvas { width = 800 height = 700 }  forall Set x; Set y where Subset(x, y) { … }: x.icon = Circle { r: ?
      fillColor: rgba(…) }  ensure contains(y.icon, x.icon, 5)  encourage near(…)  layer a above b; values: ?, numbers,
      "strings", #hex, (x, y), x.icon.r + 10, norm / vdist / max / min / unit / rot90…; Circle, Rectangle, Ellipse,
      Line, Arrow, Polygon, Polyline, Path (d: …), Equation, Text with Penrose's property names; Polygon { points:
      [a.icon.center, b.icon.center, c.icon.center] } follows its vertices; endArrowhead / startArrowhead /
      midArrowhead (an oriented edge); strokeDasharray: "5 4"
    Style extras: global { scalar gap = 40 } (namespaces, typed decls), locals (k = 2 in a block), forall Node a, b;
      … with …; collect Node m into ms where In(m, b) foreach Box b { numberof ms, average(listof icon.center from
      ms) }; match_id / match_total; where x has math label; r: ?[12] (free from 12); g = ? (a free number);
      v[0]; ensure a < b / a == b; layer: one order for all; one match per (facts, objects), as Penrose
    3D: lookAt(eye, center, up), perspective(fovy, aspect), ortho, project / projectDepth / projectList(qs,
      model, proj, view), rotate3d, toHomogeneous…, R * q (matrix products); vec3 q = (?, ?, ?) (free points in
      space); depth: … (drawn far to near); params.turn read live: D.params["turn"] = t redraws without solving
    CURVES: perimeter, signedArea, turningNumber, totalCurvature, curvatures(pts, closed, mode), tangentVectors,
      normalVectors, binormalVectors, offsetCurve, evoluteCurve, elasticEnergy…, samplePath(spline), lerpList(xs, t);
      ensure isConvex / isLocallyConvex / isEquilateral / isEquiangular(pts, true); layout = [a, b] + "… in a": stages
    QUERIES (shapes as Penrose sees them): signedDistance, closestPoint, closestSilhouettePoint, rayIntersect /
      rayIntersectNormal / …Distance, shapeDistance (+ Circle/Rect/Line/Poly/Ellipse/Group variants), bboxPts;
      random / diskRandom / circleRandom / sphereRandom / triangleRandom (sampled once per seed), hsva, sampleColor,
      setOpacity, TeXify, Penrose(); every Penrose computation, constraint and objective by its name
    GROUPS: Group { shapes: [a, b]  clipPath: clip(m) } (members and clip drawn only in it: fills cut exactly, lines
      where they leave), Image { href: "x.svg" | "x.png" } (sx.penrose(..., base=folder)), rotation: degrees;
      arrowheads straight, concave, perp, line, doubleLine, loop; D.group(members, clip=), D.image(href, …)
    PATHS & MARKS: pathFromPoints, quadratic/cubicCurveFromPoints, interpolatingSpline, arc, circularArc, wedge,
      repeatedArcs, angleMark(v, a, b, r), rightAngleMark(v, a, b, size), orientedSquare, ticksOnLine, chevron,
      midpointOffset; angleBetween, angleFrom, angleOf, cross2D, rotateBy, lineLineIntersection, barycenter,
      circumcenter, circumradius, incenter, inradius, toRadians, atan2, acos…; Style coordinates: origin at the canvas
      centre, y up; where clauses: Edge(a, b) as e (e.arrow: one per edge), w := Add(u, v) (matches the definition)
  BUNDLED DOMAINS  sx.penrose("sets" | "graphs" | "linear" | "geometry", substance, theme="dark"|"light"): only the
    Substance is needed (theme="light": colours for a white page)
    sets: Set, Subset, Disjoint, Intersecting   graphs: Node, Edge, Root   linear: VectorSpace, Vector, In,
    Orthogonal, Unit, w := Add(u, v)   geometry: Point, Segment, Midpoint, RightAngle, Collinear, EqualLength
    simplicial: Vertex, e := MkEdge(a, b), f := MkFace(a, b, c), Picked(x), Center(v) (a fan)   trianglemesh:
    t := MakeTriangle(i, j, k), MakeEdge, MakeCorner(at, a, b) (angle mark), MakeDualEdge(s, t)   exterior: Vector,
    w := Wedge(u, v), Orthogonal; DDG lecture figures, animated: examples/diagram/crane/*.py
  examples: diagram/penrose_basics.py, penrose_trio.py (+ trios/sets.*), penrose_domains.py (all four),
    penrose_cotan.py (+ trios/cotan.*: the cotan formula, as in a DDG lecture), penrose_star_link.py (+ trios/
    simplicial.*: star, closure and link of a vertex, from an indexed Substance), penrose_tetrahedron.py (a camera),
    penrose_curvature.py (osculating circle, turning angle), penrose_walk_on_spheres.py (queries),
    penrose_stokes.py (a grid clipped to a region)
""",
    "math": r"""MATH  (import splinx.math as sm, or sx.math; dark lecture palette, overridable; sky = positive, violet = negative)
  sm.math_theme(bg=…, sky=…) → sm.Theme (roles: bg ink soft sky violet lilac deep grid major axis pos neg i j k eigen)
  sm.phase_colors(phase) → hex (cyclic sky → lilac → violet → deep; arg 0 = sky)   sm.phase_wheel(x, y, r, hole=0, hue=False): their key (a disc)
  sm.fplot(P, f, a=None, b=None, color, width=1.4, tol=0.25) adaptive y = f(x), cut at poles / jumps, clipped
  sm.sample_function(f, a, b, P) → [(xs, ys)]   sm.clip_polyline(pts, box) → runs   sm.clip_segments(A, B, box)
  more sx.help(…): "math-calculus", "math-dynamics" (fractals), "math-number" (primes, zeta), "math-geometry" (proofs),
    "math-symmetry" (groups), "math-curves", "math-mesh", "math-prob", "math-manifold", "math-live" (native, keyable)
LINEAR MAPS  (P = sx.Plot(…): the plane's window; data units, y up)
  L = sm.LinearMap(P, M=None, mode="auto", ghost=True, basis=True, cell=True, det=True)  sx.add(L)
    bent grid, î sky / ĵ violet, unit cell filled by det sign, det readout; M: array, sx.Value or sm.Matrix (live)
  L.to(A, mode=None)  L.apply(A) (from I to A along its path, then · what was there)  L.reset()   animations
  L.matrix() now   L.pt(v) data → pt   L.extras.append(lambda L, M: …) drawn on top
  sm.MatrixPath(M, "auto"|"linear"|"polar"|"exp", start=None)(t) → matrix; .mode, .note
    linear keeps shared eigenvectors; polar (R·S) never singular when both dets > 0; exp = start·exp(t log(start⁻¹M))
    auto: linear unless it would pass through det = 0, then polar (path.note says so); an explicit mode wins
  sm.LinearPlane(P, M, step=1, minor=2, cap=240)  the grid alone: covers the window's preimage (no holes)
EIGEN
  sm.eigen2(M) → sm.Eigen2: .kind "distinct"|"defective"|"scalar"|"complex", .values, .vectors, .lines [(λ, v)], .r, .theta
  sm.LinearMap(P, eigen=True, readout=True)  eigenlines glow (sky λ > 0, violet λ < 0) with λ; L.show_eigen() / L.hide_eigen()
  sm.EigenProbe(L, n=24, r=1)  ring of unit vectors v and images Mv; those staying on their line glow; sx.add(probe)
PRODUCTS AND BASES  (drawing functions to sx.add; their steps are animations to play one by one)
  mv = sm.MatVec(L, v, A=None, eq=(x, y))  A v = v₁a₁ + v₂a₂ tip to tail; mv.steps() → 4; mv.result()
  cb = sm.ChangeOfBasis(L, A, B, eq=(x, y))  basis b₁ b₂ + its grid (cb.show()); cb.steps() → B, A, B⁻¹; cb.matrix = B⁻¹AB
SPACE
  S = sm.LinearSpace3D(x, y, w, h, M=None, az=-55, el=22, n=2, det=True, eigen=False)  vector paths, no z-buffer
    lattice of [−n, n]³ (3 paths), unit cube → parallelepiped filled by det sign, î ĵ k̂ sky / violet / lilac
  S.to(A) S.apply(A) S.reset() (3×3 MatrixPath)  S.turn(az=…, el=…) camera  S.show_eigen()  S.project(P3) → pt, depth
MATRICES  (M = sm.Matrix(entries, x, y, size=14, brackets="["|"("|"|"|"||"|"", anchor="left"|"center", aug=None); sx.add(M))
  entries: numbers (ints / Fractions exact, floats → fractions with den ≤ max_den, else digits=2) or LaTeX; None blank
  each change returns its animation (play them in the order made): M.to(entries, style="tick"|"pop"|"fade")
    M.set(i, j, v, color=None)  M.recolor([(i, j)], col)  M.morph(entries) glyphs fly (as TransformMatchingTex)
  M.highlight(i, j, style="fill"|"box", color)  i or j None: a row / column; ranges: a block  M.highlight_row(i)
    M.highlight_column(j)  M.unhighlight(i=None, j=None)  M.dim(rows, cols) / M.undim()   (animations)
  live: M.numeric()  M.center(i, j)  M.cell_box(i, j)  M.row_box(i)  M.column_box(j)  M.bbox()   built: M.values() M[i, j]
  sm.LinearMap(P, M): the plane follows M live; a lit column glows its basis vector (M.column_level(j))
  row ops (exact, arithmetic shown; labels="right"|"below"|"none"): M.swap_rows(i, j)  M.scale_row(i, k)  M.add_row(dst, src, k)
  for s in M.rref(group=False): sx.play(s)   M.inverse() → [A | I], row ops, A⁻¹ alone   M.transpose() (arcs)
  M.append_row(v) M.append_column(v) M.remove_row(i) M.remove_column(j) M.augment(B) M.take_columns(j0, j1)
  AB = sm.MatMul(A, B, x, y)  row · column lit, dot product written, c_ij pops in: AB.steps() (one per entry), AB.done()
    AB.A AB.B AB.C (Matrix objects)  AB.value (exact)   sm.Matrix(…, reserve=entries) keeps room for blanks
  D = sm.Determinant(A, x, y, method="auto"|"cross"|"sarrus"|"cofactor", where="right"|"below")  D.steps()  D.value
FACTORISATIONS  (the equation at (x, y) with its matrices; F.steps(): factors applied to L right to left, the acting one lit)
  sm.EigenDecomposition(L, A, x, y) A = P D P⁻¹, eigenvectors drawn moving   sm.SVD(L, A, x, y) A = U Σ Vᵀ, circle → ellipse
  sm.Factorization(L, A, [(name, F), …], x, y, modes=None)  any product; .P .D .Pinv / .U .S .Vt
COMPLEX  (f takes numpy complex arrays; P = sx.Plot(…) the window, data units)
  G = sm.ConformalGrid(P, f=None, domain=None, step=0.5, minor=2, marks=[z, …], critical=True)  sx.add(G)
    lines x = c sky, y = c violet, refined once (tol 0.25 pt), cut at poles and branch cuts, clipped to the window
    marks stay square where f′ ≠ 0, open to the true angle (lilac) at critical points; critical points dotted
  G.to(g, path=None)  G.apply(g) (g of what is there)  G.reset()   animations, played in the order made
  sm.power_path(k): z^(1+(k−1)u), angles at 0 grow evenly   sm.ApplyConformal(G | drawing, f, P, path=None)
  sm.critical_points(f, box) → zeros of f′   sm.cderiv(f, z)   G.map_now()(z)   G.lines_data(kind) G.style()
  sm.domain_color(P, f, res="auto", stops=None, modulus="lines"|"shade"|None, base=2, line_width=1.1, strength=0.55,
    brightness=0.92, phase_lines=0)  phase → colour (stops: the loop, default sky lilac violet deep; arg 0 = first),
    |f| = base^k lines; one smooth image ~6 ms/frame; sm.domain_rgb(P, f, …) → uint8; colouring=sm.colouring(…) shares them
  sm.domain_color(P, f, mode="vector", n=12)  crisp sectors (nested wedges, seam-free) + modulus lines; stills/PDF
  sm.phase_net(P, f, n=12, color=None)  rays arg f = θ_k + circles |f| = 2^k (vector)   sm.phase_sectors(P, f, n)
SPHERE  (stereographic projection from N = (0, 0, 1) onto the equatorial plane: 0 = S, |z| = 1 the equator, ∞ = N)
  sm.stereo(P3) → z   sm.stereo_inv(z) → P3 (∞ allowed)   sm.mobius(M, z) on the extended plane
  R = sm.RiemannSphere(x, y, w, h, f=None, az=-60, el=22, unit=None, lift=1, grid=True)  sx.add(R); stops=, colouring=, … as domain_color
    per-pixel sphere (u = 1) / plane (u = 0) with the phase colours of f; hidden-line grid; R.turn(az=…, el=…)
    sm.LiftToSphere(R): every point slides along its ray from N (R.lift 0 → 1)   R.rays(zs)  R.add_curves(fn, col)
    R.opacity (Value) fades the surface, curve / ray opacities may be callables; az=-90, el=90: straight down, a 2D plot
  sm.SphereMap(x, y, w, h, f, net=True)  f painted on the sphere with its net, ∞ included; stops=, brightness=, … too
  fl = sm.MobiusFlow(R | P, a=-1, b=1, kind="elliptic"|"hyperbolic"|"loxodromic")  sx.add(fl); fl.run(T)  fl.map(z, t)
CONTOURS  (γ(t), t ∈ [0, 1] → complex; γ.d its derivative, else spectral / Chebyshev; polylines too)
  sm.contour_integral(f, γ, n=256) trapezoid on closed curves (exponential), Gauss–Legendre on open   sm.residue(f, z0, r)
  sm.winding_number(γ | pts, z0) → int   sm.circle_contour(c, r, turns=1)  sm.ellipse_contour(c, a, b, angle)
  C = sm.ContourIntegral(P, f, γ, panel=Q, poles=[…], family=False)  sx.add(C); C.trace() → I(s) in Q, ends at
    2πi Σ Res (ringed); γ(t, λ) with family=True: C.deform(λ), jumps by 2πi·Res as a pole is swept   C.expected()
""",
    "math-live": r"""LIVE MATHS  (import splinx.math as sm; native effects in the document: editable in the app, every number a Timeline track)
LIVE COMPLEX  (native, keyable effects in the document; f as text: "(z^2 - a)/(z^2 + 1)", other names = parameters)
  d = sm.live_domain(P, f, a=1, a_im=0, palette="splinx"|"perceptual"|"classic", modulus="lines"|"shade"|"none",
    phase_lines=0, marks=False, functions=[…], step=0)  d.key("a", t, v)  d.expression("a", "sin(t)")  d.set(…)
  g = sm.conformal_grid(P, "exp(z)", t=1, step=0.5, minor=2, homotopy="linear"|"power"|"custom", k=2)  g.key("t", …)
  sm.conformal_map(obj, f, P=None, t=1)  any art through f   sm.domain_color(P, "z^3 - 1", live=True)
  sm.ceval(f, z, **params) → complex / array   sm.zeros_poles(f, box, cells=64) → ([(z, order)], [(z, order)])
LIVE LINEAR  (native Linear Map effect; the matrix is a Timeline track, moves follow the engine's matrix paths)
  L = sm.linear_plane(P, M=I, eigen=False, svd=False, rows=False, probe=None, circle=False, orientation=False,
    ghost=True, basis=True, cell=True, det=True, theme="dark"|"light", path="auto"|"linear"|"polar"|"exp")
  L.to(M, at=None, duration=1)  L.apply(M)  L.inverse()  (step keys)   L.parts {name: id}   L.key("t", …)
  sm.LinearMap(P, M, live=True): the same plane, .to/.apply record steps   sm.linear_map(obj, M, P=None, t=1)
  sm.eigen(M) → {kind, values, lines, det, svd, polar, log}   sm.matrix_path(M, t, path, start) → {path, note, matrices}
LIVE GEOMETRY  (native Construction effect; free points drag in the app and are Timeline tracks)
  G = sm.construction(P, objects=None, theme="dark")   or   G = sm.Construction(P, live=True)
  A = G.point(x, y, "A")  G.on(c, t)  G.midpoint(A, B)  G.foot(Q, l)  G.intersect(a, b, which)  G.circle(O, A | r)
  G.segment/line/ray(A, B)  G.perpendicular(l, Q)  G.parallel(l, Q)  G.bisector(A, B)  G.tangent(c, P, which)
  G.polygon(*pts)  G.reflect/rotate/translate(…)  G.angle(A, V, B, arcs=1, readout=False)  G.length/area/calc(…)
  G.locus(point, driver, a, b, trace=True)  G.equal_ticks(seg, n)  G.move(name, x=…, t=…, to=…, at=…)
  G.key(name, "x", t, v)  G.reveal(name, t)  G.values()  G.proof(steps)   sm.proof_template("thales"|"angleSum"|
  "pythagoras"|"inscribedAngle", narrate=False)   sm.construction_eval(objects) → values
LIVE FLOWS  (native Vector Field, Flowing Particles, Flow in Space; f as text "[y, -sin(x) - damping*y]" or a preset)
  V = sm.vector_field(P, f=None, preset="pendulum"|"dipole"|"vortex"|"saddle"|"vanDerPol"|"duffing"|"predatorPrey",
    spacing=16, bands=5, streaks=False, quiver=False, eigen=False, trajectories=[(x, y)], damping=…)
  V.points [fixed points]  V.parts {name: id}  V.key("damping", t, v)  V.grow("Trajectory 1", at, duration)
  sm.phase_portrait(P, "[…]", live=True)   sm.flow_particles(P | rect, f, preset, over=V, count=3000, life=3,
    trail=0.4, seeds="region"|"grid"|"ball"|"points", blend="normal"|"add")   frames reproduce exactly
  A = sm.attractor("lorenz"|"rossler", mode="trajectory"|"cloud", pair=1e-9, orbit=deg/s, rho=28)  A.key  A.orbit
  sm.separation_plot(rect, "lorenz", delta=(1e-9, 0, 0))   sm.separation("lorenz") → {lyapunov, doubling, distance}
  sm.field_integrate(f, start, t1, method="rk4"|"rk45")  sm.field_fixed_points(f, box)  sm.field_streamlines(f, box)
""",
    "math-dynamics": r"""DYNAMICS, CHAOS, FRACTALS  (import splinx.math as sm; every name also sx.<name>; dark, glowing at the edges)
  sm.fractal(P, "mandelbrot" | "julia", c=-0.8+0.156j, iters="auto", res="auto", coloring="glow"|"density"|"bands",
    stops=None, inside=None)  escape-time image over P's window, quick enough per frame; sm.fractal_rgb(…) → uint8
  P = sx.Plot(0, 0, W, H, *sm.complex_window(centre, width, W / H))   w = sm.zoom_width(w0, w1, u)  exponential zoom
    (constant speed; detail grows with depth; doubles hold to width ~1e-12)   sm.escape_time(z0, c, iters) smooth counts
  sm.bifurcation(P, f=None (logistic), seeds=6, transient=400, keep=300, gamma=0.5)  P's window: r across, x up
  cw = sm.Cobweb(P, sm.logistic(r), x0, steps=40); cw.draw(upto=7.5)  staircase revealed (float: partway); cw.orbit
  path = sm.trajectories("lorenz"|"rossler"|"thomas"|"aizawa"|F, starts (n, 3), dt=0.005, steps=4000, **params)
    → (steps+1, n, 3), RK4, all particles at once; sm.SYSTEMS
  sm.attractor_trails(S, path, upto=k, length=400, colors=None, w=1.4, glow=True) fading glowing trails in a Scene3D
    (S = sx.Scene3D(…, res=0.25) when only trails are drawn)
  pts = sm.ifs("fern"|"sierpinski"|"dragon"|(maps, probs), n=100_000)  chaos game, (n, 2) y up → P.dots(…); sm.IFS
  phase portraits of x' = u(x, y), y' = v(x, y), f(x, y) → (u, v):
    sm.phase_portrait(P, f, starts=[(x, y), …], t=20, arrows=0) stream lines, dashed nullclines, saddle separatrices,
    classified fixed points (filled stable, ring unstable, ring+cross saddle, ring+dot centre), trajectories
    → {points, nullclines, separatrices, paths}
    sm.fixed_points(f, box | P) → [FixedPoint(x, y, J, eigenvalues, kind, stable, name)]   sm.classify(J)
    sm.nullclines(f, box) → (u = 0 lines, v = 0 lines)   sm.separatrices(f, fp, box)
  fl = sm.ODEParticles(P | S, f | "lorenz", n=2000, dt=0.01, duration=10, trail=0.5, color="speed")  thousands of
    particles with fading trails coloured by speed; sx.add(fl); sx.play(fl.run(10)); fl.draw(t) a still; fl.positions(t)
  examples: math/mandelbrot_zoom.py, julia_morph.py, logistic_map.py, lorenz_attractor.py, lorenz_particles.py
""",
    "math-number": r"""NUMBER THEORY  (import splinx.math as sm; every name also sx.<name>)
  sm.primes(n) sieve → array   sm.is_prime(n | array)   sm.gaussian_primes(radius) → (a, b) rows
  sm.ulam(n) square-spiral cells (y up)   sm.sacks(n) r = √k, θ = 2π√k   sm.polar_spiral(values) (r, θ) = (v, v):
    primes curl into arms, then rays as the view widens (primes up to ~10⁶: rasterised dots)
  sm.times_table(N, k) (N, 2, 2) chords i → k·i mod N on the unit circle (float k morphs; 2 cardioid, 3 nephroid)
  sm.zeta(s) complex arrays (Euler–Maclaurin, ~1e-10)   sm.hardy_z(t) real, zero with ζ(½+it)
  sm.riemann_siegel_theta(t)   sm.zeta_zeros(n, t_max=None) → t of the first n zeros (14.1347, 21.0220, …)
  sm.euclid_squares(a, b) → [(x, y, side)] Euclid's algorithm as squares (last side gcd)
  examples: math/times_table.py, prime_spiral.py, zeta_critical_line.py, ulam_spiral.py
""",
    "math-geometry": r"""DYNAMIC GEOMETRY  (G = sm.Construction(P) on plot P, data coordinates; every object draws itself when called)
  free points: G.point(x, y, "A") numbers / sx.Value / functions, G.point(lambda: (x, y), "C"), G.on(circle | line, t)
  derived: G.midpoint G.foot(Q, line) G.intersect(a, b, which=0) (lines, circles; None where they don't meet)
    G.centroid G.circumcenter G.orthocenter (A, B, C)
  lines: G.line G.segment G.ray (A, B)  G.perpendicular(line, Q) G.parallel(line, Q) G.bisector(A, B)
    G.angle_bisector(A, V, B)   circles: G.circle(centre, through | radius) G.circumcircle(A, B, C)
  G.polygon(*points, fill=…)   ang = G.angle(A, V, B, label="α", readout=True) arc + live degrees; ang.degrees()
  style keywords on any: col, w, dash, glow, fill, r (point size), size, offset, anchor; obj.styled(col=…)
  marks: G.equal_ticks(seg | A, n, B=B) (one count per class of equal segments) G.parallel_marks(seg, n)
    G.angle(A, V, B, arcs=n) (a right angle gets a square); page: sx.equal_ticks/sx.parallel_marks(a, b, n), sx.angle(…, arcs=n)
  G.locus(point, x, a, b, trace=False) the path a point draws while the Value x runs from a to b
  move a free point's Value and everything built on it follows; sx.Create(circle) draws it like a compass
  proofs: with persist.Scene(…) as sc: pf = sm.Proof(sc, x, y, width); pf.given/construct/step/claim(text, show=[…],
    mark=[…], highlight=[…], say="narration line", at="word"); pf.qed(); pf.finish()  (keys tied to narration words)
  examples: math/euclid_i1.py, inscribed_angle.py, nine_point_circle.py, pythagoras_rearrangement.py,
    thales_proof.py, inscribed_angle_proof.py
""",
    "math-symmetry": r"""GROUPS AND SYMMETRY  (import splinx.math as sm; every name also sx.<name>)
  D = sm.Dihedral(n) the 2n symmetries of a regular n-gon: D.names (Unicode) / D.tex_names (LaTeX), D.order,
    D.matrix(g) 2 × 2, D.mul(g, h) index of g∘h, D.table() Cayley table, D.index("sr"), D.is_reflection(g),
    D.motion(g, u) partway (u in [0, 1]): rotations turn, reflections flip over across their mirror
  nodes, edges = sm.cayley_graph(D, ["r", "s"], radius=1)  rotations outside, reflections inside; edges (g, h, name)
  V, F = sm.PLATONIC["tetrahedron"|"cube"|"octahedron"|"dodecahedron"|"icosahedron"]  unit vertices, faces CCW
  sm.rotation_axes(name) → {k: [axes]}   sm.rotate_about(axis, angle) 3 × 3
  sm.draw_polyhedron(S, V, F, R=None, center, size, col, edge, w, light, opacity, glow) shaded faces, back to front
  tiles = sm.wallpaper(group, motif (m, 2), cells=(5, 4)) copies under the group; sm.WALLPAPER: p1 p2 pm pg cm pmm
    p4 p4m p3 p6 p6m (mirrored copies reverse orientation: colour them by it)
  examples: math/square_symmetries.py, cayley_graph.py, platonic_solids.py, wallpaper_tilings.py
""",
    "math-curves": r"""CURVES  (import splinx.math as sm; every name also sx.<name>; derivatives numerical, any formula works)
  C = sm.SpaceCurve(lambda t: (x, y, z))   r, T, N, B = C.frame(t)   C.curvature(t) κ   C.torsion(t) τ   C.points(ts)
  sm.frenet_arrows(S, C, t, length=1, w=1.8, glow=True, labels=True, colors=None)  T, N, B arrows in a Scene3D
  centre, radius = sm.osculating_circle(f, t)  f(t) → (x, y); radius inf where κ = 0
  sm.evolute(f, ts) centres of curvature   sm.involute(f, ts, t0) a taut string unwound from t0
  uv, xyz = sm.geodesic(X, (u0, v0), (du, dv), length=5, steps=600)  X(u, v) → (x, y, z); RK4 on the geodesic
    equation with numerical Christoffel symbols; unit speed in space
  examples: math/frenet_frame.py, osculating_circle.py, involute.py, torus_geodesics.py
""",
    "math-gp": r"""GEOMETRY PROCESSING  (sm.gp: computed on triangle meshes; native sparse solves in splinx-cli, numpy fallback)
  L, M = sm.gp.laplacian(V, F), sm.gp.mass(V, F)   cotan Laplacian (sparse, positive semidefinite), lumped mass
  sm.gp.gradient(V, F, u) per face · sm.gp.divergence(V, F, X) per vertex (div ∇u = −L u)
  sm.gp.solve(A, b) (A sparse SPD: sparse Cholesky) · sm.gp.Sparse(n, rows, cols, vals), .diagonal(d), A + B, c * A
  sm.gp.eigenmodes(V, F, k) → λ ascending, φ (n × k) M-orthonormal: manifold harmonics (shift-invert Lanczos)
  sm.gp.geodesic_distance(V, F, source) (the heat method) · hm = sm.gp.heat_method(V, F): hm.heat(src), hm.distance
  sm.gp.geodesic_path(V, F, distance, start) → points down to the source
  sm.gp.mean_curvature_flow(V, F, steps=24, h=None, conformal=True) → snapshots (a genus-0 surface → a round sphere)
  sm.gp.fill_holes(V, F) → V, F, n (scans: close the holes first) · sphere_coordinates(X) · checkerboard(uv, cells)
  bunny: 35k vertices — a distance 0.2 s, 100 eigenmodes 2 s; cache with @sx.cached
  spectral: c = φᵀ M V; V_K = φ[:, :K] c[:K] rebuilds the shape from its first K harmonics
  sm.gp.conformal_flatten(V, F) → uv (n, 2): closed genus 0 onto the plane, angles kept (flow + stereographic)
  sm.gp.stereographic(X, pole) · sm.gp.angle_distortion(V, F, uv) per triangle (0: conformal)
  f = sm.gp.direction_field(V, F, n=1, smooth_steps=0) the smoothest n-direction field (n 1 vectors, 2 lines, 4
    crosses; Knöppel et al. 2013): f.vectors (n_v, n, 3), f.angle, f.energy; smooth_steps=3 for noisy scans
  faces, index = sm.gp.singularities(f) (index sum = χ) · sm.gp.streamlines(V, F, f, count=600) → curves (k, 3)
  pins: lines, pins = streamlines(…, anchors=True); sm.gp.on_surface(X, F, pin) the curve on any same-mesh shape X
    (a flow snapshot, a flattening): drawings ride along · sm.gp.locate(V, F, P, near) → (triangle, barycentric)
  examples: gp/heat_geodesics.py, gp/curvature_flow.py (bunny → sphere, a conformal checkerboard carried back),
    gp/manifold_harmonics.py (modes painted; the bunny rebuilt from K harmonics), gp/conformal_flatten.py,
    gp/direction_fields.py (streamlines flowing, singularities, crosses), gp/grand_tour.py (all of it at once:
    a cross field and distance bands ride the bunny → sphere → plane and back, crosses staying square)
""",
    "math-mesh": r"""MESHES  (import splinx.math as sm; V (n, 3) floats, F (m, 3) ints; every name also sx.<name>)
  V, F = sm.load_mesh(path, normalize=True)  OBJ / ASCII PLY, polygons fanned, unused vertices dropped, into [−1, 1]³
  V, F = sm.stanford_bunny()  downloaded once into the cache (Stanford 3D Scanning Repository), y up, χ = −3
  sm.face_normals  sm.vertex_normals  sm.vertex_areas  sm.angle_defect  sm.euler_characteristic(V, F)
  K = sm.gaussian_curvature(V, F)  angle defect / area   H = sm.mean_curvature(V, F)  cotangent Laplacian, Δx = −2Hn
  k1, k2 = sm.principal_curvatures(V, F)   d1, d2 = sm.principal_directions(V, F)  quadric fit, unit vectors
  total, two_pi_chi = sm.gauss_bonnet(V, F)  Σ angle defects = 2πχ exactly, however the mesh is bent
  sm.developability(V, F)  λ_min of Σ θ N Nᵀ per vertex: 0 where the star bends like paper (Stein–Grinspun–Crane)
  snaps = sm.developable_flow(V, F, iterations=300, step=None, keep=20, fixed=None)  bends towards piecewise developable
  sm.smooth_values(V, F, values, iterations=4)  per-vertex values averaged: show scanned-mesh curvature without speckle
  PIECES  P = sm.papercraft(V, F, pieces=36, tolerance=0.1, min_faces=120)  cut along creases into pieces that each
    flatten with ≤ tolerance area change (split until they do); P.pieces[k]: faces, verts, F, uv, stretch
    P.labels per face  P.seams (k, 2) cut edges  P.sheet (k, 2) packed offsets, P.sheet_size  P.colors() neighbours differ
  sm.segment_mesh(V, F, pieces)  labels   U = sm.flatten_patch(V, F, arap=8)  LSCM + as-rigid-as-possible
  sm.patch_stretch(V, F, U)  |log(flat area / area)| per face
  FOLD  U = sm.unfold(V, F, root=None, wave=0.6)  hinge by hinge: U.at(t) (3m, 3) corners, draw with U.F; U.flat()
  U = sm.unroll(V, F, uv, frame=None)  rolls a piece flat onto its pattern in one smooth motion, no tearing: U.at(t) (n, 3)
  sm.smoothing_flow(V, F, iterations=200, keep=20) blob without shrinking  sm.match_shape(VA, VB) B's shape on A's vertices
  DRAW  sm.draw_mesh(S, V, F, values=None, colors=None, R=None, material=None, place=True)  one pass into a Scene3D's
    z-buffer; values signed → sm.curvature_colors (violet < 0 < sky); colors (n, 3) 0–255; R rotates (y-up → z-up)
  70 000 triangles ≈ 0.05 s a frame (native); @sx.cached the flow and the pieces. Ray traced, coloured per vertex:
    sx.model((V, F, sm.curvature_colors(K)), x, y, w, h, preset="marble", render="raytraced")
  example: math/bunny_curvature.py (curvatures, Gauss–Bonnet, developable flow, cut, unfold, glue)
""",
    "math-calculus": r"""CALCULUS  (import splinx.math as sm; P = sx.Plot(…) the window, f takes numpy arrays; sky = positive, violet = negative)
  sm.derivative(f, x, n=1, method="auto"|"complex"|"richardson") complex step Im f(x+ih)/h (exact to rounding) when
    f takes complex numbers, else 5-point stencil + Richardson; n=2: f″; arrays of x too
  tg = sm.Tangent(P, f, x=0, h=1, curve=True, readout=True)  secant through x, x+h (violet) → tangent (sky) as h → 0
    run / rise dashed, slope readout; tg.approach(h=0) tg.move(x) animations; tg.slope(x=None, h=None); tg.x tg.h Values
  ed = sm.EpsilonDelta(P, f, a, L=None, eps=0.5, delta_max=None)  ε band (sky), δ band (violet), δ = δ(ε) computed,
    graph over the δ band lit; "no δ" at a jump; ed.shrink(eps) ed.delta(eps) ed.no_delta() ed.L (default: the limit)
    ed.lens((x, y, w, h), pad=2.6) an inset following the bands in, redrawn crisply at its scale; sx.add(ed, lens)
  sm.epsilon_delta(f, a, eps, L=None, delta_max=1) → the largest δ (0.0: none)
TAYLOR AND POWER SERIES  (f analytic near a and taking complex numbers: exact; else a Chebyshev fit)
  sm.taylor_coeffs(f, a=0, n=10) → a_0 … a_n (Cauchy integral by FFT on safe circles)   sm.convergence_radius(f, a,
    poles=None) nearest pole, else Cauchy–Hadamard on the coefficients (inf: entire)
  ts = sm.TaylorSeries(P, f, a=0, order=0, n_max=40, R=None, poles=None)  f (ink), T_n (sky), (a − R, a + R) shaded
    ts.to(n) terms join one by one (coefficients lerp in)  ts.poly(s) → T_s(x), complex too  ts.tex(n, terms=4) LaTeX
  sm.PowerSeriesDisc(Q, f, a=0, poles=[…], series=ts)  complex plane: disc |z − a| < R, poles ringed, radius
    dashed; domain colouring of f, or of T_n following ts (settles inside, swirls outside); stops=, colouring=, …
INTEGRALS
  sm.integrate(f, a, b, tol=1e-12) adaptive Gauss–Legendre (kinks, steps found by splitting)
  acc = sm.Accumulation(P, f, a=0, panel=Q, F0=0)  signed area a → x (sky above, violet below), F traced in Q with
    its tangent of slope f(x) (lilac), F(x) readout; acc.sweep(x)  acc.F(x) exact (table + Gauss), arrays too
  sm.darboux(f, a, b, n) → (lower, upper)   D = sm.Darboux(P, f, a, b, n=2, which="both"|"lower"|"upper")
    upper (violet) behind lower (sky) on P.riemann's rectangles keyed "lower<i>" / "upper<i>" by the first cells;
    D.refine(times=1) each cell splits, halves glide to their heights; D.sums() → (L, U); D.bounds(level)
SERIES
  ps = sm.PartialSums(L, terms, start=1, limit=None, limit_label=None)  on a sx.NumberLine L: hops S_{k−1} → S_k
    (sky forwards above, violet back below; the last 3 bright), ticks, limit (lilac), S_n readout; ps.to(n) ps.S
  gs = sm.GeometricSquares(x, y, size, ratio=0.5|0.25)  1/2 + 1/4 + … spiralling into the square, or three colours
    of 1/4 + 1/16 + … (a third each); pieces grow from their edge, labelled; gs.to(n)  gs.sum(n)  gs.pieces(n)
TWO VARIABLES  (f(x, y) takes numpy arrays; fields (x, y) → (u, v))
  sm.level_sets(P, f, levels=12 | [c…], n=160, colors=None, groups=5) → [(c, polylines)]  violet low → sky high,
    at even quantiles of f (spread by area), ≤ groups paths, cached   sm.level_colors(levels)   sm.gradient(f, X, Y)
  sm.gradient_field(P, f=None, field=None, n=16, scale="sqrt"|"linear"|"unit")  arrows: one path shafts, one heads
  fl = sm.GradientFlow(P, f, starts, field=None, mode="descent"|"ascent", noise=0, dt=0.02, duration=10, trail=0.6)
    rk4 on −∇f / +∇f / field; noise > 0: Langevin dX = field dt + √(2·noise) dW; dots (sky) + trails (violet)
    fl.run(T) animation  fl.positions(time)  fl.paths (steps+1, n, 2)   sm.flow_paths(field, starts, dt, steps, noise, seed)
  field= also takes anything with score(X) (sm.prob.GMM: Langevin on ∇log p)   sm.planar(g)(x, y): g of points (…, 2)
  sm.surface_with_levels(S, f, levels=10, n=64)  S = sx.Scene3D(…): surface by height (violet → sky → lilac),
    contours lifted (ink) and on the floor (soft; leave room under f in S's box); cached per camera
"""
,
    "math-prob": r"""PROBABILITY & TRANSPORT  (import splinx.math.prob as sp, or sm.prob; every name also sx.<name>)
  diffusion models, score fields, flow matching, bridges: sx.help("math-diffusion")
  sp.substream(seed, *keys) → numpy Generator (same draws in every frame and worker)
  sp.brownian_table(seed, ts, (n, d)) → increments (len(ts) − 1, n, d), cached
  sm.density_colors(v) → hex (v ∈ [0, 1]: bg → deep → violet → sky → lilac)   sm.density_lut(n) → uint8 n×3
MEASURES
  c = sp.Cloud(points, weights=None)  .x .w .n .d .mean .cov .affine(A, b) .sample(n, seed)
    sp.Cloud.moons(n, noise, seed) / .ring(n, radius) / .crescent(n) / .blobs(n, centers) / .spiral(n) / .gaussian(n)
  g = sp.GMM(weights, means, covs)  covs: σ², [σ_k²] or (K, d, d); sp.GMM.ring(8, radius=2, std=0.25), .lattice(n)
    g.pdf(X) g.logpdf(X) g.score(X) (∇ log p, exact) g.responsibilities(X) g.grid(P, n=96) → (F, xs, ys)
    g.sample(n, seed, labels=False) g.sample_with(z, k) (coherent) g.affine(A, b) g.scale(a) g.convolve(cov)
DRAWING  (P = sx.Plot(…); data units, y up)
  sp.density(P, g | f(X, Y) | F, levels=8, mode="auto"|"bands"|"raster", vmax=None, gamma=1.6) vector iso-bands
    (seam-free, PDF/HTML-safe); auto: raster only for heavy live frames; vmax fixed keeps colours steady
  sp.density_levels(vmax, levels, gamma) → levels   sp.density_raster(P, F, vmax) one smooth image
  sp.particles(P, X, r=1.1, color, opacity, groups=None, colors=None) one path per colour, 4 numbers a particle
  sp.trails(P, paths (T, N, 2), k, length=14, color, width=0.8, parts=3) recent steps fading to the tail
OPTIMAL TRANSPORT  (mu, nu: Clouds or (n, d) points, cost |x − y|^p, p=2; or weight vectors with C=)
  plan = sp.ot_exact(mu, nu, C=None, p=2)  exact: assignment (uniform, equal n) or network simplex (n·m ≤ 40000)
    plan.P .cost (= W₂² for p=2) .distance .u .v (duals: u_i + v_j ≤ C_ij, equal on the support) .dual
    .support() → (i, j, mass) heaviest first  .marginal_error() .barycentric_map() .X .Y .method
  plan = sp.sinkhorn(mu, nu, eps=None, scaling=0.5, tol=1e-9, history=False) log-domain, ε-scaling from max C;
    .u .v = f, g; .history: per ε {eps, P, cost, err, f, g}
  sp.wasserstein(mu, nu, p=2)  sp.wp_1d(x, y, p=1, a, b) exact 1D  col, u, v = sp.assignment(C)  sp.cost_matrix(X, Y, p)
  sp.w2_gaussian(m1, S1, m2, S2)  A, b = sp.brenier_gaussian(…)  m, S = sp.gaussian_geodesic(…, t)  sp.c_transform(φ, C)
PLANS DRAWN  (plans between clouds; t = 0 the source, 1 the target)
  L = sp.CouplingLines(P, plan, color=soft, width=0.6, classes=6, progress=1) ≤ 6 paths (log mass classes); L.grow()
    L.fade(to)   mc = sp.McCann(P, plan, r=1.6, paths=False) atoms at (1 − t)x + ty, sky → violet (OKLab); mc.to(1)
  sp.CouplingMatrix(plan | array | fn, x, y, w, h, levels=10, gamma=0.55, rows=None, cols=None, marginals=True)
    cells on the density ramp, merged into runs, nested: ≤ levels + 3 paths; marginals as bars (sky left, violet top)
  A = sp.SinkhornAnneal(mu, nu, eps_hi=max C, eps_lo=1e-3·max C, stages=36) precomputed; A.to(1) anneals; A.P() A.eps()
    A.cost() A.f() A.g() A.plan() A.exact; A.lines(P) thinning coupling lines; sp.CouplingMatrix(A.P, …) live
  sp.KantorovichPotentials(P, A | plan, parabolas=12, gaps=24) 1D, cost (x − y)²: f under (x − y_j)² − g_j, gap bars
  q = sp.QuantileView(P, x, y, a, b, p=1) F⁻¹ sky, G⁻¹ violet, area between = W₁; q.to(1) quantile mix; q.distance()
  gb = sp.GaussianBrenier(P, m1, S1, m2, S2, n=400, map=None|(M, c)) ellipses, samples on T(x) = Ax + b; gb.to(1)
    gb.cost() (E|T(x) − x|² of the map in use) gb.w2 gb.A gb.b gb.empirical(k) → (x, matched y)  sp.ellipse_points
BECKMANN ON GRAPHS  (edge (a, b) points a → b; div J = out − in; masses on nodes, same total)
  G = sp.TransportGraph(pos, edges, w=None) | sp.grid_graph(nx, ny) | sp.knn_graph(pos, k=5) | sp.complete_graph(k)
    | sp.path_graph(n);  G.distances() G.path(i, j) G.incidence() (B: +1 tail, −1 head)
  res = sp.beckmann(G, mu, nu, method="exact"|"entropic", eps=None) min Σ w|J| s.t. B J = μ − ν (= W₁, path metric)
    res.J .cost .W1 .plan .routes [(i, j, m, nodes)] .phi (1-Lipschitz certificate) .conservation_error()
  sp.divergence(G, J)   flow = sp.BeckmannFlow(P, res, classes=6, max_width=6) widths ∝ |J|, chevrons, sources sky,
    sinks violet; flow.grow(); flow.readout(x, y)   pk = sp.MassPackets(P, res, per_route=3, r=2.4); pk.run(loops)
SIMPLICES  (vertex k = the point mass e_k; Δ²: e₁ bottom left, e₂ bottom right, e₃ on top)
  T = sp.Ternary(cx, cy, side, labels=None, grid=4); sx.add(T)  T.pt(p) (…, 3) → pt  T.bary(xy)  T.grid_lines(n)
    T.bands(f(p), levels=8, n=48, vmax=None, gamma=1.6) nested vector bands  T.points(p, r)  T.curve(ps)  T.mesh(n)
  d = sp.Dirichlet(α): d.pdf(p) d.logpdf(p) d.sample(n, seed) d.mean d.var   V, F = sp.simplex_mesh(n)
  sp.Ternary(…, geometry="fisher_rao") curved grid (FR geodesics, even in FR distance); T.fisher_rao_lines(n)
  sp.fisher_rao(p, q) = 2 arccos Σ√(pq)  sp.fisher_rao_geodesic(p, q, t) (slerp of √p)  sp.hellinger(p, q)  sp.sqrt_lift(p)
  sp.simplex_lattice(n)  sp.barycentric(xy, verts)  sx.mesh_band_paths(xy, faces, values, levels) bands on any mesh
  tet = sp.Tetrahedron(cx, cy, size, az, el, labels, slice=None|c, points=fn(tet)) Δ³ (e₄ on top), translucent faces,
    hidden edges dashed; tet.turn(deg) tet.sweep(c) the slice {p₄ = c}; tet.pt(p (…, 4)) → (pt, depth)
  X = sp.ProductSimplex((2, 2) square | (3, 2) prism | (3, 3) duoprism, cx, cy, scale, az, el) the paper's layouts;
    skeleton = product of complete graphs; X.pt(x) X.xyz(x) X.cluster_triangle(a) X.turn(deg)   sp.View3(cx, cy, s, az, el)
CATEGORIES AND SDES  (each class keeps its own time convention, see its docstring)
  X = sp.integrate(x0, drift(x, t), g | g(t) | noise(x, t, dW), ts, seed=0, method="em"|"heun", project=None) seeded
  wf = sp.WrightFisher(α, x0, ts, seed) wf.paths wf.at(t) wf.stationary (= Dir(α))   dp = sp.DirichletPath(K)
    dp.pdf(x, t) dp.conditional(i, t) = Dir(1 + t e_i) dp.sample(n, t) (t = 0 uniform, t → ∞ a vertex)
  q = sp.CategoricalCTMC(K, "uniform"|"absorbing", rate) q.generator() q.transition(t) q.marginal(p0, t) q.sample(s0, ts)
COARSE-TO-FINE BECKMANN TRANSPORT  (Herter, products of simplices; α_k(t) = (1 − t)^{a_k}, prior N(0, diag σ_k²))
  code = sp.HierarchicalCode((3, 3), words) code.vertex(w) code.code(w) code.decode(x)
  F = sp.DBTMField((3, 3), a=(5, 1), sigma=0.55, weights=None|code, ts=200) exact field (Prop. 3.3): F.b(x)
    F.M(x) F.pbar(x) (b = a_k M (p̄ − x)) F.flow(x0, ds) → {s, X, tau, end} F.streamline(x0) F.project(x)
    F.commit_times() t*_k (Thm. 4.5) F.flow_times() ς*_k F.posterior(x, t) F.posterior_entropy(ts) F.snr(t)
  view = sp.CoarseToFine(X, F, n=60, seed, tol=0.05) prior particles: soft → violet (cluster) → sky (word);
    view.run(s) view.readout(x, y)   sp.CommitmentPlot(P, F, t=None) H / log v per level with t*_k dotted
""",
    "math-diffusion": r"""DIFFUSION  (import splinx.math.prob as sp; t = 0 data, t = 1 noise; exact for GMM data)
  S = sp.Schedule.vp_linear(beta_min=0.1, beta_max=20) | .vp_cosine(s=0.008) | .ve_geometric(sigma_min, sigma_max)
    x_t = α(t) x₀ + σ(t) ε;  S.alpha(t) S.sigma(t) S.f(t) (d log α/dt) S.g2(t) = dσ²/dt − 2fσ² S.g(t)
  D = sp.Diffusion(gmm | cloud, S, kde=0.06, t_min=1e-3) D.marginal(t) (a GMM) D.score(x, t) D.pf_velocity(x, t)
    D.drift(x, t) (reverse SDE: f x − g² score) D.sample_prior(n)
  fw = sp.ForwardNoising(P, D, n=1500, seed, bands=True, levels=8, vmax=None) coherent x_t = αx₀ + σε; fw.to(1)
  sde = sp.ReverseSDE(P, D, n=800, seed, steps=250, trail=0, trails_n=120)  ode = sp.ProbabilityFlow(P, D, …) same
    draws of p₁ (same seed); .t (1 → t_min) .run() .positions(t) .end() .paths (T, N, 2) .ts
  sp.ScoreField(P, D, t, n=17) compressed arrows, 3 length classes   sp.DensityEvolution(P, D, t) bands of p_t
  sp.mode_masses(X, centers) → share of points nearest each centre
FLOW MATCHING  (t = 0 noise N(0, I), t = 1 data; x_t = (1 − t)x₀ + t x₁)
  fm = sp.FlowMatching(gmm) fm.velocity(x, t) (closed form) fm.marginal(t) fm.flow(x0, steps) → (T, n, d)
  sp.cond_path(x0, x1, t)  x0, x1 = sp.ot_pairs(x0, x1) (exact minibatch OT)  sp.flow_paths_ode(v(x, t), x0, steps)
  rf = sp.RectifiedFlow(x0, x1, bandwidth=0.1) kernel velocity (approximate); rf.reflow() rf.paths rf.history
  sp.kernel_velocity(x0, x1, bw)  sp.straightness(paths)  sp.path_energy(paths) (≥ W₂² of the ends)
  view = sp.FlowPaths(P, paths, show=60) faint paths + particles (sky → violet); view.run()
BRIDGES  (μ at t = 0, ν at t = 1; the I2SB toy: clean at 0, degraded at 1)
  sp.brownian_bridge(a, b, ts, sigma, seed) → (T, n, d) pinned, variance σ² t(1 − t)   sp.path_length(paths)
  sb = sp.SchrodingerBridge(mu, nu, sigma_max=1, sigma_min=0.03) entropic OT with ε = 2σ² + Brownian bridges;
    sb.s (0 → 1 lowers σ) sb.to(1) sb.sigma() sb.plan() sb.pairs() sb.paths(ts) sb.lines(P) sb.bridges(P, n=40)
  toy = sp.I2SBToy(clean_gmm, tau=0.5, sigma=0.25) toy.degrade(n) → (x, y) toy.posterior(y) (exact GMMs)
    toy.posterior_sample(y) toy.posterior_mean(y) toy.paths(y, x0, ts)
EXAMPLES  examples/math/prob/: flagship_mit.py (diffusion, flow matching), flagship_dartmouth.py (simplices,
  coarse-to-fine), flagship_eth.py (I2SB toy, Schrödinger bridge) and one per tool
""",
    "math-manifold": r"""FORMS AND MANIFOLDS  (import splinx.math.manifold as mf, or sm.manifold; every name also sx.<name>)
  P = sx.Plot(…): data units, y up; signs use the theme: pos (sky) for det > 0, neg (violet) for det < 0
NUMBERS
  mf.signed_area(v, w) = det[v w]   mf.jacobian(F, X, Y) → (uₓ, u_y, vₓ, v_y)   mf.jacobian_det(F, X, Y)
  mf.curl2(alpha, X, Y) = ∂ₓb − ∂_y a for α = a dx + b dy (alpha(x, y) → (a, b))
  mf.circulation(alpha, c, h, n=64) ∮α around the square of side h at c, counter-clockwise
ORIENTED AREA
  mf.oriented_parallelogram(P, v, w, origin, opacity=22, arrows=True) filled by the sign of det; returns det
  fan = mf.SignedFan(P, v=(2, .5), r=1.4, theta0=.4, ghosts=16) w turns about the origin, ghosts stay behind;
    fan.sweep(θ) fan.area() fan.w(); fan.graph(P2) det[v w(θ)] traced against θ, signed colours
FORMS
  mf.covector_strokes(P, alpha, n=13, k=3, ticks=False) level strokes along ker α, up to k per cell by |α|
  tiles = mf.FormTiles(P, f, n=22, gap=.16, classes=5, F=None) f dx∧dy as signed tiles (≤ 2·classes paths);
    with F: tiles.to(1) carries them along (1 − s)·id + s·F
  g = mf.PullbackGrid(P, F, n=12, cells=True, fold=True) grid bent by (1 − s)·id + s·F as g.to(1); cells by
    sign and size of det DH, the fold det = 0 in ink; g.H(X, Y) g.det(X, Y)
  sq = mf.CirculationSquare(P, alpha, c, h=1) traced square, arrows; sq.shrink(h) sq.ratio() → sq.limit = dα
BUMPS AND PARTITIONS OF UNITY
  mf.flat_exp(t) e^(−1/t) (0 for t ≤ 0)  mf.smooth_step(t) 0 → 1 on [0, 1]  mf.radial_bump(r, r0, r1)
  mf.standard_bump(s) exp(1 − 1/(1 − s²)) on |s| < 1
  pu = mf.PartitionOfUnity.circle(k, half_width) | .interval(c, w) | .plane(c, r) | .sphere(centres, radius)
    pu.raw(x) (n, k) pu.weights(x) ρ_i (Σ = 1; NaN off the cover) pu.blend(x, colors) RGB pu.supports
    mf.PartitionOfUnity.tetrahedral() four cap centres for S²
  ring = mf.StackedBumps(cx, cy, r, pu, colors, h) bands stacked on a circle; ring.rise(1) ring.normalise(1)
  b = mf.BumpBuild(P) b.to(1) e^(−1/t), b.to(2) with its mirror, b.to(3) the smooth step
CHARTS
  mf.stereographic(pole=±1, flip=False) S² minus a pole → R² (flip: compose with a reflection, oriented atlas)
  mf.angle_chart(centre, half_width) arcs of S¹   mf.Chart(phi, inv, contains, name, color)
  A = mf.Atlas([N, S]) A.transition(a, b)(x, y) φ_b∘φ_a⁻¹ (NaN off the overlap) A.det(a, b, X, Y) A.overlap
  cp = mf.ChartPair(PA, PB, A, 0, 1, point, cell=.3, radius=2, step=.5) both grids, bent into each other; a point
    and its cell in step, filled by the sign of the Jacobian; cp.move(p) cp.det()
  mf.chart_grid_3d(S3, chart, radius, step) the chart's grid on a Scene3D sphere (after S3.place)
  bars = mf.IntegralBars(x, y, w, h, values, colors) bars.fill(k) one by one, bars.stack(1) into one column
SURFACES AND METRICS
  s = mf.ParamSurface(f, u_range, v_range) | .torus(R, r) | .sphere(r) | .moebius(R, width) | .peanut()
    s.grid(nu, nv) → X, Y, Z  s.metric(U, V) → E, F, G  s.area_density(U, V) = √(EG − F²)  s.area()
    s.normal(U, V)  s.frame_along(us, vs) → points, e1, e2, n (continuous; flips round a Möbius band)
  mf.tissot(P, g, n=9, r) unit ellipses of g(x, y) → (…, 2, 2)  mf.metric_ellipse(G, r)
  mf.blend_metrics([g1, g2], weights) Σ ρ_i g_i (positive definite)
STOKES
  cells = mf.CellCirculation(P, region(u, v) → (x, y), u_range, v_range, nu, nv, periodic_v, curl=f) cells
    tinted by dω with their own loops; cells.grow(1) loops to the edges, cells.cancel(1) inner edges fade
    cells.circulations(alpha) → (per cell ∮, boundary ∮)   mf.line_integral(alpha, pts)
  mf.oriented_boundary(P, curves, arrows=5, normals=True) outer ccw, holes cw; outward normals (n, t) positive
  col = mf.ColumnCollapse(P, f, x_edge=0) rows of H² = {x ≤ 0} integrate ∂ₓf onto the edge; col.sweep(1)
  pl = mf.Planimeter(P, curve) swept signed triangles, pl.trace(1), pl.area() → the enclosed area
FLOWS AND HOMOTOPIES
  mf.flow_paths2(field, X0, T, steps) rk4 → (steps + 1, n, 2)   mf.flow_map(field, X0, t)   mf.divergence2(field, X, Y)
  drag = mf.FormTransport(P, field, f, n=12, T=1.5) tiles of f dx∧dy dragged by the flow; drag.run() drag.areas()
  rib = mf.SweptRibbon(P, H(s, t), alpha) loops γ_t sweep a ribbon tinted by dα; rib.sweep(1)
    rib.difference() = ∫γ_t α − ∫γ₀ α = rib.swept()   mf.loop_integral(alpha, pts)
  mf.ray_potential(alpha, X, Y, centre) ∫₀¹ α along rays: a primitive of a closed form on a star-shaped set
  cube = mf.CubeLemma(P, f) f with ∫f = 0 on [0,1]²: cube.to(1) column integrals, to(2) balanced, to(3) primitive u
CURVATURE AND DEGREE
  mf.gauss_curvature(s, U, V) (LN − M²)/(EG − F²) = det dν   mf.total_curvature(s) ∫K dA (4π sphere, 0 torus)
  pts, nrm = mf.normal_patch(s, u0, v0, du, dv, n) a patch and its Gauss image on S²
  mf.angle_defects(V, F) discrete K per vertex (sum 2πχ)   mf.euler_characteristic(V, F)
  mf.circle_degree(f) for a lift f of a circle map   mf.preimages(f, q) → [(θ, ±1)]
  sp = mf.SignedPreimages(cx, cy, r, f, q) ω near q below, f*ω above (signed); sp.pull(1) sp.move(q)
    sp.signed_integral() = circle_degree(f) · sp.integral()
MOSER
  m = mf.MoserFlow(f, n=64) flat torus, ω₁ = f dx∧dy (mean 1): Δφ = f − 1 by FFT, X_t = −∇φ / ((1 − t) + t f)
    m.positions(P0, t) ψ_t   m.X(x, y, t)   m.density(x, y, t)   m.cell_masses(t, k) all 1/k² (ψ_t*ω_t = ω₀)
  view = mf.MoserView(P, m, k=10) density raster, a k×k grid carried by ψ_t; view.run(1)
COHOMOLOGY PICTURES
  D = mf.Diagram({key: (x, y, label)}, [(a, b, label)]) nodes and arrows; D.light(key | "a>b") D.dim(…) D.glow
  tok = mf.DiagramToken(D, path, labels) a dot riding a diagram chase; tok.go(k)
  fib = mf.FibreIntegral(P, w(x, t), e) blob on M × R: fib.to(1) squeezed to π_*w, fib.to(2) spread as e_*π_*w
EXAMPLES  examples/math/manifold/: forms.py, partition.py, charts.py, surfaces.py, stokes.py, flows.py, degree.py,
  moser.py, cohomology.py
""",
    "deck": r"""DECKS  (sx.deck: palettes for slide decks; the figures match the deck)
  p = sx.deck.palette()                       the default: Splinx's lecture colours, dark (bg #08072A, ink #ECE9FF)
  sx.deck.palette(main="#B94700", theme="light"|"dark")   derived in OKLCh around main, text pushed to WCAG contrast
  sx.deck.palette("ember")   named: sx.deck.PALETTES (splinx lilac ember forest crimson navy mono teal slate plum)
  sx.deck.palette("infer", logos=["a.svg", "b.png"], main=None)   logo colours (k-means in OKLab) → main, accent
  sx.deck.palette(["#main", "#accent", "#title"])  |  ({"main": …, "title": …})  |  ("palette.json")
  roles: p.bg p.ink p.muted p.hair p.main p.title p.accent p.band (header) p.header (header text) p.figure [series]
  p.check() → [{pair, ratio, needed, ok}]  p.ok()  p.notes (what fix moved)  p.swatches (logo colours, weights)
  p.preview("sheet.png" | ".pdf")   p.tex() → \splinxset{…}   p.css()   p.as_palette()   p.save / DeckPalette.load
  sx.deck.logo_colors(paths) → [(hex, weight)]   sx.deck.contrast(a, b)   sx.deck.mix(a, b, t)
  with sx.deck.use(p): …   sx.INK / MUTED / HAIR, default colours, sm.math_theme roles follow p (restored after)
  sx.deck.brand_palette(["#A31F34", "#8A8B8C"], name="MIT", sources=[url], mode="light"|"dark")  primary → title,
    header, main; accents filled in OKLab; WCAG by lightness only (p.notes); p.accents p.grid p.brand p.sources
  p.card("c.png" | "c.svg") 900 × 260 swatch card   p.markdown() role | hex | RGB   p.to_json(path) (+ rgb per role)
  CLI: python -m splinx deck palette --brand B --colors "#…,#…" --source URL --card c.png --json p.json
  A DECK IS ALWAYS sx.deck.new (the lecture template: title slide, header band, logos, fonts, footer, numbers);
    never draw title slides, headers or footers in a figure. Change only content and palette.
  sx.deck.new(dir, title=, subtitle=, presenter=, affiliation=, event=, date=, logo=[paths], palette="infer", …)
    a ready-to-build deck (main.tex, preamble, theme, palette.json, figs/intro.py sample); options: sx.deck.OPTIONS
  sx.deck.new(dir, title=, presenter=, palette_json=p.json, slides=[{"title": "Spirals", "animation": "s.py"}])
    the title slide, then one frame per spec: a title or {title, body (text | [bullets]), figure, animation (an
    sx.Anim or its script, via Anim.beamer), base, section, notes}; no sample, closing or thanks slides unless asked
  sx.deck.add_animation(dir, anim | "s.py", slide_title="…", body=None)   renders figs/<base>-*.pdf + the \janim
    frame into main.tex   sx.deck.add_frame(dir, "Title", body=[…], figure="figs/f.pdf")
    CLI: python -m splinx deck new DIR --title … [--palette-json p.json]   sx.deck.theme_file() install_theme(dir)
  sx.deck.set_notes(dir, frame, "text")   speaker notes (Beamer \note) of frame n (1-based)   sx.deck.notes(dir)
  sx.deck.move_frame(dir, frame, to)   reorders frames (lines move, notes with them)   sx.deck.list_frames(dir)
  sx.deck.build(dir, only=None|"pdf"|"handout"|"notes"|"web"|"animated", workers=None, animated_pdf=False, max_mb=90)
    build/<slug>.pdf, -handout.pdf, web/ (SVG + MP4 + manifest), <slug>.html offline   CLI: deck build DIR
  a.web(slides=True, deck=…) one animation alone as a styled HTML player (an approximation of the deck); a deck's
    HTML is deck build's (the real template pages)   CLI: python -m splinx slides s.py --html --deck talk/
""",
    "anim": r"""ANIMATION  (one scene(t), t in [0, 1), exported three ways; Script panel: a timeline to scrub, play, loop)
  a = sx.Anim(name, W, H, scene, duration=4, fps=30, loop=True, motion_blur=0)  motion_blur=0.5: exports average 8 moments
  a.frames(workers=4)   a.mp4(scale=2, bg="#ffffff", workers=4)   a.web(keyframes=None, lerp=True, bg=None)
  a.gif(scale=1, colors=128, workers=4)   a.webp(scale=2, quality=80, lossless=False)   (Pillow)
  a.stills(times=[0.5, 2, 4.2] | frames="1,60-90:10", sheet=True|path, folder=None, scale=1) a contact sheet of those
    moments (and/or PNGs) → {sheet, files, frames, times}
  with alpha: a.mov() ProRes 4444 (yuva444p10le)  a.webm(crf=30) VP9 (yuva420p)  a.pngs() RGBA frames; bg=None:
    transparent and sx.background left out (keep_background=True keeps it); bg="#rrggbb": opaque
  a.preview(n=None): live mode only, every frame kept for the panel's timeline (the exports call it first);
    with $SPLINX_EXPORT (the app's Export…, timeline_export) it renders that export instead
  no app: python -m splinx render script.py --frames 1,120,last --out dir/ --sheet sheet.png [--count 12 --scale 1]
    (the script runs as it is; $SPLINX_HEADLESS=1 makes preview() write <OUT>/<name>-sheet.png instead)
  python -m splinx export script.py --format mov|webm|mp4|gif|webp|frames --out f [--bg transparent|#rrggbb]
  timing: python -m splinx profile script.py [--count 60 --json t.json]   a.profile(count=60) / sx.profile("s.py")
    → per frame: python / engine / raster (pixels + PNG), worst frames   slow setup: @sx.cached def setup(args): … (on disk)
  web: canvas player (name.html + .json) interpolating key frames; ?t=0.25 one moment   slides: sx.help("slides")   narration, sound: sx.help("sound")

DOCUMENT MOTION  (keys in the document itself: the Timeline edits them, every export plays them; from splinx.anim import …)
  keys.key(obj, "x"|"y"|"rotation"|"scale"|"opacity"|"fill"…, t, value, ease="smooth")   keys.value_at(obj, prop, t)
  keys.expression(obj, prop, "wiggle(2, 8) + time*30")  keys.check(expr)  keys.language()  keys.listing  keys.clear
  keys.settings(duration, fps, loop)   markers.set(name, t)  markers.from_narration()  markers.listing(words=True)
  rig.parent(child, to)  rig.null(x, y, children=)  rig.follow(obj, path, orient=True)  rig.bounds_at(obj, t)
  clips.make(objs, name) → symbol; clips.place(name, x, y); clips.clock(inst, offset, rate, loop, remap)
  space.place(obj, z, face=True) / space.scene(objs, tilt, turn): depth-sorted 3D   operators.trim / draw_on(obj, t0, t1)
  repeaters.radial / grid / step(objs, copies, dx, dy, rotate, scale)   textanim.animate(text, based="characters")
  shapekeys.key(obj, t, d=svg | from_=id)  mask_key  morph_to(obj, target, t0, t1)  match(a, b)
  frames.render_frames(dir)  frames.export("v.mp4")  frames.lottie("a.json")   sx.safe_areas(index, action=90, title=80)
  equation steps (persist.Scene): sc.morph(eq, latex, duration=1, at_word=None, hints={a: b}, cancel=[…]) rewrites a live
    equation glyph by glyph (equation.steps)   sc.steps(eq, [latex | {latex, duration, at_word, …}], wait=1)
    sx.match_equations(a, b, hints, cancel) → equation.match: which glyph becomes which, motions, carry
  transitions (scripted scenes, sx.play, sx.Transform…): sx.help("transitions")
""",
    "transitions": r"""TRANSITIONS  (a timeline of animations; sx.Anim(name, W, H) plays it: duration from it, no loop)
  sx.add(draw_fn, z=0)  sx.remove(draw_fn)  on screen from now on / not any more (by z, then in the order added)
  sx.background("#0b1020")  a backdrop under everything   z = sx.inset((x0, y0, x1, y1) | fn, (x, y, w, h), shown=True)
    a live zoomed view; animations z.show() z.hide() z.move((x, y)) z.zoom(k) z.region_to(box) z.window_to(box)
  sx.callout(text, x, y, prefer="above", gap=6, priority=0)  a label with a leader, placed for the whole animation
    at once (it holds still, moves only when it must, fading); sx.keep_clear(points) a region it avoids; sx.plan_labels(a)
  a.check_motion() / sx.check_motion(a): labels that hop (jump and back) or blink, frame by frame, without a render
  sx.play(*anims, duration=1, ease="smooth", lag=0, label=None)   sx.wait(seconds)   each one a labelled segment
  sx.Animate(lambda u: …, persist=True)  any drawing of eased progress u in [0, 1]
  sx.ease(name)(u)   sx.EASINGS: linear smooth in out in_out back elastic there_and_back(_with_pause) rush_into
    rush_from slow_into double_smooth running_start not_quite_there wiggle lingering exponential_decay, and
    in_/out_/in_out_ × sine quad cubic quart quint expo circ back elastic bounce (or a function)
  sx.squish(ease, a, b): that easing between progress a and b only (0 before, 1 after)
  sx.Transform(a, b, arc=0, unmatched=None)  a turns into b (drawing functions): shapes paired in drawing order or
    by key, outlines resampled by arc length and lined up; colours in OKLab, widths, opacity linearly; sx.image
    rasters (domain colourings, spheres) move and fade with their box, two different ones cross-fade
  LaTeX and sx.text morph glyph by glyph: same glyphs fly to their new places (match={"x": "z"} or \morphid{tag}{…}
    pairs parts); the rest fade; sharing < half their glyphs: b replaces a (force=True)   sx.TransformMatchingTex(a, b, key_map=None, unmatched=
    "fade", arc="auto")  sx.TransformMatchingShapes(a, b): by outline, any order; "auto": arcs grow with distance
  with sx.key("name"): …   shapes drawn inside pair with the same key's shapes in the other drawing
  unmatched="fade" | "scale" (to / from its centre) | "morph" (into the nearest of its key: split / merge);
    default: morph within a key both drawings have, else fade   sx.morph(a, b, t): the in-between at t, in any scene
  sx.FadeIn(fn, shift=(0, 0), scale=1)  sx.FadeOut(fn, shift, scale)  appear / disappear, moving by shift, scaling
  sx.Write(fn, lag=None, width=None)  traced along each outline shape after shape, then the fills fade in (images fade)
  sx.Create(fn, lag=0)  outlines grow from their starts, filled as they go   sx.Uncreate(fn)  sx.Unwrite(fn): backwards, gone after
  sx.Grow(fn, about="center"|"left"|"top right"|"start"|(x, y), angle=0)  from a point to full size; sx.GrowArrow(fn)
    from its tail; sx.SpinIn(fn, angle=180) grows turning into place; sx.Shrink(fn, about, angle) into a point, gone
  sx.Rotate(fn, angle=90, about="center"|edge|(x, y))  clockwise °; ease="linear" + angle=720 spins evenly
  sx.Scale(fn, k=1.5, about="center")  both stay as they end   sx.lerp_color(a, b, t): OKLab mix of two hex colours
  arc=90: centres travel on arcs (rightward over, leftward under: swapped terms pass); arc={"x": 120, "*": 0}
    by key / \morphid tag / match= part   sx.MoveTo(fn, to=(x, y) | by=(dx, dy), arc=0, anchor="center")
  x = sx.Value(0) (sx.ValueTracker); sx.play(x.to(3)) / x.by(1) / x.set(2) (duration=0: at once); drawings reading
    x() redraw each frame   sx.updated(init, lambda s, dt: new_s, dt=0.01): dt-aware state stepped from t=0, reading
    values as they were (springs, physics; scrubs)  sx.now(): seconds  sx.always_redraw(fn)
  sx.decimal(x(), px, py, size, digits=2, prefix=r"$x = $", suffix="", sign=False, anchor) → width   ticking numbers
  P.riemann(f, a, b, n, rule="left"|"mid"|"right", col, op) → sum   sx.PlotLine(P, xs, ys, col, w): left to right
  sx.PlotArea(P, xs, lo, hi, col, op, how="sweep"|"rise")   sx.Riemann(P, f, a, b, ns=(2, 4, 8), value=x): splitting
  P.plane(dx=1, dy=1): bendable grid   sx.ApplyMatrix(fn, [[a, b], [c, d]], P)  sx.ApplyComplex(fn, lambda z: z**2, P)
  sx.Warp(fn, lambda x, y: (x2, y2), P=None)  sx.Homotopy(fn, lambda x, y, t: (x2, y2), P)   numpy arrays in/out
  sx.Blink(fn, n=2)   sx.TracedPath(lambda: (x(), y()), color, fade=None)
  sx.Transform(a, b, copy=True): a stays, a copy turns into b   sx.CrossFade(a, b)   sx.Circumscribe(fn, color, pad)
  two LaTeX labels pair as the engine's equation steps pair them; sx.TransformMatchingTex(a, b, cancel=["3y"],
    strike="#E8590C"): parts struck out first, the rest closes up   D = sx.EquationSteps(lines, x, y, size, align="=",
    mode="below"|"rewrite", hints={k: {…}}, cancel={k: […]}): D[k] draws line k, D.step(k) the step into it, D.play()
  sx.Together(*anims, lag=0)  sx.Lagged(*anims, lag=0.25)  sx.Chain(*anims, weights=None)   nest freely in one play
  sx.Swap(a, b, arc=90)  sx.Cycle(*fns, arc=90): trade places on arcs   sx.Type(fn, cursor=True): glyph by glyph
  sx.ChangeSpeed(anim, {0: 1, 0.4: 0.2, 0.6: 0.2, 1: 1}): relative speeds through its play
  sx.FadeIn(fn, lag=0.3): shape by shape (glyph by glyph)   sx.Wave(fn, amplitude=6): a ripple across it
  sx.MoveAlongPath(fn, path, rotate=False)  centre follows points / u ↦ (x, y) / a drawn outline; stays at its end
  sx.Indicate(fn, scale=1.2, color="#1EAAF3")  swells and tints, then back   sx.Circumscribe(fn, shape="box"|"circle")
  sx.PassingFlash(fn, color, width=3, length=0.25)  light runs along its outlines   sx.Wiggle(fn, angle=8, scale=1.1, n=4)
  sx.Flash(point|fn, color, n=12, radius=24)  a burst of rays   sx.Broadcast(point|fn, n=4, radius=60)  spreading rings
  sx.FocusOn(point|fn, radius=220)  a spotlight closes in   (these leave nothing behind)
  sx.camera(center=None, zoom=None, rotation=None, duration=1)  pan / zoom (geometric) / turn (° clockwise);
    duration=0 at once; center="canvas": the middle again; sx.CameraMove(…) alongside others, also in Chain
  sx.Camera3D(draw, [(0, sx.Camera(-60, 20)), (1, sx.Camera(30, 40, 1.3))] | lambda u: sx.orbit(u))  a Scene3D
    figure draw(camera) seen from a moving camera, in the same timeline; its last picture stays
  with sx.view(center, zoom, rotation): …   draw a block through a camera (scenes written as functions of t)
  sx.capture(fn) → Drawing (callable: draws it again; .shifted(dx, dy), .transformed(M), .bbox())
  q = sx.Sequence() (own timeline: q.play/q.wait/q.add/q.remove, q.duration, q.segments)   sx.sequence(reset=True)
""",
    "sound": r"""SOUND  (narration that drives the timing; sounds and soundtracks in the video files)
  with sx.voiceover("vo/01.m4a", "what it says") as d: sx.play(…)  narration: plays from now, the block's animations
    run while it speaks, then the sequence waits until it ends; d = its length in seconds
  sx.sound(path, volume=1, offset=0)  a sound from now (no change to the timing)   sx.audio_duration(path) → s
  sx.sound("whoosh")  a built-in effect (whoosh, impact, chime, riser, click, tick)   sx.effect_sound(name) → its WAV
  sx.Anim(…, audio=path | [{"path", "start", "volume", "offset"}])  a soundtrack; seq.sounds / a.sounds list them;
    mp4 / mov / webm exports mix them all into the audio track (gif / webp have none)
  the app's timeline plays silently; time a block's animations by d (e.g. duration=d * 0.6)
  with sx.voiceover(text="…"): draft narration in the computer's voice (macOS say, Windows speech, espeak-ng), cached;
    record the line later and pass its file: the timing follows   sx.narrator(voice=None, rate=None)   sx.speak(text) → path
  sx.narrator(wpm=160): a measured pace (n words, pauses included, last n / 160 minutes) instead of rate
  word cues: with sx.voiceover(text="… lambda …") as d: sx.at_word("lambda"); sx.play(curve)  (the sequence waits
    until that word is spoken; at_word(word, n=2) its 2nd time, end=True: when it ends); d.word("lambda") → s, d.words
  pronunciation: maths is read aloud (ᾱ "alpha bar", x² "x squared"); the app's Narration panel entries reach scripts
    as $SPLINX_LEXICON; sx.pronounce("DDPM", "D D P M") (or ipa=…) adds the script's own; captions keep the written text
  captions: the voiceovers' text, cut at phrases, timed by the words (a.captions → [{start, end, text, words}],
    one or two lines of ≤ 42 characters a cue);
    mp4 / mov / webm carry them as a subtitle track; a.srt() / a.vtt() write them; sx.Anim(…, captions=True) draws
    them on the frames (or {"size", "color", "plate", "margin"})
""",
    "slides": r"""SLIDES  (a talk from one sequence: each slide plays on a click, then holds its last frame)
  sx.slide(label=None, loop=False)  (= sx.next_slide) a new slide begins now; what plays before the first mark is
    slide 1; loop=True: the slide's span repeats while it is shown (an idle animation)
  seq.slides / a.slides → [{label, start, end, start_frame, hold_frame, loop}] (seconds; frames 1-based)
  sx.Anim(name, W, H, scene, slides=[seconds | {"at", "label", "loop"}])  slides of a scene(t) function
  add / remove right after a mark already show on the slide before's last frame: fade them in instead
  the app: the slides go with the timeline (ticks on its strip)
  a.web(slides=True)  one offline HTML file: → / Space / PageDown / click next (a playing slide: finish it),
    ← / PageUp back to the slide before's end, Home start, End last, 3 Enter slide 3, F full screen, B blank;
    progress dots; deck.html?slide=3 opens there; sx.image rasters embedded once each (max_images_mb=40)
  a.keyframes(path=None, which="ends"|"starts"|[seconds], per_slide=False)  one PDF, a page per slide's held
    moment (<name>-keyframes.pdf); per_slide (and the fallback): <name>-slide-1.pdf …
  a.beamer("figs", base=None, width=r"\linewidth", fps=None, height=False, overlays="boundaries", stops=True)
    figs/<base>-1.pdf … -n.pdf, <base>.slides.json and <base>-slides.tex: \janim[w]{figs/base}{n}{30 stops=…}{1,…,n}
    (keys = slide boundaries; overlays="slides": overlay k = slide k; height: \janimh; stops: the web build pauses)
  no app: python -m splinx slides talk.py --html [f] --pdf [f] --beamer deck/figs [--base --overlays --height --out]
  SVG output: sx.interactive(obj, title=None, onclick="…", onmouseover="…") event handlers and a <title>;
    sx.svg_scripts(*urls) links JavaScript files (none: unlink)
""",
    "plot": r"""PLOT  (P = sx.Plot(…) in the core sheet)
  P.complex_plane(dx=1, dy=1): the plane with 1, 2 … and i, 2i … on its axes
  P.polar(rings=4, spokes=12, labels=False|True|"pi")   P.implicit(lambda x, y: x**2 + y**2 - 1, level=0)
  L = sx.NumberLine(x0, y, length, (a, b), step=1, numbers=True, tip=False, vertical=False); sx.add(L); L.n2p(v)
CHARTS  (ticks="auto" in P.frame uses sx.nice_ticks(a, b, n=5) → [(v, "$v$")]; grid=True|"x"|"y")
  P.bars(xs, ys, width=0.8, col, base=0, labels=True, fmt="{:g}", group=(i, n))   value labels placed for you
  P.quiver(X, Y, U, V, col, scale=None, compress=None|"tanh", cap=None, colors=None) → scale (vectorised; colors:
    length classes)   sx.quiver(P, …) the same   P.cells(M, lo, hi, stops, fmt=None, gap=0)  vector heat map
FIELDS  sx.iso_bands(P, f | F, levels, colors, xs=None, ys=None, n=96, opacity=None) nested filled superlevel sets
  {f ≥ level}, lowest first, seam-free, one path each   sx.iso_band_paths(F, xs, ys, levels, P) → SVG data per level
  sx.colorbar(x, y, w, h, lo, hi, stops, ticks="auto", label)   vertical if h > w
  B = sx.Broken(x0, y0, w, h, xlim, [(ya, yb), (yc, yd)], gap=6)  cut y axis; B.frame(...), B.bars/line/dots/text
  sx.matrix(rows, x, y, size=12, brackets="["|"("|"|"|"{"|"") → width; sx.entry(fn, i, j) → that entry's glyphs
  T = sx.Table(rows, x, y, size=9, col_labels, row_labels, pad=6, lines="inner"|"all"|"header"|"none")
    T() all; T.grid lines; T.cell(i, j) / T.cells() / T.row(i) / T.column(j) entries as drawing functions (-1: labels)
    T.box(i, j) / T.row_box(i) / T.column_box(j) → (x0, y0, x1, y1); font="Inter": plain-font entries
    T.highlight(i, j, color, opacity=30) T.highlight_row(i) T.highlight_column(j) plates, T.outline(i, j): to animate
""",
    "geo": r"""GEO  (degrees anticlockwise from 3 o'clock, as seen on the page)
  sx.polygon(x, y, r, n=6)  sx.star(x, y, r, n=5, inner=0.42)  sx.ellipse(x, y, rx, ry)  sx.annulus(x, y, r, inner)
  sx.arc(x, y, r, start, end)  sx.sector(x, y, r, start, end, inner=0)   degrees anticlockwise from 3 o'clock
  sx.angle(vertex, a, b, r=14, label=None, right=None (auto at 90°))  an angle mark with an optional label
  sx.union(a, b, …, fill=…)  sx.intersection  sx.difference (first minus the rest)  sx.exclusion → sx.Boolean
    (drawing functions; also sx.Union …): exact, by the engine's Pathfinder (cached); the first operand's look unless
    given; operands nest and may read values (worked out again per frame); results morph, trace and inset like any
    shape; b.d() path data, b.drawing(), b.bbox()
  sx.tangent_circles(a, b, c) → [(cx, cy, r)…]  the circles touching three shapes (Apollonius, any outlines);
    sx.tangent_circles(a, b, radius=r) those of radius r touching two
  sx.common_tangents(a, b, kind="all"|"external"|"internal") → [BiTangent(kind, start, end)…]  convex shapes
  sx.crossings(*drawings, self_crossings=True) → [(x, y)…]  where the exact curves cross (themselves too)
  sx.trim_at_crossings(*drawings, at=(x, y) | rect=(x, y, w, h) | points=[…]) → [path data…]  curves with the
    stretch between neighbouring crossings removed; sx.path_data(d, stroke=…) draws one
  Warps of drawings are animations: sx.Warp, sx.ApplyMatrix, sx.ApplyComplex, sx.Homotopy (anim)
  sx.attach_to_path(path, objects, spacing=None, align=None, rotate=None) → Objects on Path group: edit the path,
    the objects follow   sx.markers_along(path, n=None, shape="arrow", size=6) by arc length   sx.path_info(group)
""",
    "three": r"""LIVE SOLIDS  (the app's 3D effects: editable objects in the 3D and UV Map panels, vector faces in every export)
  s = sx.extrude(shape, depth=50, bevel=None|"classic"|"round"|"cove"|"steps", x=0, y=0, fill=None, turn=(x, y, z))
    shape: a drawn object (sx.rect(...), its id) or n×2 points / an SVG path drawn at x, y with fill; cap=False: a tube
  sx.revolve(profile, angle=360, axis="left"|"right", offset=0, segments=64)  an open profile turned like a lathe
  sx.inflate(shape, depth=20, both_sides=True, resolution=40)  puffed up like a balloon
  sx.model(path | bytes | sx.Mesh | (V, F), x, y, w, h, detail=8000, unwrap="auto")  OBJ/PLY fitted in the box
  sx.splat_scene(path .ply|.splat|.spz|.sog, x, y, w, h, camera={…}, crop="robust", turn=(elev, azim), min_opacity=%, drop_largest=%)
    → Solid  a live 3D Gaussian Splatting capture in a frame, orbit camera; s.set(turn=…, distance=…) per frame animates it
  sx.solids(a, b, ..., turn=, lights=, shadows=True) → Solid  one scene: one camera and light, nearer covers farther
  options: turn, perspective, material="plastic"|"matte"|"metal"|"glass"|"jelly"|"water", opacity, lights="standard"|
    "studio"|"soft"|"dramatic", light_color, ambient, shadow, offset_z, pivot_x/y/z, smooth, unwrap="smart"|"box"|
    "spherical"|"cylindrical"|"planar", maps=[...]  (snake_case or camelCase; a misspelt option raises)
  maps: sx.checker(size=20, colors=(a, b), island="all")  sx.decal([(path | points, fill, opacity%)], island="front"|
    "back"|"sides"|"surface"|"all", scale=1, rotate=0, x=0, y=0, align="center"|"art")  art printed through the UV map
  s.turn(x, y, z)  s.set(**options)  s.id  (one effect.setParams; per frame in an animation)
  s.map_art(symbol="Logo" | art=[obj, …], island="front"|"back"|"sides"|"all", x=, y=, scale=, rotate=)  a symbol or
    drawn art printed onto the faces (threeD.mapArt): front and back caps, an extrusion's walls, a revolve's side
  d = s.detail(at=(x, y), rect=(x, y, w, h), zoom=6, look="mesh"|"shaded"|"source", shape="rectangle"|"circle",
    anchor=True, edge_width=, edge_color=, label=True|text)  / sx.detail(s, …)  a linked zoom inset: the app draws it
    from the solid itself, turned, lit and animated with it (never redraw one from a polling script)
    d.look_at(x, y, zoom=)  d.unlink()
  b.follow(a, rotation=True, lights=True, camera=True, material=False)  b takes a's settings from then on, however a is
    changed (by hand too); b.unlink() lets go, keeping them
  shadow=True, shadow_position="behind"|"below", shadow_distance=30 (pt), shadow_bounds=100 (%), light_softness=0..100
  render="wireframe": the edges, live; wire_edges="all"|"outline", wire_hidden="show"|"hide"|"dash", wire_width, wire_color
  sx.expand_wireframes(s, edges="outline", hidden="dash", color=, width=) / s.expand_wireframes(...)  the solid
    replaced by its edges as plain paths, hidden parts found exactly (vector line drawings of polyhedra, cylinders)

3D SCENES  (orthographic; surfaces rasterized with a z-buffer, lines kept vector and cut where hidden)
  S = sx.Scene3D(W, H, az, el, box=((x0,x1),(y0,y1),(z0,z1)), ox=, oy=, camera=None, fit="box"|"sphere")
  S.surface(X, Y, Z, colors=None, stops=sx.SEQ, two_sided=(front, back))  S.floor()  S.place()  S.mesh(X, Y, Z)  S.lines([(xs,ys,zs)])
  S.dots(xs, ys, zs)  S.label(s, x, y, z)  S.axes_labels(xl, yl, zl)  S.proj(X, Y, Z) → pt   order: floor, place, lines
  S.sphere(c, r)  S.torus(c, R, r)  S.cylinder(c, r, h, top_r)  S.cone(c, r, h)  S.cuboid(c, size)   shaded solids
  material="matte"|"plastic"|"ceramic"|"metal"|"glass"|"paper"|"glow" on S.surface / solids / sm.draw_mesh: camera lights
  S.callout(text, at=(x, y, z), side=None, dist=36, tex=False) after S.place(): pinned, fades behind, avoids others; S.seen(x, y, z)
  S.floor_shadow(V, F, z=None, light=, blur=8)  S.ambient_occlusion(radius=10, reach=0.15, strength=0.7)  then:
  S.depth_of_field(focus=(x, y, z) | depth | None, blur=6, depth_range=0.5) before S.place(): lens blur by depth
  sx.lift(drawing, t, tilt=58, turn=-28, heights=f(x, y)) a flat drawing tips up into 3D (t = 0: unchanged)
  sx.dissolve(img_a, img_b, t, x, y, w, h, style="noise"|"wipe"|"radial"|"pixels")
  S = sx.ThreeDAxes(W, H, x_range=(-3, 3, 1), y_range, z_range, camera=…)  a Scene3D, one unit alike on every axis
  S.axes(step=None, origin=(0,0,0), ticks=None, numbers=True, labels=("$x$","$y$","$z$"), planes="xy"|{"xy": z},
    tips=True, size=6, fmt="{:g}", backing=None) after place(): upright numbers, hidden ones left out, thinned
  S.arrow(a, b, color, width=1.6, tip=7, tip_width=5 (pt))  S.arrows(starts, ends | vectors=, color=[…])  3D arrows,
    shaft + cone, z-buffered before place(); render="vector" after it (silhouettes far to near)
  S.field(lambda X, Y, Z: (U, V, W), n=5, scale=None, stops)  a 3D vector field of arrows, coloured by length
  sx.orbit(t, az0, turns=1, el, bob=0) / sx.camera_path([(t, sx.Camera(az, el, zoom))], t) → Camera; use fit="sphere"
  sx.isosurface(values | sx.Grid, level, inside="above"|"below", smooth=4, closed=True) → Mesh (marching tetrahedra,
    numpy): m.V m.F m.N (field-gradient normals) m.area() m.volume() m.is_watertight() m.decimate(n_tris)
    m.components() m.smooth(k);  g = sx.Grid.of(f(X,Y,Z), lo, hi, spacing) | sx.Grid.around(points, f, pad=3)
    g(P) trilinear  g.gradient(P)  g.isosurface(level)

SPLATS  (Gaussians; covs: sigma | (n,3) sx,sy,rho | (n,2,2); opacity = peak alpha 0..1; back to front)
  sx.splats(means, covs, colors, opacity=0.8, style="contours"|"soft", levels=7, extent=3, outline=None|True|σ)
  S.splats(means3d, covs3d, colors, style=…) after S.place(); splinx.splats.svg_splat / levels for web SVG
""",
    "cs": r"""CS
  G = sx.Graph(vertices, edges, x, y, w, h, layout="spring"|"circular"|"tree"|"grid"|"shell"|"random"|{v: (x, y)},
    r=7, directed=False, labels=True)  callable; G.vertex(v), G.edge(a, b), G.pos[v], G.relayout(kind) to morph to
  sx.code(src, x, y, size=9, language="python"|"plain", numbers=True, panel=True) → box  syntax-coloured, monospace
""",
    "physics": r"""PHYSICS  (f(x, y) → (u, v), numpy arrays in and out)
  sx.vector_field(P, f, n=15) → scale  arrows of a field
  P.streamlines(lambda x, y: (-y, x), density=1)  even stream lines   sx.Flow(P, f, length=0.3, cycles=2, lines=False)
    streaks running along them (play with ease="linear")
SIMULATIONS  (run once: .run(seconds, fps=60) keeps the history; .draw(t) any moment, so the timeline scrubs; @sx.cached)
  g = sx.Gas(n=200, box=(x, y, w, h), radius=4, speed=100, gravity=0)  hard discs, energy kept: g.speeds(t),
    g.temperature(t) (kT/m), sx.Gas.maxwell(v, kT) 2D Maxwell–Boltzmann density; g.draw(t, cold=, hot=)
  sx.Particles(emit=(x, y) | f(t), rate=200, velocity=((vx, vy), spread) | f(t, n), gravity=, drag=, life=2,
    field=f(P, V, t), floor=, bounce=)   p.draw(t, r=2, colors=(…), trail=0)
  sx.Cloth(nx, ny, size=(w, h), origin=(x, y, z), pinned="top"|"corners"|"left"|[(i, j)]).run(s, wind=(x, y, z))
    c.grid(t) → X, Y, Z (y down) for S.surface   c.draw(t, col, fill=)
  sx.NBody(positions, velocities, masses, softening=4) leapfrog, n.energy(t)   n.draw(t, trail=3)
  sx.DoublePendulum(theta=(θ1, θ2), lengths=, masses=, pivot=) RK4   sx.Boids(n, box, speed, sight)  flock
  sx.Liquid2D(rects=[(x, y, w, h)], polygons=, box=(x, y, w, h), spacing=6, dyes=[hex…], shelf=(x0, x1, y))
    native Position Based Fluids with dye mixing: w.draw(t) (shaded surface image), w.image(t, scale)
""",
    "chem": r"""CHEMISTRY  (from splinx import chem; coordinates in Å)
  m = chem.molecule("caffeine")   bundled (water, benzene, caffeine) → cache → PubChem; also sx.molecule
  chem.molecule("aspirin"|cid=2244|smiles="CC(=O)O…")  PubChem's 3D conformer + orders, cached ($SPLINX_CHEM_CACHE)
  chem.molecule("ligand.sdf")   files: sx.read_xyz (multi-frame → list), sx.read_sdf (V2000, orders), sx.read_pdb
  chem.from_smiles(s)  local 3D embedding (needs RDKit)   chem.example(name)   chem.ELEMENTS, chem.PALETTE_ELEMENTS, chem.CPK_ELEMENTS (color="cpk")
  sx.Molecule(elements, coords, bonds=None, orders=None)  bonds inferred: d < r_i + r_j + 0.4 Å (chem.infer_bonds)
  m.atoms [Atom(index, element, xyz)]  m.bonds (B, 2)  m.orders (1, 2, 3, 4 aromatic)  m.formula()  m.ring_atoms()
  m.select("N")  m.select("C", "O")  m.select("heavy")  m.select([0, 3])  m.select(ring=True)  → indices
  chem.draw(m, x, y, size, style="ball-and-stick"|"spacefill"|"sticks"|"wireframe"|"skeletal"|"structural",
    camera=sx.orbit(t), highlight=m.select("N"), labels=None|"heavy"|"all"|[i]|{i: text}, color="element"|"palette"|{el: col}|col,
    scale=1, extent=None, render="vector" (shaded discs, every export)|"image" (z-buffered)) → Scene3D; m.draw(…)
  sx.play(sx.Camera3D(lambda cam: chem.draw(m, 20, 20, 200, camera=cam), lambda u: sx.orbit(u)), duration=6)
  2D: skeletal (corners, letters with their H, ring double bonds inside)|structural; m.coords2d else m.layout2d()
  U = sx.Unfold(m, x, y, size, style="ball-and-stick", camera=sx.Camera(-90, 50), start="skeletal",
    reverse=False, ink=None)  2D → 3D (chem.to_3d / to_2d; chem.align2d: Kabsch): lines → sticks, letters → balls,
    H grow out, ink → element colours;  U.figure(camera) the 3D end; U.frame(v) any state; U.state(v) → positions
  sx.add(U.flat); sx.wait(1); sx.play(U, duration=3); sx.play(U.orbit(turns=1), duration=4, ease="linear")
  m.with_drawing({atom: (x, y)}, wedges=[(narrow, wide)])  a copy drawn as placed, never redrawn (hand-drawn schemes)
  d = chem.drawing(m, x, y, size, style="skeletal", lone_pairs=False, hydrogens=(), ink=None)  → Drawing2D: the
    placed 2D drawing schemes use (positions pt, letters, written-out H, charges, lone pairs; d() draws it);
    rxn.product(i).drawing() / rxn.reactant(i).drawing() the scheme's own (same picture, one renderer)
  U = chem.Unfold.from_drawing(d | [d, …] | rxn.product(i) | chem.draw(m, …, style="skeletal"), size=None,
    camera=sx.Camera(-90, 50), style="ball-and-stick", charges="badge"|"fade", keep_scheme=None, reverse=False)
    first frame == the drawing (conformer turned onto it); letters and lone pairs fade as balls grow; charges → signs
    d.unfold(…)  rxn.unfold(which="products"|"reactants"|"all"|[rxn.product(0)], keep_scheme=False)  every
    molecule turns in place, '+', arrow and conditions fade (keep_scheme=True: stay); mech.unfold(…) likewise
    mech.play(); sx.play(mech.unfold(size=130), duration=3); sx.play(U.orbit(turns=1), duration=6, ease="linear")
  rxn = chem.reaction([A, B], [C, D], above="H₂SO₄", below="Δ, 2 h", arrow="->"|"<=>"|"=>") → Reaction; names ok
    chem.reaction("butadiene + ethylene -> cyclohexene") parses names (chem.molecule) and the arrow (→ ⇌ ⇒)
  rxn.draw(x, y, width, height=None, bond=None, style="skeletal"|"structural", lone_pairs=False, ink=None,
    show="all"|"reactants"|"products"|("reactants", "arrow"))  one line, one bond length, centred → Scheme (.box)
    conditions: H2SO4 / H₂SO₄ / Fe³⁺ / Δ as LaTeX; charges from SDF (m.charges, m.charge); lone pairs as dots
  rxn.before / rxn.after  fixed drawings (reactants; whole scheme)   rxn.reactant(i) / rxn.product(i) placed:
    .atom(j) .bond(i, j) .lone_pair(j) .xy(j);  rxn.changes() → {"broken", "formed", "order"}   rxn.mapping {(r, atom): (p, atom)} (mapping={…} fixes pairs)
  sx.add(rxn.before); sx.play(rxn.animate(keep=True, arrow=True, lane=None), duration=5)  in place: bonds break /
    form, letters cross-fade, the product glides in a lane by the arrow; ends on rxn.after (keep=False: rxn.result)
  c = chem.curly(m.lone_pair(i) | m.bond(i, j) | m.atom(i), m.atom(j) | m.bond(i, j) | (a, b), kind="pair"|"single",
    side=None, bend=1, color=None)  → Curly, m = rxn.reactant(k); Bézier outside the molecules, clear of letters;
    callable (sx.Create(c), sx.FadeOut(c)); sx.play(c.animate()) draws it in; lone_pairs=[m.atom(i)] on chosen atoms
  mech = chem.textbook("sn2"|"diels-alder"|"acid-base"|"esterification") → Mechanism (.reaction, .arrows); bundled
    mech.place(x, y, width); mech.draw(); mech.play(arrows=0.8, hold=1.6, react=5)  arrows, hold, reaction
  rxn.animate(ts=True)  holds the transition state: [ ]‡, dashed partial bonds, δ±; place(plus=False, hydrogens=[…])
  w, eye = chem.World.from_unfold(U, W, H)  an unfolding's last picture exactly, as a world of molecules (w.items)
    w = chem.World(background="#08072A", fog=(8, 70), haze=0.85, near=3)  w.draw(x, y, W, H, eye)
    w.add(m, at=(x, y, z), turn=chem.turn(axis, deg), scale=1, opacity=1, detail="auto"|"full") → item (.at .turn
    .scale .opacity per frame); w.stars(n, radius); w.floor(z, extent, step); w.label(xyz | item, text, residue=, atom=)
    chem.Eye(target=(x, y, z), az, el, scale=pt per Å, distance=None (orthographic) | Å (perspective), shift)
    chem.eye_path([(u0, eye0), …], u) fly-through   eye.axes → (R, U, D)   eye.project(xyz, x, y, W, H) → (x, y, depth)
  r = chem.reaction3d(rxn, apart=7, contact=2.3, twist=35, meet=0.5, done=0.8) atom for atom in 3D (endo stays endo)
    r.positions(u) (n,3); r.sticks(u) → a, b, radius, off (bonds forming grow in); r.orders(u); r.molecule_at(u)
  w.add_reaction(r, at=p | [p per cycle], turn, phase, period, every, repeat=None, fade, hold, spin=(axis, °/s),
    drift) → loops at staggered times; w.draw(…, eye, t=s) / w.time(t) sets every reaction (it.u, it.cycle, it.vis)
  tr = chem.trajectory("md.xyz"|multi-model .pdb|.sdf|[mols]|frames (F,n,3), elements=, align=True|"all"|[i…], smooth=σ
    frames, loop=False, interp="cubic") bonds from frame 0; tr.frame(i) → Molecule; tr.positions(u); tr.at(u)
    tr.place(x, y, size, camera=cam|f(u)); sx.play(tr, duration=8) linear; w.add(tr, period=8, bounce=True, phase)
  s = chem.surface(m, "vdw"|"sas"|"density", probe=1.4, level=None, resolution=0.3) → Surface (.parts: .mesh, .sign)
    v = chem.cube("f.cube") → Volume (.grid Å, .molecule); v.isosurface(level) ± lobes; v.enclosing(0.9) the level
  w.add_surface(s, follow=item, opacity=1, colors={1: "#1EAAF3", -1: "#9C9AE8"}, bands=3, alpha=0.34, rim=True)
    translucent, banded Lambert + rim, back faces culled, depth-sorted with atoms;  s.draw(x, y, size, camera=cam)
  o = chem.orbital("2p_z"|"3d_xy"|"3d_z2"|(n, l, m), Z=1) hydrogen-like on a grid; o.surface() ± lobes, 90 % of ψ²
  h = chem.huckel(m) Hückel π MOs: h.mos (lowest first; .x: E = α + xβ; .nodes) h.homo h.lumo; mo.surface(level)
  proteins (chem.protein, cartoons, chem.fold folding trajectories): sx.help("protein")
""",
    "protein": r"""PROTEINS  (from splinx import chem; the chem pack)
  p = chem.protein("1UBQ"|"x.cif"|"x.pdb", model=1) RCSB mmCIF (else PDB) once, then the cache (chem/pdb) → Protein
    p.chains  len(p)  p.sequence()  p.ss (H, G 3₁₀, E, C: the file's records, else p.assign_ss(): DSSP-like H-bonds)
    p.ligands [Ligand(name, chain, number, atoms, molecule)]  p.waters  p.label(k) "Lys48"  p.ca  p.elements_ss()
    p.select("chain A and resi 10-20"|"resn HIS"|"byres (protein and within 4.5 of ligand)") → atoms; p.pocket()
  p.draw(x, y, size, camera=cam, color="ss"|"chain"|"rainbow"|f(k), helix="ribbon"|"tube", upto=k) the cartoon: Cα
    spline, C=O-guided ribbons, arrows N→C;  sx.play(p.grow(x, y, size, camera=f(u)), duration=8);  w.add(p) (.upto)
    ligands=True (ball and stick), sticks=p.pocket(), labels="resi 48", highlight=[47], surface="vdw"|p.surface()
    w.add(p, highlight=[24], highlight_sticks=True (side chains too), labels=…, label_atom="tip", atom_color="palette")
    it.highlight_strength = u  (0–1 per frame: fade or pulse the highlight, colours and side chains together)
  f = chem.fold(p|"1L2Y"|file, frames=400, temperature=None, seed=1, replicas=8) a Cα Gō (structure-based) model
    folding from a random coil to the native state (Langevin, numpy, cached in chem/fold; not a prediction):
    f.ca (F,n,3) aligned onto f.native, f.q f.rmsd f.rg f.energy f.time, f.contacts f.formed (F,k), f.ss (F,n) from Cα
    (P-SEA-like, no flicker), f.folded; chem.folding.ca_ss(X) H/E/C from a Cα trace; tests/data/1pga.cif.gz protein G
  it = w.add(f, color="ss", smooth=1.0, blend=3.0) → FoldItem: a cartoon from the Cα trace that forms as it plays
    (guides from neighbour bonds, per-frame ss blended over frames: ribbons widen, arrowheads grow); it.show(u) per
    frame; it.ss_now(); it.positions() Cα now; chem.foldview.ca_guides(X), ss_weights(ss, blend)
  w.add(f, ghost=0.18, ghost_color="#9C9AE8") the native as a faint cartoon over it: it.ghost.opacity per frame
  w.add(f, hbonds=True | dict(color, flash_color, width=Å, dash=(on, off), inset, blend, tau, tol, kinds="HET")) the
    native backbone H-bonds as dashes that fade in and flash as each is made (it.hbonds: .opacity, .now());
    f.hbonds(tol=1.0) → FoldHBonds .pairs .kind (H helix, E sheet, T turn) .formed (F, m): from Cα geometry
  w.add(f, color="hydropathy", glow=True, water=True) hydrophobic collapse: Kyte–Doolittle tint (polar sky, hydrophobic
    violet; p.hydropathy()), buried hydrophobics glow (it.glow: f.burial(10) Cα neighbours), a water cloud pushed out
    of the core (it.water, illustrative); each takes a dict of options (opacity, color, radius / n, size, bins)
  w.add(f, contacts=True|dict(color, flash_color, width, tau=8)) native contacts as Cα–Cα lines lighting up as they
    form, flashing as each is made; sx.contact_map(…, flash=True, tau=8) flashes the same contacts' cells with them
    (f.contacts_held() formed without flicker, f.contact_flash(tau) the shared pulse)
  ts = chem.fold_transition(f) → .start .peak (transition state) .end (lock-in) .plateau .final (from Q)
  clock = chem.FoldClock(f, duration, start=0, fast=8, slow=0.25, ramp=10) fast-forwards the plateau, slows through
    the transition, smoothly: k = clock.frame(t); fold.show(clock.u(t)); clock.label(t) "8×"; clock.at(frame) → s
  sx.fold_series(…, spans=[(ts.start, ts.end, "transition state", ts.peak)]) a marked band; w.add(f, lockin=True)
    a brief glow on lock-in (it.lockin: colours flash to ink, halos over the Cα; frame=, tau=, strength=)
  fun = chem.FoldFunnel(f, grid=40) energy over (Q, RMSD): the run's frames kernel-smoothed (not a free energy),
    faded where unsampled; fun.draw(x, y, W, H, k, az, el, zoom, opacity, glow=) on ThreeDAxes: shaded vector cells,
    axes, the path (bright up to k) and a glowing ball; fun.energy_at(q, r), fun.at(k), fun.path (F, 3)
  f.settled(level=0.6) (n,) the frame each residue settled (its contacts + native helix/strand held from then on);
    chem.nucleus_colors(f) early bright sky → late deep violet; it.overlay = (rgb (n,3), chem.nucleus_reveal(f, u))
    reveals them residue by residue in settling order (overlay: per-residue colours over the cartoon's);
    chem.nucleus_strip(f, x, y, w, reveal=…) bars along the chain with an early → late legend (τ)
  m = w.add_marks(follow=it) lines and dots depth-sorted with the cartoon, refilled per frame: m.clear();
    m.lines(A, B, color, width=Å, opacity, dash=(on, off) Å); m.dots(P, radius=Å, color, opacity, halo=0–1, bins=None)
  md = chem.md(topology, "run.xtc"|".dcd"|".trr", reference=None|"first"|"last"|k|file, stride=1, start, stop,
    chain=None, align="ca"|"backbone", onto="smooth"|"reference"|"first", steady=3, energy=None, unwrap=True) a real
    all-atom simulation as a Folding (works with everything here): md.q (heavy-atom Best–Hummer–Eaton), md.rmsd,
    md.rg, md.ss (DSSP from the backbone per frame), md.hbonds() (real N–H···O=C by DSSP energy), md.energy (given,
    else free energy −ln P(Q, RMSD) in kT), md.time (ns), md.atoms(frames, "sidechain") aligned and read on demand;
    w.add(md, sticks=True|query, ligands=True, atom_color="palette") side chains / ligands per frame; ribbons on
    the carbonyls; per-frame data cached in chem/md. Files: chem.open_trajectory(path) .read(i) .frames(start, stop,
    stride, atoms=) (DCD memory-mapped, XTC decoded lazily: mdtraj / MDAnalysis used when installed), write_dcd /
    write_xtc / write_trr, chem.load_topology(PDB|mmCIF|GRO); chem.trajectory("run.xtc", topology=…, select=…)
  panels at frame k (= u·(len(f)−1)): sx.fold_series(f, "q"|"rmsd"|"rg"|"energy", x, y, w, h, k) curve + cursor;
    sx.contact_map(f, x, y, size, k) target below the diagonal, formed now above; sx.fold_landscape(f, x, y, w, h, k)
    energy vs Q of every frame (the funnel), the path so far, the state now; color=, opacity=, font=
""",
}


# The packs a help topic's name is looked up in (in this order), and the short names scripts import them as.
PACKS = ("anim", "plot", "geo", "three", "cs", "physics", "chem", "math", "math.prob", "math.manifold", "deck")
ALIASES = {"sx": "splinx.draw", "draw": "splinx.draw", "sm": "splinx.math", "sp": "splinx.math.prob", "mf": "splinx.math.manifold",
           "chem": "splinx.chem", "deck": "splinx.deck"}


def _module(name: str):
    import importlib
    return importlib.import_module(name)


def _public(pack: str) -> dict:
    """``{name: module}`` of a pack's public names: its own, and its modules' ``__all__``."""
    import pkgutil
    mod = _module("splinx." + pack)
    out = {n: mod.__name__ for n in getattr(mod, "__all__", ()) or ()}
    for m in pkgutil.iter_modules(getattr(mod, "__path__", [])):
        if m.name.startswith("_") or m.ispkg:
            continue
        try:
            sub = _module(f"{mod.__name__}.{m.name}")
        except Exception:  # noqa: BLE001 - a module needing an optional dependency
            continue
        for n in getattr(sub, "__all__", ()) or ():
            out.setdefault(n, sub.__name__)
    return out


def packs_with(name: str) -> list:
    """Return the packs (``"chem"``, ``"math.prob"`` …) that have a public ``name``."""
    found = []
    for p in PACKS:
        try:
            mod = _module("splinx." + p)
        except Exception:  # noqa: BLE001
            continue
        if hasattr(mod, name) and not inspect.ismodule(getattr(mod, name)) or name in _public(p):
            found.append(p)
    return found


class HelpMiss(LookupError):
    """The error for a help topic that names nothing, saying where the lookup stopped and what is there.

    It carries the message and, for tools, where the lookup stopped (``at``), the name missing there
    (``missing``), the names there (``names``) and the packs that have it; see :func:`resolve`."""

    def __init__(self, message: str, at: str, missing: str, names: list, packs: list):
        super().__init__(message)
        self.at, self.missing, self.names, self.packs = at, missing, names, packs


def resolve(topic: str):
    """Return the object a help topic names, found wherever it lives.

    Topics look like ``"FoldFunnel"`` (a pack's name, not on sx), ``"sx.Plot.heat"``, ``"sm.domain_color"``,
    ``"chem.FoldFunnel.draw"`` or ``"splinx.math.prob.sinkhorn"``.
    The first part is looked up on sx, then as a module or alias, then among every pack's public names; the
    rest are attributes. Raises LookupError (a :class:`HelpMiss`) saying where the lookup stopped, the closest
    names there and the packs that have the missing name."""
    import difflib
    from . import draw as sx
    t = str(topic).strip()
    for pre in ("splinx.draw.", "sx."):
        if t.startswith(pre):
            t = t[len(pre):]
            break
    parts = [p for p in t.split(".") if p]
    if not parts:
        raise LookupError("an empty help topic")
    head, rest = parts[0], parts[1:]
    obj = None
    if head == "splinx":
        obj, head, rest = _module("splinx"), None, rest
    elif head in ALIASES and rest:
        obj = _module(ALIASES[head])
    else:
        try:
            obj = getattr(sx, head)
        except AttributeError:
            for p in PACKS:
                where = _public(p).get(head)
                if where is not None:
                    obj = getattr(_module(where), head)
                    break
    if obj is None:
        names = sorted(set(dir(sx)) | {n for p in PACKS for n in _public(p)})
        close = difflib.get_close_matches(head, names, 6, 0.6)
        raise HelpMiss(f"No `{head}` in splinx (sx or any pack)." + (
            f" Closest: {', '.join(f'`{c}`' for c in close)}." if close else ""),
            "splinx (sx or any pack)", head, [n for n in names if not n.startswith("_")], [])
    at = getattr(obj, "__name__", head)
    for part in rest:
        try:
            nxt = getattr(obj, part)
        except AttributeError:
            nxt = None
            if inspect.ismodule(obj):  # a package's module not imported yet
                try:
                    nxt = _module(f"{obj.__name__}.{part}")
                except ImportError:
                    nxt = None
            if nxt is None:
                close = difflib.get_close_matches(part, [n for n in dir(obj) if not n.startswith("_")], 6, 0.6)
                packs = packs_with(part)
                raise HelpMiss(f"No `{part}` in {at}." + (
                    f" Closest: {', '.join(f'`{c}`' for c in close)}." if close else "") + (
                    f" `{part}` is in {', '.join('splinx.' + p for p in packs)}." if packs else ""),
                    at, part, [n for n in dir(obj) if not n.startswith("_")], packs) from None
        obj = nxt
        at = obj.__name__ if inspect.ismodule(obj) else f"{at}.{part}"
    return obj


def help(obj=None) -> str:  # noqa: A001 - sx.help, not the builtin
    """Print a help sheet, or one object's signature and docstring, and return the text.

    With no topic it prints the core API sheet with the list of packs; ``sx.help("anim")`` prints a pack's sheet
    and ``"all"`` every sheet. An object, or its name, prints its signature and docstring:
    ``sx.help("FoldFunnel")`` finds it in whichever pack has it (see :func:`resolve`)."""
    if obj is None:
        text = SHEET
    elif isinstance(obj, str) and obj in PACK_SHEETS:
        text = PACK_SHEETS[obj]
    elif obj == "all":
        text = SHEET + "".join("\n" + t for t in PACK_SHEETS.values())
    else:
        if isinstance(obj, str):
            try:
                obj = resolve(obj)
            except LookupError as e:
                text = f"{e}\n"
                print(text, end="")
                return text
        try:
            sig = str(inspect.signature(obj))
        except (TypeError, ValueError):
            sig = ""
        name = getattr(obj, "__qualname__", getattr(obj, "__name__", repr(obj)))
        if inspect.ismodule(obj):
            sig = ""
        text = f"{name}{sig}\n{inspect.getdoc(obj) or '(no docstring)'}\n"
    print(text, end="")
    return text

from splinx import draw as sx

# (a) An area-type frame with two footnotes, set by the engine: the notes become a text object at three quarters
# of the text size, as tall as they need at the frame's width (h, read back from the document), placed in the
# bottom h of the frame and made a wrap object, so the body's lines stop short of it by the wrap offset.
# (b) The symbol marks, from the rule: the n-th mark is symbol (n - 1) mod 6, repeated ceil(n / 6) times.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"
BODY = ("Cells were imaged every two minutes for six hours. Nuclei closer than four micrometres were merged "
        "before tracking, and tracks shorter than ten frames were discarded. Speeds are the mean of each track, "
        "and turning is the angle between successive steps. Treated cells moved more slowly but turned as often, "
        "and the difference held in all three repeats. Tracks that left the field of view were kept up to the "
        "frame in which they left, and cells that divided were followed along the daughter that stayed closer "
        "to the parent's path. Frames in which the focus drifted by more than two micrometres were dropped from all "
        "tracks alike, and the speeds were corrected for the drift of the stage. Each "
        "condition was imaged on three separate days, and the plates were randomised between the two "
        "microscopes so that no condition was imaged on one microscope only.")
FX, FY, FW, FH = 30, 22, 300, 160
SYMBOLS = "*†‡§¶‖"


def mark(n):
    return SYMBOLS[(n - 1) % 6] * -(-n // 6)


with sx.doc("bg-footnote-place", 660, 200):
    s = sx.session()
    t = s.ex("text.create", x=FX, y=FY, text=BODY, size=10, color=INK, area={"width": FW, "height": FH})["id"]
    # the later mark first, so the earlier one doesn't shift its position
    s.ex("text.insertFootnote", id=t, at=BODY.index(", and turning"), note="About 3 % of all tracks.")
    s.ex("text.insertFootnote", id=t, at=BODY.index(" Nuclei"), note="Spinning-disk confocal, 20× objective.")
    s.ex("bib.setStyle", footnotes="symbols")
    notes = next(n for n in s.ex("document.inspect")["layers"][0]["children"] if n["name"] == "Footnotes")
    off = s.ex("document.node", id=notes["id"])["wrap"]["offset"]
    b = notes["bounds"]
    top, bot = b["y"], b["y"] + b["height"]
    sx.rect(FX, FY, FW, FH, fill=None, stroke=FAINT, width=0.7, dash=[3, 2])
    sx.rect(FX, top - off, FW, off, fill="#FBEBDD", stroke=None)
    sx.line(FX, top, FX + FW, top, stroke=BLUE, width=0.7)

    # dimensions to the right of the frame
    R = FX + FW + 12
    sx.arrow((R, top), (R, bot), col=BLUE, w=0.8, head=3.5, both=True)
    sx.tex("$h$", R + 8, (top + bot) / 2, 13, BLUE, valign="middle")
    for y in (top - off, top):
        sx.line(R - 4, y, R + 4, y, stroke=ORANGE, width=0.8)
    sx.text(f"offset {off:g} pt", R + 8, top - off - 2, 11, ORANGE, valign="bottom")
    sx.text(f"notes at {0.75 * 10:g} pt", R + 30, (top + bot) / 2, 11, DIM, valign="middle")

    # the symbol marks
    TX, TY, CW, RH = 470, 64, 30, 64
    sx.text("symbol marks", TX, TY - 26, 12, INK)
    for n in range(1, 13):
        i, j = divmod(n - 1, 6)
        x, y = TX + CW * j + CW / 2, TY + RH * i
        sx.tex(f"${n}$", x, y, 11, DIM, anchor="center")
        sx.text(mark(n), x, y + 22, 14, INK, anchor="center")

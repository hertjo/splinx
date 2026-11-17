# Examples for splinx.deck.notes: speaker notes and slide order in a deck's LaTeX.

# %% set_notes
from splinx import draw as sx
import splinx.cs as cs

sx.deck.new("talk", title="Waves", palette="navy", slides=["Overview", "A travelling wave"],
            handout=False, web=False)
# plain text, written into the frame as Beamer's \note (50% is escaped for LaTeX)
sx.deck.set_notes("talk", 3, "Start from the picture.\nAbout 50% of the time goes here.")
src = open("talk/main.tex").read()
frame = src[src.index(r"\begin{frame}{A travelling wave}"):]
frame = frame[:frame.index(r"\end{frame}") + len(r"\end{frame}")]
with sx.doc("deck-notes-set-notes", 470, 110):
    cs.code(frame, 16, 16, 7.5, language="plain")

# %% notes
from splinx import draw as sx
import splinx.cs as cs

sx.deck.new("talk", title="Waves", palette="navy", handout=False, web=False,
            slides=[{"title": "Overview", "notes": "Two minutes at most."}, "A travelling wave"])
sx.deck.set_notes("talk", 3, "Draw the wave first,\nthen the formula.")
rows = [f"{n['frame']}  {n['title'] or '(title page)':<20} {n['notes']!r}" for n in sx.deck.notes("talk")]
with sx.doc("deck-notes-notes", 470, 80):
    cs.code("\n".join(rows), 16, 16, 7.5, language="plain")

# %% list_frames
from splinx import draw as sx
import splinx.cs as cs

sx.deck.new("talk", title="Waves", palette="navy", slides=["Overview", "A travelling wave"],
            handout=False, web=False)
rows = [f"{f['frame']}  lines {f['line']}-{f['end']}  {f['title'] or '(title page)'}" for f in sx.deck.list_frames("talk")]
with sx.doc("deck-notes-list-frames", 470, 80):
    cs.code("\n".join(rows), 16, 16, 7.5, language="plain")

# %% move_frame
from splinx import draw as sx
import splinx.cs as cs

sx.deck.new("talk", title="Waves", palette="navy", handout=False, web=False,
            slides=["Overview", "A travelling wave", {"title": "Standing waves", "notes": "Pluck the string."}])
before = [f["title"] for f in sx.deck.list_frames("talk")]
after = sx.deck.move_frame("talk", 4, 2)       # frame 4 becomes frame 2, its notes with it
with sx.doc("deck-notes-move-frame", 470, 60):
    cs.code(f"before {before}\nafter  {after}", 16, 16, 7.5, language="plain")

# %% escape
from splinx import draw as sx
from splinx.deck.notes import escape
import splinx.cs as cs

with sx.doc("deck-notes-escape", 470, 60):
    cs.code(escape("Costs 50% & takes 10_000 steps\nthen stop"), 16, 16, 7.5, language="plain")

# %% unescape
from splinx import draw as sx
from splinx.deck.notes import unescape
import splinx.cs as cs

with sx.doc("deck-notes-unescape", 470, 60):
    cs.code(unescape(r"Costs 50\% \& takes 10\_000 steps\par" "\nthen stop"), 16, 16, 7.5, language="plain")

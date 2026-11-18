# Examples for splinx.spell. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is shown.

# %% check
from splinx import draw as sx
from splinx import spell

with sx.doc("spell-check", 340, 130):
    s = "Teh rate of chnage of the the energy"
    found = spell.check(s)                           # [{word, kind, start, end, context, suggestions}]
    sx.text(s, 20, 35, 13)
    for i, f in enumerate(found):
        sug = ", ".join(x["word"] for x in f["suggestions"][:3]) or "remove it"
        sx.text(f"{f['word']} ({f['kind']}) → {sug}", 20, 62 + 18 * i, 10, color="#C0392B")

# %% check_drawing
from splinx import draw as sx
from splinx import spell

with sx.doc("spell-check-drawing", 340, 120):
    s = sx.session()
    s.ex("text.create", x=20, y=35, text="Phase portriat of the pendulum", size=13)
    s.ex("equation.create", latex=r"E = \text{kinetc} + V", x=20, y=65, size=13)
    for i, f in enumerate(spell.check_drawing()):    # the drawing's text objects and equations
        sx.text(f"{f['source']}: {f['word']} → {f['suggestions'][0]['word']}", 20, 92 + 16 * i, 10, color="#C0392B")

# %% suggest
from splinx import draw as sx
from splinx import spell

with sx.doc("spell-suggest", 300, 140):
    sx.text("suggest('eigenvaleu')", 20, 30, 11, font="Menlo")
    for i, s in enumerate(spell.suggest("eigenvaleu", limit=5)):   # closest first
        sx.text(f"{s['word']}  (distance {s['distance']})", 30, 52 + 17 * i, 10)

# %% is_correct
from splinx import draw as sx
from splinx import spell

words = ["manifold", "manifodl", "Hamiltonian", "Hamiltonain"]
with sx.doc("spell-is-correct", 280, 110):
    for i, w in enumerate(words):
        ok = spell.is_correct(w)
        sx.text(f"{w}: {'yes' if ok else 'no'}", 20, 28 + 20 * i, 11, color="#16143C" if ok else "#C0392B")

# %% add_words
from splinx import draw as sx
from splinx import spell

with sx.doc("spell-add-words", 320, 80):
    before = spell.is_correct("Splinx")
    spell.add_words("Splinx", "photoactivation")     # kept in the custom dictionary
    sx.text(f"'Splinx' accepted before: {before}, after: {spell.is_correct('Splinx')}", 20, 35, 11)
    sx.text(f"custom words: {spell.words()}", 20, 60, 9, color="#6C6A8E")

# %% remove_words
from splinx import draw as sx
from splinx import spell

with sx.doc("spell-remove-words", 320, 80):
    spell.add_words("qubitz")
    left = spell.remove_words("qubitz")              # the words left in the custom dictionary
    sx.text(f"'qubitz' accepted: {spell.is_correct('qubitz')}", 20, 35, 11)
    sx.text(f"custom words left: {left}", 20, 60, 9, color="#6C6A8E")

# %% words
from splinx import draw as sx
from splinx import spell

spell.add_words("Hessian", "softmax", "logit")
with sx.doc("spell-words", 300, 70):
    sx.text("custom dictionary: " + ", ".join(spell.words()), 20, 40, 11)

# %% change_all
from splinx import draw as sx
from splinx import spell

with sx.doc("spell-change-all", 320, 110):
    s = sx.session()
    s.ex("text.create", x=20, y=35, text="colour map of the colour field", size=12)
    s.ex("text.create", x=20, y=60, text="colour bar", size=12)
    n = spell.change_all("colour", "color")          # every whole-word match, one undo step
    sx.text(f"{n} words changed", 20, 92, 10, color="#6C6A8E")

# %% languages
from splinx import draw as sx
from splinx import spell

with sx.doc("spell-languages", 300, 80):
    for i, lang in enumerate(spell.languages()[:3]):   # [{code, name, source}]
        sx.text(f"{lang['code']}  {lang['name']}  ({lang['source']})", 20, 30 + 18 * i, 11)

# %% set_language
from splinx import draw as sx
from splinx import spell

with sx.doc("spell-set-language", 300, 70):
    code = spell.set_language(spell.languages()[0]["code"])
    sx.text(f"checking in {code}: 'color' ok = {spell.is_correct('color')}", 20, 40, 11)

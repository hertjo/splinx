# Examples for splinx.anim.lexicon. Each cell starts with "# %% <name>" and runs on its own; the figure it writes is
# shown. Nothing here needs a voice: the lexicon only decides what a voice will read.

# %% respell
from splinx import draw as sx
from splinx.anim.lexicon import respell

line = r"The DDPM update scales x_t by $\bar\alpha_k$ and adds σ² noise."
entries = [{"written": "DDPM", "spoken": "D D P M"}]          # a plain respelling; the maths is read by default
spoken, words = respell(line, entries)                     # what the voice reads, and each written word's reading
INK, BLUE, DIM = "#16143C", "#3B5BDB", "#6C6A8E"
cols = [max(sx.textw(w["written"], 10, font="JetBrains Mono"), sx.textw(w["spoken"], 11)) + 14 for w in words]
with sx.doc("lexicon-respell", sum(cols) + 100, 110):
    sx.text("written", 76, 40, 10, DIM, anchor="right")
    sx.text("spoken", 76, 84, 10, DIM, anchor="right")
    x = 90
    for w, c in zip(words, cols):
        changed = w["spoken"] != w["written"]
        cx = x + (c - 14) / 2
        sx.text(w["written"], cx, 40, 10, BLUE if changed else INK, anchor="center", font="JetBrains Mono")
        sx.text(w["spoken"], cx, 84, 11, BLUE if changed else INK, anchor="center")
        if changed:                                        # the respelled word stays tied to what was written
            sx.line(cx, 48, cx, 70, stroke=BLUE, width=0.8)
        x += c

# %% read_maths
from splinx import draw as sx
from splinx.anim.lexicon import read_maths

maths = [r"\frac{dN}{dt}", r"\bar\alpha_k", r"x^2 + y^2", r"T_{1/2}", r"\sqrt{2\pi}", r"\mathbb{E}[x_t]"]
with sx.doc("lexicon-read_maths", 400, 30 + 32 * len(maths)):
    for k, m in enumerate(maths):
        y = 32 + 32 * k
        sx.tex(f"${m}$", 110, y, 13, "#16143C", anchor="right", valign="middle")
        sx.text("→", 130, y, 11, "#6C6A8E", anchor="center", valign="middle")
        sx.text(read_maths(m), 150, y, 11, "#3B5BDB", valign="middle")   # the words a voice says

# %% is_maths
from splinx import draw as sx
from splinx.anim.lexicon import is_maths

words = ["radius", "x_t", "half-life", "σ²", "dN/dt", "1/2", "well-known", r"$\alpha$", "x₀", "area"]
with sx.doc("lexicon-is_maths", 400, 130):
    sx.text("read as maths", 20, 26, 10, "#3B5BDB")
    sx.text("read as a word", 20, 86, 10, "#6C6A8E")
    xs = {True: 20, False: 20}
    for w in words:
        m = is_maths(w)                                    # LaTeX, Greek, sub/superscripts, symbols, fractions
        xs[m] += sx.text(w, xs[m], 52 if m else 112, 12, "#3B5BDB" if m else "#6C6A8E", font="JetBrains Mono") + 18

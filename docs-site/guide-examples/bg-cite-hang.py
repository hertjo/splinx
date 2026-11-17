from splinx import draw as sx

# The reference list as the engine sets it (numeric style, 12 pt), its indents read back from the list's
# paragraph: the widest label sets the column, L = max l_i + 0.6 s, with a tab stop and a left indent of L and a
# first-line indent of -L, so each label sits at the margin and every line of an entry starts at L. The label
# widths l_i are measured in the list's font; the numbers on the right add up to the L the engine set.
INK, DIM, FAINT, BLUE, ORANGE = "#16143C", "#6B6F86", "#C9CCDA", "#3B5BDB", "#E8590C"
REFS = r"""
@misc{ho2020, author = {Ho, Jonathan and Jain, Ajay and Abbeel, Pieter},
  title = {Denoising Diffusion Probabilistic Models}, year = 2020, eprint = {2006.11239}, archivePrefix = {arXiv}}
@article{jumper2021, author = {Jumper, John and Evans, Richard and Pritzel, Alexander and Hassabis, Demis},
  title = {Highly accurate protein structure prediction with {AlphaFold}}, journal = {Nature},
  year = 2021, volume = 596, pages = {583--589}, doi = {10.1038/s41586-021-03819-2}}
@article{watson2023, author = {Watson, Joseph L. and Juergens, David and Bennett, Nathaniel R. and Baker, David},
  title = {De novo design of protein structure and function with {RFdiffusion}}, journal = {Nature},
  year = 2023, volume = 620, pages = {1089--1100}, doi = {10.1038/s41586-023-06415-8}}
"""
FONT, S, X, Y, W = "Source Serif 4", 12, 70, 58, 360

with sx.doc("bg-cite-hang", 660, 214):
    s = sx.session()
    s.ex("bib.import", text=REFS)
    s.ex("bib.setStyle", style="numeric")
    lst = s.ex("bib.insertList", x=X, y=Y, width=W, size=S, font=FONT, color=INK, all=True)["id"]
    para = s.ex("document.node", id=lst)["kind"]["para"]
    info = next(n for n in s.ex("document.inspect")["layers"][0]["children"] if n["id"] == lst)
    L = para["left_indent"]
    assert abs(para["tabs"][0]["position"] - L) < 1e-6 and abs(para["first_line_indent"] + L) < 1e-6
    labels = [ln.split("\t")[0] for ln in info["text"].split("\n")]
    widths = [sx.textbox(lb, S, font=FONT)["w"] for lb in labels]
    ml = max(widths)
    bot = Y + info["bounds"]["height"]

    # the margin and L as ticks above and below the list
    for xx, col in ((X, DIM), (X + L, BLUE)):
        sx.line(xx, Y - 22, xx, Y - 6, stroke=col, width=0.8)
        sx.line(xx, bot + 4, xx, bot + 16, stroke=col, width=0.8)  # ticks under the last line
    sx.arrow((X, Y - 14), (X + ml, Y - 14), col=INK, w=0.7, head=3, both=True)
    sx.arrow((X + ml, Y - 14), (X + L, Y - 14), col=ORANGE, w=0.7, head=3, both=True)
    sx.tex(r"$\max_i \ell_i$", X - 6, Y - 14, 12, INK, anchor="right", valign="middle")
    sx.tex(r"$0.6\,s$", X + L + 6, Y - 14, 12, ORANGE, valign="middle")
    sx.tex("$L$", X + L + 6, bot + 10, 12, BLUE, valign="middle")
    sx.text("margin", X - 6, bot + 10, 11, DIM, anchor="right", valign="middle")

    # the numbers: the widest label plus 0.6 s is the L the engine set
    TX, TY = 486, (Y + bot) / 2 - 18
    rows = [(r"$\max_i \ell_i$", ml, INK), (r"$+\ 0.6\,s$", 0.6 * S, ORANGE), (r"$=\ L$", L, BLUE)]
    for k, (name, val, col) in enumerate(rows):
        y = TY + 24 * k + (8 if k == 2 else 0)
        sx.tex(name, TX, y, 12, col)
        sx.text(f"{val:.2f} pt", TX + 132, y, 12, col, anchor="right")
    sx.line(TX, TY + 36, TX + 132, TY + 36, stroke=FAINT, width=0.7)

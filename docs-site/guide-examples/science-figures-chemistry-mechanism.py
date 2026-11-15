from splinx import chem
from splinx import draw as sx

# two bundled textbook mechanisms with their curly arrows, drawn as a scheme for a paper
with sx.doc("science-figures-chemistry-mechanism", 560, 270):
    # lint-ok: the lone-pair dots touch their atom's symbol box, as textbooks draw them
    sx.tex(r"\textbf{a}\ \ S$_\mathrm{N}$2 substitution", 10, 18, 8.5)
    chem.textbook("sn2").draw(60, 34, 440)
    sx.tex(r"\textbf{b}\ \ Diels--Alder cycloaddition", 10, 146, 8.5)
    chem.textbook("diels-alder").draw(70, 160, 420)

# Insert: ready-made building blocks

The dock's **Insert** tab (and ⌘K, "Insert: …") puts ready-made, editable pieces of a figure on the canvas in one
click: they are ordinary objects (paths, text, connectors, groups) made by the same commands as by hand, so
everything about them stays editable, and each insert is one undo step.

**Sized for the document.** Every piece is drawn in units of the document's label size
(`Document::label_size`): a paper preset sets its venue's (8 pt in a column, 9 across the page, 11 on a Beamer
slide, 28 on an A0 poster), any other document gets one that grows with the square root of its artboard. Equations
inserted from Type › Insert Equation use it too.

| Category | Items |
|---|---|
| Annotate | label, arrow, labelled arrow, callout, brace, highlight box, numbered marker, scale bar |
| Math | axes, function plot, vector, angle, coordinate grid |
| Layout | two panels (a)(b), four panels (a)–(d), title and subtitle, legend, colour bar, table |
| Diagram | box, three-step flow, decision, cycle, tree, neural network |

Single pieces arrive grouped (move them as one, double-click to edit inside); panel grids and diagrams arrive
loose and selected, so each box can be moved on its own and its connectors follow.

| Command | Does |
|---|---|
| `insert.list {}` | the items: `[{id, name, category, keywords}]` |
| `insert.item {item, x?, y?}` | puts one with its centre at (x, y) (the first artboard's centre) → `{ids, item}` |
| `insert.save {name}` | keeps the selection as one of your own pieces → `{name, path, objects}` |
| `insert.mine {}` | your pieces, newest first: `[{name, path, modified}]` |
| `insert.item {path, x?, y?}` | places one of yours, at the size it was saved → `{ids, path}` |
| `insert.delete {path}` | removes one of yours |

### Your own pieces

Select a styled legend, an annotation block or any group of objects and press **Save selection to Yours** at the
top of the Insert gallery, then name it. It is kept in the Splinx support folder (`Templates/Inserts/<name>.splinx`)
with the images, symbols, swatches and styles it uses, shows first in the gallery under **Yours**, and places as
an editable copy at the centre of the view, in one undo step. Right-click a piece to delete it. Saving and placing
leave the clipboard as it was.

## Templates

The Home screen's templates (`template.list`, `template.new {template, look}`, `crates/engine/src/cmd/templates.rs`)
open a paper preset with a figure laid out on it in a Look, every part editable; three are animated mathematics
(a Fourier series drawn by its epicycles, gradient descent, the unit circle unrolling into a sine) with real keyframes.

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

## Starting figures

The Home screen's **Start from a figure** row opens a paper preset with a figure already laid out on it, every part
editable: a two-panel figure across the page, a results plot (axes, a curve, a legend) in a column, a pipeline, a
network diagram, a Beamer slide (title and two panels), an A0 poster (title and four panels). Panels, axes, plots and
grids take a size to fill (`insert.item {width, height}`), so they fit the page they start on.

| Command | Does |
|---|---|
| `starter.list {}` | the starting figures: `[{id, name, description, preset}]` |
| `file.newStarter {starter}` | a new document from one → `{starter, ids}` |

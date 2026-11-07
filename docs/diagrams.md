# Smart diagrams

Boxes and arrows that stay tidy as you edit: connectors that stay attached to the objects they join, route around
what's in the way, carry labels, and diagrams that lay themselves out (pipelines, trees, networks).

## Connectors (`splinx_doc::connector`)

A connector is an ordinary path (its stroke, dashes and arrowheads are its look) with a `connector` spec: two ends,
each an object and a side of its bounds, and how it runs. Every edit draws connectors again (`Session::edit`, in and
out of transactions, and so during drags too), so moving, resizing or nudging an object, or undoing, brings its
connectors along.

- **Sides.** `auto` picks the sides facing each other: left/right when the objects sit more side by side than one
  above the other, measured against their sizes ($|\Delta x| / (w_a + w_b)$ against $|\Delta y| / (h_a + h_b)$),
  else top/bottom. Or `top`, `right`, `bottom`, `left`, `center`.
- **Routes.** `straight`: with both sides automatic, aimed centre to centre and cut where that line leaves each
  object's bounds (padded by the gap); else side to side. `elbow`: out of each side and across at half way
  (horizontal–vertical–horizontal or vertical–horizontal–vertical), or one bend when one side is horizontal and the
  other vertical. `curved`: a cubic leaving and arriving square to its sides, its handles half the distance long.
- **Gap.** It stops `gap` points (4) short of each object.
- **Around obstacles.** An elbow steers round the other top-level objects near its ends (not connectors, not its
  ends, nothing that encloses an end such as a background or a frame they sit in), each padded by 12 pt. It leaves
  each side square to it for 12 pt, then takes the shortest run of horizontal and vertical segments that enters
  none of them, a bend costing $0.15\,(d + 40)$ pt of length for the distance $d$ between the stubs, so it prefers
  going round in one sweep to a staircase: A* (Manhattan-distance heuristic) over the grid that the obstacles' edges
  and the two stubs make, its states a grid point and the direction it was reached in. With $n$ obstacles the grid
  has $(2n + 2)^2$ points. When nothing is in the way, or no route exists, it is the plain elbow above.

- **Labels.** `label` on `connector.create` or `connector.set` gives a connector a text object (12 pt, its colour;
  `labelSize`) that it keeps centred on itself at `labelAt` (0 at its start, 1 at its end, by length; ½), the line
  broken 4 pt round the text's bounds (each segment cut where it enters and leaves them, so a curve stays a curve).
  An empty `label` removes it. Labels aren't obstacles for routing. Moving a label by hand puts it back; set
  `labelAt` to slide it.

| Command | Does |
|---|---|
| `connector.create {from, to, route?, fromSide?, toSide?, arrow?, color?, width?, dash?, gap?, label?, labelAt?, labelSize?}` | a connector (or between the two selected objects) |
| `connector.set {ids?, route?, fromSide?, toSide?, gap?, from?, to?, label?, labelAt?}` | change connectors |
| `connector.list {}` | every connector |

## Auto-layout (`splinx_doc::autolayout`, `diagram.layout`)

`diagram.layout {ids?, kind?, direction?, gap?, layerGap?}` places the selected objects (else every object a
connector joins) by the connectors between them, keeping the top-left corner of their bounds; the connectors and
their labels follow. One undo step.

- **Layered** (the default; pipelines, flowcharts, dependency graphs), Sugiyama's method: cycles broken by turning
  round each edge that closes one (depth first); each node's layer the longest path into it; an edge across several
  layers given a sizeless point in each; the order in each layer by barycentres, sixteen sweeps down and up, the
  order with the fewest crossings kept; then each node as near the mean of its neighbours' positions as the gaps
  allow (links to a long edge's points weighing 8, so a long edge runs nearly straight, as its connector is drawn,
  and the nodes it passes make way), sweeping down and up (both neighbours on the last sweeps). That last step is an isotonic regression: with
  $o_i$ the least distance of node $i$ from the first in its layer, $x_i - o_i$ must not decrease, and the least
  squares fit to the wanted $x_i - o_i$ is found by pooling adjacent violators. Each layer is as tall as its tallest
  node, `layerGap` apart; `direction` turns it (`down`, `right`, `up`, `left`).
- **Tree**: roots (no edge in) and children found breadth first, other edges left out; each subtree as wide as its
  children side by side (`gap` apart) or itself, each node over the middle of its children.
- **Force** (networks), Fruchterman and Reingold: edges pull as $d^2/k$, every pair pushes as $k^2/d$, $k$ the
  boxes' mean size plus the gap; 300 steps from where the objects are now, capped by a cooling temperature; then
  overlapping boxes pushed apart the shallower way. The same input gives the same layout.

## Plan

1. **Connectors** (this): the model, refreshed after every edit, `connector.*`.
2. **Connector tool** (done): drag from one object to another on the canvas, sides shown as you hover; the Inspector's route
   and arrow options.
3. **Routing around obstacles** (done): elbow connectors find a path around the objects between their ends.
4. **Labels** (done): text on a connector that stays at its middle (or a chosen place) as it moves.
5. **Auto-layout** (done): layered (pipelines, dependency graphs), tree and force-directed (networks) layouts of the
   selection, connectors following.
6. **Python and agent** (done): `sx.connect`, `sx.layout`, the help sheet and the agent's skill.

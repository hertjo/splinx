---
name: splinx-3d
description: Live 3D solids and materials in Splinx (extruded or bevelled logos and text, revolved bottles and vases, inflated shapes, imported OBJ/PLY models, scenes, materials, lights, shadows, textures through UV maps). Use when the user asks for anything in 3D that should stay an editable object, or for a 3D model, a texture or a material.
---

# Live 3D solids

A live solid is an object with a 3D effect on it: editable in the 3D and UV Map panels, shaded vector faces in
every export. For mathematical 3D (surfaces, level sets, fields) use `sx.Scene3D` (`splinx-math`).

## From a script

```python
s = sx.extrude(sx.rect(40, 40, 160, 100, fill="#3b5bdb"), depth=50, bevel="round", turn=(-20, 30, 0))
sx.revolve([(0, 150), (45, 150), (52, 120), (30, 60), (14, 30), (14, 0), (0, 0)], x=260, y=40,
           fill="#2f9e44", material="glass")
sx.inflate(sx.star(420, 120, 60, fill="#e64980"), depth=24)
sx.model("bunny.obj", 520, 40, 200, 200, maps=[sx.checker(10)])
s.turn(-20, 45, 0)
```

- `shape` is a drawn object (or id), n×2 points or an SVG path at `x`, `y`; its fill is the solid's colour. y points
  down, so a revolve profile lists its top first.
- `sx.revolve` turns an open profile (from the axis out and back) about the axis on its `axis="left"` edge.
- `sx.model(source, x, y, w, h)` fits an OBJ or PLY file, its bytes, an `sx.isosurface` mesh or `(V, F)` arrays
  in the box. `detail=` caps the triangles (8000).
- `sx.solids(a, b, turn=, lights="studio", shadows=True)` gives several solids one camera and light, and nearer
  solids cover farther ones.
- Options (snake_case; a misspelt one raises): `turn=(x, y, z)` degrees, `perspective`, `material` (plastic, matte,
  metal, glass, jelly, water), `opacity`, `lights` (standard, studio, soft, dramatic), `light_color`, `ambient`,
  `shadow`, `offset_z`, `smooth`.
- Textures: `maps=[…]` prints art through the solid's UV layout. `sx.checker(size)` is the test texture.
  `sx.decal([(path or points, fill)], island="front", scale=, rotate=, x=, y=)` places a label or logo centred on
  the island (front, back, sides, surface, all). `unwrap=` picks the layout (smart, box, spherical, cylindrical,
  planar); the UV Map panel shows it.
- Change a solid with `s.set(**options)` or `s.turn(x, y, z)` (one `effect.setParams`: cheap per frame).
- Art from the document on the faces: `s.map_art(symbol="Logo", island="front"|"back"|"sides"|"all", scale=,
  rotate=, x=, y=)` (`threeD.mapArt`); `sides` wraps it round a revolve. `art=[objects]` maps drawn art instead.
- Shadows: `shadow=True` with `shadow_position="behind"` (the wall) or `"below"` (the floor under the solid),
  `shadow_distance` (pt), `shadow_bounds` (%, where the plane ends), `light_softness` (0 hard … 100 soft edge).
- Line drawings: `render="wireframe"` draws the edges live (`wire_edges="all"|"outline"`, `wire_hidden="show"|"hide"|
  "dash"`, `wire_width`, `wire_color`). `sx.expand_wireframes(s, edges="outline", hidden="dash", width=1)` replaces the
  solid with its edges as plain paths, hidden parts found exactly: the clean choice for maths figures of polyhedra
  (`sx.model(sm.PLATONIC["dodecahedron"], …)`), cylinders and cones.
- A Gaussian splat capture (`.ply`, `.splat`, `.sog`, `.spz`): `sx.splat_scene(path, x, y, w, h, camera={"azimuth",
  "elevation", "distance", "target"})`; `s.set(turn=(elevation, azimuth), distance=)` each frame flies round it.
  Clean it with `min_opacity` and `drop_largest` (2–5 %). Keep the camera near the captured view.

## Without Python

`effect.apply` with `effect` set to `threeD.extrude`, `threeD.revolve`, `threeD.inflate` or `threeD.scene` (on a
group), with `params` and `ids`. `effect.list` gives every option and its default. `effect.setParams` with `index`
changes one. A model comes in with `file.place` (`path`, or `name` + `dataBase64`, and `rect`). A splat scene comes in live with
`splats.import {path, style: "live", width, height, at, camera}`; its effect is `threeD.splats`.

`threeD.mapArt {symbol | art: [ids], island, ids}` prints a symbol or flat art onto solids' faces.
`threeD.expandWireframes {edges, hidden, color, width}` (Object › Expand as Wireframes) turns the selected solids
into their edges as plain paths.

## Export

`threeD.export {path: "out.glb"}` writes the selection as glTF (`.glb`, `.gltf`) or OBJ (with `.mtl`), metres by
default (`units`), materials included.

## Check

Take a `screenshot`: closed faces, decals on the intended face, solids not cutting into each other.

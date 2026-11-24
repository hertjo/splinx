---
name: splinx-3d
description: Live 3D solids and materials in Splinx (extruded or bevelled logos and text, revolved bottles and vases, inflated shapes, imported OBJ/PLY models, scenes, materials, lights, shadows, textures through UV maps). Use when the user asks for anything in 3D that should stay an editable object, or for a 3D model, a texture or a material.
---

# Live 3D solids

A live solid has a 3D effect: editable in the 3D and UV Map panels, shaded vector faces in exports.
Mathematical 3D (surfaces, level sets, fields): `sx.Scene3D` (`splinx-math`).

## From a script

```python
s = sx.extrude(sx.rect(40, 40, 160, 100, fill="#3b5bdb"), depth=50, bevel="round", turn=(-20, 30, 0))
sx.revolve([(0, 150), (45, 150), (52, 120), (30, 60), (14, 30), (14, 0), (0, 0)], x=260, y=40,
           fill="#2f9e44", material="glass")
sx.inflate(sx.star(420, 120, 60, fill="#e64980"), depth=24)
sx.model("bunny.obj", 520, 40, 200, 200, maps=[sx.checker(10)])
s.turn(-20, 45, 0)
```

- `shape`: a drawn object (or id), n×2 points or an SVG path at `x`, `y`; its fill is the solid's colour. y points
  down: a revolve profile lists its top first, and turns about its `axis="left"` edge.
- `sx.model(source, x, y, w, h)` fits an OBJ/PLY file, its bytes, an `sx.isosurface` mesh or `(V, F)` arrays in the
  box; `detail=` caps the triangles (8000).
- `sx.solids(a, b, turn=, lights="studio", shadows=True)`: one camera and light; nearer solids cover farther ones.
- Options (snake_case; misspelt ones raise): `turn=(x, y, z)` degrees, `perspective`, `material` (plastic, matte,
  metal, glass, jelly, water), `opacity`, `lights` (standard, studio, soft, dramatic), `light_color`, `ambient`,
  `offset_z`, `smooth`.
- Textures: `maps=[…]` prints art through the UV layout (`sx.checker(size)` tests it). `sx.decal([(path or points,
  fill)], island="front", scale=, rotate=, x=, y=)` centres a label or logo on an island (front, back, sides,
  surface, all). `unwrap=`: smart, box, spherical, cylindrical, planar.
- Change a solid: `s.set(**options)` or `s.turn(x, y, z)` (one `effect.setParams`: cheap per frame).
- Document art on faces: `s.map_art(symbol="Logo", island=, scale=, rotate=, x=, y=)` (`threeD.mapArt`; `sides`
  wraps a revolve); `art=[objects]` maps drawn art.
- Shadows: `shadow=True`, `shadow_position="behind"` (wall) or `"below"` (floor), `shadow_distance` (pt),
  `shadow_bounds` (%), `light_softness` (0 hard … 100 soft).
- Line drawings: `render="wireframe"` (`wire_edges="all"|"outline"`, `wire_hidden="show"|"hide"|"dash"`,
  `wire_width`, `wire_color`). `sx.expand_wireframes(s, edges="outline", hidden="dash", width=1)` replaces the solid
  with its edges as plain paths, hidden parts exact: best for polyhedra (`sx.model(sm.PLATONIC["dodecahedron"], …)`),
  cylinders, cones.
- Gaussian splats (`.ply`, `.splat`, `.sog`, `.spz`): `sx.splat_scene(path, x, y, w, h, camera={"azimuth",
  "elevation", "distance", "target"})`; `s.set(turn=(elevation, azimuth), distance=)` per frame flies round it.
  Clean with `min_opacity`, `drop_largest` (2–5 %); keep the camera near the capture.

## Without Python

`effect.apply {effect, params, ids}` with `threeD.extrude`, `threeD.revolve`, `threeD.inflate` or `threeD.scene`
(on a group); `effect.list` gives options and defaults, `effect.setParams` with `index` changes one. Models:
`file.place` (`path`, or `name` + `dataBase64`, and `rect`). Scenes from Blender or any glTF 2.0 file (`.glb`, `.gltf`):
`threeD.importScene {path, scale?: pt per metre, into?: scene id, at?, cameras?, lights?, animation?, refresh?}` builds a
stage scene, one `threeD.model` member per mesh named after the Blender object (groups for parents), the file's camera
as the stage camera and its animation as keys; members take `effect.setParams` (`material`, `roughness`, `turnX/Y/Z`,
`scaleX/Y/Z`) and keys (`x`, `y`, `z`, `effect:threeD.model:turnZ`); `{into, refresh: true}` reads the file again,
keeping ids. Live splats: `splats.import {path, style: "live",
width, height, at, camera}` (effect `threeD.splats`). `threeD.mapArt {symbol | art: [ids], island, ids}` prints art
on faces; `threeD.expandWireframes {edges, hidden, color, width}` (Object › Expand as Wireframes) turns solids into
edge paths.

## Export

`threeD.export {path: "out.glb"}` writes the selection as glTF (`.glb`, `.gltf`) or OBJ (+ `.mtl`), metres by
default (`units`), with materials.

## Check

`screenshot`: closed faces, decals on the intended face, solids not cutting into each other.

---
name: splinx-3d
description: Live 3D solids and materials in Splinx (extruded or bevelled logos and text, revolved bottles and vases, inflated shapes, imported OBJ/PLY models, scenes, materials, lights, shadows, textures through UV maps, linked zoom insets). Use for anything in 3D that should stay an editable object, a 3D model, a texture or a material.
---

# Live 3D solids

A live solid has a 3D effect: editable in the 3D panel, vector faces in exports.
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

- `shape`: a drawn object (or id), n×2 points or an SVG path at `x`, `y`; its fill is the colour. y points down.
- `sx.model(source, x, y, w, h)` fits an OBJ/PLY file, an `sx.isosurface` mesh or `(V, F)` arrays in the box.
- `sx.solids(a, b, turn=, lights="studio", shadows=True)`: one camera and light; nearer solids cover farther ones.
- Options (snake_case; misspelt ones raise): `turn=(x, y, z)` degrees, `perspective`, `material` (plastic, matte,
  metal, glass, jelly, water), `opacity`, `lights` (standard, studio, soft, dramatic), `light_color`, `ambient`,
  `offset_z`, `smooth`.
- Textures: `maps=[…]` prints art through the UV layout (`sx.checker(size)` tests it). `sx.decal([(path or points,
  fill)], island="front", scale=, rotate=, x=, y=)` centres a label or logo on an island (front, back, sides,
  surface, all). `unwrap=`: smart, box, spherical, cylindrical, planar.
- Change a solid: `s.set(**options)`, `s.turn(x, y, z)`.
- Document art on faces: `s.map_art(symbol="Logo", island=, scale=)` or `art=[objects]` (`threeD.mapArt`).
- Shadows: `shadow=True`, `shadow_position="behind"|"below"`, `light_softness`.
- Line drawings: `render="wireframe"` (`wire_edges`, `wire_hidden="show"|"hide"|"dash"`, `wire_width`,
  `wire_color`); `sx.expand_wireframes(s, hidden="dash")` makes plain paths.
- Gaussian splats (`.ply`, `.splat`, `.sog`, `.spz`): `sx.splat_scene(path, x, y, w, h, camera={…})`;
  `s.set(turn=(elevation, azimuth), distance=)` flies round it.

## Linked objects and zoom insets

A close-up of a 3D object is a detail view, never a script that polls and redraws:
`s.detail(at=(x, y), rect=(x, y, w, h), zoom=6, look="mesh"|"shaded"|"source", shape="circle")` or `threeD.detail`.
The app draws it from the object, so it follows the user's own rotating and relighting. `threeD.detailRegion` moves
it, `threeD.unlink` freezes it, `threeD.links` lists them. `b.follow(a, material=True)` (`threeD.link`) makes a solid take another's rotation,
lights and camera.

## Without Python

`effect.apply {effect, params, ids}` with `threeD.extrude`, `threeD.revolve`, `threeD.inflate` or `threeD.scene`
(on a group); `effect.list` gives options, `effect.setParams` with `index` changes one. Models:
`file.place` (`path`, or `name` + `dataBase64`, and `rect`). Scenes from Blender or any glTF 2.0 file (`.glb`, `.gltf`):
`threeD.importScene {path, scale?: pt per metre, into?: scene id, at?, cameras?, lights?, animation?}` builds a
stage scene, one `threeD.model` member per mesh, the file's camera and its animation as keys; members take
`effect.setParams` (`turnX/Y/Z`, `scaleX/Y/Z`) and keys (`effect:threeD.model:turnZ`);
`{into, refresh: true}` reads the file again, keeping ids. Live splats: `splats.import {path, style: "live", …}`.

## Export

`threeD.export {path: "out.glb"}` writes the selection as glTF (`.glb`, `.gltf`) or OBJ (+ `.mtl`), metres by
default (`units`), with materials.

Check with `screenshot`: closed faces, decals in place, solids not intersecting.

---
name: splinx-3d
description: Live 3D solids and materials in Splinx (extruded or bevelled logos and text, revolved bottles and vases, inflated shapes, imported OBJ/PLY models, scenes, materials, lights, shadows, textures through UV maps). Use when the user asks for anything in 3D that should stay an editable object, or for a 3D model, a texture or a material.
---

# Live 3D solids

A live solid is an ordinary object with one of the app's 3D effects on it. It stays editable in the 3D panel and
the UV Map panel, renders as shaded vector faces in every export, and can turn on every frame of an animation. For
mathematical 3D (surfaces of f(x, y), level sets, vector fields) use `sx.Scene3D` instead (`splinx-math`): give it
`material="ceramic"`, `S.floor_shadow`, `S.ambient_occlusion` and `S.depth_of_field` for a finished look.

## From a script

```python
s = sx.extrude(sx.rect(40, 40, 160, 100, fill="#3b5bdb"), depth=50, bevel="round", turn=(-20, 30, 0))
sx.revolve([(0, 150), (45, 150), (52, 120), (30, 60), (14, 30), (14, 0), (0, 0)], x=260, y=40,
           fill="#2f9e44", material="glass")
sx.inflate(sx.star(420, 120, 60, fill="#e64980"), depth=24)
sx.model("bunny.obj", 520, 40, 200, 200, maps=[sx.checker(10)])
s.turn(-20, 45, 0)
```

- `shape` is a drawn object (or its id), or n×2 points or an SVG path drawn at `x`, `y` with `fill`. The object's
  fill is the solid's colour. Units are points and y points down, so a revolve profile lists its top first.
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
- Change a solid later with `s.set(**options)` or `s.turn(x, y, z)`. Each is one `effect.setParams`, so it is cheap
  per frame.
- A 3D Gaussian Splatting capture (`.ply` or `.splat`) is a live object too: `sx.splat_scene(path, x, y, w, h,
  camera={"azimuth": …, "elevation": …, "distance": …, "target": [x, y, z]}, crop="robust")` draws it in the frame
  through an orbit camera. `s.set(turn=(elevation, azimuth), distance=…)` moves the camera; set it every frame to
  animate a flight round the scene. Clean it with `min_opacity` (% fainter splats dropped) and `drop_largest` (%
  of the biggest splats dropped: the soft blobs in a capture's sky; try 2–5). A capture only looks right near where
  its photos were taken: keep the camera near the view it was placed with (the 3D panel's Reset to Captured View).

## Without Python

`effect.apply` with `effect` set to `threeD.extrude`, `threeD.revolve`, `threeD.inflate` or `threeD.scene` (on a
group), with `params` and `ids`. `effect.list` gives every option and its default. `effect.setParams` with `index`
changes one. A model comes in with `file.place` (`path`, or `name` + `dataBase64`, and `rect`). A splat scene comes in live with
`splats.import {path, style: "live", width, height, at, camera}`; its effect is `threeD.splats`.

## Export

`threeD.export {path: "out.glb"}` writes the selection as glTF (`.glb`, `.gltf`) or OBJ (with `.mtl`), metres by
default (`units`), materials included.

## Check

Take a `screenshot`. Faces must look closed, decals must sit on the intended face, and a scene's solids must not
cut into each other.

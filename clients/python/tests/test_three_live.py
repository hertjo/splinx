"""Live 3D solids from a script (splinx.three.live): the app's 3D effects on real objects in a headless engine."""
import numpy as np
import pytest

from splinx import Session
from splinx import draw as sx
from splinx.three import live as so


@pytest.fixture
def s():
    with Session() as s:
        s.ex("file.new", width=600, height=400)
        sx.use(s)
        yield s


def effects_of(s, oid):
    s.ex("select.set", ids=[oid])
    return s.ex("effect.list")["applied"][0]["effects"]


def test_options_are_checked_and_named_as_the_engine_names_them():
    p = so._params("threeD.extrude", (-10, 20), {"bevel_width": 6, "light_color": "#ffeedd", "depth": np.float64(30)})
    assert p == {"rotateX": -10.0, "rotateY": 20.0, "rotateZ": 0.0, "bevelWidth": 6, "lightColor": "#ffeedd",
                 "depth": 30.0}
    assert isinstance(p["depth"], float), "numpy numbers go out as plain ones"
    with pytest.raises(TypeError, match="did you mean bevel"):
        so._params("threeD.extrude", None, {"bevl": 3})
    with pytest.raises(ValueError, match="plastic, matte"):
        so._params("threeD.revolve", None, {"material": "wood"})
    with pytest.raises(TypeError):
        so._params("threeD.scene", None, {"depth": 3})  # a scene has a camera and light, no depth


def test_a_solid_drawn_from_points_is_one_round_trip(s):
    before = s.requests
    b = sx.extrude([(0, 0), (60, 0), (60, 40)], x=10, y=10, fill="#3b5bdb", depth=20, bevel="round", turn=(-10, 20, 0))
    assert s.requests == before, "queued, not sent"
    s.flush()
    assert s.requests == before + 1
    (fx,) = effects_of(s, b.id)
    assert fx["id"] == "threeD.extrude"
    assert (fx["params"]["depth"], fx["params"]["bevel"], fx["params"]["rotateY"]) == (20, "round", 20.0)


def test_a_drawn_object_becomes_a_solid_and_turns_later(s):
    r = sx.rect(100, 100, 80, 50, fill="#e64980")
    c = sx.circle(300, 100, 30, fill="#2f9e44")
    solid = sx.inflate(r, depth=15)  # not the latest object: named by its id
    s.flush()
    assert solid.id == r.id and effects_of(s, c.id) == []
    solid.turn(5, 60, 0)
    solid.set(material="metal")
    s.flush()
    p = effects_of(s, r.id)[0]["params"]
    assert (p["rotateX"], p["rotateY"], p["material"], p["depth"]) == (5.0, 60.0, "metal", 15)


def test_an_open_profile_revolves_into_a_body(s):
    v = sx.revolve([(0, 0), (40, 0), (30, 80), (0, 80)], angle=270, x=200, y=50, segments=48, fill="#1971c2")
    s.flush()
    p = effects_of(s, v.id)[0]["params"]
    assert (p["angle"], p["from"], p["segments"]) == (270, "left", 48)
    node = next(n for n in s.call("document.inspect")["layers"][0]["children"] if n["id"] == v.id)
    assert node["closed"] is False, "the profile stays an open path"


def test_a_mesh_from_numpy_is_placed_as_a_model_with_maps(s):
    V = np.array([[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1]], float)
    F = np.array([[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]])
    m = sx.model((V, F), 50, 50, 120, 120, detail=500, unwrap="box", fill="#f08c00", turn=(0, 30, 0),
                 maps=[sx.checker(8, colors=("#222222", "#ffffff"))])
    s.flush()
    (fx,) = effects_of(s, m.id)
    assert fx["id"] == "threeD.model"
    p = fx["params"]
    assert (p["detail"], p["unwrap"], p["rotateY"]) == (500, "box", 30.0)
    assert p["maps"] == [{"checker": {"size": 8.0, "colors": ["#222222", "#ffffff"]}, "island": "all", "shade": True}]
    assert p["key"].startswith("model-"), "the file went into the document's blobs"


def test_solids_share_one_scene(s):
    a = sx.extrude(sx.rect(20, 20, 60, 60, fill="#7048e8"), depth=30)
    b = sx.extrude(sx.circle(200, 50, 30, fill="#f08c00"), depth=30)
    sc = sx.solids(a, b, turn=(-25, 35, 0), lights="studio")
    s.flush()
    (fx,) = effects_of(s, sc.id)
    assert (fx["id"], fx["params"]["lights"]) == ("threeD.scene", "studio")
    group = next(n for n in s.call("document.inspect")["layers"][0]["children"] if n["id"] == sc.id)
    assert sorted(c["id"] for c in group["children"]) == sorted([a.id, b.id])


def test_maps_art_and_checks():
    d = sx.decal([("M0,-10 L10,10 L-10,10 Z", "#ffd43b"), ([(0, 0), (4, 0), (4, 4)], "#000000", 50)], scale=2)
    assert d["island"] == "front" and d["align"] == "center" and d["scale"] == 2
    assert d["art"][1] == {"d": "M0.00,0.00 L4.00,0.00 L4.00,4.00 Z", "fill": "#000000", "opacity": 50.0}
    with pytest.raises(ValueError, match="island"):
        sx.checker(island="top")
    with pytest.raises(ValueError, match="align"):
        sx.decal([], align="middle")
    assert sx.obj_text([[0, 0, 0], [1, 0, 0], [0, 1, 0]], [[0, 1, 2]]) == "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n"


def test_a_model_needs_a_model_file():
    with pytest.raises(ValueError, match=r"\.obj or \.ply"):
        sx.model("logo.png", 0, 0, 10, 10)


def test_the_3d_skill_example_runs(s, tmp_path):
    """The agent's splinx-3d skill shows code that works (its model file swapped for a small one)."""
    import re
    from pathlib import Path
    skill = Path(__file__).resolve().parents[3] / "crates/engine/src/agent/skills/splinx-3d.md"
    (code,) = re.findall(r"```python\n(.*?)```", skill.read_text(), re.S)
    obj = tmp_path / "tetra.obj"
    obj.write_text(sx.obj_text([[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1]], [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]]))
    exec(code.replace('"bunny.obj"', repr(str(obj))), {"sx": sx})
    s.flush()
    kinds = []
    for n in s.call("document.inspect")["layers"][0]["children"]:
        kinds += [fx["id"] for fx in effects_of(s, n["id"])]
    assert sorted(kinds) == ["threeD.extrude", "threeD.inflate", "threeD.model", "threeD.revolve"]


def test_a_turntable_renders_ray_traced_frames_to_an_mp4(tmp_path):
    import shutil

    import pytest

    if not shutil.which("ffmpeg"):
        pytest.skip("needs ffmpeg")
    from splinx import draw as sx
    from splinx.three import turntable

    def build(angle):
        cube = sx.extrude(sx.rect(20, 20, 40, 40, fill="#cc3333", stroke=None), depth=40, material="plastic")
        sx.solids(cube, turn=(-15, 0, 0), spin=angle, render="raytraced", samples=4, denoise=False)

    path = turntable(build, 80, 80, seconds=0.25, fps=8, path=str(tmp_path / "t.mp4"), workers=2)
    assert (tmp_path / "t.mp4").stat().st_size > 1000 and path.endswith("t.mp4")


def test_export_3d_writes_a_gltf_of_the_scene(tmp_path):
    import json

    from splinx import Session
    from splinx import draw as sx

    with Session() as s:
        s.call("engine.execute", {"command": "file.new", "params": {"width": 300, "height": 200}})
        sx.use(s)
        a = sx.extrude("M40,40 L120,40 L120,100 L40,100 Z", depth=30, fill="#C0C0C8", material="metal", roughness=10)
        b = sx.revolve("M200,40 L240,40 L240,120 L200,120 Z", fill="#DCE6FF", material="glass")
        scene = sx.solids(a, b, render="raytraced")
        r = sx.export_3d(str(tmp_path / "scene.gltf"), scene)
        assert r["format"] == "gltf" and r["solids"] == 2
        doc = json.loads((tmp_path / "scene.gltf").read_text())
        assert len(doc["meshes"]) == 2
        assert "KHR_materials_transmission" in doc["extensionsUsed"]
        r = sx.export_3d(str(tmp_path / "scene.obj"), scene, units="mm")
        assert (tmp_path / "scene.mtl").exists() and r["files"][1].endswith("scene.mtl")


def test_a_plane_ray_traced_and_exported(tmp_path):
    import json

    from splinx import Session
    from splinx import draw as sx

    with Session() as s:
        s.call("engine.execute", {"command": "file.new", "params": {"width": 300, "height": 200}})
        sx.use(s)
        p = sx.plane("M40,40 L160,40 L160,120 L40,120 Z", fill="#E9A23B", turn=(-25, -30, 0), render="raytraced",
                     material="metal", roughness=30)
        assert p.effect == "threeD.rotate" and p.params["material"] == "metal"
        r = sx.export_3d(str(tmp_path / "plane.gltf"), p)
        assert r["solids"] == 1
        doc = json.loads((tmp_path / "plane.gltf").read_text())
        assert doc["materials"][0]["pbrMetallicRoughness"]["metallicFactor"] == 1
        assert doc["materials"][0]["doubleSided"] is True, "an open surface: both sides"


def test_material_presets_from_python():
    from splinx import Session
    from splinx import draw as sx

    with Session() as s:
        s.call("engine.execute", {"command": "file.new", "params": {"width": 300, "height": 200}})
        sx.use(s)
        names = {p["id"] for p in sx.material_presets()}
        assert {"chrome", "hammered-copper", "frosted-glass", "oak", "neon"} <= names
        a = sx.extrude("M40,40 L120,40 L120,100 L40,100 Z", depth=20, preset="hammered-copper")
        b = sx.revolve("M200,40 L240,40 L240,120 L200,120 Z")
        b.preset("Frosted Glass")
        s.flush()
        applied = {x["id"]: x["effects"][0]["params"] for x in s.ex("effect.list", ids=[a.id, b.id])["applied"]}
        assert applied[a.id]["detail"]["pattern"] == "hammered" and applied[a.id]["material"] == "metal"
        assert applied[b.id]["material"] == "glass" and applied[b.id]["roughness"] == 22


def _splat_file(tmp_path, n=40):
    """A little .splat scene: a ring of coloured splats (32-byte records)."""
    rec = np.zeros(n, dtype=[("p", "<f4", 3), ("s", "<f4", 3), ("c", "u1", 4), ("r", "u1", 4)])
    a = np.linspace(0, 2 * np.pi, n, endpoint=False)
    rec["p"] = np.c_[np.cos(a), np.sin(a), 0 * a]
    rec["s"] = 0.15
    rec["c"] = np.c_[(np.c_[np.cos(a), np.sin(a), 0 * a] * 100 + 128).astype(np.uint8), np.full(n, 230, np.uint8)]
    rec["r"] = [255, 128, 128, 128]
    path = tmp_path / "ring.splat"
    rec.tofile(path)
    return path


def test_a_splat_scene_is_a_live_object_that_turns_and_cleans_up(s, tmp_path):
    path = _splat_file(tmp_path)
    so._SPLAT_KEYS.clear()
    g = sx.splat_scene(path, 20, 20, 300, 200, camera={"distance": 6}, turn=(15, 40), drop_largest=2)
    s.flush()
    (fx,) = effects_of(s, g.id)
    p = fx["params"]
    assert fx["id"] == "threeD.splats" and p["key"].startswith("splats-")
    assert (p["rotateX"], p["rotateY"], p["dropLargest"]) == (15.0, 40.0, 2)
    g.set(turn=(-5, 120), distance=4.0, min_opacity=10)
    s.flush()
    p = effects_of(s, g.id)[0]["params"]
    assert (p["rotateX"], p["rotateY"], p["distance"], p["minOpacity"]) == (-5.0, 120.0, 4.0, 10)
    # placed again (an animation's next frame): by its key, not its file
    assert so._SPLAT_KEYS, "the file's key is remembered"
    h = sx.splat_scene(path, 20, 240, 300, 200, turn=(0, 0))
    s.flush()
    assert effects_of(s, h.id)[0]["params"]["key"] == p["key"]
    with pytest.raises(TypeError, match="no option"):
        g.set(depth=3)
    with pytest.raises(ValueError, match=r"\.spz or \.sog"):
        sx.splat_scene("photo.png", 0, 0, 10, 10)


def test_solids_combine_into_one_live(s):
    import splinx.three as three
    block = sx.extrude(sx.rect(100, 100, 200, 120, fill="#3b5bdb"), depth=60)
    drill = sx.extrude(sx.circle(200, 160, 30, fill="#e8590c"), depth=120, offset_z=30)
    holed = three.subtract(block, drill)
    s.flush()
    (fx,) = effects_of(s, holed.id)
    assert (fx["id"], fx["params"]["boolean"]) == ("threeD.scene", "subtract")
    holed.set(boolean="union")
    s.flush()
    assert effects_of(s, holed.id)[0]["params"]["boolean"] == "union"
    with pytest.raises(ValueError, match="union, subtract"):
        so._params("threeD.scene", None, {"boolean": "glue"})


def test_a_solid_expands_into_its_edges_with_hidden_lines(s):
    cube = sx.extrude(sx.rect(100, 100, 80, 80, fill="#dbe4ff"), depth=80, turn=(-28, 38, 0))
    r = sx.expand_wireframes(cube, hidden="dash", color="#1d1b2a", width=1)
    s.flush()
    assert r.result["ids"] == [cube.id] and r.result["paths"] >= 2
    tree = s.ex("document.node", id=cube.id)
    assert "Hidden edges" in str(tree) and "Edges" in str(tree)
    with pytest.raises(ValueError, match="show, hide, dash"):
        sx.expand_wireframes(cube, hidden="dotted")


def test_wireframe_and_shadow_options_are_checked():
    p = so._params("threeD.revolve", None, {"render": "wireframe", "wire_edges": "outline", "wire_hidden": "dash",
                                            "shadow_position": "below", "shadow_bounds": 150, "light_softness": 40})
    assert p == {"render": "wireframe", "wireEdges": "outline", "wireHidden": "dash", "shadowPosition": "below",
                 "shadowBounds": 150, "lightSoftness": 40}
    with pytest.raises(ValueError, match="behind, below"):
        so._params("threeD.extrude", None, {"shadow_position": "under"})


def test_a_symbol_is_mapped_round_a_revolve(s):
    a = sx.rect(10, 10, 20, 20, fill="#e64980")
    s.flush()
    s.ex("select.set", ids=[a.id])
    s.ex("symbol.new", name="Mark")
    cup = sx.revolve([(0, 0), (30, 0), (30, 60), (0, 60)], x=200, y=40)
    r = cup.map_art(symbol="Mark", island="sides", scale=1.5)
    s.flush()
    assert r.result["maps"] == 1
    m = effects_of(s, cup.id)[0]["params"]["maps"][0]
    assert (m["island"], m["scale"], m["art"][0]["fill"]) == ("sides", 1.5, "#e64980")
    with pytest.raises(ValueError, match="one of the two"):
        cup.map_art()


def test_a_solid_changes_kind_in_place_keeping_its_turn(s):
    b = sx.extrude(sx.rect(40, 40, 120, 80, fill="#3b5bdb"), depth=30, turn=(-30, 20, 0), material="metal")
    b.change_kind("inflate", depth=12)
    s.flush()
    (fx,) = effects_of(s, b.id)
    assert fx["id"] == "threeD.inflate" and b.effect == "threeD.inflate"
    p = fx["params"]
    assert (p["depth"], p["rotateX"], p["material"]) == (12, -30.0, "metal")
    assert "bevel" not in p, "the extrusion's own options went"
    with pytest.raises(ValueError, match="plane, extrude"):
        b.change_kind("cube")

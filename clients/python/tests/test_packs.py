"""The package's packs: each importable, the old module names still the same modules, every name also sx.<name>."""
import importlib
import pkgutil

import splinx
from splinx import draw as sx

PACKS = ["anim", "plot", "geo", "three", "cs", "physics", "chem", "math"]
MOVED = {"anim": "anim.export", "transitions": "anim.timeline", "morph": "anim.morphs", "inset": "anim.insets",
         "axes": "plot.axes", "charts": "plot.charts", "tables": "plot.tables", "shapes": "geo.shapes",
         "boolean": "geo.booleans", "splats": "three.gaussians", "codeblock": "cs.codeblock",
         "graphs": "cs.graphs", "flows": "physics.flows"}
NAMESPACES = {"gp", "phonemes", "clips", "frames", "keys", "markers", "operators", "repeaters", "rig", "shapekeys", "space",
              "textanim", "persist"}


def test_old_module_names_are_the_moved_modules():
    for old, new in MOVED.items():
        a = importlib.import_module(f"splinx.{old}")
        b = importlib.import_module(f"splinx.{new}")
        if old == "anim":
            assert a.Anim is b.Anim and a._rect_d is b._rect_d, "the pack keeps the old module's names"
        else:
            assert a is b, old


def test_pack_attributes_never_hide_their_modules():
    for p in PACKS:
        pack = importlib.import_module(f"splinx.{p}")
        for m in pkgutil.iter_modules(pack.__path__):
            attr = getattr(pack, m.name, None)
            assert attr is None or getattr(attr, "__name__", "") == f"splinx.{p}.{m.name}", f"splinx.{p}.{m.name}"


def test_every_pack_name_is_also_on_sx():
    for p in PACKS:
        pack = importlib.import_module(f"splinx.{p}")
        # Namespaces are used qualified and stay off sx, where their short names would clash: sm.gp.solve,
        # sm.gp.mass…, and the document-motion modules splinx.anim.keys.clear, splinx.anim.markers.set…
        mods = [importlib.import_module(f"splinx.{p}.{m.name}") for m in pkgutil.iter_modules(pack.__path__)
                if m.name not in NAMESPACES]
        public = {n for m in mods for n in getattr(m, "__all__", [])}
        skip = {"MAX_PREVIEW_FRAMES", "Animation", "ValueTo", "camera_matrix", "Item", "parse_path", "path_d",
                "resample", "Morph", "partial", "Inset", "clip_polygon", "contour_lines", "boolean", "tokens", "THEME",
                "layout", "levels", "rasterize", "svg_splat", "covariances", "ellipse_path", "polar", "implicit",
                "streamlines", "ELEMENTS", "PALETTE_ELEMENTS", "CPK_ELEMENTS", "COLOR_SCHEMES", "Atom", "infer_bonds", "example", "from_smiles", "draw", "drawing", "align2d",
                "to_2d", "to_3d", "turn", "Surface", "Volume", "cube", "density", "surface", "write_cube", "AtomicOrbital", "Huckel",
                "MolecularOrbital", "huckel", "orbital", "Ligand", "read_structure",
                "CARTOON_COLORS", "ProteinItem", "cartoon_colors", "FoldItem", "NativeGhost",
                "FoldHBonds", "HBondMarks", "Marks", "BurialGlow", "WaterCloud", "hydropathy_colors", "ContactLines", "LockInGlow", "FoldClock",
                "Transition", "fold_transition", "FoldFunnel",
                "nucleus_colors", "nucleus_reveal", "nucleus_strip",
                "DCDFile", "TRRFile", "TrajectoryFile", "XTCFile", "load_topology", "open_trajectory", "write_dcd",
                "write_trr", "write_xtc", "MDAtoms", "box_vectors", "unwrap",
                "engine", "engines", "voices",  # speech's: sx.narrator(engine=...) and splinx.anim.speech.voices()
                # speech's word timing and the pronunciation module: splinx.anim.speech.words(), splinx.anim.lexicon.respell()
                "words", "onset_times", "align", "lexicon", "wpm", "GREEK", "SYMBOLS", "is_maths", "read_maths", "respell",
                # qualified names: splinx.chem.cartoon.Ribbon, splinx.anim.export.contact_sheet / parse_frames and
                # the live solids' booleans splinx.three.union / subtract / intersect (sx.union is the flat one)
                "Ribbon", "contact_sheet", "parse_frames", "subtract", "intersect"}
        missing = sorted(n for n in public - skip if not hasattr(sx, n))
        assert not missing, f"{p}: {missing}"
    assert splinx.__version__


def test_packs_load_only_when_used():
    import subprocess
    import sys
    code = ("import sys; from splinx import draw as sx; "
            "before = sorted(m for m in sys.modules if m.startswith('splinx.') and m.count('.') >= 1); "
            "sx.Transform; sx.NumberLine; "
            "after = sorted(m for m in sys.modules if m.startswith('splinx.')); print(before); print(after)")
    out = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, check=True).stdout.splitlines()
    before, after = eval(out[0]), eval(out[1])
    packs = ("splinx.anim", "splinx.plot", "splinx.geo", "splinx.three", "splinx.cs", "splinx.physics",
             "splinx.chem", "splinx.math")
    assert not [m for m in before if m.startswith(packs)], f"no pack on import: {before}"
    assert "splinx.anim.timeline" in after and "splinx.plot.axes" in after
    assert "splinx.cs" not in after and "splinx.math" not in after, "an unused pack stays unloaded"
    import splinx
    assert splinx.plot.NumberLine is sx.NumberLine

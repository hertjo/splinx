"""sx.import_scene: a glTF file as a live 3D scene, its members by name, editable and keyable."""
import pytest

from splinx import Session
from splinx import draw as sx


@pytest.fixture(autouse=True)
def engine(tmp_path):
    sx.use(Session())
    sx.OUT = str(tmp_path)
    yield tmp_path
    sx.session().close()
    sx._S = None


def _glb(tmp_path):
    """A glTF file written by Splinx itself: a metal block and a plastic one."""
    with sx.doc("src", 400, 300):
        a = sx.extrude(sx.rect(40, 40, 120, 80, fill="#3b5bdb"), depth=40, material="metal")
        b = sx.extrude(sx.rect(200, 60, 80, 80, fill="#e8590c"), depth=60)
        path = str(tmp_path / "blocks.glb")
        sx.export_3d(path, a, b)
    return path


def test_import_scene_names_members_and_edits_them(tmp_path):
    path = _glb(tmp_path)
    with sx.doc("scene", 800, 450):
        room = sx.import_scene(path, scale=200)
        assert room.scale == 200
        assert len(room.members) == 2
        first, second = room.members
        assert room.member(first.name) is first
        assert first.source != second.source, "repeated names get their own paths"
        assert room[first.name].triangles > 0
        first.set(material="glass", turn_z=30)
        first.key("turn_z", 0, 0, ease="linear")
        first.key("turn_z", 2, 90)
        first.key("z", 1, 25)
        room.key("rotate_z", 2, 40)
        with pytest.raises(KeyError):
            room.member("Nope")
        with pytest.raises(ValueError):
            first.key("colour", 1, 0)
        # a native member beside the imported ones: a label in the same scene, upright above the first
        label = sx.session().ex("text.create", x=300, y=200, text="label", size=12)["id"]
        room.add(label, z=60, face=True)
        ids = [m.id for m in room]
        again = room.refresh()
        assert [m.id for m in again] == ids, "refresh keeps the members' ids"

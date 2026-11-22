"""object.group with the ids of objects a script just drew (still queued) groups exactly those."""
from splinx import draw as sx


def test_group_takes_the_ids_of_queued_objects(tmp_path):
    with sx.doc("group-ids", 300, 200, out=str(tmp_path)):
        a = sx.rect(10, 10, 20, 20, fill="#3B5BDB", stroke=None)
        sx.session().ex("text.create", x=100, y=150, text="Hi", size=20)
        b = sx.circle(200, 50, 10, fill="#E8590C", stroke=None)
        g = sx.session().ex("object.group", ids=[a.id, b.id])["id"]
        # the rectangle (10–30) and the circle (190–210, 40–60) only, not the text below them
        assert sx.session().ex("anim.boundsAt", id=g, t=0)["center"] == [110, 35]

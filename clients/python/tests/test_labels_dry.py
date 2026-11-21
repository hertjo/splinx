"""The callout planner's dry run answers drawing calls without an engine; what it hands back must look like a drawn
object to code that tells drawn objects from points or paths (solids, connectors)."""
from splinx.anim.labels import _DryPending, _DrySession
from splinx.client import Pending
from splinx.draw import _oid


def test_dry_results_are_drawn_objects_with_distinct_ids():
    s = _DrySession()
    a, b = s.queue("shape.rectangle", x=0, y=0), s.queue("shape.ellipse", x=1, y=1)
    assert isinstance(a, Pending) and isinstance(a, _DryPending)
    assert a.done and a.id < 0 and b.id < 0 and a.id != b.id
    assert _oid(a) == a.id          # connectors and solids take the id of a handle

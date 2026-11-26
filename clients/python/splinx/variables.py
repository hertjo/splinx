"""Data-driven graphics: variables bound to objects, data sets of their values, and one file per data set.

A *variable* names what changes in a figure from one version to the next: a text's words, whether an object shows,
the file a placed image links to, or a graph's data. A *data set* gives each variable a value. Applying a data set
writes its values into the figure; :func:`batch` writes one file per data set, the way a set of per-sample or
per-condition figures is made from one design:

    title = sx.session().ex("text.create", x=20, y=40, text="Sample", size=18)["id"]
    var.bind(title, "title")                             # a text variable
    var.data_sets([{"dataset": "s1", "title": "Sample 1"}, {"dataset": "s2", "title": "Sample 2"}])
    var.batch("figs/samples", format="pdf")              # figs/samples/s1.pdf, s2.pdf

Window › Document › Variables shows the same variables and data sets in the app. The engine commands are ``variables.*``.
"""
from __future__ import annotations

import csv
import io

__all__ = ["bind", "data_sets", "apply", "batch", "listing"]


def _session():
    from .draw import session
    return session()


def _id(obj) -> int:
    return obj.id if hasattr(obj, "id") else int(obj)


def bind(obj, name: str, kind: str | None = None):
    """Make ``obj`` dynamic: a variable ``name`` bound to it (``variables.add``).

    ``kind`` is ``"text"`` (a text object's words), ``"visibility"``, ``"image"`` (a placed image's file) or
    ``"graph"`` (a graph's data); left out, it follows the object: text, image, graph, else visibility."""
    p = {"name": name, "id": _id(obj)}
    if kind is not None:
        p["kind"] = kind
    return _session().queue("variables.add", **p)


def data_sets(rows, replace: bool = False) -> dict:
    """Add data sets from ``rows`` (``variables.import``): a list of dicts (one per data set, ``{"dataset": name,
    variable: value, …}``), CSV text, or the path of a CSV, TSV or XML file.

    In CSV a column named ``dataset`` names the data sets; a header ``@name`` makes an image variable, ``#name`` a
    visibility variable and ``%name`` a graph variable. ``replace`` drops the data sets there are. Returns
    ``{variables: [names added], dataSets: count}``."""
    s = _session()
    if isinstance(rows, (list, tuple)):
        keys: list[str] = []
        for r in rows:
            keys += [k for k in r if k not in keys]
        buf = io.StringIO()
        w = csv.writer(buf, lineterminator="\n")
        w.writerow(keys)
        for r in rows:
            w.writerow(["" if r.get(k) is None else ("true" if r[k] is True else "false" if r[k] is False else r[k])
                        for k in keys])
        return s.ex("variables.import", text=buf.getvalue(), format="csv", replace=replace)
    text = str(rows)
    if "\n" in text:
        return s.ex("variables.import", text=text, format="csv", replace=replace)
    return s.ex("variables.import", path=text, replace=replace)


def apply(data_set) -> dict:
    """Show data set ``data_set`` (its index or name) in the figure (``variables.apply``)."""
    return _session().ex("variables.apply", set=data_set)


def batch(folder: str, format: str = "pdf", sets=None, name: str = "{set}", **options) -> list[str]:
    """Write one file per data set into ``folder`` (``variables.batch``) and return their paths.

    ``format`` is any export format (``"pdf"``, ``"svg"``, ``"png"``…); ``sets`` limits it to some data sets (indices
    or names); ``name`` is the file name pattern, with ``{set}`` the data set's name and ``{index}`` its number;
    further keywords are export options (``ppi=300``…). The figure is left showing what it showed before."""
    p = {"folder": folder, "format": format, "name": name, **options}
    if sets is not None:
        p["sets"] = list(sets)
    return _session().ex("variables.batch", **p)["files"]


def listing() -> dict:
    """The variables and data sets (``variables.list``): ``{variables, dataSets, current}``."""
    return _session().ex("variables.list")

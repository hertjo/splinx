"""Molecules by name, PubChem CID or SMILES, from bundled examples, a disk cache or PubChem, and from files.

This module is where a molecule usually starts: :func:`molecule` takes a common name, a PubChem compound ID, a
SMILES string or a file path and returns a :class:`~splinx.chem.Molecule` ready to draw. Names are resolved
against the bundled examples first, then the disk cache, then PubChem's public REST service, which supplies 3D
conformers without a key. Files may be XYZ, SDF / MOL or PDB.
"""
from __future__ import annotations

import hashlib
import os
import re
import urllib.error
import urllib.parse
import urllib.request
import warnings

import numpy as np

from .. import storage
from .bundled import ALIASES, MOLS, MOLS2D
from .structures import Molecule, read_pdb, read_sdf, read_xyz

__all__ = ["example", "from_smiles", "molecule"]

PUBCHEM = "https://pubchem.ncbi.nlm.nih.gov/rest/pug/compound"
TIMEOUT = 15.0


def cache_dir() -> str:
    """Where fetched molecules are kept: ``$SPLINX_CHEM_CACHE``, default ``chem`` in the cache folder
    (:mod:`splinx.storage`: ``~/Library/Caches/Splinx`` on macOS, ``%LOCALAPPDATA%\\Splinx\\cache`` on Windows,
    ``~/.cache/splinx`` on Linux)."""
    return storage.cache_dir(storage.CHEM)


def _bundled(name: str) -> str | None:
    key = name.strip().lower()
    key = ALIASES.get(key, key)
    return key if key in MOLS else None


def example(name: str) -> Molecule:
    """A molecule bundled with the pack, available without a network connection.

    The bundled molecules are PubChem 3D conformers with bond orders and charges: ``"water"``, ``"benzene"``,
    ``"caffeine"`` and the molecules of the bundled reactions (``"hydroxide"``, ``"bromomethane"``, ``"methanol"``,
    ``"bromide"``, ``"butadiene"``, ``"ethylene"``, ``"cyclohexene"``, ``"acetic acid"``, ``"ethanol"``,
    ``"ethyl acetate"``, ``"acetate"``)."""
    key = _bundled(name)
    if key is None:
        raise KeyError(f"no bundled molecule {name!r} (have: {', '.join(MOLS)})")
    m = _with_2d(read_sdf(MOLS[key]), read_sdf(MOLS2D[key]))
    m.name = key
    return m


def _with_2d(m, flat):
    """The molecule ``m`` with the 2D depiction of the same compound, when its atoms match."""
    flat = flat[0] if isinstance(flat, list) else flat
    if flat is not None and flat.elements == m.elements:
        m.coords2d = flat.coords[:, :2].copy()
        st = flat.stereo
        if st.any():  # the depiction's wedges, onto the conformer's bond list (narrow end kept)
            index = {(a, b): k for k, (a, b) in enumerate(m.bonds.tolist())}
            out = np.zeros(len(m.bonds), int)
            for (a, b), f in zip(flat.bonds.tolist(), st.tolist()):
                if f and (a, b) in index:
                    out[index[(a, b)]] = f
                elif f and (b, a) in index:
                    out[index[(b, a)]] = -f
            m.stereo = out if out.any() else None
    return m


def _read_file(path: str):
    ext = os.path.splitext(path)[1].lower()
    if ext == ".xyz":
        return read_xyz(path)
    if ext == ".pdb":
        return read_pdb(path)
    if ext in (".sdf", ".mol", ".sd"):
        return read_sdf(path)
    raise ValueError(f"don't know how to read {path!r}: expected .xyz, .sdf / .mol or .pdb")


def _get(url: str, data: bytes | None = None) -> str | None:
    """The response text, None when PubChem has no such compound (404); raises ConnectionError when offline."""
    req = urllib.request.Request(url, data=data, headers={"User-Agent": "splinx-chem"})
    try:
        with urllib.request.urlopen(req, timeout=TIMEOUT) as r:
            return r.read().decode("utf-8")
    except urllib.error.HTTPError as e:
        if e.code in (400, 404):
            return None
        raise ConnectionError(f"PubChem answered {e.code} {e.reason}") from None
    except (urllib.error.URLError, TimeoutError, OSError) as e:
        raise ConnectionError(str(getattr(e, "reason", e))) from None


def _url(what: str, query: str) -> tuple:
    if what == "smiles":
        return f"{PUBCHEM}/smiles/SDF", urllib.parse.urlencode({"smiles": query}).encode()
    return f"{PUBCHEM}/{what}/{urllib.parse.quote(query, safe='')}/SDF", None


def _fetch(what: str, query: str, label: str) -> tuple:
    """SDF texts of a compound from PubChem: (the 3D conformer, else the 2D structure with a warning; the 2D
    depiction)."""
    url, body = _url(what, query)
    text = _get(url + "?record_type=3d", body)
    flat = _get(url + "?record_type=2d", body)
    if text is None and flat is not None:
        warnings.warn(f"PubChem has no 3D conformer for {label}; using its flat 2D structure", stacklevel=3)
        text = flat
    return text, flat


def molecule(name: str | None = None, *, cid: int | None = None, smiles: str | None = None,
             refresh: bool = False) -> Molecule:
    """Any molecule, by name, PubChem CID, SMILES or file.

    For example ``molecule("caffeine")``, ``molecule("aspirin")``, ``molecule(cid=2244)``,
    ``molecule(smiles="CC(=O)Oc1ccccc1C(=O)O")``, or a file (``"ligand.sdf"``, ``.mol``, ``.xyz``, ``.pdb``).

    Names are looked up in the bundled examples, then the cache (``cache_dir()``), then PubChem (a 3D conformer with
    bond orders, or a 2D structure with a warning when there is none), and the result is kept in the cache.
    ``refresh`` fetches again. Offline and not cached, a SMILES is embedded in 3D locally when RDKit is installed."""
    if sum(v is not None for v in (name, cid, smiles)) != 1:
        raise TypeError("give one of: a name (or file path), cid=… or smiles=…")
    if name is not None and os.path.isfile(name):
        return _read_file(name)
    if name is not None and _bundled(name) and not refresh:
        return example(name)
    if cid is not None:
        what, query, label, key = "cid", str(int(cid)), f"CID {int(cid)}", f"cid-{int(cid)}"
    elif smiles is not None:
        what, query, label = "smiles", smiles.strip(), f"SMILES {smiles.strip()!r}"
        key = "smiles-" + hashlib.sha1(query.encode()).hexdigest()[:16]
    else:
        what, query, label = "name", name.strip(), repr(name.strip())
        key = "name-" + re.sub(r"[^a-z0-9]+", "-", query.lower()).strip("-")
    path = os.path.join(cache_dir(), key + ".sdf")
    path2 = os.path.join(cache_dir(), key + "-2d.sdf")
    if os.path.exists(path) and not refresh:
        if not os.path.exists(path2):  # cached before 2D depictions were kept: add it when online
            try:
                url, body = _url(what, query)
                flat = _get(url + "?record_type=2d", body)
            except ConnectionError:
                flat = None
            if flat is not None:
                with open(path2 + ".part", "w", encoding="utf-8") as f:
                    f.write(flat)
                os.replace(path2 + ".part", path2)
        storage.touch(path)  # recently used, for the size cap
        return _named(read_sdf(path), name, path2)
    try:
        text, flat = _fetch(what, query, label)
    except ConnectionError as e:
        if smiles is not None:
            try:
                return from_smiles(smiles)
            except ImportError:
                pass
        raise ConnectionError(f"couldn't reach PubChem for {label} ({e}) and it isn't cached in {cache_dir()}; "
                              "connect once to cache it, or read a file with chem.molecule('file.sdf')") from None
    if text is None:
        raise LookupError(f"PubChem has no compound for {label}")
    os.makedirs(cache_dir(), exist_ok=True)
    for p, t in ((path2, flat), (path, text)):  # the 3D file last: its presence means both are cached
        if t is not None:
            with open(p + ".part", "w", encoding="utf-8") as f:
                f.write(t)
            os.replace(p + ".part", p)
    storage.note_write(cache_dir(), storage.cap(storage.CHEM))
    return _named(read_sdf(text), name, path2)


def _named(m, name, path2=None):
    m = m[0] if isinstance(m, list) else m
    if name:
        m.name = name
    if path2 and m.coords2d is None and os.path.exists(path2):
        _with_2d(m, read_sdf(path2))
    return m


def from_smiles(smiles: str, seed: int = 7) -> Molecule:
    """Embed a SMILES string in 3D locally with RDKit, adding hydrogens and relaxing it with a force field.

    Needs ``pip install rdkit``; :func:`molecule` with ``smiles=`` asks PubChem instead and needs nothing."""
    try:
        from rdkit import Chem
        from rdkit.Chem import AllChem
    except ImportError:
        raise ImportError("from_smiles needs RDKit: pip install rdkit (or use chem.molecule(smiles=…), which asks "
                          "PubChem)") from None
    m = Chem.MolFromSmiles(smiles)
    if m is None:
        raise ValueError(f"RDKit can't parse the SMILES {smiles!r}")
    m = Chem.AddHs(m)
    if AllChem.EmbedMolecule(m, randomSeed=seed) != 0:
        raise ValueError(f"RDKit couldn't embed {smiles!r} in 3D")
    AllChem.MMFFOptimizeMolecule(m)
    return read_sdf(Chem.MolToMolBlock(m))

r"""Protein structures from the Protein Data Bank or from files, with chains, ligands, secondary structure and selections.

This module reads a macromolecular structure (by its PDB ID from RCSB, as mmCIF, else PDB, cached on disk; or from
a file) in pure numpy: chains, residues, atoms, ligands and waters, and the secondary structure. A reader uses it to
pick out parts of a structure with a small selection language and to draw the protein as a cartoon; the cartoon
itself lives in ``cartoon``, folding and simulations in ``folding``, ``dynamics`` and ``foldview``::

    p = chem.protein("1UBQ")                   # RCSB once, then the cache; or chem.protein("model.cif" | ".pdb")
    p.chains, len(p), p.sequence()             # ['A'], 76 residues, {'A': 'MQIFVKTLTGK…'}
    p.ss                                       # one letter per residue: H helix, G 3-10 helix, E strand, C coil
    p.ligands                                  # [Ligand('MK1', 'B', 902, 45 atoms)] (waters left out)
    p.select("chain A and resi 10-20")         # atom indices
    p.select("byres (protein and within 4.5 of ligand)")   # the binding pocket's residues

The first model is read (``model=2``: another), and of atoms with alternate locations the first.

Secondary structure comes from the file (mmCIF ``_struct_conf`` / ``_struct_sheet_range``, PDB ``HELIX`` /
``SHEET``) when it has any, else it is assigned here from the backbone's hydrogen bonds as DSSP does (Kabsch and
Sander 1983): the electrostatic $\mathrm{N{-}H \cdots O{=}C}$ energy with hydrogens placed along the bisector and
$E < -0.5$ kcal/mol; $\alpha$ helices from two consecutive $i \to i + 4$ turns, $3_{10}$ helices from
$i \to i + 3$, strands from bridge ladders. DSSP's $\pi$ helices, turns, bends and bulge rules are left out, so the
assignment can differ from DSSP by a residue at the ends of elements. ``p.assign_ss()`` assigns it anyway
(``p.ss_source`` says which).

Selections (atom indices, sorted): ``chain A`` / ``chain A+B``, ``resi 10-20`` / ``resi 5+8+10-12``, ``resn
HIS+LYS``, ``name CA``, ``element N``, ``protein``, ``ligand``, ``water``, ``nucleic``, ``backbone``,
``sidechain``, ``helix`` / ``strand`` / ``coil``, ``all``, ``within 4.5 of <sel>``, ``byres <sel>``, combined with
``and``, ``or``, ``not`` and parentheses."""
from __future__ import annotations

import gzip
import os
import re
import urllib.error
import urllib.request
from typing import NamedTuple

import numpy as np

from .. import storage
from ..anim.timeline import Animation
from .structures import Molecule, _symbol, infer_bonds

__all__ = ["Ligand", "Protein", "protein", "read_structure"]

RCSB = "https://files.rcsb.org/download"
TIMEOUT = 20.0
WATERS = {"HOH", "WAT", "DOD", "H2O", "SOL", "TIP", "TIP3", "TIP4", "TIP5", "TP3", "T3P", "T4P", "SPC"}
NUCLEIC = {"A", "C", "G", "U", "I", "T", "DA", "DC", "DG", "DT", "DU", "DI"}  # nucleotides: not ligands
# crystallisation additives and buffer molecules: ligands, but not drawn unless asked for
ADDITIVES = {"SO4", "PO4", "GOL", "EDO", "PEG", "PG4", "PGE", "1PE", "P6G", "ACT", "ACY", "FMT", "DMS", "BME", "MPD",
             "TRS", "EPE", "MES", "IMD", "NO3", "SCN", "CIT", "TAR", "CL", "NA", "K", "IOD", "BR", "NH4", "MLI",
             "HEZ", "PE4", "CAC", "BU3",
             "NA+", "CL-", "K+", "SOD", "CLA", "POT", "Na+", "Cl-"}  # (the last: ions as simulations name them)
ONE = {"ALA": "A", "ARG": "R", "ASN": "N", "ASP": "D", "CYS": "C", "GLN": "Q", "GLU": "E", "GLY": "G", "HIS": "H",
       "ILE": "I", "LEU": "L", "LYS": "K", "MET": "M", "PHE": "F", "PRO": "P", "SER": "S", "THR": "T", "TRP": "W",
       "TYR": "Y", "VAL": "V", "SEC": "U", "PYL": "O", "MSE": "M", "HYP": "P", "SEP": "S", "TPO": "T", "PTR": "Y",
       "CSO": "C", "MLY": "K", "HID": "H", "HIE": "H", "HIP": "H", "CYX": "C"}
# Kyte and Doolittle (1982) hydropathy per residue: positive hydrophobic, negative polar (unknown residues: 0)
KYTE_DOOLITTLE = {"ILE": 4.5, "VAL": 4.2, "LEU": 3.8, "PHE": 2.8, "CYS": 2.5, "MET": 1.9, "ALA": 1.8, "GLY": -0.4,
                  "THR": -0.7, "SER": -0.8, "TRP": -0.9, "TYR": -1.3, "PRO": -1.6, "HIS": -3.2, "GLU": -3.5,
                  "GLN": -3.5, "ASP": -3.5, "ASN": -3.5, "LYS": -3.9, "ARG": -4.5, "MSE": 1.9}
BACKBONE = {"N", "CA", "C", "O", "OXT", "H", "HA", "H1", "H2", "H3"}
# main-chain atoms other than Cα, with the names simulations give C-terminal oxygens (a side chain is the rest)
MAIN_CHAIN = ["N", "C", "O", "OXT", "OT1", "OT2", "OC1", "OC2"]


# ---------------------------------------------------------------- reading mmCIF
_TOKEN = re.compile(r"""'(?:[^']|'(?=\S))*'(?=\s|$)|"(?:[^"]|"(?=\S))*"(?=\s|$)|\S+""")


def _tokens(line: str) -> list:
    if "'" not in line and '"' not in line:
        return line.split()
    return [t[1:-1] if t[:1] in "'\"" and len(t) > 1 and t[-1] == t[0] else t for t in _TOKEN.findall(line)]


def _cif(text: str, want=("atom_site", "struct_conf", "struct_sheet_range", "struct", "entry")) -> dict:
    """The categories ``want`` of the first data block: {category: {item: [values]}} (loops and key-value pairs)."""
    lines = text.splitlines()
    out: dict = {}
    i, n = 0, len(lines)

    def text_field(k):  # a ';'-delimited field starting at line k: (value, next line)
        buf = [lines[k][1:]]
        k += 1
        while k < n and not lines[k].startswith(";"):
            buf.append(lines[k])
            k += 1
        return "\n".join(buf).strip(), k + 1

    while i < n:
        ln = lines[i]
        if not ln or ln[0] == "#":
            i += 1
        elif ln.startswith("data_"):
            if out:
                break
            i += 1
        elif ln.startswith("loop_"):
            i += 1
            heads = []
            while i < n and lines[i].startswith("_"):
                heads.append(lines[i].split()[0])
                i += 1
            cat = heads[0][1:].split(".")[0] if heads else ""
            keep = cat in want
            vals: list = []
            while i < n:
                ln = lines[i]
                if ln.startswith(("_", "loop_", "data_", "#")):
                    break
                if ln.startswith(";"):
                    v, i = text_field(i)
                    if keep:
                        vals.append(v)
                    continue
                if keep:
                    vals.extend(_tokens(ln))
                i += 1
            if keep and heads:
                k = len(heads)
                rows = len(vals) // k
                out[cat] = {h.split(".", 1)[1]: vals[j:rows * k:k] for j, h in enumerate(heads)}
        elif ln.startswith("_"):
            parts = ln.split(None, 1)
            key = parts[0]
            cat, _, item = key[1:].partition(".")
            if len(parts) > 1:
                t = _tokens(parts[1])
                v = t[0] if t else ""
                i += 1
            else:
                i += 1
                if i < n and lines[i].startswith(";"):
                    v, i = text_field(i)
                else:
                    t = _tokens(lines[i]) if i < n else []
                    v = t[0] if t else ""
                    i += 1
            if cat in want:
                out.setdefault(cat, {})[item] = [v]
        else:
            i += 1
    return out


def _col(table: dict, *names, default="?"):
    for nm in names:
        if nm in table:
            return table[nm]
    n = len(next(iter(table.values()))) if table else 0
    return [default] * n


def _read_cif(text: str, model: int):
    cats = _cif(text)
    a = cats.get("atom_site")
    if not a:
        raise ValueError("no _atom_site records found in the mmCIF")
    mod = np.array(_col(a, "pdbx_PDB_model_num", default="1"))
    mods = [m for m in dict.fromkeys(mod.tolist())]
    want = str(model) if str(model) in mods else (mods[model - 1] if 0 < model <= len(mods) else None)
    if want is None:
        raise ValueError(f"no model {model} (the file has {len(mods)})")
    sel = np.flatnonzero(mod == want)

    def col(*names, default="?"):
        return np.array(_col(a, *names, default=default))[sel]

    atoms = dict(
        het=col("group_PDB") == "HETATM",
        name=col("auth_atom_id", "label_atom_id"),
        alt=col("label_alt_id", default="."),
        resn=col("auth_comp_id", "label_comp_id"),
        chain=col("auth_asym_id", "label_asym_id"),
        resi=col("auth_seq_id", "label_seq_id"),
        icode=col("pdbx_PDB_ins_code", default="?"),
        element=col("type_symbol", default=""),
        xyz=np.c_[col("Cartn_x").astype(float), col("Cartn_y").astype(float), col("Cartn_z").astype(float)],
        b=_floats(col("B_iso_or_equiv", default="0")),
        occ=_floats(col("occupancy", default="1")),
    )
    ss = []
    sc = cats.get("struct_conf")
    if sc:
        kinds = _col(sc, "conf_type_id")
        cls = _col(sc, "pdbx_PDB_helix_class", default="1")
        for j, kind in enumerate(kinds):
            if not kind.upper().startswith("HELX"):
                continue
            code = "G" if cls[j] == "5" else "H"
            ss.append((code, _col(sc, "beg_auth_asym_id", "beg_label_asym_id")[j],
                       _col(sc, "beg_auth_seq_id", "beg_label_seq_id")[j], _ic(_col(sc, "pdbx_beg_PDB_ins_code")[j]),
                       _col(sc, "end_auth_asym_id", "end_label_asym_id")[j],
                       _col(sc, "end_auth_seq_id", "end_label_seq_id")[j], _ic(_col(sc, "pdbx_end_PDB_ins_code")[j])))
    sh = cats.get("struct_sheet_range")
    if sh:
        for j in range(len(next(iter(sh.values())))):
            ss.append(("E", _col(sh, "beg_auth_asym_id", "beg_label_asym_id")[j],
                       _col(sh, "beg_auth_seq_id", "beg_label_seq_id")[j], _ic(_col(sh, "pdbx_beg_PDB_ins_code")[j]),
                       _col(sh, "end_auth_asym_id", "end_label_asym_id")[j],
                       _col(sh, "end_auth_seq_id", "end_label_seq_id")[j], _ic(_col(sh, "pdbx_end_PDB_ins_code")[j])))
    title = (cats.get("struct", {}).get("title") or [""])[0]
    ident = (cats.get("entry", {}).get("id") or [""])[0]
    return atoms, ss, dict(title=title if title not in ("?", ".") else "", id=ident)


def _ic(v: str) -> str:
    return "" if v in ("?", ".") else v


def _floats(v) -> np.ndarray:
    out = np.zeros(len(v))
    for k, s in enumerate(v.tolist()):
        try:
            out[k] = float(s)
        except ValueError:
            pass
    return out


# ---------------------------------------------------------------- reading PDB
def _read_pdb(text: str, model: int):
    rows, ss, title, ident = [], [], [], ""
    m, seen_model = 0, False
    for ln in text.splitlines():
        rec = ln[:6]
        if rec == "MODEL ":
            m += 1
            seen_model = True
        elif rec in ("ATOM  ", "HETATM"):
            if (seen_model and m != model) or (not seen_model and model != 1):
                continue
            rows.append(ln)
        elif rec == "ENDMDL" and m >= model:
            break
        elif rec == "HELIX ":
            cls = ln[38:40].strip() or "1"
            ss.append(("G" if cls == "5" else "H", ln[19:20].strip(), ln[21:25].strip(), ln[25:26].strip(),
                       ln[31:32].strip(), ln[33:37].strip(), ln[37:38].strip()))
        elif rec == "SHEET ":
            ss.append(("E", ln[21:22].strip(), ln[22:26].strip(), ln[26:27].strip(), ln[32:33].strip(),
                       ln[33:37].strip(), ln[37:38].strip()))
        elif rec == "TITLE ":
            title.append(ln[10:80].strip())
        elif rec == "HEADER":
            ident = ln[62:66].strip()
    if not rows:
        raise ValueError(f"no ATOM / HETATM records found (model {model})")

    def cut(a, b):
        return np.array([r[a:b].strip() for r in rows])

    atoms = dict(
        het=np.array([r[:6] == "HETATM" for r in rows]),
        name=cut(12, 16), alt=cut(16, 17), resn=cut(17, 20), chain=cut(21, 22), resi=cut(22, 26), icode=cut(26, 27),
        element=cut(76, 78),
        xyz=np.array([[float(r[30:38]), float(r[38:46]), float(r[46:54])] for r in rows]),
        b=_floats(cut(60, 66)), occ=_floats(cut(54, 60)),
    )
    return atoms, ss, dict(title=" ".join(title), id=ident)


def _read_gro(text: str):
    """A GROMACS .gro file (nm, fixed columns; the decimals' spacing gives the field width): no chains, no
    elements (from the atom names), the title as the title."""
    lines = text.splitlines()
    try:
        n = int(lines[1].split()[0])
    except (IndexError, ValueError):
        raise ValueError("GRO: the second line must hold the atom count") from None
    rows = lines[2:2 + n]
    if len(rows) < n:
        raise ValueError(f"GRO: {n} atoms announced, the file holds {len(rows)}")
    if not n:
        raise ValueError("GRO: no atoms")
    r0 = rows[0]
    d1 = r0.find(".", 20)
    w = (r0.find(".", d1 + 1) - d1) if d1 >= 0 else 8
    if w <= 0:
        w = 8

    def cut(a, b):
        return np.array([r[a:b].strip() for r in rows])

    try:
        xyz = np.array([[float(r[20 + k * w:20 + (k + 1) * w]) for k in range(3)] for r in rows]) * 10.0
    except ValueError:
        raise ValueError("GRO: unreadable coordinates (expected fixed columns from column 21)") from None
    resn = cut(5, 10)
    atoms = dict(
        het=np.array([rn not in ONE and rn not in WATERS for rn in resn.tolist()]),
        name=cut(10, 15), alt=np.array([""] * n), resn=resn, chain=np.array([""] * n), resi=cut(0, 5),
        icode=np.array([""] * n), element=np.array([""] * n), xyz=xyz, b=np.zeros(n), occ=np.ones(n),
    )
    info = dict(title=lines[0].strip(), id="")
    if len(lines) > 2 + n:
        try:
            v = [float(t) * 10.0 for t in lines[2 + n].split()]
            if len(v) in (3, 9) and any(v):
                B = np.diag(v[:3])
                if len(v) == 9:  # v1(x) v2(y) v3(z) v1(y) v1(z) v2(x) v2(z) v3(x) v3(y)
                    B[0, 1], B[0, 2], B[1, 0], B[1, 2], B[2, 0], B[2, 1] = v[3], v[4], v[5], v[6], v[7], v[8]
                info["box"] = B
        except ValueError:
            pass
    return atoms, [], info


def _is_gro(text: str) -> bool:
    lines = text[:4000].splitlines()
    if len(lines) < 3 or not lines[1].strip().isdigit():
        return False
    r = lines[2]
    return len(r) >= 44 and r[:5].strip().lstrip("-").isdigit() and r.count(".") >= 3


def read_structure(source, model: int = 1):
    """Read the atoms, secondary-structure records and file information of an mmCIF, PDB or GRO file.

    Takes a path, the file's text, or a gzipped file, and returns ``(atoms, secondary-structure records, info)``."""
    text = source
    if isinstance(source, bytes):
        text = (gzip.decompress(source) if source[:2] == b"\x1f\x8b" else source).decode("utf-8", "replace")
    elif "\n" not in source and os.path.exists(os.path.expanduser(source)):
        with open(os.path.expanduser(source), "rb") as fh:
            raw = fh.read()
        text = (gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw).decode("utf-8", "replace")
    head = text.lstrip()[:5000]
    if _is_gro(text):
        return _read_gro(text)
    if head.startswith("data_") or "\n_atom_site." in text[:200000] or "loop_" in head:
        return _read_cif(text, model)
    return _read_pdb(text, model)


# ---------------------------------------------------------------- the protein
class Ligand(NamedTuple):
    """A hetero group that is neither a polymer residue nor water.

    Fields: ``name`` (residue name), ``chain``, ``number``, ``atoms`` (indices into the protein's atoms) and
    ``molecule`` (its atoms, bonds by distance)."""

    name: str
    chain: str
    number: int
    atoms: np.ndarray
    molecule: Molecule

    def __repr__(self):
        return f"Ligand({self.name!r}, {self.chain!r}, {self.number}, {len(self.atoms)} atoms)"


class Protein:
    r"""A macromolecular structure with its atoms, polymer residues, secondary structure and ligands (see the module).

    Atoms: ``elements``, ``coords`` ($n \times 3$, in Å), ``names``, ``resn``, ``chain`` and ``resi`` per atom
    (author numbering), ``hetero``, ``bfactor``.

    Polymer residues (the chain's amino acids, in order): ``len(p)``, ``res_chain``, ``res_num``, ``res_icode``,
    ``res_name``, ``res_atoms`` (slices into the atoms), ``ca`` ($n_\mathrm{res} \times 3$) and ``ss`` (one letter
    each: H, G, E or C), ``segments`` (residue ranges without a break).

    Also ``ligands`` [:class:`Ligand`] (``ADDITIVES`` such as sulfate or glycerol among them, not drawn unless asked
    for), ``waters`` and ``nucleic`` (atom indices: DNA / RNA is read, not drawn as a cartoon), ``title``, ``id``."""

    def __init__(self, atoms: dict, ss_records=(), info=None, name: str = ""):
        info = info or {}
        keep = _first_altloc(atoms)
        A = {k: v[keep] for k, v in atoms.items()}
        el = [(_symbol(e) if e and e not in ("?", ".") else _symbol(_element_of(nm, rn)))
              for e, nm, rn in zip(A["element"].tolist(), A["name"].tolist(), A["resn"].tolist())]
        self.elements = el
        self.coords = np.ascontiguousarray(A["xyz"], float)
        self.names, self.resn, self.chain = A["name"].astype(str), A["resn"].astype(str), A["chain"].astype(str)
        self.icode = np.array([_ic(c) for c in A["icode"].tolist()])
        self.resi = np.array([int(r) if r.lstrip("-").isdigit() else 0 for r in A["resi"].tolist()], int)
        self.hetero, self.bfactor = A["het"].astype(bool), A["b"]
        self.title, self.id, self.name = info.get("title", ""), info.get("id", ""), name or info.get("id", "")
        self._cache: dict = {}
        self._residues()
        self.ss_source = "none"
        self.ss = np.array(["C"] * len(self.res_name))
        if ss_records:
            self._apply_ss(ss_records)
        if self.ss_source == "none" and len(self.res_name):
            self.assign_ss()
        self._mol = None

    # -------------------------------------------------------- residues, chains, ligands
    def _residues(self):
        n = len(self.coords)
        key = np.char.add(np.char.add(self.chain, "|"), np.char.add(self.resi.astype(str), self.icode))
        brk = np.r_[True, key[1:] != key[:-1]] if n else np.zeros(0, bool)
        starts = np.flatnonzero(brk)
        ends = np.r_[starts[1:], n]
        names = self.names
        rows = []
        for s, e in zip(starts.tolist(), ends.tolist()):
            nm = set(names[s:e].tolist())
            rows.append((s, e, "CA" in nm and "N" in nm and "C" in nm, self.resn[s]))
        poly = [r for r in rows if r[2]]
        # a hetero residue with a backbone (e.g. MSE) belongs to the chain only when it is linked to it
        idx = {}
        for k, (s, e, _, _) in enumerate(poly):
            for nm in ("N", "CA", "C", "O"):
                w = np.flatnonzero(names[s:e] == nm)
                idx.setdefault(nm, []).append(s + w[0] if len(w) else -1)
        keep = []
        for k, (s, e, _, rn) in enumerate(poly):
            if rn in ONE or not self.hetero[s]:
                keep.append(k)
                continue
            linked = False
            for j in (k - 1, k + 1):
                if 0 <= j < len(poly) and self.chain[poly[j][0]] == self.chain[s]:
                    c_, n_ = (idx["C"][j], idx["N"][k]) if j < k else (idx["C"][k], idx["N"][j])
                    if min(c_, n_) >= 0 and np.linalg.norm(self.coords[c_] - self.coords[n_]) < 2.0:
                        linked = True
            if linked:
                keep.append(k)
        poly = [poly[k] for k in keep]
        for nm in idx:
            idx[nm] = np.array([idx[nm][k] for k in keep], int)
        self.res_atoms = [slice(s, e) for s, e, _, _ in poly]
        first = np.array([s for s, _, _, _ in poly], int)
        self.res_chain = self.chain[first] if len(first) else np.zeros(0, str)
        self.res_num = self.resi[first] if len(first) else np.zeros(0, int)
        self.res_icode = self.icode[first] if len(first) else np.zeros(0, str)
        self.res_name = self.resn[first] if len(first) else np.zeros(0, str)
        self._bb = {nm: idx.get(nm, np.zeros(0, int)) for nm in ("N", "CA", "C", "O")}
        self.ca = self.coords[self._bb["CA"]] if len(first) else np.zeros((0, 3))
        # chain segments: a new one at every chain change and every break in the backbone (C–N > 2 Å)
        R = len(first)
        cut = np.ones(R, bool)
        if R > 1:
            same = self.res_chain[1:] == self.res_chain[:-1]
            Cc, Nn = self._bb["C"][:-1], self._bb["N"][1:]
            d = np.linalg.norm(self.coords[Cc] - self.coords[Nn], axis=1)
            cut[1:] = ~same | (d > 2.0)
        s = np.flatnonzero(cut)
        self.segments = [(int(a), int(b)) for a, b in zip(s, np.r_[s[1:], R])]
        # every atom's polymer residue (−1: none)
        self.atom_res = np.full(n, -1, int)
        for k, sl in enumerate(self.res_atoms):
            self.atom_res[sl] = k
        # ligands and waters: the remaining residues
        ligs, wat, nuc = [], [], []
        for s, e, _, rn in rows:
            if self.atom_res[s] >= 0:
                continue
            if rn in WATERS:
                wat.extend(range(s, e))
            elif rn in NUCLEIC and not self.hetero[s]:
                nuc.extend(range(s, e))
            elif self.hetero[s] or rn not in ONE:
                at = np.arange(s, e)
                els = [self.elements[i] for i in at]
                P = self.coords[at]
                mol = Molecule(els, P, infer_bonds(els, P) if len(at) > 1 else np.zeros((0, 2), int), name=rn)
                ligs.append(Ligand(str(rn), str(self.chain[s]), int(self.resi[s]), at, mol))
        self.ligands, self.waters, self.nucleic = ligs, np.array(wat, int), np.array(nuc, int)
        self.chains = list(dict.fromkeys(self.res_chain.tolist() + [lg.chain for lg in ligs]))

    def __len__(self):
        return len(self.res_name)

    def __repr__(self):
        lig = f", ligands {[lg.name for lg in self.ligands]}" if self.ligands else ""
        return (f"Protein({self.name or 'structure'!r}, chains {self.chains}, {len(self)} residues, "
                f"{len(self.coords)} atoms{lig})")

    def sequence(self) -> dict:
        """{chain: one-letter sequence} of the polymer residues (X: unknown)."""
        out: dict = {}
        for c, r in zip(self.res_chain.tolist(), self.res_name.tolist()):
            out[c] = out.get(c, "") + ONE.get(r, "X")
        return out

    def residue(self, chain: str, number: int, icode: str = "") -> int:
        """The index of a polymer residue by chain and author number ($-1$: none)."""
        w = np.flatnonzero((self.res_chain == chain) & (self.res_num == int(number)) & (self.res_icode == icode))
        return int(w[0]) if len(w) else -1

    def label(self, k: int) -> str:
        """A residue's usual name: ``"Lys48"`` (``"A:Lys48"`` when there are several chains)."""
        rn = str(self.res_name[k])
        s = f"{rn[:1]}{rn[1:].lower()}{self.res_num[k]}{self.res_icode[k]}"
        return f"{self.res_chain[k]}:{s}" if len(set(self.res_chain.tolist())) > 1 else s

    @property
    def molecule(self) -> Molecule:
        """Every atom (waters too) as one Molecule (bonds inferred from distances when first used)."""
        if self._mol is None:
            self._mol = Molecule(self.elements, self.coords, name=self.name)
        return self._mol

    def atoms_molecule(self, atoms) -> Molecule:
        """The atoms ``atoms`` (indices, e.g. :meth:`select`'s) as a Molecule, bonds by distance."""
        at = np.asarray(atoms, int).reshape(-1)
        els = [self.elements[i] for i in at]
        P = self.coords[at]
        return Molecule(els, P, infer_bonds(els, P) if len(at) > 1 else np.zeros((0, 2), int), name=self.name)

    # -------------------------------------------------------- secondary structure
    def _apply_ss(self, records):
        order = {}
        for k, (c, r, i) in enumerate(zip(self.res_chain.tolist(), self.res_num.tolist(), self.res_icode.tolist())):
            order[(c, r, i)] = k
        ss = np.array(["C"] * len(self))
        hit = False
        for code, c0, r0, i0, c1, r1, i1 in records:
            try:
                a, b = order.get((c0, int(r0), i0)), order.get((c1, int(r1), i1))
            except ValueError:
                continue
            if a is None or b is None or b < a:
                continue
            for k in range(a, b + 1):
                if code == "E" or ss[k] == "C" or (code == "H" and ss[k] == "G"):
                    ss[k] = code
            hit = True
        if hit:
            self.ss, self.ss_source = ss, "file"

    def assign_ss(self) -> np.ndarray:
        """Assign the secondary structure from the backbone's hydrogen bonds (see the module), replacing the file's;
        returns ``p.ss``."""
        self.ss = _dssp(self.coords, self._bb, self.segments)
        self.ss_source = "computed"
        self._cache.clear()
        return self.ss

    def hydropathy(self) -> np.ndarray:
        """The Kyte–Doolittle hydropathy of each residue ($-4.5$ arginine … $+4.5$ isoleucine; :data:`KYTE_DOOLITTLE`;
        unknown residues 0)."""
        return np.array([KYTE_DOOLITTLE.get(str(r).upper(), 0.0) for r in self.res_name.tolist()], float)

    def elements_ss(self) -> list:
        """The secondary-structure elements: [(code, first residue, last residue)] (H, G, E; coil left out)."""
        out = []
        for a, b in self.segments:
            k = a
            while k < b:
                j = k
                while j + 1 < b and self.ss[j + 1] == self.ss[k]:
                    j += 1
                if self.ss[k] != "C":
                    out.append((str(self.ss[k]), k, j))
                k = j + 1
        return out

    # -------------------------------------------------------- selections
    def select(self, query: str = "all") -> np.ndarray:
        """Atom indices (sorted) matching ``query`` (see the module): ``"chain A and resi 10-20"``,
        ``"resn HIS"``, ``"ligand"``, ``"byres (protein and within 4.5 of ligand)"``."""
        return np.flatnonzero(_Query(self, query).parse())

    def residues_of(self, atoms) -> np.ndarray:
        """The polymer residues (indices, sorted) that the atoms ``atoms`` (or a query) belong to."""
        at = self.select(atoms) if isinstance(atoms, str) else np.asarray(atoms, int).reshape(-1)
        r = self.atom_res[at]
        return np.unique(r[r >= 0])

    def pocket(self, ligand=0, cutoff: float = 4.5) -> np.ndarray:
        """The polymer residues with an atom within ``cutoff`` Å of a ligand (an index into :attr:`ligands`, a
        :class:`Ligand` or atom indices)."""
        at = self._ligand_atoms(ligand)
        near = _within(self.coords, self.coords[at], cutoff)
        near[at] = False
        return self.residues_of(np.flatnonzero(near & (self.atom_res >= 0)))

    def _ligand_atoms(self, ligand) -> np.ndarray:
        if isinstance(ligand, Ligand):
            return ligand.atoms
        if isinstance(ligand, (int, np.integer)):
            if not self.ligands:
                raise ValueError(f"{self.name or 'the structure'} has no ligands")
            return self.ligands[int(ligand)].atoms
        if isinstance(ligand, str):
            for lg in self.ligands:
                if lg.name == ligand.upper():
                    return lg.atoms
            raise KeyError(f"no ligand {ligand!r} (have: {', '.join(lg.name for lg in self.ligands)})")
        return np.asarray(ligand, int).reshape(-1)


    # -------------------------------------------------------- drawing
    def world(self, color="ss", helix: str = "ribbon", ligands: bool = True, sticks=None, highlight=None,
              surface=None, surface_opacity: float = 1.0, background: str = "#08072A", detail: str = "auto",
              highlight_sticks=False, atom_color="element", **kw):
        """A :class:`~splinx.chem.World` holding this protein (``w.proteins[0]``; its surface ``w.surfaces``):
        what :meth:`draw` draws, made once for the same arguments and kept."""
        key = repr((color if not callable(color) else id(color), helix, ligands, _key(sticks), _key(highlight),
                    surface if isinstance(surface, (str, type(None))) else id(surface), background, detail,
                    highlight_sticks, _key(atom_color) if not isinstance(atom_color, dict) else
                    sorted(atom_color.items()), sorted(kw.items())))
        hit = self._cache.get("world")
        if hit is not None and hit[0] == key:
            return hit[1]
        from .world import World
        w = World(background=background, fog=(1e6, 2e6))
        it = w.add_protein(self, color=color, helix=helix, ligands=ligands, sticks=sticks, highlight=highlight,
                           detail=detail, highlight_sticks=highlight_sticks, atom_color=atom_color)
        if surface is not None:
            s = self.surface(surface) if isinstance(surface, str) else surface
            look = dict(colors="#9A93F5", alpha=0.2, bands=2, rim=False)  # calm over a cartoon
            look.update(kw)
            w.add_surface(s, follow=it, opacity=surface_opacity, **look)
        self._cache["world"] = (key, w)
        return w

    def surface(self, kind: str = "vdw", resolution: float | None = None, atoms=None, blob: float = 1.2, **kw):
        r"""The molecular surface (``chem.surface``: "vdw" or "sas") of the polymer's heavy atoms (``atoms``: a
        query or indices instead), smooth and on a grid coarse enough for a protein: soft blobs (``blob`` $\kappa = 1.2$,
        the crevices between side chains filled) and ``resolution`` Å by default 1.0 under 5000 atoms, 1.5 under
        20000, else 2.0. Cavities under 2 % of the outer surface's area are left out. Kept for the same
        arguments."""
        from .surfaces import surface as _surface
        at = self.select(atoms or "protein and not element H") if not isinstance(atoms, (list, np.ndarray)) \
            else np.asarray(atoms, int)
        res = resolution or (1.0 if len(at) < 5000 else 1.5 if len(at) < 20000 else 2.0)
        key = ("surface", kind, res, blob, _key(at), repr(sorted(kw.items())))
        if key not in self._cache:
            m = Molecule([self.elements[i] for i in at], self.coords[at], np.zeros((0, 2), int), name=self.name)
            s = _surface(m, kind, resolution=res, blob=blob, **kw)
            big = max((q.area for q in s.parts), default=0.0)
            s.parts = [q for q in s.parts if q.area >= 0.02 * big]  # no specks of cavities inside
            self._cache[key] = s
        return self._cache[key]

    def frame(self):
        """(centre, radius Å) that holds the cartoon and its ligands from every angle."""
        P = np.vstack([self.ca] + [lg.molecule.coords for lg in self.ligands]) if len(self) else self.coords
        c = (P.min(0) + P.max(0)) / 2
        return c, float(np.linalg.norm(P - c, axis=1).max()) + 2.5

    def draw(self, x: float, y: float, size: float, camera=None, color="ss", helix: str = "ribbon",
             ligands: bool = True, sticks=None, highlight=None, labels=None, surface=None,
             surface_opacity: float = 1.0, extent: float | None = None, center=None, upto=None,
             background: str = "#08072A", label_size: float | None = None, ink: str = "#ECE9FF",
             highlight_sticks=False, atom_color="element", **kw):
        r"""Draw the cartoon in the square (x, y, size, size) seen from ``camera`` (an ``sx.Camera``; default azimuth
        $-60^\circ$, elevation $20^\circ$), fitted at every angle (``extent``: the radius in Å it shows, about ``center``).

        ``color``: "ss", "chain", "rainbow", a colour, {"H": …, "E": …, "C": …} or a function from residue index to
        colour; ``helix``: "ribbon" or "tube"; ``ligands`` in ball and stick; ``sticks``: side chains as sticks (a query,
        such as ``"byres (protein and within 4.5 of ligand)"``, or residue indices such as :meth:`pocket`);
        ``highlight``: residues in ink (``highlight_sticks`` True / "ball-and-stick": their side chains too);
        ``atom_color``: the ligands' and side chains' "element" | "palette" (no warm tints) | {element: colour};
        ``labels``: residues (indices or a query) named "Lys48" beside their $\mathrm{C}_\alpha$, or {residue: text};
        ``surface``: "vdw" / "sas" (:meth:`surface`) or a Surface, translucent over the cartoon
        (lavender, ``alpha`` 0.2, two bands, no rim; ``**kw``: as ``World.add_surface``); ``upto``: grown from the N
        terminus to that residue. Returns the world."""
        from ..three.scene import Camera
        from .world import Eye

        cam = camera if camera is not None else Camera(-60, 20)
        w = self.world(color, helix, ligands, sticks, highlight, surface, surface_opacity, background,
                       highlight_sticks=highlight_sticks, atom_color=atom_color, **kw)
        it = w.proteins[0]
        it.upto = upto
        if surface is not None and w.surfaces:
            w.surfaces[0].opacity = surface_opacity
        c0, R0 = self.frame()
        c = c0 if center is None else np.asarray(center, float)
        R = extent or R0
        eye = Eye(tuple(c), cam.az, cam.el, size / (2 * R) * cam.zoom, None, tuple(cam.shift))
        w.draw(x, y, size, size, eye)
        if labels is not None:
            self._labels(labels, w, eye, x, y, size, label_size or float(np.clip(size / 32, 6, 11)), ink, upto)
        return w

    def grow(self, x: float, y: float, size: float, camera=None, **kw) -> "Growth":
        """The cartoon growing from the N terminus to the C terminus (chain after chain) as an animation:
        ``sx.play(p.grow(20, 20, 400, camera=lambda u: sx.Camera(-60 + 90 * u, 20)), duration=8)``. ``camera``: a
        Camera or a function of $u$; ``**kw`` as :meth:`draw`. It ends on the whole cartoon (it stays)."""
        return Growth(self, x, y, size, camera, kw)

    def _labels(self, labels, w, eye, x, y, size, lsize, ink, upto=None):
        from .. import draw as _d
        if isinstance(labels, dict):
            items = {int(k): str(v) for k, v in labels.items()}
        else:
            r = self.residues_of(labels) if isinstance(labels, str) else np.asarray(labels, int).reshape(-1)
            items = {int(k): self.label(int(k)) for k in r}
        if upto is not None:
            items = {k: v for k, v in items.items() if k <= upto}
        if not items:
            return
        proj = w._projector(x, y, size, size, eye)
        it = w.proteins[0]
        R, t, s = it.transform()
        ks = np.array(sorted(items))
        P = self.ca[ks] @ R.T * s + t
        ax, ay, _, kf, _ = proj(P)
        c = np.array([x + size / 2, y + size / 2])
        for k, px, py, kk in zip(ks.tolist(), ax.tolist(), ay.tolist(), kf.tolist()):
            d = np.array([px, py]) - c
            d = d / max(float(np.linalg.norm(d)), 1e-9)
            off = 2.2 * kk * s + lsize * 0.4
            _d.tex(rf"\textsf{{{items[k]}}}", px + d[0] * off, py + d[1] * off + lsize * 0.35, lsize, ink,
                   anchor="left" if d[0] > 0.3 else "right" if d[0] < -0.3 else "center")


class Growth(Animation):
    """What :meth:`Protein.grow` returns: draws the protein grown to residue $u (n - 1)$ at $u$."""

    ease = "linear"

    def __init__(self, p, x, y, size, camera, kw):
        self.p, self.x, self.y, self.size, self.camera, self.kw = p, x, y, size, camera, kw
        self.last = lambda: self.show(1.0)

    def show(self, u: float):
        cam = self.camera(float(u)) if callable(self.camera) else self.camera
        n = len(self.p)
        upto = None if u >= 1 else -0.5 + float(u) * n
        return self.p.draw(self.x, self.y, self.size, camera=cam, upto=upto, **self.kw)

    def bind(self, screen):
        from ..anim.timeline import _Entry
        return [], [], [_Entry(self.last)]

    def draw(self, u):
        self.show(u)


def _key(v):
    if v is None or isinstance(v, str):
        return v
    a = np.asarray(v).reshape(-1)
    return (len(a), hash(a.tobytes()))


def _element_of(name: str, resn: str = "") -> str:
    r"""An element from an atom name when the file gives none: its first letter (CA is a $\mathrm{C}_\alpha$), both
    letters for an ion named as its residue (ZN in ZN, CA in CA)."""
    s = "".join(c for c in name if c.isalpha())
    if 1 < len(s) <= 2 and s.upper() == "".join(c for c in resn if c.isalpha()).upper():
        return s
    return s[:1] or "X"


def _first_altloc(atoms) -> np.ndarray:
    """Of atoms with alternate locations, keep the first of each (chain, residue, name)."""
    alt = atoms["alt"]
    has = ~np.isin(alt, ["", ".", "?"])
    keep = np.ones(len(alt), bool)
    if has.any():
        seen = set()
        for i in np.flatnonzero(has).tolist():
            k = (atoms["chain"][i], atoms["resi"][i], atoms["icode"][i], atoms["name"][i])
            if k in seen:
                keep[i] = False
            else:
                seen.add(k)
    return keep


def _within(P, Q, cutoff: float) -> np.ndarray:
    """Which points of P lie within ``cutoff`` of any point of Q (cells of that size, numpy only)."""
    out = np.zeros(len(P), bool)
    if not len(Q) or not len(P):
        return out
    lo = Q.min(0) - cutoff
    cand = np.flatnonzero(((P >= lo) & (P <= Q.max(0) + cutoff)).all(1))
    if not len(cand):
        return out
    cq = np.floor((Q - lo) / cutoff).astype(np.int64)
    cp = np.floor((P[cand] - lo) / cutoff).astype(np.int64)
    dims = np.maximum(cq.max(0), cp.max(0)) + 3

    def key(c):
        return ((c[:, 0] + 1) * dims[1] + c[:, 1] + 1) * dims[2] + c[:, 2] + 1

    kq = key(cq)
    order = np.argsort(kq, kind="stable")
    sk = kq[order]
    kp = key(cp)
    c2 = cutoff * cutoff
    for dx in (-1, 0, 1):
        for dy in (-1, 0, 1):
            for dz in (-1, 0, 1):
                nk = kp + (dx * dims[1] + dy) * dims[2] + dz
                a, b = np.searchsorted(sk, nk, "left"), np.searchsorted(sk, nk, "right")
                cnt = b - a
                tot = int(cnt.sum())
                if not tot:
                    continue
                i = np.repeat(np.arange(len(cand)), cnt)
                j = order[np.repeat(a - np.r_[0, np.cumsum(cnt)[:-1]], cnt) + np.arange(tot)]
                hit = ((P[cand[i]] - Q[j]) ** 2).sum(1) <= c2
                out[cand[i[hit]]] = True
    return out


# ---------------------------------------------------------------- the selection language
class _Query:
    WORDS = ("and", "or", "not", "(", ")", "of")

    def __init__(self, p: Protein, text: str):
        self.p, self.text = p, text
        self.t = re.findall(r"\(|\)|[^\s()]+", text)
        self.k = 0

    def _peek(self):
        return self.t[self.k].lower() if self.k < len(self.t) else None

    def _next(self):
        if self.k >= len(self.t):
            raise ValueError(f"selection {self.text!r} ends early")
        self.k += 1
        return self.t[self.k - 1]

    def parse(self) -> np.ndarray:
        m = self._or()
        if self.k != len(self.t):
            raise ValueError(f"selection {self.text!r}: unexpected {self.t[self.k]!r}")
        return m

    def _or(self):
        m = self._and()
        while self._peek() == "or":
            self._next()
            m = m | self._and()
        return m

    def _and(self):
        m = self._not()
        while self._peek() == "and":
            self._next()
            m = m & self._not()
        return m

    def _not(self):
        if self._peek() == "not":
            self._next()
            return ~self._not()
        return self._atom()

    def _atom(self):
        p = self.p
        n = len(p.coords)
        w = self._next()
        lw = w.lower()
        if lw == "(":
            m = self._or()
            if self._next() != ")":
                raise ValueError(f"selection {self.text!r}: missing ')'")
            return m
        if lw in ("all", "*"):
            return np.ones(n, bool)
        if lw in ("protein", "polymer"):
            return p.atom_res >= 0
        if lw in ("ligand", "ligands", "hetero"):
            m = np.zeros(n, bool)
            for lg in p.ligands:
                m[lg.atoms] = True
            return m
        if lw in ("water", "waters", "solvent"):
            m = np.zeros(n, bool)
            m[p.waters] = True
            return m
        if lw == "nucleic":
            m = np.zeros(n, bool)
            m[p.nucleic] = True
            return m
        if lw == "backbone":
            return (p.atom_res >= 0) & np.isin(p.names, list(BACKBONE))
        if lw == "sidechain":
            return (p.atom_res >= 0) & ~np.isin(p.names, list(BACKBONE))
        if lw in ("helix", "strand", "sheet", "coil", "loop"):
            codes = {"helix": "HG", "strand": "E", "sheet": "E", "coil": "C", "loop": "C"}[lw]
            r = p.atom_res
            return (r >= 0) & np.isin(p.ss[np.maximum(r, 0)], list(codes))
        if lw == "byres":
            m = self._not()
            r = np.unique(p.atom_res[m & (p.atom_res >= 0)])
            out = np.isin(p.atom_res, r) & (p.atom_res >= 0)
            key = np.char.add(p.chain, p.resi.astype(str))  # whole hetero residues too
            return out | np.isin(key, key[m & (p.atom_res < 0)])
        if lw == "within":
            d = float(self._next())
            if self._next().lower() != "of":
                raise ValueError(f"selection {self.text!r}: 'within D of …'")
            m = self._not()
            return _within(p.coords, p.coords[m], d)
        vals = self._next().split("+")
        if lw == "chain":
            return np.isin(p.chain, vals)
        if lw in ("resn", "resname"):
            return np.isin(np.char.upper(p.resn), [v.upper() for v in vals])
        if lw == "name":
            return np.isin(np.char.upper(p.names), [v.upper() for v in vals])
        if lw in ("element", "elem"):
            return np.isin(np.array(p.elements), [_symbol(v) for v in vals])
        if lw in ("resi", "resid"):
            m = np.zeros(n, bool)
            for v in vals:
                g = re.fullmatch(r"(-?\d+)(?:-(-?\d+))?", v)
                if not g:
                    raise ValueError(f"selection {self.text!r}: resi takes numbers and ranges (10-20), not {v!r}")
                lo, hi = int(g.group(1)), int(g.group(2) or g.group(1))
                m |= (p.resi >= lo) & (p.resi <= hi)
            return m
        raise ValueError(f"selection {self.text!r}: unknown word {w!r} (chain, resi, resn, name, element, protein, "
                         "ligand, water, nucleic, backbone, sidechain, helix, strand, coil, all, within D of, byres, "
                         "and, or, not)")


# ---------------------------------------------------------------- secondary structure from hydrogen bonds
def _hbonds(coords, bb, segments) -> np.ndarray:
    r"""Keys $i R + j$ (sorted) of the backbone hydrogen bonds: the C=O of residue $i$ accepts one from the N–H of
    residue $j$ (DSSP's electrostatic energy below $-0.5$ kcal/mol; H placed 1 Å from N opposite the previous residue's
    C=O; only pairs whose $\mathrm{C}_\alpha$ are within 9 Å are tried)."""
    N, CA, C, O = (coords[bb[k]] for k in ("N", "CA", "C", "O"))
    R = len(CA)
    ok = (bb["N"] >= 0) & (bb["CA"] >= 0) & (bb["C"] >= 0) & (bb["O"] >= 0)
    first = np.zeros(R, bool)
    for a, _ in segments:
        first[a] = True
    H = N.copy()
    co = C[:-1] - O[:-1]
    co /= np.maximum(np.linalg.norm(co, axis=1, keepdims=True), 1e-9)
    H[1:] = N[1:] + co
    donor = ok & ~first
    q = 0.084 * 332.0
    out = []
    for i, j in _pairs(CA, 9.0):
        m = (np.abs(i - j) > 1) & ok[i] & donor[j]
        i, j = i[m], j[m]

        def r(a, b):
            return np.maximum(np.linalg.norm(a - b, axis=1), 0.5)

        E = q * (1 / r(O[i], N[j]) + 1 / r(C[i], H[j]) - 1 / r(O[i], H[j]) - 1 / r(C[i], N[j]))
        g = E < -0.5
        out.append(i[g].astype(np.int64) * R + j[g])
    return np.unique(np.concatenate(out)) if out else np.zeros(0, np.int64)


def _pairs(P, cutoff: float):
    """Batches of (i, j): every ordered pair of points closer than ``cutoff`` (cells of that size, numpy only)."""
    n = len(P)
    if not n:
        return
    cell = np.floor((P - P.min(0)) / cutoff).astype(np.int64)
    dims = cell.max(0) + 3
    key = ((cell[:, 0] + 1) * dims[1] + cell[:, 1] + 1) * dims[2] + cell[:, 2] + 1
    order = np.argsort(key, kind="stable")
    sk = key[order]
    c2 = cutoff * cutoff
    for dx in (-1, 0, 1):
        for dy in (-1, 0, 1):
            for dz in (-1, 0, 1):
                nk = key + (dx * dims[1] + dy) * dims[2] + dz
                lo, hi = np.searchsorted(sk, nk, "left"), np.searchsorted(sk, nk, "right")
                cnt = hi - lo
                if not cnt.sum():
                    continue
                i = np.repeat(np.arange(n), cnt)
                j = order[np.repeat(lo - np.r_[0, np.cumsum(cnt)[:-1]], cnt) + np.arange(cnt.sum())]
                d = ((P[i] - P[j]) ** 2).sum(1) < c2
                yield i[d], j[d]


def _dssp(coords, bb, segments) -> np.ndarray:
    R = len(bb["CA"])
    if R < 3:
        return np.array(["C"] * R)
    return _dssp_keys(_hbonds(coords, bb, segments), R, segments)


def _dssp_keys(hb, R: int, segments) -> np.ndarray:
    """Secondary structure (length $R$) from backbone hydrogen bonds given as sorted keys $i R + j$ (C=O of $i$, N–H of $j$)."""
    ss = np.array(["C"] * R)
    if R < 3:
        return ss
    seg = np.full(R + 2, -1)
    for k, (a, b) in enumerate(segments):
        seg[a + 1:b + 1] = k  # padded: residue i at i + 1

    def has(i, j):
        """hb[i, j] for arrays of residues (False outside the chain)."""
        i, j = np.asarray(i, np.int64), np.asarray(j, np.int64)
        inside = (i >= 0) & (i < R) & (j >= 0) & (j < R)
        k = np.where(inside, i * R + j, -1)
        at = np.clip(np.searchsorted(hb, k), 0, max(len(hb) - 1, 0))
        return inside & (len(hb) > 0) & (hb[at] == k) if len(hb) else np.zeros(len(k), bool)

    def turn(n):
        i = np.arange(R)
        return has(i, i + n) & (seg[i + 1] == seg[np.minimum(i + n, R - 1) + 1])

    t4, t3 = turn(4), turn(3)
    H = np.zeros(R, bool)
    G = np.zeros(R, bool)
    for i in np.flatnonzero(t4[1:] & t4[:-1]) + 1:  # two consecutive i → i + 4 turns: an α helix
        H[i:i + 4] = True
    for i in np.flatnonzero(t3[1:] & t3[:-1]) + 1:
        if not H[i:i + 3].any():
            G[i:i + 3] = True
    # bridges, from the hydrogen bonds: candidates (i, j) from one bond, then the partner bond checked
    a, b = hb // R, hb % R
    # parallel: Hbond(i−1, j) ∧ Hbond(j, i+1), or Hbond(j−1, i) ∧ Hbond(i, j+1)
    cand_p = [(a + 1, b, b, a + 2), (b, a + 1, b, a + 2)]
    # antiparallel: Hbond(i, j) ∧ Hbond(j, i), or Hbond(i−1, j+1) ∧ Hbond(j−1, i+1)
    cand_a = [(a, b, b, a), (a + 1, b - 1, b - 2, a + 2)]

    def bridges(cands):
        I, J = [], []
        for i, j, c, d in cands:
            m = has(c, d) & (np.abs(i - j) > 2) & (i >= 0) & (i < R) & (j >= 0) & (j < R)
            m &= (seg[np.clip(i, 0, R - 1) + 1] == seg[np.clip(i, 0, R - 1)]) | (i == 0)
            I.append(i[m])
            J.append(j[m])
        I, J = np.concatenate(I), np.concatenate(J)
        return np.unique(np.r_[I * R + J, J * R + I])  # both ways

    def member(keys, i, j):
        k = i * R + j
        at = np.clip(np.searchsorted(keys, k), 0, max(len(keys) - 1, 0))
        return (keys[at] == k) if len(keys) else np.zeros(len(k), bool)

    E = np.zeros(R, bool)
    par, anti = bridges(cand_p), bridges(cand_a)
    for keys, steps in ((par, ((1, 1), (-1, -1))), (anti, ((1, -1), (-1, 1)))):
        i, j = keys // R, keys % R
        ladder = np.zeros(len(keys), bool)
        for di, dj in steps:  # a bridge next to another of its kind: a ladder
            ladder |= member(keys, i + di, j + dj)
        E[i[ladder]] = True
    gap = np.zeros(R, bool)  # a single residue between two strand residues (a small bulge) is strand too
    gap[1:-1] = E[:-2] & E[2:] & ~E[1:-1]
    E |= gap
    ss[G] = "G"
    ss[E] = "E"
    ss[H] = "H"
    return ss


# ---------------------------------------------------------------- loading by ID
def cache_dir() -> str:
    from .sources import cache_dir as cd
    return os.path.join(cd(), "pdb")


def _download(url: str) -> bytes | None:
    req = urllib.request.Request(url, headers={"User-Agent": "splinx-chem"})
    try:
        with urllib.request.urlopen(req, timeout=TIMEOUT) as r:
            return r.read()
    except urllib.error.HTTPError as e:
        if e.code in (404, 410):
            return None
        raise ConnectionError(f"RCSB answered {e.code} {e.reason}") from None
    except (urllib.error.URLError, TimeoutError, OSError) as e:
        raise ConnectionError(str(getattr(e, "reason", e))) from None


def protein(source: str, model: int = 1, refresh: bool = False, name: str | None = None) -> Protein:
    """Load a :class:`Protein` from a PDB ID, a structure file or the text of one.

    A PDB ID such as ``"1UBQ"`` fetches RCSB's mmCIF, else its PDB file, kept in ``chem/pdb`` in the cache folder (see
    :mod:`splinx.storage`; ``refresh``: fetch again). Files may be ``.cif``, ``.mmcif``, ``.pdb``, ``.ent`` or
    ``.gro``, gzipped or not. ``model``: which model of a multi-model (NMR) file."""
    src = str(source)
    if "\n" in src or os.path.exists(os.path.expanduser(src)):
        atoms, ss, info = read_structure(src, model)
        nm = name if name is not None else (os.path.basename(src).split(".")[0] if "\n" not in src else "")
        return Protein(atoms, ss, info, nm or info.get("id", ""))
    ident = src.strip().upper()
    if not re.fullmatch(r"[0-9][A-Z0-9]{3}", ident):
        raise ValueError(f"{source!r} is neither a file nor a 4-character PDB ID like '1UBQ'")
    d = cache_dir()
    for ext in (".cif", ".pdb"):
        path = os.path.join(d, ident + ext)
        if os.path.exists(path) and not refresh:
            storage.touch(path)  # recently used, for the size cap
            atoms, ss, info = read_structure(path, model)
            return Protein(atoms, ss, info, name or ident)
    data, ext = None, ".cif"
    try:
        data = _download(f"{RCSB}/{ident}.cif")
        if data is None:
            data, ext = _download(f"{RCSB}/{ident}.pdb"), ".pdb"
    except ConnectionError as e:
        raise ConnectionError(f"couldn't reach RCSB for {ident} ({e}) and it isn't cached in {d}; connect once to "
                              "cache it, or read a file with chem.protein('file.cif')") from None
    if data is None:
        raise LookupError(f"RCSB has no entry {ident}")
    os.makedirs(d, exist_ok=True)
    path = os.path.join(d, ident + ext)
    with open(path + ".part", "wb") as fh:
        fh.write(data)
    os.replace(path + ".part", path)
    from .sources import cache_dir as chem_dir
    storage.note_write(chem_dir(), storage.cap(storage.CHEM))  # the pdb folder counts toward the chem cap
    atoms, ss, info = read_structure(path, model)
    return Protein(atoms, ss, info, name or ident)

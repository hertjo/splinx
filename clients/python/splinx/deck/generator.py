"""A ready-to-build lecture deck, written into a folder from the lecture template by ``sx.deck.new``.

This is where a deck begins: one call writes the slides, the theme with its settings, the palette, the logos and
the build files, with a sample animation in place. Frames are then added with :mod:`splinx.deck.frames` and the
deck is built with :mod:`splinx.deck.builder`.

    sx.deck.new("talk", title="Flow Matching", presenter="Ada Lovelace", affiliation="The Lab",
                event="Course 6.S184", date="February 2026", logo=["logos/lab.pdf"], palette="infer")

This writes ``talk/``: ``main.tex`` (the slides), ``preamble.tex`` (the theme and its settings), the theme itself
(``beamerthemesplinx.sty``, so the deck builds without Splinx), ``palette.json``, ``deck.json`` (the build's
settings), ``figs/intro.py`` (a sample animation made with ``sx.slide`` and ``Anim.beamer``, rendered when the
engine is available), ``logos/`` (the logos, SVG converted to PDF), a ``Makefile``, ``build.py`` and
``.gitignore``. Build it with ``python -m splinx deck build talk`` (or ``make`` / ``python build.py`` inside).
"""
from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import sys

from .palettes import DeckPalette, palette as _palette

__all__ = ["new", "OPTIONS", "LANGUAGES"]

# card and slide names per language, and babel's name for it
LANGUAGES = {
    "en": (None, {}),
    "de": ("ngerman", {"theorem": "Satz", "lemma": "Lemma", "proposition": "Proposition", "corollary": "Korollar",
                       "definition": "Definition", "example": "Beispiel", "remark": "Bemerkung", "proof": "Beweis",
                       "idea": "Idee", "contents": "Inhalt", "thanks": "Vielen Dank", "references": "Literatur",
                       "algorithm": "Algorithmus"}),
    "fr": ("french", {"theorem": "Théorème", "lemma": "Lemme", "proposition": "Proposition",
                      "corollary": "Corollaire", "definition": "Définition", "example": "Exemple",
                      "remark": "Remarque", "proof": "Preuve", "idea": "Idée", "contents": "Sommaire",
                      "thanks": "Merci", "references": "Références", "algorithm": "Algorithme"}),
    "es": ("spanish", {"theorem": "Teorema", "lemma": "Lema", "proposition": "Proposición",
                       "corollary": "Corolario", "definition": "Definición", "example": "Ejemplo",
                       "remark": "Observación", "proof": "Demostración", "idea": "Idea", "contents": "Contenido",
                       "thanks": "Gracias", "references": "Referencias", "algorithm": "Algoritmo"}),
    "it": ("italian", {"theorem": "Teorema", "lemma": "Lemma", "proposition": "Proposizione",
                       "corollary": "Corollario", "definition": "Definizione", "example": "Esempio",
                       "remark": "Osservazione", "proof": "Dimostrazione", "idea": "Idea", "contents": "Indice",
                       "thanks": "Grazie", "references": "Bibliografia", "algorithm": "Algoritmo"}),
}
ASPECTS = {"16:9": "169", "4:3": "43", "16:10": "1610", "3:2": "32", "5:4": "54"}
FONTS = ("palatino", "lmodern", "sans", "fira", "system")
POSITIONS = ("header-right", "header-left", "footer-right", "title-only")

# every option of new(), its default and what it does (also the CLI's help)
OPTIONS = {
    "title": ("Untitled lecture", "the deck's title"),
    "subtitle": ("", "a subtitle under it"),
    "short_title": (None, "the title in the footer (default: the title)"),
    "presenter": ("", "the presenter (title slide, footer, thanks slide)"),
    "affiliation": ("", "institution or company: title slide and footer"),
    "event": ("", "course, seminar or conference: title slide (and footer without an affiliation)"),
    "date": ("", "the date, as written on the title slide"),
    "logo": (None, "logo file(s), SVG / PDF / PNG / JPEG: a path or a list; dicts {path, where: title|header|"
                   "footer|all} place one"),
    "logo_mark": (None, "compact version(s) of the logo for the frame corner (default: the logos)"),
    "logo_position": ("header-right", "header-right | header-left | footer-right | title-only"),
    "copy_logos": (True, "copy the logos into the deck's logos/ (False: refer to them where they are; SVG is always "
                         "converted)"),
    "slide_numbers": (True, "True (n / N) | False | \"n/N\" | \"n\""),
    "palette": (None, "None | a name (sx.deck.PALETTES) | \"infer\" (from the logos) | a list of hex colours | "
                      "a dict of roles | a palette JSON path | a DeckPalette"),
    "palette_json": (None, "a palette saved as JSON (deck palette --json, brand_palette(...).to_json)"),
    "main_color": (None, "the key colour (overrides the palette's main; alone: the palette is derived from it)"),
    "title_color": (None, "the title colour"),
    "header_color": (None, "the frame-title text colour"),
    "theme": (None, "\"dark\" | \"light\" (default: the palette's; dark for the default palette)"),
    "aspect": ("16:9", "16:9 | 4:3 | 16:10 | 3:2 | 5:4"),
    "fonts": ("palatino", "palatino | lmodern | sans | fira | system, or {\"main\": font, \"mono\": font} "
                          "(system fonts by name, XeTeX; missing ones fall back to TeX Gyre Pagella)"),
    "style": ("band", "band (a pale band behind an italic frame title) | rule (a coloured title over a hairline)"),
    "font_size": (10, "the class's base size in pt (10, 11, 12)"),
    "dense": (True, "one size smaller in frames, as lecture decks carry more text"),
    "section_slides": (True, "a divider slide at every \\section"),
    "section_numbers": (True, "number the section slides"),
    "progress": (False, "a thin progress bar at the bottom"),
    "footer": (None, "None (presenter • short title • affiliation) | False (none) | any text"),
    "toc": (False, "a contents slide after the title"),
    "closing": (True, "end on one big figure (the sample animation's last frame)"),
    "thanks": (True, "a thanks / contact slide"),
    "contact": (None, "contact lines on the thanks slide (e-mail, web page)"),
    "bibliography": (False, "False | True (a sample refs.bib) | a .bib path: a references slide; slides cite with "
                            "\\cite{key} or sx.cite(\"key\"), and figures share the .bib (sx.bibliography(..., "
                            "order=the build's .bbl) numbers as the deck does)"),
    "cards": ("bar", "theorem-card look: bar | boxed | minimal"),
    "bullets": ("square", "square | round"),
    "title_art": (None, "a picture at the bottom right of the title slide"),
    "handout": (True, "build a handout (one page per frame, animations at their last frame)"),
    "web": (True, "build the web deck (SVG slides, animations as video) and the offline HTML"),
    "web_url": (None, "where the web deck will live (for the QR code)"),
    "qr_to_web": (False, "a QR code to web_url on the title and thanks slides"),
    "language": ("en", "en | de | fr | es | it: card and slide names, hyphenation"),
    "sample": (True, "a sample animation (figs/intro.py: sx.slide + Anim.beamer)"),
    "render_sample": (True, "render the sample now (needs the Splinx engine; else run figs/intro.py later)"),
    "slides": (None, "the deck's content after the title slide: a list, each a frame title or {title, body (text or a "
                     "list of bullets), figure (a PDF/PNG), animation (an sx.Anim or its script, rendered with "
                     "Anim.beamer), base, section}; with it, the sample frames, sample animation, closing and thanks "
                     "slides are left out unless asked for (CLI: a JSON list or a .json file)"),
    "overwrite": (False, "write into a folder that already has a main.tex"),
}


def _cite_markers(s: str) -> str:
    """The figure package's citation markers (``sx.cite("key")``: ``{cite:key}``) as ``\\cite{key}``, so slide
    text and figure captions cite the same .bib the same way."""
    return re.sub(r"\{cite:([^{}]+)\}", lambda m: r"\cite{" + ",".join(k.strip() for k in m.group(1).split(",")) + "}", s)


def _tex_escape(s: str) -> str:
    """Plain text for TeX: special characters escaped (``sx.cite`` markers become ``\\cite``).

    A string that is LaTeX already is left alone: one holding a backslash, or inline maths (``$…$`` pairs, as in
    a bullet point "a rate of order $1/N$")."""
    s = str(s)
    if "{cite:" in s:
        parts = re.split(r"(\{cite:[^{}]+\})", s)
        plain = "".join(parts[0::2])
        latex = "\\" in plain or re.search(r"\$[^$]+\$", plain)
        return "".join(_cite_markers(p) if k % 2 else (p if latex else _tex_escape(p)) for k, p in enumerate(parts))
    if "\\" in s or re.search(r"\$[^$]+\$", s):
        return s
    for a, b in (("&", r"\&"), ("%", r"\%"), ("$", r"\$"), ("#", r"\#"), ("_", r"\_"), ("{", r"\{"),
                 ("}", r"\}"), ("~", r"\textasciitilde{}"), ("^", r"\textasciicircum{}"), ("·", r"\textperiodcentered{}")):
        s = s.replace(a, b)
    return s


_SLUG_MAX = 60


def _slug(s: str) -> str:
    """The deck's file name stem: lowercase words joined by ``-``, at most ``_SLUG_MAX`` characters,
    cut at a word boundary (a single word longer than that is cut)."""
    s = re.sub(r"[^a-z0-9]+", "-", str(s).lower()).strip("-")
    if len(s) > _SLUG_MAX:
        cut = s[:_SLUG_MAX + 1]
        s = cut[:cut.rfind("-")] if "-" in cut else s[:_SLUG_MAX]
    return s or "deck"


def _convert_svg(src: str, dest: str) -> str:
    from ..client import find_cli
    cli = find_cli()
    r = subprocess.run([cli, "convert", src, dest], capture_output=True, text=True)
    if r.returncode != 0 or not os.path.exists(dest):
        raise RuntimeError(f"could not convert {src} to PDF: {r.stderr.strip()[:300]}")
    return dest


def _logo_file(path: str, deck: str, copy: bool, used: set) -> str:
    """The logo as the deck refers to it: copied (or converted from SVG) into logos/, or its absolute path."""
    src = os.path.abspath(os.path.expanduser(str(path)))
    if not os.path.exists(src):
        raise FileNotFoundError(f"logo not found: {path}")
    base, ext = os.path.splitext(os.path.basename(src))
    ext = ext.lower()
    if ext not in (".svg", ".pdf", ".png", ".jpg", ".jpeg"):
        raise ValueError(f"logo {path}: use SVG, PDF, PNG or JPEG")
    name = re.sub(r"[^A-Za-z0-9_-]+", "-", base).strip("-") or "logo"
    while name in used:
        name += "-2"
    used.add(name)
    if ext == ".svg":
        os.makedirs(os.path.join(deck, "logos"), exist_ok=True)
        _convert_svg(src, os.path.join(deck, "logos", name + ".pdf"))
        return f"logos/{name}.pdf"
    if copy:
        os.makedirs(os.path.join(deck, "logos"), exist_ok=True)
        shutil.copyfile(src, os.path.join(deck, "logos", name + ext))
        return f"logos/{name}{ext}"
    if re.search(r"[\s{}%#]", src):
        raise ValueError(f"logo path {src!r} has spaces or TeX specials: use copy_logos=True")
    return src.replace("\\", "/")


def _logos(logo, logo_mark, position, deck, copy):
    """(title logos, header logos, footer logos, header side) as lists of deck paths."""
    def items(v):
        if v is None:
            return []
        return [v] if isinstance(v, (str, os.PathLike, dict)) else list(v)

    used: set = set()
    title, header, footer = [], [], []
    plain = []
    for it in items(logo):
        if isinstance(it, dict):
            f = _logo_file(it["path"], deck, copy, used)
            where = it.get("where", "all")
            if where in ("title", "all"):
                title.append(f)
            if where in ("header", "all"):
                header.append(f)
            if where == "footer":
                footer.append(f)
        else:
            f = _logo_file(it, deck, copy, used)
            title.append(f)
            plain.append(f)
    marks = [_logo_file(m, deck, copy, used) for m in items(logo_mark)]
    corner = marks or plain
    side = "right"
    if position == "header-right":
        header += corner
    elif position == "header-left":
        header += corner
        side = "left"
    elif position == "footer-right":
        footer += corner
    elif position != "title-only":
        raise ValueError(f"logo_position must be one of {', '.join(POSITIONS)}, not {position!r}")
    return title, header, footer, side


def _resolve_palette(palette, palette_json, main_color, title_color, header_color, theme, logo_paths):
    if palette_json:
        p = DeckPalette.load(os.path.expanduser(str(palette_json)))
    elif palette is None and main_color is None:
        p = _palette(None, theme=theme)
    elif isinstance(palette, str) and palette.strip().lower() == "infer":
        p = _palette("infer", logos=logo_paths, main=main_color, theme=theme)
    else:
        p = _palette(palette, main=main_color, theme=theme)
    roles = {"title": title_color, "header": header_color}
    if main_color and (palette_json or isinstance(palette, (DeckPalette, dict))):
        roles["main"] = main_color
    roles = {k: v for k, v in roles.items() if v}
    return p.with_roles(**roles) if roles else p


def new(dir: str, **opts) -> dict:
    """Creates a lecture deck in ``dir`` and returns a summary of what was written.

    Every option and its default is listed in ``sx.deck.OPTIONS`` and described in the module text. The summary
    gives the deck's folder, its files, the palette, the logos and whether the sample was rendered."""
    unknown = set(opts) - set(OPTIONS)
    if unknown:
        raise TypeError(f"deck.new: unknown options {sorted(unknown)}; see sx.deck.OPTIONS")
    o = {k: v[0] for k, v in OPTIONS.items()}
    o.update(opts)
    if o["slides"] is not None:
        if isinstance(o["slides"], (str, dict)):
            raise TypeError("deck.new: slides is a list of frames (titles or dicts), e.g. "
                            "[{'title': 'Spirals', 'animation': 'spiral.py'}]")
        for k in ("sample", "closing", "thanks"):
            if k not in opts:
                o[k] = False
    deck = os.path.abspath(os.path.expanduser(str(dir)))
    if os.path.exists(os.path.join(deck, "main.tex")) and not o["overwrite"]:
        raise FileExistsError(f"{deck} already has a main.tex (overwrite=True to replace the generated files)")
    if o["aspect"] not in ASPECTS:
        raise ValueError(f"aspect must be one of {', '.join(ASPECTS)}, not {o['aspect']!r}")
    if o["style"] not in ("band", "rule"):
        raise ValueError(f'style must be "band" or "rule", not {o["style"]!r}')
    if o["theme"] not in (None, "dark", "light"):
        raise ValueError(f'theme must be "dark" or "light", not {o["theme"]!r}')
    if o["language"] not in LANGUAGES:
        raise ValueError(f"language must be one of {', '.join(LANGUAGES)}, not {o['language']!r}")
    if o["qr_to_web"] and not o["web_url"]:
        raise ValueError("qr_to_web needs web_url (where the web deck will be published)")
    fonts, mainfont, monofont = o["fonts"], None, None
    if isinstance(fonts, dict):
        mainfont, monofont, fonts = fonts.get("main"), fonts.get("mono"), "system"
    if fonts not in FONTS:
        raise ValueError(f"fonts must be one of {', '.join(FONTS)} or a dict, not {fonts!r}")
    numbers = {True: "n/N", False: "none", "n/N": "n/N", "n": "n", "none": "none"}.get(o["slide_numbers"])
    if numbers is None:
        raise ValueError(f'slide_numbers must be True, False, "n/N" or "n", not {o["slide_numbers"]!r}')
    os.makedirs(os.path.join(deck, "figs"), exist_ok=True)

    # logos and palette
    tl, hl, fl, side = _logos(o["logo"], o["logo_mark"], o["logo_position"], deck, o["copy_logos"])
    logo_abs = [os.path.join(deck, f) if not os.path.isabs(f) else f for f in tl + hl + fl]
    p = _resolve_palette(o["palette"], o["palette_json"], o["main_color"], o["title_color"], o["header_color"],
                         o["theme"], logo_abs)
    if o["theme"] and o["theme"] != p.theme and o["palette"] is None and o["palette_json"] is None:
        p = _palette(main=p.main, theme=o["theme"])
    p.save(os.path.join(deck, "palette.json"))
    from . import install_theme
    install_theme(deck)

    # preamble
    babel, names = LANGUAGES[o["language"]]
    short = o["short_title"] if o["short_title"] is not None else o["title"]
    footer = "auto" if o["footer"] is None else ("none" if o["footer"] is False else _tex_escape(o["footer"]))
    keys = [p.tex()[len(r"\splinxset{"):-1],
            f"venue={{{_tex_escape(o['event'])}}}", f"date={{{_tex_escape(o['date'])}}}",
            f"short title={{{_tex_escape(short)}}}", f"affiliation={{{_tex_escape(o['affiliation'])}}}",
            f"footer={{{footer}}}", f"slide numbers={numbers}",
            f"section slides={'true' if o['section_slides'] else 'false'}",
            f"section numbers={'true' if o['section_numbers'] else 'false'}",
            f"progress={'true' if o['progress'] else 'false'}", f"cards={o['cards']}", f"bullets={o['bullets']}"]
    if o["dense"]:
        keys.append("dense")
    if tl:
        keys.append(f"title logos={{{','.join(tl)}}}")
    if hl:
        keys += [f"header logos={{{','.join(hl)}}}", f"header logo side={side}"]
    if fl:
        keys.append(f"footer logos={{{','.join(fl)}}}")
    title_art = None
    if o["title_art"]:
        title_art = _logo_file(o["title_art"], deck, True, set())
        keys.append(f"title art={{{title_art}}}")
    if o["qr_to_web"]:
        keys.append(f"qr={{{o['web_url']}}}")
    if names:
        keys.append("names={" + ", ".join(f"{k}={{{v}}}" for k, v in names.items()) + "}")
    if mainfont:
        keys.append(f"main font={{{mainfont}}}")
    if monofont:
        keys.append(f"mono font={{{monofont}}}")
    preamble = ["% The deck's settings: the theme, its palette and the text around the slides (made by sx.deck.new;",
                "% edit freely). The palette is palette.json; python -m splinx deck palette writes others.",
                rf"\usetheme[style={o['style']},fonts={fonts},mode={p.theme}]{{splinx}}"]
    if babel:
        preamble.append(rf"\usepackage[{babel}]{{babel}}")
    preamble += [r"\splinxset{", *[f"  {k}," for k in keys], "}",
                 rf"\author{{{_tex_escape(o['presenter'])}}}",
                 rf"\title{{{_tex_escape(o['title'])}}}",
                 rf"\subtitle{{{_tex_escape(o['subtitle'])}}}", "",
                 "% shorthands", r"\newcommand{\R}{\mathbb{R}}", r"\newcommand{\N}{\mathbb{N}}",
                 r"\newcommand{\E}{\mathbb{E}}", r"\newcommand{\diff}{\,\mathrm{d}}",
                 r"\DeclareMathOperator*{\argmin}{argmin}", r"\DeclareMathOperator*{\argmax}{argmax}"]
    if o["bibliography"]:
        preamble += [r"\usepackage[numbers]{natbib}", r"\bibliographystyle{plainnat}",
                     r"\renewcommand{\bibfont}{\scriptsize}", r"\setlength{\bibsep}{2pt}"]
    _write(deck, "preamble.tex", "\n".join(preamble) + "\n")

    # bibliography
    bib = None
    if o["bibliography"]:
        bib = "refs.bib"
        if isinstance(o["bibliography"], (str, os.PathLike)):
            shutil.copyfile(os.path.expanduser(str(o["bibliography"])), os.path.join(deck, bib))
        else:
            _write(deck, bib, _SAMPLE_BIB)

    # the sample animation
    rendered, frames = False, 0
    if o["sample"]:
        _write(deck, os.path.join("figs", "intro.py"), _SAMPLE_SCRIPT)
        if o["render_sample"]:
            rendered, frames = _render_sample(deck)
    closing_fig = "figs/intro-final.pdf" if rendered else None
    if not rendered and o["slides"] is None:
        _placeholder(os.path.join(deck, "figs", "placeholder.pdf"), p)

    # main.tex
    names_all = {"contents": "Contents", "references": "References", **names}
    main = _main_tex(o, ASPECTS[o["aspect"]], closing_fig, bib, names_all)
    _write(deck, "main.tex", main)
    added = []
    if o["slides"]:
        from .frames import add_slides
        added = add_slides(deck, o["slides"])

    # build settings, Makefile, build.py, .gitignore
    cfg = {"main": "main.tex", "slug": _slug(o["title"]), "title": o["title"], "subtitle": o["subtitle"],
           "presenter": o["presenter"], "affiliation": o["affiliation"], "event": o["event"], "date": o["date"],
           "venue": " · ".join(x for x in (o["affiliation"], o["event"]) if x), "aspect": o["aspect"],
           "handout": bool(o["handout"]), "web": bool(o["web"]), "web_url": o["web_url"],
           "logos": {"title": tl, "header": hl, "footer": fl, "side": side}, "slide_numbers": numbers,
           "palette": "palette.json", "language": o["language"]}
    _write(deck, "deck.json", json.dumps(cfg, indent=1, ensure_ascii=False) + "\n")
    _write(deck, "Makefile", _MAKEFILE)
    _write(deck, "build.py", _BUILD_PY)
    _write(deck, ".gitignore", _GITIGNORE)
    files = sorted(os.path.relpath(os.path.join(r, f), deck) for r, _, fs in os.walk(deck) for f in fs
                   if ".splinx" not in r)
    return {"dir": deck, "files": files, "palette": p, "logos": cfg["logos"], "sample_rendered": rendered,
            "sample_frames": frames, "config": cfg, "slides": added}


def _write(deck, rel, text):
    path = os.path.join(deck, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(text)
    return path


def _placeholder(path, p):
    """A quiet stand-in figure (until figs/intro.py is run): a ring of dots in the palette's colours."""
    import math

    from PIL import Image, ImageDraw
    im = Image.new("RGB", (480, 300), p.bg)
    d = ImageDraw.Draw(im)
    for k in range(48):
        a = 2 * math.pi * k / 48
        x, y = 240 + 95 * math.cos(a), 150 + 95 * math.sin(a)
        d.ellipse([x - 4, y - 4, x + 4, y + 4], fill=p.figure[k % 2] if p.figure else p.main)
    im.save(path, "PDF", resolution=144.0)


def _render_sample(deck) -> tuple:
    """Run figs/intro.py in a fresh interpreter; (rendered, frames)."""
    env = dict(os.environ)
    here = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    env["PYTHONPATH"] = here + (os.pathsep + env["PYTHONPATH"] if env.get("PYTHONPATH") else "")
    try:
        r = subprocess.run([sys.executable, os.path.join("figs", "intro.py")], cwd=deck, env=env,
                           capture_output=True, text=True, timeout=900)
    except (OSError, subprocess.TimeoutExpired):
        return False, 0
    man = os.path.join(deck, "figs", "intro.slides.json")
    if r.returncode != 0 or not os.path.exists(man):
        return False, 0
    n = json.load(open(man))["frames"]
    shutil.copyfile(os.path.join(deck, "figs", f"intro-{n}.pdf"), os.path.join(deck, "figs", "intro-final.pdf"))
    return True, n


def _main_tex(o, aspect, closing_fig, bib, names) -> str:
    T = []
    T.append(rf"\documentclass[aspectratio={aspect},{int(o['font_size'])}pt]{{beamer}}")
    T.append(r"\input{preamble}")
    T.append("")
    T.append(r"\begin{document}")
    T.append("")
    T.append(r"\begin{frame}[plain]")
    T.append(r"  \titlepage")
    T.append(r"\end{frame}")
    if o["toc"]:
        T.append("")
        T.append(r"\tocframe")
    from .frames import MARKER
    if o["slides"] is not None:
        T.append("")
        T.append(MARKER)
    else:
        T.append(r"""
% ------------------------------------------------------------------ the one idea
\begin{frame}{The one idea of this lecture}
  \begin{columns}[c,onlytextwidth]
    \begin{column}{0.44\textwidth}
      \begin{itemize}
        \item State the question in one sentence; the \key{key word} carries it.
        \item Every claim gets a picture: the animation on the right steps with each click.
        \item In the handout it shows its last frame; on the web it plays as a video.
      \end{itemize}
    \end{column}
    \begin{column}{0.54\textwidth}
      \centering
      \IfFileExists{figs/intro-slides.tex}{\input{figs/intro-slides}}{\fbox{\parbox{0.9\linewidth}{\centering\small
        Run \texttt{python figs/intro.py} to draw the sample animation.}}}\\[2pt]
      \muted{\footnotesize Noise carried onto a ring along the optimal transport plan (figs/intro.py).}
    \end{column}
  \end{columns}
\end{frame}

\section{Results}

\begin{frame}{A theorem and its definitions}
  \begin{columns}[T,onlytextwidth]
    \begin{column}{0.49\textwidth}
      \begin{definition}[Flow]
        A vector field $u:\R^d\times[0,1]\to\R^d$ defines the ODE $\tfrac{\diff}{\diff t}X_t=u_t(X_t)$; its
        \key{flow} $\psi_t$ maps $X_0$ to $X_t$.
      \end{definition}
      \begin{theorem}[existence and uniqueness]
        If $u$ is $C^1$ with bounded derivative, the ODE has a unique solution and each $\psi_t$ is a
        diffeomorphism.
      \end{theorem}
    \end{column}
    \begin{column}{0.49\textwidth}
      \begin{proofcard}
        Picard--Lindel\"of on $[0,1]$; the bound on $Du$ keeps solutions from leaving in finite time.
      \end{proofcard}
      \begin{ideacard}
        Cards are numbered together: Definition 1, Theorem 2, \dots; \texttt{thmcard} takes a free title.
      \end{ideacard}
    \end{column}
  \end{columns}
\end{frame}

\begin{frame}{The full proof}
  \begin{prooflayout}{__FIG__}{the picture to keep in mind}
    \begin{derivation}
      \stepnode{a}{1}{at (0,0)}{Write the solution as a fixed point: $X_t = x_0 + \int_0^t u_s(X_s)\diff s$.}
      \stepnode{b}{2}{[right=of a]}{The map is a contraction on $C([0,\tau])$ for small $\tau$.}
      \stepnode[goal]{c}{3}{[below=of a]}{Banach's fixed point gives one solution; repeat to reach $t=1$.}
      \draw[flow] (a) -- (b);
      \draw[flow] (b.south) |- (c.east);
    \end{derivation}
  \end{prooflayout}
\end{frame}""")
        T[-1] = T[-1].replace("__FIG__", closing_fig or "figs/placeholder.pdf")
        T.append("")
        T.append(MARKER)
    if bib:
        T.append(rf"""
\begin{{frame}}{{{names['references']}}}
  \nocite{{*}}
  \bibliography{{{bib[:-4]}}}
\end{{frame}}""")
    if o["closing"]:
        T.append("")
        if closing_fig:
            T.append(rf"\closingslide[{_tex_escape(o['title'])}]{{{closing_fig}}}")
        else:
            T.append(r"\IfFileExists{figs/intro-final.pdf}{\closingslide{figs/intro-final.pdf}}{}")
    if o["thanks"]:
        contact = _tex_escape(o["contact"]) if o["contact"] else ""
        T.append("")
        T.append(rf"\thanksslide[{contact}]")
    T.append("")
    T.append(r"\end{document}")
    return "\n".join(T) + "\n"


_SAMPLE_SCRIPT = '''"""The deck's sample animation: noise carried onto a ring along the optimal transport plan, in three slides.

    python figs/intro.py        (from the deck's folder; needs Splinx)

sx.slide marks where each slide begins; Anim.beamer writes figs/intro-1.pdf ... and figs/intro-slides.tex with the
\\\\janim call main.tex inputs: the PDF steps through the slides, the handout shows the last frame, the web build plays
every frame as a video. The colours come from the deck's palette.json (sx.deck.use).
"""
import os

from splinx import draw as sx
import splinx.math as sm
import splinx.math.prob as sp

HERE = os.path.dirname(os.path.abspath(__file__))
sx.deck.use(sx.deck.palette(os.path.join(HERE, "..", "palette.json")))
sx.QUIET = True
t = sm.math_theme()
W, H = 480, 300
P = sx.Plot(0, 0, W, H, (-4.0, 4.0), (-2.5, 2.5))

noise = sp.Cloud.gaussian(160, mean=(-1.9, 0.0), std=0.55, seed=3)
ring = sp.Cloud.ring(160, 1.15, 0.05, center=(1.9, 0.0), seed=5)
plan = sp.ot_exact(noise, ring)
lines = sp.CouplingLines(P, plan, progress=0.0)
mc = sp.McCann(P, plan, r=1.6)

sx.background(t.bg)
sx.slide("noise")
sx.play(sx.FadeIn(lambda: sp.particles(P, noise.x, r=1.6, color=t.sky)), duration=0.8)
sx.add(lines)                 # nothing to see yet: the plan grows on the next slide
sx.slide("the plan")
sx.play(lines.grow(), duration=1.4)
sx.slide("transport")
sx.play(lines.fade(0.25), sx.FadeIn(mc), duration=0.4)
sx.play(mc.to(1.0), duration=1.8, ease="in_out")

a = sx.Anim("intro", W, H, fps=15)
a.beamer(HERE, tex_dir="figs", overlays="slides", workers=2)
'''

_SAMPLE_BIB = r"""@article{lipman2023flow,
  title   = {Flow Matching for Generative Modeling},
  author  = {Lipman, Yaron and Chen, Ricky T. Q. and Ben-Hamu, Heli and Nickel, Maximilian and Le, Matt},
  journal = {International Conference on Learning Representations},
  year    = {2023}
}
@book{villani2009optimal,
  title     = {Optimal Transport: Old and New},
  author    = {Villani, C{\'e}dric},
  publisher = {Springer},
  year      = {2009}
}
"""

_MAKEFILE = """# make: the PDF, the handout and the web deck (python -m splinx deck build .); make pdf: the PDF only.
PY ?= python3
all:
\t$(PY) -m splinx deck build .
pdf:
\t$(PY) -m splinx deck build . --only pdf
handout:
\t$(PY) -m splinx deck build . --only handout
web:
\t$(PY) -m splinx deck build . --only web
figs:
\t$(PY) figs/intro.py
clean:
\trm -rf build tmp *.aux *.log *.nav *.out *.snm *.toc *.vrb *.pagemap *.anim
.PHONY: all pdf handout web figs clean
"""

_BUILD_PY = '''"""Build this deck: python build.py [--only pdf|handout|web].

Uses Splinx (python -m splinx deck build) when it is installed; without it, compiles main.tex with tectonic (or
latexmk) into build/.
"""
import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
try:
    from splinx.deck.builder import main
except ImportError:
    main = None
if main is not None:
    main([HERE] + sys.argv[1:])
else:
    os.makedirs(os.path.join(HERE, "build"), exist_ok=True)
    if shutil.which("tectonic"):
        cmd = ["tectonic", "-X", "compile", "--keep-intermediates", "--outdir", "build", "main.tex"]
    else:
        cmd = ["latexmk", "-xelatex", "-outdir=build", "main.tex"]
    sys.exit(subprocess.call(cmd, cwd=HERE))
'''

_GITIGNORE = """build/
tmp/
figs/.splinx/
*-handout.tex
*-web.tex
*.aux
*.log
*.nav
*.out
*.snm
*.toc
*.vrb
*.pagemap
*.anim
*.pdf
!logos/*.pdf
!figs/*.pdf
"""

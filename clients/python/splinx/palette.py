"""Palettes as named colours, the house style, and SVG that follows a web page's light or dark theme.

A palette gives colours names, so a figure says ``pal.navy`` rather than a hex code and a whole deck or site can
change colour in one file. This module reads palettes and the house style that agents follow, and rewrites SVG so
that a drawing placed in a web page follows its theme; :func:`splinx.draw.use_palette` applies the same mapping to
figures as they are written.

``Palette.load(path)`` reads either a flat ``{"name": "#rrggbb"}`` file or a design-system file with an ink, a
paper and ``accents: {name: {light, dark}}`` (like a site's ``design/palette.json``). Colours are attributes:
``pal.navy``, ``pal.ink``; ``pal.dark()`` is the same palette with the dark values.

``style_profile()`` reads the house style agents work with (``style.json`` in Splinx's support folder: named palette
colours, backgrounds, fonts, what to avoid, rules; Preferences › Agent Style edits it); ``Palette.profile()`` is its
palette and backgrounds as a :class:`Palette`.

``pal.themed_svg(svg)`` rewrites an SVG so its accent colours become ``var(--c-<name>)`` and its ink becomes
``currentColor``: placed in a web page, the drawing follows the page's theme.
"""
from __future__ import annotations

import json
import os
import re
import sys
from dataclasses import dataclass, field
from pathlib import Path

__all__ = ["Palette", "StyleProfile", "style_profile", "profile_path"]

_HEX = re.compile(r"#[0-9A-Fa-f]{6}")


def profile_path() -> Path | None:
    """Return the path of the house style file.

    It is ``$SPLINX_STYLE``, else ``style.json`` in ``$SPLINX_SUPPORT_DIR``, else in
    Splinx's support folder (``~/Library/Application Support/Splinx`` on macOS, ``%APPDATA%\\Splinx`` on Windows,
    ``$XDG_CONFIG_HOME/splinx`` or ``~/.config/splinx`` elsewhere)."""
    if os.environ.get("SPLINX_STYLE"):
        return Path(os.environ["SPLINX_STYLE"]).expanduser()
    if os.environ.get("SPLINX_SUPPORT_DIR"):
        return Path(os.environ["SPLINX_SUPPORT_DIR"]).expanduser() / "style.json"
    home = Path.home()
    if sys.platform == "darwin":
        base = home / "Library" / "Application Support" / "Splinx"
    elif sys.platform.startswith("win"):
        base = Path(os.environ["APPDATA"]) / "Splinx" if os.environ.get("APPDATA") else None
    else:
        base = Path(os.environ.get("XDG_CONFIG_HOME") or home / ".config") / "splinx"
    return base / "style.json" if base else None


@dataclass
class StyleProfile:
    """The house style that agents work with, with named colours, fonts, things to avoid and rules.

    It holds ``palette`` and ``backgrounds`` (``{name: "#RRGGBB"}``), ``fonts`` (``{role: font}``), ``avoid`` and
    ``rules`` (lists of sentences), and the file it came from (None: no file, everything empty)."""
    palette: dict = field(default_factory=dict)
    backgrounds: dict = field(default_factory=dict)
    fonts: dict = field(default_factory=dict)
    avoid: list = field(default_factory=list)
    rules: list = field(default_factory=list)
    path: Path | None = None

    def colors(self) -> "Palette":
        """Return the palette and the backgrounds as one :class:`Palette` (``pal.navy``, ``pal.night``)."""
        return Palette({**self.palette, **self.backgrounds})


def style_profile(path: str | Path | None = None) -> StyleProfile:
    """Read the house style in ``path`` (default :func:`profile_path`); a missing or unreadable file gives an empty one."""
    p = Path(path) if path is not None else profile_path()
    try:
        data = json.loads(p.read_text()) if p is not None else {}
    except (OSError, ValueError):
        return StyleProfile()
    if not isinstance(data, dict):
        return StyleProfile()

    def colours(v):
        return {k: c.upper() for k, c in (v or {}).items() if isinstance(c, str) and _HEX.fullmatch(c)} if isinstance(v, dict) else {}

    def strings(v):
        if isinstance(v, str):
            return [v] if v.strip() else []
        return [s for s in v if isinstance(s, str) and s.strip()] if isinstance(v, list) else []

    fonts = data.get("fonts") if isinstance(data.get("fonts"), dict) else {}
    return StyleProfile(colours(data.get("palette")), colours(data.get("backgrounds")),
                        {k: v for k, v in fonts.items() if isinstance(v, str)}, strings(data.get("avoid")),
                        strings(data.get("rules")), p)


class Palette:
    """Named colours, read as attributes (``pal.navy``, ``pal.ink``), with optional dark values for a dark theme."""

    def __init__(self, colors: dict[str, str], dark: dict[str, str] | None = None, ink: str | None = None):
        self._colors = {k: v.upper() for k, v in colors.items()}
        self._dark = {k: v.upper() for k, v in (dark or {}).items()}
        self.ink = (ink or self._colors.get("ink") or "#000000").upper()

    @classmethod
    def load(cls, path: str | Path) -> "Palette":
        data = json.loads(Path(path).read_text())
        if "accents" in data:
            light = {k: v["light"] for k, v in data["accents"].items()}
            dark = {k: v["dark"] for k, v in data["accents"].items() if "dark" in v}
            for k in ("paper", "night", "moon"):
                if isinstance(data.get(k), str):
                    light[k] = data[k]
            return cls(light, dark, data.get("ink"))
        flat = {k: v for k, v in data.items() if isinstance(v, str) and re.fullmatch(r"#[0-9A-Fa-f]{6}", v)}
        return cls(flat, ink=flat.get("ink"))

    @classmethod
    def profile(cls, path: str | Path | None = None) -> "Palette":
        """Return the house style's palette and backgrounds as a palette, by name.

        For example ``Palette.profile().navy``; see :func:`style_profile`."""
        return style_profile(path).colors()

    def __getattr__(self, name):
        try:
            return self.__dict__["_colors"][name]
        except KeyError:
            raise AttributeError(f"palette has no colour {name!r} (has: {', '.join(self.__dict__['_colors'])})") from None

    def __getitem__(self, name):
        return self._colors[name]

    def names(self) -> list[str]:
        return list(self._colors)

    def dark(self) -> "Palette":
        """Return the palette with each accent's dark value (accents without one keep their colour)."""
        return Palette({k: self._dark.get(k, v) for k, v in self._colors.items()}, ink=self.ink)

    def themed_svg(self, svg: str, ink_to_current: bool = True) -> str:
        """Rewrite an SVG so that it follows a web page's theme.

        ``fill``, ``stroke`` and ``stop-color`` values in this palette become ``var(--c-<name>)``, and the ink
        becomes ``currentColor``."""
        by_hex = {v: k for k, v in self._colors.items()}
        for k, v in self._dark.items():
            by_hex.setdefault(v, k)
        attr_re = re.compile(r'\s(fill|stroke|stop-color)="(#[0-9A-Fa-f]{6})"')

        def tag(m):
            t = m.group(0)
            css = []

            def sub(a):
                attr, hexv = a.group(1), a.group(2).upper()
                if ink_to_current and hexv == self.ink:
                    return f' {attr}="currentColor"'
                name = by_hex.get(hexv)
                if not name:
                    return a.group(0)
                css.append(f"{attr}:var(--c-{name})")
                return ""

            t = attr_re.sub(sub, t)
            if not css:
                return t
            if ' style="' in t:
                return t.replace(' style="', f' style="{";".join(css)};', 1)
            end = -2 if t.endswith("/>") else -1
            return t[:end] + f' style="{";".join(css)}"' + t[end:]

        return re.sub(r"<[a-zA-Z][^<>]*>", tag, svg)

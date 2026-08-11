"""Palettes as named colours, and SVG that follows a page's light / dark theme.

``Palette.load(path)`` reads either a flat ``{"name": "#rrggbb"}`` file or a design-system file with an ink, a
paper and ``accents: {name: {light, dark}}`` (like a site's ``design/palette.json``). Colours are attributes:
``pal.navy``, ``pal.ink``; ``pal.dark()`` is the same palette with the dark values.

``pal.themed_svg(svg)`` rewrites an SVG so its accent colours become ``var(--c-<name>)`` and its ink becomes
``currentColor``: placed in a web page, the drawing follows the page's theme.
"""
from __future__ import annotations

import json
import re
from pathlib import Path

__all__ = ["Palette"]


class Palette:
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
        """The palette with each accent's dark value (accents without one keep their colour)."""
        return Palette({k: self._dark.get(k, v) for k, v in self._colors.items()}, ink=self.ink)

    def themed_svg(self, svg: str, ink_to_current: bool = True) -> str:
        """``fill`` / ``stroke`` / ``stop-color`` in this palette → ``var(--c-<name>)``; the ink → ``currentColor``."""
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

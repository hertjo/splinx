"""Examples for the svgFilter.* commands (Effect › SVG Filters)."""

STAR = {"cx": 160, "cy": 100, "radius1": 70, "radius2": 32, "points": 5, "appearance": {"fill": "#3B5BDB", "stroke": None}}
RIPPLE = ('<filter id="Wobble" x="-10%" y="-10%" width="120%" height="120%" color-interpolation-filters="sRGB">'
          '<feTurbulence type="fractalNoise" baseFrequency="0.03" numOctaves="2" seed="4"/>'
          '<feDisplacementMap in="SourceGraphic" scale="14" xChannelSelector="R" yChannelSelector="G"/></filter>')

FIXTURES = {
    "svgfilter-star": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("star", "shape.star", STAR),
    ],
}
FIXTURE_NOTES = {"svgfilter-star": "a blue star, selected"}

EXAMPLES = {
    "svgFilter.apply": {"title": "A bevel on a star", "fixture": "svgfilter-star", "calls": [
        ("svgFilter.apply", {"name": "Bevel", "scale": 2})]},
    "svgFilter.list": {"title": "The filters the menu lists", "picture": False, "calls": [
        ("svgFilter.list", {})]},
    "svgFilter.define": {"title": "A filter of your own, then applied", "fixture": "svgfilter-star", "calls": [
        ("svgFilter.define", {"xml": RIPPLE}),
        ("svgFilter.apply", {"name": "Wobble"})]},
    "svgFilter.delete": {"title": "Delete a filter of the document", "picture": False, "calls": [
        ("svgFilter.define", {"xml": RIPPLE}),
        ("svgFilter.delete", {"name": "Wobble"})]},
    "svgFilter.import": {"title": "The filters of SVG text", "picture": False, "calls": [
        ("svgFilter.import", {"svg": f'<svg xmlns="http://www.w3.org/2000/svg"><defs>{RIPPLE}</defs></svg>'})]},
}

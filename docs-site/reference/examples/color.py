"""Examples for the color.* commands (colour harmonies, conversion, gamut and separations)."""

EXAMPLES = {
    "color.harmony": {"title": "A triad from a blue", "picture": False, "calls": [
        ("color.harmony", {"color": "#3B5BDB", "rule": "triad", "steps": 2})]},
    "color.convert": {"title": "An RGB colour in CMYK", "picture": False, "calls": [
        ("color.convert", {"color": "#1EAAF3", "to": "cmyk"})]},
    "color.gamutCheck": {"title": "Colours that can't be printed", "picture": False, "calls": [
        ("color.gamutCheck", {"colors": ["#00FF00", "#3B5BDB", "#F08C00"]})]},
    "color.plates": {"title": "The separation plates", "picture": False, "calls": [
        ("swatch.new", {"name": "Brand spot", "color": {"c": 90, "m": 60, "y": 0, "k": 0}, "spot": True}),
        ("color.plates", {})]},
}

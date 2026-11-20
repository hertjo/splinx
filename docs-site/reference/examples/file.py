"""Examples for the file.* commands. Files are written to /tmp, never to your own folders."""

FIXTURES = {
    # a saved document, so Revert has a file to go back to
    "file-saved": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("rect", "shape.rectangle", {"x": 40, "y": 50, "width": 100, "height": 70}),
        (None, "paint.setFill", {"color": "#3B5BDB"}),
        (None, "document.save", {"path": "/tmp/sx-docs-saved.splinx"}),
    ],
    # a small bar chart, to save as SVG and open again
    "file-chart": [
        (None, "file.new", {"width": 320, "height": 200}),
        (None, "shape.rectangle", {"x": 60, "y": 110, "width": 40, "height": 60, "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        (None, "shape.rectangle", {"x": 130, "y": 60, "width": 40, "height": 110, "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        (None, "shape.rectangle", {"x": 200, "y": 85, "width": 40, "height": 85, "appearance": {"fill": "#F08C00", "stroke": None}}),
        (None, "shape.line", {"x1": 40, "y1": 170, "x2": 270, "y2": 170, "appearance": {"stroke": "#1B2A6B", "width": 2}}),
        (None, "text.create", {"x": 60, "y": 40, "text": "Yield per run", "size": 16, "appearance": {"fill": "#1B2A6B"}}),
        (None, "select.set", {"ids": []}),
    ],
    # a page layout to keep as a template: a header band, a title and a frame for the figure
    "file-layout": [
        (None, "file.new", {"width": 320, "height": 200}),
        (None, "shape.rectangle", {"x": 0, "y": 0, "width": 320, "height": 44, "appearance": {"fill": "#1B2A6B", "stroke": None}}),
        (None, "text.create", {"x": 20, "y": 29, "text": "Title", "size": 18, "appearance": {"fill": "#FFFFFF"}}),
        (None, "shape.rectangle", {"x": 20, "y": 62, "width": 280, "height": 118,
                                   "appearance": {"fill": "#F1F3F5", "stroke": "#ADB5BD", "width": 1, "dash": [4, 3]}}),
        (None, "select.set", {"ids": []}),
    ],
}
FIXTURE_NOTES = {"file-saved": "a document with a blue rectangle, saved as /tmp/sx-docs-saved.splinx",
                 "file-chart": "a small bar chart with a title",
                 "file-layout": "a page layout: a navy header with a title and a dashed frame for the figure"}

EXAMPLES = {
    "file.new": {"title": "A new A5 landscape document", "fixture": "none", "calls": [
        ("file.new", {"name": "Poster", "width": "210 mm", "height": "148 mm", "units": "Millimeters"}),
        ("shape.rectangle", {"x": 20, "y": 20, "width": 555, "height": 380, "radius": 12,
                             "appearance": {"fill": "#DDEFFA", "stroke": "#3B5BDB", "width": 2}})]},
    "file.close": {"title": "Close the second of two documents", "picture": False, "calls": [
        ("file.new", {"name": "Draft", "width": 320, "height": 200}),
        ("file.close", {"index": 1})]},
    "file.closeAll": {"title": "Close every open document", "picture": False, "calls": [
        ("file.new", {"name": "Second", "width": 320, "height": 200}),
        ("file.closeAll", {})]},
    "file.documentColorMode": {"title": "Convert a document to CMYK", "fixture": "shapes", "calls": [
        ("file.documentColorMode", {"mode": "cmyk"})]},
    "file.info": {"title": "Set the title, author and keywords", "picture": False, "calls": [
        ("file.info", {"title": "Results", "author": "A. Author", "keywords": ["figure", "results"],
                       "copyrightStatus": "copyrighted", "copyrightNotice": "© 2026 A. Author"}),
        ("file.info", {})]},
    "file.newPresets": {"title": "The print presets", "picture": False, "calls": [
        ("file.newPresets", {"category": "Print"})]},
    "file.newPresets.save": {"title": "Save a square document size", "picture": False, "calls": [
        ("file.newPresets.save", {"name": "Square 600", "width": 600, "height": 600, "units": "Pixels"})]},
    "file.newPresets.delete": {"title": "Delete a saved document size", "picture": False, "calls": [
        ("file.newPresets.save", {"name": "Square 600", "width": 600, "height": 600, "units": "Pixels"}),
        ("file.newPresets.delete", {"name": "Square 600"})]},
    "file.place": {"title": "Place an exported picture", "fixture": "shapes", "calls": [
        ("file.export", {"path": "/tmp/sx-docs-picture.png", "scale": 1}),
        ("file.new", {"width": 320, "height": 200}),
        ("file.place", {"path": "/tmp/sx-docs-picture.png", "rect": [20, 20, 280, 160]})]},
    "file.place.info": {"title": "What a picture would place as", "fixture": "shapes", "picture": False, "calls": [
        ("file.export", {"path": "/tmp/sx-docs-picture.png", "scale": 2}),
        ("file.place.info", {"path": "/tmp/sx-docs-picture.png"})]},
    "file.place.queue": {"title": "Load the place cursor with a picture", "fixture": "shapes", "picture": False,
                         "calls": [
        ("file.export", {"path": "/tmp/sx-docs-picture.png", "scale": 1}),
        ("file.place.queue", {"paths": ["/tmp/sx-docs-picture.png"]})]},
    "file.open": {"title": "Save a chart as SVG and open the file", "fixture": "file-chart", "calls": [
        ("file.export", {"path": "/tmp/sx-docs-chart.svg"}),
        ("file.open", {"path": "/tmp/sx-docs-chart.svg"})]},
    "file.save": {"title": "Save as a Splinx document", "fixture": "shapes", "picture": False, "calls": [
        ("file.save", {"path": "/tmp/sx-docs-shapes.splinx"})]},
    "file.saveAs": {"title": "Save as SVG under a new name", "fixture": "shapes", "picture": False, "calls": [
        ("file.saveAs", {"path": "/tmp/sx-docs-shapes.svg"})]},
    "file.saveCopy": {"title": "Save a PDF copy", "fixture": "shapes", "picture": False, "calls": [
        ("file.saveCopy", {"path": "/tmp/sx-docs-shapes copy.pdf"})]},
    "file.saveAsTemplate": {"title": "Save as a template file", "fixture": "shapes", "picture": False, "calls": [
        ("file.saveAsTemplate", {"path": "/tmp/sx-docs-shapes.sxtemplate"})]},
    "file.newFromTemplate": {"title": "Start a new document from a page-layout template", "fixture": "file-layout",
                             "calls": [
        ("file.saveAsTemplate", {"path": "/tmp/sx-docs-layout.sxtemplate"}),
        ("file.newFromTemplate", {"path": "/tmp/sx-docs-layout.sxtemplate"})]},
    "file.revert": {"title": "Go back to the saved file", "fixture": "file-saved", "calls": [
        ("shape.ellipse", {"x": 180, "y": 50, "width": 80, "height": 80}),
        ("file.revert", {"confirmed": True})]},
    "file.formatOptions": {"title": "The options of SVG", "picture": False, "calls": [
        ("file.formatOptions", {"format": "svg"})]},
    "file.export": {"title": "Export a PNG at twice the size", "fixture": "shapes", "picture": False, "calls": [
        ("file.export", {"path": "/tmp/sx-docs-shapes.png", "scale": 2})]},
    "file.exportForScreens": {"title": "Export the artboard at 1x and 2x", "fixture": "shapes", "picture": False,
                              "calls": [
        ("file.exportForScreens", {"folder": "/tmp", "prefix": "sx-docs-",
                                   "formats": [{"format": "png", "scale": 1}, {"format": "png", "scale": 2}]})]},
    "file.package": {"title": "Package a document with its files", "fixture": "file-saved", "picture": False,
                     "calls": [
        ("file.package", {"folder": "/tmp", "name": "sx-docs-package"})]},
    "file.print": {"title": "Print to a PDF file", "fixture": "shapes", "picture": False, "calls": [
        ("file.print", {"path": "/tmp/sx-docs-print.pdf", "settings": {"media": "a4", "scaling": "fit"}})]},
}

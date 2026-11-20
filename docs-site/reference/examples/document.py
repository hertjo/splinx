"""Examples for the document.* commands. Files are written to /tmp, never to your own folders."""

EXAMPLES = {
    "document.activate": {"title": "Switch back to the first document", "fixture": "shapes", "calls": [
        ("file.new", {"name": "Notes", "width": 320, "height": 200}),
        ("text.create", {"x": 40, "y": 100, "text": "Notes", "size": 28}),
        ("document.activate", {"index": 0})]},
    "document.list": {"title": "The open documents", "fixture": "shapes", "picture": False, "calls": [
        ("file.new", {"name": "Notes", "width": 595, "height": 842}),
        ("document.list", {})]},
    "document.markSaved": {"title": "Mark a document as having no unsaved changes", "fixture": "shapes",
                           "picture": False, "calls": [
        ("document.markSaved", {})]},
    "document.inspect": {"title": "The layers, artboards and selection", "fixture": "shapes", "picture": False,
                         "calls": [("document.inspect", {})]},
    "document.node": {"title": "One object, in short", "fixture": "shapes", "picture": False, "calls": [
        ("document.node", {"id": "$circle", "summary": True})]},
    "document.json": {"title": "The whole document model", "fixture": "shapes", "picture": False, "calls": [
        ("document.json", {})]},
    "document.setUnits": {"title": "Work in millimetres", "picture": False, "calls": [
        ("document.setUnits", {"units": "Millimeters"})]},
    "document.sourceOf": {"title": "Where a script drew an object", "fixture": "shapes", "picture": False, "calls": [
        ("document.sourceOf", {"id": "$rect"})]},
    "document.objectsOf": {"title": "The objects a script line drew", "fixture": "shapes", "picture": False, "calls": [
        ("document.objectsOf", {"line": 4})]},
    "document.sourceLines": {"title": "How many objects each script line drew", "fixture": "shapes", "picture": False,
                             "calls": [("document.sourceLines", {})]},
    "document.open": {"title": "Open a PDF from its bytes, its text as outlines", "fixture": "text", "calls": [
        ("text.setRangeStyle", {"id": "$label", "size": 40, "fill": "#1B2A6B"}),
        ("pdf:dataBase64", "document.serialize", {"format": "pdf", "preserveEditing": False}),
        ("document.open", {"name": "figure.pdf", "dataBase64": "$pdf", "textAs": "outlines"})]},
    "document.serialize": {"title": "The document as SVG text", "fixture": "shapes", "picture": False, "calls": [
        ("document.serialize", {"format": "svg"})]},
    "document.export": {"title": "Export a JPEG on white", "fixture": "shapes", "picture": False, "calls": [
        ("document.export", {"path": "/tmp/sx-docs-shapes.jpg", "scale": 2, "quality": 90})]},
    "document.exportSelection": {"title": "Export only the circle", "fixture": "shapes", "picture": False, "calls": [
        ("select.set", {"ids": ["$circle"]}),
        ("document.exportSelection", {"path": "/tmp/sx-docs-circle.png", "scale": 2})]},
    "document.exportForScreens": {"title": "Export the artboard as PNG and SVG", "fixture": "shapes",
                                  "picture": False, "calls": [
        ("document.exportForScreens", {"folder": "/tmp", "prefix": "sx-docs-",
                                       "formats": [{"format": "png", "scale": 2}, {"format": "svg"}]})]},
    "document.formats": {"title": "The formats Splinx reads and writes", "picture": False, "calls": [
        ("document.formats", {})]},
    "document.pdfInfo": {"title": "The pages of a PDF", "fixture": "shapes", "picture": False, "calls": [
        ("document.exportPdf", {"path": "/tmp/sx-docs-shapes.pdf"}),
        ("document.pdfInfo", {"path": "/tmp/sx-docs-shapes.pdf"})]},
    "document.exportForOffice": {"title": "A 300 ppi PNG for slides", "fixture": "shapes", "picture": False, "calls": [
        ("document.exportForOffice", {"path": "/tmp/sx-docs-slide.png", "ppi": 300})]},
    "document.exportSettings": {"title": "The settings of the last export for screens", "fixture": "shapes",
                                "picture": False, "calls": [
        ("document.exportForScreens", {"folder": "/tmp", "prefix": "sx-docs-", "formats": [{"format": "png", "scale": 2}]}),
        ("document.exportSettings", {})]},
    "document.save": {"title": "Save a compressed document with a preview", "fixture": "shapes", "picture": False,
                      "calls": [
        ("document.save", {"path": "/tmp/sx-docs-shapes.splinx", "compress": True, "preview": True})]},
    "document.rasterEffectsSettings": {"title": "Raster effects at 300 ppi on white", "picture": False, "calls": [
        ("document.rasterEffectsSettings", {"resolution": "high", "background": "white"})]},
    "document.checkLayout": {"title": "Find a crossed label and a label half over a box",
                             "lint_ok": "the two faults are drawn on purpose, for the check to find",
                             "calls": [
        ("box", "shape.rectangle", {"x": 40, "y": 60, "width": 120, "height": 70,
                                    "appearance": {"fill": "#DDE3F5", "stroke": None}}),
        ("label", "text.create", {"x": 120, "y": 100, "text": "Half on the box", "size": 14}),
        ("axis", "path.create", {"anchors": [{"x": 30, "y": 160}, {"x": 290, "y": 160}],
                                 "appearance": {"fill": None, "stroke": "#16143C", "width": 1}}),
        ("note", "text.create", {"x": 200, "y": 165, "text": "time (s)", "size": 14}),
        ("document.checkLayout", {})]},
    "document.info": {"title": "What the document holds", "fixture": "shapes", "picture": False, "calls": [
        ("document.info", {"category": "objects"})]},
    "document.exportPdf": {"title": "Export a PDF/X-4 file", "fixture": "shapes", "picture": False, "calls": [
        ("document.exportPdf", {"path": "/tmp/sx-docs-shapes.pdf", "standard": "pdfX4"})]},
    "document.pdfSettings": {"title": "The settings a PDF export would use", "picture": False, "calls": [
        ("document.pdfSettings", {"preset": "Splinx Default", "compatibility": "1.4"})]},
    "document.setup": {"title": "A 9 pt bleed and a dark transparency grid", "picture": False, "calls": [
        ("document.setup", {"bleed": 9, "gridColors": "Dark"}),
        ("document.setup", {})]},
    "document.exportDxf": {"title": "Export a DXF drawing in millimetres", "fixture": "shapes", "picture": False,
                           "calls": [
        ("document.exportDxf", {"path": "/tmp/sx-docs-shapes.dxf", "unit": "mm"})]},
    "document.exportEps": {"title": "Export an EPS file without a preview", "fixture": "shapes", "picture": False,
                           "calls": [
        ("document.exportEps", {"path": "/tmp/sx-docs-shapes.eps", "previewFormat": "none"})]},
    "document.dxfInfo": {"title": "What a DXF drawing holds", "fixture": "shapes", "picture": False, "calls": [
        ("document.exportDxf", {"path": "/tmp/sx-docs-shapes.dxf"}),
        ("document.dxfInfo", {"path": "/tmp/sx-docs-shapes.dxf"})]},
    "document.exportForWeb": {"title": "Save a 32-colour GIF for the web", "fixture": "shapes", "picture": False,
                              "calls": [
        ("document.exportForWeb", {"path": "/tmp/sx-docs-shapes.gif", "format": "gif", "colors": 32})]},
    "document.exportForWeb.preview": {"title": "How large a JPEG would be", "fixture": "shapes", "picture": False,
                                      "calls": [
        ("document.exportForWeb.preview", {"format": "jpg", "quality": 70})]},
}

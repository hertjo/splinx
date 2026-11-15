"""Examples for the pdf.* commands (PDF presets). Files are written to /tmp."""

EXAMPLES = {
    "pdf.preset.list": {"title": "The PDF presets", "picture": False, "calls": [("pdf.preset.list", {})]},
    "pdf.preset.save": {"title": "Save a preset for small PDFs", "picture": False, "calls": [
        ("pdf.preset.save", {"name": "Small web PDF", "preset": "Splinx Default", "compatibility": "1.4",
                             "description": "Version 1.4 for older readers"})]},
    "pdf.preset.delete": {"title": "Delete a saved PDF preset", "picture": False, "calls": [
        ("pdf.preset.save", {"name": "Small web PDF"}),
        ("pdf.preset.delete", {"name": "Small web PDF"})]},
    "pdf.preset.export": {"title": "Write the saved presets to a file", "picture": False, "calls": [
        ("pdf.preset.save", {"name": "Small web PDF", "compatibility": "1.4"}),
        ("pdf.preset.export", {"path": "/tmp/sx-docs.sxpdfpresets"})]},
    "pdf.preset.import": {"title": "Add the presets of a file", "picture": False, "calls": [
        ("pdf.preset.save", {"name": "Small web PDF", "compatibility": "1.4"}),
        ("pdf.preset.export", {"path": "/tmp/sx-docs.sxpdfpresets"}),
        ("pdf.preset.delete", {"name": "Small web PDF"}),
        ("pdf.preset.import", {"path": "/tmp/sx-docs.sxpdfpresets"})]},
}

"""Examples for the clipboard.* commands: what Copy offers other apps, and what Paste takes from them."""

SVG = ('<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120">'
       '<circle cx="60" cy="60" r="50" fill="#1EAAF3"/>'
       '<rect x="35" y="35" width="50" height="50" fill="#3B5BDB"/></svg>')

EXAMPLES = {
    "clipboard.exportSvg": {"title": "The copied circle as SVG", "fixture": "shapes", "picture": False, "calls": [
        ("select.set", {"ids": ["$circle"]}),
        ("edit.copy", {}),
        ("clipboard.exportSvg", {})]},
    "clipboard.importSvg": {"title": "Paste SVG markup from another app", "calls": [
        ("clipboard.importSvg", {"svg": SVG, "center": [160, 100]}),
        ("edit.pasteInPlace", {})]},
    "clipboard.conflicts": {"title": "Swatch names that clash on paste", "fixture": "shapes", "picture": False,
                            "calls": [
        ("select.set", {"ids": ["$rect"]}),
        ("edit.copy", {}),
        ("clipboard.conflicts", {})]},
    "clipboard.exportPng": {"title": "The copied objects as a PNG", "fixture": "shapes", "picture": False, "calls": [
        ("select.set", {"ids": ["$circle"]}),
        ("edit.copy", {}),
        ("clipboard.exportPng", {"scale": 0.25})]},
    "clipboard.exportPdf": {"title": "The copied objects as a one-page PDF", "fixture": "shapes", "picture": False,
                            "calls": [
        ("select.set", {"ids": ["$rect"]}),
        ("edit.copy", {}),
        ("clipboard.exportPdf", {})]},
    "clipboard.exportText": {"title": "The copied label as plain text", "fixture": "text", "picture": False, "calls": [
        ("select.set", {"ids": ["$label"]}),
        ("edit.copy", {}),
        ("clipboard.exportText", {})]},
    "clipboard.flavours": {"title": "What Copy offers other apps", "fixture": "shapes", "picture": False, "calls": [
        ("select.set", {"ids": ["$rect", "$circle"]}),
        ("edit.copy", {}),
        ("clipboard.flavours", {})]},
    "clipboard.importImage": {"title": "Paste a picture copied as PNG", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$circle"]}),
        ("edit.copy", {}),
        ("png:dataBase64", "clipboard.exportPng", {"scale": 1}),
        ("clipboard.importImage", {"dataBase64": "$png", "center": [100, 150]}),
        ("edit.pasteInPlace", {})]},
    "clipboard.importText": {"title": "Paste two lines of text", "calls": [
        ("clipboard.importText", {"text": "First line\nSecond line", "center": [160, 100]}),
        ("edit.pasteInPlace", {})]},
    "clipboard.importPdf": {"title": "Paste a PDF copied in another app", "fixture": "shapes", "calls": [
        ("select.set", {"ids": ["$rect"]}),
        ("edit.copy", {}),
        ("pdf:dataBase64", "clipboard.exportPdf", {}),
        ("clipboard.importPdf", {"dataBase64": "$pdf", "center": [90, 160]}),
        ("edit.pasteInPlace", {})]},
    "clipboard.importEmf": {"title": "Paste a Windows metafile", "fixture": "shapes", "calls": [
        ("emf:dataBase64", "document.serialize", {"format": "emf"}),
        ("select.all", {}),
        ("edit.clear", {}),
        ("clipboard.importEmf", {"dataBase64": "$emf", "center": [160, 100]}),
        ("edit.pasteInPlace", {})]},
}

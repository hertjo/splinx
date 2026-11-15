"""Examples for the plugin.* commands. They install the example plug-in that comes with the Splinx sources
(crates/plugins/tests/fixtures/desaturate.wasm; the path is relative to the docs-site folder)."""

WASM = "../crates/plugins/tests/fixtures/desaturate.wasm"
PLUGIN = "org.splinx.example.desaturate"

EXAMPLES = {
    "plugin.list": {"title": "The installed plug-ins", "picture": False, "calls": [
        ("plugin.install", {"path": WASM}),
        ("plugin.list", {})]},
    "plugin.info": {"title": "A plug-in's parameters and defaults", "picture": False, "calls": [
        ("plugin.install", {"path": WASM}),
        ("plugin.info", {"id": PLUGIN})]},
    "plugin.run": {"title": "Desaturate the rectangle", "fixture": "shapes", "calls": [
        ("plugin.install", {"path": WASM}),
        ("plugin.run", {"id": PLUGIN, "params": {"amount": 100}, "ids": ["$rect"]})]},
    "plugin.install": {"title": "Install a WebAssembly plug-in", "picture": False, "calls": [
        ("plugin.install", {"path": WASM})]},
    "plugin.remove": {"title": "Uninstall a plug-in", "picture": False, "calls": [
        ("plugin.install", {"path": WASM}),
        ("plugin.remove", {"id": PLUGIN})]},
    "plugin.reload": {"title": "Install every plug-in in a folder", "picture": False, "calls": [
        ("plugin.reload", {"path": "../crates/plugins/tests/fixtures"})]},
}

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
    "plugin.inspect": {"title": "What a plug-in asks for, before installing it", "picture": False, "calls": [
        ("plugin.inspect", {"path": WASM})]},
    "plugin.grant": {"title": "Let a plug-in read objects but not change them", "picture": False, "calls": [
        ("plugin.install", {"path": WASM}),
        ("plugin.grant", {"id": PLUGIN, "grant": ["doc.read"]})]},
    "plugin.cancel": {"title": "Stop the plug-in run in progress", "picture": False, "calls": [
        ("plugin.cancel", {})]},
    "plugin.log": {"title": "The lines a plug-in's last run wrote", "picture": False, "calls": [
        ("plugin.install", {"path": WASM}),
        ("plugin.log", {"id": PLUGIN})]},
    "plugin.data": {"title": "A plug-in's settings and cache keys", "picture": False, "calls": [
        ("plugin.install", {"path": WASM}),
        ("plugin.data", {"id": PLUGIN})]},
    "plugin.clearData": {"title": "Clear a plug-in's cache", "picture": False, "calls": [
        ("plugin.install", {"path": WASM}),
        ("plugin.clearData", {"id": PLUGIN, "what": "cache"})]},
    "plugin.safeMode": {"title": "Whether plug-ins are off", "picture": False, "calls": [
        ("plugin.safeMode", {})]},
}

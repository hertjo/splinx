"""Examples for the anim.* commands. The picture shows the rest pose; the results show the keys."""

PIN = {"fill": "#16143C", "stroke": "#FFFFFF", "width": 1.5}

FIXTURES = {
    "anim-puppet": [
        (None, "file.new", {"width": 560, "height": 220}),
        (None, "shape.rectangle", {"x": 30, "y": 100, "width": 220, "height": 22, "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        (None, "shape.ellipse", {"x": 35, "y": 106, "width": 10, "height": 10, "appearance": PIN}),
        (None, "shape.ellipse", {"x": 135, "y": 106, "width": 10, "height": 10, "appearance": PIN}),
        (None, "shape.ellipse", {"x": 235, "y": 106, "width": 10, "height": 10, "appearance": PIN}),
        (None, "text.create", {"x": 122, "y": 190, "text": "rest", "size": 13}),
        ("bar", "shape.rectangle", {"x": 310, "y": 100, "width": 220, "height": 22, "appearance": {"fill": "#3B5BDB", "stroke": None}}),
    ],
    "anim-ball": [
        (None, "file.new", {"width": 320, "height": 200}),
        ("ball", "shape.ellipse", {"x": 40, "y": 80, "width": 40, "height": 40}),
        (None, "paint.setFill", {"color": "#1EAAF3"}),
        (None, "anim.setKey", {"ids": ["$ball"], "prop": "x", "t": 0, "value": 0}),
        (None, "anim.setKey", {"ids": ["$ball"], "prop": "x", "t": 2, "value": 200}),
    ],
}
FIXTURE_NOTES = {"anim-ball": "a document with a ball keyed to move 200 pt right over two seconds",
                 "anim-puppet": "an arm drawn twice: at rest with its pins marked (left) and the one the example bends (right)"}

EXAMPLES = {
    "anim.setKey": {"title": "Key a fade-in", "picture": False, "calls": [
        ("ball", "shape.ellipse", {"x": 140, "y": 80, "width": 40, "height": 40}),
        ("anim.setKey", {"ids": ["$ball"], "prop": "opacity", "t": 0, "value": 0}),
        ("anim.setKey", {"ids": ["$ball"], "prop": "opacity", "t": 1, "value": 100, "ease": "out"})]},
    "anim.removeKey": {"title": "Remove the last key", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.removeKey", {"ids": ["$ball"], "prop": "x", "t": 2})]},
    "anim.moveKey": {"title": "Make the move take three seconds", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.moveKey", {"ids": ["$ball"], "prop": "x", "from": 2, "to": 3})]},
    "anim.setEase": {"title": "Ease the start of a move", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.setEase", {"ids": ["$ball"], "prop": "x", "t": 0, "ease": "cubic-bezier(0.4,0,0.2,1)"})]},
    "anim.settings": {"title": "A four-second loop at 30 fps, its work area the first two seconds", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.settings", {"duration": 4, "fps": 30, "loop": True, "workArea": [0, 2]})]},
    "anim.moveKeys": {"title": "Start the whole move half a second later", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.moveKeys", {"keys": [{"id": "$ball", "prop": "x", "t": 0}, {"id": "$ball", "prop": "x", "t": 2}], "by": 0.5})]},
    "anim.copyKeys": {"title": "Copy the ball's move", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.copyKeys", {"keys": [{"id": "$ball", "prop": "x", "t": 0}, {"id": "$ball", "prop": "x", "t": 2}]})]},
    "anim.pasteKeys": {"title": "Give a second ball the same move, a second later", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.copyKeys", {"keys": [{"id": "$ball", "prop": "x", "t": 0}, {"id": "$ball", "prop": "x", "t": 2}]}),
        ("ball2", "shape.ellipse", {"x": 40, "y": 140, "width": 30, "height": 30}),
        ("anim.pasteKeys", {"ids": ["$ball2"], "t": 1})]},
    "anim.timeReverse": {"title": "Make the ball travel back instead", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.timeReverse", {"keys": [{"id": "$ball", "prop": "x", "t": 0}, {"id": "$ball", "prop": "x", "t": 2}]}),
        ("anim.valueAt", {"id": "$ball", "prop": "x", "t": 0})]},
    "anim.exponentialScale": {"title": "Zoom the ball in at a steady rate", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.setKey", {"ids": ["$ball"], "prop": "scale", "t": 0, "value": 1, "ease": "linear"}),
        ("anim.setKey", {"ids": ["$ball"], "prop": "scale", "t": 2, "value": 4}),
        ("anim.exponentialScale", {"ids": ["$ball"]})]},
    "anim.span": {"title": "Let the ball appear at 0.5 s and go at 1.5 s", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.span", {"ids": ["$ball"], "in": 0.5, "out": 1.5})]},
    "anim.switches": {"title": "Solo the ball and give its row a teal label", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.switches", {"ids": ["$ball"], "solo": True, "label": "teal"})]},
    "anim.queue.add": {"title": "Queue the ball's move as a 1080p video", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.queue.add", {"preset": "1080p", "path": "/tmp/splinx-ref-queue/ball"})]},
    "anim.queue.list": {"title": "What is queued", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.queue.add", {"preset": "gif", "path": "/tmp/splinx-ref-queue/ball"}),
        ("anim.queue.list", {})]},
    "anim.queue.remove": {"title": "Empty the queue", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.queue.add", {"preset": "gif", "path": "/tmp/splinx-ref-queue/ball"}),
        ("anim.queue.remove", {"all": True})]},
    "anim.queue.run": {"title": "Render a Lottie file and a GIF in one go", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.queue.remove", {"all": True}),
        ("anim.queue.add", {"preset": "lottie", "path": "/tmp/splinx-ref-queue/ball"}),
        ("anim.queue.add", {"preset": "gif", "path": "/tmp/splinx-ref-queue/ball"}),
        ("anim.queue.run", {})]},
    "anim.queue.cancel": {"title": "Render in the background, then stop", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.queue.remove", {"all": True}),
        ("anim.queue.add", {"preset": "4k", "path": "/tmp/splinx-ref-queue/ball-4k"}),
        ("anim.queue.run", {"background": True}),
        ("anim.queue.cancel", {})]},
    "anim.queue.presets": {"title": "The render presets", "picture": False, "calls": [
        ("anim.queue.presets", {})]},
    "anim.queue.savePreset": {"title": "A 720p preset of your own", "picture": False, "calls": [
        ("anim.queue.savePreset", {"name": "Draft720", "format": "mp4", "width": 1280, "height": 720, "about": "quick review copies"})]},
    "anim.matte": {"title": "Show the ball only inside a wipe bar", "fixture": "anim-ball", "picture": False, "calls": [
        ("bar", "shape.rectangle", {"x": 0, "y": 60, "width": 120, "height": 80}),
        ("anim.matte", {"ids": ["$ball"], "matte": "$bar", "mode": "alpha"})]},
    "anim.slide": {"title": "Start the ball's move a second later, keys and all", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.slide", {"ids": ["$ball"], "by": 1})]},
    "anim.sequence": {"title": "A second ball moves as the first arrives", "fixture": "anim-ball", "picture": False, "calls": [
        ("ball2", "shape.ellipse", {"x": 40, "y": 140, "width": 30, "height": 30}),
        ("anim.setKey", {"ids": ["$ball2"], "prop": "x", "t": 0, "value": 0}),
        ("anim.setKey", {"ids": ["$ball2"], "prop": "x", "t": 1, "value": 200}),
        ("anim.sequence", {"ids": ["$ball", "$ball2"], "overlap": 0.25})]},
    "anim.preset.apply": {"title": "Pop the ball in at half a second", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.preset.apply", {"ids": ["$ball"], "name": "popIn", "t": 0.5})]},
    "anim.preset.save": {"title": "Keep the ball's move as a preset", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.preset.save", {"id": "$ball", "name": "Glide"})]},
    "anim.preset.list": {"title": "The presets there are", "picture": False, "calls": [
        ("anim.preset.list", {})]},
    "anim.preset.remove": {"title": "Delete a saved preset", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.preset.save", {"id": "$ball", "name": "Glide"}),
        ("anim.preset.remove", {"name": "Glide"})]},
    "anim.audioEnvelope": {"title": "Measure a sound effect's levels for amp()", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.sound", {"sound": "impact", "t": 1}),
        ("anim.audioEnvelope", {})]},
    "anim.audioToKeys": {"title": "Let the ball swell with a sound effect", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.sound", {"sound": "chime", "t": 0.5}),
        ("anim.audioToKeys", {"ids": ["$ball"], "prop": "scale", "track": "sound", "max": 1.5})]},
    "anim.camera.add": {"title": "A document camera for the page", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.camera.add", {})]},
    "anim.camera.key": {"title": "Push in on the ball over two seconds", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.camera.key", {"t": 0}),
        ("anim.camera.key", {"t": 2, "x": 260, "y": 100, "zoom": 2})]},
    "anim.camera.fit": {"title": "Frame the ball at one second", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.camera.fit", {"ids": ["$ball"], "t": 1, "margin": 0.2})]},
    "anim.camera.depth": {"title": "A backdrop far behind the page", "fixture": "anim-ball", "picture": False, "calls": [
        ("back", "shape.rectangle", {"x": 0, "y": 0, "width": 320, "height": 200}),
        ("anim.camera.depth", {"ids": ["$back"], "depth": 2000})]},
    "anim.camera.at": {"title": "Where the camera is at one second", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.camera.key", {"t": 0}),
        ("anim.camera.key", {"t": 2, "x": 260, "y": 100, "zoom": 2}),
        ("anim.camera.at", {"t": 1})]},
    "anim.camera.remove": {"title": "Take the camera away again", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.camera.add", {}),
        ("anim.camera.remove", {})]},
    "anim.clear": {"title": "Remove an object's animation", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.clear", {"ids": ["$ball"]})]},
    "anim.followPath": {"title": "Move a dot along a curve, and see where it is after one second", "picture": False, "calls": [
        ("route", "shape.arc", {"x1": 40, "y1": 160, "x2": 280, "y2": 40,
                                "appearance": {"stroke": "#ADB5BD", "width": 1.5, "fill": None}}),
        ("dot", "shape.ellipse", {"x": 30, "y": 150, "width": 20, "height": 20}),
        ("paint.setFill", {"color": "#E8590C"}),
        ("anim.followPath", {"ids": ["$dot"], "path": "$route", "from": 0, "to": 2}),
        ("anim.boundsAt", {"id": "$dot", "t": 1})]},
    "anim.setExpression": {"title": "Let the ball bob as it moves", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.setExpression", {"ids": ["$ball"], "prop": "y", "expr": "-12 * abs(sin(tau * t))"}),
        ("anim.valueAt", {"id": "$ball", "prop": "y", "t": 0.25})]},
    "anim.checkExpression": {"title": "Check a formula before setting it", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.checkExpression", {"expr": "wiggle(2, 6)", "id": "$ball", "prop": "x", "t": 1})]},
    "anim.renderFrames": {"title": "Render the frames to a folder", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.renderFrames", {"dir": "/tmp/splinx-ref-frames", "format": "ppm", "fps": 4})]},
    "anim.export": {"title": "Export the animation as a GIF", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.export", {"path": "/tmp/splinx-ref-ball.gif", "scale": 1, "fps": 10})]},
    "anim.soundtrack": {"title": "Write the sound under the animation as a WAV", "fixture": "anim-ball", "picture": False, "calls": [
        ("narration.effect.add", {"sound": "builtin:chime", "start": 1.0}),
        ("anim.soundtrack", {"path": "/tmp/splinx-ref-ball.wav"})]},
    "anim.mixSounds": {"title": "Three built-in effects mixed into one WAV", "picture": False, "calls": [
        ("anim.mixSounds", {"path": "/tmp/splinx-ref-mix.wav", "seconds": 3, "clips": [
            {"sound": "whoosh", "start": 0.2}, {"sound": "impact", "start": 1.0},
            {"sound": "chime", "start": 1.6, "volume": 0.5, "fadeOut": 0.5}]})]},
    "anim.sound": {"title": "A soft impact as the ball lands, tied to the marker", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.marker.set", {"name": "land", "t": 2.0}),
        ("anim.sound", {"sound": "impact", "at": "land"}),
        ("anim.marker.set", {"name": "land", "t": 2.5}),
        ("anim.soundtrack", {"path": "/tmp/splinx-ref-land.wav"})]},
    "anim.exportLottie": {"title": "Write the animation as Lottie for a web page", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.exportLottie", {"path": "/tmp/splinx-ref-ball.json"})]},
    "anim.easyEase": {"title": "Ease the ball into and out of its keys", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.easyEase", {"ids": ["$ball"], "prop": "x"}),
        ("anim.list", {"ids": ["$ball"]})]},
    "anim.rove": {"title": "One constant speed through three keys", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.setKey", {"ids": ["$ball"], "prop": "x", "t": 0.5, "value": 20, "ease": "linear"}),
        ("anim.rove", {"ids": ["$ball"], "prop": "x"}),
        ("anim.list", {"ids": ["$ball"]})]},
    "anim.motionPath": {"title": "Make the middle key a corner and read the path", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.setKey", {"ids": ["$ball"], "prop": "x", "t": 0.5, "value": 100, "ease": "linear"}),
        ("anim.setKey", {"ids": ["$ball"], "prop": "y", "t": 0, "value": 0}),
        ("anim.setKey", {"ids": ["$ball"], "prop": "y", "t": 0.5, "value": -60, "ease": "linear"}),
        ("anim.setKey", {"ids": ["$ball"], "prop": "y", "t": 2, "value": 0}),
        ("anim.motionPath", {"ids": ["$ball"], "t": 0.5, "mode": "corner"})]},
    "anim.velocity": {"title": "Keep the ball moving at 120 pt/s through a middle key", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.setKey", {"ids": ["$ball"], "prop": "x", "t": 1, "value": 120}),
        ("anim.velocity", {"ids": ["$ball"], "prop": "x", "t": 1, "speedOut": 120, "continuous": True})]},
    "anim.autoBezier": {"title": "Let the ball pass its middle key without stopping", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.setKey", {"ids": ["$ball"], "prop": "x", "t": 1, "value": 120}),
        ("anim.autoBezier", {"ids": ["$ball"], "prop": "x"}),
        ("anim.velocity", {"ids": ["$ball"], "prop": "x", "t": 1})]},
    "anim.wobble": {"title": "Let the ball's outline drift as it rolls", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.wobble", {"ids": ["$ball"], "speed": 2, "size": 6})]},
    "anim.puppet": {"title": "Bend an arm by moving the pin at its end", "fixture": "anim-puppet", "calls": [
        ("anim.puppet", {"ids": ["$bar"], "pins": [[320, 111], [420, 111], [520, 111]]}),
        ("anim.puppet", {"ids": ["$bar"], "pin": 2, "to": [505, 45]}),
        # where the pins are now, and where the moved one sat
        (None, "shape.line", {"x1": 520, "y1": 111, "x2": 505, "y2": 45, "appearance": {"stroke": "#E8590C", "width": 1.2, "dash": [4, 3]}}),
        (None, "shape.ellipse", {"x": 516, "y": 107, "width": 8, "height": 8, "appearance": {"fill": "#FFFFFF", "stroke": "#E8590C", "width": 1.5}}),
        (None, "shape.ellipse", {"x": 315, "y": 106, "width": 10, "height": 10, "appearance": PIN}),
        (None, "shape.ellipse", {"x": 415, "y": 106, "width": 10, "height": 10, "appearance": PIN}),
        (None, "shape.ellipse", {"x": 500, "y": 40, "width": 10, "height": 10, "appearance": {"fill": "#E8590C", "stroke": "#FFFFFF", "width": 1.5}}),
        (None, "text.create", {"x": 360, "y": 190, "text": "pin 2 moved", "size": 13}),
        (None, "select.none", {})]},
    "anim.particles": {"title": "Send a fountain of dots up from a small dot", "picture": False, "calls": [
        ("dot", "shape.ellipse", {"x": 155, "y": 175, "width": 10, "height": 10, "appearance": {"fill": "#3B5BDB", "stroke": None}}),
        ("anim.particles", {"ids": ["$dot"], "rate": 30, "speed": 180, "spread": 40, "gravity": 300, "life": 1.5}),
        ("anim.particles", {"ids": ["$dot"], "t": 1})]},
    "anim.echo": {"title": "Give the moving ball a trail of five copies", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.echo", {"ids": ["$ball"], "copies": 5, "interval": 0.08})]},
    "anim.onion": {"title": "One picture of the ball with three ghosts each side", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.onion", {"path": "/tmp/splinx-ref-onion.png", "t": 1, "before": 3, "after": 3})]},
    "anim.wiggle": {"title": "Make the ball's move wander, eight keys a second", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.wiggle", {"ids": ["$ball"], "prop": "position", "frequency": 8, "amount": 6, "seed": 2})]},
    "anim.smooth": {"title": "Thin out a wiggled move to keys within 3 pt", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.wiggle", {"ids": ["$ball"], "prop": "x", "frequency": 10, "amount": 2}),
        ("anim.smooth", {"ids": ["$ball"], "prop": "x", "tolerance": 3})]},
    "anim.sketch": {"title": "Keys from a recorded drag", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.sketch", {"ids": ["$ball"], "points": [[0, 60, 100], [0.25, 110, 60], [0.5, 160, 50], [0.75, 210, 60], [1, 260, 100]]})]},
    "anim.marker.set": {"title": "Mark the moment the ball should drop", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.marker.set", {"name": "drop", "t": 1.5})]},
    "anim.marker.remove": {"title": "Remove a marker", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.marker.set", {"name": "drop", "t": 1.5}),
        ("anim.marker.remove", {"name": "drop"})]},
    "anim.marker.list": {"title": "List the markers", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.marker.set", {"name": "intro", "t": 0}),
        ("anim.marker.set", {"name": "drop", "t": 1.5, "duration": 0.5}),
        ("anim.marker.list", {})]},
    "anim.marker.fromNarration": {"title": "A marker on every spoken word", "fixture": "anim-ball", "picture": False, "calls": [
        ("narration.add", {"text": "The ball drops, then it rolls."}),
        ("anim.marker.fromNarration", {}),
        ("anim.marker.list", {"words": True})]},
    "anim.marker.moveWord": {"title": "Say rolls a quarter second later", "fixture": "anim-ball", "picture": False, "calls": [
        ("narration.add", {"text": "The ball drops, then it rolls."}),
        ("anim.marker.fromNarration", {"lengths": {"1": 2.0}}),
        ("anim.marker.moveWord", {"name": "rolls", "by": 0.25})]},
    "anim.parent": {"title": "Let a dot follow the ball", "fixture": "anim-ball", "picture": False, "calls": [
        ("dot", "shape.ellipse", {"x": 52, "y": 60, "width": 16, "height": 16}),
        ("anim.parent", {"ids": ["$dot"], "parent": "$ball"}),
        ("anim.boundsAt", {"id": "$dot", "t": 2})]},
    "anim.null": {"title": "A null at the page's centre for the ball to follow", "fixture": "anim-ball", "picture": False, "calls": [
        ("pivot", "anim.null", {"x": 160, "y": 100, "name": "Pivot"}),
        ("anim.parent", {"ids": ["$ball"], "parent": "$pivot"})]},
    "anim.boundsAt": {"title": "Where the ball is drawn after one second", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.boundsAt", {"id": "$ball", "t": 1})]},
    "object.anchor": {"title": "Turn and scale the ball about its bottom", "fixture": "anim-ball", "picture": False, "calls": [
        ("object.anchor", {"ids": ["$ball"], "at": "bottom"}),
        ("anim.setKey", {"ids": ["$ball"], "prop": "scaleY", "t": 0, "value": 0.5}),
        ("anim.boundsAt", {"id": "$ball", "t": 0})]},
    "object.place3d": {"title": "Pin the ball 40 pt above the page, facing the camera", "fixture": "anim-ball", "picture": False, "calls": [
        ("object.place3d", {"ids": ["$ball"], "z": 40, "face": True})]},
    "anim.clip.make": {"title": "Make the moving ball a clip", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.clip.make", {"ids": ["$ball"], "name": "Roll"})]},
    "anim.clip.clock": {"title": "A second ball, half a second behind", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.clip.make", {"ids": ["$ball"], "name": "Roll"}),
        ("late", "symbol.place", {"name": "Roll", "x": 60, "y": 160}),
        ("anim.clip.clock", {"ids": ["$late"], "offset": 0.5})]},
    "anim.clip.control": {"title": "Let every instance choose the ball's colour", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.clip.make", {"ids": ["$ball"], "name": "Roll"}),
        ("anim.clip.control", {"symbol": "Roll", "name": "Colour", "target": "$ball", "prop": "fill"})]},
    "anim.clip.set": {"title": "An orange ball in a second instance", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.clip.make", {"ids": ["$ball"], "name": "Roll"}),
        ("anim.clip.control", {"symbol": "Roll", "name": "Colour", "target": "$ball", "prop": "fill"}),
        ("late", "symbol.place", {"name": "Roll", "x": 60, "y": 160}),
        ("anim.clip.set", {"ids": ["$late"], "values": {"Colour": "#E8590C"}})]},
    "anim.clip.controls": {"title": "An instance's controls and values", "fixture": "anim-ball", "picture": False, "calls": [
        ("inst", "anim.clip.make", {"ids": ["$ball"], "name": "Roll"}),
        ("anim.clip.control", {"symbol": "Roll", "name": "Colour", "target": "$ball", "prop": "fill"}),
        ("anim.clip.controls", {"id": "$inst"})]},
    "anim.clip.timeAt": {"title": "Where a clip is after one second", "fixture": "anim-ball", "picture": False, "calls": [
        ("inst", "anim.clip.make", {"ids": ["$ball"], "name": "Roll"}),
        ("anim.clip.timeAt", {"id": "$inst", "t": 1})]},
    "anim.list": {"title": "List the keyframes", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.list", {})]},
    "anim.valueAt": {"title": "Where the ball is after one second", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.valueAt", {"id": "$ball", "prop": "x", "t": 1})]},
    "anim.morphOptions": {"title": "Let the ball morph into a square on straight lines", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.setKey", {"ids": ["$ball"], "prop": "path", "t": 0}),
        ("anim.setKey", {"ids": ["$ball"], "prop": "path", "t": 2, "value": "M40 80 H80 V120 H40 Z"}),
        ("anim.morphOptions", {"ids": ["$ball"], "linear": True})]},
    "anim.morph": {"title": "Match a square with a triangle", "picture": False, "calls": [
        ("anim.morph", {"from": "M0 0 H40 V40 H0 Z", "to": "M100 40 L120 0 L140 40 Z", "spacing": 0, "at": [0.5]})]},
    "anim.bake": {"title": "Turn a bobbing expression into keys", "fixture": "anim-ball", "picture": False, "calls": [
        ("anim.setExpression", {"ids": ["$ball"], "prop": "y", "expr": "20 * sin(tau * t)"}),
        ("anim.bake", {"ids": ["$ball"], "prop": "y"})]},
}

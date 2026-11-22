"""Vector particles: an emitter whose particles are a function of time."""
from splinx import draw as sx
from splinx.anim import keys


def test_particles(tmp_path):
    with sx.doc("particles", 300, 300, out=str(tmp_path)):
        dot = sx.circle(150, 250, 5, fill="#3B5BDB", stroke=None)
        out = keys.particles(dot, rate=10, life=1, lifeVar=0, gravity=100, t=0.55)
        assert out[0]["alive"] == 6
        assert out[0]["params"]["shape"] == "dot"
        keys.key(dot, "effect:motion.particles:/speed", 0, 50)
        assert keys.value_at(dot, "effect:motion.particles:/speed", 1) == 50
        # prewarm: a second's worth of particles already at 0 s
        assert keys.particles(dot, prewarm=2, t=0)[0]["alive"] == 10
        assert keys.particles(dot, remove=True) == []

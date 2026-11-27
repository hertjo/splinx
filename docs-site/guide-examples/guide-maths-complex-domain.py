from splinx import draw as sx
import splinx.math as sm

# Three native domain colourings, one per palette: a rational function with its zeros ringed and poles crossed, the
# essential singularity of exp(1/z) with phase lines, and the Gamma function with its poles on the negative reals.
with sx.doc("guide-maths-complex-domain", 960, 340):
    sx.rect(0, 0, 960, 340, fill="#08072A", stroke=None)
    sm.live_domain((20, 20, 300, 300), "(z - 1)^2 * (z + 1) / (z^2 + 1)", span=4.4, marks=True)
    sm.live_domain((330, 20, 300, 300), "exp(1/z)", span=1.6, palette="perceptual", phase_lines=8)
    sm.live_domain((640, 20, 300, 300), "gamma(z)", cx=-1.5, span=5, palette="classic", marks=True, modulus="shade")

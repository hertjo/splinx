import splinx.math as sm
from splinx import draw as sx

# The Stanford bunny (Stanford Computer Graphics Laboratory) with a checker under each unwrap method:
# even squares mean little stretching, and the seams show where the surface was cut.
V, F = sm.stanford_bunny()
methods = ["smart", "box", "spherical", "cylindrical", "planar"]

with sx.doc("3d-materials-and-lights-unwraps", 760, 210):
    for i, method in enumerate(methods):
        x = 10 + 150 * i
        sx.model((V, F), x, 10, 140, 150, unwrap=method, fill="#C9CCDA", turn=(-10, 25, 0),
                 maps=[sx.checker(7, colors=["#16143C", "#F5F5FA"])])
        sx.text(method.capitalize(), x + 70, 190, 12, "#16143C", anchor="center")

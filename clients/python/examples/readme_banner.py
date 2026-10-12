"""README banner drawn in Splinx: Hopf fibers, a heat-colored cobordism, an Enneper surface, and a trefoil.

Run with numpy, Pillow, scipy, scikit-image, tectonic, pdftocairo and resvg available:
    PYTHONPATH=clients/python python clients/python/examples/readme_banner.py

The curve is gamma(s)=((1+2/5 cos(3s)) exp(2is), 2/5 sin(3s)).
It lies exactly on the radius-2/5 torus about the unit circle and winds twice
longitudinally and three times meridionally. H_1(T^2; Z)=Z^2 belongs to the
torus, while Delta_K(t)=t-1+t^-1 is the symmetric Alexander polynomial of
the trefoil K (https://katlas.org/wiki/T(2,3)).
The Hopf map and its common-phase fibers follow the standard definition
h(z1,z2)=(2*z1*conjugate(z2), abs(z1)^2-abs(z2)^2); every sampled point
is checked. The middle object is a one-to-three cobordism, meshed from an
original implicit surface. Its four boundary circles and Euler characteristic
are measured, and a finite-element heat equation is solved on the actual mesh.
See readme_cobordism.py for the geometry and numerical checks.
"""
from pathlib import Path
import base64
import os
import subprocess
import tempfile
import xml.etree.ElementTree as ET

import numpy as np
from splinx import draw as sx

ROOT = Path(__file__).resolve().parents[3]
OUT = Path(os.environ.get('SPLINX_BANNER_OUT', ROOT / 'docs/images'))
W, H = 1800, 460


def project(points):
    a, b = np.deg2rad(-28), np.deg2rad(62)
    rz = np.array([[np.cos(a), -np.sin(a), 0], [np.sin(a), np.cos(a), 0], [0, 0, 1]])
    rx = np.array([[1, 0, 0], [0, np.cos(b), -np.sin(b)], [0, np.sin(b), np.cos(b)]])
    p = np.asarray(points) @ rz.T @ rx.T
    return np.c_[1550 + 116 * p[:, 0], 205 - 116 * p[:, 1], p[:, 2]]


def torus(u, v):
    return np.c_[(1 + .4 * np.cos(v)) * np.cos(u),
                 (1 + .4 * np.cos(v)) * np.sin(u), .4 * np.sin(v)]


def diagram():
    mesh = []
    q = np.linspace(0, 2 * np.pi, 140)
    for u in np.linspace(0, 2 * np.pi, 30, endpoint=False):
        mesh.append(project(torus(np.full_like(q, u), q)))
    for v in np.linspace(0, 2 * np.pi, 15, endpoint=False):
        mesh.append(project(torus(q, np.full_like(q, v))))
    # Transparent wireframe: intentionally shows both sides of the torus.
    sx.multi([p[:, :2] for p in mesh], stroke='#CBF6EF', fill=None, width=.65, opacity=38)
    t = np.linspace(0, 2 * np.pi, 900)
    xyz = torus(2 * t, 3 * t)
    assert np.max(np.abs((np.hypot(xyz[:, 0], xyz[:, 1]) - 1) ** 2 + xyz[:, 2] ** 2 - .4 ** 2)) < 1e-12
    assert np.linalg.norm(xyz[0] - xyz[-1]) < 1e-12
    p = project(xyz)
    visible = np.ones(len(p), dtype=bool)
    def cross(a, b):
        return a[..., 0] * b[..., 1] - a[..., 1] * b[..., 0]
    crossings = []
    for i in range(len(p) - 7):
        js = np.arange(i + 6, len(p) - 1)
        r = p[i + 1, :2] - p[i, :2]
        q = p[js, :2]
        vv = p[js + 1, :2] - q
        den = cross(r, vv)
        safe = np.where(np.abs(den) < 1e-10, np.nan, den)
        u = cross(q - p[i, :2], vv) / safe
        v = cross(q - p[i, :2], r) / safe
        for n in np.flatnonzero((u > 0) & (u < 1) & (v > 0) & (v < 1)):
            j = int(js[n])
            zi = p[i, 2] * (1 - u[n]) + p[i + 1, 2] * u[n]
            zj = p[j, 2] * (1 - v[n]) + p[j + 1, 2] * v[n]
            under = i if zi < zj else j
            speed = np.linalg.norm(p[under + 1, :2] - p[under, :2])
            radius = max(2, int(np.ceil(5 / speed)))
            visible[max(0, under - radius):min(len(p), under + radius + 2)] = False
            crossings.append((i, j))
    assert len(crossings) == 3, f'Expected a three-crossing trefoil projection, got {len(crossings)}'
    paths = []
    first = None
    for i, show in enumerate(visible):
        if show and first is None:
            first = i
        if first is not None and (not show or i == len(p) - 1):
            end = i if not show else i + 1
            if end - first > 1:
                paths.append(p[first:end, :2])
            first = None
    sx.multi(paths, stroke='#158F9E', width=6.6, fill=None, cap='round')
    sx.multi(paths, stroke='#F1FFFF', width=3.4, fill=None, cap='round')


def projection(points, center, scale, azimuth=-30, elevation=35):
    a, b = np.deg2rad(azimuth), np.deg2rad(elevation)
    rz = np.array([[np.cos(a), -np.sin(a), 0], [np.sin(a), np.cos(a), 0], [0, 0, 1]])
    rx = np.array([[1, 0, 0], [0, np.cos(b), -np.sin(b)], [0, np.sin(b), np.cos(b)]])
    q = np.asarray(points) @ rz.T @ rx.T
    return np.c_[center[0] + scale * q[:, 0], center[1] - scale * q[:, 1], q[:, 2]]


def draw_faces(faces):
    for depth, points, color in sorted(faces, key=lambda f: f[0]):
        sx.poly(points, True, fill=color, stroke=color, width=.15)


def rgb(color):
    return np.array([int(color[i:i + 2], 16) for i in (1, 3, 5)], float)


def shaded(base, normal):
    light = np.array([-.35, -.5, 1.0]); light /= np.linalg.norm(light)
    normal /= max(np.linalg.norm(normal), 1e-12)
    amount = .58 + .42 * abs(np.dot(normal, light))
    c = np.clip(rgb(base) * amount, 0, 255).astype(int)
    return '#' + ''.join(f'{v:02x}' for v in c)


def hopf():
    # Fibers of h(z1,z2)=(2*z1*conj(z2), |z1|^2-|z2|^2) on S^3.
    # A common phase leaves h constant. Stereographic projection gives linked circles.
    faces = []
    angles = np.linspace(0, 2 * np.pi, 180, endpoint=False)
    ring_angles = np.linspace(0, 2 * np.pi, 8, endpoint=False)
    for k, phi in enumerate(np.linspace(0, 2 * np.pi, 7, endpoint=False)):
        eta = .61
        z1 = np.cos(eta) * np.exp(1j * angles)
        z2 = np.sin(eta) * np.exp(1j * (angles + phi))
        assert np.allclose(abs(z1) ** 2 + abs(z2) ** 2, 1)
        assert np.allclose(2 * z1 * np.conj(z2), np.sin(2 * eta) * np.exp(-1j * phi))
        curve = np.c_[z1.real, z1.imag, z2.real] / (1 - z2.imag[:, None])
        tangent = np.roll(curve, -1, axis=0) - np.roll(curve, 1, axis=0)
        tangent /= np.linalg.norm(tangent, axis=1)[:, None]
        normal = np.cross(tangent, np.array([0., 0., 1.]))
        normal /= np.linalg.norm(normal, axis=1)[:, None]
        binormal = np.cross(tangent, normal)
        tube = curve[:, None, :] + .022 * (np.cos(ring_angles)[None, :, None] * normal[:, None, :]
                                         + np.sin(ring_angles)[None, :, None] * binormal[:, None, :])
        projected = projection(tube.reshape(-1, 3), (810, 174), 66, -34, 58).reshape(tube.shape)
        base = ['#EDF8FF', '#AFD9FA', '#C8CAFF', '#76E7E0', '#A2E8F4', '#E4DEFF', '#B5F3E1'][k]
        for i in range(len(angles)):
            j = (i + 1) % len(angles)
            for v in range(len(ring_angles)):
                w = (v + 1) % len(ring_angles)
                for indices in [[(i, v), (j, v), (j, w)], [(i, v), (j, w), (i, w)]]:
                    xyz = np.array([tube[a, b] for a, b in indices])
                    pp = np.array([projected[a, b] for a, b in indices])
                    col = shaded(base, np.cross(xyz[1] - xyz[0], xyz[2] - xyz[0]))
                    faces.append((float(pp[:, 2].mean()), pp[:, :2], col))
    draw_faces(faces)


def cobordism():
    from readme_cobordism import build
    vertices, faces, heat, boundary_edges, report, annotation = build()
    scene = sx.Scene3D(380, 350, az=-68, el=19,
                       box=((-2.5,2.5),(-2.5,2.5),(-1.6,1.7)), aspect=(1,1,1.1),
                       res=3, ox=970, oy=84)
    roll = np.deg2rad(-12)
    old_r, old_u = scene.R.copy(), scene.U.copy()
    scene.R = np.cos(roll)*old_r - np.sin(roll)*old_u
    scene.U = np.sin(roll)*old_r + np.cos(roll)*old_u
    norm = scene.norm(*vertices.T)
    uu,vv = norm@scene.R,norm@scene.U
    scene.s = min((scene.W-28)/np.ptp(uu),(scene.H-25)/np.ptp(vv))
    scene.c = np.array([scene.W/2-scene.s*(uu.max()+uu.min())/2,
                        scene.H/2+scene.s*(vv.max()+vv.min())/2])
    normals = np.zeros_like(norm)
    pp=norm[faces]
    face_normals=np.cross(pp[:,1]-pp[:,0],pp[:,2]-pp[:,0])
    for k in range(3):np.add.at(normals,faces[:,k],face_normals)
    normals/=np.maximum(np.linalg.norm(normals,axis=1)[:,None],1e-12)
    normals*=np.where(normals@scene.D<0,-1,1)[:,None]
    light=np.array([-.4,-.6,1.]);light/=np.linalg.norm(light)
    lam=np.clip(normals@light,0,1)
    colors=sx.cmap(heat,0,1,[(0,'#777FCB'),(.25,'#8BA1DF'),(.5,'#79C5D7'),(.75,'#97E4D7'),(1,'#EDFADE')]).astype(float)
    colors*= (.64+.36*lam)[:,None]
    px,py,depth=scene.proj_local(*vertices.T)
    pixels=np.c_[px*scene.res,py*scene.res]
    for face in faces:
        scene._tri(pixels[face],depth[face],colors[face],255)
    scene.place('heat-cobordism')
    # Intersect the real mesh with coordinate planes to draw a surface grid.
    def contours(values,levels):
        tri_values=values[faces]
        pts=vertices[faces]
        result=[]
        for level in levels:
            hits=np.zeros((len(faces),3,3))
            valid=np.zeros((len(faces),3),dtype=bool)
            for k,(a,b) in enumerate([(0,1),(1,2),(2,0)]):
                va,vb=tri_values[:,a]-level,tri_values[:,b]-level
                mask=va*vb<0
                weight=np.divide(va,va-vb,out=np.zeros_like(va),where=mask)
                hits[:,k]=pts[:,a]+weight[:,None]*(pts[:,b]-pts[:,a])
                valid[:,k]=mask
            for index in np.flatnonzero(valid.sum(axis=1)==2):
                ends=hits[index,valid[index]]
                seg=np.linspace(ends[0],ends[1],4)
                result.append(tuple(seg.T))
        return result
    grid=contours(vertices[:,2],np.linspace(-1.52,1.62,18))
    grid+=contours(vertices[:,0],np.linspace(-2.12,2.12,13))
    grid+=contours(vertices[:,1],np.linspace(-2.12,2.12,13))
    sx.opacity(scene.lines(grid,col='#E3F8F1',w=.22,eps=.008),57)
    isotherms=contours(heat,[.2,.4,.6,.8])
    scene.lines(isotherms,col='#B6F6D5',w=.42,eps=.009)
    curves=[]
    for edge in boundary_edges:
        segment=np.linspace(vertices[edge[0]],vertices[edge[1]],4)
        curves.append(tuple(segment.T))
    scene.lines(curves,col='#E4FAEB',w=.7,eps=.01)

    # All labels refer to computed critical points/orbits of -grad_M(f), f=z.
    def curve3(curve):return [tuple(curve.T)]
    for index, saddle in enumerate(annotation['saddles']):
        name = 'p' if index==0 else "p'"
        for stable in saddle['stable']:
            scene.lines(curve3(stable),col='#224D70',w=1.05,eps=.025)
        for j,unstable in enumerate(saddle['unstable']):
            if j==0:
                scene.lines(curve3(unstable),col='#224D70',w=1.05,eps=.025)
            else:
                sx.opacity(scene.lines(curve3(unstable),col='#E7F5EF',w=.65,dash=[2,2],hidden=False),35)
        point=saddle['point']
        scene.dots(*point,r=2.1,col='#F4F9DA',eps=.03)
        scene.label('$'+name+'$',*point,size=17,col='#F7FCE7',dx=8,dy=0)
        stable=saddle['stable'][0 if index==0 else 1]
        pos=stable[np.argmin(abs(stable[:,2]-(point[2]+1.7)/2))]
        scene.label(r'$W^s('+name+')$',*pos,size=13,col='#ECFAED' if index==0 else '#224F71',dx=-39 if index==0 else 26,dy=-5)
        unstable=saddle['unstable'][0]
        pos=unstable[np.argmin(abs(unstable[:,2]+.65))]
        scene.label(r'$W^u('+name+')$',*pos,size=13,col='#ECFAED' if index==0 else '#224F71',dx=-35 if index==0 else 28,dy=2)
    flow=annotation['regular_flow']
    scene.lines(curve3(flow),col='#D9F1EC',w=.8,dash=[2.5,2.5],eps=.025)
    scene.dots(*flow[0],r=1.6,col='#F5F9DF',eps=.03)
    scene.label(r'$x$',*flow[0],size=15,col='#F5F9DF',dx=-10,dy=-3)
    scene.dots(*flow[-1],r=1.6,col='#F5F9DF',eps=.03)
    scene.label(r'$\pi(x)$',*flow[-1],size=14,col='#F5F9DF',dx=14,dy=13)
    scene.label(r'$M_0$',0,-1.1,-1.6,size=17,col='#EDF9E8',dx=42,dy=-11)
    scene.label(r'$M_1$',-1.4,-.4,1.7,size=17,col='#EDF9E8',dx=-35,dy=-17)



def enneper():
    # The classical Enneper minimal surface (reflected in y, an isometry):
    # https://mathworld.wolfram.com/EnnepersMinimalSurface.html
    # Its isothermal parameters have
    # E=G, F=0 and X_uu + X_vv = 0, so the mean curvature is exactly zero.
    u, v = np.meshgrid(np.linspace(-1.2, 1.2, 65), np.linspace(-1.2, 1.2, 65))
    x = u - u ** 3 / 3 + u * v ** 2
    y = v - v ** 3 / 3 + v * u ** 2
    z = u ** 2 - v ** 2
    xu = np.stack([1-u*u+v*v, 2*u*v, 2*u], axis=-1)
    xv = np.stack([2*u*v, 1-v*v+u*u, -2*v], axis=-1)
    assert np.allclose(np.sum(xu*xu, axis=-1), np.sum(xv*xv, axis=-1))
    assert np.allclose(np.sum(xu*xv, axis=-1), 0)
    xuu = np.stack([-2*u, 2*v, np.full_like(u, 2)], axis=-1)
    xvv = np.stack([2*u, -2*v, np.full_like(u, -2)], axis=-1)
    assert np.allclose(xuu + xvv, 0)
    colors = sx.cmap(z, -1.44, 1.44, [(0, '#C1D6FF'), (.5, '#A8E1E7'), (1, '#EDF9E8')])
    scene = sx.Scene3D(185, 155, az=-40, el=24,
                       box=((-3, 3), (-3, 3), (-1.5, 1.5)), aspect=(1, 1, .75),
                       res=3, margin=0, zoom=1.4, ox=825, oy=275)
    scene.surface(x, y, z, colors=colors, shade=.5)
    scene.place('enneper-minimal-surface')
    scene.mesh(x, y, z, every=(8, 8), col='#E2FCF1', w=.24)


def banner():
    s = sx.session()
    bg = sx.rect(0, 0, W, H, radius=35, fill='#244693', stroke=None)
    s.ex('paint.setFill', ids=[bg.id], gradient={
        'kind': 'linear', 'start': [0, 0], 'end': [W, H * .65],
        'stops': [{'offset': 0, 'color': '#29377F'}, {'offset': .42, 'color': '#326FB0'},
                  {'offset': 1, 'color': '#16AAA7'}]})
    root = ET.parse(ROOT / 'assets/app-icon/splinx.svg').getroot()
    group = list(root)[1]
    group.remove(list(group)[0])
    artwork = list(group)[0]
    artwork.remove(list(artwork)[0])
    s.ex('file.place', name='splinx-mark.svg', dataBase64=base64.b64encode(ET.tostring(root)).decode(),
         link=False, rect=[32, 114, 172, 215])
    sx.tex(r'\textbf{Splinx}', 215, 267, 112, '#FFFFFF')
    sx.tex(r'$C_\bullet(T^2):\quad 0\to\mathbb Z\xrightarrow{0}\mathbb Z^2\xrightarrow{0}\mathbb Z\to0$',
           995, 28, 16, '#83B7D3')
    sx.tex(r'$T^2=\{(x,y,z)\in\mathbb R^3:(\sqrt{x^2+y^2}-1)^2+z^2=\tfrac4{25}\}$',
           1310, 333, 12, '#8ED5D9')
    hopf()
    cobordism()
    enneper()
    diagram()
    # Irregularly placed, object-specific annotations rather than decorative equations.
    sx.tex(r'$h:S^3\longrightarrow S^2$', 663, 54, 25, '#D4F1F3')
    sx.tex(r'$h(z_1,z_2)=(2z_1\overline{z_2},\ |z_1|^2-|z_2|^2)$',
           620, 365, 14, '#C6E6ED')
    sx.tex(r'$h^{-1}(p)\cong S^1$', 624, 301, 21, '#F0FBFD')
    sx.tex(r'$\partial_t u=\kappa\Delta_M u$', 1048, 451, 22, '#E8FBFA')
    sx.tex(r'$\partial M=M_0\sqcup M_1$', 1040, 67, 20, '#A5D6E4')
    sx.tex(r'$f(x,y,z)=z$', 1210, 78, 18, '#BCE6E8')
    sx.tex(r'$\chi(M)=-2$', 1260, 389, 18, '#BCE6E8')
    sx.tex(r'$K=T_{2,3}\subset T^2$', 1432, 46, 25, '#ECFAFA')
    sx.tex(r'$H_1(T^2;\mathbb Z)\cong\mathbb Z^2$', 1405, 370, 22, '#DEF5F5')
    sx.tex(r'$\Delta_K(t)=t-1+t^{-1}$', 1462, 418, 23, '#D0EFEE')
    sx.tex(r'$\gamma(s)=\big((1+\frac25\cos3s)e^{2is},\ \frac25\sin3s\big)$',
           1252, 93, 18, '#ABDCE5')
    sx.tex(r'$\pi_1(S^3\setminus K)\cong\langle a,b\mid a^2=b^3\rangle$',
           1270, 448, 16, '#A6D8E5')
    sx.tex(r'$H_{\mathrm{Enneper}}=0$', 847, 446, 18, '#D0F1ED')


if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='splinx-banner-') as temp:
        with sx.doc('readme-banner', W, H, out=temp, svg=True, incremental=False):
            banner()
        (OUT / 'readme-banner.svg').write_bytes((Path(temp) / 'readme-banner.svg').read_bytes())
        # Rasterize the SVG on a transparent canvas so rounded corners work in dark mode.
        subprocess.run(['resvg', '--width', '2700', str(OUT / 'readme-banner.svg'),
                        str(OUT / 'readme-banner.png')], check=True)
    print('Wrote', OUT / 'readme-banner.svg', 'and PNG preview')

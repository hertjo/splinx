"""A meshed one-to-three cobordism with a finite-element heat field.

Original geometry. Three smoothly separated planar wells define the implicit
surface. Its topology is measured on the extracted mesh, not assumed from a
schematic: one connected component, four boundary circles and Euler characteristic -2.
Heat uses the triangle cotangent stiffness matrix and lumped vertex areas,
with fixed boundary temperatures and backward Euler time integration.
The annotation curves are numerical orbits of -grad_M(f), f(x,y,z)=z.
W^s and W^u refer to this height gradient, independently of the heat field u.
"""
import numpy as np
from scipy import sparse
from scipy.sparse.csgraph import connected_components
from scipy.sparse.linalg import factorized
from scipy.special import logsumexp
from scipy.optimize import root
from skimage.measure import marching_cubes


def smooth(z, lo, hi):
    t=np.clip((z-lo)/(hi-lo),0,1)
    return t**3*(10-15*t+6*t*t),30*t*t*(t-1)**2/(hi-lo)


def field_gradient(points):
    points=np.asarray(points)
    x,y,z=points[...,0],points[...,1],points[...,2]
    left,dl=smooth(z,-.65,.7)
    right,dr=smooth(z,-.25,1.15)
    shrink,ds=smooth(z,-.9,.9)
    centers=np.stack([-1.4*left,np.zeros_like(z),1.4*right],axis=-1)
    dc=np.stack([-1.4*dl,np.zeros_like(z),1.4*dr],axis=-1)
    radius=1.05-.65*shrink
    rr=-.65*ds
    delta=x[...,None]-centers
    logits=-9*delta**2
    weights=np.exp(logits-logsumexp(logits,axis=-1)[...,None])
    value=y*y-logsumexp(logits,axis=-1)/9-radius*radius
    gradient=np.stack([2*np.sum(weights*delta,axis=-1),2*y,
                       -2*np.sum(weights*delta*dc,axis=-1)-2*radius*rr],axis=-1)
    return value,gradient


def project(point, fixed_z=False):
    point=np.array(point,float)
    for _ in range(10):
        value,grad=field_gradient(point)
        if fixed_z:grad[2]=0
        point-=float(value)*grad/max(float(grad@grad),1e-16)
    return point


def trajectory(start, direction):
    # Unit-speed reparameterization of +/- grad_M(z); the geometric orbits
    # are precisely those of the height function's gradient flow.
    def velocity(point):
        _,normal=field_gradient(point)
        g=np.array([0.,0.,1.])-normal[2]*normal/(normal@normal)
        return direction*g/max(np.linalg.norm(g),1e-12)
    point=project(start);out=[point.copy()];step=.012
    target=1.7 if direction>0 else -1.6
    for _ in range(2200):
        k1=velocity(point);k2=velocity(point+step*k1/2)
        k3=velocity(point+step*k2/2);k4=velocity(point+step*k3)
        next_point=project(point+step*(k1+2*k2+2*k3+k4)/6)
        if direction*(next_point[2]-target)>=0:
            fraction=(target-point[2])/(next_point[2]-point[2])
            next_point=project(point+fraction*(next_point-point),fixed_z=True)
            out.append(next_point);break
        out.append(next_point);point=next_point
    out=np.asarray(out)
    assert abs(out[-1,2]-target)<1e-6,(out[-1],direction)
    assert np.max(np.abs(field_gradient(out)[0]))<1e-7
    assert np.min(direction*np.diff(out[:,2]))> -1e-6
    return out


def annotations():
    saddles=[]
    for guess in [(-.55,.35),(.6,.8)]:
        def equations(xz):
            f,g=field_gradient([xz[0],0,xz[1]])
            return [f,g[0]]
        solution=root(equations,guess)
        assert solution.success and np.linalg.norm(equations(solution.x))<1e-8
        point=np.array([solution.x[0],0,solution.x[1]])
        eps=1e-4
        f,g=field_gradient(point)
        _,gx1=field_gradient(point+[eps,0,0]);_,gx0=field_gradient(point-[eps,0,0])
        hxx=-(gx1[0]-gx0[0])/(2*eps*g[2]);hyy=-2/g[2]
        assert hxx>0 and hyy<0, 'Not an index-one critical point of height'
        stable=[trajectory(point+np.array([sign*.025,0,0]),1) for sign in [-1,1]]
        unstable=[trajectory(point+np.array([0,sign*.025,0]),-1) for sign in [-1,1]]
        saddles.append({'point':point,'stable':stable,'unstable':unstable})
    assert np.linalg.norm(saddles[0]['point']-saddles[1]['point'])>.2
    f,_=field_gradient([-.85,0,-.12]);assert f<0
    x=np.array([-.85,-np.sqrt(-f),-.12])
    flow=trajectory(x,-1)
    print('Height saddles and gradient-flow checks:',[p['point'].tolist() for p in saddles],flush=True)
    return {'saddles':saddles,'regular_flow':flow}


def build():
    axes = [np.linspace(-2.5, 2.5, 86), np.linspace(-2.5, 2.5, 86), np.linspace(-1.6, 1.7, 105)]
    x, y, z = np.meshgrid(*axes, indexing='ij')
    field,_=field_gradient(np.stack([x,y,z],axis=-1))
    spacing = tuple(a[1]-a[0] for a in axes)
    vertices, faces, _, _ = marching_cubes(field.astype(np.float32), 0, spacing=spacing)
    vertices += np.array([a[0] for a in axes])
    faces = faces.astype(int)
    edge_occurrences = np.sort(np.concatenate([faces[:,[0,1]], faces[:,[1,2]], faces[:,[2,0]]]), axis=1)
    edges, counts = np.unique(edge_occurrences, axis=0, return_counts=True)
    assert np.all((counts==1)|(counts==2)), 'Non-manifold edge'
    n = len(vertices)
    graph = sparse.coo_matrix((np.ones(len(edges)*2),
                              (np.r_[edges[:,0],edges[:,1]],np.r_[edges[:,1],edges[:,0]])),shape=(n,n)).tocsr()
    assert connected_components(graph, directed=False)[0]==1
    boundary_edges=edges[counts==1]
    boundary=np.unique(boundary_edges)
    local=np.full(n,-1);local[boundary]=np.arange(len(boundary))
    a,b=local[boundary_edges].T
    bg=sparse.coo_matrix((np.ones(len(a)*2),(np.r_[a,b],np.r_[b,a])),shape=(len(boundary),len(boundary))).tocsr()
    components, labels=connected_components(bg,directed=False)
    assert components==4
    assert np.all(np.asarray(bg.sum(axis=1)).ravel()==2), 'Boundary is not a union of circles'
    euler=n-len(edges)+len(faces)
    assert euler==-2, euler
    # Dirichlet values: the incoming circle is cold; the three outgoing circles
    # have distinct heat sources. Interior starts at zero.
    fixed=np.zeros(n)
    outgoing=[]
    for label in range(components):
        ids=boundary[labels==label]
        center=vertices[ids].mean(axis=0)
        assert np.ptp(vertices[ids,2])<1e-4
        if center[2]>0:
            outgoing.append((center[0],ids))
        else:
            assert abs(center[2]+1.6)<1e-4
    assert len(outgoing)==3
    for (_,ids),value in zip(sorted(outgoing,key=lambda x:x[0]),[.18,.6,1.]):
        fixed[ids]=value
    # Assemble the standard piecewise-linear finite-element cotangent matrix.
    p=vertices[faces]
    twice_area=np.linalg.norm(np.cross(p[:,1]-p[:,0],p[:,2]-p[:,0]),axis=1)
    assert np.all(twice_area>1e-12)
    mass=np.zeros(n)
    for k in range(3):np.add.at(mass,faces[:,k],twice_area/6)
    rows=[];cols=[];values=[]
    for k in range(3):
        i,j=(k+1)%3,(k+2)%3
        weights=.5*np.sum((p[:,i]-p[:,k])*(p[:,j]-p[:,k]),axis=1)/twice_area
        vi,vj=faces[:,i],faces[:,j]
        rows.extend([vi,vj,vi,vj]);cols.extend([vj,vi,vi,vj]);values.extend([-weights,-weights,weights,weights])
    stiffness=sparse.coo_matrix((np.concatenate(values),(np.concatenate(rows),np.concatenate(cols))),shape=(n,n)).tocsr()
    free=np.setdiff1d(np.arange(n),boundary)
    dt=.04
    system=(sparse.diags(mass)+dt*stiffness).tocsr()
    aa=system[free][:,free].tocsc()
    rhs_boundary=-system[free][:,boundary]@fixed[boundary]
    solve=factorized(aa)
    heat=fixed.copy()
    for _ in range(90):
        rhs=mass[free]*heat[free]+rhs_boundary
        heat[free]=solve(rhs)
    assert np.linalg.norm(aa@heat[free]-rhs)/max(1,np.linalg.norm(rhs))<1e-9
    assert np.allclose(heat[boundary],fixed[boundary])
    assert heat.min()>-.02 and heat.max()<1.02,(heat.min(),heat.max())
    report={'vertices':n,'triangles':len(faces),'boundary_circles':components,
            'euler_characteristic':int(euler),'time':round(dt*90,2),
            'temperature_range':[float(heat.min()),float(heat.max())]}
    print('Cobordism and heat checks:',report,flush=True)
    return vertices,faces,np.clip(heat,0,1),boundary_edges,report,annotations()


if __name__=='__main__':build()

import bpy, math, random
from mathutils import Vector
def reset(w,h,samples=48,transparent=True):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s=bpy.context.scene; s.render.engine='CYCLES'; c=s.cycles; c.device='CPU'; c.samples=samples; c.use_denoising=True
    c.max_bounces=8; c.transmission_bounces=8; c.transparent_max_bounces=8
    s.render.film_transparent=transparent; s.render.resolution_x=w; s.render.resolution_y=h
    s.render.image_settings.file_format='PNG'; s.render.image_settings.color_mode='RGBA'
    s.view_settings.view_transform='Khronos PBR Neutral'
    w=bpy.data.worlds.new('w'); s.world=w; w.use_nodes=True
    return s
def world(col,st):
    b=[n for n in bpy.context.scene.world.node_tree.nodes if n.type=='BACKGROUND'][0]; b.inputs[0].default_value=(*col,1); b.inputs[1].default_value=st
def hexc(h):
    h=h.lstrip('#'); v=[int(h[i:i+2],16)/255 for i in (0,2,4)]
    return tuple(x/12.92 if x<=.04045 else ((x+.055)/1.055)**2.4 for x in v)
def mat(name,col,rough=.4,metal=0,trans=0,ior=1.45,emit=0,sss=0,coat=0,bump=None,sheen=0,alpha=1):
    m=bpy.data.materials.new(name); m.use_nodes=True; b=[n for n in m.node_tree.nodes if n.type=='BSDF_PRINCIPLED'][0]; i=b.inputs
    c=hexc(col) if isinstance(col,str) else col
    i['Base Color'].default_value=(*c,1); i['Roughness'].default_value=rough; i['Metallic'].default_value=metal; i['Transmission Weight'].default_value=trans; i['IOR'].default_value=ior
    i['Alpha'].default_value=alpha
    if emit: i['Emission Color'].default_value=(*c,1); i['Emission Strength'].default_value=emit
    if sss: i['Subsurface Weight'].default_value=sss; i['Subsurface Radius'].default_value=(1,.35,.2); i['Subsurface Scale'].default_value=.06
    if coat: i['Coat Weight'].default_value=coat; i['Coat Roughness'].default_value=.05
    if sheen: i['Sheen Weight'].default_value=sheen
    if bump:
        sc,st=bump; n=m.node_tree.nodes; l=m.node_tree.links; t=n.new('ShaderNodeTexNoise'); t.inputs['Scale'].default_value=sc; t.inputs['Detail'].default_value=6
        g=n.new('ShaderNodeTexCoord'); l.new(g.outputs['Object'],t.inputs['Vector']); u=n.new('ShaderNodeBump'); u.inputs['Strength'].default_value=st; u.inputs['Distance'].default_value=.02
        l.new(t.outputs[0],u.inputs['Height']); l.new(u.outputs[0],i['Normal'])
    return m
def light(loc,to,size,power,col=(1,1,1)):
    d=bpy.data.lights.new('l','AREA'); d.size=size; d.energy=power; d.color=col; o=bpy.data.objects.new('l',d); bpy.context.collection.objects.link(o); o.location=loc
    o.rotation_euler=(Vector(to)-Vector(loc)).to_track_quat('-Z','Y').to_euler(); return o
def cam(loc,to,lens=70,ortho=None):
    d=bpy.data.cameras.new('c'); o=bpy.data.objects.new('c',d); bpy.context.collection.objects.link(o); o.location=loc; d.lens=lens
    if ortho: d.type='ORTHO'; d.ortho_scale=ortho
    o.rotation_euler=(Vector(to)-Vector(loc)).to_track_quat('-Z','Y').to_euler(); bpy.context.scene.camera=o; return o
def fin(o,m,smooth=True,sub=0,bevel=0,seg=3):
    if m: o.data.materials.clear(); o.data.materials.append(m)
    if bevel: b=o.modifiers.new('b','BEVEL'); b.width=bevel; b.segments=seg; b.limit_method='ANGLE'
    if sub: s=o.modifiers.new('s','SUBSURF'); s.levels=sub; s.render_levels=sub
    if smooth and hasattr(o.data,'polygons'):
        for p in o.data.polygons: p.use_smooth=True
    return o
def ball(loc,r,m,scale=(1,1,1),rot=(0,0,0),seg=48):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=seg,ring_count=seg//2,radius=r,location=loc,rotation=rot); o=bpy.context.object; o.scale=scale; return fin(o,m)
def cyl(loc,r,h,m,rot=(0,0,0),bevel=0,verts=64):
    bpy.ops.mesh.primitive_cylinder_add(vertices=verts,radius=r,depth=h,location=loc,rotation=rot); o=bpy.context.object; fin(o,m,smooth=True,bevel=bevel); 
    return o
def torus(loc,R,r,m,rot=(0,0,0),scale=(1,1,1)):
    bpy.ops.mesh.primitive_torus_add(major_radius=R,minor_radius=r,major_segments=96,minor_segments=24,location=loc,rotation=rot); o=bpy.context.object; o.scale=scale; return fin(o,m)
def box(loc,dim,m,rot=(0,0,0),bevel=.03):
    bpy.ops.mesh.primitive_cube_add(size=1,location=loc,rotation=rot); o=bpy.context.object; o.scale=dim; bpy.ops.object.transform_apply(location=False,rotation=False,scale=True); return fin(o,m,smooth=False,bevel=bevel)
def mesh(name,v,f,m,smooth=True,**k):
    d=bpy.data.meshes.new(name); d.from_pydata(v,[],f); d.update(); o=bpy.data.objects.new(name,d); bpy.context.collection.objects.link(o); return fin(o,m,smooth,**k)
def lathe(prof,m,n=96,loc=(0,0,0),sub=0,shape=None):
    v=[];f=[]
    for r,z in prof:
        for i in range(n):
            a=2*math.pi*i/n; k=shape(a,z) if shape else 1; v.append((r*k*math.cos(a),r*k*math.sin(a),z))
    for j in range(len(prof)-1):
        for i in range(n): a=j*n+i;b=j*n+(i+1)%n; f.append((a,b,b+n,a+n))
    o=mesh('lathe',v,f,m,sub=sub); o.location=loc; return o
def tube(pts,r,m,radii=None,cyclic=False):
    c=bpy.data.curves.new('t','CURVE'); c.dimensions='3D'; c.bevel_depth=r; c.bevel_resolution=8; c.resolution_u=16; c.use_fill_caps=True
    s=c.splines.new('NURBS'); s.points.add(len(pts)-1); s.use_endpoint_u=True; s.order_u=min(4,len(pts)); s.use_cyclic_u=cyclic
    for i,p in enumerate(pts): s.points[i].co=(*p,1); s.points[i].radius=radii[i] if radii else 1
    o=bpy.data.objects.new('t',c); bpy.context.collection.objects.link(o); c.materials.append(m); return o
def extr(poly,depth,m,bevel=.05,seg=5):
    c=bpy.data.curves.new('e','CURVE'); c.dimensions='2D'; c.fill_mode='BOTH'; c.extrude=depth/2; c.bevel_depth=bevel; c.bevel_resolution=seg
    s=c.splines.new('POLY'); s.points.add(len(poly)-1); s.use_cyclic_u=True
    for i,(x,y) in enumerate(poly): s.points[i].co=(x,y,0,1)
    o=bpy.data.objects.new('e',c); bpy.context.collection.objects.link(o); c.materials.append(m); o.rotation_euler=(math.pi/2,0,0); return o
def group(objs,rot=(0,0,0),loc=(0,0,0),scale=1):
    e=bpy.data.objects.new('g',None); bpy.context.collection.objects.link(e)
    for o in objs: o.parent=e
    e.rotation_euler=rot; e.location=loc; e.scale=(scale,)*3; return e
def save(p): bpy.context.scene.render.filepath=p; bpy.ops.render.render(write_still=True)

def puff(poly,H,m,c=(0,0),back=.35,n=14,pw=2.2):
    """volume gonfle a partir d'un contour etoile autour de c, face vers -Y"""
    N=len(poly);v=[];f=[];R=[math.sin(math.pi/2*j/n) for j in range(1,n+1)]
    for sg,h in((-1,H),(1,H*back)):
        b=len(v); v.append((c[0],sg*h,c[1]))
        for s in R:
            for x,y in poly: v.append((c[0]+(x-c[0])*s,sg*h*(1-s**pw)**(1/pw),c[1]+(y-c[1])*s))
        for i in range(N): q=(b,b+1+i,b+1+(i+1)%N); f.append(q if sg>0 else q[::-1])
        for j in range(n-1):
            for i in range(N): a=b+1+j*N+i;d=b+1+j*N+(i+1)%N;q=(a,a+N,d+N,d); f.append(q if sg>0 else q[::-1])
    o=mesh('puff',v,f,m); w=o.modifiers.new('w','WELD'); w.merge_threshold=.0005; return o

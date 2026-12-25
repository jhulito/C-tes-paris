import sys,os; sys.path.insert(0,os.path.dirname(__file__))
from common import *
out,W,H,s,lieu=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]),int(sys.argv[4]),sys.argv[5]; night=lieu in('nuit','neige'); VILLE=lieu in('jour','nuit'); random.seed(11)
reset(W,H,s,False); world((.10,.15,.42) if night else (.70,.84,1),.35 if night else .75)
# maillages regroupes par matiere : un seul objet Blender par matiere
LOT={}
def lot(m): return LOT.setdefault(m.name,(m,[],[]))
def qbox(c,d,m,bevel=0):
    _,v,f=lot(m); b=len(v); v+=[(c[0]+d[0]/2*x,c[1]+d[1]/2*y,c[2]+d[2]/2*z) for x in(-1,1) for y in(-1,1) for z in(-1,1)]
    f+=[tuple(b+i for i in q) for q in((0,1,3,2),(4,6,7,5),(0,4,5,1),(2,3,7,6),(0,2,6,4),(1,5,7,3))]
def qball(c,r,m,scale=(1,1,1),rot=None,seg=10):
    from mathutils import Euler
    _,v,f=lot(m); b=len(v); n=seg//2; R=Euler(rot).to_matrix() if rot else None
    for j in range(n+1):
        for i in range(seg):
            a=math.pi*j/n;q=2*math.pi*i/seg; w=Vector((r*scale[0]*math.sin(a)*math.cos(q),r*scale[1]*math.sin(a)*math.sin(q),r*scale[2]*math.cos(a)));w=R@w if R else w; v.append((c[0]+w[0],c[1]+w[1],c[2]+w[2]))
    f+=[(b+j*seg+i,b+(j+1)*seg+i,b+(j+1)*seg+(i+1)%seg,b+j*seg+(i+1)%seg) for j in range(n) for i in range(seg)]
def flush():
    for k,(m,v,f) in LOT.items(): mesh('lot',v,f,m,smooth='smooth' in m.name)
def sky():
    bpy.ops.mesh.primitive_plane_add(size=1,location=(0,90,18),rotation=(math.pi/2,0,0)); o=bpy.context.object; o.scale=(150,90,1); m=bpy.data.materials.new('ciel'); m.use_nodes=True; n=m.node_tree.nodes;l=m.node_tree.links; n.clear()
    g=n.new('ShaderNodeTexCoord');sp=n.new('ShaderNodeSeparateXYZ');r=n.new('ShaderNodeValToRGB');e=n.new('ShaderNodeEmission');u=n.new('ShaderNodeOutputMaterial');no=n.new('ShaderNodeTexNoise');mp=n.new('ShaderNodeMapping');cr=n.new('ShaderNodeValToRGB');mx=n.new('ShaderNodeMixRGB')
    C=[(.30,'#3a6fb0'),(.42,'#1fae9a'),(.55,'#2a4aa8'),(.75,'#0c1240')] if lieu=='neige' else [(.30,'#fff0d0'),(.40,'#bfe9ff'),(.50,'#6cc4f5'),(.75,'#1f86e0')] if lieu=='mer' else [(.30,'#ff9a5c'),(.40,'#c2558e'),(.52,'#4a3a9a'),(.75,'#101c58')] if night else [(.30,'#ffe3c2'),(.40,'#ffd9cf'),(.50,'#b5dcf6'),(.75,'#5aa9e8')]
    r.color_ramp.elements[0].position=C[0][0];r.color_ramp.elements[0].color=(*hexc(C[0][1]),1);r.color_ramp.elements[1].position=C[3][0];r.color_ramp.elements[1].color=(*hexc(C[3][1]),1)
    for p,c in C[1:3]: x=r.color_ramp.elements.new(p); x.color=(*hexc(c),1)
    mp.inputs['Scale'].default_value=(9,1.6,1) if lieu=='neige' else (5,14,1); no.inputs['Detail'].default_value=8; no.inputs['Scale'].default_value=1.1; cr.color_ramp.elements[0].position=.52;cr.color_ramp.elements[1].position=.72
    cr.color_ramp.elements[0].color=(0,0,0,1);cr.color_ramp.elements[1].color=(.8,.8,.8,1) if not night else ((.95,.95,.95,1) if lieu=='neige' else (.35,.35,.35,1)); mx.inputs[2].default_value=(*hexc('#46ffb0' if lieu=='neige' else '#ff9fae' if night else '#fff6f0'),1)
    l.new(g.outputs['Generated'],sp.inputs[0]);l.new(sp.outputs[1],r.inputs[0]);l.new(g.outputs['Generated'],mp.inputs[0]);l.new(mp.outputs[0],no.inputs['Vector']);l.new(no.outputs[0],cr.inputs[0]);l.new(cr.outputs[0],mx.inputs[0]);l.new(r.outputs[0],mx.inputs[1]);l.new(mx.outputs[0],e.inputs[0]);l.new(e.outputs[0],u.inputs[0]); e.inputs[1].default_value=.75 if night else 1.0
    o.data.materials.append(m)
sky()
iron=mat('fer','#ffb648' if night else '#8a6a50',.5,metal=.2,emit=1.5 if night else 0)
def struts(L,r):
    c=bpy.data.curves.new('f','CURVE'); c.dimensions='3D'; c.bevel_depth=r; c.bevel_resolution=1; c.materials.append(iron)
    for a,b in L:
        q=c.splines.new('POLY'); q.points.add(1); q.points[0].co=(*a,1); q.points[1].co=(*b,1)
    o=bpy.data.objects.new('f',c); bpy.context.collection.objects.link(o); return o
def eiffel(loc,k):
    hw=lambda z: 2.35*math.exp(-z*.40)+.07; lw=lambda z: max(.0,.95*math.exp(-z*.33)); A=[];B=[]
    zs=[i*.32 for i in range(37)]
    for a,b in zip(zs,zs[1:]):
        for sx in(-1,1):
            for sy in(-1,1):
                P=lambda z,i,j:(sx*(hw(z)-i*lw(z)),sy*(hw(z)-j*lw(z)),z)
                if a<4.2:
                    for i,j in((0,0),(1,0),(0,1),(1,1)): A.append((P(a,i,j),P(b,i,j)))
                    for (i,j),(m,n) in(((0,0),(1,0)),((0,0),(0,1)),((1,0),(1,1)),((0,1),(1,1))): B+=[(P(a,i,j),P(b,m,n)),(P(a,m,n),P(b,i,j))]
                else: A.append((P(a,0,0),P(b,0,0)))
        if a>=4.2:
            for u in(-1,1):
                w,v=hw(a),hw(b); B+=[((-w,u*w,a),(v,u*v,b)),((w,u*w,a),(-v,u*v,b)),((u*w,-w,a),(u*v,v,b)),((u*w,w,a),(u*v,-v,b))]
    for u in(-1,1):
        q=[(1.45*math.cos(math.pi*i/16),1.45*math.sin(math.pi*i/16)*.95+.35) for i in range(17)]
        for (x0,z0),(x1,z1) in zip(q,q[1:]): A+=[((x0,u*1.75,z0),(x1,u*1.75,z1)),((u*1.75,x0,z0),(u*1.75,x1,z1))]
    os=[struts(A,.05),struts(B,.022)]
    for z,h in((1.9,.22),(4.1,.18),(10.6,.14)): w=hw(z)*2+.25; os.append(box((0,0,z),(w,w,h),iron,bevel=.02))
    os.append(cyl((0,0,12),.05,1.4,iron)); g=group(os,(0,0,.5),loc,k)
    if night:
        gl=mat('scin','#fff4c8',.3,emit=14)
        for i in range(110): z=random.uniform(.2,11); w=hw(z); f=random.choice([-1,1]); qball((loc[0]+k*random.uniform(-w,w),loc[1]-k*w*1.1,loc[2]+k*z),.05*k/1.6,gl,seg=8)
if VILLE: eiffel((7.3,40,-2.2),1.75)
fac=[mat('fa%d'%i,c,.85) for i,c in enumerate(('#f3e3c6','#ead6b4','#f7ecd8','#e6cfae'))]; zinc=[mat('zi%d'%i,c,.35,metal=.45) for i,c in enumerate(('#8ea3b5','#7b91a6','#9fb1c0'))]; tc=mat('tc','#c8663c',.8); wd=mat('vit','#33455c',.15,coat=1); wl=mat('vitl','#ffc861',.4,emit=5); fr=mat('cor','#f8f0e0',.8)
AR=[mat('smooth_ar%d'%i,c if not night else '#1f4a3a',.9) for i,c in enumerate(('#6aa65a','#86b868','#4f8f55'))]; FE=[mat('smooth_fe%d'%i,c,.6) for i,c in enumerate(('#3f8f42','#5aa850'))]; FL=[mat('smooth_fl%d'%i,c,.5) for i,c in enumerate(('#e8304a','#ff6f8a'))]
def bat(x,y,z,w,d,h):
    qbox((x,y,z+h/2),(w,d,h),random.choice(fac),bevel=.02); qbox((x,y,z+h),(w+.16,d+.16,.12),fr,bevel=.02); r=random.uniform(.8,1.15); t=.24
    v=[(-w/2,-d/2,0),(w/2,-d/2,0),(w/2,d/2,0),(-w/2,d/2,0),(-w/2+t,-d/2+t,r),(w/2-t,-d/2+t,r),(w/2-t,d/2-t,r),(-w/2+t,d/2-t,r)]
    o=mesh('toit',v,[(0,1,5,4),(1,2,6,5),(2,3,7,6),(3,0,4,7),(4,5,6,7)],random.choice(zinc),smooth=False); o.location=(x,y,z+h+.06); n=max(2,int(w/.62))
    for i in range(n):
        X=x-w/2+(i+.5)*w/n
        for k in range(3):
            q=wl if night and random.random()<.5 else wd; qbox((X,y-d/2-.01,z+h-.5-k*.85),(.27,.06,.52),q,bevel=0); qbox((X,y-d/2-.05,z+h-.8-k*.85),(.40,.08,.05),fr,bevel=0)
        if i%2==0: qbox((X,y-d/2+.16,z+h+.42),(.34,.4,.5),fr,bevel=.02); qbox((X,y-d/2-.05,z+h+.42),(.2,.04,.34),wl if night and random.random()<.7 else wd,bevel=0)
    for i in range(random.randint(1,2)):
        X=x+random.uniform(-w/3,w/3); qbox((X,y,z+h+r+.2),(.8,.3,.6),fr,bevel=.02)
        for j in range(4): qbox((X-.27+.18*j,y,z+h+r+.62),(.1,.1,.28),tc)
for row,(y,z) in enumerate(((13,-7.0),(18,-6.7),(24,-6.4),(31,-6.0)) if VILLE else ()):
    x=-22-row*3
    while x<24+row*3:
        w=random.uniform(2.4,4.2); bat(x+w/2,y+random.uniform(-.6,.6),z,w,2.6,random.uniform(3.2,4.7)+row*.15); x+=w+random.uniform(0,.15)
for i in range(26 if VILLE else 0): qball((random.uniform(-24,24),random.uniform(15,30),random.uniform(-3.6,-2.8)),random.uniform(.5,1),AR[i%3],seg=12)
def relief(y,base,h,w,m,m2,seed,step=.45,dep=9,f=.16):
    from mathutils import noise
    nx=int(w/step);ny=int(dep/step);v=[];fa=[]
    for j in range(ny+1):
        for i in range(nx+1):
            X=-w/2+i*step;Y=j*step;k=math.sin(math.pi*min(1,j/ny*.5+.0)); n=noise.ridged_multi_fractal(Vector((X*f+seed,Y*f,seed)),1.0,2.1,6,1.0,2.0)
            v.append((X,y+Y,base+k*h*(.25+.42*n)*(1+.35*math.sin(X*.13+seed))*(min(1,(1-abs(X)/(w/2))*2.6)**.8 if lieu=='mer' else 1)))
    fa=[(a:=j*(nx+1)+i,a+1,a+nx+2,a+nx+1) for j in range(ny) for i in range(nx)]
    o=mesh('relief',v,fa,m,smooth=True)
    if m2:
        o.data.materials.append(m2)
        for q in o.data.polygons: q.material_index=1 if q.normal.z<.50 else 0
    return o
if lieu=='neige':
    sn=mat('neige','#e8f1ff',.6); ro=mat('roche','#51607e',.9); sa=mat('sapin','#1d4a44',.9); sb=mat('sapinb','#dfeaff',.7); bo=mat('chalet','#7a4322',.7)
    light((-20,5,22),(4,48,2),14,30000,(.62,.80,1)); light((14,8,16),(0,24,-4),10,3500,(.55,.75,1)); relief(48,-7,21,95,sn,ro,3.1); relief(33,-7.5,9,75,sn,ro,8.4,f=.2); relief(12,-6.6,1.6,60,sn,None,5.2,dep=20,f=.05)
    for i in range(130):
        X=random.uniform(-20,20);Y=random.uniform(13,29);k=random.uniform(.6,1.15); Z=-5.6+(Y-13)*.10
        for j in range(4): R=(.75-.16*j)*k; lathe([(R,0),(R*.55,.34*k),(.02,.85*k)],sa,10,loc=(X,Y,Z+j*.48*k)); lathe([(R*.80,.13*k),(R*.5,.40*k),(.02,.88*k)],sb,10,loc=(X,Y-.03,Z+j*.48*k+.02))
    for X,Y in((-6.6,17),(-3.2,22),(5.2,18.5),(8.6,24),(1.0,26)):
        Z=-4.9+(Y-13)*.10; qbox((X,Y,Z+.7),(2.6,2,1.5),bo); v=[(-1.7,-1.4,0),(1.7,-1.4,0),(1.7,1.4,0),(-1.7,1.4,0),(0,-1.4,1.25),(0,1.4,1.25)]; o=mesh('t',v,[(0,1,4),(3,5,2),(0,4,5,3),(1,2,5,4),(0,3,2,1)],sn,smooth=False,bevel=.12); o.location=(X,Y,Z+1.4)
        for dx in(-.7,0,.7): qbox((X+dx,Y-1.02,Z+.8),(.38,.06,.5),wl)
        qbox((X,Y-1.42,Z+1.75),(.32,.05,.34),wl)
    st=mat('smooth_et','#ffffff',.5,emit=6)
    for i in range(90): qball((random.uniform(-32,32),85,random.uniform(12,36)),random.uniform(.05,.13),st,seg=6)
if lieu=='mer':
    o=mesh('eau',[(-160,9,-5.2),(160,9,-5.2),(160,89,-5.2),(-160,89,-5.2)],[(0,1,2,3)],mat('eau','#0a86b8',.12,coat=1,bump=(1.1,1.0))); ve=mat('gar','#6f9a4a',.95); rk=mat('cal','#d9c3a0',.9)
    relief(44,-6.4,11,46,ve,rk,2.2,f=.14).location.x=-26; relief(60,-6.4,8,60,ve,rk,6.7,f=.12).location.x=34
    PA=[mat('pa%d'%i,c,.85) for i,c in enumerate(('#ffd9a0','#ffb38a','#ff9f8f','#ffe9c4','#f7c6a8','#fff3dc'))]; RO=mat('tuile','#d4623a',.85); VO=mat('volet','#2f8f9a',.6)
    for i in range(46):
        k=i%4; X=-14.5+random.uniform(0,10.5)-k*.9; Y=24+k*3.1; Z=-5.3+k*1.05; w=random.uniform(1.2,1.9);h=random.uniform(1.6,2.8); qbox((X,Y,Z+h/2),(w,1.4,h),random.choice(PA))
        o=mesh('t',[(-w/2-.1,-.8,0),(w/2+.1,-.8,0),(w/2+.1,.8,0),(-w/2-.1,.8,0),(-w/2-.1,0,.42),(w/2+.1,0,.42)],[(0,1,5,4),(2,3,4,5),(0,4,3),(1,2,5)],RO,smooth=False); o.location=(X,Y,Z+h)
        for a in range(2):
            for b in range(int(h/.75)): x=X-w/4+a*w/2; z=Z+h-.5-b*.72; qbox((x,Y-.71,z),(.2,.05,.34),wd); qbox((x-.17,Y-.73,z),(.11,.04,.36),VO); qbox((x+.17,Y-.73,z),(.11,.04,.36),VO)
    cl=mat('smooth_toile','#ffffff',.6); hu=[mat('coq%d'%i,c,.3,coat=1) for i,c in enumerate(('#ffffff','#e8304a','#1f5fc0'))]
    for i,(X,Y,k) in enumerate(((3.4,20,1.0),(6.4,27,1.15),(1.4,33,1.0),(9.8,36,1.3),(-1.5,24,.7),(5.0,44,1.2),(12.5,30,1.1))):
        qbox((X,Y,-5.0),(1.5*k,.5*k,.34*k),hu[i%3]); mesh('v',[(X-.08*k,Y,-4.6),(X-.08*k,Y,-4.6+2.5*k),(X-.9*k,Y,-4.6)],[(0,1,2)],cl,smooth=False); mesh('v',[(X+.04*k,Y,-4.6),(X+.04*k,Y,-4.6+2.2*k),(X+.75*k,Y,-4.6)],[(0,1,2)],hu[(i+1)%3] if i%2 else cl,smooth=False); qbox((X-.02,Y,-3.4),(.04,.04,2.6*k),hu[0])
# verriere
br=mat('lai','#d9a840',.2,1); wh=mat('mont','#1f4f4a',.35,coat=.5)
for x in(-5.4,-2.7,0,2.7,5.4): box((x,2,1.6),(.13,.18,9),wh,bevel=.03)
for z in(-1.4,2.2,4.6): box((0,2,z),(12,.16,.11),wh,bevel=.03)
for c in(-4.05,-1.35,1.35,4.05): tube([(c-1.3,1.95,2.25),(c-1.25,1.95,3.4),(c-.6,1.95,4.3),(c,1.95,4.5),(c+.6,1.95,4.3),(c+1.25,1.95,3.4),(c+1.3,1.95,2.25)],.05,wh)
box((0,1.6,-2.1),(13,1.4,.16),mat('pl','#f4f3ef',.12,coat=1)); box((0,1.9,-4),(13,1,3.7),wh)
for X in(-3.9,-2.6,2.6,3.9):
    lathe([(0,0),(.26,0),(.36,.5),(.39,.53),(.33,.53),(0,.48)],br,48,loc=(X,1.45,-2.0))
    for i in range(60): a=random.uniform(0,6.28);r=random.uniform(0,.42); qball((X+r*math.cos(a),1.45+r*math.sin(a)*.7,-1.45+random.uniform(0,.5)),.09,FE[i%2],(1,.5,.3),(random.random()*3,random.random()*3,a),seg=8)
    for i in range(16): a=random.uniform(0,6.28);r=random.uniform(.05,.45); qball((X+r*math.cos(a),1.3+r*math.sin(a)*.6,-1.2+random.uniform(0,.45)),.085,FL[i%2],seg=10)
if night: light((-6,-3,6),(0,3,0),3,260,(1,.75,.5)); light((0,8,8),(0,20,-3),12,2200,(.45,.5,1))
else:
    d=bpy.data.lights.new('sol','SUN'); d.energy=3.4; d.angle=.04; d.color=(1,.88,.70); o=bpy.data.objects.new('sol',d); bpy.context.collection.objects.link(o); o.rotation_euler=(math.radians(52),0,math.radians(-48)); light((0,-5,5),(0,2,0),5,380)
c=cam((0,-11,1.2),(0,2,1.05),lens=50); c.data.sensor_fit='VERTICAL'; c.data.sensor_height=36; c.data.dof.use_dof=True; c.data.dof.focus_distance=30; c.data.dof.aperture_fstop=2.4
flush(); save(out)

import sys,os; sys.path.insert(0,os.path.dirname(__file__))
from common import *
import numpy as np
from skimage import measure
rng=np.random.default_rng(4); random.seed(4)
A=np.array
def smin(a,b,k): h=np.clip(.5+.5*(b-a)/k,0,1); return b*(1-h)+a*h-k*h*(1-h)
def smax(a,b,k): return -smin(-a,-b,k)
def ell(P,c,r): q=(P-A(c))/A(r); l=np.linalg.norm(q,axis=-1); g=np.linalg.norm(q/A(r),axis=-1); return l*(l-1)/np.maximum(g,1e-6)
def cap(P,a,b,r1,r2=None):
    a,b=A(a,float),A(b,float); r2=r1 if r2 is None else r2; ab=b-a; h=np.clip(((P-a)@ab)/(ab@ab),0,1); return np.linalg.norm(P-a-h[...,None]*ab,axis=-1)-(r1+(r2-r1)*h)
def chain(P,pts,r,k=.02):
    d=None
    for i in range(len(pts)-1):
        c=cap(P,pts[i],pts[i+1],r[i] if hasattr(r,'__len__') else r,r[i+1] if hasattr(r,'__len__') else r); d=c if d is None else smin(d,c,k)
    return d
def lipz(x,o): return -.575+o+(1.05 if HAPPY else .80)*x*x
def lipy(x): return -.885+1.05*x*x
BLINK=False;HAPPY=False
EY=(.285,-.62,.06)
def head(P):
    X=P.copy(); X[...,0]=np.abs(X[...,0]); h=.025 if HAPPY else 0
    d=ell(P,(0,.12,.36),(.79,.9,.84)); d=smin(d,ell(P,(0,-.05,-.26),(.81,.78,.84)),.25)
    d=smin(d,ell(P,(0,-.2,-.70),(.56,.56,.38)),.22); d=smin(d,ell(P,(0,-.70,-.86),(.19,.14,.13)),.14)
    d=smin(d,ell(X,(.42,-.53,-.24+h),(.27,.25,.22)),.18); d=smin(d,ell(X,(.42,-.30,-.62),(.28,.3,.26)),.24)
    d=smin(d,ell(P,(0,-.34,-1.02),(.46,.40,.16)),.10)
    d=smin(d,chain(X,[(0,-.76,.24),(.2,-.77,.28),(.42,-.64,.25),(.56,-.46,.15)],[.08,.085,.08,.06]),.13)
    d=smax(d,-ell(X,(.29,-.92,.06),(.17,.17,.11)),.14)
    d=smin(d,chain(P,[(0,-.78,.16),(0,-.90,0),(0,-1.0,-.15)],[.065,.08,.11]),.1)
    d=smin(d,ell(P,(0,-1.02,-.20),(.14,.125,.115)),.07); d=smin(d,ell(X,(.13,-.90,-.235),(.08,.1,.072)),.05)
    d=smax(d,-ell(X,(.064,-.98,-.312),(.034,.055,.03)),.025)
    d=smin(d,ell(P,(0,-.77,-.53),(.34,.14,.17)),.13)
    e=np.linalg.norm(X-A(EY),axis=-1)-.182; d=smin(d,e,.06)
    d=smin(d,chain(X,[(.14,-.795,.115),(.28,-.82,.135),(.41,-.745,.10)],[.016,.022,.016]),.035)
    if BLINK: d=smax(d,-chain(X,[(.16,-.79,.02),(.285,-.815,.0),(.41,-.735,.02)],.005),.02)
    else: d=smax(d,-ell(X,(EY[0],-.82,.05),(.134,.2,.047 if HAPPY else .062)),.014)
    d=smax(d,-chain(X,[(.14,-.84,.175),(.28,-.865,.19),(.43,-.75,.14)],.006),.035)
    d=smax(d,-chain(X,[(.21,-.94,-.25),(.32,-.86,-.36),(.385,-.79,-.48)],.010),.06)
    for z in(.42,.50): d=smax(d,-chain(P,[(-.36,-.71,z),(-.14,-.80,z+.02),(.14,-.80,z+.02),(.36,-.71,z)],.003),.03)
    for a in(-.05,.02): d=smax(d,-cap(X,(.52,-.62,.05+a*.6),(.62,-.49,.05+a*1.7),.003),.025)
    n=.34; xs=np.linspace(-.32,.32,15)
    up=chain(P,[(x,lipy(x)-.012,lipz(x,.022+(.010 if .03<abs(x)<.12 else 0))) for x in xs],[.008+.024*(1-(abs(x)/n)**2) for x in xs]); lo=chain(P,[(x,lipy(x)-.014,lipz(x,-.042)) for x in xs],[.008+.038*(1-(abs(x)/n)**1.8) for x in xs])
    d=smin(d,up,.035); d=smin(d,lo,.035); d=smax(d,-chain(P,[(x,lipy(x)-.055,lipz(x,-.006)) for x in np.linspace(-.35,.35,15)],.006),.018)
    th=.3; Y=X-A((.84,.03,-.04)); Z=np.stack([Y[...,0]*np.cos(th)-Y[...,1]*np.sin(th),Y[...,0]*np.sin(th)+Y[...,1]*np.cos(th),Y[...,2]],-1)
    ear=ell(Z,(0,.06,.0),(.075,.18,.25)); ear=smin(ear,ell(Z,(0,.0,-.19),(.06,.1,.1)),.05); ear=smax(ear,-ell(Z,(.08,.04,.03),(.07,.12,.17)),.03); ear=smin(ear,ell(Z,(.02,.07,.03),(.05,.06,.1)),.04)
    d=smin(d,ear,.05); return smin(d,cap(P,(0,.16,-.6),(0,.22,-1.9),.48,.5),.16)
def march(fn,lo,hi,st,name,m,colf=None):
    ax=[np.arange(l,h,st) for l,h in zip(lo,hi)]; V=np.empty([len(a) for a in ax],np.float32); yy,zz=np.meshgrid(ax[1],ax[2],indexing='ij')
    for i,x in enumerate(ax[0]): V[i]=fn(np.stack([np.full_like(yy,x),yy,zz],-1))
    v,f,_,_=measure.marching_cubes(V,0,spacing=(st,)*3); v+=A(lo); f=f[:,::-1]
    d=bpy.data.meshes.new(name); d.from_pydata(v.tolist(),[],f.tolist()); d.update(); o=bpy.data.objects.new(name,d); bpy.context.collection.objects.link(o); fin(o,m)
    if colf is not None:
        c=np.clip(colf(v),0,1); at=d.color_attributes.new('col','FLOAT_COLOR','POINT'); at.data.foreach_set('color',np.concatenate([c,np.ones((len(c),1))],1).ravel().astype(np.float32))
        nt=m.node_tree; n=nt.nodes.new('ShaderNodeVertexColor'); n.layer_name='col'; b=[q for q in nt.nodes if q.type=='BSDF_PRINCIPLED'][0]; nt.links.new(n.outputs[0],b.inputs['Base Color'])
    return o,v
def noise(v,f,s): 
    r=np.random.default_rng(s); q=np.zeros(len(v))
    for _ in range(14): k=r.normal(0,f,3); q+=np.sin(v@k+r.uniform(0,6.28))
    return q/3.7
def bearded(v):
    ax=np.abs(v[:,0]); jaw=np.clip((-.33-.35*np.clip(ax-.35,0,1)*-1-v[:,2])/.12,0,1)*np.clip((.18-v[:,1])/.2,0,1)*np.clip((v[:,2]+1.16)/.1,0,1)
    side=np.clip((ax-.64)/.08,0,1)*np.clip((.12-v[:,2])/.1,0,1)*np.clip((.12-v[:,1])/.12,0,1)*np.clip((v[:,1]+.42)/.1,0,1)*(ax<.86)
    lip=np.exp(-((v[:,2]-lipz(ax,0)+.01)/.065)**4)*(ax<.3)*(v[:,1]<-.6); cheek=np.clip(1-(((ax-.36)/.2)**2+((v[:,2]+.28)/.2)**2),0,1)*3
    return np.clip(np.maximum(jaw,side)-lip-cheek,0,1)
def skin(v):
    X=v.copy(); X[:,0]=np.abs(X[:,0]); g=lambda c,r: np.exp(-(((X-A(c))/r)**2).sum(1))[:,None]
    b=A(hexc('#e2ae8f')); red=A(hexc('#d07060')); c=np.repeat(b[None],len(v),0)
    for p,r,k in(((.46,-.66,-.25),.23,.40),((0,-1.06,-.2),.16,.32),((.88,.05,0),.25,.35),((0,-.82,-.86),.15,.12)): w=g(p,r)*k; c=c*(1-w)+red*w
    w=np.clip(noise(v,8,1)*.05+.03,0,.14)[:,None]; c=c*(1-w)+red*w; c=c*(1+noise(v,30,2)*.018)[:,None]
    ax=np.abs(v[:,0]); z0=lipz(ax,0); w=(np.clip(1-ax/.33,0,1)**.35*np.exp(-((v[:,2]-z0+.01)/.05)**4)*(v[:,1]<-.6))[:,None]*.6; c=c*(1-w)+A(hexc('#b9625a'))*w
    # ligne des cils
    w=np.exp(-((np.abs(X[:,0]-EY[0])/.135)**6+((v[:,2]-.115)/.018)**2))[:,None]*.45*(v[:,1]<-.6)[:,None]; c=c*(1-w)+A(hexc('#6b4238'))*w
    return c*(1+rng.normal(0,.01,(len(v),1)))
def strands(roots,dirs,length,r,cols,curl=.25):
    ms=[mat('hair%d'%i,c,.45) for i,c in enumerate(cols)]
    for mi,m in enumerate(ms):
        c=bpy.data.curves.new('h','CURVE'); c.dimensions='3D'; c.bevel_depth=r; c.bevel_resolution=1; c.materials.append(m)
        for i in range(mi,len(roots),len(ms)):
            p=A(roots[i]);d=A(dirs[i],float);L=length*(.7+.6*random.random()); s=c.splines.new('POLY'); s.points.add(3); j=rng.normal(0,curl,3)*L
            for k in range(4): t=k/3; q=p+d*L*t+j*t*t*.6; s.points[k].co=(*q,1); s.points[k].radius=1-.75*t
        o=bpy.data.objects.new('h',c); bpy.context.collection.objects.link(o)
def build_head(res=.016):
    m=mat('skin','#e2ae8f',.47,sss=.3,bump=(80,.10)); o,v=march(head,(-1.2,-1.25,-1.95),(1.2,1.25,1.3),res,'head',m,skin)
    if not BLINK:
        w=mat('eye','#e2d9d0',.06,coat=1)
        for s in(-1,1):
            c=A((s*EY[0],EY[1],EY[2])); q=A((s*.03,-1,-.06)); q=q/np.linalg.norm(q)
            n=140; ang=np.linspace(0,math.pi*.7,n); a=Vector((0,0,1)).rotation_difference(Vector(q)).to_matrix(); vs=[];cs=[];fs=[]; rg=np.random.default_rng(3).normal(0,1,96)
            for i,th in enumerate(ang):
                for k in range(96):
                    ph=2*math.pi*k/96; vs.append(tuple(Vector(c)+a@Vector((.159*math.sin(th)*math.cos(ph),.159*math.sin(th)*math.sin(ph),.159*math.cos(th)))))
                    wh=A(hexc('#ddd2c8')); ir=A(hexc('#5f7f94'))*(1+.22*rg[k])*(1.25 if th<.4 else .9); pu=A((.004,.004,.004)); e=1/(1+math.exp((th-.24)*70)); g=1/(1+math.exp((th-.60)*45)); li=math.exp(-((th-.58)/.07)**2)*.6
                    cs.append((pu*e+ir*(1-e)*(1-li))*g+wh*(1-g))
                    if i<n-1: x=i*96+k;y=i*96+(k+1)%96; fs.append((x,x+96,y+96,y))
            w=mat('oeil%d'%s,'#ffffff',.12); o2=mesh('oeil',vs,fs,w); at=o2.data.color_attributes.new('col','FLOAT_COLOR','POINT'); at.data.foreach_set('color',np.concatenate([np.clip(A(cs),0,1),np.ones((len(cs),1))],1).ravel().astype(np.float32))
            nt=w.node_tree; nn=nt.nodes.new('ShaderNodeVertexColor'); nn.layer_name='col'; nt.links.new(nn.outputs[0],[z for z in nt.nodes if z.type=='BSDF_PRINCIPLED'][0].inputs['Base Color'])
    def drop(x,z):
        y=-1.25
        for _ in range(60):
            k=float(head(A([[x,y,z]]))[0]); y+=k*.8
            if k<.002: break
        return (x,y,z)
    R=[];D=[]
    for s in(-1,1):
        for i in range(300):
            u=random.random(); R.append(drop(s*(.12+.38*u),.245+.085*math.sin(u*2.7)-.02*u+random.gauss(0,.016*(1.2-u*.7)))); D.append((s*(.8+.2*u),-.2+.45*u,.5-.8*u))
    strands(R,D,.075,.003,['#8a7c72','#6b5c52','#aaa098'],.2)
    ax=np.abs(v[:,0]); hs=v[(v[:,2]>-.2)&(v[:,2]<.66)&(ax>.5)&(v[:,1]>-.34+.28*np.clip(.2-v[:,2],0,1))&(ax<.86)]; hs=hs[~((np.abs(hs[:,0])>.76)&(hs[:,2]<.25)&(hs[:,1]<.3)&(hs[:,1]>-.17))]
    I=rng.choice(len(hs),min(9000,len(hs)),replace=False); R=hs[I]; D=[(np.sign(p[0])*.2,.75,-.6) for p in R]; strands(R,D,.11,.0036,['#c9c4bf','#a39b95','#e2deda','#8f867f'],.2)
    return o
def toque():
    m=mat('toile','#f7f7f5',.85,sheen=.3,bump=(140,.12))
    B=lathe([(.80,.40),(.835,.40),(.85,.42),(.865,.75),(.885,1.02),(.89,1.06),(.86,1.08),(.82,1.06)],m,160); B.rotation_euler=(-.1,0,0)
    ph=[random.uniform(-.09,.09) for _ in range(26)]
    def sh(a,z):
        k=a/(2*math.pi)*26; i=int(k)%26; w=math.cos(2*math.pi*(k+ph[i]*math.sin(math.pi*(k%1)))); amp=.05*min(1,max(0,(z-1.02)/.25))*(1 if z<2.05 else max(.3,1-(z-2.05)*2)); return 1+amp*w+.018*math.sin(3*a+z*2.2)+.012*math.sin(5*a-3*z)
    C=lathe([(.84,1.03),(.90,1.1),(.98,1.25),(1.05,1.5),(1.11,1.75),(1.16,1.95),(1.17,2.08),(1.12,2.2),(1.0,2.28),(.8,2.32),(.55,2.32),(.3,2.29),(.02,2.27)],m,416,sub=1,shape=sh); C.rotation_euler=(-.1,.05,0)
def studio(w,h,s):
    reset(w,h,s); world((.80,.89,1),.42); light((-5,-5,4.5),(0,0,0),2.2,560,(1,.94,.86)); light((5,-4,2),(0,0,0),3,130,(.85,.93,1)); light((3,4,4),(0,0,.5),2.5,400); light((-4,3,2),(0,0,.5),2,260); light((0,-7,-3),(0,0,-.5),4,35)

def torso(P):
    X=P.copy(); X[...,0]=np.abs(X[...,0])
    d=ell(P,(0,.22,-3.1),(1.58,.98,1.25)); d=smin(d,ell(P,(0,-.05,-4.3),(1.78,1.35,1.5)),.5)
    d=smin(d,cap(X,(0,.28,-1.95),(1.46,.28,-2.36),.48,.52),.35); d=smin(d,cap(P,(0,.2,-1.5),(0,.25,-2.2),.5,.7),.3)
    x,y,z=P[...,0],P[...,1],P[...,2]
    d=d+.014*np.sin(z*7+np.abs(x)*5+1.5*np.sin(x*2.3))*np.clip(np.abs(x)-.35,0,1)+.012*np.sin(z*11-x*3)*np.clip(-3.4-z,0,1)
    # pan croise de la veste
    pan=np.maximum(np.maximum(np.abs(x+.02)-(.62+.08*(z+3)),z+1.95),-(z+6)); d=np.where((y<0),smax(d,-9,.01)-.035*(1/(1+np.exp(pan*60))),d)
    return d
def surf(fn,x,z,y0=-2.9):
    y=y0
    for _ in range(80):
        k=float(fn(A([[x,y,z]],float))[0]); y+=k*.7
        if k<.003: break
    return y
def cloth(): return mat('veste','#f6f7f8',.82,sheen=.35,bump=(170,.14))
def build_body(res=.03):
    m=cloth(); march(torso,(-2.4,-1.7,-5.4),(2.4,1.6,-1.3),res,'torse',m); nv=mat('marine','#16264d',.7,sheen=.4,bump=(120,.12)); bt=mat('bouton','#16264d',.25,coat=1)
    for z in(-2.35,-2.95,-3.55,-4.15):
        for x in(-.43,.39): y=surf(torso,x,z); o=ball((x,y-.02,z),.085,bt,(1,.5,1)); torus((x,y-.045,z),.05,.012,bt,(math.pi/2,0,0))
    # col droit ouvert devant
    n=80;v=[];f=[]
    for j,(r,z) in enumerate([(.63,-1.72),(.6,-1.5),(.585,-1.27),(.56,-1.25),(.55,-1.5),(.56,-1.72)]):
        for i in range(n+1): a=math.radians(-90+16+(328)*i/n); fr=max(0,-math.sin(a)); v.append((r*1.02*math.cos(a),.2+r*1.05*math.sin(a),z-.16*fr**2))
    for j in range(5):
        for i in range(n): a=j*(n+1)+i; f.append((a,a+1,a+n+2,a+n+1))
    mesh('col',v,f,m,sub=1)
    tube([(.61*math.cos(math.radians(a)),.2+.62*math.sin(math.radians(a)),-1.262-.16*max(0,-math.sin(math.radians(a)))**2) for a in range(-74,255,8)],.018,nv)
    # foulard marine
    def fl(P):
        q=P-A((0,.18,0)); r=np.sqrt((q[...,0]/1.0)**2+(q[...,1]/1.05)**2); z=P[...,2]+1.4+.2*np.clip(-P[...,1],0,1)**1.2; a=np.arctan2(q[...,1],q[...,0])
        d=np.sqrt(((r-.5)/.8)**2+(z/1.5)**2)-.1+.012*np.sin(z*55+a*5); d=smin(d,ell(P,(0,-.47,-1.62),(.13,.12,.12)),.05)
        for s in(-1,1): d=smin(d,cap(P,(s*.05,-.52,-1.68),(s*.24,-.66,-1.98),.05,.1),.04)
        return d+.01*np.sin(P[...,0]*45)*(P[...,2]<-1.6)
    march(fl,(-.9,-.95,-2.2),(.9,1.0,-1.0),.018,'foulard',nv)
def hand(P):
    d=ell(P,(-.23,.02,0),(.15,.17,.28)); d=smin(d,cap(P,(-.27,.08,-.18),(-.46,.2,-.5),.15,.17),.1)
    for i,z in enumerate((.2,.07,-.06,-.185)):
        R=.185-.006*i; pts=[(R*math.cos(math.radians(a))*1.05-.02,R*math.sin(math.radians(a)),z+(.02 if a>300 else 0)) for a in(190,225,262,300,340,375)]
        d=smin(d,chain(P,pts,[.078,.08,.078,.07,.064,.056] if i<3 else [.068,.068,.066,.06,.055,.05],.02),.025)
    return smin(d,chain(P,[(-.22,.1,.16),(-.1,.2,.26),(.06,.16,.31),(.14,.05,.32)],[.09,.085,.072,.06],.03),.05)
def build_arm(side,tool,res=.022):
    """bras cote gauche de l'image, retourne pour l'autre"""
    m=cloth(); sh,el,wr=A((-1.58,.28,-2.46)),A((-2.18,-.3,-3.6)),A((-1.5,-1.7,-3.0))
    def sl(P):
        x,y,z=P[...,0],P[...,1],P[...,2]; d=smin(cap(P,sh,el,.52,.45),cap(P,el,wr,.45,.29),.12)
        return d+.018*np.sin(z*9+x*6+2*np.sin(y*3))+.02*np.sin((x+y*1.3)*8)*np.exp(-((P-el)**2).sum(-1)/.35)
    a,_=march(sl,(-2.9,-2.2,-4.4),(-.85,.9,-1.8),.026,'manche',m); os=[a]
    dr=(wr-el)/np.linalg.norm(wr-el); c=wr+dr*.12; cu=lathe([(.24,-.17),(.29,-.17),(.305,-.15),(.31,.15),(.295,.17),(.25,.17)],m,64); cu.location=c; cu.rotation_euler=Vector(dr).to_track_quat('Z','Y').to_euler(); os.append(cu)
    sk=mat('main','#e0a78a',.48,sss=.25,bump=(60,.12)); h,_=march(hand,(-.75,-.5,-.8),(.5,.6,.55),.013,'main',sk); H=c+dr*.2+A((.36,-.12,.32)); g=[h]
    st=mat('inox','#c9ced6',.14,1); wd=mat('bois','#8a4a22',.35,coat=.6,bump=(9,.25))
    if tool=='louche': g+=[tube([(0,0,1.25),(0,0,0),(0,0,-1.7)],.055,st),ball((0,0,1.27),.075,st),lathe([(0,-.32),(.2,-.28),(.33,-.14),(.36,0),(.34,0),(.3,-.13),(.18,-.24),(0,-.28)],st,loc=(0,-.1,-1.75))]
    else: g+=[lathe([(0,-.62),(.2,-.62),(.23,-.58),(.23,-.4),(.15,-.3),(.12,0),(.13,.28),(.21,.38),(.22,.5),(.13,.56),(.0,.56)],wd),lathe([(0,.56),(.12,.57),(.22,.66),(.24,.8),(.17,.93),(.06,.98),(0,.98)],wd),ball((0,0,1.03),.07,mat('laiton','#d9a33a',.15,1))]
    e=group(g,(.12,.2 if tool=='louche' else .5,0),tuple(H)); os.append(e)
    if side>0: r=bpy.data.objects.new('mir',None); bpy.context.collection.objects.link(r); [setattr(o,'parent',r) for o in os]; r.scale=(-1,1,1)
    return os
def tag(fn,*a,**k):
    b=set(bpy.data.objects); fn(*a,**k); return [o for o in bpy.data.objects if o not in b]
def scaled(os):
    e=group(os,(0,0,0),(0,0,-.12),.95); return os
def show(on,off):
    for o in on: o.visible_camera=True
    for o in off: o.visible_camera=False
def full(out,W,H,s,layers,res=1,expr=''):
    global BLINK,HAPPY; BLINK=expr=='blink';HAPPY=expr=='happy'
    studio(W,H,s); G={'head':scaled(tag(lambda:(build_head(.014*res),toque()))),'body':tag(build_body,.03*res),'armR':tag(build_arm,-1,'louche'),'armL':tag(build_arm,1,'moulin')}
    cam((0,-14,.05),(0,0,-.95),ortho=7.1)
    for l in layers:
        on=[o for k,v in G.items() if l=='all' or k==l for o in v]; show(on,[o for v in G.values() for o in v if o not in on]);
        for k,v in G.items():
            for o in v: o.hide_render=l!='all' and k!=l and not(l=='body' and k=='head')
        save(f'{out}/chef_{l}{expr}.png')
if __name__=='__main__' and sys.argv[1]=='test':
    HAPPY='h' in sys.argv[3]; BLINK='b' in sys.argv[3]; studio(420,480,40); build_head(.017); toque(); cam((0,-12,.1),(0,0,-.05),ortho=3.0); save(sys.argv[2])
elif __name__=='__main__':
    full(sys.argv[1],int(sys.argv[2]),int(sys.argv[3]),int(sys.argv[4]),sys.argv[6].split(','),float(sys.argv[5]),sys.argv[7] if len(sys.argv)>7 else '')

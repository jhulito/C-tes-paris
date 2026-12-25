import sys,os; sys.path.insert(0,os.path.dirname(__file__))
from common import *
C=dict(v=('#8a00f5','#e09aff'),g=('#10d818','#c8ff70'),r=('#f5001c','#ff9a70'),b=('#0078ff','#90ecff'),n=None)
P=[(.0,-.80),(.45,-.79),(.72,-.70),(.93,-.48),(1.02,-.18),(1.0,.12),(.92,.38),(.86,.52),(.86,.62)]
def ip(z):
    for (r0,z0),(r1,z1) in zip(P,P[1:]):
        if z0<=z<=z1 and z1>z0: return r0+(r1-r0)*(z-z0)/(z1-z0)
    return .4
def stage(w,h,s):
    reset(w,h,s); bpy.context.scene.cycles.film_transparent_glass=True;  world((.9,.95,1),.55); light((-4,-4,5),(0,0,0),2,420); light((4,-3,2),(0,0,0),1.6,230); light((0,4,3),(0,0,0),3,420); light((-3.2,-3,.5),(0,0,0),.7,90)
    cam((0,-9,2.6),(0,0,-.02),ortho=2.75)
def pot(c,k):
    st=mat('st','#c4cad4',.16,1); br=mat('br','#d8a038',.16,1); gl=mat('gl','#ffffff',.02,trans=1,ior=1.12,coat=1)
    lathe(P+[(.83,.62),(.83,.52),(.89,.38),(.97,.12),(.99,-.18),(.90,-.46),(.70,-.67),(.44,-.75),(0,-.76)],gl,128,sub=1)
    if k>0:
        z1=-.72+1.16*k; pr=[(0,-.74)]+[(ip(z)-.045,z) for z in [-.73+(z1+.73)*i/24 for i in range(25)]]; pr+=[(pr[-1][0]*.96,z1+.012),(pr[-1][0]*.6,z1+.0),(0,z1+.01)]
        a,b=C[c]; lathe(pr,mat('liq',a,.08,emit=.6,coat=1),128); 
        random.seed(5); m=mat('bul',b,.05,emit=.9)
        for i in range(int(6+26*k)):
            t=random.uniform(0,2*math.pi); z=random.uniform(-.6,z1-.03); r=(ip(z)-.05); ball((r*math.sin(t),-abs(r*math.cos(t)),z),random.uniform(.015,.05),m,seg=16)
        for i in range(12): t=random.uniform(0,2*math.pi); r=random.uniform(.1,ip(min(z1,.6))-.12); ball((r*math.cos(t),r*math.sin(t),z1+.01),random.uniform(.03,.075),m,(1,1,.6),seg=20)
    torus((0,0,.64),.875,.062,br); torus((0,0,-.70),.70,.05,br)
    for s in(-1,1): tube([(s*.86,0,.5),(s*1.12,0,.56),(s*1.24,0,.36),(s*1.18,0,.12),(s*.99,0,.1)],.052,st); ball((s*.9,0,.51),.08,br); ball((s*1.0,0,.1),.075,br)
    for a in(-140,-40,90): t=math.radians(a); tube([(.62*math.cos(t),.62*math.sin(t),-.68),(.8*math.cos(t),.8*math.sin(t),-1.0)],.055,st)
def lid():
    st=mat('st','#cfd5de',.13,1); br=mat('br','#d8a038',.16,1); lathe([(.93,.62),(.95,.66),(.93,.70),(.86,.76),(.66,.93),(.38,1.03),(.12,1.07),(0,1.075)],st,128,sub=1); torus((0,0,.67),.93,.045,br); cyl((0,0,1.11),.06,.12,br); ball((0,0,1.22),.125,br,(1,1,.85))
def knob():
    br=mat('br','#d8a038',.14,1); en=mat('en','#e8322c',.12,coat=1); cyl((0,0,0),1.0,.2,br,(math.pi/2,0,0),bevel=.06,verts=128); torus((0,-.12,0),.93,.07,br,(math.pi/2,0,0)); ball((0,-.05,0),.84,en,(1,.38,1),seg=96)
    for i in range(24): a=2*math.pi*i/24; ball((.93*math.cos(a),-.19,.93*math.sin(a)),.03,mat('pt','#fff2c0',.2,emit=1.2),seg=16)
if __name__=='__main__':
    out,w,s=sys.argv[1],int(sys.argv[2]),int(sys.argv[3])
    for j in sys.argv[4:]:
        stage(w,w,s)
        if j=='lid': lid()
        elif j=='knob': cam((0,-9,0),(0,0,0),ortho=2.15); knob()
        else: pot(j[0],int(j[1:])/6)
        save(f'{out}/pot_{j}.png')

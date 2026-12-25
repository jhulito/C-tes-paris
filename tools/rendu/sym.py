import sys,os; sys.path.insert(0,os.path.dirname(__file__))
from common import *
OUT,names=sys.argv[1],sys.argv[2:]
V,G,R,B='#a020f0','#28d820','#f01838','#1090ff'
def stage(size=256,s=40):
    reset(size,size,s); world((.75,.8,1),.35)
    light((-3,-4,4.5),(0,0,0),2.2,330); light((4,-2,1),(0,0,0),1.5,120,(1,.85,.7)); light((0,3,3),(0,0,0),2.5,260); light((0,-5,-2),(0,0,0),3,30)
    cam((0,-9,1.1),(0,0,0),ortho=2.6)
def star(n,R1,R2,a0=math.pi/2): return [((R1 if i%2==0 else R2)*math.cos(a0+math.pi*i/n),(R1 if i%2==0 else R2)*math.sin(a0+math.pi*i/n)) for i in range(2*n)]
def gem():
    n=8; m=mat('g','#9a35ff',.02,trans=.6,ior=1.6,coat=1,emit=.25); v=[];f=[]
    rings=[(.62,.52),(1.08,.12),(1.08,.04)]
    for r,z in rings:
        for i in range(n): a=2*math.pi*(i+.5)/n; v.append((r*math.cos(a),r*math.sin(a),z))
    v.append((0,0,-1.08)); f.append(tuple(range(n)))
    for j in range(2):
        for i in range(n): f.append((j*n+i,(j+1)*n+i,(j+1)*n+(i+1)%n,j*n+(i+1)%n))
    for i in range(n): f.append((2*n+i,3*n,2*n+(i+1)%n))
    o=mesh('gem',v,f,m,smooth=False,bevel=.012); o.rotation_euler=(.42,0,.2); o.location.z=.15
def moon():
    m=mat('m','#b050ff',.3,metal=.35,coat=1,emit=.12,bump=(5,.35)); p=[]
    for i in range(41): a=math.radians(50+260*i/40); p.append((.98*math.cos(a),.98*math.sin(a)))
    x0,y0=p[0];x1,y1=p[-1]; c=(.42,0); r0=math.hypot(x0-c[0],y0-c[1]); a0=math.atan2(y1-c[1],x1-c[0]); a1=math.atan2(y0-c[1],x0-c[0])
    a0=a0%(2*math.pi)
    for i in range(1,32): a=a0+(a1-a0)*i/32; p.append((c[0]+r0*math.cos(a),r0*math.sin(a)))
    o=extr(p,.2,m,.13); s=extr(star(5,.34,.15),.1,mat('y','#ffb818',.15,1),.05); s.location=(.5,-.2,.18); group([o,s],(0,.3,0),(.1,0,0),.92)
def skull():
    m=mat('s','#46e83c',.22,coat=1,sss=.3,emit=.08); k=mat('k','#03140a',.4); e=mat('e','#ff30e0',.3,emit=6)
    mb=bpy.data.metaballs.new('mb'); mb.resolution=.045; mb.render_resolution=.035; o=bpy.data.objects.new('mb',mb); bpy.context.collection.objects.link(o)
    for x,y,z,r in((0,.05,.3,1.15),(0,.1,.42,1.1),(-.34,-.25,-.18,.52),(.34,-.25,-.18,.52),(0,-.22,-.45,.6),(0,-.2,-.62,.52),(-.2,-.22,-.6,.45),(.2,-.22,-.6,.45)):
        q=mb.elements.new(); q.co=(x,y,z); q.radius=r
    for x in(-.33,.33): q=mb.elements.new(); q.co=(x,-.82,.12); q.radius=.5; q.use_negative=True
    mb.materials.append(m)
    for x in(-.31,.31): ball((x,-.6,.1),.235,k,(1,.55,1.05)); ball((x,-.76,.1),.07,e)
    ball((0,-.72,-.2),.1,k,(.75,.6,1.2))
    for i in range(5): box((-.28+.14*i,-.62,-.72),(.12,.12,.24),mat('t%d'%i,'#ffb818' if i==3 else '#eaffd8',.2,metal=1 if i==3 else 0,coat=1),bevel=.03)
def leafpts():
    p=[]
    for i in range(48): t=2*math.pi*i/48; p.append((.0325*16*math.sin(t)**3,.0325*(13*math.cos(t)-5*math.cos(2*t)-2*math.cos(3*t)-math.cos(4*t))+.56))
    return p
def clover():
    m=mat('c','#18b820',.2,coat=1,emit=.1); l=mat('l','#a8ff70',.3); os=[]
    for i in range(4):
        e=puff(leafpts(),.24,m,(0,.55)); g=group([e,tube([(0,-.05,.06),(0,-.23,.45),(0,-.16,.8)],.016,l)],(0,math.pi/4+i*math.pi/2,0)); os.append(g)
    os.append(tube([(0,.05,0),(.12,.05,-.6),(.42,.05,-1.08)],.07,m)); os.append(ball((0,-.18,0),.13,mat('y','#ffb818',.15,1))); group(os,(.12,0,.25),(0,0,.06),.95)
def heart():
    m=mat('h','#f00828',.12,coat=1,sss=.15); p=[(.062*16*math.sin(t)**3,.062*(13*math.cos(t)-5*math.cos(2*t)-2*math.cos(3*t)-math.cos(4*t))) for t in(2*math.pi*i/90 for i in range(90))]
    o=puff(p,.46,m,(0,.05)); o.location.z=-.2; os=[o]
    for x,h,r,c in((0,.75,.2,'#ffb010'),(-.24,.5,.15,'#ff6a10'),(.24,.55,.15,'#ff6a10')):
        f=lathe([(0,0),(r*.7,.08),(r,.24),(r*.75,.42),(r*.3,.62),(0,.85)],mat('f'+str(x),c,.4,emit=2.2)); f.location=(x,.05,.42); f.scale=(1,.8,h); os.append(f)
    z=extr([(.05,.5),(-.22,.05),(.0,.05),(-.1,-.4),(.25,.14),(.03,.14),(.16,.5)],.05,mat('y','#ffb818',.12,1),.03); z.location=(0,-.46,-.25); os.append(z); group(os,(0,0,.3),(0,0,-.08),.9)
def dice():
    r=mat('r','#e80c28',.08,coat=1,trans=.25); w=mat('w','#ffffff',.25); P={1:[(0,0)],2:[(-1,-1),(1,1)],3:[(-1,-1),(0,0),(1,1)],5:[(-1,-1),(1,1),(0,0),(-1,1),(1,-1)],4:[(-1,-1),(1,1),(-1,1),(1,-1)]}
    def die(loc,rot,s,f):
        os=[box((0,0,0),(1,1,1),r,bevel=.14)]
        for a,b in P[f[0]]: os.append(ball((a*.26,-.5,b*.26),.095,w,(1,.25,1)))
        for a,b in P[f[1]]: os.append(ball((.5,a*.26,b*.26),.095,w,(.25,1,1)))
        for a,b in P[f[2]]: os.append(ball((a*.26,b*.26,.5),.095,w,(1,1,.25)))
        group(os,rot,loc,s)
    die((-.36,-.4,-.3),(.35,-.2,-.6),.98,(5,2,3)); die((.42,.5,.42),(.5,.3,.5),.88,(3,4,1))
def bolt():
    z=extr([(.2,1.08),(-.62,-.14),(-.08,-.14),(-.26,-1.08),(.62,.24),(.08,.24),(.5,1.08)],.16,mat('b','#1088ff',.1,metal=.3,coat=1,emit=.5),.09); t=torus((0,.18,0),.92,.09,mat('t','#cfd8ea',.12,1),(math.pi/2,0,0)); group([z,t],(0,0,.35),(0,0,-.02),.88)
def stars():
    v=[(0,-.38,0),(0,.38,0)];s=star(5,1.1,.5); v+=[(x,0,y) for x,y in s];f=[]
    for i in range(10): a=2+i;b=2+(i+1)%10; f+=[(0,a,b),(1,b,a)]
    o=mesh('st',v,f,mat('s','#1078ff',.12,metal=.45,coat=1,emit=.15),smooth=False,bevel=.02); o.rotation_euler=(.1,.1,.25)
def crystal():
    p=[(1.02*math.cos(math.pi/2+i*math.pi/3),1.02*math.sin(math.pi/2+i*math.pi/3)) for i in range(6)]
    a=extr(p,.16,mat('i','#38b8ff',.05,metal=.3,coat=1,emit=.3),.08); b=extr([(x*.76,y*.76) for x,y in p],.1,mat('j','#c8f2ff',.15,emit=.25),.05); b.location.y=-.17; group([a,b],(0,0,0))
def crown():
    g=mat('or','#e8a51c',.13,1); v=mat('vel','#7a0fd0',.75,sheen=1); am=mat('am','#a020ff',.03,emit=.5,coat=1); os=[]
    n=150; R=.86; vv=[];f=[]
    def top(a): k=(a/(2*math.pi)*6)%1; return .02+.62*(1-abs(2*k-1))**1.15
    for r in(R,R+.07):
        for z in range(9):
            for i in range(n): a=2*math.pi*i/n+math.pi/6; h=-.62+(top(a-math.pi/6+0)+.62)*z/8; q=r*(1+.13*(h+.62)); vv.append((q*math.cos(a),q*math.sin(a),h))
    for l in range(2):
        for z in range(8):
            for i in range(n): a=l*9*n+z*n+i;b=l*9*n+z*n+(i+1)%n; f.append((a,b,b+n,a+n) if l else (a,a+n,b+n,b))
    for z,w in((0,0),(8,1)):
        for i in range(n): a=z*n+i;b=z*n+(i+1)%n; f.append((a,a+9*n,b+9*n,b) if w else (a,b,b+9*n,a+9*n))
    os.append(mesh('cr',vv,f,g)); os.append(torus((0,0,-.62),R+.04,.085,g)); os.append(torus((0,0,-.2),R+.085,.045,g)); os.append(ball((0,0,-.25),.8,v,(1,1,.75)))
    for i in range(6): a=2*math.pi*(i+.5)/6+math.pi/6; q=(R+.035)*(1+.13*1.26); os.append(ball((q*math.cos(a),q*math.sin(a),.72),.115,g)); os.append(ball(((R+.1)*math.cos(a),(R+.1)*math.sin(a),-.4),.115,am,(1,1,1.1))); 
    for i in range(6): a=2*math.pi*i/6+math.pi/6; os.append(ball(((R+.1)*math.cos(a),(R+.1)*math.sin(a),-.4),.075,mat('p%d'%i,'#ffffff',.1,coat=1)))
    group(os,(.2,0,.12),(0,0,-.06),1.0)
def spade():
    p=[]
    for i in range(90): t=2*math.pi*i/90; p.append((.058*16*math.sin(t)**3,-.062*(13*math.cos(t)-5*math.cos(2*t)-2*math.cos(3*t)-math.cos(4*t))+.12))
    b=puff(p[::-1],.36,mat('pi','#7a10e0',.1,coat=1,metal=.2),(0,.05)); g=mat('or','#e8a51c',.13,1); s=extr([(-.08,-.3),(.08,-.3),(.13,-.75),(.42,-1.0),(-.42,-1.0),(-.13,-.75)],.12,g,.07)
    r=tube([(x*1.03,-.02,(y-.05)*1.03+.05) for x,y in p[2:-1]],.045,g); group([b,s,r],(0,0,.3),(0,0,.0),.96)
def shoe():
    m=mat('fe','#0fae2e',.14,metal=.35,coat=1); g=mat('or','#e8a51c',.13,1); p=[];A=[math.radians(-62+304*i/60) for i in range(61)]
    for a in A: p.append((1.0*math.cos(a)*.9,1.02*math.sin(a)))
    for a in A[::-1]: p.append((.56*math.cos(a)*.9,.60*math.sin(a)))
    os=[extr(p,.16,m,.08)]
    for s in(-1,1): os.append(box((s*.40,-.02,-.80),(.42,.34,.2),g,(0,s*.5,0),.06))
    for i in range(7): a=math.radians(-28+236*i/6); os.append(ball((.78*.9*math.cos(a),-.165,.81*math.sin(a)),.075,g,(1,.6,1)))
    group(os,(0,0,.3),(0,0,.02),.98)
def coin():
    g=mat('or','#f0ae20',.2,1); h=mat('or2','#ffd860',.32,1); cyl((0,0,0),1.05,.18,g,(math.pi/2,0,0),bevel=.05,verts=128); torus((0,-.1,0),.95,.07,g,(math.pi/2,0,0)); cyl((0,-.09,0),.84,.04,h,(math.pi/2,0,0),verts=128)
    for i in range(36): a=2*math.pi*i/36; ball((.86*math.cos(a),-.12,.86*math.sin(a)),.028,g,seg=12)
def mill():
    w=mat('bo','#8f2415',.18,coat=1,bump=(7,.15)); g=mat('or','#e8a51c',.13,1); k=mat('gr','#1c1410',.5); os=[lathe([(0,-.85),(.44,-.85),(.48,-.8),(.47,-.55),(.31,-.32),(.24,.0),(.28,.22),(.42,.34),(0,.36)],w),lathe([(0,.40),(.36,.41),(.46,.55),(.42,.74),(.26,.88),(0,.9)],w),torus((0,0,.38),.36,.05,g),torus((0,0,-.80),.46,.05,g),ball((0,0,.98),.11,g)]
    group(os,(0,2.35,0),(-.12,0,.2),.82)
    for i in range(16): t=random.random(); ball((.55+random.gauss(0,.16)+t*.1,random.uniform(-.3,.1),-.5-t*.55),random.uniform(.03,.065),k if i%4 else g,seg=10)
def plate():
    p=mat('as','#fdfdfb',.12,coat=1); g=mat('or','#e8a51c',.13,1); o=lathe([(0,.02),(.62,.02),(.72,.07),(1.02,.19),(1.05,.2),(1.04,.16),(.72,.0),(.6,-.05),(0,-.05)],p,128,sub=1); t=torus((0,0,.195),1.03,.018,g); u=torus((0,0,.045),.66,.01,g); group([o,t,u],(1.25,0,0),(0,0,-.03),1.05)
def chili():
    r=mat('pim','#f00a10',.07,coat=1,sss=.12,emit=.06); g=mat('que','#2fae22',.28,coat=.7,emit=.05)
    P=[(.62,0,.62),(.50,-.04,.34),(.36,-.08,.02),(.10,-.1,-.34),(-.28,-.08,-.62),(-.68,-.02,-.74),(-1.02,.02,-.62)]
    os=[tube(P,.36,r,[.72,1.0,1.06,.92,.68,.36,.03])]
    os.append(ball((.62,0,.62),.265,r)); d=(.36,0,.93)
    for i in range(6):
        a=2*math.pi*i/6; u=Vector((math.cos(a)*.93,math.sin(a),-math.cos(a)*.36)); c=Vector((.66,0,.72))
        os.append(tube([tuple(c+Vector((.03,0,.1))),tuple(c+u*.24+Vector((0,0,.02))),tuple(c+u*.33+Vector((-.07,0,-.19)))],.1,g,[1,1,.15]))
    os.append(ball((.67,0,.76),.2,g,(1,1,.62),(0,.35,0))); os.append(tube([(.68,0,.78),(.74,0,.98),(.70,-.02,1.14),(.56,-.04,1.24)],.075,g,[1.2,.9,.95,1.25]))
    group(os,(0,-.12,0),(.13,0,-.17),.92)
def cloche():
    g=mat('or','#f0ab1c',.1,1); k=mat('or2','#ffd860',.2,1); os=[lathe([(.0,.62),(.2,.61),(.45,.52),(.68,.34),(.82,.08),(.87,-.22),(.87,-.40),(.92,-.44),(.90,-.5),(.80,-.5)],g,128,sub=1),torus((0,0,-.30),.875,.028,k),ball((0,0,.84),.13,k),cyl((0,0,.68),.06,.18,g),lathe([(0,-.62),(.7,-.62),(1.08,-.54),(1.16,-.50),(1.15,-.47),(.95,-.53),(0,-.55)],k,128)]
    group(os,(.12,0,0),(0,0,-.08),.98)
def halfcyl(w,r,m,n=24,t=.0):
    v=[(x,-r*math.cos(math.pi*i/n),r*.8*math.sin(math.pi*i/n)) for x in(-w/2,w/2) for i in range(n+1)]; f=[(i,i+n+1,i+n+2,i+1) for i in range(n)]+[tuple(range(n,-1,-1)),tuple(range(n+1,2*n+2)),(0,n,2*n+1,n+1)]
    return mesh('couv',v,f,m,smooth=False,bevel=.03)
def pieces(L):
    g=mat('or','#f7b21e',.16,1); h=mat('or2','#ffd860',.28,1); os=[]
    for x,y,z,a,b in L: c=cyl((x,y,z),.2,.05,g,(a,b,0),bevel=.012); e=cyl((0,0,.003),.15,.052,h); e.parent=c; os.append(c)
    return os
def coffre(gold,opened):
    w=mat('bois','#c01228' if gold else '#8a4a1e',.3,coat=.7,bump=(5,.25)); g=mat('or','#f0ab1c',.12,1) if gold else mat('fer','#c9a35a',.25,1); k=mat('noir','#1a0d06',.6); os=[box((0,0,-.42),(1.7,1.05,.8),w,bevel=.04)]
    for x in(-.62,.62): os.append(box((x,0,-.42),(.16,1.11,.84),g,bevel=.025))
    os+= [box((0,0,-.80),(1.78,1.13,.1),g,bevel=.03),box((0,-.0,-.04),(1.76,1.11,.09),g,bevel=.03)]
    lid=[halfcyl(1.7,.525,w)]
    for x in(-.62,.62): q=halfcyl(.16,.56,g); q.location=(x,0,0); lid.append(q)
    lid.append(box((0,0,.02),(1.76,1.11,.08),g,bevel=.03)); lo=[box((0,-.56,.0),(.34,.1,.38),g,bevel=.05),cyl((0,-.62,.03),.05,.04,k,(math.pi/2,0,0)),box((0,-.62,-.06),(.045,.04,.14),k,bevel=.01)]
    L=group(lid,(-1.25 if opened else 0,0,0),(0,.5 if opened else 0,.36 if opened else .03)); os.append(L)
    for q in lo: q.location.z-=.16 if opened else 0; os.append(q)
    if opened:
        random.seed(3); P=[(random.uniform(-.68,.68),random.uniform(-.36,.36),0,random.uniform(-.7,.9),random.uniform(-.6,.6)) for i in range(70)]; os+=pieces([(x,y,.06+.36*(1-(x/.85)**2)*(1-(y/.75)**2)*random.uniform(.6,1),a,b) for x,y,_,a,b in P]); os.append(ball((0,0,.0),.5,mat('tas','#e8a51c',.3,1),(1.35,.8,.55)))
    group(os,(.28,0,.42),(0,0,.02 if not opened else -.12),.98 if not opened else .92)
def tas(n):
    random.seed(n); L=[]
    for k,(x,y,h) in enumerate([(0,-.3,3),(.42,-.05,5),(-.42,-.05,4),(.0,.3,8),(-.72,.25,2),(.75,.3,3)][:n]):
        for i in range(h): L.append((x+random.uniform(-.02,.02),y+random.uniform(-.02,.02),-.6+i*.055,0,0))
    for i in range(3+n*2): L.append((random.uniform(-.85,.85),random.uniform(-.75,-.4),-.6+random.uniform(0,.03),random.uniform(-.1,.1),random.uniform(-.1,.1)))
    group(pieces(L),(.5,0,.15),(0,0,.32 if n<4 else .28),1.22 if n<4 else 1.12)
def jeton():
    g=mat('or','#f5a60a',.3,.75,coat=.6,emit=.1); h=mat('or2','#ffcf3a',.38,.6,emit=.18); d=mat('or3','#fff0a8',.25,.5,emit=.35); os=[cyl((0,0,0),1.05,.26,g,(math.pi/2,0,0),bevel=.05,verts=128),torus((0,-.13,0),.93,.085,d,(math.pi/2,0,0)),cyl((0,-.12,0),.82,.05,h,(math.pi/2,0,0),verts=128)]
    s=extr(star(5,.6,.27),.08,d,.04); s.location=(0,-.18,0); os.append(s); group(os,(.1,0,.42),(0,0,0),1)
F=dict(jeton=jeton,chili=chili,cloche=cloche,coffre0=lambda:coffre(0,0),coffre0o=lambda:coffre(0,1),coffre1=lambda:coffre(1,0),coffre1o=lambda:coffre(1,1),tas1=lambda:tas(2),tas2=lambda:tas(4),tas3=lambda:tas(6),mill=mill,plate=plate,crown=crown,spade=spade,shoe=shoe,coin=coin,gem=gem,moon=moon,skull=skull,clover=clover,heart=heart,dice=dice,bolt=bolt,star=stars,crystal=crystal)
if __name__=='__main__':
    for n in names: stage(); F[n](); save(f'{OUT}/{n}.png')

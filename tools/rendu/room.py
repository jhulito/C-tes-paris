import sys,os; sys.path.insert(0,os.path.dirname(__file__))
from common import *
out,W,H,s=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]),int(sys.argv[4]); random.seed(3)
reset(W,H,s,False); world((.82,.91,1),.62)
def tile():
    m=mat('carr','#f3f7f6',.12,coat=.8); n=m.node_tree.nodes;l=m.node_tree.links;b=n.new('ShaderNodeTexBrick');g=n.new('ShaderNodeTexCoord');q=n.new('ShaderNodeMapping'); q.inputs['Rotation'].default_value=(math.pi/2,0,0)
    b.inputs['Color1'].default_value=(*hexc('#a9d0cc'),1);b.inputs['Color2'].default_value=(*hexc('#8fbfbb'),1);b.inputs['Mortar'].default_value=(*hexc('#e6efec'),1);b.inputs['Scale'].default_value=1.5;b.inputs['Mortar Size'].default_value=.012
    l.new(g.outputs['Object'],q.inputs[0]);l.new(q.outputs[0],b.inputs[0]);p=[x for x in n if x.type=='BSDF_PRINCIPLED'][0];l.new(b.outputs[0],p.inputs['Base Color']); return m
T=tile(); wood=mat('bois','#a8703e',.45,coat=.3,bump=(6,.3)); cop=mat('cui','#d9743a',.17,1); st=mat('ino','#c8ced6',.2,1); wh=mat('bl','#fbfbf8',.4,coat=.3); gr=mat('pl','#3f9a3a',.5); gl=mat('ver','#eaf6f4',.03,trans=.9,ior=1.2)
# mur perce d'une fenetre a gauche
box((2.1,2,1),(5.8,.2,9),T); box((-4.2,2,1),(1.4,.2,9),T); box((-2.15,2,4.6),(2.8,.2,1.9),T); box((-2.15,2,-1.9),(2.8,.2,3.2),T)
box((-2.15,5,1.8),(8,.05,6),mat('ciel','#cfeaff',1,emit=1.7))
for i in range(40): ball((random.uniform(-5,1),4.6,random.uniform(-1,1.2)),random.uniform(.25,.6),mat('a%d'%i,random.choice(['#7fc36a','#a6d98a','#5fae58']),.9,emit=.5),seg=16)
for x in(-3.5,-2.15,-.8): box((x,1.88,1.65),(.1,.14,4.0),wh)
for z in(-.3,1.7,3.65): box((-2.15,1.88,z),(2.8,.14,.1),wh)
box((-2.15,1.7,-.38),(3.1,.6,.1),wood)
for x in(-3.1,-2.2,-1.3):
    lathe([(0,0),(.18,0),(.25,.4),(.27,.42),(.22,.42),(0,.38)],mat('pot','#c96f4a',.8),48,loc=(x,1.55,-.33))
    for i in range(46): a=random.uniform(0,6.28);r=random.uniform(0,.3); ball((x+r*math.cos(a),1.55+r*math.sin(a),.1+random.uniform(.05,.55)),.1,gr,(1,.5,.35),(random.uniform(-1,1),random.uniform(-1,1),a),seg=12)
# barre de cuivre et casseroles a droite
tube([(-.3,1.55,3.5),(5.6,1.55,3.5)],.045,mat('lai','#d8a038',.18,1))
for x,r in((.5,.42),(1.55,.55),(2.75,.45),(3.95,.5)):
    tube([(x,1.5,3.5),(x,1.5,2.75)],.05,st); o=lathe([(0,0),(r*.92,0),(r,.06),(r,.42),(r*.95,.42),(r*.9,.08),(0,.05)],cop,96); o.rotation_euler=(math.pi/2,0,0); o.location=(x,1.8,2.72-r)
# etagere
box((2.1,1.6,.25),(4.6,.7,.1),wood)
cols=['#e8c25a','#c5603a','#8fae5a','#f0e2c4','#7a3f2a','#d9903a']
for i,x in enumerate((.35,.95,1.55,2.15,2.75,3.35,3.95)):
    h=random.uniform(.55,.8); lathe([(0,0),(.22,0),(.23,.04),(.23,h),(.17,h+.08),(.17,h+.12),(0,h+.12)],gl,48,loc=(x,1.5,.31)); cyl((x,1.5,.33+h*.38),.19,h*.72,mat('c%d'%i,cols[i%6],.8)); cyl((x,1.5,.46+h),.19,.09,wood)
# plan de travail
box((0,.9,-2.2),(12,2.6,.16),mat('marb','#f1f1ee',.12,coat=1)); box((0,1.2,-4.3),(12,1.6,4),mat('meu','#24506a',.45,coat=.3))
for x in(1.4,2.0,2.5): ball((x,.9,-1.93),.2,mat('cit%d'%(x*10),'#ffc928',.4,bump=(30,.2)),(1.2,1,1))
light((-2.2,3.6,2.4),(0,-1,-1),3,700,(1,.90,.72)); light((0,-5,5),(0,1,1),5,260); light((4,-3,3),(1.5,1.5,1),3,200,(1,.95,.9))
c=cam((0,-11,1.0),(0,2,1.0),lens=62); c.data.dof.use_dof=True; c.data.dof.focus_distance=7.5; c.data.dof.aperture_fstop=1.1
c.data.sensor_fit='VERTICAL'; c.data.sensor_height=36
save(out)

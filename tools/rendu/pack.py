import glob,os,sys
from PIL import Image
F='fin/';D=sys.argv[1]+'/'
def sv(i,n,q=86): i.save(D+n+'.webp',quality=q,method=6)
o=lambda n:Image.open(F+n+'.png').convert('RGBA')
for a,b in(('head','head'),('headblink','headblink'),('headhappy','headhappy'),('body','body'),('armR','armR'),('armL','armL')): sv(o('chef_'+a),b)
for p in glob.glob(F+'pot_*.png'):
    n=os.path.basename(p)[:-4]; sv(o(n),'knob' if n=='pot_knob' else n,84)
for n in('crown','spade','shoe','plate','chili','cloche','coffre0','coffre0o','coffre1','coffre1o','tas1','tas2','tas3','clover','dice','bolt','heart','star'): i=o(n); b=i.getbbox(); m=max(b[2]-b[0],b[3]-b[1])/2+4; cx,cy=(b[0]+b[2])/2,(b[1]+b[3])/2; sv(i.crop((int(cx-m),int(cy-m),int(cx+m),int(cy+m))).resize((192,192),1),n)
o0=o('jeton'); b=o0.getbbox(); sv(o0.crop(b).resize((96,96),1),'jeton')
for a,b in(('mer','mer'),('neige','neige'),('room','cuisine')): sv(Image.open(F+a+'.png').convert('RGB'),b,84)
for n in('fire0','fire1'): sv(o(n),n)
sv(Image.open(F+'pj.png').convert('RGB'),'paris',84); sv(Image.open(F+'pn.png').convert('RGB'),'nuit',84); sv(Image.open(F+'marble.png').convert('RGB'),'marble',80)
a=o('chef_all'); h=o('chef_allhappy'); b=h.getbbox(); W=a.width
top=b[1]
sv(h.crop((W//2-315,top-8,W//2+315,top+622)).resize((200,200),1),'wild')
H=a.height-top; w=int(H/3*1.0); bg=Image.new('RGBA',(w+20,H+20))
px=bg.load()
for y in range(bg.height):
    t=y/bg.height
    for x in range(bg.width): d=abs(x/bg.width-.5)*2; px[x,y]=(int(230-60*d-40*t),int(60-30*d-20*t),int(48-20*d),255)
bg.alpha_composite(h.crop((W//2-w//2-10,top-10,W//2-w//2+w+10,a.height)),(0,10)); sv(bg.resize((232,int(232*bg.height/bg.width)),1),'tall')
f=o('chef_headhappy'); b=f.getbbox(); H=b[3]-b[1]; k=H*.62; cx=(b[0]+b[2])/2; y=b[1]+H*.30; sv(f.crop((int(cx-k/2),int(y),int(cx+k/2),int(y+k))).resize((200,200),1),'face')
sv(h.crop((0,b[1]-6,h.width,h.height)).resize((640,int(640*(h.height-b[1]+6)/h.width)),1),'chef')
print(sum(os.path.getsize(x) for x in glob.glob(D+'*'))//1024,'Ko',len(glob.glob(D+'*')))

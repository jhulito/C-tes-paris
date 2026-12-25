import numpy as np
from PIL import Image, ImageFilter
rng=np.random.default_rng(2)
# flammes de gaz : bleues a la base, orangees en pointe
for f in(0,1):
    W,H=300,205; y,x=np.mgrid[0:H,0:W].astype(float); C=np.zeros((H,W,3)); A=np.zeros((H,W))
    for i in range(13):
        cx=26+i*(W-52)/12+rng.normal(0,3); base=H-6-10*np.sin(np.pi*i/12)*0; h=rng.uniform(62,125)*(.75+.35*np.sin(np.pi*i/12)); w=rng.uniform(11,16); t=(base-y)/h
        sway=np.sin(t*4+rng.uniform(0,6))*5*t; pr=np.clip(t,0,1)**.35*np.clip(1-t,0,1)**.8*1.5; d=np.abs(x-cx-sway)/(w*pr+.01); a=np.exp(-d**2.4)*((t>0)&(t<1))
        col=np.stack([np.interp(t,[0,.25,.5,1],[40,90,255,255]),np.interp(t,[0,.25,.5,1],[120,170,190,95]),np.interp(t,[0,.25,.5,1],[255,255,110,20])],-1); core=np.exp(-(d*2.1)**2)[...,None]*.6; col=col*(1-core)+np.array([255,250,225])*core
        a=a*np.interp(t,[0,.08,.6,1],[.3,.95,.85,0]); C=C*(1-a[...,None])+col*a[...,None]; A=A+a-A*a
    C=np.where(A[...,None]>.01,C/np.maximum(A,.01)[...,None],0); Image.fromarray(np.dstack([np.clip(C,0,255),A*255]).astype('uint8')).filter(ImageFilter.GaussianBlur(1.6)).save(f'fin/fire{f}.png')
# marbre clair
def fbm(n,o,s):
    r=np.random.default_rng(s); z=np.zeros((n,n))
    for k in range(o): m=3*2**k; z+=np.array(Image.fromarray(r.random((m,m)).astype('f')).resize((n,n),3))/1.9**k
    return (z-z.min())/(z.max()-z.min())
n=800; a=fbm(n,7,1); b=fbm(n,7,5); y,x=np.mgrid[0:n,0:n]/n; v=np.abs(np.sin((x*2.2+y*3.1+a*3.4)*np.pi)); w=np.abs(np.sin((x*3.5-y*2+b*4)*np.pi)); g=np.clip(1-.34*np.exp(-v*16)-.16*np.exp(-w*22)-.10*a,0,1)
Image.fromarray(np.clip(np.stack([g*247,g*249,g*250],-1),0,255).astype('uint8')).filter(ImageFilter.GaussianBlur(.7)).save('fin/marble.png')

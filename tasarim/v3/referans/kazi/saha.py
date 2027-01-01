# Örnek hesap: beklenen değerleri üreten deneme kodu. Ürün kodu değildir, yöntemi gösterir.
import numpy as np,json,subprocess
from shapely.geometry import Polygon,LineString
from shapely import points as sp,distance,contains
from matplotlib.tri import Triangulation,LinearTriInterpolator
ox,oy=486200.,4205300.
f=lambda x,y:99.5+7/(1+np.exp((x-62)/16))+.012*(y-45)+.25*np.sin(x/19)*np.cos(y/16)
rng=np.random.default_rng(4);P=[]
for gx in np.arange(-24,176,7.):
    for gy in np.arange(-24,118,7.):
        x,y=gx+rng.uniform(-2,2),gy+rng.uniform(-2,2);P.append((round(x,3),round(y,3),round(float(f(x,y)+rng.normal(0,.02)),3)))
PARSEL=[(3,3),(146,0),(149,88),(5,91)]
PAD={'Üst':([(11,11),(72,11),(72,81),(11,81)],103.5),'Alt':([(80,11),(146,11),(146,81),(80,81)],99.5)}
BL={'A':([(17,48),(37,48),(37,74),(17,74)],99.90,'Üst'),'B':([(17,17),(37,17),(37,40),(17,40)],99.90,'Üst'),
'C':([(45,44),(67,44),(67,60),(59,60),(59,73),(45,73)],99.40,'Üst'),'D':([(45,18),(67,18),(67,41),(45,41)],100.10,'Üst'),
'E':([(87,46),(111,46),(111,75),(87,75)],96.00,'Alt'),'F':([(121,18),(144.8,18),(144.8,44),(121,44)],95.60,'Alt')}
GAP,SL,NC,NF=.5,.5,1.,1.5
if __name__=='__main__':
    open('in.txt','w').write(''.join('%.3f %.3f %.3f\n'%p for p in P))
    open('pits.txt','w').write(''.join(' '.join(map(str,[z]+[c for q in b for c in q]))+'\n' for b,z,_ in BL.values()))
    print(subprocess.run(['cargo','run','--release','-q'],capture_output=True,text=True))
    T=json.load(open('tin.json'));tin=Triangulation(T['x'],T['y'],T['tri']);I=LinearTriInterpolator(tin,T['z'])
    h=.2;xs=np.arange(-8,160,h)+h/2;ys=np.arange(-8,102,h)+h/2;X,Y=np.meshgrid(xs,ys);Z=np.asarray(I(X,Y).filled(np.nan));pt=sp(X,Y);A=h*h
    grow=lambda b:Polygon(b).buffer(GAP,join_style=2)
    V=lambda d:float(np.nansum(np.clip(d,0,None))*A)
    # 1) motorla sinama: dogal zeminde tek tek
    eng=[]
    for k,(b,z,_) in BL.items(): eng.append(V(Z-(z+distance(grow(b),pt)/SL)))
    print('benim, dogal zeminde',[round(e,2) for e in eng])
    # 2) terasman
    cutS=np.min([L+distance(Polygon(p),pt)/NC for p,L in PAD.values()],0);filS=np.max([L-distance(Polygon(p),pt)/NF for p,L in PAD.values()],0)
    TR=np.maximum(np.minimum(Z,cutS),filS);k1,d1=V(Z-TR),V(TR-Z);print('terasman kazi',k1,'dolgu',d1)
    # 3) temeller terasmandan
    S={};one={}
    for k,(b,z,_) in BL.items(): S[k]=z+distance(grow(b),pt)/SL;one[k]=V(TR-S[k])
    M=np.minimum(TR,np.min(list(S.values()),0));k2=V(TR-M);print('tek tek',one,sum(one.values()),'birlesik',k2,'mukerrer',sum(one.values())-k2)
    pl=lambda k:PAD[BL[k][2]][1];yapi=sum(Polygon(b).area*(pl(k)-z) for k,(b,z,_) in BL.items());print('yapi',yapi,'geri dolgu',k2-yapi)
    print('dogal zeminden temel (mukerrerli yanlis)',V(Z-np.minimum(Z,np.min(list(S.values()),0))))
    # 4) F dogu kenari iksali dik
    par=Polygon(PARSEL);bf=grow(BL['F'][0]);xe=bf.bounds[2];SF=np.where(X>xe,1e9,S['F']);M2=np.minimum(TR,np.min([SF if k=='F' else S[k] for k in S],0));print('iksali',V(TR-M2),'kenar',bf.bounds)
    over=(TR-S['F']>0)&~contains(par,pt);e=LineString([PARSEL[1],PARSEL[2]]);d=distance(e,pt)[over];yy=Y[over];print('tasma',d.max() if d.size else 0,'y',(yy.min(),yy.max()) if d.size else None,'terasman tasma',((abs(TR-Z)>.03)&~contains(par,pt)).sum()*A)
    np.savez_compressed('g.npz',xs=xs,ys=ys,Z=Z,TR=TR,M=M,M2=M2)
    json.dump(dict(k1=k1,d1=d1,k2=k2,one=one,yapi=yapi,k2i=V(TR-M2),tasma=float(d.max()),ty=[float(yy.min()),float(yy.max())]),open('s.json','w'))

# Örnek hesap: beklenen değerleri üreten deneme kodu. Ürün kodu değildir, yöntemi gösterir.
import json,numpy as np
from collections import defaultdict
b=json.load(open('b.json'));d=json.load(open('in.json'));x,y,z=map(np.array,(b['x'],b['y'],b['z']))
nb=defaultdict(set)
for t in b['tri']:
    for i in t: nb[i]|=set(t)-{i}
# komsular (2 halka) uzerine agirlikli duzlem+ikinci derece; noktanin kendisi haric
r=np.zeros(len(x));
for v in range(len(x)):
    N=set(nb[v]);
    for w in list(N): N|=nb[w]
    N-={v};N=np.array(list(N));
    if len(N)<8: continue
    dx,dy=x[N]-x[v],y[N]-y[v];D=np.hypot(dx,dy);h=np.median(D);w=np.exp(-(D/h)**2)
    A=np.c_[np.ones(len(N)),dx/h,dy/h,(dx/h)**2,dx*dy/h/h,(dy/h)**2]*w[:,None]**.5
    c,*_=np.linalg.lstsq(A,z[N]*w**.5,rcond=None);r[v]=z[v]-c[0]
s=1.4826*np.median(abs(r));o=np.argsort(-abs(r))[:14]
B=d['P'][d['bad'][1]];iB=int(np.argmin(np.hypot(x-B[0],y-B[1])))
print('olcek',s,'hatali nokta',iB,B)
k={(round(p[0],3),round(p[1],3)):p[3] for p in d['P']}
for i in o: print(i,round(x[i]-421000,1),round(y[i]-4182000,1),round(z[i],3),'sapma',round(r[i],2),'kat',round(abs(r[i])/s,1),k.get((round(x[i],3),round(y[i],3))),'<<<' if i==iB else '')
from collections import Counter
E=Counter();[E.update([tuple(sorted((t[i],t[(i+1)%3])))]) for t in b['tri'] for i in range(3)]
bd={v for e,c in E.items() if c==1 for v in e}
brk={(round(d['P'][i][0],3),round(d['P'][i][1],3)) for e in d['br'] for i in e}
ok=[v for v in range(len(x)) if v not in bd and (round(x[v],3),round(y[v],3)) not in brk]
s2=1.4826*np.median(abs(r[ok]));L=sorted(ok,key=lambda v:-abs(r[v]))
print('--- ic zemin',len(ok),'olcek',round(s2,3));
for v in L[:8]: print(v,round(x[v]-421000,1),round(y[v]-4182000,1),z[v],'olmasi beklenen',round(z[v]-r[v],3),'kat',round(abs(r[v])/s2,1),k.get((round(x[v],3),round(y[v],3))),'<<<' if v==iB else '')
json.dump([[int(v),float(r[v]),float(abs(r[v])/s2)] for v in L[:8]],open('loo.json','w'))

# Örnek hesap: beklenen değerleri üreten deneme kodu. Ürün kodu değildir, yöntemi gösterir.
import sys,json,numpy as np,subprocess
sys.path.insert(0,'./');import sev
Y='./'
SOIL,BEN=3.0,2.0   # kaya ustu toprak kalinligi, kaya basamagi
def side(g,z0,x0,cut,limit=None):
    """g: disari pozitif zemin; (x0,z0) hendek dis kenari ya da banket. doner noktalar, ad"""
    if cut:
        def go(h0):
            x,z=x0,z0+h0;P=[(x0,z0)]+([(x,z)] if h0 else [])
            rock=lambda x:sev.gz(g,x)-SOIL
            if z<rock(x):
                while z<rock(x): x+=.002;z+=.006
                P.append((x,z));x+=BEN;P.append((x,z))
            while z<sev.gz(g,x) and x<40: x+=.004;z+=.004
            P.append((x,z));return P
        P=go(0)
        if limit and P[-1][0]>limit:
            h=.5
            while go(h)[-1][0]>limit and h<8: h+=.5
            return go(h),'duvar',h
        return P,('kaya' if len(P)>2 else 'toprak'),0
    P=sev.walk(g,x0,z0,False,lambda *a:2.0)
    if z0-P[-1][1]>3: return sev.walk(g,x0,z0,False,lambda *a:1.5),'dolgu15',0
    return P,'dolgu2',0
def bolum(s,limit=None):
    """motorun kesitinden platform+hendek alinir, disina kurallar uygulanir"""
    g=np.array(s['ground']);D=s['design'];out=[]
    for sg in(-1,1):
        k=0 if sg<0 else 1;x,z=D[0 if sg<0 else -1];x0,z0=D[1 if sg<0 else -2]
        gg=g if sg>0 else np.c_[-g[::-1,0],g[::-1,1]]
        P,ad,h=side(gg,z0,abs(x0),s['ends'][k]=='cut',limit if sg>0 else None);out.append((P,ad,h))
    mid=[tuple(p) for p in D[1:-1]]
    L=[(-a,b) for a,b in out[0][0]][::-1];R=[tuple(p) for p in out[1][0]]
    line=L+[p for p in mid if L[-1][0]<p[0]<R[0][0]]+R
    return line,out,(sev.area(g,line),sev.area(g,line,False))
LIM=(560,700,12.0)  # sag kamulastirma siniri
if __name__=='__main__':
    o=json.load(open(Y+'o_fix.json'));q=[r[0] for r in o['rows']]
    r=subprocess.run([Y+'target/release/yol',Y+'fix.json',Y+'o_all.json',*map(repr,q)],cwd=Y,capture_output=True,text=True)
    a=json.load(open(Y+'o_all.json'));S=a['sections'];E=[];N=[];kind=[]
    for s in S:
        try: line,out,ar=bolum(s,LIM[2] if LIM[0]<=s['s']<=LIM[1] else None)
        except Exception as e: print(s['s'],e,s['design']);raise
        E.append((s['cut'],s['fill']));N.append(ar);kind.append([s['s'],out[0][1],out[1][1],out[1][2],float(sev.gz(np.array(s['ground']),0)-s['z'])])
    E,N,q=np.array(E),np.array(N),np.array(q);v=lambda A:((A[1:]+A[:-1])/2*np.diff(q)[:,None]).sum(0)
    print('motor',a['cut'],a['fill'],'benim ayni kesitlerle',v(E),'kurallarla',v(N))
    i=int(np.argmin(abs(q-640)));line,out,ar=bolum(S[i],LIM[2]);print(S[i]['s'],ar,[(o_[1],o_[2],[(round(x,2),round(z,2)) for x,z in o_[0]]) for o_ in out])
    json.dump(dict(motor=[a['cut'],a['fill']],kural=list(v(N)),kind=kind,sec=dict(ground=S[i]['ground'],design=S[i]['design'],line=line,out=[[o_[0],o_[1],o_[2]] for o_ in out],area=list(ar),cut=S[i]['cut'],z=S[i]['z'],s=S[i]['s'])),open('yolk.json','w'))
    from collections import Counter;print(Counter(k[1] for k in kind),Counter(k[2] for k in kind))

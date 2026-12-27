# Örnek hesap: beklenen değerleri üreten deneme kodu. Ürün kodu değildir, yöntemi gösterir.
# kural tabanli sev: gercek zemin kesiti uzerinde (motorun verdigi), motorun sabit sevli sonucuyla sinanir
import json,numpy as np
def gz(g,x): return np.interp(x,g[:,0],g[:,1])
def walk(g,x0,z0,cut,rule,dx=.01,xmax=60):
    """x0'dan disari; rule(x,z,yukselen h,zemin z)-> yatay/dusey; doner nokta listesi"""
    P=[(x0,z0)];x,z=x0,z0;last=None
    while x<xmax:
        zg=gz(g,x)
        if (z>=zg if cut else z<=zg) and x>x0: break
        m=rule(x,z,abs(z-z0),zg)
        if m!=last and last is not None: P.append((x,z))
        last=m
        z+=(dx/m if cut else -dx/m) if m!=np.inf else 0
        x+=dx
    P.append((x,z));return P
def area(g,pts,cut=True):
    xs=np.arange(pts[0][0],pts[-1][0],.005);d=gz(g,xs)-np.interp(xs,[p[0] for p in pts],[p[1] for p in pts])
    return np.trapezoid(np.clip(d if cut else -d,0,None),xs)
if __name__=='__main__':
    o=json.load(open('o_fix.json'))
    for s in o['sections']:
        g=np.array(s['ground']);D=s['design'];print(s['s'],'z',round(s['z'],3),'kazi',round(s['cut'],2),'dolgu',round(s['fill'],2),s['ends'],'\n  ',[(round(a,2),round(b,2)) for a,b in D],'eksen zemin',round(gz(g,0),2))
        # sinama: motorun kendi tasarim cizgisi -> benim alanim
        print('   sinama kazi',round(area(g,D),2),'dolgu',round(area(g,D,False),2))

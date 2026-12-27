// Örnek hesap: beklenen değerleri üreten deneme kodu. Ürün kodu değildir, yöntemi gösterir.
use pegax_tin::{surface::{self as sf,*},analysis,prism,Tin};
use std::collections::HashSet;
fn xy(s:&Surface,v:usize)->[f64;2]{[s.x[v],s.y[v]]}
fn ang(s:&Surface,t:[u32;3])->f64{let p=t.map(|v|xy(s,v as usize));let l=|i:usize,j:usize|((p[i][0]-p[j][0]).powi(2)+(p[i][1]-p[j][1]).powi(2)).sqrt();let(a,b,c)=(l(1,2),l(0,2),l(0,1));let f=|o:f64,x:f64,y:f64|((x*x+y*y-o*o)/(2.*x*y)).clamp(-1.,1.).acos().to_degrees();f(a,b,c).min(f(b,a,c)).min(f(c,a,b))}
fn flat(s:&Surface,t:[u32;3])->bool{let z=t.map(|v|s.z[v as usize]);(z[0]-z[1]).abs()<1e-6&&(z[0]-z[2]).abs()<1e-6}
fn dump(n:&str,s:&Surface,int:f64){let q=inspect(s,LONG_FACTOR,MIN_ANGLE_DEG);let m=s.to_tin().unwrap();let t=Tin::new(m);let c=analysis::contours(&t,int,600000);
 let mut o=format!("{{\"x\":{:?},\"y\":{:?},\"z\":{:?},\"tri\":{:?},\"long\":{:?},\"thin\":{:?},\"spikes\":{:?},\"steep\":{:?},\"flat\":{:?},\"area\":{},\"c\":[",s.x,s.y,s.z,s.tri,q.long_edge,q.thin,q.spikes,q.steep,q.flat,s.plan_area());
 for(i,k)in c.iter().enumerate(){if i>0{o.push(',')}o+=&format!("[{},{},{:?}]",k.level,k.major,k.points)}o+="]}";std::fs::write(format!("{n}.json"),o).unwrap();
 println!("{n}: ucgen {} kose {} alan {:.2} | uzun {} ince {} sivri {} dik {} duz {}",s.tri.len(),s.x.len(),s.plan_area(),q.long_edge.len(),q.thin.len(),q.spikes.len(),q.steep.len(),q.flat.len());}
fn main(){let t=std::fs::read_to_string("in.txt").unwrap();let mut l=t.lines();let h:Vec<usize>=l.next().unwrap().split(' ').map(|v|v.parse().unwrap()).collect();
 let p:Vec<[f64;3]>=(0..h[0]).map(|_|{let v:Vec<f64>=l.next().unwrap().split(' ').map(|v|v.parse().unwrap()).collect();[v[0],v[1],v[2]]}).collect();
 let b:Vec<[usize;2]>=(0..h[1]).map(|_|{let v:Vec<usize>=l.next().unwrap().split(' ').map(|v|v.parse().unwrap()).collect();[v[0],v[1]]}).collect();
 let r=build(&p,&b,None,0.0,"Zemin");println!("kullanilan {} cift {} kirik-eklenemeyen {} atilan {}",r.used,r.duplicates,r.failed_breaklines,r.removed);let s0=r.surface.unwrap();dump("a",&s0,0.5);
 let bkey:HashSet<(i64,i64,i64,i64)>=b.iter().flat_map(|e|{let k=|i:usize|((p[i][0]*1000.).round() as i64,(p[i][1]*1000.).round() as i64);let(a,c)=(k(e[0]),k(e[1]));[(a.0,a.1,c.0,c.1),(c.0,c.1,a.0,a.1)]}).collect();
 let fixed=|s:&Surface,a:u32,b:u32|{let k=|i:u32|((s.x[i as usize]*1000.).round() as i64,(s.y[i as usize]*1000.).round() as i64);let(a,b)=(k(a),k(b));bkey.contains(&(a.0,a.1,b.0,b.1))};
 // 1 dis uzun kenar
 let mut s=sf::trim(&s0,30.0);println!("1 dis kenar: -{}",s0.tri.len()-s.tri.len());dump("s1",&s,0.5);
 // 2 sivri
 let q=inspect(&s,LONG_FACTOR,MIN_ANGLE_DEG);let sp:Vec<[f64;2]>=q.spikes.iter().map(|v|xy(&s,*v)).collect();for c in &sp{let v=nearest_vertex(&s,c[0],c[1],1e-6).unwrap();println!("2 sivri {:?} z {}",c,s.z[v]);s=remove_vertex(&s,v);}dump("s2",&s,0.5);
 // 3 duz: kosegen cevir (kirik hatta dokunma)
 let mut nf=0;loop{let mut done=true;'o:for t in 0..s.tri.len(){if !flat(&s,s.tri[t]){continue}for j in 0..3{let(a,b)=(s.tri[t][j],s.tri[t][(j+1)%3]);if fixed(&s,a,b){continue}if let Some(n)=flip_edge(&s,3*t+j){let ch:Vec<usize>=(0..s.tri.len()).filter(|k|{let(mut u,mut w)=(s.tri[*k],n.tri[*k]);u.sort();w.sort();u!=w}).collect();let f=|m:&Surface|ch.iter().filter(|k|flat(m,m.tri[**k])).count();if f(&n)<f(&s)&&ch.iter().all(|k|ang(&n,n.tri[*k])>3.0){s=n;nf+=1;done=false;break 'o}}}}if done{break}}
 println!("3 duz cevrilen {nf}");dump("s3",&s,0.5);
 // 4 ince: icte cevir, dista sil
 let mut ni=0;let mut nd=0;loop{let mut done=true;'p:for t in 0..s.tri.len(){let a0=ang(&s,s.tri[t]);if a0>=3.0{continue}for j in 0..3{let(a,b)=(s.tri[t][j],s.tri[t][(j+1)%3]);if fixed(&s,a,b){continue}if let Some(n)=flip_edge(&s,3*t+j){let ch:Vec<usize>=(0..s.tri.len()).filter(|k|{let(mut u,mut w)=(s.tri[*k],n.tri[*k]);u.sort();w.sort();u!=w}).collect();let mn=|m:&Surface|ch.iter().map(|k|ang(m,m.tri[*k])).fold(180.,f64::min);let fl=|m:&Surface|ch.iter().filter(|k|flat(m,m.tri[**k])).count();if mn(&n)>mn(&s)+1e-9&&fl(&n)<=fl(&s){s=n;ni+=1;done=false;break 'p}}}
   let outer=(0..3).any(|j|{let(a,b)=(s.tri[t][j],s.tri[t][(j+1)%3]);s.tri.iter().filter(|q|q.contains(&a)&&q.contains(&b)).count()==1});if outer{s=s.keep(|k|k!=t);nd+=1;done=false;break 'p}}if done{break}}
 println!("4 ince cevrilen {ni} distan silinen {nd}");dump("b",&s,0.5);
 let tin=|s:&Surface|Tin::new(s.to_tin().unwrap());let(ta,tb)=(tin(&s0),tin(&s));
 let v=prism::volume(&ta,prism::Design::Surface(&tb),None);println!("ham->duzeltilmis: kazi {:.1} dolgu {:.1} alan {:.1}",v.cut,v.fill,v.area);
 let v=prism::volume(&ta,prism::Design::Level(105.),None);let w=prism::volume(&tb,prism::Design::Level(105.),None);println!("105 kotuna: ham {:.1}/{:.1} yeni {:.1}/{:.1}",v.cut,v.fill,w.cut,w.fill);
 // yanlis yol: ince ve duz ucgenleri silmek
 let q=inspect(&s,LONG_FACTOR,MIN_ANGLE_DEG);println!("kalan ince {:?} duz {:?}",q.thin.len(),q.flat.len());
}

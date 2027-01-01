// Örnek hesap: beklenen değerleri üreten deneme kodu. Ürün kodu değildir, yöntemi gösterir.
use pegax_tin::{surface as sf,analysis,Tin};
use pegax_calc::{road::*,alignment::*,earthwork as ew,check,sight,stake,pavement};
use serde_json::{json,Value};
fn ground(t:&Tin)->impl Fn(&Alignment)->Vec<[f64;2]>+'_{move|a|{let n=(a.length/5.0) as usize;(0..=n).map(|i|{let s=a.length*i as f64/n as f64;let p=a.at(s).p;[s,t.z_at(p[0],p[1])]}).collect()}}
fn sec(d:&Design,t:&Tin,s:f64)->Value{let c=ew::cross_section(d,t,s);json!({"s":s,"design":c.design,"ground":c.ground.iter().filter(|p|p[0].abs()<45.0).collect::<Vec<_>>(),"cut":c.area.cut,"fill":c.area.fill,"ends":c.ends,"z":d.profile.z(s),"hw":d.sides(s).map(|q|[d.half_width(&q),q.slope])})}
fn main(){let a:Vec<String>=std::env::args().collect();
 let p:Vec<[f64;3]>=std::fs::read_to_string("in.txt").unwrap().lines().map(|l|{let v:Vec<f64>=l.split(' ').map(|v|v.parse().unwrap()).collect();[v[0],v[1],v[2]]}).collect();
 let s=sf::build(&p,&[],None,60.0,"Zemin").surface.unwrap();let t=Tin::new(s.to_tin().unwrap());
 let r:Road=serde_json::from_str(&std::fs::read_to_string(&a[1]).unwrap()).unwrap();
 let g=ground(&t);let d=match Design::new(&r,&g){Ok(d)=>d,Err(e)=>{println!("{}",serde_json::to_string(&e).unwrap());std::process::exit(1)}};
 let tb=ew::table(&d,&t);let b=sight::Built::new(&d,&t);let sg=sight::sight(&b,&b.driver());let mut is=check::check(&d);is.extend(sight::issues(&sg,d.alignment.length));check::sort(&mut is);
 let l=d.alignment.length;let ax:Vec<Value>=(0..=(l/2.0) as usize).map(|i|{let s=(i as f64*2.0).min(l);let q=d.alignment.at(s);let sd=d.sides(s);json!([s,q.p[0],q.p[1],q.k,q.aside(-d.half_width(&sd[0])),q.aside(d.half_width(&sd[1])),sd[0].slope,sd[1].slope])}).collect();
 let rows:Vec<Value>=tb.rows.iter().map(|w|{let q=d.alignment.at(w.s);json!([w.s,w.ground,w.z,w.cut,w.fill,w.mass,q.aside(w.toes[0]),q.aside(w.toes[1]),w.toes[0],w.toes[1]])}).collect();
 let q:Vec<f64>=a.iter().skip(3).filter_map(|v|v.parse().ok()).collect();
 let bal=ew::balance(&r,&t,None,&g).map(|b|b.0);
 let pv=pavement::pavement(&d);
 let o=json!({"len":l,"used":d.used,"curves":d.alignment.curves,"pvis":d.profile.pvis,"grades":(0..d.profile.pvis.len()-1).map(|i|d.profile.grade(i)).collect::<Vec<_>>(),"ends":(0..d.profile.pvis.len()).map(|i|d.profile.curve_ends(i)).collect::<Vec<_>>(),
 "axis":ax,"ground":g(&d.alignment),"rows":rows,"cut":tb.cut,"fill":tb.fill,"open":tb.open,"missing":tb.missing,"issues":is,"passed":check::passed(&d,&is).iter().map(|p|json!([p.rule,p.values])).collect::<Vec<_>>(),"rates":d.curve_rates(),"banking":d.banking().iter().map(|b|json!([b.entry,b.full,b.exit,b.e])).collect::<Vec<_>>(),
 "sight":{"s":sg.s,"a":sg.available,"n":sg.needed,"pass":sg.passing},"balance":bal,"sections":q.iter().map(|s|sec(&d,&t,*s)).collect::<Vec<_>>(),"area":format!("{:?}",pv),"stakes":stake::stakes(&d,20.0).len(),
 "contours":analysis::contours(&t,1.0,600000).iter().map(|k|json!([k.level,k.major,k.points])).collect::<Vec<_>>()});
 std::fs::write(&a[2],o.to_string()).unwrap();
 println!("boy {:.2} kazi {:.0} dolgu {:.0} kutle {:.0} acik {} eksik {} denge {:?}",l,tb.cut,tb.fill,tb.rows.last().unwrap().mass,tb.open,tb.missing,bal);
 for c in &d.alignment.curves{println!("K{} R{} Ls{} d{:.1} T{:.1} ts{:.1} st{:.1}",c.at,c.r,c.ls,c.delta.to_degrees(),c.t,c.ts,c.st)}
 for i in 0..d.profile.pvis.len(){let v=d.profile.pvis[i];println!("P{} s{:.0} z{:.2} L{:?} {:?}",i,v.s,v.z,v.l,d.profile.curve_ends(i))}
 println!("egim {:?} dever {:?}",(0..d.profile.pvis.len()-1).map(|i|d.profile.grade(i)*100.).collect::<Vec<_>>(),d.curve_rates());
 for i in &is{println!("{:?} {:?} {:.0}-{:.0} {:?} {}",i.severity,i.rule,i.s0,i.s1,i.values,i.reference)}
 for p in check::passed(&d,&is){println!("ok {:?} {:?}",p.rule,p.values)}
 let m=tb.rows.iter().max_by(|a,b|a.cut.total_cmp(&b.cut)).unwrap();let f=tb.rows.iter().max_by(|a,b|a.fill.total_cmp(&b.fill)).unwrap();println!("en kazi {:.0} {:.1}m2 h{:.1} en dolgu {:.0} {:.1}m2 h{:.1}",m.s,m.cut,m.ground-m.z,f.s,f.fill,f.z-f.ground);println!("{:?}",pv);
}

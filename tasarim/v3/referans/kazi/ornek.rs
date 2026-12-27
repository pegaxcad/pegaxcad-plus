// Örnek hesap: beklenen değerleri üreten deneme kodu. Ürün kodu değildir, yöntemi gösterir.
use pegax_tin::{surface as sf,Tin};use pegax_calc::pit::*;use serde_json::json;
fn main(){let rd=|f:&str|->Vec<Vec<f64>>{std::fs::read_to_string(f).unwrap().lines().map(|l|l.split(' ').map(|v|v.parse().unwrap()).collect()).collect()};
 let p:Vec<[f64;3]>=rd("in.txt").iter().map(|v|[v[0],v[1],v[2]]).collect();let s=sf::build(&p,&[],None,0.0,"Z").surface.unwrap();
 std::fs::write("tin.json",json!({"x":s.x,"y":s.y,"z":s.z,"tri":s.tri}).to_string()).unwrap();let t=Tin::new(s.to_tin().unwrap());
 for l in rd("pits.txt"){let q:Vec<[f64;2]>=l[1..].chunks(2).map(|c|[c[0],c[1]]).collect();
  let i=Input{foundation:&q,bottom:l[0],gap:0.5,slope:Slope{slope:0.5,berm:None},soils:&[],parcel:None};match solve(|x,y|t.z_at(x,y),&i){Ok(r)=>println!("{:.2} {:.2} {:.2}",r.volume,r.base_area,r.top_area),Err(e)=>println!("{e:?}")}}}

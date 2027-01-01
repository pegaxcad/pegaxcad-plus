//! Yüzey düzeltmeleri. Düzeltme, elemanın sırasıyla değil yeriyle saklanır: yüzey yeniden kurulsa da (ör. kırıklık hattı
//! açılsa) aynı yerdeki elemana yeniden uygulanır; orada eleman kalmadıysa atlanır.

use pegax_tin::repair::{Fixed, Mesh};
use pegax_tin::surface::{self, Surface};
use pegax_tin::{shape, Tin, TinModel};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tool {
    /// kenarı öbür köşegene çevir
    Flip,
    /// köşeyi sil, boşluğu yeniden üçgenle
    RemoveVertex,
    /// köşenin kotunu değiştir
    SetZ,
    /// üçgeni sil
    RemoveTriangle,
    /// yüzeye nokta ekle; `z` yoksa yüzeyin kotu
    AddPoint,
    /// köşeyi `to`'nun ilk noktasına taşı
    MovePoint,
    /// `to`'daki üç köşeye üçgen
    AddTriangle,
    /// kotlara `z` ekle; `to` verilirse yalnız içindeki köşelere
    Raise,
    /// dıştan içeri, kenarı `z`'den uzun üçgenleri buda
    Trim,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Edit {
    pub tool: Tool,
    /// köşe, kenar ortası ya da üçgen ağırlık merkezi ([`Pick`])
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub z: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub to: Vec<[f64; 3]>,
    /// otomatik düzeltmeden; eklenen nokta “üretilmiş”tir, çevresi yeniden üçgenlenmez
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto: bool,
}
impl Edit {
    pub fn new(tool: Tool, x: f64, y: f64, z: Option<f64>) -> Edit {
        Edit { tool, x, y, z, to: vec![], auto: false }
    }
}

/// Aracın imlecin altında bulduğu eleman.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pick {
    pub x: f64,
    pub y: f64,
    /// `x, y`'deki kot
    pub z: f64,
    /// vurgulanacak köşeler (1 köşe, 2 kenar, 3 üçgen)
    pub shape: Vec<[f64; 2]>,
}

/// Saklanan yer ile elemanın yeri arasında kabul edilen fark, m.
const SAME: f64 = 1e-3;

/// Dünya koordinatlı düzenlenebilir yüzey; köşe, üçgen ve katman sıraları modelinkiyle aynı.
pub(crate) fn surface_of(m: &TinModel) -> Surface {
    let world = |v: &[f64], o: f64| v.iter().map(|v| v + o).collect();
    let tri = m.tri.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
    Surface::new(world(&m.x, m.origin[0]), world(&m.y, m.origin[1]), m.z.clone(), tri, m.tri_layer.clone(), vec![])
}

fn apply(s: &Surface, fixed: &Fixed, e: &Edit) -> Option<Surface> {
    let vertex = || surface::nearest_vertex(s, e.x, e.y, SAME);
    match e.tool {
        Tool::Flip => surface::flip_edge(s, nearest_edge_middle(s, e.x, e.y)?),
        Tool::RemoveVertex => Some(surface::remove_vertex(s, vertex()?)),
        Tool::SetZ => {
            let (v, z) = (vertex()?, e.z.filter(|z| z.is_finite())?);
            let mut s = s.clone();
            s.z[v] = z;
            Some(s)
        }
        Tool::RemoveTriangle => {
            let t = surface::triangle_at(s, e.x, e.y)?;
            Some(s.keep(|k| k != t))
        }
        Tool::AddPoint => {
            let at = |t: usize| {
                let [a, b, c] = s.tri[t].map(|v| [s.x[v as usize], s.y[v as usize], s.z[v as usize]]);
                let d = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
                let u = ((e.x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (e.y - a[1])) / d;
                let w = ((b[0] - a[0]) * (e.y - a[1]) - (e.x - a[0]) * (b[1] - a[1])) / d;
                a[2] + u * (b[2] - a[2]) + w * (c[2] - a[2])
            };
            let z = e.z.or_else(|| surface::triangle_at(s, e.x, e.y).map(at))?;
            shape::insert(s, [e.x, e.y, z], fixed, !e.auto)
        }
        Tool::MovePoint => shape::relocate(s, vertex()?, *e.to.first()?, fixed),
        Tool::AddTriangle => match e.to[..] {
            [a, b, c] => shape::fill(s, [a, b, c].map(|p| [p[0], p[1]]), SAME),
            _ => None,
        },
        Tool::Raise => {
            let ring: Vec<[f64; 2]> = e.to.iter().map(|p| [p[0], p[1]]).collect();
            Some(shape::raise(s, e.z.filter(|z| z.is_finite())?, &ring))
        }
        Tool::Trim => Some(surface::trim(s, e.z.filter(|z| *z > 0.0)?)),
    }
    .filter(|s| !s.tri.is_empty())
}

/// Orta noktası verilen yerdeki kenar (kısa kenarlarda komşusuyla karışmasın diye uzaklığa değil ortaya bakılır).
fn nearest_edge_middle(s: &Surface, x: f64, y: f64) -> Option<usize> {
    let mut best = (SAME, None);
    for (t, c) in s.tri.iter().enumerate() {
        for j in 0..3 {
            let (a, b) = (c[j] as usize, c[(j + 1) % 3] as usize);
            let d = pegax_geom::math::hypot((s.x[a] + s.x[b]) / 2.0 - x, (s.y[a] + s.y[b]) / 2.0 - y);
            if d < best.0 {
                best = (d, Some(3 * t + j));
            }
        }
    }
    best.1
}

/// Düzeltilmiş yüzey ve uygulanamayan düzeltmelerin sıraları.
#[derive(Clone)]
pub(crate) struct Edited {
    pub tin: Arc<Tin>,
    pub skipped: Vec<usize>,
}

/// Son hesabın ara sonucu: sona eklenen düzeltmede yalnız o uygulanır.
#[derive(Default)]
pub(crate) struct Replay(Mutex<Option<Last>>);

struct Last {
    base: Arc<Tin>,
    edits: Vec<Edit>,
    surface: Surface,
    skipped: Vec<usize>,
}

impl Replay {
    /// Bütün üçgenler silinemez; modeli kuramayan sonuçta (ör. bütün kotlar 0) `None`.
    pub fn run(&self, base: &Arc<Tin>, fixed: &Fixed, edits: &[Edit]) -> Option<Edited> {
        let mut last = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if edits.is_empty() {
            *last = None;
            return Some(Edited { tin: base.clone(), skipped: vec![] });
        }
        let reuse = last.take().filter(|l| Arc::ptr_eq(&l.base, base) && edits.starts_with(&l.edits));
        let mut l = reuse.unwrap_or_else(|| Last { base: base.clone(), edits: vec![], surface: surface_of(&base.m), skipped: vec![] });
        while l.edits.len() < edits.len() {
            let rest = &edits[l.edits.len()..];
            // art arda kenar çevirmeler toplu yapılır: her biri bütün yüzeyi kopyalamasın
            let flips: Vec<[f64; 2]> = rest.iter().take_while(|e| e.tool == Tool::Flip).map(|e| [e.x, e.y]).collect();
            if flips.len() > 1 {
                let mut m = Mesh::new(std::mem::take(&mut l.surface));
                let done = m.flip_at(&flips, SAME);
                l.surface = m.s;
                let first = l.edits.len();
                l.skipped.extend(done.iter().enumerate().filter(|d| !d.1).map(|d| first + d.0));
                l.edits.extend_from_slice(&rest[..flips.len()]);
                continue;
            }
            match apply(&l.surface, fixed, &rest[0]) {
                Some(s) => l.surface = s,
                None => l.skipped.push(l.edits.len()),
            }
            l.edits.push(rest[0].clone());
        }
        let tin = l.surface.to_tin().map(|m| Edited { tin: Arc::new(Tin::new(m)), skipped: l.skipped.clone() });
        *last = Some(l);
        tin
    }
}

/// `(x, y)`'ye en çok `max` uzaktaki eleman; üçgen aracında içinde bulunulan üçgen.
pub(crate) fn pick(t: &Tin, tool: Tool, x: f64, y: f64, max: f64) -> Option<Pick> {
    let m = &t.m;
    let p = |v: usize| m.world(v);
    let of = |shape: &[usize]| {
        let n = shape.len() as f64;
        let mean = |k: usize| shape.iter().map(|v| p(*v)[k]).sum::<f64>() / n;
        Some(Pick { x: mean(0), y: mean(1), z: mean(2), shape: shape.iter().map(|v| [p(*v)[0], p(*v)[1]]).collect() })
    };
    let nearest = |n: usize, f: &dyn Fn(usize) -> f64| {
        let best = (0..n).map(|i| (f(i), i)).min_by(|a, b| a.0.total_cmp(&b.0))?;
        (best.0 <= max).then_some(best.1)
    };
    let hit = t.triangle_at(x, y);
    match tool {
        Tool::RemoveTriangle => of(&m.corners(hit?)),
        Tool::Raise | Tool::Trim | Tool::AddPoint => {
            let k = hit?;
            Some(Pick { x, y, z: t.z_at(x, y), shape: m.corners(k).map(|v| [p(v)[0], p(v)[1]]).to_vec() })
        }
        Tool::RemoveVertex | Tool::SetZ | Tool::MovePoint | Tool::AddTriangle => {
            let (lx, ly) = (x - m.origin[0], y - m.origin[1]);
            of(&[nearest(m.x.len(), &|v| pegax_geom::math::hypot(m.x[v] - lx, m.y[v] - ly))?])
        }
        Tool::Flip => {
            // üçgenin içinden bakınca en yakın kenar o üçgenin kenarıdır
            let first = hit.map_or(0, |k| 3 * k);
            let side = |e: usize| {
                let c = m.corners(e / 3);
                [c[e % 3], c[(e + 1) % 3]]
            };
            let count = if hit.is_some() { 3 } else { m.tri.len() };
            let distance = |i: usize| {
                let [a, b] = side(first + i).map(p);
                surface::segment_distance([x, y], [a[0], a[1]], [b[0], b[1]])
            };
            of(&side(first + nearest(count, &distance)?))
        }
    }
}

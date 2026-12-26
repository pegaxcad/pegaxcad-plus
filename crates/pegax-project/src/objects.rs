//! Üç boyutlu görünümdeki çizim nesneleri: 3B yüzler, kotu yazılmış çizgiler ve yükseltilmiş yapılar. Kotsuz çizgi araziye serilir
//! (`pegax_terrain::scene`); burada alınan nesne ayrıca serilmez.

use crate::cadastre::Land;
use pegax_geom::arc::{arc_points, bulge_arc};
use pegax_geom::triangulate::ear_clip;
use pegax_geom::{math, Affine};
use pegax_model::export::{Color, Ent, Model, Shape, Space};
use pegax_model::{Document, Kind};
use pegax_terrain::scene::{Mesh, Part};
use pegax_terrain::{Source, Terrain};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

type P3 = [f64; 3];

/// En çok yüz ve çizgi parçası.
const MOST: usize = 2_000_000;
const DEPTH: u32 = 8;

/// Yükseltilmiş yapılar. Yükseklik sırasıyla nesnenin `YUKSEKLIK` (m) ya da `KAT` ek verisinden, içindeki kat yazısından ("3K",
/// "B+2K", "Z+4"), yoksa `height`'tan alınır; en yüksek köşesindeki zeminden ölçülür.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Buildings {
    /// kapalı çizgilerin katmanı; boşsa yapı yok
    pub layer: String,
    /// yazılmamış yükseklik, m
    pub height: f64,
    /// kat yüksekliği, m
    pub floor: f64,
}
impl Default for Buildings {
    fn default() -> Buildings {
        Buildings { layer: String::new(), height: 6.0, floor: 3.0 }
    }
}

/// Yazıdaki kat sayısı: "3K", "3 KAT", "B+2K" (bodrum sayılmaz), "Z+4" (zeminle birlikte 5). Kat olduğu yazmayan sayı alınmaz.
fn floors(s: &str) -> Option<f64> {
    let s: String = s.to_uppercase().chars().filter(|c| !matches!(c, ' ' | '_' | '.')).collect();
    let digits = |s: &str| s.chars().take_while(char::is_ascii_digit).collect::<String>();
    if let Some((_, rest)) = s.split_once("Z+") {
        return digits(rest).parse::<f64>().ok().map(|n| n + 1.0);
    }
    let at = s.char_indices().find(|(i, c)| *c == 'K' && s[..*i].ends_with(|c: char| c.is_ascii_digit()))?.0;
    // "3KAT" ya da "3K"; "12KM" değil
    if !matches!(&s[at + 1..], "" | "AT" | "ATLI") {
        return None;
    }
    let head = &s[..at];
    let from = head.rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| i + head[i..].chars().next().map_or(1, char::len_utf8));
    head[from..].parse().ok().filter(|n| *n > 0.0 && *n < 200.0)
}

/// Yükseltilmiş yapıların kütlesi; yükseltilen ve altında zemin olmadığı için atlanan sayısı.
pub(crate) fn buildings(land: &mut Land, terrain: &Terrain, s: &Buildings) -> (Mesh, [u32; 2]) {
    let mut m = Mesh::new(Part::Building);
    let mut count = [0; 2];
    if s.layer.is_empty() {
        return (m, count);
    }
    let shapes = land.closed(&s.layer);
    let notes: Vec<([f64; 2], f64)> =
        land.editor.on_layers(&[]).into_iter().filter_map(|i| land.text(i)).filter_map(|(_, p, t)| Some((p, floors(&t)?))).collect();
    let doc = land.editor.doc();
    for (id, shape, _) in &shapes {
        let ring = &shape.0[0];
        let known: Vec<f64> = terrain.heights(ring).into_iter().flatten().collect();
        let (low, high) = known.iter().fold((f64::MAX, f64::MIN), |(a, b), z| (a.min(*z), b.max(*z)));
        if known.is_empty() {
            count[1] += 1;
            continue;
        }
        let data = |name: &str| {
            let v = doc.entities.get(*id as usize).data().iter().find(|d| d.0.eq_ignore_ascii_case(name))?;
            v.1.trim().replace(',', ".").parse::<f64>().ok().filter(|v| *v > 0.0 && v.is_finite())
        };
        let b = shape.bounds();
        let written = || {
            let inside = |p: &[f64; 2]| p[0] >= b[0] && p[0] <= b[2] && p[1] >= b[1] && p[1] <= b[3] && shape.contains(*p);
            notes.iter().find(|n| inside(&n.0)).map(|n| n.1)
        };
        let height = data("YUKSEKLIK").or_else(|| Some(data("KAT").or_else(written)? * s.floor)).unwrap_or(s.height);
        let top = high + height.max(0.0);
        for r in &shape.0 {
            for i in 0..r.len() {
                let (p, q) = (r[i], r[(i + 1) % r.len()]);
                m.quad([[p[0], p[1], low], [q[0], q[1], low], [q[0], q[1], top], [p[0], p[1], top]]);
            }
        }
        // adası olan yapının çatısı, ada köprüyle dış çizgiye bağlanarak üçgenlenir
        let roof = bridged(&shape.0);
        let n = m.points.len() as u32;
        m.points.extend(roof.iter().map(|p| [p[0], p[1], top]));
        m.index
            .extend(ear_clip(&roof.iter().flat_map(|p| [p[0] - ring[0][0], p[1] - ring[0][1]]).collect::<Vec<_>>()).iter().map(|i| n + i));
        count[0] += 1;
    }
    (m, count)
}

/// Adaları dış halkaya bağlayan tek halka.
fn bridged(rings: &[Vec<[f64; 2]>]) -> Vec<[f64; 2]> {
    let mut out = rings[0].clone();
    let mut holes: Vec<&Vec<[f64; 2]>> = rings[1..].iter().collect();
    let right = |r: &[[f64; 2]]| (0..r.len()).max_by(|a, b| r[*a][0].total_cmp(&r[*b][0])).unwrap_or(0);
    // sağdaki ada önce: köprüsü ötekilerle kesişmez
    holes.sort_by(|a, b| b[right(b)][0].total_cmp(&a[right(a)][0]));
    for (k, h) in holes.iter().enumerate() {
        let i = right(h);
        let p = h[i];
        let crosses = |q: [f64; 2]| {
            let side = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            let hit = |a: [f64; 2], b: [f64; 2]| side(p, q, a) * side(p, q, b) < 0.0 && side(a, b, p) * side(a, b, q) < 0.0;
            let any = |r: &[[f64; 2]]| (0..r.len()).any(|i| hit(r[i], r[(i + 1) % r.len()]));
            any(&out) || holes[k..].iter().any(|r| any(r))
        };
        let far = |q: [f64; 2]| (q[0] - p[0]) * (q[0] - p[0]) + (q[1] - p[1]) * (q[1] - p[1]);
        let near = (0..out.len()).filter(|j| !crosses(out[*j])).min_by(|a, b| far(out[*a]).total_cmp(&far(out[*b])));
        let Some(j) = near else { continue };
        let bridge: Vec<[f64; 2]> = h[i..].iter().chain(&h[..=i]).copied().chain([out[j]]).collect();
        out.splice(j + 1..j + 1, bridge);
    }
    out
}

/// Kotlu nesneler.
pub(crate) struct Objects {
    pub meshes: Vec<Mesh>,
    /// araziye serilmeyecek nesneler (çizimdeki sıraları)
    pub taken: HashSet<i32>,
    /// sınır aşıldı
    pub partial: bool,
}

struct Walk<'a> {
    model: Model<'a>,
    /// yüzeyin kurulduğu üçgenlerin katmanları: yüzleri zeminin kendisidir
    surface: Vec<Option<&'a str>>,
    lines: HashMap<i32, Mesh>,
    faces: HashMap<i32, Mesh>,
    total: usize,
}

impl<'a> Walk<'a> {
    fn doc(&self) -> &'a Document {
        self.model.doc
    }
    /// Nesneyi (yerleşimse içindekileri) alır; bir şey alındıysa `true`.
    fn entity(&mut self, s: &Space<'a>, i: usize, tf: &Affine, up: [f64; 2], by_block: i32, depth: u32) -> bool {
        let e = s.table.get(i);
        let kind = e.kind();
        let layer = self.doc().name(e.layer()).unwrap_or("0");
        if e.is_paper() || (kind == Kind::Face3d && self.surface.iter().any(|l| l.is_none_or(|l| l.eq_ignore_ascii_case(layer)))) {
            return false;
        }
        let mut list: Vec<Ent<'a>> = vec![];
        self.model.convert(s, i, &mut list);
        let mut any = false;
        for x in list {
            if self.total > MOST {
                return any;
            }
            let color = match x.color {
                Color::Rgb(c) => c,
                Color::ByBlock => by_block,
                Color::ByLayer => self.model.layers[self.model.layer(x.layer)].color,
            };
            let at = |p: &[f64; 3]| [tf.x(p[0], p[1]), tf.y(p[0], p[1]), up[0] + p[2] * up[1]];
            let line: Vec<P3> = match &x.shape {
                Shape::Face => {
                    let v: Vec<P3> = x.p.as_chunks::<3>().0.iter().map(at).collect();
                    let m = self.faces.entry(color).or_insert_with(|| Mesh { color, ..Mesh::new(Part::Faces) });
                    for k in 1..v.len() - 1 {
                        m.triangle([v[0], v[k], v[k + 1]]);
                    }
                    self.total += v.len() - 2;
                    any = true;
                    continue;
                }
                Shape::Line => x.p.as_chunks::<3>().0.iter().map(at).collect(),
                Shape::Path { closed, bulge, solid: false, .. } => {
                    let n = x.n();
                    let mut v = vec![];
                    for k in 0..if *closed { n } else { n - 1 } {
                        let j = (k + 1) % n;
                        v.push(at(&[x.x(k), x.y(k), x.z(k)]));
                        if let Some(b) = bulge.get(k).filter(|b| **b != 0.0) {
                            let mut mid = vec![];
                            bulge_arc(x.x(k), x.y(k), x.x(j), x.y(j), *b, &mut mid);
                            v.extend(mid.as_chunks::<2>().0.iter().map(|q| at(&[q[0], q[1], x.z(k)])));
                        }
                    }
                    v.push(at(&if *closed { [x.x(0), x.y(0), x.z(0)] } else { [x.x(n - 1), x.y(n - 1), x.z(n - 1)] }));
                    v
                }
                Shape::Circle { r } => {
                    let mut v: Vec<P3> =
                        arc_points(x.x(0), x.y(0), *r, 0.0, 360.0).as_chunks::<2>().0.iter().map(|q| at(&[q[0], q[1], x.z(0)])).collect();
                    v.push(v[0]);
                    v
                }
                Shape::Arc { r, start, end } => {
                    let end = if end < start { end + 360.0 } else { *end };
                    arc_points(x.x(0), x.y(0), *r, *start, end).as_chunks::<2>().0.iter().map(|q| at(&[q[0], q[1], x.z(0)])).collect()
                }
                Shape::Insert { name, sx, sy, rot, .. } if depth < DEPTH => {
                    let Some(b) = self.model.block(name) else { continue };
                    let (c, n) = (math::cos(math::to_radians(*rot)), math::sin(math::to_radians(*rot)));
                    let own = Affine { a: c * sx, b: n * sx, c: -n * sy, d: c * sy, e: x.x(0), f: x.y(0) };
                    let sz = e.f().get(5).copied().filter(|v| *v != 0.0 && v.is_finite()).unwrap_or(1.0);
                    let (tf, up) = (tf.then(&own), [up[0] + x.z(0) * up[1], up[1] * sz]);
                    for k in b.start..b.end {
                        any |= self.entity(&b, k, &tf, up, color, depth + 1);
                    }
                    continue;
                }
                _ => continue,
            };
            if line.iter().flatten().any(|v| !v.is_finite()) || line.iter().all(|p| p[2] == 0.0) {
                continue;
            }
            let m = self.lines.entry(color).or_insert_with(|| Mesh { color, ..Mesh::new(Part::Edges) });
            let n = m.points.len() as u32;
            self.total += line.len();
            m.index.extend((1..line.len() as u32).flat_map(|k| [n + k - 1, n + k]));
            m.points.extend(line);
            any = true;
        }
        any
    }
}

/// `ids`: gösterilecek nesneler.
pub(crate) fn objects(doc: &Document, terrain: &Terrain, ids: &[u32]) -> Objects {
    let names: Vec<&str> = doc.layers.iter().map(|l| &l.name[..]).collect();
    let surface = terrain
        .sources()
        .into_iter()
        .filter_map(|s| match s {
            Source::Triangles { layer } => Some(layer.and_then(|k| names.get(k as usize).copied())),
            _ => None,
        })
        .collect();
    let mut w = Walk { model: Model::new(doc), surface, lines: HashMap::new(), faces: HashMap::new(), total: 0 };
    let space = w.model.space();
    let mut taken = HashSet::new();
    for i in ids {
        if w.entity(&space, *i as usize, &Affine::IDENTITY, [0.0, 1.0], 0x00FF_FFFF, 0) {
            taken.insert(*i as i32);
        }
    }
    let mut meshes: Vec<Mesh> = w.faces.into_values().chain(w.lines.into_values()).collect();
    // aynı çizim hep aynı veriyi verir
    meshes.sort_by_key(|m| (m.part as u32, m.color));
    Objects { meshes, taken, partial: w.total > MOST }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_texts() {
        for (s, n) in [("3K", 3.0), ("3 KAT", 3.0), ("B+2K", 2.0), ("2.KAT", 2.0), ("BA_4K", 4.0), ("Z+4", 5.0), ("12_KATLI", 12.0)] {
            assert_eq!(floors(s), Some(n), "{s}");
        }
        for s in ["128", "K3", "12KM", "KAT", "Kat Planı", "", "0K", "Ş3 KUYU"] {
            assert_eq!(floors(s), None, "{s}");
        }
    }

    /// Avlulu çatının alanı: 10 × 10 − 4 × 4 − 2 × 2.
    #[test]
    fn courtyards_stay_open() {
        let square = |x: f64, y: f64, a: f64| vec![[x, y], [x + a, y], [x + a, y + a], [x, y + a]];
        let hole = |x, y, a| square(x, y, a).into_iter().rev().collect::<Vec<_>>();
        let r = bridged(&[square(0.0, 0.0, 10.0), hole(1.0, 1.0, 4.0), hole(7.0, 7.0, 2.0)]);
        let t = ear_clip(&r.iter().flatten().copied().collect::<Vec<_>>());
        let area: f64 = t
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let [a, b, c] = [0, 1, 2].map(|k| r[t[k] as usize]);
                ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.0
            })
            .sum();
        assert!((area - 80.0).abs() < 1e-9, "{area}");
    }
}

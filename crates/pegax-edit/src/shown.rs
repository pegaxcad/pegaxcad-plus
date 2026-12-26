//! Ekrana yüklenmiş tampon: hangi nesnenin hangi parçaları nerede.

use pegax_model::drawing::{Points, Runs, TextItem};
use pegax_model::tessellate::Options;
use pegax_model::{tessellate_some, Document, Drawing};
use serde::Serialize;
use std::collections::HashSet;

const OPTIONS: Options = Options { line_types: true, by_index: true, deleted: false, clip: None, guides: true };

pub fn draw(doc: &Document, veil: &HashSet<u32>) -> Drawing {
    tessellate_some(doc, OPTIONS, (0..doc.entities.len()).filter(|i| !veil.contains(&(*i as u32))), None)
}
pub fn some(doc: &Document, ids: impl Iterator<Item = usize>, origin: [f64; 2]) -> Drawing {
    // boş çizimde başlangıç, ilk nesnenin yeridir
    tessellate_some(doc, OPTIONS, ids, (origin != [0.0; 2]).then_some(origin))
}
/// Kutuya kırpılmış, başlangıcı kutunun ortasında çizim.
pub fn part(doc: &Document, ids: impl Iterator<Item = usize>, q: [f64; 4]) -> Drawing {
    tessellate_some(doc, Options { clip: Some(q), ..OPTIONS }, ids, Some([(q[0] + q[2]) / 2.0, (q[1] + q[3]) / 2.0]))
}
/// Silinmiş olsalar da istenen nesnelerin çizimi (sayıları için).
pub fn deleted(doc: &Document, ids: impl Iterator<Item = usize>) -> Drawing {
    tessellate_some(doc, Options { deleted: true, ..OPTIONS }, ids, None)
}

/// Tampondaki aralıklar: ilk, sayı. Yazı ve noktada sıra.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Hidden {
    pub segments: Vec<[u32; 2]>,
    pub triangles: Vec<[u32; 2]>,
    pub texts: Vec<u32>,
    pub points: Vec<u32>,
}

/// Nesneye göre sıralı (nesne, ilk, sayı).
#[derive(Clone)]
struct Index(Vec<[u32; 3]>);
impl Index {
    fn new(mut v: Vec<[u32; 3]>) -> Index {
        v.sort_unstable();
        Index(v)
    }
    fn of(&self, id: u32) -> impl Iterator<Item = [u32; 2]> + '_ {
        let k = self.0.partition_point(|r| r[0] < id);
        self.0[k..].iter().take_while(move |r| r[0] == id).map(|r| [r[1], r[2]])
    }
}

fn runs(r: &Runs, first: u32, out: &mut Vec<[u32; 3]>) {
    for (i, s) in r.start.iter().enumerate() {
        let end = r.start.get(i + 1).copied().unwrap_or(r.len);
        if r.value[i] >= 0 && end > *s {
            out.push([r.value[i] as u32, first + s, end - s]);
        }
    }
}
fn singles(sources: impl Iterator<Item = i32>) -> Index {
    Index::new(sources.enumerate().filter(|(_, s)| *s >= 0).map(|(i, s)| [s as u32, i as u32, 1]).collect())
}

#[derive(Clone)]
pub struct Shown {
    pub origin: [f64; 2],
    len: u32,
    /// tampon üretilirken silinmiş ya da gizlenmiş olanlar, sıralı
    dead: Vec<u32>,
    segments: Index,
    triangles: Index,
    texts: Index,
    points: Index,
}

impl Shown {
    pub fn new(doc: &Document, d: &Drawing, veil: &HashSet<u32>) -> Shown {
        let (mut segments, mut triangles, mut at) = (vec![], vec![], 0);
        d.buckets.iter().for_each(|b| runs(&b.source, b.first, &mut segments));
        for f in &d.fills {
            runs(&f.source, at, &mut triangles);
            at += f.tris.len() as u32;
        }
        let (texts, points): (&Vec<TextItem>, &Points) = (&d.texts, &d.points);
        Shown {
            origin: d.origin,
            len: doc.entities.len() as u32,
            dead: (0..doc.entities.len() as u32)
                .filter(|i| {
                    let e = doc.entities.get(*i as usize);
                    e.is_deleted() || e.is_frozen() || veil.contains(i)
                })
                .collect(),
            segments: Index::new(segments),
            triangles: Index::new(triangles),
            texts: singles(texts.iter().map(|t| t.source)),
            points: singles(points.source.iter().copied()),
        }
    }
    pub fn has(&self, id: u32) -> bool {
        id < self.len && self.dead.binary_search(&id).is_err()
    }
    pub fn hidden(&self, ids: impl Iterator<Item = u32>) -> Hidden {
        let mut h = Hidden::default();
        for id in ids {
            h.segments.extend(self.segments.of(id));
            h.triangles.extend(self.triangles.of(id));
            h.texts.extend(self.texts.of(id).map(|r| r[0]));
            h.points.extend(self.points.of(id).map(|r| r[0]));
        }
        h
    }
}

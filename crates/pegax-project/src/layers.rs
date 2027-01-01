//! Katmanlar ekranının özeti ve önerdiği iş: kapalı çizgilerin kotunu içlerindeki yazıdan (`KK: 921.10`) atamak.

use crate::task::TaskError;
use crate::{standard, Standard, Work};
use pegax_edit::prims::{inside, El, P2};
use pegax_model::export::sym_name;
use pegax_model::{Entity, Kind};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Aynı çizgideki yazılar bundan az ayrılıyorsa tek kot sayılır, m.
const SAME: f64 = 5e-4;

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Job {
    Summary {
        layer: String,
    },
    /// kaydederken değişecek adlar: `ncz` için kısalanlar, yoksa DWG'nin kabul etmediği karakterler
    Names {
        #[serde(default)]
        dwg: bool,
    },
    /// standarda uymayan katmanlar ve nesneler
    Check {
        standard: Box<Standard>,
    },
    /// uymayanları düzeltir, tek adım; `only` verilirse yalnız o katmanlar
    Conform {
        standard: Box<Standard>,
        #[serde(default)]
        only: Option<Vec<String>>,
    },
    /// paketin yazı, ölçü ve etiket stillerini çizime alır
    Styles {
        standard: Box<Standard>,
        #[serde(default)]
        replace: bool,
    },
    /// çizimin katmanlarından paket
    Extract {
        name: String,
    },
    /// paket kitaplığı
    Library {
        job: standard::Library,
    },
    /// Kot yazısı – kapalı çizgi eşleşmesi; `prefix` boşsa en çok çizgiyle eşleşen ön ad.
    Levels {
        layer: String,
        prefix: Option<String>,
    },
    /// Eşleşen kotları tek adımda yazar.
    SetLevels {
        layer: String,
        prefix: String,
    },
}

struct Shape {
    id: u32,
    ring: Vec<P2>,
    area: f64,
    /// köşelerinin kotu yazılmış
    level: bool,
}
struct Note {
    prefix: String,
    z: f64,
    at: P2,
    layer: String,
}

/// `KK: 921.10`, `KK=+921,10 m`: ön ad (en çok 4 harf) ve sayı.
/// Ön adı açıkça verilen yazıda ayraç gerekmez: `KK 99.90`.
pub(crate) fn level_of(s: &str, prefix: Option<&str>) -> Option<(String, f64)> {
    level(s).or_else(|| {
        let p = prefix.map(str::trim).filter(|p| !p.is_empty())?;
        let rest = s.trim().get(p.len()..).filter(|_| s.trim().to_uppercase().starts_with(&p.to_uppercase()))?;
        // `KK1 2.5` başka bir addır
        rest.starts_with(char::is_whitespace).then(|| level(&format!("K:{rest}"))).flatten().map(|v| (p.to_uppercase(), v.1))
    })
}
fn level(s: &str) -> Option<(String, f64)> {
    let s = s.trim();
    let end = s.find(|c: char| !c.is_alphabetic())?;
    let (head, rest) = s.split_at(end);
    let body = rest.trim_start().trim_start_matches([':', '=']);
    // ayraçsız yazı (`P12 922.5`, `A3`) nokta ya da parsel adıdır
    if head.is_empty() || head.chars().count() > 4 || body.len() == rest.trim_start().len() {
        return None;
    }
    let body = body.trim();
    let n = body.strip_suffix(['m', 'M']).unwrap_or(body).trim().trim_start_matches('+').replace(',', ".");
    n.parse().ok().filter(|z: &f64| z.is_finite()).map(|z| (head.to_uppercase(), z))
}
fn has_level(e: &Entity) -> bool {
    match e.kind {
        Kind::LwPolyline => e.f.first().is_some_and(|z| *z != 0.0),
        Kind::Polyline => e.f.as_chunks::<4>().0.iter().any(|p| p[2] != 0.0),
        _ => e.f.get(2).is_some_and(|z| *z != 0.0),
    }
}

/// Kapalı çizgiler ve içlerindeki kotlar (farklı değerler ayrı ayrı).
pub(crate) struct Levelled {
    pub prefix: String,
    pub prefixes: Vec<(String, usize)>,
    pub repeated: usize,
    pub shapes: Vec<(u32, Vec<f64>)>,
}
pub(crate) fn is_level(s: &str) -> bool {
    level(&s.replace('_', " ")).is_some()
}

struct Matched {
    prefix: String,
    /// bütün ön adlar ve eşleştikleri çizgi sayısı
    prefixes: Vec<(String, usize)>,
    texts: usize,
    layers: BTreeSet<String>,
    items: Vec<(usize, f64)>,
    /// farklı kotlar yazılmış çizgiler
    conflicts: Vec<usize>,
    /// onların kotları
    values: Vec<Vec<f64>>,
    /// yinelenen, aynı değerli yazı sayısı
    repeated: usize,
}

impl Work {
    pub(crate) fn layers(&self, job: Job) -> Result<Value, TaskError> {
        match job {
            Job::Summary { layer } => {
                let e = self.editor();
                let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
                for x in e.doc().entities.iter().filter(|x| !x.is_hidden() && !x.is_paper() && on(e.doc().name(x.layer()), &layer)) {
                    *kinds.entry(format!("{:?}", x.kind())).or_default() += 1;
                }
                drop(e);
                let shapes = self.closed(Some(&layer));
                Ok(json!({
                    "kinds": kinds, "closed": shapes.len(), "area": shapes.iter().map(|s| s.area).sum::<f64>(),
                    "flat": shapes.iter().filter(|s| !s.level).count(),
                }))
            }
            Job::Names { dwg } => {
                let e = self.editor();
                let names = e.doc().layers.iter().filter(|l| !l.more.gone).map(|l| &l.name[..]);
                if dwg {
                    let changed = names.map(|n| (n, sym_name(n))).filter(|(a, b)| !a.is_empty() && a != b);
                    return Ok(json!(changed.collect::<Vec<_>>()));
                }
                Ok(json!(pegax_ncz::write::shortened(names)))
            }
            Job::Check { standard } => Ok(json!(standard.check(&self.editor()))),
            Job::Conform { standard, only } => Ok(json!(standard.conform(&mut self.editor(), only.as_deref())?)),
            Job::Styles { standard, replace } => Ok(json!(standard.bring_styles(&mut self.editor(), replace)?)),
            Job::Extract { name } => Ok(json!(Standard::of(&self.editor(), &name))),
            Job::Library { job } => standard::library(job),
            Job::Levels { layer, prefix } => {
                let shapes = self.closed(Some(&layer));
                let Some(m) = self.matched(&shapes, prefix) else { return Ok(Value::Null) };
                let ring = |i: usize| json!({ "ring": shapes[i].ring, "id": shapes[i].id });
                Ok(json!({
                    "prefix": m.prefix, "prefixes": m.prefixes, "texts": m.texts, "layers": m.layers, "repeated": m.repeated, "total": shapes.len(),
                    "items": m.items.iter().map(|(i, z)| json!({ "ring": shapes[*i].ring, "id": shapes[*i].id, "z": z })).collect::<Vec<_>>(),
                    "conflicts": m.conflicts.iter().map(|i| ring(*i)).collect::<Vec<_>>(),
                    "missing": (0..shapes.len()).filter(|i| m.items.iter().all(|x| x.0 != *i) && !m.conflicts.contains(i)).map(ring).collect::<Vec<_>>(),
                }))
            }
            Job::SetLevels { layer, prefix } => {
                let shapes = self.closed(Some(&layer));
                let m =
                    self.matched(&shapes, Some(prefix)).filter(|m| !m.items.is_empty()).ok_or_else(|| TaskError::new("edit", "nothing"))?;
                let z: BTreeMap<u32, f64> = m.items.iter().map(|(i, z)| (shapes[*i].id, *z)).collect();
                let ids: Vec<u32> = z.keys().copied().collect();
                let mut next = z.values();
                let done = self.editor().edit(&ids, |e| {
                    let before = e.clone();
                    if let Some(z) = next.next() {
                        pegax_edit::set_z(e, *z);
                    }
                    *e != before
                });
                match done {
                    // kotlar zaten yazılı
                    Err(pegax_edit::Fault::Unsupported) => Ok(json!(0)),
                    r => Ok(json!(r?.len())),
                }
            }
        }
    }

    /// Katmandaki (yoksa çizimdeki) kapalı çizgiler; yaylar kirişe bölünür.
    fn closed(&self, layer: Option<&str>) -> Vec<Shape> {
        let e = self.editor();
        let doc = e.doc();
        let of = |i: usize| {
            let r = doc.entities.get(i);
            if r.is_hidden() || r.is_paper() || layer.is_some_and(|l| !on(doc.name(r.layer()), l)) {
                return None;
            }
            let x = Entity::of(doc, &r);
            let t = pegax_edit::to_track(&x).filter(|t| t.closed)?;
            let part = |e: &El| {
                let n = if matches!(e, El::Arc(_)) { 32 } else { 1 };
                (0..n).map(|k| e.at(k as f64 / n as f64)).collect::<Vec<_>>()
            };
            Some(Shape { id: i as u32, ring: t.els.iter().flat_map(part).collect(), area: t.area().abs(), level: has_level(&x) })
        };
        (0..doc.entities.len()).filter_map(of).collect()
    }
    pub(crate) fn levelled(&self, layer: &str, prefix: Option<String>) -> Levelled {
        let shapes = self.closed(Some(layer));
        let m = self.matched(&shapes, prefix.clone());
        let of = |i: usize| {
            let m = m.as_ref()?;
            let one = m.items.iter().find(|x| x.0 == i).map(|x| vec![x.1]);
            one.or_else(|| m.conflicts.iter().position(|c| *c == i).map(|k| m.values[k].clone()))
        };
        Levelled {
            shapes: shapes.iter().enumerate().map(|(i, s)| (s.id, of(i).unwrap_or_default())).collect(),
            prefix: m.as_ref().map_or(prefix.unwrap_or_default(), |m| m.prefix.clone()),
            prefixes: m.as_ref().map_or(vec![], |m| m.prefixes.clone()),
            repeated: m.as_ref().map_or(0, |m| m.repeated),
        }
    }
    fn notes(&self, prefix: Option<&str>) -> Vec<Note> {
        let e = self.editor();
        let doc = e.doc();
        let of = |r: pegax_model::EntRef| {
            let x = Entity::of(doc, &r);
            let s = x.s.first().cloned().flatten()?;
            let s = if x.kind == Kind::MText { pegax_model::mtext::parse(&s).text } else { s };
            let (prefix, z) = s.lines().find_map(|l| level_of(l, prefix))?;
            Some(Note { prefix, z, at: [x.f[0], x.f[1]], layer: x.layer.unwrap_or_else(|| "0".into()) })
        };
        let texts = doc.entities.iter().filter(|r| !r.is_hidden() && !r.is_paper() && matches!(r.kind(), Kind::Text | Kind::MText));
        texts.filter_map(of).collect()
    }
    /// Yazı, bütün katmanlarda onu içine alan en küçük çizginindir (eşitlikte `shapes`'teki): büyük parsel, içindeki
    /// temelin kotunu almaz.
    fn matched(&self, shapes: &[Shape], prefix: Option<String>) -> Option<Matched> {
        let own: BTreeSet<u32> = shapes.iter().map(|s| s.id).collect();
        let others: Vec<Shape> = self.closed(None).into_iter().filter(|s| !own.contains(&s.id)).collect();
        let all: Vec<&Shape> = shapes.iter().chain(&others).collect();
        let boxes: Vec<[f64; 4]> = all
            .iter()
            .map(|s| {
                s.ring.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, p| {
                    [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]
                })
            })
            .collect();
        let notes = self.notes(prefix.as_deref());
        let mut hits: BTreeMap<&str, BTreeMap<usize, Vec<&Note>>> = BTreeMap::new();
        for n in &notes {
            let holds = |i: &usize| {
                let b = boxes[*i];
                n.at[0] >= b[0] && n.at[0] <= b[2] && n.at[1] >= b[1] && n.at[1] <= b[3] && inside(&all[*i].ring, n.at)
            };
            let least = (0..all.len()).filter(holds).min_by(|a, b| all[*a].area.total_cmp(&all[*b].area));
            if let Some(i) = least.filter(|i| *i < shapes.len()) {
                hits.entry(&n.prefix).or_default().entry(i).or_default().push(n);
            }
        }
        let mut prefixes: Vec<(String, usize)> = hits.iter().map(|(p, m)| ((*p).to_owned(), m.len())).collect();
        prefixes.sort_by_key(|p| std::cmp::Reverse(p.1));
        let prefix = prefix.map(|p| p.trim().trim_end_matches([':', '=']).to_uppercase()).or_else(|| Some(prefixes.first()?.0.clone()))?;
        let (mut items, mut conflicts, mut values, mut repeated) = (vec![], vec![], vec![], 0);
        for (i, list) in hits.get(&prefix[..]).into_iter().flatten() {
            if list.iter().any(|n| (n.z - list[0].z).abs() > SAME) {
                conflicts.push(*i);
                let mut z: Vec<f64> = list.iter().map(|n| n.z).collect();
                z.sort_by(f64::total_cmp);
                z.dedup_by(|a, b| (*a - *b).abs() <= SAME);
                values.push(z);
            } else {
                repeated += list.len() - 1;
                items.push((*i, list[0].z));
            }
        }
        let own = || notes.iter().filter(|n| n.prefix == prefix);
        Some(Matched {
            texts: own().count(),
            layers: own().map(|n| n.layer.clone()).collect(),
            prefix,
            prefixes,
            items,
            conflicts,
            values,
            repeated,
        })
    }
}

fn on(name: Option<&str>, layer: &str) -> bool {
    name.unwrap_or("0").to_uppercase() == layer.to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::level;

    #[test]
    fn level_texts() {
        let of = |s| level(s).map(|(p, z)| format!("{p} {z}"));
        let given = |s| super::level_of(s, Some("KK")).map(|(p, z)| format!("{p} {z}"));
        assert_eq!(
            (given("KK 99.90").as_deref(), given("kk: 5"), given("KK1 5"), given("P 5")),
            (Some("KK 99.9"), Some("KK 5".into()), None, None)
        );
        assert_eq!(of("KK: 921.10").as_deref(), Some("KK 921.1"));
        assert_eq!(of("kk=+921,10 m").as_deref(), Some("KK 921.1"));
        assert_eq!(of("SK : -3.25").as_deref(), Some("SK -3.25"));
        assert!(["P12 922.51", "101/4", "KK:", "ZEMIN: 3", "921.10", "A3", ""].iter().all(|s| of(s).is_none()));
    }
}

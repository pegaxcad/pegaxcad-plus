//! Çizimdeki noktaların toplu işleri: tablo, önizlenen adımlar ([`pegax_survey::batch`]), çizgiden ve yüzeyden üretme, denetim,
//! özgün değere dönüş. Çizimi değiştiren her iş geçmişte tek adımdır.

use crate::task::TaskError;
use crate::Work;
use pegax_edit::prims::{self, Arc, Prim};
use pegax_model::{EntRef, Entity, Kind};
pub(crate) use pegax_survey::batch::Row as PointRow;
use pegax_survey::batch::{self, Context, Row, Step};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

type P3 = [f64; 3];
/// Aletten ya da dosyadan gelen noktanın ilk değerleri: `Y;X;kot;ad`.
pub const ORIGINAL: &str = "OZGUN";
/// Önizlemede dönen satır, en çok; sayımlar bütünündür.
const ROWS: usize = 20_000;
/// Üretilecek nokta, en çok.
const MADE: usize = 500_000;
/// Aynı yer sayılan uzaklık, m.
const SAME: f64 = 0.001;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Cell {
    Name,
    Y,
    X,
    Z,
    Code,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Fault {
    /// aynı yerdekiler; ilki dışındakiler
    Place,
    /// aynı adlılar; hepsi
    Name,
    /// kotsuz ya da sıfır kotlu
    Level,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "how", rename_all = "camelCase")]
pub enum Make {
    /// seçilen çizgilerin köşelerinden
    Corners { ids: Vec<u32> },
    /// seçilen çizgiler boyunca
    Along { ids: Vec<u32>, step: f64 },
    /// yüzeyden kare ızgara; `ring` boş değilse yalnız içinde
    Grid {
        step: f64,
        #[serde(default)]
        ring: Vec<[f64; 2]>,
    },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Job {
    /// Tablonun satırları; `ids` verilmezse görünen katmanlardaki bütün noktalar
    List {
        #[serde(default)]
        ids: Option<Vec<u32>>,
        #[serde(default)]
        visible: Vec<bool>,
    },
    /// Adımları dener: eski ve yeni değerler, adımların sayımı, ad çakışmaları
    Preview {
        ids: Vec<u32>,
        steps: Vec<Step>,
        #[serde(default)]
        surface: Option<u32>,
    },
    /// Adımları tek geri alınabilir adım olarak yazar; ad çakışırsa yazmaz
    Apply {
        ids: Vec<u32>,
        steps: Vec<Step>,
        #[serde(default)]
        surface: Option<u32>,
    },
    /// Tablonun bir hücresi
    Set { id: u32, cell: Cell, value: String },
    Make {
        make: Make,
        layer: String,
        prefix: String,
        start: u64,
        code: String,
        #[serde(default)]
        surface: Option<u32>,
    },
    Find {
        what: Fault,
        #[serde(default)]
        visible: Vec<bool>,
    },
    /// Özgün yerine, kotuna ve adına döner
    Original { ids: Vec<u32> },
}

pub(crate) fn row(e: &EntRef) -> Row {
    let f = e.f();
    Row {
        name: e.str(0).unwrap_or("").to_owned(),
        at: [f[0], f[1]],
        z: Some(f[2]).filter(|z| !z.is_nan()),
        code: e.str(1).unwrap_or("").to_owned(),
    }
}
/// Noktaya yazar; değişmediyse `false`.
fn write(e: &mut Entity, r: &Row) -> bool {
    let some = |s: &str| Some(s.trim().to_owned()).filter(|s| !s.is_empty());
    let (f, s) = (vec![r.at[0], r.at[1], r.z.unwrap_or(f64::NAN)], vec![some(&r.name), some(&r.code)]);
    let same = e.f.iter().map(|v| v.to_bits()).eq(f.iter().map(|v| v.to_bits())) && e.s == s;
    (e.f, e.s) = (f, s);
    !same
}
/// Noktanın özgün değerleri, ek veri olarak.
pub(crate) fn original(r: &Row) -> (String, String) {
    (ORIGINAL.to_owned(), format!("{};{};{};{}", r.at[0], r.at[1], r.z.map_or(String::new(), |z| z.to_string()), r.name))
}
fn first(e: &EntRef) -> Option<Row> {
    let s = &e.data().iter().find(|d| d.0 == ORIGINAL)?.1;
    let v: Vec<&str> = s.splitn(4, ';').collect();
    let [y, x, z, name] = v[..] else { return None };
    Some(Row { name: name.to_owned(), at: [y.parse().ok()?, x.parse().ok()?], z: z.parse().ok(), code: e.str(1).unwrap_or("").to_owned() })
}

/// Çizginin köşeleri ve yayları bölünmüş hali; kotsuz köşede kot NaN'dır.
pub(crate) fn line(e: &EntRef) -> Option<(Vec<P3>, Vec<P3>)> {
    let f = e.f();
    let known = |z: f64| if z == 0.0 { f64::NAN } else { z };
    let (v, closed): (Vec<[f64; 4]>, bool) = match e.kind() {
        Kind::Line => (f.as_chunks::<3>().0.iter().take(2).map(|p| [p[0], p[1], known(p[2]), 0.0]).collect(), false),
        Kind::LwPolyline => (f[1..].as_chunks::<3>().0.iter().map(|p| [p[0], p[1], known(f[0]), p[2]]).collect(), e.ints()[0] & 1 != 0),
        Kind::Polyline if e.ints()[0] & (16 | 64) == 0 => {
            (f.as_chunks::<4>().0.iter().map(|p| [p[0], p[1], known(p[2]), p[3]]).collect(), e.ints()[0] & 1 != 0)
        }
        _ => return None,
    };
    let corners: Vec<P3> = v.iter().map(|p| [p[0], p[1], p[2]]).collect();
    let n = v.len();
    let mut path = vec![*corners.first()?];
    for i in 0..if closed { n } else { n - 1 } {
        let (a, b) = (v[i], v[(i + 1) % n]);
        if a[3] != 0.0 {
            let arc = Arc::bulge([a[0], a[1]], [b[0], b[1]], a[3]);
            // en çok 1 mm sehim
            let r = arc.r.max(1e-3);
            let by = 2.0 * pegax_geom::math::acos((1.0 - 0.001 / r).max(0.0));
            let k = ((arc.sweep.abs() / by).ceil() as usize).clamp(2, 720);
            path.extend((1..k).map(|j| {
                let t = j as f64 / k as f64;
                let p = arc.at(t);
                [p[0], p[1], a[2] + (b[2] - a[2]) * t]
            }));
        }
        path.push([b[0], b[1], b[2]]);
    }
    Some((corners, path))
}

impl Work {
    /// Seçilen adlı yüzey; verilmezse çalışmanın zemini.
    pub(crate) fn surface(&self, id: Option<u32>) -> Option<std::sync::Arc<pegax_tin::Tin>> {
        self.terrain().surface(id)
    }
    /// `ids`'teki noktalar, verilen sırada.
    fn picked(&self, ids: &[u32]) -> Result<Vec<(u32, Row)>, TaskError> {
        let e = self.editor();
        let t = &e.doc().entities;
        let list: Vec<(u32, Row)> = ids
            .iter()
            .filter(|i| (**i as usize) < t.len())
            .map(|i| (*i, t.get(*i as usize)))
            .filter(|(_, r)| r.kind() == Kind::Point && !r.is_deleted())
            .map(|(i, r)| (i, row(&r)))
            .collect();
        if list.is_empty() {
            return Err(TaskError::new("survey_points", ""));
        }
        Ok(list)
    }
    /// Adımları noktalara uygular: eskisi, yenisi, sayımlar ve ad çakışmaları.
    #[allow(clippy::type_complexity)]
    fn stepped(
        &self,
        ids: &[u32],
        steps: &[Step],
        surface: Option<u32>,
    ) -> Result<(Vec<u32>, Vec<Row>, Vec<Row>, Vec<batch::Count>, Vec<usize>), TaskError> {
        if !batch::valid(steps) {
            return Err(TaskError::new("invalid", ""));
        }
        let (ids, old): (Vec<u32>, Vec<Row>) = self.picked(ids)?.into_iter().unzip();
        let ground =
            if steps.contains(&Step::Drape) { Some(self.surface(surface).ok_or_else(|| TaskError::new("site_ground", ""))?) } else { None };
        let texts = if steps.iter().any(|s| matches!(s, Step::LevelText { .. } | Step::NameText { .. })) { self.texts() } else { vec![] };
        let height = |p: [f64; 2]| ground.as_ref().map(|t| t.z_at(p[0], p[1])).filter(|z| !z.is_nan());
        let mut new = old.clone();
        let counts = batch::run(&mut new, steps, &Context { surface: &height, texts: &texts });
        let own: HashSet<u32> = ids.iter().copied().collect();
        let taken: HashSet<String> = if old.iter().zip(&new).any(|(a, b)| a.name != b.name) {
            let e = self.editor();
            let t = &e.doc().entities;
            let others = e.on_layers(&[]).into_iter().filter(|i| !own.contains(i)).map(|i| t.get(i as usize));
            others.filter(|r| r.kind() == Kind::Point).filter_map(|r| r.str(0).map(str::to_owned)).collect()
        } else {
            HashSet::new()
        };
        let clashes = batch::clashes(&old, &new, &taken);
        Ok((ids, old, new, counts, clashes))
    }
    /// Çizimin bütün yazıları, yerleriyle.
    fn texts(&self) -> Vec<([f64; 2], String)> {
        let e = self.editor();
        let doc = e.doc();
        let one = |i: u32| {
            let s = pegax_edit::plain_text(&doc.entities.get(i as usize)).filter(|s| !s.trim().is_empty())?;
            // yazının ortası; yerleştirme noktası uzakta kalabilir
            let mid = prims::of(doc, i as usize).into_iter().find_map(|p| {
                if let Prim::Area(b) = p {
                    Some(pegax_edit::centroid(&b))
                } else {
                    None
                }
            })?;
            Some((mid, s.trim().to_owned()))
        };
        let text = |i: &u32| matches!(doc.entities.get(*i as usize).kind(), Kind::Text | Kind::MText);
        e.on_layers(&[]).into_iter().filter(text).filter_map(one).collect()
    }

    pub(crate) fn points(&self, job: Job) -> Result<Value, TaskError> {
        match job {
            Job::List { ids, visible } => {
                let e = self.editor();
                let t = &e.doc().entities;
                let ids = ids.unwrap_or_else(|| e.on_layers(&visible));
                let list = ids.into_iter().filter(|i| (*i as usize) < t.len()).map(|i| (i, t.get(i as usize)));
                let rows: Vec<Value> = list
                    .filter(|(_, r)| r.kind() == Kind::Point && !r.is_deleted())
                    .map(|(i, p)| {
                        let r = row(&p);
                        let was = p.data().iter().any(|d| d.0 == ORIGINAL);
                        json!([i, r.name, r.at[0], r.at[1], r.z, r.code, e.doc().name(p.layer()), was])
                    })
                    .collect();
                Ok(Value::Array(rows))
            }
            Job::Preview { ids, steps, surface } => {
                let (ids, old, new, counts, clashes) = self.stepped(&ids, &steps, surface)?;
                let show = |r: &Row| json!([r.name, r.at[0], r.at[1], r.z, r.code]);
                let rows: Vec<Value> = (0..ids.len().min(ROWS)).map(|i| json!([ids[i], show(&old[i]), show(&new[i])])).collect();
                let changed = old.iter().zip(&new).filter(|(a, b)| a != b).count();
                let names: Vec<&str> = clashes.iter().take(200).map(|i| &new[*i].name[..]).collect();
                Ok(
                    json!({ "count": ids.len(), "changed": changed, "rows": rows, "steps": counts, "clashes": names, "clashCount": clashes.len() }),
                )
            }
            Job::Apply { ids, steps, surface } => {
                let (ids, _, new, counts, clashes) = self.stepped(&ids, &steps, surface)?;
                if let Some(i) = clashes.first() {
                    return Err(TaskError::new("point_clash", &new[*i].name));
                }
                if new.iter().any(|r| !r.at.iter().chain(&r.z).all(|v| v.is_finite())) {
                    return Err(TaskError::new("invalid", ""));
                }
                let ids = self.rewrite(ids.into_iter().zip(new).collect())?;
                Ok(json!({ "ids": ids, "steps": counts }))
            }
            Job::Set { id, cell, value } => {
                let (_, mut r) = self.picked(&[id])?.remove(0);
                let v = value.trim();
                let number = || pegax_survey::number(v).filter(|v| v.is_finite()).ok_or_else(|| TaskError::new("invalid", v));
                match cell {
                    Cell::Name => {
                        let e = self.editor();
                        let t = &e.doc().entities;
                        let taken = |i: &u32| *i != id && t.get(*i as usize).kind() == Kind::Point && t.get(*i as usize).str(0) == Some(v);
                        if !v.is_empty() && e.on_layers(&[]).iter().any(taken) {
                            return Err(TaskError::new("point_clash", v));
                        }
                        r.name = v.to_owned();
                    }
                    Cell::Code => r.code = v.to_owned(),
                    Cell::Y => r.at[0] = number()?,
                    Cell::X => r.at[1] = number()?,
                    Cell::Z => r.z = if v.is_empty() { None } else { Some(number()?) },
                }
                Ok(json!({ "ids": self.rewrite(HashMap::from([(id, r)]))? }))
            }
            Job::Make { make, layer, prefix, start, code, surface } => {
                let list = self.made(&make, surface)?;
                let taken: HashSet<String> = self.listed(&[]).into_iter().map(|p| p.name).collect();
                let mut number = start;
                let mut added = Vec::with_capacity(list.len());
                for p in &list {
                    // çizimde olan numara atlanır
                    let name = loop {
                        let s = format!("{prefix}{number}");
                        number = number.checked_add(1).ok_or_else(|| TaskError::new("invalid", ""))?;
                        if !taken.contains(&s) {
                            break s;
                        }
                    };
                    let mut e = Entity::new(Kind::Point, p.to_vec(), vec![]);
                    e.s = vec![Some(name), Some(code.trim().to_owned()).filter(|c| !c.is_empty())];
                    e.layer = Some(layer.trim().to_owned()).filter(|l| !l.is_empty());
                    added.push(e);
                }
                let ids = self.editor().commit(vec![], &added)?;
                let flat = list.iter().filter(|p| p[2].is_nan()).count();
                Ok(json!({ "ids": ids, "flat": flat }))
            }
            Job::Find { what, visible } => {
                let e = self.editor();
                let t = &e.doc().entities;
                let list: Vec<(u32, Row)> = e
                    .on_layers(&visible)
                    .into_iter()
                    .map(|i| (i, t.get(i as usize)))
                    .filter(|(_, r)| r.kind() == Kind::Point)
                    .map(|(i, r)| (i, row(&r)))
                    .collect();
                let ids: Vec<u32> = match what {
                    Fault::Place => {
                        let at: Vec<_> = list.iter().map(|p| p.1.at).collect();
                        batch::doubles(&at, SAME).into_iter().map(|i| list[i].0).collect()
                    }
                    Fault::Level => list.iter().filter(|p| p.1.z.is_none_or(|z| z == 0.0)).map(|p| p.0).collect(),
                    Fault::Name => {
                        let mut n: HashMap<&str, usize> = HashMap::new();
                        list.iter().filter(|p| !p.1.name.is_empty()).for_each(|p| *n.entry(&p.1.name).or_default() += 1);
                        list.iter().filter(|p| n.get(&p.1.name[..]).is_some_and(|k| *k > 1)).map(|p| p.0).collect()
                    }
                };
                Ok(json!({ "ids": ids }))
            }
            Job::Original { ids } => {
                let known: HashMap<u32, Row> = {
                    let e = self.editor();
                    let t = &e.doc().entities;
                    let good = ids.iter().filter(|i| (**i as usize) < t.len()).map(|i| (*i, t.get(*i as usize)));
                    good.filter(|(_, r)| r.kind() == Kind::Point && !r.is_deleted()).filter_map(|(i, r)| Some((i, first(&r)?))).collect()
                };
                if known.is_empty() {
                    return Err(TaskError::new("point_original", ""));
                }
                let without = ids.len() - known.len();
                Ok(json!({ "ids": self.rewrite(known)?, "without": without }))
            }
        }
    }
    /// Noktaları tek adımda yeni değerleriyle yazar; hiçbiri değişmiyorsa çizime dokunmaz.
    fn rewrite(&self, new: HashMap<u32, Row>) -> Result<Vec<u32>, TaskError> {
        let mut ids: Vec<u32> = new.keys().copied().collect();
        ids.sort_unstable();
        // `edit` nesneleri kimlik sırasıyla verir
        let mut next = ids.clone().into_iter();
        let done = self.editor().edit(&ids, |e| next.next().and_then(|i| new.get(&i)).is_some_and(|r| write(e, r)));
        match done {
            Err(pegax_edit::Fault::Unsupported) => Ok(ids),
            r => Ok(r?),
        }
    }
    fn made(&self, make: &Make, surface: Option<u32>) -> Result<Vec<P3>, TaskError> {
        let invalid = || TaskError::new("invalid", "");
        let mut out: Vec<P3> = match make {
            Make::Corners { ids } | Make::Along { ids, .. } => {
                let e = self.editor();
                let t = &e.doc().entities;
                let good = ids.iter().filter(|i| (**i as usize) < t.len()).map(|i| t.get(*i as usize)).filter(|r| !r.is_deleted());
                let lines = good.filter_map(|r| line(&r));
                match make {
                    Make::Along { step, .. } => {
                        if !(step.is_finite() && *step >= 0.001) {
                            return Err(invalid());
                        }
                        lines.flat_map(|l| batch::along(&l.1, *step)).take(MADE + 1).collect()
                    }
                    _ => lines.flat_map(|l| l.0).take(MADE + 1).collect(),
                }
            }
            Make::Grid { step, ring } => {
                let g = self.surface(surface).ok_or_else(|| TaskError::new("site_ground", ""))?;
                let (mut lo, mut hi) = ([g.min[0], g.min[1]], [g.max[0], g.max[1]]);
                if ring.len() > 2 {
                    let b = pegax_calc::raster::box_of(ring);
                    (lo, hi) = ([lo[0].max(b[0]), lo[1].max(b[1])], [hi[0].min(b[2]), hi[1].min(b[3])]);
                }
                if !(step.is_finite() && *step > 0.0) {
                    return Err(invalid());
                }
                let from = lo.map(|v| (v / step).ceil() as i64);
                let to = hi.map(|v| (v / step).floor() as i64);
                if (to[0] - from[0] + 1).max(0) as f64 * (to[1] - from[1] + 1).max(0) as f64 > 4.0 * MADE as f64 {
                    return Err(TaskError::new("point_many", MADE));
                }
                let at = (from[1]..=to[1]).rev().flat_map(|j| (from[0]..=to[0]).map(move |i| [i as f64 * step, j as f64 * step]));
                at.filter(|p| ring.len() < 3 || pegax_calc::raster::inside(ring, *p))
                    .map(|p| [p[0], p[1], g.z_at(p[0], p[1])])
                    .filter(|p| !p[2].is_nan())
                    .take(MADE + 1)
                    .collect()
            }
        };
        if out.len() > MADE {
            return Err(TaskError::new("point_many", MADE));
        }
        // birleşen çizgilerin ortak köşesine tek nokta
        let at: Vec<_> = out.iter().map(|p| [p[0], p[1]]).collect();
        let twice: HashSet<usize> = batch::doubles(&at, SAME).into_iter().collect();
        let mut i = 0;
        out.retain(|_| {
            i += 1;
            !twice.contains(&(i - 1))
        });
        if out.is_empty() {
            return Err(TaskError::new("survey_points", ""));
        }
        Ok(out)
    }
}

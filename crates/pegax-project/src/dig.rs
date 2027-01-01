//! Kazı modülünün çizimle bağı: alanlar çizimden alınıp ayarlarda köşeleriyle saklanır, zemin ve yol arazi çalışmasınındır.
//! Hesap [`pegax_calc::dig`]'dedir.

use crate::cadastre::Land;
use crate::site::{around, contours, fault, height, lines, raster, view, Area as Named, Pen};
use crate::task::TaskError;
use crate::Work;
use pegax_cadastre::polygon::Arcs;
use pegax_calc::dig::{self, Area, Dig, Earth, Kind, Shape, Stage, Strip};
use pegax_calc::pit::{self, Soil};
use pegax_calc::raster::{box_of, dist, inside, nearest, signed_area, simplify, P2};
use pegax_calc::slope::Stratum;
use pegax_edit::prims::{self, El, Prim};
use pegax_edit::Editor;
use pegax_geom::math::hypot;
use pegax_model::{Document, Entity};
use pegax_plot::pdf::Pdf;
use pegax_plot::section::{self, Cross};
use pegax_plot::{plan, Layered, Words};
use pegax_tin::repair::Fixed;
use pegax_tin::{prism, shape, surface, Tin};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

/// Sürüklerken hücre sayısı.
const FAST: f64 = 20_000.0;
/// Yol terasmanının örnekleme aralığı ve kesitteki nokta sayısı.
const ALONG: f64 = 5.0;
const SAMPLES: usize = 600;
const SECTIONS: usize = 500;

/// Yolun toprak işi tabanı: kırmızı çizgiden üstyapı kalınlığı aşağıda.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RoadBench {
    /// yolun kimliği
    pub road: Option<u32>,
    /// istasyonlar; boşsa yolun ucu
    pub from: Option<f64>,
    pub to: Option<f64>,
    /// tip kesitten gelen genişlik ve üstyapı kalınlığının yerine
    pub width: Option<f64>,
    pub depth: Option<f64>,
    pub cut: f64,
    pub fill: f64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DigStage {
    #[serde(flatten)]
    pub stage: Stage,
    pub roads: Vec<RoadBench>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DigSettings {
    pub stages: Vec<DigStage>,
    pub parcel: Named,
    /// zeminden derinliğe göre sınıflar
    pub soils: Vec<Soil>,
    /// şev kurallarının tabakaları, yukarıdan aşağı
    pub strata: Vec<Stratum>,
    /// zemin yerine adlı yüzey
    pub surface: Option<u32>,
    /// kesit hattı
    pub section: Option<[P2; 2]>,
    /// kesit setinin aralığı
    pub interval: f64,
    /// toplu alımda katman ve kot yazısının ön adı
    pub layer: String,
    pub prefix: String,
    /// ara alımda ölçülen ve uygulanan yüzey
    pub measured: Option<u32>,
    pub applied: Option<u32>,
}
impl Default for DigSettings {
    fn default() -> Self {
        DigSettings {
            stages: vec![],
            parcel: Named::default(),
            soils: vec![],
            strata: vec![],
            surface: None,
            section: None,
            interval: 5.0,
            layer: "TEMEL_ALAN".into(),
            prefix: "KK".into(),
            measured: None,
            applied: None,
        }
    }
}

/// Çizime ve paftaya yazılanlar; sözcükler arayüzdendir.
#[derive(Clone, Debug, Deserialize)]
pub struct Sheet {
    /// katmanların ön adı
    pub layer: String,
    pub lines: Vec<String>,
    /// ilk satır başlık
    #[serde(default)]
    pub table: Vec<Vec<String>>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Job {
    /// `fast`: sürüklerken kaba ağ; `draw`: tek adımda çizime
    Solve {
        settings: Box<DigSettings>,
        #[serde(default)]
        fast: bool,
        #[serde(default)]
        draw: Option<Sheet>,
    },
    /// katmandaki kapalı çizgiler ve içlerindeki kot yazıları
    Collect { layer: String, prefix: Option<String> },
    /// çizgi boyunca hendek; kotu olmayan köşe zeminden `depth` aşağıdadır
    Trench { ids: Vec<u32>, depth: f64, width: f64, slope: f64, surface: Option<u32> },
    /// Seçilen çizgiler: kapalı olan alan, açık olan hat; uçları birleşen açık çizgiler tek çizgidir. Köşe kotları çizginin kendisinden.
    Objects { ids: Vec<u32> },
    /// verilen yerlerin zemin kotu
    Heights { points: Vec<P2>, surface: Option<u32> },
    /// `stage`'in platformlarını birlikte kaydırıp kazıyı dolguya eşitleyen kot farkı
    Balance { settings: Box<DigSettings>, stage: usize },
    /// yapılan, kalan ve fazla iş
    Interim { settings: Box<DigSettings>, stage: usize },
    /// taban ve şev üstü köşeleri; `layer` verilirse nokta olarak çizime
    Stakes { settings: Box<DigSettings>, step: f64, layer: Option<String> },
    /// son yüzeyin sade üçgen modeli
    Mesh { settings: Box<DigSettings>, stage: usize, most: f64, path: Option<PathBuf>, layer: String },
    /// en kesit paftaları
    Sections { settings: Box<DigSettings>, sheet: Box<pegax_plot::Settings>, words: Box<Words>, path: PathBuf },
    /// kazı planı paftası
    Plan { settings: Box<DigSettings>, sheet: Box<pegax_plot::Settings>, words: Box<Words>, draw: Sheet, path: PathBuf },
}

struct Solved {
    ground: Arc<Tin>,
    dig: Dig,
}
impl Solved {
    fn z(&self, p: P2) -> f64 {
        self.ground.z_at(p[0], p[1])
    }
    /// `stage` bittiğinde `p`'deki kot; 0 zemin.
    fn at(&self, p: P2) -> Vec<f64> {
        self.dig.at(|p| self.z(p), p)
    }
    fn mouths(&self) -> impl Iterator<Item = &Vec<P2>> {
        self.dig.stages.iter().flat_map(|s| &s.parts).flat_map(|p| &p.mouth)
    }
    fn bounds(&self) -> [f64; 4] {
        box_of(self.dig.stages.iter().flat_map(|s| &s.parts).flat_map(|p| p.base.iter().chain(p.mouth.iter().flatten())))
    }
    /// Hattaki kesit: uzaklık, zemin, aşamalar.
    fn section(&self, [a, b]: [P2; 2]) -> Vec<Vec<f64>> {
        let l = dist(a, b);
        (0..=SAMPLES)
            .map(|i| i as f64 / SAMPLES as f64)
            .map(|t| std::iter::once(l * t).chain(self.at([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t])).collect())
            .collect()
    }
}

/// Şevin üstünden dibine doğru kısa ve uzun tarama çizgileri.
fn hatch(mouth: &[P2], base: &[P2], step: f64) -> Vec<[P2; 2]> {
    let (mut out, mut left, mut long) = (vec![], 0.0, true);
    for w in mouth.windows(2) {
        let l = dist(w[0], w[1]);
        let mut s = left;
        while s < l {
            let p = [w[0][0] + (w[1][0] - w[0][0]) * s / l, w[0][1] + (w[1][1] - w[0][1]) * s / l];
            let q = nearest(base, p).0;
            let f = if long { 0.95 } else { 0.45 };
            // zeminin platformu kestiği yerde şev yoktur
            if dist(p, q) > step * 0.1 && !inside(base, p) {
                out.push([p, [p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f]]);
            }
            (long, s) = (!long, s + step);
        }
        left = s - l;
    }
    out
}

impl Work {
    fn dug(&self, s: &DigSettings, upto: Option<usize>, fast: bool) -> Result<Solved, TaskError> {
        let t = self.current_terrain();
        let ground = match s.surface {
            Some(id) => t.surface(Some(id)),
            None => t.ground(),
        }
        .ok_or_else(|| fault("site_no_ground"))?;
        let z = |p: P2| ground.z_at(p[0], p[1]);
        let mut tops: Vec<Box<dyn Fn(P2) -> f64 + '_>> = vec![];
        for q in &s.strata {
            match q.surface {
                Some(id) => {
                    let top = t.surface(Some(id)).ok_or_else(|| fault("dig_stratum"))?;
                    tops.push(Box::new(move |p| top.z_at(p[0], p[1])));
                }
                None => {
                    let by = q.depth;
                    tops.push(Box::new(move |p| z(p) - by));
                }
            }
        }
        let n = upto.map_or(s.stages.len(), |k| (k + 1).min(s.stages.len()));
        let stages: Vec<Stage> = s.stages[..n].iter().map(|s| s.stage.clone()).collect();
        let strips =
            s.stages[..n].iter().map(|s| s.roads.iter().map(|r| self.road_strip(r)).collect()).collect::<Result<Vec<Vec<Strip>>, _>>()?;
        let parcel = (!s.parcel.ring.is_empty()).then_some(&s.parcel.ring[..]);
        // son sınıfın altı açıktır
        let soils: Vec<f64> = s.soils.iter().filter_map(|s| s.to).collect();
        let earth = Earth { ground: &z, tops };
        let dig = dig::solve(&earth, &stages, &strips, parcel, &soils, fast.then_some(FAST)).map_err(|(i, k, f)| {
            let name = stages.get(i).and_then(|s| s.areas.get(k)).map_or_else(String::new, |a| a.name.clone());
            match f {
                pit::Fault::Invalid => TaskError::new("dig_invalid", name),
                pit::Fault::Shape => TaskError::new("dig_shape", name),
                pit::Fault::Ground => fault("site_ground"),
                pit::Fault::Open => fault("site_open"),
            }
        })?;
        drop(earth);
        Ok(Solved { ground, dig })
    }

    fn road_strip(&self, r: &RoadBench) -> Result<Strip, TaskError> {
        let w = self.current_terrain().works_of(r.road).ok_or_else(|| fault("road_none"))?;
        let d = w.design();
        let end = d.alignment.length;
        let at = |s: Option<f64>, or: f64| s.map_or(or, |s| (s - d.start).clamp(0.0, end));
        let (from, to) = (at(r.from, 0.0), at(r.to, end));
        let good = |v: f64| v.is_finite() && (0.0..=20.0).contains(&v);
        if to - from < 0.1 || !good(r.cut) || !good(r.fill) || r.width.is_some_and(|w| w.is_nan() || w <= 0.0) {
            return Err(fault("invalid"));
        }
        let depth = r.depth.unwrap_or(d.used.pavement);
        let n = ((to - from) / ALONG).ceil().max(1.0) as usize;
        let both = |slope: f64| [Shape::plain(slope), Shape::plain(slope)];
        let mut out = Strip { path: vec![], half: vec![], cut: both(r.cut), fill: Some(both(r.fill)) };
        for i in 0..=n {
            let s = from + (to - from) * i as f64 / n as f64;
            let q = d.alignment.at(s);
            let sides = d.sides(s);
            let [left, right] = [0, 1].map(|k| d.outer(s, k, &sides[k]));
            let p = q.aside(if r.width.is_some() { 0.0 } else { (right - left) / 2.0 });
            out.path.push([p[0], p[1], d.profile.z(s) - depth]);
            out.half.push([r.width.unwrap_or(left + right) / 2.0; 2]);
        }
        Ok(out)
    }

    pub(crate) fn dig(&self, job: Job) -> Result<Value, TaskError> {
        match job {
            Job::Solve { settings, fast, draw } => {
                let d = self.dug(&settings, None, fast)?;
                if let Some(sheet) = draw {
                    self.commit(&sheet.layer, |pen| picture(pen, &d, &settings, &sheet))?;
                }
                Ok(answer(&d, &settings))
            }
            Job::Collect { layer, prefix } => self.collected(&layer, prefix),
            Job::Trench { ids, depth, width, slope, surface } => {
                if !(depth.is_finite() && width > 0.0 && slope >= 0.0) {
                    return Err(fault("invalid"));
                }
                let g = match surface {
                    Some(id) => self.surface(Some(id)),
                    None => self.current_terrain().ground(),
                };
                let e = self.editor();
                let t = &e.doc().entities;
                let mut out = vec![];
                let (mut unknown, mut other) = (0, 0);
                for i in ids.iter().filter(|i| (**i as usize) < t.len()) {
                    let Some((_, path)) = crate::points::line(&t.get(*i as usize)) else {
                        other += 1;
                        continue;
                    };
                    let path: Vec<[f64; 3]> = path
                        .iter()
                        .map(|p| {
                            [p[0], p[1], if p[2].is_nan() { g.as_ref().map_or(f64::NAN, |g| g.z_at(p[0], p[1]) - depth) } else { p[2] }]
                        })
                        .collect();
                    if path.iter().any(|p| p[2].is_nan()) {
                        unknown += 1;
                        continue;
                    }
                    out.push(Area { kind: Kind::Trench, path, width, slope, ..Default::default() });
                }
                if out.is_empty() {
                    return Err(fault(if unknown > 0 { "site_ground" } else { "dig_no_line" }));
                }
                Ok(json!({ "areas": out, "unknown": unknown, "other": other }))
            }
            Job::Objects { ids } => {
                let e = self.editor();
                let mut other = 0;
                let mut list = vec![];
                for i in ids {
                    match course(&e, i) {
                        Some(c) => list.push(c),
                        None => other += 1,
                    }
                }
                let areas: Vec<Area> = joined(list)
                    .into_iter()
                    .filter_map(|(l, closed)| {
                        let levels = l.iter().map(|p| Some(p[2]).filter(|z| !z.is_nan())).collect();
                        if closed {
                            let ring: Vec<P2> = l.iter().map(|p| [p[0], p[1]]).collect();
                            pegax_calc::raster::ring(&ring)?;
                            return Some(Area { kind: Kind::Platform, ring, levels, ..Default::default() });
                        }
                        let path = l.iter().map(|p| [p[0], p[1], 0.0]).collect();
                        Some(Area { kind: Kind::Line, path, levels, ..Default::default() })
                    })
                    .collect();
                if areas.is_empty() {
                    return Err(fault("dig_no_line"));
                }
                Ok(json!({ "areas": areas, "other": other }))
            }
            Job::Heights { points, surface } => {
                let g = match surface {
                    Some(id) => self.surface(Some(id)),
                    None => self.current_terrain().ground(),
                }
                .ok_or_else(|| fault("site_no_ground"))?;
                Ok(json!(points.iter().map(|p| Some(g.z_at(p[0], p[1])).filter(|z| !z.is_nan())).collect::<Vec<_>>()))
            }
            Job::Balance { settings, stage } => {
                let mut s = *settings;
                let pads = |s: &DigSettings| s.stages.get(stage).is_some_and(|s| s.stage.areas.iter().any(|a| a.kind.fills()));
                if !pads(&s) {
                    return Err(fault("dig_no_pad"));
                }
                let base = s.clone();
                let mut off = |by: f64| -> Result<f64, TaskError> {
                    s.stages[stage].stage.areas = base.stages[stage].stage.areas.clone();
                    s.stages[stage].stage.areas.iter_mut().filter(|a| a.kind.fills()).for_each(|a| a.raise(by));
                    let r = &self.dug(&s, Some(stage), true)?.dig.stages[stage];
                    Ok(r.fill - r.cut)
                };
                // dolgu fazlası kotla artar
                let (mut lo, mut hi) = (-1.0, 1.0);
                while off(lo)? > 0.0 && lo > -64.0 {
                    lo *= 2.0;
                }
                while off(hi)? < 0.0 && hi < 64.0 {
                    hi *= 2.0;
                }
                if off(lo)? > 0.0 || off(hi)? < 0.0 {
                    return Err(fault("site_balance"));
                }
                for _ in 0..24 {
                    let m = (lo + hi) / 2.0;
                    *(if off(m)? < 0.0 { &mut lo } else { &mut hi }) = m;
                    if hi - lo < 2e-4 {
                        break;
                    }
                }
                Ok(json!({ "by": (hi + lo) / 2.0 }))
            }
            Job::Interim { settings, stage } => {
                let d = self.dug(&settings, Some(stage), false)?;
                let read = |id: Option<u32>| -> Result<Arc<Tin>, TaskError> {
                    id.and_then(|id| self.surface(Some(id))).ok_or_else(|| fault("dig_measured"))
                };
                let now = read(settings.measured)?;
                let against = |design: &dyn Fn(P2, f64) -> f64| d.dig.interim(|p| d.z(p), |p| now.z_at(p[0], p[1]), design);
                let applied = match settings.applied {
                    None => None,
                    Some(_) => {
                        let t = read(settings.applied)?;
                        // uygulama yüzeyinin bilinmediği yerde proje geçerlidir
                        Some(against(&|p, z| Some(t.z_at(p[0], p[1])).filter(|z| !z.is_nan()).unwrap_or(z)))
                    }
                };
                Ok(json!({ "project": against(&|_, z| z), "applied": applied }))
            }
            Job::Stakes { settings, step, layer } => {
                if !(0.0..=1000.0).contains(&step) {
                    return Err(fault("invalid"));
                }
                let d = self.dug(&settings, None, false)?;
                let list = stakes(&d, &settings, step);
                if let Some(layer) = layer {
                    let points: Vec<Entity> = list
                        .iter()
                        .map(|s| {
                            let mut e = Entity::new(pegax_model::Kind::Point, s.at.to_vec(), vec![]);
                            e.s = vec![Some(s.name.clone()), Some(s.kind.to_uppercase())];
                            e.layer = Some(layer.trim().to_owned()).filter(|l| !l.is_empty());
                            e
                        })
                        .collect();
                    self.editor().commit(vec![], &points)?;
                }
                Ok(json!({ "points": list }))
            }
            Job::Mesh { settings, stage, most, path, layer } => {
                if !(most.is_finite() && most > 0.0) {
                    return Err(TaskError::new("invalid", most));
                }
                let d = self.dug(&settings, Some(stage), false)?;
                let (tin, before, far) = model(&d, most).ok_or_else(|| fault("dig_mesh"))?;
                let drawn = pegax_terrain::model_document(&tin, &layer);
                let v = prism::volume(&d.ground, prism::Design::Surface(&tin), None);
                match path {
                    Some(p) if pegax_landxml::is_path(&p) => {
                        let name = p.file_stem().map_or_else(Default::default, |n| n.to_string_lossy().into_owned());
                        let [date, time] = pegax_landxml::write::now();
                        pegax_io::replace(&p, |out| pegax_landxml::write::write(out, [&date, &time], &[(&name, &tin.m)], &mut []))
                            .map_err(|e| TaskError::new("save_io", e))?;
                    }
                    Some(p) => drop(pegax_io::save(&p, &drawn).map_err(|e| TaskError::new("save_io", format!("{e:?}")))?),
                    None => drop(self.place_document(&drawn)?),
                }
                Ok(json!({ "before": before, "after": tin.m.triangle_count(), "deviation": far, "cut": v.cut, "fill": v.fill }))
            }
            Job::Sections { settings, sheet, words, path } => {
                if !sheet.valid() {
                    return Err(fault("invalid"));
                }
                let d = self.dug(&settings, None, false)?;
                let list = crosses(&d, &settings, &words)?;
                let mut pdf = Pdf::default();
                let large = section::cross(&mut pdf, &sheet, &words, &list);
                let pages = pdf.pages();
                write(&path, pdf, &sheet.title)?;
                Ok(json!({ "pages": pages, "sections": list.len(), "large": large }))
            }
            Job::Plan { settings, sheet, words, draw, path } => {
                let d = self.dug(&settings, None, false)?;
                let mut pen = Pen { name: draw.layer.trim(), out: vec![] };
                picture(&mut pen, &d, &settings, &draw);
                let (mut e, _) = Editor::new(Document::default());
                e.commit(vec![], &pen.out)?;
                let drawing = pegax_model::tessellate(e.doc(), Default::default());
                let own = self.drawing();
                let skip = self.editor().doc().layers.iter().map(|l| l.more.no_plot).collect();
                let part = [Layered { drawing: &drawing, visible: &[], skip: vec![] }];
                let mut s = *sheet;
                let b = plan::bounds(&part).ok_or_else(|| fault("plot_empty"))?;
                // ölçek paftaya sığan ilk yuvarlak ölçektir; daha küçük istenmişse o kalır
                let least = plan::fitting(&s, b);
                let round = [50.0, 100.0, 200.0, 250.0, 500.0, 1000.0, 2000.0, 2500.0, 5000.0, 10_000.0];
                s.scale = s.scale.max(round.into_iter().find(|k| *k >= least).unwrap_or(least));
                s.center = Some([(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]);
                s.split = pegax_plot::Split::One;
                // mevcut çizim altta kalır
                let parts = [Layered { drawing: &own, visible: &[], skip }, Layered { drawing: &drawing, visible: &[], skip: vec![] }];
                let list = plan::sheets(&s, &parts, &[]).map_err(crate::task::fault)?;
                let mut pdf = Pdf::default();
                plan::draw(&mut pdf, &s, &words, &parts, &list, vec![]);
                let pages = pdf.pages();
                write(&path, pdf, &s.title)?;
                Ok(json!({ "pages": pages, "scale": s.scale }))
            }
        }
    }

    /// Katmandaki kapalı çizgiler: ad, kot, birden çok kot yazılmışsa hepsi.
    fn collected(&self, layer: &str, prefix: Option<String>) -> Result<Value, TaskError> {
        let list = self.levelled(layer, prefix.clone());
        let e = self.editor();
        let mut land = Land { editor: &e, arcs: Arcs::default() };
        let texts: Vec<(P2, String)> = e.on_layers(&[]).into_iter().filter_map(|i| land.text(i)).map(|t| (t.1, t.2)).collect();
        let mut out = vec![];
        for (n, (id, levels)) in list.shapes.iter().enumerate() {
            let Some(ring) = land.outline(*id).and_then(|r| pegax_calc::raster::ring(&r)) else { continue };
            // adı: içindeki, kot olmayan ilk yazı; köşesi de tabana en yakın olan
            let name = texts
                .iter()
                .filter(|t| inside(&ring, t.0))
                .find(|t| !crate::layers::is_level(&t.1) && crate::layers::level_of(&t.1.replace('_', " "), prefix.as_deref()).is_none())
                .map(|t| t.1.replace('_', " "));
            let level = (levels.len() == 1).then(|| levels[0]);
            out.push(json!({
                "id": id, "name": name.unwrap_or_else(|| (n + 1).to_string()), "area": signed_area(&ring).abs(), "ring": ring, "level": level, "levels": levels,
            }));
        }
        Ok(json!({ "prefix": list.prefix, "prefixes": list.prefixes, "repeated": list.repeated, "areas": out }))
    }
}

/// Nesnenin köşeleri (kotsuzsa NaN) ve kapalı olup olmadığı; yaylar 2 cm sehimle kirişlere bölünür.
fn course(e: &Editor, i: u32) -> Option<(Vec<[f64; 3]>, bool)> {
    const SAG: f64 = 0.02;
    let doc = e.doc();
    if i as usize >= doc.entities.len() {
        return None;
    }
    let item = doc.entities.get(i as usize);
    let count = |el: &El| if matches!(el, El::Arc(_)) { 720 } else { 1 };
    let mut l: Vec<[f64; 3]> = vec![];
    if let Some((corners, path)) = crate::points::line(&item) {
        // çizginin kendi köşeleri kalır, yayların ara noktaları seyrekleşir
        let mut from = 0;
        for c in corners.iter().skip(1).chain(corners.first().filter(|_| path.len() > corners.len() || path.first() == path.last())) {
            let Some(k) = path.iter().skip(from + 1).position(|p| p[0] == c[0] && p[1] == c[1]).map(|k| from + 1 + k) else { continue };
            l.pop();
            l.extend(thinned(&path[from..=k], SAG));
            from = k;
        }
    } else if matches!(
        item.kind(),
        pegax_model::Kind::Circle | pegax_model::Kind::Arc | pegax_model::Kind::Ellipse | pegax_model::Kind::Spline
    ) {
        for p in prims::of(doc, i as usize) {
            let Prim::Curve { el, .. } = p else { continue };
            let part: Vec<[f64; 3]> =
                (0..=count(&el)).map(|k| el.at(f64::from(k) / f64::from(count(&el)))).map(|p| [p[0], p[1], f64::NAN]).collect();
            l.pop();
            l.extend(part);
        }
        // tam dairede iki uç aynı yerdedir: ortasından bölünür
        let k = l.len() / 2;
        if k > 0 {
            let tail = thinned(&l[k..], SAG);
            l.truncate(k + 1);
            l = thinned(&l, SAG);
            l.pop();
            l.extend(tail);
        }
    }
    l.dedup_by(|a, b| hypot(a[0] - b[0], a[1] - b[1]) < 1e-6);
    let ends = |l: &[[f64; 3]]| hypot(l[0][0] - l[l.len() - 1][0], l[0][1] - l[l.len() - 1][1]) < 1e-3;
    let closed = l.len() > 3 && ends(&l);
    if closed {
        l.pop();
    }
    (l.len() > 1 && l.iter().all(|p| p[0].is_finite() && p[1].is_finite())).then_some((l, closed))
}
/// Uçları birleşen açık çizgileri birbirine bağlar; başa dönen kapanır.
fn joined(list: Vec<(Vec<[f64; 3]>, bool)>) -> Vec<(Vec<[f64; 3]>, bool)> {
    let (mut out, mut open): (Vec<_>, Vec<_>) = list.into_iter().partition(|l| l.1);
    let near = |a: [f64; 3], b: [f64; 3]| hypot(a[0] - b[0], a[1] - b[1]) < 0.01;
    while !open.is_empty() {
        let (mut l, _) = open.remove(0);
        // çizginin yönü ilk seçilenindir
        'more: loop {
            for k in 0..open.len() {
                let (a, b) = (open[k].0[0], open[k].0[open[k].0.len() - 1]);
                let (first, last) = (l[0], l[l.len() - 1]);
                let at_end = near(last, a) || near(last, b);
                if !at_end && !near(first, a) && !near(first, b) {
                    continue;
                }
                let (mut m, _) = open.remove(k);
                if (at_end && !near(last, a)) || (!at_end && !near(first, b)) {
                    m.reverse();
                }
                let (mut head, tail) = if at_end { (l, m) } else { (m, l) };
                // birleşen köşenin kotu, hangisinde varsa ondandır
                let z = head.pop().map_or(f64::NAN, |p| p[2]);
                let from = head.len();
                head.extend(tail);
                if head[from][2].is_nan() {
                    head[from][2] = z;
                }
                l = head;
                continue 'more;
            }
            break;
        }
        let closed = l.len() > 3 && near(l[0], l[l.len() - 1]);
        if closed {
            l.pop();
        }
        out.push((l, closed));
    }
    out
}

fn write(path: &std::path::Path, pdf: Pdf, title: &str) -> Result<(), TaskError> {
    let bytes = pdf.finish(title);
    pegax_io::replace(path, |f| std::io::Write::write_all(f, &bytes)).map_err(|e| TaskError::new("save_io", e))
}

fn answer(d: &Solved, s: &DigSettings) -> Value {
    let b = d.bounds();
    let v = view(if s.parcel.ring.is_empty() { b } else { box_of([[b[0], b[1]], [b[2], b[3]]].iter().chain(&s.parcel.ring)) });
    let base = around(&d.ground, v);
    let shown: Vec<_> = (1..=d.dig.surfaces.len()).map(|i| base.map(|k| d.at(base.center(k))[i])).collect();
    let old = contours(&base, None);
    // hattın kesiti eksenine diktir
    let across = s.stages.iter().flat_map(|q| &q.stage.areas).find(|a| a.kind.runs() && a.path.len() > 1).map(|a| {
        let k = (a.path.len() - 2) / 2;
        let (p, q) = (a.path[k], a.path[k + 1]);
        let l = hypot(q[0] - p[0], q[1] - p[1]).max(1e-9);
        let (c, n) = ([(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0], [(p[1] - q[1]) / l, (q[0] - p[0]) / l]);
        // kesit şev uçlarını 3 m geçer
        let far = d.mouths().flatten().chain(d.dig.stages.iter().flat_map(|s| &s.parts).flat_map(|p| &p.base));
        let along = |v: &P2| ((v[0] - c[0]) * n[1] - (v[1] - c[1]) * n[0]).abs();
        let h = far.filter(|v| along(v) < 5.0).map(|v| ((v[0] - c[0]) * n[0] + (v[1] - c[1]) * n[1]).abs()).fold(5.0, f64::max) + 3.0;
        [[c[0] + n[0] * h, c[1] + n[1] * h], [c[0] - n[0] * h, c[1] - n[1] * h]]
    });
    let ends = s.section.or(across).unwrap_or([[b[0] - 3.0, (b[1] + b[3]) / 2.0], [b[2] + 3.0, (b[1] + b[3]) / 2.0]]);
    let step = ((b[2] - b[0]) + (b[3] - b[1])) / 120.0;
    let stages: Vec<Value> = d
        .dig
        .stages
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let parts: Vec<Value> = r
                .parts
                .iter()
                .map(|p| {
                    let mut v = json!(p);
                    let h: Vec<_> = p.mouth.iter().flat_map(|l| if p.base.is_empty() { vec![] } else { hatch(l, &p.base, step) }).collect();
                    // dolgunun taraması ayrı renktedir
                    let (up, down): (Vec<_>, Vec<_>) = h.into_iter().partition(|l| {
                        let z = d.at([(l[0][0] + l[1][0]) / 2.0, (l[0][1] + l[1][1]) / 2.0]);
                        z[i + 1] > z[i]
                    });
                    v["hatch"] = json!(down);
                    v["hatchFill"] = json!(up);
                    v["mouth"] = json!(p.mouth.iter().map(|l| simplify(l, 0.01)).collect::<Vec<_>>());
                    v
                })
                .collect();
            json!({ "cut": r.cut, "fill": r.fill, "common": r.common, "soils": r.soils, "structure": r.structure, "parts": parts })
        })
        .collect();
    json!({
        "stages": stages, "view": v, "cell": d.dig.ground.cell, "ground": raster(&base), "surfaces": shown.iter().map(raster).collect::<Vec<_>>(),
        "old": lines(&old), "new": shown.iter().map(|r| lines(&contours(r, Some(old.0)))).collect::<Vec<_>>(),
        "section": { "ends": ends, "rows": d.section(ends) },
    })
}

/// Plan: tabanlar, şev üstleri ve taraması, kotlar, çizelge.
fn picture(pen: &mut Pen, d: &Solved, s: &DigSettings, sheet: &Sheet) {
    let b = d.bounds();
    let step = ((b[2] - b[0]) + (b[3] - b[1])) / 120.0;
    for (i, r) in d.dig.stages.iter().enumerate() {
        for (k, p) in r.parts.iter().enumerate() {
            let area = s.stages[i].stage.areas.get(k);
            let z = |q: P2| d.at(q)[i + 1];
            if let Some(a) = area.filter(|a| !a.kind.runs()) {
                let level = a.level_at(a.ring[0]);
                pen.path(if a.kind == Kind::Platform { "PLATFORM" } else { "TEMEL" }, &a.ring, true, |q| a.level_at(q));
                pen.path("TABAN", &p.base, true, |q| a.level_at(q) - a.lean);
                a.steps.iter().for_each(|t| pen.path("KADEME", &t.ring, true, |_| t.level.unwrap_or(level)));
                let c = box_of(&a.ring);
                let flat = a.ring.iter().all(|q| a.level_at(*q) == level);
                let text = [a.name.clone(), if flat { format!("{level:.2}") } else { String::new() }];
                if !flat {
                    // köşe kotları köşelerinde
                    a.ring.iter().for_each(|q| pen.notes(*q, height(&a.ring) * 0.8, &[format!("{:.2}", a.level_at(*q))]));
                }
                pen.notes([(c[0] + c[2]) / 2.0, (c[1] + c[3]) / 2.0], height(&a.ring) * 1.6, &text);
                p.mouth.iter().flat_map(|l| hatch(l, &p.base, step)).for_each(|l| pen.path("TARAMA", &l, false, z));
                for (e, ..) in &p.shored {
                    let n = p.base.len();
                    pen.path("IKSA", &[p.base[*e], p.base[(e + 1) % n]], false, |q| a.level_at(q) - a.lean);
                }
            } else if let Some(a) = area {
                let line: Vec<P2> = a.path.iter().map(|p| [p[0], p[1]]).collect();
                pen.path(if a.kind == Kind::Line { "HAT" } else { "HENDEK" }, &line, false, |q| a.level_at(q));
                if a.kind == Kind::Line {
                    pen.path("TABAN", &p.base, true, |q| a.level_at(q) - a.lean);
                    p.mouth.iter().flat_map(|l| hatch(l, &p.base, step)).for_each(|l| pen.path("TARAMA", &l, false, z));
                }
            }
            p.mouth.iter().map(|l| simplify(l, 0.01)).for_each(|l| pen.path("UST", &l, l.first() == l.last(), |q| d.at(q)[i]));
        }
    }
    if !s.parcel.ring.is_empty() {
        pen.path("PARSEL", &s.parcel.ring, true, |_| 0.0);
    }
    // çizelge planın altında
    let h = hypot(b[2] - b[0], b[3] - b[1]) / 70.0;
    let mut y = b[1].min(box_of(s.parcel.ring.iter().chain([&[b[0], b[1]]]))[1]) - 3.0 * h;
    let widest = |k: usize| sheet.table.iter().filter_map(|r| r.get(k)).map(|c| c.chars().count()).max().unwrap_or(0) as f64;
    let count = sheet.table.iter().map(Vec::len).max().unwrap_or(0);
    let mut x = vec![b[0]];
    (0..count).for_each(|k| x.push(x[k] + (widest(k) + 2.0) * h * 0.85));
    let top = y;
    for r in &sheet.table {
        for (k, c) in r.iter().enumerate().filter(|c| !c.1.trim().is_empty()) {
            // ilk sütun sola, ötekiler sağa dayalı
            let (at, align) = if k == 0 { (x[0] + h * 0.5, 0) } else { (x[k + 1] - h * 0.5, 2) };
            pen.put("CIZELGE", Some(pegax_edit::text([at, y - 0.9 * h, 0.0], h, 0.0, c, [align, 2])));
        }
        pen.path("CIZELGE", &[[x[0], y - 1.8 * h], [x[count], y - 1.8 * h]], false, |_| 0.0);
        y -= 1.8 * h;
    }
    if count > 0 {
        pen.path("CIZELGE", &[[x[0], y], [x[count], y], [x[count], top], [x[0], top]], true, |_| 0.0);
    }
    for l in sheet.lines.iter().filter(|l| !l.trim().is_empty()) {
        y -= 1.8 * h;
        pen.put("YAZI", Some(pegax_edit::text([b[0], y, 0.0], h, 0.0, l, [0, 0])));
    }
}

#[derive(Serialize)]
struct StakePoint {
    name: String,
    area: String,
    /// `taban`, `ust` ya da hattın `eksen`i
    kind: &'static str,
    at: [f64; 3],
}
fn stakes(d: &Solved, s: &DigSettings, step: f64) -> Vec<StakePoint> {
    let mut out = vec![];
    for (i, r) in d.dig.stages.iter().enumerate() {
        for (a, p) in s.stages[i].stage.areas.iter().zip(&r.parts) {
            let mut put = |kind: &'static str, letter: char, points: Vec<[f64; 3]>| {
                for (n, at) in points.into_iter().filter(|p| !p[2].is_nan()).enumerate() {
                    out.push(StakePoint {
                        name: format!("{}-{letter}{}", a.name.replace(' ', "_"), n + 1),
                        area: a.name.clone(),
                        kind,
                        at,
                    });
                }
            };
            if a.kind == Kind::Trench {
                put("taban", 'T', a.axis());
                continue;
            }
            if a.kind == Kind::Line {
                put("eksen", 'E', a.axis());
            }
            put("taban", 'T', p.base.iter().map(|q| [q[0], q[1], a.level_at(*q) - a.lean]).collect());
            // şev üstü: tabanın köşelerinin karşısı ve istenirse aradaki noktalar
            let mut top: Vec<P2> = vec![];
            for l in &p.mouth {
                let n = p.base.len();
                let corners = simplify(l, 0.05);
                let mut take = |q: P2| {
                    if top.iter().all(|t| dist(*t, q) > 0.05) {
                        top.push(q);
                    }
                };
                for e in 0..n {
                    let u = p.base[e];
                    // köşeye en yakın üst nokta, bu çizginin tabanın bu köşesine düştüğü yerdeyse
                    let q = nearest(l, u).0;
                    if nearest(&p.base, q).0 == u || corners.len() > 1 {
                        take(q);
                    }
                }
                if step > 0.0 {
                    let mut left = step;
                    for w in l.windows(2) {
                        let len = dist(w[0], w[1]);
                        while left < len {
                            take([w[0][0] + (w[1][0] - w[0][0]) * left / len, w[0][1] + (w[1][1] - w[0][1]) * left / len]);
                            left += step;
                        }
                        left -= len;
                    }
                }
            }
            put("ust", 'U', top.into_iter().map(|q| [q[0], q[1], d.at(q)[i]]).collect());
        }
    }
    out
}

/// Zemin ve kazıdan tek yüzey, `most` düşey sapmayla sadeleştirilmiş; sadeleşmeden önceki üçgen sayısı ve gerçek en büyük sapma.
fn model(d: &Solved, most: f64) -> Option<(Tin, usize, f64)> {
    let last = |p: P2| *d.at(p).last().expect("zemin");
    let b = view(d.bounds());
    let mut p: Vec<[f64; 3]> = vec![];
    let mut breaks = vec![];
    // çizgide yalnız yönü ya da eğimi değiştiren noktalar kalır
    let mut chain = |p: &mut Vec<[f64; 3]>, l: &[P2], closed: bool, z: &dyn Fn(P2) -> f64| {
        let mut l: Vec<[f64; 3]> = l.iter().map(|q| [q[0], q[1], z(*q)]).filter(|q| !q[2].is_nan()).collect();
        if closed {
            l.extend(l.first().copied());
        }
        let l = thinned(&l, most / 2.0);
        breaks.extend((1..l.len()).map(|i| [p.len() + i - 1, p.len() + i]));
        p.extend(l);
    };
    for part in d.dig.stages.iter().flat_map(|s| &s.parts) {
        let r = &part.base;
        // dik kenarda üst ve alt aynı yerde olamaz: üst 1 cm dışarıdadır
        for (by, grown) in [(-0.001, 0.0), (0.0, 0.01)] {
            if let Some(l) = pit::grow(r, grown).filter(|_| !r.is_empty()) {
                let l: Vec<P2> = l
                    .iter()
                    .zip(l.iter().cycle().skip(1))
                    .flat_map(|(u, v)| {
                        let n = (dist(*u, *v) / 1.0).ceil().max(1.0) as usize;
                        (0..n)
                            .map(|i| i as f64 / n as f64)
                            .map(|t| [u[0] + (v[0] - u[0]) * t, u[1] + (v[1] - u[1]) * t])
                            .collect::<Vec<_>>()
                    })
                    .collect();
                let c = l.iter().fold([0.0; 2], |s, q| [s[0] + q[0] / l.len() as f64, s[1] + q[1] / l.len() as f64]);
                chain(&mut p, &l, true, &|q| {
                    let k = by / dist(q, c).max(1e-6);
                    last([q[0] + (q[0] - c[0]) * k, q[1] + (q[1] - c[1]) * k])
                });
            }
        }
        for l in part.mouth.iter().map(|l| simplify(l, 0.005)).filter(|l| l.len() > 1) {
            let closed = l.first() == l.last();
            chain(&mut p, if closed { &l[..l.len() - 1] } else { &l }, closed, &last);
        }
    }
    // kazının içi ağdan, dışı zeminin kendi noktalarından
    let (before, after) = (&d.dig.ground, d.dig.surfaces.last()?);
    let stride = ((after.v.len() as f64 / 4_000.0).sqrt().ceil() as usize).max(1);
    for j in (0..after.ny).step_by(stride) {
        for i in (0..after.nx).step_by(stride) {
            let k = j * after.nx + i;
            if (after.v[k] - before.v[k]).abs() > 1e-6 {
                let c = after.center(k);
                p.push([c[0], c[1], after.v[k]]);
            }
        }
    }
    let m = &d.ground.m;
    for v in 0..m.x.len() {
        let q = m.world(v);
        if q[0] > b[0] && q[0] < b[2] && q[1] > b[1] && q[1] < b[3] && (last([q[0], q[1]]) - q[2]).abs() < 1e-6 {
            p.push(q);
        }
    }
    for k in 0..40 {
        let t = (k % 10) as f64 / 10.0;
        let (w, h) = (b[2] - b[0], b[3] - b[1]);
        let q = [[b[0] + w * t, b[1]], [b[2], b[1] + h * t], [b[2] - w * t, b[3]], [b[0], b[3] - h * t]][k / 10];
        p.push([q[0], q[1], d.z(q)]);
    }
    let flat = |i: usize| [p[i][0], p[i][1]];
    let fixed = Fixed::new(breaks.iter().map(|b: &[usize; 2]| [flat(b[0]), flat(b[1])]));
    let s = surface::build(&p, &breaks, None, 0.0, "KAZI").surface?;
    let (out, far) = shape::simplify(&s, most, &fixed)?;
    Some((Tin::new(out.to_tin()?), s.tri.len(), far))
}

/// Çizgiden (kotuyla) en çok `by` ayrılan sadeleşmiş çizgi; uçlar kalır.
fn thinned(l: &[[f64; 3]], by: f64) -> Vec<[f64; 3]> {
    if l.len() < 3 {
        return l.to_vec();
    }
    let mut keep = vec![false; l.len()];
    let mut todo = vec![(0, l.len().saturating_sub(1))];
    while let Some((a, b)) = todo.pop() {
        (keep[a], keep[b]) = (true, true);
        let (p, q) = (l[a], l[b]);
        let d = [0, 1, 2].map(|k| q[k] - p[k]);
        let len = d[0] * d[0] + d[1] * d[1];
        let off = |v: &[f64; 3]| {
            let t = if len > 0.0 { ((v[0] - p[0]) * d[0] + (v[1] - p[1]) * d[1]) / len } else { 0.0 };
            hypot(v[0] - p[0] - d[0] * t, v[1] - p[1] - d[1] * t).max((v[2] - p[2] - d[2] * t).abs())
        };
        let far = (a + 1..b).map(|i| (off(&l[i]), i)).max_by(|x, y| x.0.total_cmp(&y.0)).filter(|f| f.0 > by);
        if let Some((_, i)) = far {
            todo.extend([(a, i), (i, b)]);
        }
    }
    l.iter().zip(keep).filter(|k| k.1).map(|k| *k.0).collect()
}

/// Eşit aralıklı kesitler: önce doğu–batı (A), sonra kuzey–güney (B).
fn crosses(d: &Solved, s: &DigSettings, w: &Words) -> Result<Vec<Cross>, TaskError> {
    let b = box_of(d.mouths().flatten());
    if !(0.1..=1000.0).contains(&s.interval) || (b[2] - b[0] + b[3] - b[1]) / s.interval > SECTIONS as f64 {
        return Err(fault("site_many"));
    }
    let mut out: Vec<Cross> = vec![];
    for (k, letter, axis) in [(1, 'A', 'Y'), (0, 'B', 'X')] {
        let mut n = 0;
        for i in (b[k] / s.interval).floor() as i64 + 1.. {
            let at = i as f64 * s.interval;
            if at >= b[k + 2] {
                break;
            }
            let ends = if k == 1 { [[b[0] - 3.0, at], [b[2] + 3.0, at]] } else { [[at, b[1] - 3.0], [at, b[3] + 3.0]] };
            let rows = d.section(ends);
            let line = |k: usize| simplify(&rows.iter().map(|r| [r[0], r[k]]).collect::<Vec<_>>(), 1e-4);
            let (ground, design) = (line(1), line(d.dig.surfaces.len() + 1));
            let area = prism::between(&ground, &design);
            if area[0] + area[1] > 0.01 {
                n += 1;
                let name = format!("{letter}{n} · {axis} = {}", w.num(at, 2));
                out.push(Cross { name, ground, design, areas: [area[0], area[1], 0.0], ..Default::default() });
            }
        }
    }
    Ok(out)
}

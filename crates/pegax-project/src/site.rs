//! Toprak işi ekranları: yüzey kübajı, temel kazısı, platformlu arazi düzenleme. Zemin, arazi çalışmasınınkidir; sınır, temel ve
//! platformlar çizimdeki kapalı çizgilerden alınıp ayarlarda köşeleriyle saklanır.

use crate::cadastre::Land;
use crate::task::TaskError;
use crate::Work;
use pegax_cadastre::polygon::Arcs;
use pegax_calc::grading::{self, Fleet, Grading, Pad, Rules};
use pegax_calc::pit::{self, Berm, Input, Pit, Slope, Soil};
use pegax_calc::raster::{away, box_of, inside, signed_area, simplify, Raster, P2};
use pegax_geom::math::hypot;
use pegax_model::{Entity, Kind};
use pegax_plot::pdf::Pdf;
use pegax_plot::section::{self, Cross};
use pegax_plot::Words;
use pegax_terrain::Against;
use pegax_tin::analysis::suggest_interval;
use pegax_tin::prism::{self, Design};
use pegax_tin::Tin;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

/// Listelenen kapalı çizgi ve ad için bakılan yazı sayısı, en çok.
const SHAPES: usize = 2000;
const TEXTS: usize = 20_000;
/// Ekrana giden ağın hücresi ve üçgen kenarı, en çok.
const SHOWN: f64 = 30_000.0;
const EDGES: usize = 20_000;
/// Kesit setindeki kesit, en çok.
const SECTIONS: usize = 500;

/// Çizimden alınan kapalı çizgi.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Area {
    pub name: String,
    pub ring: Vec<P2>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct VolumeSettings {
    /// arazi çalışmasındaki karşılaştırma yüzeyi; değilse `level` kotunda yatay platform
    pub reference: bool,
    /// boşsa dengeli kot
    pub level: Option<f64>,
    pub area: Area,
    /// en kesit yönteminin aralığı, m
    pub step: f64,
    /// A–A'nın kuzey değeri; boşsa ortası
    pub section: Option<f64>,
}
impl Default for VolumeSettings {
    fn default() -> Self {
        VolumeSettings { reference: false, level: None, area: Area::default(), step: 10.0, section: None }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PitSettings {
    pub foundation: Area,
    pub parcel: Area,
    /// temel alt kotu; boşsa zeminin ortalamasından 3 m aşağısı
    pub level: Option<f64>,
    /// grobeton
    pub lean: f64,
    /// çalışma boşluğu
    pub gap: f64,
    pub slope: f64,
    pub berm: bool,
    pub berm_height: f64,
    pub berm_width: f64,
    pub upper: f64,
    pub borehole: String,
    pub soils: Vec<Soil>,
    /// A–A'nın kuzeyi, B–B'nin doğusu; boşsa temelin ortası
    pub sections: [Option<f64>; 2],
    /// kesit setinin aralığı, m
    pub interval: f64,
}
impl Default for PitSettings {
    fn default() -> Self {
        PitSettings {
            foundation: Area::default(),
            parcel: Area::default(),
            level: None,
            lean: 0.1,
            gap: 1.0,
            slope: 1.0,
            berm: true,
            berm_height: 2.5,
            berm_width: 1.5,
            upper: 1.5,
            borehole: String::new(),
            // sınıf adları arayüzden yazılır
            soils: vec![],
            sections: [None; 2],
            interval: 5.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Platform {
    pub name: String,
    pub ring: Vec<P2>,
    pub z: Option<f64>,
    /// akış yönü, kuzeyden saat yönünde derece
    pub fall: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Alternative {
    pub name: String,
    pub pads: Vec<Platform>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GradingSettings {
    pub pads: Vec<Platform>,
    pub parcel: Area,
    pub cut: f64,
    pub fill: f64,
    /// platformun drenaj eğimi, %
    pub drain: f64,
    /// şantiye girişi; boşsa parselin güney kenarının ortası
    pub gate: Option<P2>,
    pub section: Option<f64>,
    pub excavators: f64,
    pub rate: f64,
    pub hours: f64,
    pub capacity: f64,
    pub swell: f64,
    /// kamyonun yükleme ve boşaltması (dk), hızı (km/sa)
    pub fixed: f64,
    pub speed: f64,
    pub alternatives: Vec<Alternative>,
}
impl Default for GradingSettings {
    fn default() -> Self {
        GradingSettings {
            pads: vec![],
            parcel: Area::default(),
            cut: 1.0,
            fill: 1.5,
            drain: 1.0,
            gate: None,
            section: None,
            excavators: 1.0,
            rate: 80.0,
            hours: 8.0,
            capacity: 15.0,
            swell: 1.25,
            fixed: 6.0,
            speed: 15.0,
            alternatives: vec![],
        }
    }
}

/// Çizime işleme: katmanların ön adı ve sonuç yazısının satırları.
#[derive(Clone, Debug, Deserialize)]
pub struct Draw {
    pub layer: String,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Job {
    /// çizimdeki kapalı çizgiler
    Shapes,
    Volume {
        settings: VolumeSettings,
        draw: Option<Draw>,
    },
    Pit {
        settings: PitSettings,
        draw: Option<Draw>,
    },
    /// `fast`: sürüklerken kaba ağ
    Grading {
        settings: GradingSettings,
        fast: bool,
        draw: Option<Draw>,
    },
    /// kazıyı dolguya eşitleyen kot farkı
    Balance {
        settings: GradingSettings,
    },
    /// temel kazısının en kesit paftaları
    Sections {
        settings: PitSettings,
        sheet: Box<pegax_plot::Settings>,
        words: Box<Words>,
        path: PathBuf,
    },
}

pub(crate) fn fault(code: &'static str) -> TaskError {
    TaskError::new(code, "")
}

/// Küçük uçlu f32 dizisinin base64'ü; NaN boşluktur.
fn packed(v: &[f64]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = v.iter().flat_map(|v| (*v as f32).to_le_bytes()).collect();
    let mut out = String::with_capacity(bytes.len() * 4 / 3 + 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        (0..4).for_each(|k| out.push(if k <= c.len() { SET[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' }));
    }
    out
}
pub(crate) fn raster(r: &Raster) -> Value {
    json!({ "origin": r.origin, "cell": r.cell, "nx": r.nx, "ny": r.ny, "data": packed(&r.v) })
}

/// Eşyükselti çizgileri: aralık ve (kot, çizgi) listesi. `interval` boşsa kot farkından.
pub(crate) fn contours(r: &Raster, interval: Option<f64>) -> (f64, Vec<(f64, Vec<P2>)>) {
    let known = || r.v.iter().copied().filter(|v| !v.is_nan());
    let (lo, hi) = (known().fold(f64::INFINITY, f64::min), known().fold(f64::NEG_INFINITY, f64::max));
    if lo > hi {
        return (1.0, vec![]);
    }
    let step = interval.unwrap_or_else(|| suggest_interval(hi - lo));
    let levels = ((lo / step).ceil() as i64..=(hi / step).floor() as i64).take(200).map(|k| k as f64 * step);
    (step, levels.flat_map(|z| r.contour(z).into_iter().map(move |l| (z, l))).collect())
}
pub(crate) fn lines(c: &(f64, Vec<(f64, Vec<P2>)>)) -> Value {
    json!({ "interval": c.0, "lines": c.1.iter().map(|(z, l)| json!({ "z": z, "points": l })).collect::<Vec<_>>() })
}
pub(crate) fn view(b: [f64; 4]) -> [f64; 4] {
    let by = 0.08 * (b[2] - b[0]).max(b[3] - b[1]);
    [b[0] - by, b[1] - by, b[2] + by, b[3] + by]
}
/// Ekranda gösterilen yerin zemini.
pub(crate) fn around(g: &Tin, b: [f64; 4]) -> Raster {
    let cell = ((b[2] - b[0]) * (b[3] - b[1]) / SHOWN).sqrt();
    Raster::new(b, cell).fill(|p| g.z_at(p[0], p[1]))
}
fn mean(g: &Tin, ring: &[P2]) -> Option<f64> {
    // en alçak kottan yukarısı: büyük kotla çarpımda basamak yitmesin
    let low = g.min[2];
    let v = prism::volume(g, Design::Level(low), Some(ring));
    (v.area > 0.0).then_some(low + (v.cut - v.fill) / v.area)
}

pub(crate) struct Pen<'a> {
    pub name: &'a str,
    pub out: Vec<Entity>,
}
impl Pen<'_> {
    pub fn put(&mut self, kind: &str, e: Option<Entity>) {
        self.out.extend(e.map(|mut e| {
            e.layer = Some(format!("{}_{kind}", self.name));
            e
        }));
    }
    pub fn path(&mut self, kind: &str, p: &[P2], closed: bool, z: impl Fn(P2) -> f64) {
        let known = |z: f64| if z.is_nan() { 0.0 } else { z };
        let v: Vec<[f64; 4]> = p.iter().map(|q| [q[0], q[1], known(z(*q)), 0.0]).collect();
        self.put(kind, pegax_edit::path(&v, closed));
    }
    /// Alt alta satırlar, `at` ortalarında.
    pub fn notes(&mut self, at: P2, h: f64, lines: &[String]) {
        for (i, l) in lines.iter().enumerate().filter(|l| !l.1.trim().is_empty()) {
            let y = at[1] + h * 1.7 * ((lines.len() - 1) as f64 / 2.0 - i as f64);
            self.put("YAZI", Some(pegax_edit::text([at[0], y, 0.0], h, 0.0, l, [1, 2])));
        }
    }
}
/// Çizimin boyuna uygun yazı yüksekliği.
pub(crate) fn height(ring: &[P2]) -> f64 {
    let b = box_of(ring);
    (hypot(b[2] - b[0], b[3] - b[1]) / 60.0).clamp(0.1, 20.0)
}

impl PitSettings {
    fn slope(&self) -> Slope {
        let berm = Berm { height: self.berm_height, width: self.berm_width, slope: self.upper };
        Slope { slope: self.slope, berm: self.berm.then_some(berm) }
    }
    fn solve(&self, g: &Tin) -> Result<(f64, Pit), TaskError> {
        pegax_calc::raster::ring(&self.foundation.ring).ok_or_else(|| fault("site_shape"))?;
        let level = match self.level {
            Some(z) => z,
            None => mean(g, &self.foundation.ring).map(|z| ((z - 3.0) * 10.0).round() / 10.0).ok_or_else(|| fault("site_ground"))?,
        };
        let parcel = (!self.parcel.ring.is_empty()).then_some(&self.parcel.ring[..]);
        let input = Input {
            foundation: &self.foundation.ring,
            bottom: level - self.lean,
            gap: self.gap,
            slope: self.slope(),
            soils: &self.soils,
            parcel,
        };
        let p = pit::solve(|x, y| g.z_at(x, y), &input).map_err(|f| match f {
            pit::Fault::Invalid => fault("invalid"),
            pit::Fault::Shape => fault("site_shape"),
            pit::Fault::Ground => fault("site_ground"),
            pit::Fault::Open => fault("site_open"),
        })?;
        Ok((level, p))
    }
    /// Kazının ve parselin kutusu.
    fn bounds(&self, p: &Pit) -> [f64; 4] {
        box_of(p.base.iter().chain(&self.parcel.ring).chain(p.mouth.iter().flatten()))
    }
}

impl GradingSettings {
    fn rules(&self) -> Rules {
        Rules { cut: self.cut, fill: self.fill, drain: self.drain / 100.0 }
    }
    /// Kotu yazılmamış platform, altındaki zeminin ortalamasındadır.
    fn pads(&self, g: &Tin) -> Result<Vec<Pad>, TaskError> {
        let level = |p: &Platform| p.z.or_else(|| mean(g, &p.ring).map(|z| (z * 10.0).round() / 10.0)).ok_or_else(|| fault("site_ground"));
        self.pads.iter().map(|p| Ok(Pad { ring: p.ring.clone(), z: level(p)?, fall: p.fall })).collect()
    }
    fn fleet(&self) -> Result<Fleet, TaskError> {
        let v = [self.excavators, self.rate, self.hours, self.capacity, self.swell, self.speed];
        if !v.iter().all(|v| v.is_finite() && *v > 0.0) || !(self.fixed.is_finite() && self.fixed >= 0.0) {
            return Err(fault("invalid"));
        }
        let [excavators, rate, hours, capacity, swell, speed] = v;
        Ok(Fleet { excavators, rate, hours, capacity, swell, fixed: self.fixed, speed })
    }
}
fn grading_fault(f: grading::Fault) -> TaskError {
    match f {
        grading::Fault::Invalid => fault("invalid"),
        grading::Fault::Pad(i) => TaskError::new("site_pad", i + 1),
        grading::Fault::Ground => fault("site_ground"),
        grading::Fault::Open => fault("site_open"),
    }
}

impl Work {
    pub(crate) fn site(&self, job: Job) -> Result<Value, TaskError> {
        if matches!(job, Job::Shapes) {
            return Ok(self.shapes());
        }
        let g = self.current_terrain().ground().ok_or_else(|| fault("site_no_ground"))?;
        match job {
            Job::Shapes => unreachable!("yukarıda"),
            Job::Volume { settings, draw } => self.volume(&g, &settings, draw),
            Job::Pit { settings, draw } => self.pit(&g, &settings, draw),
            Job::Grading { settings, fast, draw } => self.grading(&g, &settings, fast, draw),
            Job::Balance { settings } => {
                let by = grading::balance(|x, y| g.z_at(x, y), &settings.pads(&g)?, settings.rules()).map_err(grading_fault)?;
                Ok(json!({ "by": by }))
            }
            Job::Sections { settings, sheet, words, path } => {
                let list = pit_sections(&g, &settings, &words)?;
                if !sheet.valid() {
                    return Err(fault("invalid"));
                }
                let mut pdf = Pdf::default();
                let large = section::cross(&mut pdf, &sheet, &words, &list);
                let pages = pdf.pages();
                let bytes = pdf.finish(&sheet.title);
                pegax_io::replace(&path, |f| std::io::Write::write_all(f, &bytes)).map_err(|e| TaskError::new("save_io", e))?;
                Ok(json!({ "pages": pages, "sections": list.len(), "large": large }))
            }
        }
    }

    pub(crate) fn commit(&self, name: &str, build: impl FnOnce(&mut Pen)) -> Result<(), TaskError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(fault("invalid"));
        }
        let mut pen = Pen { name, out: vec![] };
        build(&mut pen);
        self.editor().commit(vec![], &pen.out)?;
        Ok(())
    }

    /// Kapalı çizgiler, büyükten küçüğe; adı, içine düşen yazıdır (birden çoksa en büyüğü).
    fn shapes(&self) -> Value {
        let e = self.editor();
        let mut land = Land { editor: &e, arcs: Arcs::default() };
        let doc = e.doc();
        let layer = |i: u32| doc.name(doc.entities.get(i as usize).layer()).unwrap_or_default().to_owned();
        let mut list: Vec<(String, Vec<P2>, f64, String, f64)> = vec![];
        let mut texts = vec![];
        for i in e.on_layers(&[]) {
            match doc.entities.get(i as usize).kind() {
                Kind::LwPolyline | Kind::Polyline => {
                    let ring = land.outline(i).filter(|r| signed_area(r).abs() >= 1.0);
                    list.extend(ring.map(|r| (layer(i), signed_area(&r).abs(), r)).map(|(l, a, r)| (l, r, a, String::new(), 0.0)));
                }
                Kind::Text | Kind::MText if texts.len() < TEXTS => {
                    texts.extend(land.text(i).map(|t| (t.1, t.2, doc.entities.get(i as usize).f()[3], layer(i))))
                }
                _ => {}
            }
        }
        list.sort_by(|a, b| b.2.total_cmp(&a.2));
        let more = list.len() > SHAPES;
        list.truncate(SHAPES);
        let boxes: Vec<[f64; 4]> = list.iter().map(|s| box_of(&s.1)).collect();
        for (at, text, h, own) in texts {
            let within = |b: &[f64; 4]| at[0] >= b[0] && at[0] <= b[2] && at[1] >= b[1] && at[1] <= b[3];
            // en küçük kapsayan (liste büyükten küçüğe), önce yazıyla aynı katmandakiler
            let holds: Vec<usize> = (0..list.len()).rev().filter(|k| within(&boxes[*k]) && inside(&list[*k].1, at)).collect();
            let k = holds.iter().find(|k| list[**k].0 == own).or(holds.first()).copied();
            if let Some(s) = k.map(|k| &mut list[k]).filter(|s| h > s.4) {
                (s.3, s.4) = (text, h);
            }
        }
        let one = |s: (String, Vec<P2>, f64, String, f64)| json!({ "layer": s.0, "ring": s.1, "area": s.2, "name": s.3 });
        json!({ "shapes": list.into_iter().map(one).collect::<Vec<_>>(), "more": more })
    }

    fn volume(&self, g: &Arc<Tin>, s: &VolumeSettings, draw: Option<Draw>) -> Result<Value, TaskError> {
        if !(0.1..=1000.0).contains(&s.step) || s.level.is_some_and(|z| !z.is_finite()) {
            return Err(fault("invalid"));
        }
        let ring = pegax_calc::raster::ring(&s.area.ring).ok_or_else(|| fault("site_shape"))?;
        let balanced = mean(g, &ring).ok_or_else(|| fault("site_ground"))?;
        let other = if s.reference { Some(self.terrain().against().ok_or_else(|| fault("site_reference"))?) } else { None };
        let level = match &other {
            Some(Against::Level(z)) => *z,
            _ => s.level.unwrap_or((balanced * 100.0).round() / 100.0),
        };
        let design = match &other {
            Some(Against::Surface(t)) => Design::Surface(t),
            _ => Design::Level(level),
        };
        let v = prism::volume(g, design, Some(&ring));
        let b = box_of(&ring);
        let (sections, count) = prism::by_sections(g, design, Some(&ring), 0.0, s.step.max((b[3] - b[1]) / 5000.0));
        let y = s.section.unwrap_or((b[1] + b[3]) / 2.0).clamp(b[1], b[3]);
        let by = 0.03 * (b[2] - b[0]);
        let c = prism::section(g, design, Some(&ring), [b[0] - by, y], [b[2] + by, y]);
        let shown = around(g, b);
        let diff = shown.map(|k| {
            let p = shown.center(k);
            if inside(&ring, p) {
                shown.v[k] - design.z_at(p[0], p[1])
            } else {
                f64::NAN
            }
        });
        if let Some(d) = draw {
            let z = |p: P2| design.z_at(p[0], p[1]);
            self.commit(&d.layer, |pen| {
                pen.path("SINIR", &ring, true, z);
                v.zero.iter().for_each(|l| pen.path("SIFIR", &simplify(l, 0.005), false, z));
                pen.path("KESIT", &c.ends, false, |_| 0.0);
                pen.notes([(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0], height(&ring), &d.lines);
            })?;
        }
        Ok(json!({
            "ring": ring, "area": signed_area(&ring), "level": level, "surface": matches!(design, Design::Surface(_)), "balanced": balanced,
            "cut": v.cut, "fill": v.fill, "cutArea": v.cut_area, "fillArea": v.fill_area, "covered": v.area,
            "zero": v.zero.iter().map(|l| simplify(l, 0.005)).collect::<Vec<_>>(),
            "check": { "cut": sections[0], "fill": sections[1], "count": count },
            "section": { "at": y, "ends": c.ends, "ground": c.ground, "design": c.design, "cut": c.area[0], "fill": c.area[1] },
            "diff": raster(&diff), "mesh": mesh(g, &ring), "points": g.m.x.len(), "angle": smallest_angle(g),
        }))
    }

    fn pit(&self, g: &Arc<Tin>, s: &PitSettings, draw: Option<Draw>) -> Result<Value, TaskError> {
        let (level, p) = s.solve(g)?;
        let b = s.bounds(&p);
        let f = box_of(&s.foundation.ring);
        let at = [s.sections[0].unwrap_or((f[1] + f[3]) / 2.0), s.sections[1].unwrap_or((f[0] + f[2]) / 2.0)];
        let by = 0.05 * (b[2] - b[0]).max(b[3] - b[1]);
        let cuts = [[[b[0] - by, at[0]], [b[2] + by, at[0]]], [[at[1], b[1] - by], [at[1], b[3] + by]]];
        let ground = |x: f64, y: f64| g.z_at(x, y);
        let bottom = level - s.lean;
        let slope = s.slope();
        let sections = cuts.map(|l| json!({ "ends": l, "rows": pit::section(ground, &p.base, bottom, &slope, l) }));
        let z = |q: P2| (bottom + slope.rise(away(&p.base, q))).min(ground(q[0], q[1]).max(bottom));
        if let Some(d) = draw {
            self.commit(&d.layer, |pen| {
                pen.path("TEMEL", &s.foundation.ring, true, |_| level);
                pen.path("TABAN", &p.base, true, |_| bottom);
                p.mouth.iter().for_each(|l| pen.path("UST", l, l.first() == l.last(), |q| ground(q[0], q[1])));
                p.berms.iter().for_each(|l| pen.path("PALYE", l, l.first() == l.last(), |_| bottom + s.berm_height));
                p.hatch.iter().for_each(|l| pen.path("TARAMA", l, false, z));
                cuts.iter().for_each(|l| pen.path("KESIT", l, false, |_| 0.0));
                pen.notes([(f[0] + f[2]) / 2.0, (f[1] + f[3]) / 2.0], height(&s.foundation.ring), &d.lines);
            })?;
        }
        let shown = around(g, view(b));
        Ok(json!({
            "level": level, "bottom": bottom, "base": p.base, "volume": p.volume, "baseArea": p.base_area, "topArea": p.top_area, "depth": p.depth,
            "soils": p.soils, "cell": p.cell, "bermLength": p.berm_length, "mouth": p.mouth, "berms": p.berms, "hatch": p.hatch, "over": p.over,
            "clipped": p.clipped, "sections": sections, "at": at, "contours": lines(&contours(&shown, None)), "view": view(b),
        }))
    }

    fn grading(&self, g: &Arc<Tin>, s: &GradingSettings, fast: bool, draw: Option<Draw>) -> Result<Value, TaskError> {
        let fleet = s.fleet()?;
        let ground = |x: f64, y: f64| g.z_at(x, y);
        let pads = s.pads(g)?;
        let design = grading::Design::new(&pads, s.rules()).map_err(grading_fault)?;
        let parcel = (!s.parcel.ring.is_empty()).then_some(&s.parcel.ring[..]);
        let r: Grading = grading::solve(ground, &design, parcel, fast.then_some(20_000.0)).map_err(grading_fault)?;
        let core = Raster { v: vec![], ..r.ground.clone() };
        let end = [0, 1].map(|k| core.origin[k] + core.cell * [core.nx, core.ny][k] as f64);
        let b = box_of(s.parcel.ring.iter().chain([&core.origin, &end]));
        let gate = s.gate.unwrap_or([(b[0] + b[2]) / 2.0, parcel.map_or(b[1], |p| box_of(p)[1])]);
        let moves = grading::haul(&r.pads, gate);
        let work = grading::work(&fleet, &r, &moves);
        let y = s.section.unwrap_or((b[1] + b[3]) / 2.0);
        let v = view(b);
        let line = [[v[0], y], [v[2], y]];
        // gösterim ağı parseli de kaplar; kotlar yeniden okunur
        let base = around(g, v);
        let shown = base.map(|k| design.z_at(base.center(k), base.v[k]));
        let old = contours(&base, None);
        if let Some(d) = draw {
            let fine = contours(&r.design, Some(old.0));
            let z = |p: P2| design.z_at(p, ground(p[0], p[1]));
            // değişen yerin sınırı: şevlerin zemine değdiği çizgi
            let toe = r.design.map(|k| if r.design.v[k].is_nan() { f64::NAN } else { (r.design.v[k] - r.ground.v[k]).abs() - 0.005 });
            self.commit(&d.layer, |pen| {
                (0..pads.len()).for_each(|i| pen.path("PLATFORM", design.ring(i), true, |p| design.pad_z(i, p)));
                toe.contour(0.0).iter().for_each(|l| pen.path("SEV", l, false, |p| ground(p[0], p[1])));
                fine.1.iter().for_each(|(z, l)| pen.path("EGRI", l, false, |_| *z));
                r.walls.iter().for_each(|l| pen.path("ISTINAT", l, false, z));
                pen.path("KESIT", &line, false, |_| 0.0);
                for (i, p) in s.pads.iter().enumerate() {
                    let q = box_of(&p.ring);
                    let name = [p.name.clone(), format!("{:+.2}", pads[i].z)];
                    pen.notes([(q[0] + q[2]) / 2.0, (q[1] + q[3]) / 2.0], height(&p.ring), &name);
                }
                pen.notes([(b[0] + b[2]) / 2.0, v[1]], height(&[[b[0], b[1]], [b[2], b[3]]]), &d.lines);
            })?;
        }
        // simülasyon: gösterim ağındaki hacmin yüzdeleri, ağın kendi hacmiyle
        let stages = grading::Stages::new(&Grading { ground: base.clone(), design: shown.clone(), ..Default::default() });
        let one = base.cell * base.cell;
        let own = |sign: f64| base.v.iter().zip(&shown.v).map(|(a, b)| ((b - a) * sign).max(0.0)).sum::<f64>() * one;
        let scale = own(-1.0).max(own(1.0));
        let stages: Vec<_> = (0..=100).map(|i| stages.at(scale * i as f64 / 100.0)).collect();
        let piles: Vec<_> = r.pads.iter().map(|p| [p[0].volume, p[1].volume]).collect();
        let moves: Vec<_> =
            moves.iter().map(|m| json!({ "from": m.from, "to": m.to, "volume": m.volume, "length": m.length, "line": m.line })).collect();
        Ok(json!({
            "levels": pads.iter().map(|p| p.z).collect::<Vec<_>>(), "cut": r.cut, "fill": r.fill, "cutArea": r.cut_area, "fillArea": r.fill_area,
            "pads": piles, "areas": r.areas, "wall": { "height": r.wall[0], "length": r.wall[1], "lines": r.walls },
            "outside": { "area": r.outside[0], "height": r.outside[1] }, "overlap": r.overlap, "clipped": r.clipped, "cell": r.ground.cell,
            "moves": moves, "gate": gate, "view": v, "at": y,
            "work": { "daily": work.daily, "days": work.days, "trips": work.trips, "average": work.average, "cycle": work.cycle, "trucks": work.trucks },
            "section": { "ends": line, "rows": grading::section(ground, &design, line) },
            "ground": raster(&base), "design": raster(&shown), "old": lines(&old), "new": lines(&contours(&shown, Some(old.0))), "stages": stages,
        }))
    }
}

/// Kazıyı kesen eşit aralıklı kesitler: önce doğu–batı (A), sonra kuzey–güney (B).
fn pit_sections(g: &Tin, s: &PitSettings, w: &Words) -> Result<Vec<Cross>, TaskError> {
    let (level, p) = s.solve(g)?;
    let b = box_of(p.mouth.iter().flatten().chain(&p.base));
    if !(0.1..=1000.0).contains(&s.interval) || (b[2] - b[0] + b[3] - b[1]) / s.interval > SECTIONS as f64 {
        return Err(fault("site_many"));
    }
    let slope = s.slope();
    let mut out = vec![];
    for k in [1, 0] {
        let (lo, hi) = (b[k], b[k + 2]);
        let first = (lo / s.interval).floor() as i64 + 1;
        for i in first.. {
            let at = i as f64 * s.interval;
            if at >= hi {
                break;
            }
            let ends = if k == 1 { [[b[0] - 3.0, at], [b[2] + 3.0, at]] } else { [[at, b[1] - 3.0], [at, b[3] + 3.0]] };
            let rows = pit::section(|x, y| g.z_at(x, y), &p.base, level - s.lean, &slope, ends);
            let line = |k: usize| simplify(&rows.iter().map(|r| [r[0], r[k]]).collect::<Vec<_>>(), 1e-4);
            let (ground, design) = (line(1), line(2));
            let area = prism::between(&ground, &design);
            if area[0] > 0.0 {
                let n = out.iter().filter(|c: &&Cross| c.name.starts_with(if k == 1 { 'A' } else { 'B' })).count() + 1;
                let name = format!("{}{n} · {} = {}", if k == 1 { 'A' } else { 'B' }, if k == 1 { 'Y' } else { 'X' }, w.num(at, 2));
                out.push(Cross { name, ground, design, areas: [area[0], 0.0, 0.0], ..Default::default() });
            }
        }
    }
    Ok(out)
}

/// Sınırın içindeki üçgen kenarları (x, y, x, y); çoksa boş.
fn mesh(g: &Tin, ring: &[P2]) -> Vec<[f64; 4]> {
    let b = box_of(ring);
    let mut out = vec![];
    for k in 0..g.m.triangle_count() {
        let c = g.m.corners(k).map(|v| g.m.world(v));
        for (p, q) in [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])] {
            // ortak kenar bir kez
            if (p[0], p[1]) < (q[0], q[1])
                && [p, q].iter().all(|v| v[0] >= b[0] && v[0] <= b[2] && v[1] >= b[1] && v[1] <= b[3] && inside(ring, [v[0], v[1]]))
            {
                out.push([p[0], p[1], q[0], q[1]]);
                if out.len() > EDGES {
                    return vec![];
                }
            }
        }
    }
    out
}
/// Zeminin en küçük üçgen açısı, derece.
fn smallest_angle(g: &Tin) -> f64 {
    let mut least = f64::INFINITY;
    for k in 0..g.m.triangle_count() {
        let c = g.m.corners(k).map(|v| [g.m.x[v], g.m.y[v]]);
        let side = |i: usize| hypot(c[(i + 1) % 3][0] - c[i][0], c[(i + 1) % 3][1] - c[i][1]);
        let l = [side(0), side(1), side(2)];
        // iki kenar arasındaki açının sinüsü: 2·alan / (kenarların çarpımı); en küçük açı en kısa kenarın karşısındadır
        let s = l.iter().product::<f64>() / l.iter().copied().fold(f64::INFINITY, f64::min);
        least = least.min(2.0 * g.m.plan_area_of(k) / s);
    }
    pegax_geom::math::asin(least.clamp(0.0, 1.0)).to_degrees()
}

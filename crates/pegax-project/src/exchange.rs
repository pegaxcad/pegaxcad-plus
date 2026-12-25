//! Alışveriş dosyalarının açık çizimle bağı: içe alma, seçilen kapsamın dışa verilmesi, tablo yazma.

use crate::task::{value, write_text, TaskError};
use crate::Work;
use pegax_crs::Crs;
use pegax_edit::{flat_parts, plain_text, reproject, to_track, Fence, FenceMode, Smooth};
use pegax_exchange::xlsx::Cell;
use pegax_exchange::{geojson, kml, shp, xlsx, Feature, Geometry, GEOGRAPHIC, P3};
use pegax_geom::math::acos;
use pegax_io::exchange::{CODE, HATCH, NAME, NAMES, TEXT};
use pegax_model::{Document, Entity, Kind};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Yay kirişlerinin en çok sapması, m; eğrilerin adım açısı.
const SAG: f64 = 1e-3;
const TURN: f64 = 0.02;
/// Blok bu kadar düzey açılır.
const DEPTH: usize = 6;

/// Hangi nesneler.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Scope {
    /// görünen katmanlar
    #[default]
    All,
    Ids {
        ids: Vec<u32>,
    },
    /// grup ya da canlı küme
    Set {
        name: String,
    },
    /// kırpan kiplerde sınırdaki nesne kesilir
    Fence {
        fence: Fence,
        mode: FenceMode,
    },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Job {
    /// Dosyada ne var: nesne sayıları ve sistemi.
    Peek { path: PathBuf },
    /// Çizime katar, tek adım. `source`: dosyanın sistemi (yazılı değilse); `crs`: çizimin sistemi, 0 ise çevrilmez.
    Import {
        path: PathBuf,
        #[serde(default)]
        source: Option<i32>,
        crs: i32,
        #[serde(default)]
        shifts: Vec<i32>,
    },
    /// Biçim uzantıdan. `to`: hedef sistem (4326 coğrafi); KML her zaman coğrafidir.
    Export {
        path: PathBuf,
        #[serde(default)]
        scope: Scope,
        visible: Vec<bool>,
        crs: i32,
        #[serde(default)]
        to: Option<i32>,
        #[serde(default)]
        title: String,
        /// "Alan" sözcüğü
        #[serde(default)]
        area: String,
        #[serde(default)]
        shifts: Vec<i32>,
    },
    /// Tablo: XLSX, CSV ya da TXT (uzantıdan). Sayı hücreleri sayı olarak yazılır.
    Table {
        path: PathBuf,
        title: String,
        head: Vec<String>,
        rows: Vec<Vec<Value>>,
        decimals: usize,
        #[serde(default)]
        comma: bool,
    },
}

/// Sistem, seçilen datum parametreleriyle ([`pegax_crs::datum`]).
pub fn system(epsg: i32, shifts: &[i32]) -> Result<Crs, TaskError> {
    let c = pegax_crs::by_epsg(epsg).ok_or_else(|| TaskError::new("invalid", epsg))?;
    let datum = c.def().map(|d| &d.datum[..]);
    let own = shifts.iter().filter_map(|k| pegax_crs::datum::by_code(*k)).find(|s| Some(s.datum) == datum);
    Ok(own.map_or_else(|| c.clone(), |s| c.with_shift(s.shift.clone())))
}
pub(crate) fn extension(p: &Path) -> String {
    p.extension().map_or(String::new(), |e| e.to_string_lossy().to_lowercase())
}
pub(crate) fn unsaved(e: pegax_io::SaveError) -> TaskError {
    match e {
        pegax_io::SaveError::Io(e) => TaskError::new("save_io", e),
        pegax_io::SaveError::TooLarge => TaskError::new("too_large", ""),
        pegax_io::SaveError::TooManyLayers(n) => TaskError::new("too_many_layers", n),
    }
}
pub(crate) fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), TaskError> {
    pegax_io::replace(path, |f| std::io::Write::write_all(f, bytes)).map_err(|e| TaskError::new("save_io", e))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Peek {
    points: usize,
    lines: usize,
    areas: usize,
    others: usize,
    skipped: usize,
    epsg: Option<i32>,
    geographic: bool,
    /// nokta listesi: sihirbazla alınır
    list: bool,
}

/// Nokta listesi olarak okunan dosya (metin, alet dosyası, XLSX, NMEA).
fn is_list(path: &Path, bytes: &[u8]) -> bool {
    matches!(&extension(path)[..], "csv" | "txt" | "ncn" | "xyz" | "gsi" | "sdr" | "raw" | "asc" | "dat" | "nmea" | "nma")
        || xlsx::is_xlsx(bytes)
        || pegax_exchange::nmea::is_nmea(bytes)
}

fn peek(path: &Path) -> Result<Value, TaskError> {
    let bytes = std::fs::read(path).map_err(|e| TaskError::new("io", e))?;
    let mut out = Peek { points: 0, lines: 0, areas: 0, others: 0, skipped: 0, epsg: None, geographic: false, list: is_list(path, &bytes) };
    if out.list {
        return value(out);
    }
    if let Some(c) = foreign(path, &bytes) {
        let c = c?;
        for f in &c.features {
            match f.geometry {
                Geometry::Point(_) => out.points += 1,
                Geometry::Line(_) => out.lines += 1,
                Geometry::Area(_) => out.areas += 1,
            }
        }
        (out.skipped, out.geographic) = (c.skipped, c.epsg == Some(GEOGRAPHIC));
        out.epsg = pegax_io::exchange::system(&c);
        return value(out);
    }
    let d = pegax_io::read_named(path, &bytes).map_err(|e| TaskError::new("exchange", e))?;
    for e in d.entities.iter().filter(|e| !e.is_hidden() && !e.is_paper()) {
        match e.kind() {
            Kind::Point => out.points += 1,
            Kind::Line | Kind::LwPolyline | Kind::Polyline | Kind::Arc | Kind::Spline => out.lines += 1,
            Kind::Circle | Kind::Hatch => out.areas += 1,
            _ => out.others += 1,
        }
    }
    (out.skipped, out.epsg) = (d.unread, d.system);
    value(out)
}
type Foreign = Result<pegax_exchange::Collection, TaskError>;
fn foreign(path: &Path, bytes: &[u8]) -> Option<Foreign> {
    let c = if shp::is_shp(bytes) { Some(pegax_io::collection(path, bytes)) } else { pegax_exchange::read(bytes) };
    c.map(|c| c.map_err(|e| TaskError::new("exchange", e)))
}

/// Nesnenin rengi, 0xRRGGBB.
fn color(doc: &Document, e: &Entity) -> u32 {
    let of_layer = || e.layer.as_deref().and_then(|l| doc.layer_id(l)).map_or(0xFF_FFFF, |k| doc.layers[k].color as u32);
    let c = match (e.true_color, e.color) {
        (Some(c), _) => c,
        (_, c @ 1..=255) => pegax_model::color::aci(c) as u32,
        _ => of_layer(),
    };
    c & 0xFF_FFFF
}

/// Çizimin model alanı, alışveriş nesneleri olarak; verilemeyen nesnelerin sayısı.
pub fn features(doc: &Document) -> (Vec<Feature>, usize) {
    let (mut out, mut lost, mut parts) = (vec![], 0, vec![]);
    for r in doc.entities.iter().filter(|e| !e.is_hidden() && !e.is_paper()) {
        let e = Entity::of(doc, &r);
        // okurken üretilen ad yazıları geri yazılmaz
        if e.layer.as_deref() == Some(NAMES) || matches!(e.kind, Kind::Attdef) {
            continue;
        }
        lost += flat_parts(doc, e, DEPTH, &mut parts);
        for e in parts.drain(..) {
            match feature(doc, &e) {
                Some(f) => out.push(f),
                None => lost += 1,
            }
        }
    }
    (out, lost)
}
fn feature(doc: &Document, e: &Entity) -> Option<Feature> {
    let layer = e.layer.clone().unwrap_or("0".into());
    let c = color(doc, e);
    let name = e.data.iter().find(|d| d.0 == NAME).map_or(String::new(), |d| d.1.clone());
    let make = |geometry: Geometry| {
        let mut f = Feature::new(layer.clone(), name.clone(), geometry);
        f.color = Some(c);
        f.data = e.data.iter().filter(|d| d.0 != NAME).cloned().collect();
        f
    };
    // düz çizginin sıfır kotu, kotu olmadığındandır
    let level = |z: f64| if z == 0.0 { f64::NAN } else { z };
    let f = &e.f;
    Some(match e.kind {
        Kind::Point => {
            let mut p = make(Geometry::Point([f[0], f[1], f[2]]));
            let s = |k: usize| e.s.get(k).cloned().flatten().filter(|s| !s.is_empty());
            p.name = s(0).unwrap_or_default();
            if let Some(code) = s(1) {
                p.data.insert(0, (CODE.into(), code));
            }
            p
        }
        Kind::Text | Kind::Attrib | Kind::MText => {
            let mut d = Document::default();
            d.push(e);
            let text = plain_text(&d.entities.get(0)).filter(|s| !s.trim().is_empty())?;
            let at = if e.kind != Kind::MText && e.i[2] != 0 && f[7].is_finite() { [f[7], f[8]] } else { [f[0], f[1]] };
            let mut p = make(Geometry::Point([at[0], at[1], level(f[2])]));
            p.name = text;
            p.data.push((TEXT[0].into(), f[3].to_string()));
            p.data.push((TEXT[1].into(), f[4].to_string()));
            p
        }
        Kind::Face3d | Kind::Solid | Kind::Trace => {
            let v: Vec<P3> = f.as_chunks::<3>().0.iter().map(|p| [p[0], p[1], p[2]]).collect();
            // SOLID köşeleri 1-2-4-3 sıradadır
            let mut r = if e.kind == Kind::Face3d { v } else { vec![v[0], v[1], v[3], v[2]] };
            r.dedup();
            if r.len() > 1 && r[0] == r[r.len() - 1] {
                r.pop();
            }
            let mut a = make(if r.len() > 2 { Geometry::Area(vec![r]) } else { Geometry::Line(Some(r).filter(|r| r.len() == 2)?) });
            a.fill = (e.kind != Kind::Face3d).then_some(c);
            a
        }
        Kind::Hatch => {
            let h = e.hatch.as_ref()?;
            let z = level(f.first().copied().unwrap_or(0.0));
            let rings: Vec<Vec<P3>> =
                h.loops.iter().map(|l| l.as_chunks::<2>().0.iter().map(|p| [p[0], p[1], z]).collect::<Vec<_>>()).collect();
            let mut rings: Vec<_> = rings.into_iter().filter(|r| r.len() > 2).collect();
            for r in &mut rings {
                if r[0] == r[r.len() - 1] {
                    r.pop();
                }
            }
            if rings.is_empty() {
                return None;
            }
            // önce dış halka
            let size = |r: &[P3]| {
                let o = r[0];
                let s = |(p, q): (&P3, &P3)| (p[0] - o[0]) * (q[1] - o[1]) - (q[0] - o[0]) * (p[1] - o[1]);
                r.iter().zip(r.iter().cycle().skip(1)).map(s).sum::<f64>().abs()
            };
            let first = (0..rings.len()).max_by(|a, b| size(&rings[*a]).total_cmp(&size(&rings[*b])))?;
            rings.swap(0, first);
            let mut a = make(Geometry::Area(rings));
            a.fill = Some(c);
            a.data.push((HATCH.into(), h.name.clone()));
            a
        }
        Kind::Ellipse | Kind::Spline => {
            let s = Smooth::of(e)?;
            let z = level(if e.kind == Kind::Ellipse { f[2] } else { 0.0 });
            let mut p: Vec<P3> = s.samples(TURN).into_iter().map(|(_, p)| [p[0], p[1], z]).collect();
            if s.closed() {
                p.pop();
                make(Geometry::Area(vec![p]))
            } else {
                make(Geometry::Line(p))
            }
        }
        Kind::Leader => make(Geometry::Line(f.as_chunks::<2>().0.iter().map(|p| [p[0], p[1], f64::NAN]).collect())),
        _ => {
            let t = to_track(e)?;
            let flat = t.z.iter().all(|z| *z == t.z[0]) && t.z[0] == 0.0;
            let mut p: Vec<P3> = vec![];
            for (i, el) in t.els.iter().enumerate() {
                let n = match el {
                    pegax_edit::prims::El::Seg(..) => 1,
                    pegax_edit::prims::El::Arc(a) => {
                        let step = 2.0 * acos((1.0 - SAG / a.r).clamp(-1.0, 1.0));
                        ((a.sweep.abs() / step.max(1e-4)).ceil() as usize).clamp(2, 100_000)
                    }
                };
                for k in 0..n {
                    let u = k as f64 / n as f64;
                    let q = el.at(u);
                    p.push([q[0], q[1], if flat { f64::NAN } else { t.z[i] + (t.z[i + 1] - t.z[i]) * u }]);
                }
            }
            if t.closed {
                make(Geometry::Area(vec![p]))
            } else {
                let q = t.els.last()?.at(1.0);
                p.push([q[0], q[1], if flat { f64::NAN } else { *t.z.last()? }]);
                make(Geometry::Line(p))
            }
        }
    })
}

/// Hücre: sayı, metin ya da boş.
fn cell(v: &Value, decimals: usize) -> Cell {
    match v {
        Value::Number(n) => {
            let v = n.as_f64().unwrap_or(f64::NAN);
            if n.is_f64() {
                Cell::Number(v, decimals)
            } else {
                Cell::Number(v, 0)
            }
        }
        Value::String(s) if !s.is_empty() => Cell::Text(s.clone()),
        Value::Bool(b) => Cell::Text(b.to_string()),
        _ => Cell::Empty,
    }
}
fn table(path: &Path, title: &str, head: &[String], rows: &[Vec<Value>], decimals: usize, comma: bool) -> Result<(), TaskError> {
    let ext = extension(path);
    let cells = |r: &Vec<Value>| r.iter().map(|v| cell(v, decimals)).collect::<Vec<_>>();
    if ext == "xlsx" {
        let head = head.iter().map(|s| Cell::Text(s.clone())).collect();
        let all: Vec<Vec<Cell>> = std::iter::once(head).chain(rows.iter().map(cells)).collect();
        return write_bytes(path, &xlsx::write(title, 1, &all));
    }
    let by = match &ext[..] {
        "csv" => ";",
        "txt" => "\t",
        _ => return Err(TaskError::new("save_io", path.display())),
    };
    let quoted = |s: &str| if s.contains([';', '\t', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_owned() };
    let show = |c: Cell| match c {
        Cell::Text(s) => quoted(&s),
        Cell::Number(v, d) => {
            let s = format!("{v:.d$}");
            if comma {
                s.replace('.', ",")
            } else {
                s
            }
        }
        Cell::Empty => String::new(),
    };
    let mut out = head.iter().map(|s| quoted(s)).collect::<Vec<_>>().join(by);
    for r in rows {
        out += "\r\n";
        out += &cells(r).into_iter().map(show).collect::<Vec<_>>().join(by);
    }
    write_text(path, &(out + "\r\n"))
}

impl Work {
    pub(crate) fn exchange(&self, job: Job) -> Result<Value, TaskError> {
        match job {
            Job::Peek { path } => peek(&path),
            Job::Import { path, source, crs, shifts } => {
                let to = (crs != 0).then(|| system(crs, &shifts)).transpose()?;
                let bytes = std::fs::read(&path).map_err(|e| TaskError::new("io", e))?;
                if let Some(c) = foreign(&path, &bytes) {
                    let mut c = c?;
                    c.epsg = c.epsg.or(source);
                    if c.epsg == Some(GEOGRAPHIC) && to.is_none() {
                        return Err(TaskError::new("exchange_crs", ""));
                    }
                    let (list, lost) = pegax_io::exchange::entities(&c, to.as_ref());
                    let mut layers: Vec<(&str, u32)> = vec![];
                    for e in &list {
                        let name = e.layer.as_deref().unwrap_or("0");
                        if layers.iter().all(|l| l.0 != name) {
                            layers.push((name, 0xFF00_0000 | e.true_color.filter(|c| *c != 0).unwrap_or(0xFF_FFFF)));
                        }
                    }
                    let n = self.editor().commit_on(vec![], &list, &layers)?.len();
                    return Ok(json!({ "added": n, "lost": lost + c.skipped }));
                }
                let doc = pegax_io::read_named(&path, &bytes).map_err(|e| TaskError::new("exchange", e))?;
                let from = source.or(doc.system).filter(|e| *e != crs && *e != 0);
                let from = from.map(|e| system(e, &shifts)).transpose()?;
                let unread = doc.unread;
                let prefix = path.file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
                let change = |e: &mut Entity| match (&from, &to) {
                    (Some(f), Some(t)) => reproject(e, &|p| f.transform(t, p[0], p[1])),
                    _ => true,
                };
                let (ids, lost) = self.editor().bring(doc, &prefix, &change)?;
                Ok(json!({ "added": ids.len(), "lost": lost + unread }))
            }
            Job::Export { path, scope, visible, crs, to, title, area, shifts } => {
                self.export(&path, &scope, &visible, [crs, to.unwrap_or(crs)], [&title, &area], &shifts)
            }
            Job::Table { path, title, head, rows, decimals, comma } => {
                table(&path, &title, &head, &rows, decimals.min(12), comma)?;
                Ok(json!(rows.len()))
            }
        }
    }
    /// Kapsamdaki nesneler ayrı bir çizim olarak.
    pub fn scoped(&self, scope: &Scope, visible: &[bool]) -> Result<Document, TaskError> {
        let mut e = self.editor();
        Ok(match scope {
            Scope::Fence { fence, mode } => {
                let t = e.take(fence, *mode, visible)?;
                e.fence_document(&t)
            }
            Scope::All => {
                let ids = e.on_layers(visible);
                e.document_of(&ids)
            }
            Scope::Ids { ids } => {
                let ids = e.heirs(ids);
                e.document_of(&ids)
            }
            Scope::Set { name } => {
                let ids = e.members(name);
                e.document_of(&ids)
            }
        })
    }
    fn export(
        &self,
        path: &Path,
        scope: &Scope,
        visible: &[bool],
        [crs, to]: [i32; 2],
        [title, word]: [&str; 2],
        shifts: &[i32],
    ) -> Result<Value, TaskError> {
        if self.is_own(path) {
            return Err(TaskError::new("in_place", ""));
        }
        let ext = extension(path);
        let mut doc = self.scoped(scope, visible)?;
        if doc.entities.is_empty() {
            return Err(TaskError::new("exchange_empty", ""));
        }
        let known = |e: i32| if e == GEOGRAPHIC || e == 0 { Ok(None) } else { system(e, shifts).map(Some) };
        let from = known(crs)?;
        let same = |to: i32| to == crs;
        if matches!(&ext[..], "dwg" | "dxf" | "ncz") {
            let mut lost = 0;
            if !same(to) {
                let (Some(f), Some(t)) = (&from, known(to)?) else { return Err(TaskError::new("exchange_crs", "")) };
                let all: Vec<Entity> = doc.entities.iter().map(|e| Entity::of(&doc, &e)).collect();
                let mut e = pegax_edit::Editor::new(doc).0;
                doc = e.document_of(&[]);
                for x in all {
                    let mut x = if x.kind == Kind::Dimension { pegax_edit::dimension_as_insert(&doc, &x).unwrap_or(x) } else { x };
                    if reproject(&mut x, &|p| f.transform(&t, p[0], p[1])) {
                        doc.push(&x);
                    } else {
                        lost += 1;
                    }
                }
            }
            let s = pegax_io::save(path, &doc).map_err(unsaved)?;
            return Ok(json!({ "written": s.written, "lost": lost + s.dropped }));
        }
        if ext == "xml" || ext == "landxml" {
            let (list, _) = features(&doc);
            let points: Vec<&Feature> =
                list.iter().filter(|f| matches!(f.geometry, Geometry::Point(_)) && f.data.iter().all(|d| d.0 != TEXT[0])).collect();
            if points.is_empty() {
                return Err(TaskError::new("survey_points", ""));
            }
            let target = known(to)?;
            let place = |p: P3| match (&from, &target) {
                (Some(f), Some(t)) if !same(to) => {
                    let q = f.transform(t, p[0], p[1]);
                    [q[0], q[1], p[2]]
                }
                _ => p,
            };
            let rows: Vec<(&str, P3, &str)> = points
                .iter()
                .filter_map(|f| {
                    let Geometry::Point(p) = f.geometry else { return None };
                    Some((&f.name[..], place(p), f.data.iter().find(|d| d.0 == CODE).map_or("", |d| &d.1[..])))
                })
                .collect();
            let [date, time] = pegax_landxml::write::now();
            let n = pegax_io::replace(path, |o| pegax_landxml::write::write_points(o, [&date, &time], &rows))
                .map_err(|e| TaskError::new("save_io", e))?;
            return Ok(json!({ "written": n, "lost": list.len() - n }));
        }
        let kind = &ext[..];
        if !matches!(kind, "kml" | "kmz" | "geojson" | "json" | "shp") {
            return Err(TaskError::new("save_io", path.display()));
        }
        // Shapefile'ın sistemi .prj'ye yazılabilen türden olmalı
        let wkt = known(to)?.and_then(|c| c.wkt());
        let goal = if matches!(kind, "kml" | "kmz") || kind == "shp" && wkt.is_none() { GEOGRAPHIC } else { to };
        let target = known(goal)?;
        let (list, mut lost) = features(&doc);
        let mut out = vec![];
        for mut f in list {
            // alan plandadır; coğrafi koordinattan bulunamaz
            let size = area(&f.geometry);
            if !same(goal) {
                let Some(from) = &from else { return Err(TaskError::new("exchange_crs", "")) };
                f.geometry = f.geometry.map(&mut |p| {
                    let q = match &target {
                        Some(t) => from.transform(t, p[0], p[1]),
                        None => {
                            let g = from.inverse(p[0], p[1]);
                            [g[1], g[0]]
                        }
                    };
                    [q[0], q[1], p[2]]
                });
            }
            if f.geometry.points().any(|p| !p[0].is_finite() || !p[1].is_finite()) {
                lost += 1;
                continue;
            }
            out.push((f, size));
        }
        if out.is_empty() {
            return Err(TaskError::new("exchange_empty", ""));
        }
        let (list, sizes): (Vec<Feature>, Vec<f64>) = out.into_iter().unzip();
        let name = if title.is_empty() { "PegaXCad+" } else { title };
        match kind {
            "kml" | "kmz" => {
                let text = kml::write(&list, name, |k| format!("{word}: {:.2} m²", sizes[k]));
                write_bytes(path, &if kind == "kmz" { kml::kmz(&text) } else { text.into_bytes() })?;
            }
            "shp" => {
                let wkt = if goal == GEOGRAPHIC { pegax_crs::WGS84_WKT.to_owned() } else { wkt.unwrap_or_default() };
                let stem = path.file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
                let mut files = vec![];
                for w in shp::write(&list, &wkt) {
                    for (e, bytes) in w.files {
                        let name = format!("{stem}{}.{e}", w.suffix);
                        write_bytes(&path.with_file_name(&name), &bytes)?;
                        if e == "shp" {
                            files.push(name);
                        }
                    }
                }
                return Ok(json!({ "written": list.len(), "lost": lost, "files": files, "geographic": goal == GEOGRAPHIC }));
            }
            _ => write_bytes(path, geojson::write(&list, goal).as_bytes())?,
        }
        Ok(json!({ "written": list.len(), "lost": lost, "geographic": goal == GEOGRAPHIC }))
    }
}

/// Alanın plandaki büyüklüğü (delikler düşülür).
fn area(g: &Geometry) -> f64 {
    let Geometry::Area(rings) = g else { return 0.0 };
    let one = |r: &Vec<P3>| {
        let o = r[0];
        let s = |(p, q): (&P3, &P3)| (p[0] - o[0]) * (q[1] - o[1]) - (q[0] - o[0]) * (p[1] - o[1]);
        (r.iter().zip(r.iter().cycle().skip(1)).map(s).sum::<f64>() / 2.0).abs()
    };
    rings.iter().enumerate().map(|(k, r)| if k == 0 { one(r) } else { -one(r) }).sum()
}

/// Durulan noktadan hedefe: semt (grad), yatay uzaklık; bakılan noktaya göre açı.
pub fn sight(from: [f64; 2], back: Option<[f64; 2]>, to: [f64; 2]) -> (f64, f64, Option<f64>) {
    let (g, d) = crate::measure::bearing(from, to);
    (g, d, back.map(|b| (g - crate::measure::bearing(from, b).0).rem_euclid(400.0)))
}

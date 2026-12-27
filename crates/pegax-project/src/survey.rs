//! Ölçü modülünün açık çizimle bağı: nokta alma ve verme, defter, dengeleme, poligon, dönüşüm.

use crate::exchange::{extension, system, write_bytes, Scope};
use crate::task::{value, write_text, TaskError};
use crate::Work;
use pegax_crs::Crs;
use pegax_exchange::{nmea, xlsx};
use pegax_geom::math::{cos, hypot, sin};
use pegax_geom::Affine;
use pegax_model::{Entity, Kind};
use pegax_survey::points::{self, Repeat};
use pegax_survey::solve::Kind as Role;
use pegax_survey::{book, gsi, solve, transform, traverse, Column, Encoding, Format, Listed, Settings, Solution, P2};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Önizlemede gösterilen satır.
const ROWS: usize = 50;
/// Noktanın kullanıcı alanları: açıklama, ölçüm kaynağı ve elipsoit yüksekliği olduğu gibi alınan kotun işareti.
pub const NOTE: &str = "ACIKLAMA";
pub const SOURCE: &str = "KAYNAK";
pub const LEVEL: [&str; 2] = ["KOT", "ELIPSOIT"];

/// Projede aynı numaralı nokta varsa.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Clash {
    Skip,
    Replace,
    Renumber,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Job {
    /// Dosyanın önizlemesi; `format` yoksa düzen tahmin edilir. Alet dosyası defter metni olarak döner.
    Read {
        path: PathBuf,
        format: Option<Format>,
    },
    /// Listedeki noktaları çizime ekler.
    Import {
        path: PathBuf,
        format: Option<Format>,
        crs: i32,
        geoid: bool,
        average: bool,
        layer: String,
        /// listedeki sağa–yukarı değerlerin sistemi; yoksa `crs`
        #[serde(default)]
        source: Option<i32>,
        /// yalnız bu adlar ortalanır (`average` yerine)
        #[serde(default)]
        merge: Option<Vec<String>>,
        /// alınmayacak noktaların listedeki sırası
        #[serde(default)]
        skip: HashSet<usize>,
        /// verilmezse yalnız hedef katmandaki aynı adlının yerini alır
        #[serde(default)]
        clash: Option<Clash>,
        /// alınanların ekleneceği grup
        #[serde(default)]
        group: Option<String>,
        /// seçilen datum parametreleri
        #[serde(default)]
        shifts: Vec<i32>,
    },
    /// Almadan önce denetler: dönüştürülmüş noktalar, yinelenen adlar, kot sapmaları, sistemin dışında kalanlar.
    Check {
        path: PathBuf,
        format: Option<Format>,
        source: Option<i32>,
        crs: i32,
        geoid: bool,
        #[serde(default)]
        shifts: Vec<i32>,
    },
    /// Çizimin görünen noktalarını yazar.
    Export {
        path: PathBuf,
        format: Format,
        crs: i32,
        visible: Vec<bool>,
        /// verilirse yalnız bunlar
        #[serde(default)]
        scope: Option<Scope>,
        #[serde(default)]
        to: Option<i32>,
        #[serde(default)]
        shifts: Vec<i32>,
        /// ilk satıra yazılacak sütun adları
        #[serde(default)]
        head: Vec<String>,
    },
    /// Numara projede başka bir noktada kullanılıyor mu; sıradaki boş numara.
    Name {
        name: String,
    },
    /// Defterde koordinatı bilinmeyen noktalardan çizimde olanlar, `K` satırları olarak.
    Known {
        settings: Settings,
        visible: Vec<bool>,
    },
    Solve {
        settings: Settings,
    },
    /// Hesaplanan noktaları çizime ekler; aynı katmandaki aynı adlı noktanın yerini alır.
    Draw {
        settings: Settings,
        layer: String,
        route: bool,
    },
    Traverse {
        settings: Settings,
    },
    /// İzdüşüm ve yükseklik indirgemesi, ppm.
    Scale {
        settings: Settings,
        crs: i32,
    },
    Fit {
        settings: Settings,
    },
    /// Dönüşümü görünen nesnelere uygular.
    Apply {
        settings: Settings,
        visible: Vec<bool>,
    },
}

#[derive(Serialize)]
struct Preview {
    format: Format,
    rows: Vec<Vec<String>>,
    count: usize,
    bad: Vec<usize>,
    faults: Vec<points::Fault>,
    /// sağa ve yukarı değer yer değiştirmiş görünüyor
    swapped: bool,
    encoding: Encoding,
    repeats: Vec<Repeat>,
    /// alet dosyasıysa defter metni ve açı birimi
    #[serde(skip_serializing_if = "Option::is_none")]
    book: Option<(String, pegax_survey::Angle)>,
}

/// Dosyanın noktaları.
struct Source {
    list: points::List,
    format: Format,
    /// önizleme satırları
    rows: Vec<Vec<String>>,
    raw: Option<gsi::Raw>,
    encoding: Encoding,
}
/// Alet dosyasında aletin yazdığı koordinatlar; XLSX'te ilk sayfa; NMEA'da epoklar; ötekilerde metin tablosu.
fn load(path: &Path, format: Option<Format>) -> Result<Source, TaskError> {
    let read = |bytes: &[u8]| -> Result<Source, TaskError> {
        if nmea::is_nmea(bytes) {
            let log = nmea::read(bytes);
            let one = |(k, f): (usize, &nmea::Fix)| Listed {
                name: format!("{}", k + 1),
                at: [f.lat, f.lon],
                z: Some(f.ellipsoidal()).filter(|z| z.is_finite()),
                code: f.solution().to_owned(),
                note: f.utc.clone(),
                source: "GNSS".to_owned(),
                geographic: true,
                ellipsoidal: true,
            };
            let points: Vec<Listed> = log.fixes.iter().enumerate().map(one).collect();
            let columns = vec![Column::Name, Column::Lat, Column::Lon, Column::Height, Column::Code, Column::Note];
            let row = |p: &Listed| {
                let z = p.z.map_or(String::new(), |z| format!("{z:.3}"));
                vec![p.name.clone(), format!("{:.9}", p.at[0]), format!("{:.9}", p.at[1]), z, p.code.clone(), p.note.clone()]
            };
            let rows = points.iter().take(ROWS).map(row).collect();
            let list = points::List { points, bad: (1..=log.bad).collect(), faults: vec![] };
            return Ok(Source { list, format: Format { columns, ..Default::default() }, rows, raw: None, encoding: Encoding::Utf8 });
        }
        let wanted = format.as_ref().and_then(|f| f.encoding);
        let text = if xlsx::is_xlsx(bytes) {
            let rows = xlsx::read(bytes).map_err(|e| TaskError::new("exchange", e))?;
            let clean = |c: &xlsx::Cell| c.text().replace(['\t', '\n', '\r'], " ");
            rows.iter().map(|r| r.iter().map(clean).collect::<Vec<_>>().join("\t") + "\n").collect()
        } else {
            pegax_survey::decode_as(bytes, wanted)
        };
        let encoding = wanted.unwrap_or_else(|| pegax_survey::encoding(bytes));
        if let Some(raw) = gsi::read(&text) {
            let list = points::List { points: raw.points.clone(), bad: raw.book.bad.clone(), faults: vec![] };
            return Ok(Source { list, format: format.clone().unwrap_or_default(), rows: vec![], raw: Some(raw), encoding });
        }
        let f = format.clone().unwrap_or_else(|| points::sniff(&text));
        let rows = text.lines().skip(f.skip).filter(|l| !l.trim().is_empty()).take(ROWS).map(|l| points::split(l, f.separator)).collect();
        Ok(Source { list: points::read(&text, &f), format: f, rows, raw: None, encoding })
    };
    pegax_io::with_bytes(path, read).map_err(|e| TaskError::new("io", e))?
}
/// Denetim tablosundaki satır ve haritadaki nokta sayısının sınırı.
const TABLE: usize = 200;
const MAPPED: usize = 20_000;
/// Komşularından bundan az ayrılan kot bildirilmez, m.
const DZ: f64 = 1.0;

/// Coğrafi konumu çizimin sistemine, elipsoit yüksekliğini kota çevirir; geoidi bilinmeyen yer sayılır.
fn ground(p: &mut Listed, source: &Crs, crs: &Crs, geoid: bool) -> bool {
    let place = if p.geographic { p.at } else { source.inverse(p.at[0], p.at[1]) };
    if p.geographic || source.epsg != crs.epsg {
        p.at = crs.forward(place[0], place[1]);
    }
    if let (Some(h), true) = (p.z, p.ellipsoidal && geoid) {
        p.ellipsoidal = false;
        p.z = pegax_geoid::undulation(place[0], place[1]).map(|(n, _)| h - n);
        return p.z.is_some();
    }
    true
}

impl Work {
    pub(crate) fn survey(&self, job: Job) -> Result<Value, TaskError> {
        match job {
            Job::Read { path, format } => {
                let s = load(&path, format)?;
                let mut repeats = points::average(&s.list.points).1;
                repeats.sort_by(|a, b| b.spread.total_cmp(&a.spread));
                value(Preview {
                    rows: s.rows,
                    count: s.list.points.len(),
                    swapped: points::swapped(&s.list.points),
                    bad: s.list.bad,
                    faults: s.list.faults,
                    repeats,
                    format: s.format,
                    encoding: s.encoding,
                    book: s.raw.map(|r| (book::write(&r.book, r.angle), r.angle)),
                })
            }
            Job::Name { name } => {
                let used: HashSet<String> = self.listed(&[]).into_iter().map(|p| p.name).collect();
                let next = if used.contains(name.trim()) { Numbers::default().free(name.trim(), &used) } else { name.trim().to_owned() };
                Ok(json!({ "taken": used.contains(name.trim()), "next": next }))
            }
            Job::Import { path, format, crs, geoid, average, layer, source, merge, skip, clash, group, shifts } => {
                let crs = &system(crs, &shifts)?;
                let source = &source.map_or_else(|| Ok(crs.clone()), |s| system(s, &shifts))?;
                let mut l = load(&path, format)?.list;
                let missing = l.points.iter_mut().filter_map(|p| (!ground(p, source, crs, geoid)).then_some(())).count();
                l.points = l.points.into_iter().enumerate().filter(|(i, _)| !skip.contains(i)).map(|(_, p)| p).collect();
                if let Some(names) = merge {
                    let names: HashSet<String> = names.into_iter().collect();
                    let (same, rest): (Vec<_>, Vec<_>) = l.points.into_iter().partition(|p| names.contains(&p.name));
                    l.points = points::average(&same).0.into_iter().chain(rest).collect();
                } else if average {
                    l.points = points::average(&l.points).0;
                }
                if l.points.iter().any(|p| !p.at.iter().all(|v| v.is_finite())) {
                    return Err(TaskError::new("survey_crs", ""));
                }
                let p = self.place(l.points, &layer, clash, group.as_deref())?;
                Ok(json!({ "added": p.added, "replaced": p.replaced, "missing": missing, "skipped": p.skipped, "renamed": p.renamed }))
            }
            Job::Check { path, format, source, crs, geoid, shifts } => {
                let crs = &system(crs, &shifts)?;
                let source = &source.map_or_else(|| Ok(crs.clone()), |s| system(s, &shifts))?;
                let Source { list: l, format, rows: sample, encoding, .. } = load(&path, format)?;
                let have: HashSet<String> = self.listed(&[]).into_iter().map(|p| p.name).collect();
                let taken = l.points.iter().filter(|p| !p.name.is_empty() && have.contains(&p.name)).count();
                let mut placed = l.points.clone();
                let missing = placed.iter_mut().filter_map(|p| (!ground(p, source, crs, geoid)).then_some(())).count();
                let unseen = |p: &Listed| {
                    let g = crs.inverse(p.at[0], p.at[1]);
                    !p.at.iter().all(|v| v.is_finite()) || !crs.contains(g[0], g[1])
                };
                let far = points::parallel(placed.len(), |r| r.filter(|i| unseen(&placed[*i])).collect::<Vec<_>>());
                let far: HashSet<usize> = far.into_iter().flatten().collect();
                let mut repeats = points::average(&placed).1;
                repeats.sort_by(|a, b| b.spread.total_cmp(&a.spread));
                let again: HashSet<&str> = repeats.iter().map(|r| &r.name[..]).collect();
                let mut odd = points::outliers(&placed, DZ);
                let odds: HashSet<usize> = odd.iter().map(|o| o.0).collect();
                let state = |i: usize| match () {
                    _ if far.contains(&i) => "outside",
                    _ if odds.contains(&i) => "level",
                    _ if again.contains(&placed[i].name[..]) => "repeat",
                    _ => "good",
                };
                // sorunlu satırlar komşularıyla; azsa baştan
                let hit = |i: &usize| (i.saturating_sub(1)..(i + 2).min(placed.len())).any(|k| state(k) != "good");
                let mut rows: BTreeSet<usize> = (0..placed.len()).filter(hit).take(TABLE).collect();
                rows.extend((0..placed.len()).take(ROWS.saturating_sub(rows.len())));
                let row = |i: usize| {
                    let (a, p) = (&l.points[i], &placed[i]);
                    json!({ "index": i, "name": p.name, "from": a.at, "h": a.z, "at": p.at, "z": p.z, "code": p.code, "state": state(i) })
                };
                odd.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
                let level = |(i, dz): &(usize, f64)| json!({ "index": i, "name": placed[*i].name, "at": placed[*i].at, "dz": dz });
                let finite = |p: &P2| p.iter().all(|v| v.is_finite());
                Ok(json!({
                    "utf8": encoding == Encoding::Utf8, "encoding": encoding, "swapped": points::swapped(&l.points), "faults": l.faults, "taken": taken,
                    "sample": sample, "format": format, "count": placed.len(), "bad": l.bad, "missing": missing,
                    "geographic": l.points.iter().any(|p| p.geographic), "ellipsoidal": l.points.iter().any(|p| p.ellipsoidal),
                    "repeats": repeats, "outside": far.len(), "levels": odd.iter().map(level).collect::<Vec<_>>(),
                    "rows": rows.into_iter().map(row).collect::<Vec<_>>(),
                    "points": placed.iter().step_by(placed.len().div_ceil(MAPPED).max(1)).map(|p| p.at).filter(finite).collect::<Vec<_>>(),
                }))
            }
            Job::Export { path, format, crs, visible, scope, to, shifts, head } => {
                let ext = extension(&path);
                if !["txt", "csv", "ncn", "xyz", "xlsx"].contains(&&ext[..]) {
                    return Err(TaskError::new("save_io", path.display()));
                }
                let crs = &system(crs, &shifts)?;
                let to = to.filter(|t| *t != crs.epsg).map(|t| system(t, &shifts)).transpose()?;
                let mut list = match scope {
                    Some(s) => listed(&self.scoped(&s, &visible)?),
                    None => self.listed(&visible),
                };
                if list.is_empty() {
                    return Err(TaskError::new("survey_points", ""));
                }
                if let Some(to) = &to {
                    list.iter_mut().for_each(|p| p.at = crs.transform(to, p.at[0], p.at[1]));
                }
                let own = to.as_ref().unwrap_or(crs);
                let earth = |p: &Listed| {
                    let g = own.inverse(p.at[0], p.at[1]);
                    let n = || pegax_geoid::undulation(g[0], g[1]).map(|n| n.0);
                    (g, p.z.and_then(|z| Some(if p.ellipsoidal { z } else { z + n()? })))
                };
                if ext == "xlsx" {
                    let cell = |c: points::Cell| match c {
                        points::Cell::Text(s) => xlsx::Cell::Text(s),
                        points::Cell::Number(v, d) => xlsx::Cell::Number(v, d),
                        points::Cell::Empty => xlsx::Cell::Empty,
                    };
                    let rows = list.iter().map(|p| points::cells(p, &format, &earth).into_iter().map(cell).collect());
                    let first = (!head.is_empty()).then(|| head.iter().map(|s| xlsx::Cell::Text(s.clone())).collect());
                    let rows: Vec<Vec<xlsx::Cell>> = first.into_iter().chain(rows).collect();
                    let name = path.file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
                    write_bytes(&path, &xlsx::write(&name, usize::from(!head.is_empty()), &rows))?;
                } else {
                    let by = match format.separator {
                        points::Separator::Tab => "\t",
                        points::Separator::Semicolon => ";",
                        points::Separator::Comma => ",",
                        points::Separator::Space => " ",
                    };
                    let title = if head.is_empty() { String::new() } else { head.join(by) + "\r\n" };
                    write_text(&path, &(title + &points::write(&list, &format, earth)))?;
                }
                Ok(json!(list.len()))
            }
            Job::Known { settings, visible } => {
                let b = book::parse(&settings.book, settings.angle);
                let have: HashSet<&str> = b.known.iter().filter(|k| k.at.is_some()).map(|k| &k.name[..]).collect();
                let used = b
                    .stations
                    .iter()
                    .flat_map(|s| s.shots.iter().map(|x| &x.to).chain([&s.name]))
                    .chain(b.levels.iter().flat_map(|l| [&l.from, &l.to]));
                let want: HashSet<&str> = used.map(|s| &s[..]).filter(|s| !have.contains(s)).collect();
                let mut seen = HashSet::new();
                let found: Vec<book::Known> = self
                    .listed(&visible)
                    .into_iter()
                    .filter(|p| want.contains(&p.name[..]) && seen.insert(p.name.clone()))
                    .map(|p| book::Known { name: p.name, at: Some(p.at), z: p.z })
                    .collect();
                let text = book::write(&book::Book { known: found, ..Default::default() }, settings.angle);
                Ok(json!({ "text": text, "count": seen.len() }))
            }
            Job::Solve { settings } => value(solved(&settings)?),
            Job::Draw { settings, layer, route } => {
                let point = |name: &str, at: P2, z: Option<f64>, code: &str| Listed {
                    name: name.into(),
                    at,
                    z,
                    code: code.into(),
                    ..Default::default()
                };
                let have: HashSet<String> = self.listed(&[]).into_iter().map(|p| p.name).collect();
                let mut list: Vec<Listed> = if route {
                    passed(&settings)?.legs.iter().map(|l| point(&l.name, l.at, l.z, "")).collect()
                } else {
                    solved(&settings)?.points.iter().map(|p| point(&p.name, p.at, p.z, &p.code)).collect()
                };
                // bilinen nokta çizimde varsa yinelenmez
                let known: HashSet<String> =
                    book::parse(&settings.book, settings.angle).known.into_iter().filter(|k| k.at.is_some()).map(|k| k.name).collect();
                list.retain(|p| !(known.contains(&p.name) && have.contains(&p.name)));
                let p = self.place(list, &layer, None, None)?;
                Ok(json!({ "added": p.added, "replaced": p.replaced, "missing": 0 }))
            }
            Job::Traverse { settings } => value(passed(&settings)?),
            Job::Scale { settings, crs } => {
                let crs = &system(crs, &[])?;
                let b = book::parse(&settings.book, settings.angle);
                let known: Vec<(P2, Option<f64>)> = b.known.iter().filter_map(|k| Some((k.at?, k.z))).collect();
                if known.is_empty() {
                    return Err(TaskError::new("survey_known", ""));
                }
                let mean = |v: &[f64]| (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64);
                let at = [0, 1].map(|k| mean(&known.iter().map(|p| p.0[k]).collect::<Vec<_>>()).unwrap_or(0.0));
                let z = mean(&known.iter().filter_map(|p| p.1).collect::<Vec<_>>());
                match grid_scale(crs, at, z.unwrap_or(0.0)) {
                    Some(ppm) => Ok(json!((ppm * 10.0).round() / 10.0)),
                    None => Err(TaskError::new("survey_crs", "")),
                }
            }
            Job::Fit { settings } => {
                let (pairs, bad) = transform::parse(&settings.pairs);
                Ok(
                    json!({ "fit": transform::fit(&pairs, settings.affine), "names": pairs.iter().map(|p| &p.name).collect::<Vec<_>>(), "bad": bad }),
                )
            }
            Job::Apply { settings, visible } => {
                let f = transform::fit(&transform::parse(&settings.pairs).0, settings.affine).ok_or(TaskError::new("survey_pairs", ""))?;
                let m = f.m;
                let t = Affine { a: m[0], b: m[3], c: m[1], d: m[4], e: m[2], f: m[5] };
                let mut e = self.editor();
                let ids = e.on_layers(&visible);
                let (done, skipped) = e.transform(&ids, &t, false)?;
                Ok(json!({ "added": done.len(), "replaced": 0, "missing": skipped }))
            }
        }
    }

    /// Çizimin görünen katmanlarındaki noktalar.
    pub(crate) fn listed(&self, visible: &[bool]) -> Vec<Listed> {
        let e = self.editor();
        let t = &e.doc().entities;
        e.on_layers(visible).into_iter().filter_map(|i| point_of(&t.get(i as usize))).collect()
    }
    /// Noktaları tek adımda ekler. `clash` verilmezse hedef katmandaki aynı adlı noktalar silinir; verilirse numara bütün
    /// projede tekil kalır.
    fn place(&self, mut list: Vec<Listed>, layer: &str, clash: Option<Clash>, group: Option<&str>) -> Result<Placed, TaskError> {
        let layer = layer.trim();
        if list.is_empty() {
            return Err(TaskError::new("survey_points", ""));
        }
        if layer.is_empty() {
            return Err(TaskError::new("edit", "invalid"));
        }
        let mut e = self.editor();
        let mut old: HashMap<String, Vec<u32>> = HashMap::new();
        for i in e.on_layers(&[]) {
            let r = e.doc().entities.get(i as usize);
            if r.kind() == Kind::Point && (clash.is_some() || e.doc().name(r.layer()).is_some_and(|n| n.eq_ignore_ascii_case(layer))) {
                if let Some(n) = r.str(0).filter(|n| !n.is_empty()) {
                    old.entry(n.to_owned()).or_default().push(i);
                }
            }
        }
        let mut out = Placed::default();
        if let Some(rule) = clash {
            let before = list.len();
            if rule == Clash::Skip {
                list.retain(|p| p.name.is_empty() || !old.contains_key(&p.name));
                out.skipped = before - list.len();
                if list.is_empty() {
                    return Ok(out);
                }
            }
            // dosyadaki yinelenenler de ayrı numara alır
            let mut used: HashSet<String> = if rule == Clash::Renumber { old.keys().cloned().collect() } else { HashSet::new() };
            let taken: HashSet<String> = old.keys().cloned().chain(list.iter().map(|p| p.name.clone())).collect();
            let mut numbers = Numbers::default();
            for p in list.iter_mut().filter(|p| !p.name.is_empty()) {
                if !used.insert(p.name.clone()) {
                    p.name = numbers.free(&p.name, &taken);
                    out.renamed += 1;
                }
            }
        }
        let some = |s: &str| Some(s.trim().to_owned()).filter(|s| !s.is_empty());
        let added: Vec<Entity> = list
            .iter()
            .map(|p| {
                let mut e = Entity::new(Kind::Point, vec![p.at[0], p.at[1], p.z.unwrap_or(f64::NAN)], vec![]);
                e.s = vec![some(&p.name), some(&p.code)];
                e.layer = Some(layer.to_owned());
                let level = (p.ellipsoidal && p.z.is_some()).then(|| LEVEL[1].to_owned());
                let data = [(NOTE, some(&p.note)), (SOURCE, some(&p.source)), (LEVEL[0], level)];
                e.data = data.into_iter().filter_map(|(k, v)| Some((k.to_owned(), v?))).collect();
                let row = crate::points::PointRow { name: p.name.trim().to_owned(), at: p.at, z: p.z, code: String::new() };
                e.data.push(crate::points::original(&row));
                e
            })
            .collect();
        let mut gone: Vec<u32> = list.iter().filter_map(|p| old.remove(&p.name)).flatten().collect();
        gone.sort_unstable();
        out.replaced = gone.len();
        let from = e.revision();
        let ids = e.commit(gone, &added)?;
        out.added = ids.len();
        if let Some(g) = group.map(str::trim).filter(|g| !g.is_empty()) {
            let mut all: Vec<u32> = e.groups().into_iter().find(|x| x.name == g).map_or(vec![], |x| x.ids);
            all.extend(&ids);
            e.set_group(g, &all)?;
            e.merge(from, Default::default());
        }
        Ok(out)
    }
}

#[derive(Default)]
struct Placed {
    added: usize,
    replaced: usize,
    skipped: usize,
    renamed: usize,
}

/// Sıradaki boş numara: sondaki sayı artar, basamak sayısı korunur (`P009` → `P010`).
#[derive(Default)]
struct Numbers(HashMap<(String, usize), u64>);
impl Numbers {
    fn free(&mut self, name: &str, taken: &HashSet<String>) -> String {
        let digits = name.len() - name.bytes().rev().take_while(u8::is_ascii_digit).count().min(18);
        let (stem, number) = name.split_at(digits);
        let stem = if number.is_empty() { format!("{stem}-") } else { stem.to_owned() };
        let next = self.0.entry((stem.clone(), number.len())).or_insert_with(|| number.parse().unwrap_or(0));
        loop {
            *next += 1;
            let s = format!("{stem}{:0w$}", *next, w = number.len());
            if !taken.contains(&s) {
                return s;
            }
        }
    }
}

fn point_of(r: &pegax_model::EntRef) -> Option<Listed> {
    if r.kind() != Kind::Point {
        return None;
    }
    let f = r.f();
    let data = |k: &str| r.data().iter().find(|d| d.0 == k).map_or("", |d| &d.1[..]);
    Some(Listed {
        name: r.str(0).unwrap_or("").to_owned(),
        at: [f[0], f[1]],
        z: Some(f[2]).filter(|z| !z.is_nan()),
        code: r.str(1).unwrap_or("").to_owned(),
        note: data(NOTE).to_owned(),
        source: data(SOURCE).to_owned(),
        ellipsoidal: data(LEVEL[0]) == LEVEL[1],
        ..Default::default()
    })
}
fn listed(doc: &pegax_model::Document) -> Vec<Listed> {
    doc.entities.iter().filter(|e| !e.is_hidden() && !e.is_paper()).filter_map(|e| point_of(&e)).collect()
}

fn solved(s: &Settings) -> Result<Solution, TaskError> {
    if !s.valid() {
        return Err(TaskError::new("invalid", ""));
    }
    let b = book::parse(&s.book, s.angle);
    if b.known.iter().all(|k| k.at.is_none()) {
        return Err(TaskError::new("survey_known", ""));
    }
    let mut r = solve::solve(&b, s).map_err(|f| match f {
        pegax_survey::net::Fault::Singular => TaskError::new("survey_singular", ""),
        pegax_survey::net::Fault::Diverged => TaskError::new("survey_diverged", ""),
        pegax_survey::net::Fault::TooLarge => TaskError::new("survey_large", pegax_survey::lsq::MAX / 2),
    })?;
    // bilinen noktalar sonda: sonuçta önce hesaplananlar okunur
    r.points.sort_by_key(|p| p.kind == Role::Known);
    Ok(r)
}
fn passed(s: &Settings) -> Result<traverse::Traverse, TaskError> {
    if !s.valid() {
        return Err(TaskError::new("invalid", ""));
    }
    let r = solve::reduce(&book::parse(&s.book, s.angle), s);
    traverse::solve(&r, s).map_err(|f| match f {
        traverse::Fault::Short => TaskError::new("survey_route", ""),
        traverse::Fault::Start(n) => TaskError::new("survey_start", n),
        traverse::Fault::Angle(n) => TaskError::new("survey_angle", n),
        traverse::Fault::Distance(a, b) => TaskError::new("survey_distance", format!("{a} – {b}")),
    })
}

/// Araziden çizime ölçek − 1, ppm: izdüşümün boy ölçeği ve elipsoide indirgeme, R/(R+h). Boy, 100 m'lik iki dik kenarda
/// GRS80 yarıçaplarıyla bulunur; `z` kottur.
pub fn grid_scale(crs: &Crs, at: P2, z: f64) -> Option<f64> {
    let [lat, lon] = crs.inverse(at[0], at[1]);
    let (a, e2) = (6_378_137.0, 0.006_694_380_022_90);
    let phi = lat.to_radians();
    let w = 1.0 - e2 * sin(phi) * sin(phi);
    let (m, n) = (a * (1.0 - e2) / (w * w.sqrt()), a / w.sqrt());
    let (dlat, dlon) = ((50.0 / m).to_degrees(), (50.0 / (n * cos(phi))).to_degrees());
    let side = |u: f64, v: f64| {
        let (p, q) = (crs.forward(lat - u, lon - v), crs.forward(lat + u, lon + v));
        hypot(q[0] - p[0], q[1] - p[1]) / 100.0
    };
    let k = (side(dlat, 0.0) + side(0.0, dlon)) / 2.0;
    let h = z + pegax_geoid::undulation(lat, lon).map_or(0.0, |u| u.0);
    let ppm = (k * (m * n).sqrt() / ((m * n).sqrt() + h) - 1.0) * 1e6;
    // sistemin alanı dışında anlamsız değer çıkar
    (ppm.is_finite() && ppm.abs() <= 5000.0).then_some(ppm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_matches_the_closed_form() {
        // TM, dilim ortası: k = 1; 6371 m yükseklikte −1000 ppm'e yakın
        let turef = pegax_crs::by_epsg(5254).unwrap();
        let n = 4_427_757.0;
        assert!((grid_scale(turef, [500_000.0, n], 0.0).unwrap() + 36.0 / 6.37).abs() < 0.7);
        // dilim kenarı: k ≈ 1 + x²/(2R²)
        let far = grid_scale(turef, [620_000.0, n], 0.0).unwrap() - grid_scale(turef, [500_000.0, n], 0.0).unwrap();
        assert!((far - 120_000f64.powi(2) / 2.0 / 6_375_000f64.powi(2) * 1e6).abs() < 1.0, "{far}");
        let utm = grid_scale(pegax_crs::by_epsg(32636).unwrap(), [500_000.0, n], 0.0).unwrap();
        assert!((utm + 400.0 + 36.0 / 6.37).abs() < 0.7, "{utm}");
        assert_eq!(serde_json::to_value(Column::East).unwrap(), "east");
    }
}

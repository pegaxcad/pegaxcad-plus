//! En kesit şablonları: önizleme, kitaplık (uygulamanın veri klasöründe her şablon bir JSON dosyası), örnek paftadan
//! şablon çıkarma, DWG'den antet alma ve paftaları DWG'ye yazma. Çizimi `pegax_plot::template` yapar.

use crate::task::{value, TaskError};
use crate::utility::Net;
use crate::{UtilitySettings, Work};
use pegax_edit::{path, text};
use pegax_model::{Document, Drawing, Entity, Kind};
use pegax_plot::section::Cross;
use pegax_plot::template::{self, Band, Block, Mark, Template};
use pegax_plot::{Paper, Settings, Words};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Kitaplığın bölümleri.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Group {
    Company,
    Client,
}
impl Group {
    pub(crate) fn folder(self) -> &'static str {
        match self {
            Group::Company => "firma",
            Group::Client => "musteri",
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Job {
    /// `at`: gösterilen kesitin sırası
    Preview {
        template: Box<Template>,
        settings: Box<Settings>,
        words: Box<Words>,
        at: usize,
        utility: Option<Box<UtilitySettings>>,
    },
    List {
        folder: PathBuf,
    },
    /// sürüm numarasını artırır; `was`: adı ya da bölümü değişen şablonun eski yeri
    Store {
        folder: PathBuf,
        group: Group,
        template: Box<Template>,
        was: Option<(Group, String)>,
    },
    Remove {
        folder: PathBuf,
        group: Group,
        name: String,
    },
    /// şablon dosyası (dışa ve içe aktarma)
    Write {
        path: PathBuf,
        template: Box<Template>,
    },
    Read {
        path: PathBuf,
    },
    /// örnek paftadan şablon
    Extract {
        path: PathBuf,
    },
    /// DWG'den antet; 1 birim = `unit` mm
    Title {
        path: PathBuf,
        unit: f64,
    },
}

/// Şablonun hesap yeri: yolun kübaj kesitleri, kanalın hendek kesitleri ya da çizilen kesit çizgisi.
pub(crate) fn sections(w: &Work, t: &Template, words: &Words, utility: Option<&UtilitySettings>) -> Result<Vec<Cross>, TaskError> {
    if t.kind == template::Kind::Sewer {
        let list = match utility {
            Some(u) => w.trenches(Net::Sewer, u)?,
            None => vec![],
        };
        return if list.is_empty() { Err(TaskError::new("template_no_sewer", "")) } else { Ok(list) };
    }
    w.crosses(words).map_err(crate::task::fault)
}

/// Çizimde yol ya da kanal yokken düzenleyicide görünen örnek; yolunki tasarımdaki kesittir. Paftaya basılmaz.
fn example(kind: template::Kind) -> Cross {
    if kind == template::Kind::Sewer {
        let (half, bottom, invert) = (0.47, 98.0, 98.12);
        let area = 2.0 * half * 2.0;
        return Cross {
            name: "B1–B2".into(),
            ground: vec![[-6.0, 100.0], [6.0, 100.0]],
            design: vec![[-half, 100.0], [-half, bottom], [half, bottom], [half, 100.0]],
            areas: [area, area - 2.0 * half * 0.74, 0.0],
            stations: vec![20.0],
            pipe: Some([invert, 0.3, 0.34]),
            extra: vec![
                ("CAP", 300.0),
                ("AKAR_KOTU", invert),
                ("HENDEK_DERINLIGI", 2.0),
                ("HENDEK_GENISLIGI", 2.0 * half),
                ("KUM_ALANI", 2.0 * half * 0.74 - std::f64::consts::PI * 0.17 * 0.17),
            ],
            ..Default::default()
        };
    }
    let ground = [
        [-10.0, 920.72],
        [-6.04, 921.05],
        [-4.5, 921.21],
        [-3.5, 921.33],
        [0.0, 921.8],
        [3.5, 922.27],
        [4.5, 922.39],
        [5.3, 922.48],
        [6.2, 922.57],
        [10.0, 922.87],
    ];
    let design =
        [[-6.04, 921.05], [-4.5, 922.07], [-3.5, 922.11], [0.0, 922.2], [3.5, 922.11], [4.5, 922.07], [5.3, 921.67], [6.2, 922.57]];
    let mut c =
        Cross { name: "0+420".into(), ground: ground.to_vec(), design: design.to_vec(), stations: vec![420.0], ..Default::default() };
    let area = |r: &[[f64; 2]]| {
        let s: f64 = (0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()])).map(|(p, q)| (p[0] - q[0]) * (p[1] + q[1] - 2.0 * r[0][1])).sum();
        s.abs() / 2.0
    };
    for (cut, ring) in template::regions(&c) {
        c.areas[!cut as usize] += area(&ring);
    }
    c
}

impl Work {
    pub(crate) fn template(&self, job: Job) -> Result<Value, TaskError> {
        match job {
            Job::Preview { template: t, settings, words, at, utility } => {
                if !t.valid() {
                    return Err(TaskError::new("invalid", ""));
                }
                let found = sections(self, &t, &words, utility.as_deref());
                let sample = found.is_err();
                let list = found.unwrap_or_else(|_| vec![example(t.kind)]);
                let c = &list[at.min(list.len() - 1)];
                let font = pegax_plot::font::Font::default();
                let p = template::preview(&t, &settings, &words, &font, c);
                Ok(json!({
                    "count": list.len(), "sample": sample, "name": c.name, "size": p.size, "marks": p.marks, "bands": p.bands, "cap": font.cap,
                    "layout": template::layout(&t, &settings, &list)
                }))
            }
            Job::List { folder } => {
                let mut out = vec![];
                for group in [Group::Company, Group::Client] {
                    let Ok(dir) = std::fs::read_dir(folder.join(group.folder())) else { continue };
                    let mut files: Vec<PathBuf> = dir.flatten().map(|e| e.path()).filter(|p| is_template(p)).collect();
                    files.sort();
                    // okunamayan dosya kitaplığı kapatmaz
                    let mut list: Vec<Template> = files.iter().filter_map(|p| read(p).ok()).collect();
                    list.sort_by_key(|t| t.name.to_lowercase());
                    out.extend(list.into_iter().map(|t| json!({ "group": group, "template": t })));
                }
                Ok(Value::Array(out))
            }
            Job::Store { folder, group, template: mut t, was } => {
                t.version += 1;
                let to = place(&folder, group, &t.name, EXTENSION)?;
                let old = was.map(|(g, n)| place(&folder, g, &n, EXTENSION)).transpose()?;
                // başka bir şablonun üstüne sessizce yazılmaz
                if old.as_ref() != Some(&to) && to.exists() {
                    return Err(TaskError::new("template_exists", &t.name));
                }
                write(&to, &t)?;
                if let Some(old) = old.filter(|o| *o != to && o.exists()) {
                    std::fs::remove_file(old).map_err(|e| TaskError::new("save_io", e))?;
                }
                value(t)
            }
            Job::Remove { folder, group, name } => {
                std::fs::remove_file(place(&folder, group, &name, EXTENSION)?).map_err(|e| TaskError::new("save_io", e))?;
                Ok(Value::Null)
            }
            Job::Write { path, template } => {
                if !is_template(&path) {
                    return Err(TaskError::new("save_io", path.display()));
                }
                write(&path, &template)?;
                Ok(Value::Null)
            }
            Job::Read { path } => value(read(&path)?),
            Job::Extract { path } => {
                let (t, found) = extract(&open(&path)?)?;
                Ok(json!({ "template": t, "found": found }))
            }
            Job::Title { path, unit } => {
                if !(1e-3..=1e4).contains(&unit) {
                    return Err(TaskError::new("invalid", ""));
                }
                value(block(&open(&path)?, unit)?)
            }
        }
    }
}

pub const EXTENSION: &str = "pegaxkesit";
fn is_template(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
}
/// Adın dosyası. Dosya adında kullanılamayan harf `%` ile yazılır: ayrı adlar ayrı dosyalarda durur.
pub(crate) fn place(folder: &Path, group: Group, name: &str, extension: &str) -> Result<PathBuf, TaskError> {
    let name = name.trim();
    if name.is_empty() || name.len() > 120 {
        return Err(TaskError::new("template_name", ""));
    }
    let safe: String = name
        .chars()
        .map(|c| if c.is_control() || "%/\\:*?\"<>|.".contains(c) { format!("%{:02X}", c as u32) } else { c.to_string() })
        .collect();
    Ok(folder.join(group.folder()).join(format!("{safe}.{extension}")))
}
#[derive(Serialize, Deserialize)]
struct File {
    format: String,
    template: Template,
}
const FORMAT: &str = "PegaXCad+ en kesit şablonu";
fn write(path: &Path, t: &Template) -> Result<(), TaskError> {
    if !t.valid() {
        return Err(TaskError::new("invalid", ""));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| TaskError::new("save_io", e))?;
    }
    let bytes =
        serde_json::to_vec_pretty(&File { format: FORMAT.into(), template: t.clone() }).map_err(|e| TaskError::new("internal", e))?;
    pegax_io::replace(path, |f| std::io::Write::write_all(f, &bytes)).map_err(|e| TaskError::new("save_io", e))
}
fn read(path: &Path) -> Result<Template, TaskError> {
    let bytes = std::fs::read(path).map_err(|e| TaskError::new("io", e))?;
    let f: File = serde_json::from_slice(&bytes).map_err(|e| TaskError::new("template_file", e))?;
    if f.format != FORMAT || !f.template.valid() {
        return Err(TaskError::new("template_file", ""));
    }
    Ok(f.template)
}

/// Paftaların DWG'si: gerçek ölçüde (1 birim = 1 m), paftalar yan yana.
pub(crate) fn document(t: &Template, pages: &[([f64; 2], Vec<Mark>)], black: bool) -> Document {
    let k = t.scale / 1000.0;
    let mut doc = Document::default();
    doc.ensure_layer0();
    let mut x0 = 0.0;
    let color = |c: u32| if black { None } else { Some(c) };
    for (size, marks) in pages {
        let to = |p: &[f64; 2]| [(x0 + p[0]) * k, p[1] * k];
        let mut put = |e: Option<Entity>, layer: &str, rgb: u32| {
            if let Some(mut e) = e {
                doc.add_layer(layer, 0xffff_ffff);
                e.layer = Some(layer.into());
                // siyah, zemine göre siyah ya da beyaz görünen 7'dir
                match color(rgb).filter(|c| *c != 0) {
                    Some(c) => e.true_color = Some(c),
                    None => e.color = 7,
                }
                doc.push(&e);
            }
        };
        for m in marks {
            match m {
                Mark::Line { points, width, color, layer, .. } => {
                    let v: Vec<[f64; 4]> = points.iter().map(to).map(|p| [p[0], p[1], 0.0, 0.0]).collect();
                    let closed = v.len() > 3 && v[0] == v[v.len() - 1];
                    let mut e = path(&v, closed);
                    if let Some(e) = &mut e {
                        e.lineweight = Some((width * 100.0).round() as i32);
                    }
                    put(e, layer, *color);
                }
                Mark::Area { points, color, layer } => {
                    let ring: Vec<f64> = points.iter().flat_map(to).collect();
                    for t in pegax_geom::triangulate::ear_clip(&ring).as_chunks::<3>().0 {
                        let f =
                            [t[0], t[1], t[2], t[2]].iter().flat_map(|i| [ring[2 * *i as usize], ring[2 * *i as usize + 1], 0.0]).collect();
                        put(Some(Entity::new(Kind::Solid, f, vec![])), layer, *color);
                    }
                }
                Mark::Text { at, text: s, h, rot, align, color, layer } => {
                    let p = to(at);
                    let half = |v: f64, k: [i32; 3]| {
                        if v == 0.0 {
                            k[0]
                        } else if v < 1.0 {
                            k[1]
                        } else {
                            k[2]
                        }
                    };
                    let align = [half(align[0], [0, 1, 2]), half(align[1], [0, 2, 3])];
                    put(Some(text([p[0], p[1], 0.0], h * k, *rot, s, align)), layer, *color);
                }
            }
        }
        x0 += size[0] + 20.0;
    }
    doc
}

fn open(path: &Path) -> Result<Drawing, TaskError> {
    let (doc, _) = crate::Origin::read(path).map_err(|e| TaskError::new("template_open", e))?;
    Ok(pegax_model::tessellate(&doc, Default::default()))
}
/// Çizimdeki parçalar, dünya koordinatında.
fn segments(d: &Drawing) -> impl Iterator<Item = [[f64; 2]; 2]> + '_ {
    let at = |x: f32, y: f32| [x as f64 + d.origin[0], y as f64 + d.origin[1]];
    d.buckets.iter().flat_map(move |b| b.segs.iter().map(move |s| [at(s[0], s[1]), at(s[2], s[3])]))
}

/// Antet: çizimdeki bütün çizgiler ve yazılar, `unit` ile mm'ye.
fn block(d: &Drawing, unit: f64) -> Result<Block, TaskError> {
    let lines: Vec<_> = segments(d).collect();
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for p in lines.iter().flatten() {
        b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
    }
    if lines.is_empty() {
        return Err(TaskError::new("template_title_empty", ""));
    }
    // antet, paftaya her gün yeniden çizilir; bütün bir harita antet değildir
    if lines.len() > 20_000 {
        return Err(TaskError::new("template_title_large", ""));
    }
    let size = [(b[2] - b[0]) * unit, (b[3] - b[1]) * unit];
    if !size.iter().all(|v| (1.0..2000.0).contains(v)) {
        return Err(TaskError::new("template_title_size", format!("{:.1} × {:.1} mm", size[0], size[1])));
    }
    let to = |p: [f64; 2]| [0, 1].map(|k| ((p[k] - b[k]) * unit * 1000.0).round() / 1000.0);
    let texts = labels(d).into_iter().map(|l| (to(l.start), l.text, l.h * unit, l.rot)).collect();
    // uç uca parçalar tek çizgi olur
    let mut out: Vec<Vec<[f64; 2]>> = vec![];
    for [p, q] in lines.into_iter().map(|s| s.map(to)) {
        match out.last_mut() {
            Some(l) if l[l.len() - 1] == p => l.push(q),
            _ => out.push(vec![p, q]),
        }
    }
    Ok(Block { size, lines: out, texts })
}

struct Label {
    /// ortası
    at: [f64; 2],
    /// tabanın solu
    start: [f64; 2],
    text: String,
    h: f64,
    rot: f64,
    layer: String,
}
fn labels(d: &Drawing) -> Vec<Label> {
    let font = pegax_plot::font::Font::default();
    d.texts
        .iter()
        .filter(|t| !t.text.trim().is_empty() && t.height > 0.0)
        .map(|t| {
            let rot = t.rot_deg.to_radians();
            let (s, c) = (pegax_geom::math::sin(rot), pegax_geom::math::cos(rot));
            let w = font.width(&t.text) * t.height / font.cap * t.width_factor;
            // yatay 0 sol 1 orta 2 sağ; düşey 0 taban 2 orta 3 üst
            let ax = match t.h_align {
                1 | 4 => 0.5,
                2 => 1.0,
                _ => 0.0,
            };
            let ay = match t.v_align {
                2 => 0.5,
                3 => 1.0,
                _ => 0.0,
            };
            let from = |u: f64, v: f64| [t.x + (u * c - v * s), t.y + (u * s + v * c)];
            Label {
                start: from(-ax * w, -ay * t.height),
                at: from((0.5 - ax) * w, (0.5 - ay) * t.height),
                text: t.text.trim().to_string(),
                h: t.height,
                rot: t.rot_deg,
                layer: d.layers[t.layer as usize].name.clone(),
            }
        })
        .collect()
}

/// Büyük harf, Türkçe harfler sadeleşmiş: "Zemin Kotu" → "ZEMIN KOTU".
fn plain(s: &str) -> String {
    s.chars()
        .flat_map(|c| {
            match c {
                'ı' | 'i' | 'İ' => 'I',
                'ş' | 'Ş' => 'S',
                'ğ' | 'Ğ' => 'G',
                'ü' | 'Ü' => 'U',
                'ö' | 'Ö' => 'O',
                'ç' | 'Ç' => 'C',
                c => c,
            }
            .to_uppercase()
        })
        .collect()
}
/// Sayı ve ondalık basamağı: "921,05" → (921.05, 2, virgül).
fn number(s: &str) -> Option<(f64, usize, bool)> {
    let t = s.replace(',', ".");
    let good = t.bytes().all(|b| b.is_ascii_digit() || b".+-".contains(&b)) && t.bytes().any(|b| b.is_ascii_digit());
    let v: f64 = t.parse().ok().filter(|_| good)?;
    Some((v, t.split_once('.').map_or(0, |p| p.1.len()), s.contains(',')))
}
/// Bant başlığının anlattığı değişken.
fn meaning(title: &str) -> Option<&'static str> {
    let t = plain(title);
    let any = |w: &[&str]| w.iter().any(|w| t.contains(w));
    if any(&["MESAFE", "UZAKLIK", "OFFSET", "DISTANCE"]) {
        return Some("EKSEN_MESAFESI");
    }
    if any(&["FARK", "KAZI-DOLGU", "DIFFERENCE"]) {
        return Some("KOT_FARKI");
    }
    if any(&["ZEMIN", "ARAZI", "SIYAH", "GROUND", "EXISTING"]) {
        return Some("ZEMIN_KOTU");
    }
    any(&["PROJE", "KIRMIZI", "TESVIYE", "PLATFORM", "DESIGN", "PROPOSED"]).then_some("PROJE_KOTU")
}

/// Örnekten bulunanlar; bulunmayan alan hazır değerde kalır ve arayüzde söylenir.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Found {
    pub bands: usize,
    pub scale: bool,
    pub title: bool,
    pub boxes: bool,
    /// anlaşılamayan satır başlıkları
    pub unknown: Vec<String>,
}

/// Örnek pafta: başlığı tanınan ve karşısında sayılar olan satırlar banttır. Kâğıt ölçüsü, eksen mesafesi yazılarının
/// aralığından (1 m kaç birim) ve paftadaki "1:100" yazısından bulunur.
fn extract(d: &Drawing) -> Result<(Template, Found), TaskError> {
    let all = labels(d);
    let numbers: Vec<(&Label, f64, usize, bool)> = all.iter().filter_map(|l| number(&l.text).map(|n| (l, n.0, n.1, n.2))).collect();
    let mut rows: Vec<[f64; 3]> = segments(d)
        .filter(|[a, b]| (a[1] - b[1]).abs() < 1e-6 * (a[0] - b[0]).abs())
        .map(|[a, b]| [a[1], a[0].min(b[0]), a[0].max(b[0])])
        .collect();
    rows.sort_by(|a, b| a[0].total_cmp(&b[0]));
    // başlığın hemen altındaki ve üstündeki, başlıktan sayılara uzanan yatay çizgiler satırın sınırıdır
    struct Row<'a> {
        title: &'a Label,
        value: &'static str,
        low: f64,
        high: f64,
        cells: Vec<(&'a Label, f64, usize, bool)>,
    }
    let mut found: Vec<Row> = vec![];
    let mut unknown = vec![];
    for l in all.iter().filter(|l| number(&l.text).is_none() && l.rot.rem_euclid(180.0) < 1.0) {
        let covers = |r: &&[f64; 3]| r[1] <= l.start[0] && r[2] >= l.at[0] + (l.at[0] - l.start[0]);
        let i = rows.partition_point(|r| r[0] <= l.at[1]);
        let far = |r: &&[f64; 3]| (r[0] - l.at[1]).abs() <= 40.0 * l.h;
        let low = rows[..i].iter().rev().take_while(far).find(covers);
        let high = rows[i..].iter().take_while(far).find(covers);
        let (Some(low), Some(high)) = (low, high) else { continue };
        let end = low[2].min(high[2]);
        let inside = |c: &Label| c.at[1] > low[0] && c.at[1] < high[0] && c.at[0] > l.at[0] && c.at[0] < end;
        let cells: Vec<_> = numbers.iter().filter(|c| inside(c.0)).copied().collect();
        if cells.len() < 3 {
            continue;
        }
        match meaning(&l.text) {
            Some(value) => found.push(Row { title: l, value, low: low[0], high: high[0], cells }),
            None => unknown.push(l.text.clone()),
        }
    }
    // paftada birden çok kesit varsa ilk (en üst sol) çizelge alınır
    let first =
        found
            .iter()
            .map(|r| (r.title.start[0], r.high))
            .reduce(|a, b| if b.1 > a.1 + 1e-6 || (b.1 >= a.1 - 1e-6 && b.0 < a.0) { b } else { a });
    let Some((x, _)) = first else { return Err(TaskError::new("template_no_bands", "")) };
    found.retain(|r| (r.title.start[0] - x).abs() < 3.0 * r.title.h);
    found.sort_by(|a, b| b.high.total_cmp(&a.high));
    // bitişik satırlar
    let mut table: Vec<Row> = vec![];
    for r in found {
        if table.last().is_none_or(|q| (q.low - r.high).abs() < 0.5 * (r.high - r.low) && q.value != r.value) {
            table.push(r);
        }
    }
    // 1 m kaç birim: eksen mesafesi yazılarının yerine doğru uydurulur
    let unit = table.iter().find(|r| r.value == "EKSEN_MESAFESI").and_then(|r| {
        let n = r.cells.len() as f64;
        let [mx, mv] = [r.cells.iter().map(|c| c.0.at[0]).sum::<f64>() / n, r.cells.iter().map(|c| c.1).sum::<f64>() / n];
        let (sxy, svv) = r.cells.iter().fold((0.0, 0.0), |s, c| (s.0 + (c.0.at[0] - mx) * (c.1 - mv), s.1 + (c.1 - mv) * (c.1 - mv)));
        (svv > 0.0 && sxy > 0.0).then_some(sxy / svv)
    });
    let scale = all.iter().find_map(|l| {
        let t = l.text.replace(' ', "");
        let at = t.find("1:").or_else(|| t.find("1/"))?;
        let v: String = t[at + 2..].chars().take_while(char::is_ascii_digit).collect();
        v.parse::<f64>().ok().filter(|v| (10.0..=5000.0).contains(v))
    });
    // ölçek yazısı yoksa birimin mm (kâğıt ölçüsü) olduğu varsayılır
    let mm = match (unit, scale) {
        (Some(u), Some(s)) => 1000.0 / s / u,
        _ => 1.0,
    };
    let round = |v: f64, k: f64| (v / k).round() * k;
    let mut t = Template { scale: scale.or(unit.map(|u| round(1000.0 / u, 1.0))).unwrap_or(100.0), ..Default::default() };
    for r in &table {
        let c = &r.cells[0];
        let vertical = (c.0.rot.rem_euclid(180.0) - 90.0).abs() < 1.0;
        t.bands.push(Band {
            title: r.title.text.clone(),
            value: format!("{{{}}}", r.value),
            format: if c.2 == 0 { "0".into() } else { format!("0.{}", "0".repeat(c.2.min(6))) },
            text: round(c.0.h * mm, 0.1).clamp(0.5, 20.0),
            vertical,
            height: round((r.high - r.low) * mm, 0.5).clamp(2.0, 100.0),
            layer: c.0.layer.clone(),
            ..Default::default()
        });
    }
    if table[0].cells.iter().any(|c| c.3) {
        t.decimal = ",".into();
    }
    // çizelgenin üstündeki ilk km başlığı
    let top = table[0].high;
    let nearest = |f: &dyn Fn(&str) -> bool| {
        all.iter().filter(|l| l.start[1] > top && f(&l.text)).min_by(|a, b| (a.start[1] - top).total_cmp(&(b.start[1] - top)))
    };
    let title =
        nearest(&|s| station(s).is_some()).and_then(|l| station(&l.text).map(|r| format!("{}{{KM}}{}", &l.text[..r.0], &l.text[r.1..])));
    t.title = title.clone().unwrap_or_else(|| "{KM}".into());
    let area = |words: &[&str], name: &str| {
        let l = nearest(&|s| {
            let p = plain(s);
            words.iter().any(|w| p.contains(w)) && last_number(s).is_some()
        })?;
        let (a, b) = last_number(&l.text)?;
        Some((l.start[1], format!("{}{{{name}}}{}", &l.text[..a], &l.text[b..])))
    };
    let mut boxes: Vec<_> =
        [area(&["DOLGU", "FILL"], "DOLGU_ALANI"), area(&["KAZI", "YARMA", "CUT"], "KAZI_ALANI")].into_iter().flatten().collect();
    boxes.sort_by(|a, b| b.0.total_cmp(&a.0));
    t.boxes = boxes.into_iter().map(|b| b.1).collect();
    unknown.sort();
    unknown.dedup();
    let found = Found { bands: t.bands.len(), scale: scale.is_some(), title: title.is_some(), boxes: !t.boxes.is_empty(), unknown };
    if t.paper == Paper::A3 && !t.valid() {
        return Err(TaskError::new("template_no_bands", ""));
    }
    Ok((t, found))
}
/// "km 0+420.00" içindeki kilometrenin yeri (bayt).
fn station(s: &str) -> Option<(usize, usize)> {
    let plus = s.find('+')?;
    let from = s[..plus].rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| i + s[i..].chars().next().map_or(1, char::len_utf8));
    let tail = s[plus + 1..].find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).map_or(s.len(), |i| plus + 1 + i);
    let digits = s[plus + 1..tail].bytes().take_while(u8::is_ascii_digit).count();
    (from < plus && digits == 3).then_some((from, tail))
}
/// Metnin son sayısı; birimdeki rakam ("m2") sayılmaz.
fn last_number(s: &str) -> Option<(usize, usize)> {
    let mut best = None;
    let mut at = 0;
    while at < s.len() {
        let Some(i) = s[at..].find(|c: char| c.is_ascii_digit()).map(|i| at + i) else { break };
        let j = s[i..].find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).map_or(s.len(), |k| i + k);
        if !s[..i].ends_with(|c: char| c.is_alphabetic()) {
            best = Some((i, j));
        }
        at = j;
    }
    best
}

//! Pafta seti: ekrandaki görüntüsü, dosyaya basılması (arka planda) ve setin kendiliğinden kurulması (ulusal bölümleme, yol boyunca).

use crate::exchange::{system, write_bytes};
use crate::refs::{Laid, Laying};
use crate::task::{fault, value, TaskError};
use crate::work::drawn_at;
use crate::Work;
use pegax_calc::station::Region;
use pegax_crs::Crs;
use pegax_geom::math::{atan2, hypot};
use pegax_model::Drawing;
use pegax_plot::index::{cover, dms, Cell};
use pegax_plot::layout::{draw, number, Feed};
use pegax_plot::pdf::Pdf;
use pegax_plot::section::{Profile, HEAD};
use pegax_plot::{sheet, Fault, Layered, Layout, Paper, Port, PortView, Setup, Tile, Words};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

type P2 = [f64; 2];

/// Bir pafta setini çizmek için gerekenler.
#[derive(Clone, Debug, Deserialize)]
pub struct Set {
    pub list: Vec<Layout>,
    /// antet
    pub settings: pegax_plot::Settings,
    pub words: Words,
    #[serde(default)]
    pub crs: i32,
    #[serde(default)]
    pub shifts: Vec<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    Pdf,
    Png,
    Tiff,
    Svg,
}
impl Format {
    fn extension(self) -> &'static str {
        match self {
            Format::Pdf => "pdf",
            Format::Png => "png",
            Format::Tiff => "tif",
            Format::Svg => "svg",
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Job {
    /// Paftanın görüntüsü: yazılacak PDF sayfasının kendisinden, PNG (base64).
    Show {
        set: Set,
        index: usize,
        dpi: f64,
    },
    /// Seçilen paftaları arka planda yazmaya başlar. PDF tek dosyadır, `apart` ise ötekiler gibi her pafta ayrı dosyadır.
    Write {
        set: Set,
        which: Vec<usize>,
        format: Format,
        path: PathBuf,
        #[serde(default)]
        dpi: f64,
        #[serde(default)]
        apart: bool,
    },
    /// Arka plandaki işin durumu.
    Status,
    Cancel,
    /// Alanı kaplayan ulusal bölümleme paftaları; kâğıt, paftanın sığdığı en küçüktür.
    Tiles {
        /// doğu, kuzey: en küçük ve en büyük
        area: [f64; 4],
        scale: f64,
        setup: Setup,
        crs: i32,
        #[serde(default)]
        shifts: Vec<i32>,
    },
    /// Yol boyunca: üstte dönen plan, altında aynı istasyonların boy kesiti.
    Along {
        scale: f64,
        setup: Setup,
        /// paftanın adı: `{0}`–`{1}` istasyonlar
        name: String,
        words: Words,
    },
    /// Başka projenin paftaları ve sayfa ayarları.
    Take {
        path: PathBuf,
    },
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct State {
    running: bool,
    total: usize,
    done: usize,
    /// yazılan paftanın adı
    now: String,
    files: Vec<PathBuf>,
    errors: Vec<Error>,
    cancelled: bool,
}
#[derive(Clone, Debug, Serialize)]
struct Error {
    name: String,
    code: &'static str,
    detail: String,
}
/// Arka plandaki iş.
#[derive(Default)]
pub(crate) struct Batch {
    state: Arc<Mutex<State>>,
    stop: Arc<AtomicBool>,
}
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Ölçekten bağımsız çizilenler.
struct Stock {
    /// çizimin katmanları: adı, görünür mü, basılmıyor mu
    layers: Vec<(String, bool, bool)>,
    contours: Arc<Drawing>,
    road: Option<Drawing>,
    laid: Vec<Laid>,
    pictures: Vec<Laying>,
    profile: Option<Profile>,
    regions: Vec<Region>,
    start: f64,
    crs: Option<Crs>,
}
impl Stock {
    /// Basılamıyorsa nedeni.
    fn problem(&self, l: &Layout) -> Option<TaskError> {
        if !l.is_valid() {
            return Some(TaskError::new("invalid", ""));
        }
        let profile = l.ports.iter().any(|p| p.view != PortView::Plan);
        (profile && self.profile.is_none()).then(|| fault(Fault::NoRoad))
    }
    fn page(&self, pdf: &mut Pdf, set: &Set, i: usize, at: &mut dyn FnMut(f64) -> Arc<Drawing>) {
        let ports = &set.list[i].ports;
        let drawn: Vec<Arc<Drawing>> = ports.iter().map(|p| at(p.scale)).collect();
        let off = |p: &Port, name: &str| p.hidden.iter().any(|h| h == name);
        let own: Vec<Vec<bool>> = ports.iter().map(|p| self.layers.iter().map(|(n, v, _)| *v && !off(p, n)).collect()).collect();
        let shown = |q: f64| match self.regions.iter().find(|r| q - self.start <= r.to + 1e-6).or(self.regions.last()) {
            Some(r) => set.words.km(r.shown(q - self.start)),
            None => set.words.num(q, 2),
        };
        let skip: Vec<bool> = self.layers.iter().map(|l| l.2).collect();
        let mut feeds = vec![];
        for ((p, d), own) in ports.iter().zip(&drawn).zip(&own) {
            let mut parts: Vec<Layered> =
                self.laid.iter().map(|l| Layered { drawing: &l.drawing, visible: &l.visible, skip: vec![] }).collect();
            if p.terrain {
                parts.push(Layered { drawing: &self.contours, visible: &[], skip: vec![] });
            }
            parts.push(Layered { drawing: d, visible: own, skip: skip.clone() });
            if p.terrain {
                parts.extend(self.road.iter().map(|d| Layered { drawing: d, visible: &[], skip: vec![] }));
            }
            let geo = self.crs.as_ref().and_then(|c| {
                let [a, b, x, y] = p.sheet().corners().map(|q| c.own_place(q[0], q[1]));
                Some(([a, y, x, b], c.epsg, c.wkt()?))
            });
            feeds.push(Feed {
                parts,
                pictures: self.pictures.iter().filter_map(Laying::picture).collect(),
                map: None,
                profile: self.profile.as_ref().map(|d| (d, &shown as &dyn Fn(f64) -> String)),
                geo: geo.filter(|g| g.0.iter().flatten().all(|v| v.is_finite())),
            });
        }
        draw(pdf, &set.list, i, &set.settings, &set.words, feeds);
    }
}

fn image(e: pegax_raster::Error) -> TaskError {
    match e {
        pegax_raster::Error::TooLarge => TaskError::new("plot_pixels", ""),
        e => TaskError::new("internal", e),
    }
}
fn drawn_in(format: Format, pdf: Vec<u8>, dpi: f64) -> Result<Vec<u8>, TaskError> {
    match format {
        Format::Pdf => Ok(pdf),
        Format::Png => pegax_raster::png(&pdf, 0, dpi).map_err(image),
        Format::Tiff => pegax_raster::tiff(&pdf, 0, dpi).map_err(image),
        Format::Svg => pegax_raster::svg(&pdf, 0).map(String::into_bytes).map_err(image),
    }
}
/// Dosya adında geçemeyecek harfler çizgi olur.
fn file_name(s: &str) -> String {
    s.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '-' } else { c }).collect::<String>().trim().to_owned()
}

/// Kâğıdın, paftanın sığdığı en küçüğü.
fn sized(setup: &Setup, need: P2) -> Option<Setup> {
    let all = [Paper::A4, Paper::A3, Paper::A2, Paper::A1, Paper::A0].into_iter().flat_map(|p| [(p, true), (p, false)]);
    let mut list = all.map(|(paper, landscape)| Setup { paper, landscape, ..setup.clone() });
    list.find(|s| {
        let [x0, y0, x1, y1] = room(s);
        x1 - x0 >= need[0] && y1 - y0 >= need[1]
    })
}
fn room(s: &Setup) -> [f64; 4] {
    sheet::room(&Layout { setup: s.clone(), ..Default::default() }.settings(&Default::default()))
}

impl Work {
    fn stock(&self, set: &Set) -> Result<Stock, TaskError> {
        let terrain = self.current_terrain();
        let road = terrain.works();
        let (laid, pictures) = self.laid();
        let e = self.editor();
        Ok(Stock {
            layers: e.doc().layers.iter().map(|l| (l.name.clone(), true, l.more.no_plot || l.more.gone)).collect(),
            contours: terrain.overlay(),
            road: terrain.road_document().map(|d| pegax_model::tessellate(&d, Default::default())),
            laid,
            pictures,
            profile: road.as_ref().map(crate::output::road_profile),
            regions: road.as_ref().map(|r| r.design().regions()).unwrap_or_default(),
            start: road.as_ref().map_or(0.0, |r| r.design().start),
            crs: if set.crs == 0 { None } else { Some(system(set.crs, &set.shifts)?) },
        })
    }

    pub(crate) fn sheets_job(&self, job: Job) -> Result<Value, TaskError> {
        match job {
            Job::Show { set, index, dpi } => {
                let l = set.list.get(index).ok_or_else(|| TaskError::new("invalid", ""))?;
                let stock = self.stock(&set)?;
                if let Some(e) = stock.problem(l) {
                    return Err(e);
                }
                let mut pdf = Pdf::default();
                stock.page(&mut pdf, &set, index, &mut |s| self.drawing_at(s));
                let png = pegax_raster::png(&pdf.finish(""), 0, dpi).map_err(image)?;
                use base64::Engine;
                Ok(json!({ "image": base64::engine::general_purpose::STANDARD.encode(png), "size": l.settings(&set.settings).size() }))
            }
            Job::Write { set, which, format, path, dpi, apart } => self.start(set, which, format, path, dpi, apart),
            Job::Status => value(&*lock(&lock(&self.batch).state)),
            Job::Cancel => {
                lock(&self.batch).stop.store(true, Ordering::Relaxed);
                Ok(Value::Null)
            }
            Job::Tiles { area, scale, setup, crs, shifts } => value(tiles(area, scale, &setup, &system(crs, &shifts)?)?),
            Job::Along { scale, setup, name, words } => value(self.along(scale, &setup, &name, &words)?),
            Job::Take { path } => {
                let p = crate::open(&path).map_err(|e| TaskError::new("project_corrupt", e))?.project;
                Ok(json!({ "sheets": p.modules.sheets, "setups": p.modules.setups }))
            }
        }
    }

    /// Çizimin kopyasıyla ayrı iş parçacığında: yazılırken çizime devam edilir, değişiklik çıktıya karışmaz.
    fn start(&self, set: Set, which: Vec<usize>, format: Format, path: PathBuf, dpi: f64, apart: bool) -> Result<Value, TaskError> {
        let raster = matches!(format, Format::Png | Format::Tiff);
        if which.is_empty() || which.iter().any(|i| *i >= set.list.len()) || raster && !(10.0..=2400.0).contains(&dpi) {
            return Err(TaskError::new("invalid", ""));
        }
        let mut batch = lock(&self.batch);
        if lock(&batch.state).running {
            return Err(TaskError::new("plot_busy", ""));
        }
        let stock = self.stock(&set)?;
        let mut editor = self.editor().clone();
        let state = Arc::new(Mutex::new(State { running: true, total: which.len(), ..Default::default() }));
        let stop = Arc::new(AtomicBool::new(false));
        *batch = Batch { state: state.clone(), stop: stop.clone() };
        let total = which.len();
        std::thread::spawn(move || {
            /// İş nasıl biterse bitsin bittiği söylenir.
            struct End(Arc<Mutex<State>>);
            impl Drop for End {
                fn drop(&mut self) {
                    let mut s = lock(&self.0);
                    if std::thread::panicking() {
                        let name = s.now.clone();
                        s.errors.push(Error { name, code: "internal", detail: String::new() });
                    }
                    s.running = false;
                }
            }
            let _end = End(state.clone());
            let mut drawn: Vec<(f64, Arc<Drawing>)> = vec![];
            let mut at = |scale: f64| {
                if let Some(d) = drawn.iter().find(|d| d.0 == scale) {
                    return d.1.clone();
                }
                let d = drawn_at(&mut editor, scale);
                drawn.push((scale, d.clone()));
                d
            };
            let apart = apart || format != Format::Pdf;
            let one = |k: usize| match (apart, which.len()) {
                (true, 2..) => {
                    let stem = path.file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
                    // aynı numaralı paftalar birbirinin üstüne yazılmaz
                    let no = number(&set.list, which[k]);
                    let twin = which[..k].iter().filter(|i| number(&set.list, **i) == no).count();
                    let twin = if twin > 0 { format!("({})", twin + 1) } else { String::new() };
                    path.with_file_name(format!("{stem}_{}{twin}.{}", file_name(&no), format.extension()))
                }
                _ => path.clone(),
            };
            let failed = |i: usize, e: TaskError| {
                let name = format!("{} {}", number(&set.list, i), set.list[i].name);
                lock(&state).errors.push(Error { name: name.trim().to_owned(), code: e.code, detail: e.detail });
            };
            let mut all = Pdf::default();
            for (k, i) in which.iter().copied().enumerate() {
                if stop.load(Ordering::Relaxed) {
                    lock(&state).cancelled = true;
                    return;
                }
                lock(&state).now = format!("{} {}", number(&set.list, i), set.list[i].name).trim().to_owned();
                if let Some(e) = stock.problem(&set.list[i]) {
                    failed(i, e);
                } else if apart {
                    let mut pdf = Pdf::default();
                    stock.page(&mut pdf, &set, i, &mut at);
                    let to = one(k);
                    match drawn_in(format, pdf.finish(&set.list[i].name), dpi).and_then(|b| write_bytes(&to, &b)) {
                        Ok(()) => lock(&state).files.push(to),
                        Err(e) => failed(i, e),
                    }
                } else {
                    stock.page(&mut all, &set, i, &mut at);
                }
                lock(&state).done = k + 1;
            }
            if !apart && all.pages() > 0 {
                match write_bytes(&path, &all.finish(&set.settings.project)) {
                    Ok(()) => lock(&state).files.push(path.clone()),
                    Err(e) => failed(which[0], e),
                }
            }
        });
        Ok(json!({ "total": total }))
    }

    /// Yol boyunca paftalar.
    fn along(&self, scale: f64, setup: &Setup, name: &str, words: &Words) -> Result<Vec<Layout>, TaskError> {
        let r = self.current_terrain().works().ok_or_else(|| fault(Fault::NoRoad))?;
        let (d, a) = (r.design(), &r.design().alignment);
        let k = scale / 1000.0;
        let [x0, y0, x1, y1] = room(setup);
        // boy kesitin çizelgesi yer tutar; plan kalanı alır
        let split = y0 + ((y1 - y0) * 0.5).max(120.0);
        if !(1.0..=1e6).contains(&scale) || y1 - split < 40.0 {
            return Err(TaskError::new("plot_small", ""));
        }
        let long = ((x1 - x0 - HEAD - 6.0) / 10.0).floor() * 10.0 * k;
        let half = (y1 - split) / 2.0 * 0.85 * k;
        let at = |s: f64| a.at(s).p;
        // parçanın uçlarını birleştiren doğrudan sapması pencereye sığmalı
        let fits = |from: f64, to: f64| {
            let (p, q) = (at(from), at(to));
            let l = hypot(q[0] - p[0], q[1] - p[1]);
            let u = [(q[0] - p[0]) / l, (q[1] - p[1]) / l];
            l > 0.0
                && (0..=40).all(|i| {
                    let m = at(from + (to - from) * f64::from(i) / 40.0);
                    ((m[1] - p[1]) * u[0] - (m[0] - p[0]) * u[1]).abs() <= half
                })
        };
        let regions = d.regions();
        let km = |s: f64| match regions.iter().find(|r| s <= r.to + 1e-6).or(regions.last()) {
            Some(r) => words.km(r.shown(s)),
            None => words.km(s),
        };
        let mut out = vec![];
        let mut from = 0.0;
        while from < a.length - 1e-6 {
            let mut to = (from + long).min(a.length);
            while !fits(from, to) && to - from > long / 50.0 {
                to = from + (to - from) * 0.9;
            }
            if out.len() == pegax_plot::plan::MAX_SHEETS {
                return Err(fault(Fault::TooMany));
            }
            let (p, q) = (at(from), at(to));
            let turn = atan2(q[1] - p[1], q[0] - p[0]);
            // planın başı, boy kesitin başıyla aynı düşeydedir
            let middle = (x0 + x1) / 2.0 - (x0 + HEAD);
            let u = [pegax_geom::math::cos(turn), pegax_geom::math::sin(turn)];
            let center = [p[0] + u[0] * middle * k, p[1] + u[1] * middle * k];
            let frame = |a: f64, b: f64| vec![[x0, a], [x1, a], [x1, b], [x0, b]];
            let (first, last) = (km(from), km(to));
            out.push(Layout {
                name: name.replace("{0}", &first).replace("{1}", &last),
                setup: setup.clone(),
                ports: vec![
                    Port { frame: frame(split, y1), center, scale, rot: turn.to_degrees(), grid: true, ..Default::default() },
                    Port {
                        frame: frame(y0, split),
                        view: PortView::Profile { from: from + d.start, to: to + d.start },
                        scale,
                        ..Default::default()
                    },
                ],
                ..Default::default()
            });
            from = to;
        }
        Ok(out)
    }
}

/// Bölümleme paftaları.
fn tiles(area: [f64; 4], scale: f64, setup: &Setup, c: &Crs) -> Result<Vec<Layout>, TaskError> {
    /// kutunun kenarı bu kadar parçada coğrafi kutuya çevrilir
    const PARTS: usize = 16;
    if !(area[0] < area[2] && area[1] < area[3]) {
        return Err(fault(Fault::Empty));
    }
    let edge = (0..=PARTS).flat_map(|i| {
        let t = i as f64 / PARTS as f64;
        let (x, y) = (area[0] + (area[2] - area[0]) * t, area[1] + (area[3] - area[1]) * t);
        [[x, area[1]], [x, area[3]], [area[0], y], [area[2], y]]
    });
    let b = edge.map(|p| c.own_place(p[0], p[1])).fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, g| {
        [b[0].min(g[0]), b[1].min(g[1]), b[2].max(g[0]), b[3].max(g[1])]
    });
    if !b.iter().all(|v| v.is_finite()) {
        return Err(fault(Fault::Empty));
    }
    let cells = cover(b, scale, 100 * pegax_plot::plan::MAX_SHEETS).ok_or_else(|| fault(Fault::TooMany))?;
    let mut out = vec![];
    for cell in cells {
        let [south, west, north, east] = cell.bounds();
        let q = [[south, west], [south, east], [north, east], [north, west]].map(|g| c.own_forward(g[0], g[1]));
        let low = |k: usize| q.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
        let high = |k: usize| q.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max);
        // coğrafi kutunun köşesinde kalıp çizime değmeyen
        if low(0) > area[2] || high(0) < area[0] || low(1) > area[3] || high(1) < area[1] {
            continue;
        }
        if out.len() == pegax_plot::plan::MAX_SHEETS {
            return Err(fault(Fault::TooMany));
        }
        let center = [(low(0) + high(0)) / 2.0, (low(1) + high(1)) / 2.0];
        let mm = |v: f64| v * 1000.0 / scale;
        // kenarda koordinat, köşe ve komşu yazıları
        let need = [mm(high(0) - low(0)) + 44.0, mm(high(1) - low(1)) + 28.0];
        let setup = sized(setup, need).ok_or_else(|| TaskError::new("plot_small", ""))?;
        let [x0, y0, x1, y1] = room(&setup);
        let o = [(x0 + x1) / 2.0, (y0 + y1) / 2.0];
        let name = |c: &Cell| c.name().unwrap_or_else(|| format!("{} {}", dms(c.bounds()[0]), dms(c.bounds()[1])));
        out.push(Layout {
            name: name(&cell),
            ports: vec![Port {
                frame: q.iter().map(|p| [o[0] + mm(p[0] - center[0]), o[1] + mm(p[1] - center[1])]).collect(),
                center,
                scale,
                grid: true,
                ..Default::default()
            }],
            tile: Some(Tile { bounds: cell.bounds(), neighbors: cell.neighbors().map(|c| name(&c)) }),
            setup,
            ..Default::default()
        });
    }
    Ok(out)
}

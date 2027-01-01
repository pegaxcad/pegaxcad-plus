//! Referans dosyalar: çizim, proje, görüntü ve PDF. Liste projededir ([`crate::Modules::references`]); içerikleri burada açık durur,
//! çizime karışmadan çizilir, yakalanır ve paftaya girer. Dosya diskte değişince eski içerik, yeniden yüklenene dek kalır.

use crate::exchange::system;
use crate::task::{value, TaskError};
use crate::Work;
use pegax_cadastre::polygon::{overlay, Op, Shape};
use pegax_crs::Crs;
use pegax_edit::prims::P2;
use pegax_edit::{blank, reproject, Editor, Fence, FenceMode, LayerStyle, Seek, Snap};
use pegax_geom::Affine;
use pegax_model::drawing::{Bucket, Chunk, DrawLayer, Runs, TextItem};
use pegax_model::{Document, Drawing};
use pegax_plot::layout::Picture;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::SystemTime;

/// İç içe projelerde en çok derinlik.
const DEEPEST: usize = 4;

/// Projedeki referans.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Attached {
    pub id: u32,
    pub path: String,
    /// proje dosyasının klasörüne göre; `absolute` ise yazılmaz
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relative: Option<String>,
    pub absolute: bool,
    /// üst üste bindirilen: bu proje başka projeye referans verilince onunla gitmez
    pub overlay: bool,
    pub visible: bool,
    /// dosyanın sistemi (EPSG); yoksa dosyada yazan, o da yoksa projenin sistemi
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crs: Option<i32>,
    /// PDF sayfası, 0'dan
    pub page: usize,
    /// dosyadaki koordinattan (görüntüde sütun ve satır) dosyanın sistemine: x = `[0]·a + [1]·b + [2]`, y = `[3]·a + [4]·b + [5]`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<[f64; 6]>,
    /// projenin koordinatında kırpma çokgeni; boşsa kırpılmaz
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub clip: Vec<P2>,
    /// çokgenin içi gizlenir
    pub inverse: bool,
    /// kapalı katmanları, adıyla
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<String>,
    /// görüntünün opaklığı, yüzde
    pub alpha: u8,
}
impl Default for Attached {
    fn default() -> Self {
        Attached {
            id: 0,
            path: String::new(),
            relative: None,
            absolute: false,
            overlay: false,
            visible: true,
            crs: None,
            page: 0,
            place: None,
            clip: vec![],
            inverse: false,
            hidden: vec![],
            alpha: 100,
        }
    }
}
impl Attached {
    pub fn name(&self) -> String {
        // yol başka işletim sisteminde yazılmış olabilir
        let file = self.path.rsplit(['/', '\\']).next().unwrap_or("");
        file.rsplit_once('.').map_or(file, |f| f.0).to_owned()
    }
    fn valid(&self) -> bool {
        self.place.is_none_or(|m| m.iter().all(|v| v.is_finite()) && (m[0] * m[4] - m[1] * m[3]).abs() > 1e-18)
            && (self.clip.is_empty() || self.clip.len() > 2)
            && self.clip.iter().flatten().all(|v| v.is_finite())
    }
}

enum Body {
    Vector {
        editor: Box<Mutex<Editor>>,
        drawing: Box<Drawing>,
    },
    /// `corners`: sol üst, sağ üst, sol alt, projenin sisteminde
    Picture {
        jpeg: Vec<u8>,
        size: [u32; 2],
        pages: usize,
        corners: Option<[P2; 3]>,
    },
}
/// Açık referans.
struct Held {
    of: Attached,
    /// okunduğu dosya, zamanı ve boyu
    file: Option<(PathBuf, SystemTime, u64)>,
    crs: i32,
    shifts: Vec<i32>,
    body: Option<Arc<Body>>,
    error: String,
    from: Option<i32>,
    /// başka sisteme çevrilirken yerini bulamayan nesne
    lost: usize,
    /// kırpılmış hali
    cut: Option<Arc<Drawing>>,
}
#[derive(Default)]
pub(crate) struct Open(Vec<Held>);

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Job {
    /// Listeyi açar: değişmeyen ve yeniden istenmeyen olduğu gibi kalır. `base`: proje dosyası. Durumlarını verir.
    Set {
        list: Vec<Attached>,
        crs: i32,
        #[serde(default)]
        shifts: Vec<i32>,
        #[serde(default)]
        base: Option<PathBuf>,
        #[serde(default)]
        reload: Vec<u32>,
    },
    /// Diskte değişenlerin numaraları.
    Check,
    /// Görüntünün JPEG'i, base64.
    Picture { id: u32 },
    /// Çizimi kendi nesnesi yapar, tek adımda; katman ve blok adları `ad$0$` ile başlar. Kırpma dışındakiler gelmez.
    Bind { id: u32 },
    /// Ortak noktalarla yerine oturtma: `pairs` şimdiki ve olması gereken yer. Yeni `place` ve artıklar.
    Fit { id: u32, pairs: Vec<[P2; 2]>, affine: bool },
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn seen(path: &Path) -> Option<(SystemTime, u64)> {
    let m = std::fs::metadata(path).ok()?;
    m.is_file().then(|| Some((m.modified().ok()?, m.len())))?
}
/// Önce projeye göre, sonra yazılı yerinde.
fn find(r: &Attached, base: Option<&Path>) -> Option<PathBuf> {
    let folder = base.and_then(|b| b.parent());
    let near = r.relative.as_ref().filter(|_| !r.absolute).zip(folder).map(|(p, f)| p.split('/').fold(f.to_owned(), |f, s| f.join(s)));
    let own = PathBuf::from(&r.path);
    let own = if own.is_relative() { folder.map_or(own.clone(), |f| f.join(&own)) } else { own };
    near.into_iter().chain([own]).find(|p| p.is_file())
}
/// Enlem ve boylamla yazılmış sistemler.
fn geographic(epsg: i32) -> bool {
    matches!(epsg, 4326 | 4258 | 4979 | 4937 | 5252 | 5250)
}
/// Dosyanın sisteminden projeninkine.
pub(crate) type Turn = Box<dyn Fn(P2) -> P2>;
pub(crate) fn turn(from: i32, to: i32, shifts: &[i32]) -> Result<Turn, TaskError> {
    let b: Crs = system(to, shifts)?;
    if geographic(from) {
        return Ok(Box::new(move |p| b.forward(p[1], p[0])));
    }
    let a = system(from, shifts)?;
    Ok(Box::new(move |p| a.transform(&b, p[0], p[1])))
}
fn put(m: &[f64; 6], p: P2) -> P2 {
    [m[0] * p[0] + m[1] * p[1] + m[2], m[3] * p[0] + m[4] * p[1] + m[5]]
}
/// `b`'den sonra `a`.
fn after(a: &[f64; 6], b: &[f64; 6]) -> [f64; 6] {
    [
        a[0] * b[0] + a[1] * b[3],
        a[0] * b[1] + a[1] * b[4],
        a[0] * b[2] + a[1] * b[5] + a[2],
        a[3] * b[0] + a[4] * b[3],
        a[3] * b[1] + a[4] * b[4],
        a[3] * b[2] + a[4] * b[5] + a[5],
    ]
}

/// Çizimi okur; proje dosyasıysa düzenlemeleri ve iliştirilmiş (bindirilmemiş) referanslarıyla. Çizim ve sistemi.
fn read_document(path: &Path, trail: &mut Vec<PathBuf>) -> Result<(Document, Option<i32>), String> {
    let whole = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    if trail.contains(&whole) || trail.len() > DEEPEST {
        return Err("cycle".into());
    }
    trail.push(whole);
    let out = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(crate::EXTENSION)) {
        read_project(path, trail)
    } else {
        pegax_io::read_file(path).map(|d| (d.system, d)).map(|(s, d)| (d, s)).map_err(|e| format!("{e:?}"))
    };
    trail.pop();
    out
}
fn read_project(path: &Path, trail: &mut Vec<PathBuf>) -> Result<(Document, Option<i32>), String> {
    let o = crate::open(path).map_err(|e| e.to_string())?;
    let outside = |(doc, stamp): (Document, crate::Stamp)| {
        let mut e = Editor::new(doc).0;
        e.restore(&o.project.edits, o.project.drawing.stamp == stamp);
        e
    };
    let mut e = match &o.drawing {
        Some(_) if o.project.embedded => crate::file::editor(path).map_err(|e| e.to_string())?,
        Some(d) => outside(crate::Origin::read(d).map_err(|e| format!("{e:?}"))?),
        None if o.blank => outside((blank(), Default::default())),
        None => return Err(o.wanted),
    };
    let to = o.project.crs;
    let shifts = &o.project.modules.shifts;
    for r in o.project.modules.references.iter().filter(|r| !r.overlay && r.visible && r.valid()) {
        // bulunamayan alt referans, üsttekini durdurmaz
        let Some(file) = find(r, Some(path)) else { continue };
        if picture_of(&file).is_some() {
            continue;
        }
        let Ok((d, own)) = read_document(&file, trail) else { continue };
        let from = r.crs.or(own).unwrap_or(to);
        let Ok((d, _)) = moved(d, r.place.as_ref(), from, to, shifts) else { continue };
        let name = r.name();
        let shown = |x: &mut pegax_model::Entity| !r.hidden.iter().any(|h| Some(&h[..]) == x.layer.as_deref());
        let _ = e.bring_as(d, &name, &shown, Some(&|l| format!("{name}|{l}")));
    }
    Ok((e.ordered().unwrap_or_else(|| e.doc().clone()), Some(to)))
}
/// Görüntü dosyasıysa içeriği.
fn picture_of(path: &Path) -> Option<Vec<u8>> {
    let known = ["pdf", "tif", "tiff", "png", "jpg", "jpeg"];
    path.extension().filter(|e| known.iter().any(|k| e.eq_ignore_ascii_case(k)))?;
    std::fs::read(path).ok().filter(|b| pegax_raster::is_picture(b))
}
/// Yerine ve projenin sistemine geçirilmiş çizim; taşınamayan nesne sayısı.
fn moved(doc: Document, place: Option<&[f64; 6]>, from: i32, to: i32, shifts: &[i32]) -> Result<(Document, usize), TaskError> {
    if place.is_none() && from == to {
        return Ok((doc, 0));
    }
    let f = if from == to { None } else { Some(turn(from, to, shifts)?) };
    let mut e = Editor::new(blank()).0;
    let t = place.map(|m| Affine { a: m[0], b: m[3], c: m[1], d: m[4], e: m[2], f: m[5] });
    let change =
        |x: &mut pegax_model::Entity| t.as_ref().is_none_or(|t| pegax_edit::transform(x, t)) && f.as_ref().is_none_or(|f| reproject(x, f));
    let style: Vec<(String, LayerStyle)> = doc.layers.iter().map(|l| (l.name.clone(), LayerStyle::of(l))).collect();
    let (_, lost) = e.bring(doc, "", &change)?;
    dress(&mut e, style);
    Ok((e.doc().clone(), lost))
}

impl Held {
    fn same(&self, r: &Attached, crs: i32, shifts: &[i32]) -> bool {
        let o = &self.of;
        self.crs == crs && self.shifts == shifts && (&o.path, o.crs, o.page, o.place) == (&r.path, r.crs, r.page, r.place)
    }
    fn load(r: &Attached, path: &Path, crs: i32, shifts: &[i32]) -> Held {
        let file = seen(path).map(|s| (path.to_owned(), s.0, s.1));
        let mut h =
            Held { of: r.clone(), file, crs, shifts: shifts.to_vec(), body: None, error: String::new(), from: r.crs, lost: 0, cut: None };
        match h.read(path) {
            Ok(b) => h.body = Some(Arc::new(b)),
            Err(e) => h.error = e,
        }
        h
    }
    fn read(&mut self, path: &Path) -> Result<Body, String> {
        let r = &self.of;
        let failed = |e: TaskError| format!("{} {}", e.code, e.detail);
        if let Some(bytes) = picture_of(path) {
            // yer dosyası: .tif → .tfw, .jpg → .jgw, .png → .pgw
            let ext = path.extension().map_or(String::new(), |e| e.to_string_lossy().into_owned());
            let c: Vec<char> = ext.chars().collect();
            let short = |a: Option<&char>, b: Option<&char>| a.zip(b).map(|(a, b)| format!("{a}{b}w"));
            let world = short(c.first(), c.last()).and_then(|w| std::fs::read_to_string(path.with_extension(w)).ok());
            let p = pegax_raster::read(&bytes, r.page, world.as_deref()).map_err(|e| e.to_string())?;
            self.from = r.crs.or(p.epsg);
            let place = r.place.or(p.place);
            let from = self.from.unwrap_or(self.crs);
            let [w, h] = p.size.map(f64::from);
            let corners = match place {
                None => None,
                Some(m) => {
                    let f = if from == self.crs { None } else { Some(turn(from, self.crs, &self.shifts).map_err(failed)?) };
                    let at = |q: P2| f.as_ref().map_or(put(&m, q), |f| f(put(&m, q)));
                    Some([at([0.0, 0.0]), at([w, 0.0]), at([0.0, h])]).filter(|c| c.iter().flatten().all(|v| v.is_finite()))
                }
            };
            return Ok(Body::Picture { jpeg: p.jpeg, size: p.size, pages: p.pages, corners });
        }
        let (doc, own) = read_document(path, &mut vec![])?;
        self.from = r.crs.or(own);
        let (doc, lost) = moved(doc, r.place.as_ref(), self.from.unwrap_or(self.crs), self.crs, &self.shifts).map_err(failed)?;
        self.lost = lost;
        let (editor, drawing) = Editor::new(doc);
        Ok(Body::Vector { editor: Box::new(Mutex::new(editor)), drawing: Box::new(drawing) })
    }
    fn changed(&self) -> bool {
        self.file.as_ref().is_some_and(|f| seen(&f.0).is_some_and(|s| s != (f.1, f.2)))
    }
    /// Kırpılmış ve gizli katmanları çıkarılmış hali.
    fn shown(&mut self) -> Option<Arc<Drawing>> {
        let Some(Body::Vector { drawing, .. }) = self.body.as_deref() else { return None };
        if self.cut.is_none() {
            self.cut = Some(Arc::new(cut(drawing, &self.of.clip, self.of.inverse)));
        }
        self.cut.clone()
    }
    fn row(&self, missing: bool) -> Value {
        let state = match (&self.body, missing, self.changed()) {
            (Some(_), true, _) | (None, true, _) => "missing",
            (None, ..) => "failed",
            (_, _, true) => "changed",
            _ => "loaded",
        };
        let accuracy = self.from.filter(|f| *f != self.crs).and_then(|f| accuracy(f, self.crs, &self.shifts));
        let mut v = json!({
            "id": self.of.id, "state": state, "error": self.error, "from": self.from, "lost": self.lost,
            "file": self.file.as_ref().map(|f| f.0.clone()), "accuracy": accuracy.as_ref().map(|a| a.0), "method": accuracy.map(|a| a.1),
        });
        match self.body.as_deref() {
            Some(Body::Vector { drawing, .. }) => {
                let b = drawing.view_box();
                v["layers"] =
                    json!(drawing.layers.iter().map(|l| json!({"name": l.name, "color": l.color, "count": l.count})).collect::<Vec<_>>());
                v["count"] = json!(drawing.entity_count);
                v["box"] = if b.is_empty() { Value::Null } else { json!([b.min[0], b.min[1], b.max[0], b.max[1]]) };
            }
            Some(Body::Picture { size, pages, corners, .. }) => {
                v["size"] = json!(size);
                v["pages"] = json!(pages);
                v["corners"] = json!(corners);
            }
            None => {}
        }
        v
    }
}
/// Dönüşümün beklenen doğruluğu (m; bilinmiyorsa yok) ve yöntemi.
fn accuracy(from: i32, to: i32, shifts: &[i32]) -> Option<(Option<f64>, String)> {
    let list: Vec<Crs> = [from, to].iter().filter(|c| !geographic(**c)).filter_map(|c| system(*c, shifts).ok()).collect();
    let datum = |c: &Crs| c.def().map(|d| d.datum.clone());
    if list.len() == 2 && datum(&list[0]) == datum(&list[1]) {
        return Some((Some(0.0), "projection".into()));
    }
    let used: Vec<_> = list.iter().filter_map(|c| c.shift()).filter(|h| !h.is_null()).collect();
    if used.is_empty() {
        return Some((None, "projection".into()));
    }
    let known: Vec<f64> = used.iter().map(|h| h.accuracy).filter(|a| *a >= 0.0).collect();
    let all = (known.len() == used.len()).then(|| known.iter().map(|a| a * a).sum::<f64>().sqrt());
    let seven = used.iter().any(|h| h.r != [0.0; 3] || h.ds != 0.0);
    Some((all, if seven { "helmert7" } else { "shift3" }.into()))
}

/// Çizimin çokgenin içinde (ya da `inverse` ise dışında) kalan parçası.
fn cut(d: &Drawing, clip: &[P2], inverse: bool) -> Drawing {
    let mut out = d.clone();
    // yakalamanın ve seçimin izi gerekmez
    out.block_refs.clear();
    (out.centers, out.center_layers, out.tin) = (vec![], vec![], None);
    if clip.len() < 3 {
        return out;
    }
    let o = d.origin;
    let ring: Vec<f64> = clip.iter().flat_map(|p| [p[0] - o[0], p[1] - o[1]]).collect();
    let keep = |x: f64, y: f64| pegax_geom::clip::in_poly(&ring, x, y) != inverse;
    let frame = [ring.clone()];
    out.curves.clear();
    for b in &mut out.buckets {
        let mut segs = vec![];
        for s in &b.segs {
            let [ax, ay, bx, by] = s.map(f64::from);
            let inside = pegax_geom::clip::clip_segment(&frame, ax, ay, bx, by);
            let parts = if inverse {
                // içeride kalanların arası
                let ends = [0.0].into_iter().chain(inside.iter().flat_map(|r| [r.0, r.1])).chain([1.0]).collect::<Vec<f64>>();
                ends.chunks(2).map(|r| (r[0], r[1])).filter(|r| r.1 - r.0 > 1e-9).collect()
            } else {
                inside
            };
            let at = |t: f64| [(ax + (bx - ax) * t) as f32, (ay + (by - ay) * t) as f32];
            segs.extend(parts.into_iter().map(|(a, b)| [at(a)[0], at(a)[1], at(b)[0], at(b)[1]]));
        }
        *b = bucket(b, segs);
    }
    out.buckets.retain(|b| !b.segs.is_empty());
    let mut first = 0;
    for b in &mut out.buckets {
        b.first = first;
        first += b.segs.len() as u32;
    }
    let shape = Shape::new(vec![clip.iter().map(|p| [p[0] - o[0], p[1] - o[1]]).collect()]);
    let edge = |t: &[f32; 6]| {
        let q = [[t[0], t[1]], [t[2], t[3]], [t[4], t[5]]].map(|p| p.map(f64::from));
        (0..3).any(|i| {
            let (a, b) = (q[i], q[(i + 1) % 3]);
            let r = pegax_geom::clip::clip_segment(&frame, a[0], a[1], b[0], b[1]);
            !(r.is_empty() || r.len() == 1 && r[0].0 <= 1e-12 && r[0].1 >= 1.0 - 1e-12)
        }) || clip.iter().any(|p| pegax_geom::clip::in_poly(&q.concat(), p[0] - o[0], p[1] - o[1]))
    };
    for f in &mut out.fills {
        let mut tris = vec![];
        for t in &f.tris {
            let q = [[t[0], t[1]], [t[2], t[3]], [t[4], t[5]]].map(|p| p.map(f64::from));
            if !edge(t) {
                if keep((q[0][0] + q[1][0] + q[2][0]) / 3.0, (q[0][1] + q[1][1] + q[2][1]) / 3.0) {
                    tris.push(*t);
                }
                continue;
            }
            let (Some(a), Some(b)) = (Shape::new(vec![q.to_vec()]), &shape) else { continue };
            for s in overlay(&[a], std::slice::from_ref(b), if inverse { Op::Minus } else { Op::Both }) {
                // delikli parça (çokgen üçgenin içinde) delikten bölünür
                let flat = bridged(&s.0);
                let ear = pegax_geom::triangulate::ear_clip(&flat);
                tris.extend(ear.as_chunks::<3>().0.iter().map(|k| {
                    let p = |i: usize| [flat[2 * k[i] as usize] as f32, flat[2 * k[i] as usize + 1] as f32];
                    [p(0)[0], p(0)[1], p(1)[0], p(1)[1], p(2)[0], p(2)[1]]
                }));
            }
        }
        f.source = Runs::single(-1, tris.len() as u32);
        f.tris = tris;
    }
    out.fills.retain(|f| !f.tris.is_empty());
    out.texts.retain(|t| keep(t.x - o[0], t.y - o[1]));
    let p = &d.points;
    let on: Vec<usize> = (0..p.xy.len()).filter(|i| keep(p.xy[*i][0] - o[0], p.xy[*i][1] - o[1])).collect();
    fn pick<T: Clone>(v: &[T], on: &[usize]) -> Vec<T> {
        if v.is_empty() {
            vec![]
        } else {
            on.iter().map(|i| v[*i].clone()).collect()
        }
    }
    out.points = pegax_model::drawing::Points {
        xy: pick(&p.xy, &on),
        layer: pick(&p.layer, &on),
        z: pick(&p.z, &on),
        name: pick(&p.name, &on),
        code: pick(&p.code, &on),
        source: pick(&p.source, &on),
        level: pick(&p.level, &on),
    };
    out
}
/// Dış sınıra köprüyle bağlanmış halkalar, x,y dizisi.
fn bridged(rings: &[Vec<P2>]) -> Vec<f64> {
    let mut out: Vec<P2> = rings.first().cloned().unwrap_or_default();
    for h in rings.iter().skip(1) {
        // en yakın köşe çifti; delik dışbükey üçgenin içinde olduğundan köprü başka kenarı kesmez
        let pairs = (0..out.len()).flat_map(|i| (0..h.len()).map(move |j| (i, j)));
        let far = |(i, j): &(usize, usize)| (out[*i][0] - h[*j][0]).powi(2) + (out[*i][1] - h[*j][1]).powi(2);
        let Some((i, j)) = pairs.min_by(|a, b| far(a).total_cmp(&far(b))) else { continue };
        let back = out[i];
        let loops: Vec<P2> = h[j..].iter().chain(&h[..=j]).copied().chain([back]).collect();
        out.splice(i + 1..i + 1, loops);
    }
    out.concat()
}
/// Kova, yeni parçalarıyla; öbekleri baştan.
fn bucket(b: &Bucket, segs: Vec<[f32; 4]>) -> Bucket {
    let chunks = segs.chunks(256).enumerate().map(|(i, c)| Chunk {
        start: i as u32 * 256,
        count: c.len() as u32,
        bbox: c.iter().fold([f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY], |q, s| {
            [q[0].min(s[0]).min(s[2]), q[1].min(s[1]).min(s[3]), q[2].max(s[0]).max(s[2]), q[3].max(s[1]).max(s[3])]
        }),
    });
    let n = segs.len() as u32;
    let none = || Runs::single(-1, n);
    Bucket { chunks: chunks.collect(), flags: vec![0; segs.len()], group: none(), source: none(), curve: none(), segs, ..b.clone() }
}
/// Çizimleri tek ekran verisinde toplar; katmanlar `numara|ad` olur.
pub(crate) fn gather(list: &[(u32, Arc<Drawing>)]) -> Drawing {
    let mut out = Drawing::default();
    let Some(first) = list.first() else { return out };
    out.origin = first.1.origin;
    for (id, d) in list {
        let (layer, curve) = (out.layers.len() as u32, out.curves.len() as i32);
        let shift = [d.origin[0] - out.origin[0], d.origin[1] - out.origin[1]];
        let near = |v: &mut [f32]| {
            if shift != [0.0; 2] {
                v.iter_mut().enumerate().for_each(|(i, v)| *v = (f64::from(*v) + shift[i % 2]) as f32);
            }
        };
        out.layers.extend(d.layers.iter().map(|l| DrawLayer { name: format!("{id}|{}", l.name), ..l.clone() }));
        for b in &d.buckets {
            let mut b = b.clone();
            b.segs.iter_mut().for_each(|s| near(s));
            b.chunks.iter_mut().for_each(|c| near(&mut c.bbox));
            b.curve.value.iter_mut().filter(|v| **v >= 0).for_each(|v| *v += curve);
            b.first = out.buckets.last().map_or(0, |l| l.first + l.segs.len() as u32);
            let n = b.segs.len() as u32;
            (b.group, b.source, b.layer) = (Runs::single(-1, n), Runs::single(-1, n), b.layer + layer);
            out.buckets.push(b);
        }
        out.fills.extend(d.fills.iter().map(|f| {
            let mut f = f.clone();
            f.tris.iter_mut().for_each(|t| near(t));
            f.source = Runs::single(-1, f.tris.len() as u32);
            f.layer += layer;
            f
        }));
        out.texts.extend(d.texts.iter().map(|t| TextItem { layer: t.layer + layer, source: -1, ..t.clone() }));
        let (p, q) = (&mut out.points, &d.points);
        if !(p.level.is_empty() && q.level.is_empty()) {
            p.level.resize(p.xy.len(), 0);
            p.level.extend(if q.level.is_empty() { vec![0; q.xy.len()] } else { q.level.clone() });
        }
        p.xy.extend(&q.xy);
        p.layer.extend(q.layer.iter().map(|l| l + layer));
        p.z.extend(&q.z);
        p.name.extend(q.name.iter().cloned());
        p.code.extend(q.code.iter().cloned());
        p.source.extend(q.xy.iter().map(|_| -1));
        out.curves.extend(&d.curves);
        out.entity_count += d.entity_count;
        if !d.bounds.is_empty() {
            out.bounds.grow(d.bounds.min[0], d.bounds.min[1]);
            out.bounds.grow(d.bounds.max[0], d.bounds.max[1]);
        }
    }
    out
}

/// Referans çizimi, katmanlarının görünürlüğüyle.
pub(crate) struct Laid {
    pub drawing: Arc<Drawing>,
    pub visible: Vec<bool>,
}
/// Referans görüntüsü.
pub(crate) struct Laying {
    body: Arc<Body>,
    clip: Vec<P2>,
    inverse: bool,
    alpha: u8,
}
impl Laying {
    pub(crate) fn picture(&self) -> Option<Picture<'_>> {
        let Body::Picture { jpeg, corners: Some(c), .. } = &*self.body else { return None };
        Some(Picture { jpeg, corners: *c, clip: &self.clip, inverse: self.inverse, alpha: self.alpha })
    }
}

impl Work {
    fn held(&self) -> MutexGuard<'_, Open> {
        lock(&self.refs)
    }
    /// Çizilecek referanslar: çizimler ve görüntüler, listedeki sırada.
    pub(crate) fn laid(&self) -> (Vec<Laid>, Vec<Laying>) {
        let (mut lines, mut pictures) = (vec![], vec![]);
        for h in self.held().0.iter_mut().filter(|h| h.of.visible) {
            if let Some(d) = h.shown() {
                let visible = d.layers.iter().map(|l| l.visible && !h.of.hidden.contains(&l.name)).collect();
                lines.push(Laid { drawing: d, visible });
            } else if let Some(b) = &h.body {
                pictures.push(Laying { body: b.clone(), clip: h.of.clip.clone(), inverse: h.of.inverse, alpha: h.of.alpha });
            }
        }
        (lines, pictures)
    }
    /// Referansların ekran verisi ([`pegax_model::wire`]).
    pub fn references(&self) -> Vec<u8> {
        pegax_model::wire::encode(&self.references_drawing())
    }
    /// Kırpılmış referans çizimleri, tek çizimde; katman adları `numara|ad`.
    pub fn references_drawing(&self) -> Drawing {
        let list: Vec<(u32, Arc<Drawing>)> = self.held().0.iter_mut().filter_map(|h| Some((h.of.id, h.shown()?))).collect();
        gather(&list)
    }
    /// Referans çizimlerdeki yakalamalar.
    pub(crate) fn snap_references(&self, p: P2, seek: &Seek) -> Vec<Snap> {
        let mut out = vec![];
        for h in self.held().0.iter().filter(|h| h.of.visible) {
            let Some(Body::Vector { editor, drawing }) = h.body.as_deref() else { continue };
            let visible: Vec<bool> = drawing.layers.iter().map(|l| l.visible && !h.of.hidden.contains(&l.name)).collect();
            let found = lock(editor).snaps(p, &Seek { visible: &visible, ..seek.clone() });
            let ring: Vec<f64> = h.of.clip.concat();
            let keep = |s: &Snap| ring.is_empty() || pegax_geom::clip::in_poly(&ring, s.x, s.y) != h.of.inverse;
            out.extend(found.into_iter().filter(keep));
        }
        out
    }

    pub(crate) fn refs_job(&self, job: Job) -> Result<Value, TaskError> {
        match job {
            Job::Set { list, crs, shifts, base, reload } => {
                if list.iter().any(|r| !r.valid()) {
                    return Err(TaskError::new("invalid", ""));
                }
                let mut old = std::mem::take(&mut self.held().0);
                let base =
                    base.filter(|b| !b.as_os_str().is_empty()).or_else(|| Some(self.origin().path).filter(|p| !p.as_os_str().is_empty()));
                let mut rows = vec![];
                let mut now = vec![];
                for r in list {
                    let path = find(&r, base.as_deref());
                    let own = old.iter().position(|h| h.of.id == r.id).map(|i| old.swap_remove(i));
                    let keep = own.filter(|h| h.same(&r, crs, &shifts) && !(reload.contains(&r.id) && path.is_some()));
                    let mut h = match (keep, &path) {
                        // sonradan bulunan dosya kendiliğinden gelir
                        (Some(h), Some(p)) if h.body.is_none() && h.file.as_ref().is_none_or(|f| f.0 != *p) => {
                            Held::load(&r, p, crs, &shifts)
                        }
                        (Some(h), _) => h,
                        (None, Some(p)) => Held::load(&r, p, crs, &shifts),
                        (None, None) => Held {
                            of: r.clone(),
                            file: None,
                            crs,
                            shifts: shifts.clone(),
                            body: None,
                            error: String::new(),
                            from: r.crs,
                            lost: 0,
                            cut: None,
                        },
                    };
                    if (&h.of.clip, h.of.inverse) != (&r.clip, r.inverse) {
                        h.cut = None;
                    }
                    h.of = r;
                    rows.push(h.row(path.is_none()));
                    now.push(h);
                }
                self.held().0 = now;
                Ok(json!(rows))
            }
            Job::Check => Ok(json!(self.held().0.iter().filter(|h| h.changed()).map(|h| h.of.id).collect::<Vec<_>>())),
            Job::Picture { id } => {
                let held = self.held();
                let body = held.0.iter().find(|h| h.of.id == id).and_then(|h| h.body.clone());
                drop(held);
                let Some(Body::Picture { jpeg, .. }) = body.as_deref() else { return Err(TaskError::new("ref_none", id)) };
                use base64::Engine;
                Ok(json!(base64::engine::general_purpose::STANDARD.encode(jpeg)))
            }
            Job::Bind { id } => {
                let (doc, of) = {
                    let held = self.held();
                    let h = held.0.iter().find(|h| h.of.id == id).ok_or_else(|| TaskError::new("ref_none", id))?;
                    let Some(Body::Vector { editor, .. }) = h.body.as_deref() else {
                        return Err(TaskError::new("ref_picture", h.of.name()));
                    };
                    let e = lock(editor);
                    let doc = if h.of.clip.is_empty() { e.doc().clone() } else { inside(&e, &h.of)? };
                    (doc, h.of.clone())
                };
                let name = of.name();
                let label = |l: &str| format!("{name}$0${l}");
                let style: Vec<(String, LayerStyle)> =
                    doc.layers.iter().filter(|l| !l.more.gone).map(|l| (label(&l.name), LayerStyle::of(l))).collect();
                let mut e = self.editor();
                let from = e.revision();
                // katmanlar önce: geri alınınca onlar da gider
                dress(&mut e, style);
                let (made, lost) = match e.bring_as(doc, &name, &|_| true, Some(&label)) {
                    Ok(m) => m,
                    Err(f) => {
                        while e.revision() != from && e.undo() {}
                        return Err(f.into());
                    }
                };
                e.merge(from, Default::default());
                let off: Vec<String> = of.hidden.iter().map(|h| label(h)).collect();
                Ok(json!({ "added": made.len(), "lost": lost, "hidden": off }))
            }
            Job::Fit { id, pairs, affine } => {
                let held = self.held();
                let h = held.0.iter().find(|h| h.of.id == id).ok_or_else(|| TaskError::new("ref_none", id))?;
                let picture = matches!(h.body.as_deref(), Some(Body::Picture { .. }));
                let now = match h.body.as_deref() {
                    Some(Body::Picture { corners: Some([o, x, y]), size, .. }) => {
                        let [w, t] = size.map(f64::from);
                        [(x[0] - o[0]) / w, (y[0] - o[0]) / t, o[0], (x[1] - o[1]) / w, (y[1] - o[1]) / t, o[1]]
                    }
                    Some(Body::Vector { .. }) => h.of.place.unwrap_or([1.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
                    _ => return Err(TaskError::new("ref_none", id)),
                };
                let from = h.from.unwrap_or(h.crs);
                if !picture && from != h.crs {
                    // iki sistem arasındaki dönüşüm doğrusal değildir: yalnız projenin sistemindeki çizim oturtulur
                    return Err(TaskError::new("ref_system", ""));
                }
                let list: Vec<pegax_survey::transform::Common> = (pairs.iter().enumerate())
                    .map(|(i, [a, b])| pegax_survey::transform::Common { name: (i + 1).to_string(), from: *a, to: *b })
                    .collect();
                let f = pegax_survey::transform::fit(&list, affine && picture).ok_or_else(|| TaskError::new("ref_pairs", ""))?;
                // yerine oturan görüntü projenin sistemindedir
                value(
                    json!({ "place": after(&f.m, &now), "crs": h.crs, "residuals": f.residuals, "s0": f.s0, "scale": f.scale, "turn": f.turn, "suspect": f.suspect }),
                )
            }
        }
    }
}
/// Kırpma sınırının (`inverse` ise dışının) içindeki nesneler; sınırda kalan kesilir. Geçici olarak kilitler açılır: kilitli katman da
/// gelir.
fn inside(e: &Editor, r: &Attached) -> Result<Document, TaskError> {
    let mut e = e.clone();
    let open = |k: bool| LayerStyle { locked: Some(k), ..Default::default() };
    let locked: Vec<String> = e.doc().layers.iter().filter(|l| l.locked).map(|l| l.name.clone()).collect();
    e.set_layers(&locked.iter().map(|n| (n.clone(), open(false))).collect::<Vec<_>>())?;
    let fence = Fence::Polygon { points: r.clip.iter().map(|p| [p[0], p[1], 0.0]).collect() };
    let taken = e.take(&fence, if r.inverse { FenceMode::OutsideClip } else { FenceMode::Clip }, &[])?;
    let mut d = e.fence_document(&taken);
    d.layers.iter_mut().filter(|l| locked.contains(&l.name)).for_each(|l| l.locked = true);
    Ok(d)
}
/// Katmanların özellikleri; tanımı gelmeyen çizgi tipi ötekileri durdurmaz.
fn dress(e: &mut Editor, style: Vec<(String, LayerStyle)>) {
    if e.set_layers(&style).is_err() {
        for s in style {
            let plain = LayerStyle { linetype: None, ..s.1.clone() };
            if e.set_layers(std::slice::from_ref(&s)).is_err() {
                let _ = e.set_layers(&[(s.0, plain)]);
            }
        }
    }
}

//! Belge → ekran verisi. Şartname: `DxfParser.kt` › `Parser.emit` ve yardımcıları.

use crate::color::{aci, true_color, WHITE};
use crate::document::{Document, EntRef, EntityTable, Kind, LineType, NameId, ATTRIB_HIDDEN, BY_BLOCK};
use crate::drawing::*;
use crate::mtext;
use crate::text::trim;
use pegax_geom::arc::{arc_points, bulge_arc};
use pegax_geom::clip::{clip_segment, inside_all};
use pegax_geom::math::{atan, atan2, cos, hypot, sin, to_degrees};
use pegax_geom::triangulate::ear_clip;
use pegax_geom::Affine;
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Kapalıysa bütün çizgiler düz çizilir.
    pub line_types: bool,
    /// Kaynak numarası dosyadaki kayıt sırası değil, nesnenin [`Document::entities`] içindeki sırası olsun (düzenleme).
    pub by_index: bool,
    /// Silinmiş nesneler de çizilsin (yalnız istenenler: [`tessellate_some`]).
    pub deleted: bool,
    /// Çizgi ve dolgular bu kutuya (dünya) kırpılır: çok yakın bakışta f32'ye sığan kesin parça.
    pub clip: Option<[f64; 4]>,
    /// yardımcı çizgiler ([`Kind::Ray`]) de; çıktıda yoktur
    pub guides: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { line_types: true, by_index: false, deleted: false, clip: None, guides: true }
    }
}

/// Yardımcı çizginin çizilen yarı boyu, m.
pub const RAY: f64 = 1e6;
const DASH_LIMIT: u64 = 6_000_000;
const MAX_LT_TEXTS: usize = 200_000;
const OLE_LABEL: &str = "Gömülü tablo (OLE / Excel)";

pub fn tessellate(doc: &Document, opt: Options) -> Drawing {
    tessellate_some(doc, opt, 0..doc.entities.len(), None)
}

/// Yalnız `ids` sırasındaki nesneler; `origin` verilirse yerel koordinat ondan ölçülür.
pub fn tessellate_some(doc: &Document, opt: Options, ids: impl IntoIterator<Item = usize>, origin: Option<[f64; 2]>) -> Drawing {
    let mut t = Tess::new(doc, opt);
    t.origin = origin;
    t.emit(&doc.entities, ids, &Affine::IDENTITY, &Inherited { color: None, layer: None, lw: 0, lt: None, alpha: 255 }, 0);
    t.finish()
}

/// Çözülmüş görünüm.
#[derive(Clone, Copy)]
struct Style {
    color: i32,
    layer: u32,
    lw: i32,
    lt: Option<u32>,
    lts: f64,
    /// renginin opaklığı, 0–255
    alpha: i32,
}

/// Blok yerleşiminden içeriğe geçen özellikler.
struct Inherited {
    color: Option<i32>,
    layer: Option<u32>,
    lw: i32,
    lt: Option<u32>,
    alpha: i32,
}

/// Yüzde saydamlıktan opaklık.
fn alpha(percent: f64) -> i32 {
    (255.0 * (1.0 - percent.clamp(0.0, 90.0) / 100.0)).round() as i32
}

/// Belgedeki katman adının çizimdeki karşılığı.
#[derive(Clone, Copy)]
struct NameInfo {
    layer: Option<u32>,
    is_zero: bool,
}

#[derive(Clone, Copy)]
enum LtRef {
    ByLayer,
    ByBlock,
    Fixed(Option<u32>),
}

/// Yolun hangi köşeleri gerçek (yakalanabilir).
enum Real<'a> {
    All,
    None,
    Mask(&'a [bool]),
    /// yalnız ilk ve son
    Ends(usize),
}

impl Real<'_> {
    fn at(&self, i: usize) -> bool {
        match self {
            Real::All => true,
            Real::None => false,
            Real::Mask(m) => m.get(i).copied().unwrap_or(false),
            Real::Ends(n) => i == 0 || i + 1 == *n,
        }
    }
}

/// Geçerli çizgi deseni.
#[derive(Clone, Copy)]
struct Pattern {
    lt: u32,
    scale: f64,
    plinegen: bool,
}

struct Tess<'a> {
    doc: &'a Document,
    opt: Options,
    /// donuk katman var
    frozen: bool,
    layers: Vec<DrawLayer>,
    layer_index: HashMap<String, u32>,
    /// katman sırası → çizgi tipi
    layer_lt: Vec<Option<u32>>,
    /// katman sırası → opaklık
    layer_alpha: Vec<i32>,
    names: Vec<NameInfo>,
    lt_refs: Vec<LtRef>,
    zero: NameInfo,

    bounds: Bounds,
    origin: Option<[f64; 2]>,
    buckets: Vec<RawBucket>,
    bucket_index: HashMap<(u32, u8, i32, i32), usize>,
    fills: Vec<Fill>,
    fill_index: HashMap<(u32, i32, bool, bool, i32), usize>,
    texts: Vec<TextItem>,
    /// Çizgi tipi yazıları: sonda çizim boyutuna göre süzülür.
    lt_texts: Vec<TextItem>,
    points: Points,
    centers: Vec<[f64; 2]>,
    center_layers: Vec<u32>,
    refs: Vec<BlockRef>,
    tin: pegax_tin::Builder,
    tin_full: bool,
    count: u32,

    /// etkin XCLIP sınırları (dünya koordinatı); iç içe kırpmada hepsinin içi
    clips: Vec<Vec<f64>>,
    group: i32,
    source: i32,
    /// en dıştaki nesnenin çizim sırası; blok içeriği yerleşiminkini alır
    level: i32,
    /// ad sırasına göre yazı stilinin tipi
    fonts: Vec<Option<Arc<str>>>,
    curves: Vec<Curve>,
    /// çizilecek yolun parçalarının eğrisi: (ilk parça, eğri) sıralı; `path` bitince boşalır
    of_curve: Vec<(usize, i32)>,
    dash_segs: u64,
}

impl<'a> Tess<'a> {
    fn new(doc: &'a Document, opt: Options) -> Self {
        let layers: Vec<DrawLayer> = doc
            .layers
            .iter()
            .map(|l| DrawLayer {
                name: l.name.clone(),
                color: l.color,
                visible: l.visible,
                lineweight: l.lineweight,
                count: 0,
                locked: l.locked,
            })
            .collect();
        let layer_index = layers.iter().enumerate().map(|(i, l)| (l.name.to_uppercase(), i as u32)).collect();
        let lt_refs = doc
            .names()
            .iter()
            .map(|n| match n.to_uppercase().as_str() {
                "BYLAYER" => LtRef::ByLayer,
                "BYBLOCK" => LtRef::ByBlock,
                "CONTINUOUS" => LtRef::Fixed(None),
                n => LtRef::Fixed(doc.line_type_id(n)),
            })
            .collect();
        Tess {
            doc,
            opt,
            frozen: doc.layers.iter().any(|l| l.more.frozen),
            layer_lt: doc.layers.iter().map(|l| l.linetype.as_deref().and_then(|n| doc.line_type_id(&n.to_uppercase()))).collect(),
            layer_alpha: doc.layers.iter().map(|l| alpha(l.more.transparency as f64)).collect(),
            layers,
            layer_index,
            names: doc.names().iter().map(|n| NameInfo { layer: None, is_zero: n == "0" }).collect(),
            zero: NameInfo { layer: None, is_zero: true },
            lt_refs,
            bounds: Bounds::default(),
            origin: None,
            buckets: vec![],
            bucket_index: HashMap::new(),
            fills: vec![],
            fill_index: HashMap::new(),
            texts: vec![],
            lt_texts: vec![],
            points: Points::default(),
            centers: vec![],
            center_layers: vec![],
            refs: vec![],
            tin: Default::default(),
            tin_full: false,
            count: 0,
            clips: vec![],
            group: -1,
            source: -1,
            level: 0,
            fonts: fonts(doc),
            curves: vec![],
            of_curve: vec![],
            dash_segs: 0,
        }
    }

    fn is_frozen(&self, id: NameId) -> bool {
        self.frozen && self.doc.name(id).and_then(|n| self.doc.layer_id(n)).is_some_and(|k| self.doc.layers[k].more.frozen)
    }
    /// Çizimdeki katman; tabloda yoksa ilk kullanımda eklenir (beyaz, görünür).
    fn layer(&mut self, id: NameId) -> (u32, bool) {
        let info = if id == NameId::NONE { self.zero } else { self.names[id.0 as usize] };
        if let Some(l) = info.layer {
            return (l, info.is_zero);
        }
        let name = self.doc.name(id).unwrap_or("0");
        let layers = &mut self.layers;
        let l = *self.layer_index.entry(name.to_uppercase()).or_insert_with(|| {
            layers.push(DrawLayer { name: name.to_owned(), color: WHITE, visible: true, lineweight: -3, count: 0, locked: false });
            layers.len() as u32 - 1
        });
        self.layer_lt.resize(self.layers.len(), None);
        let slot = if id == NameId::NONE { &mut self.zero } else { &mut self.names[id.0 as usize] };
        slot.layer = Some(l);
        (l, slot.is_zero)
    }

    /// Nesnenin görünümü; çizilmeyecekse `None`.
    fn style(&mut self, e: &EntRef, inh: &Inherited, depth: u32) -> Option<Style> {
        // sayım için istenen nesne donuk da olabilir
        if if self.opt.deleted { e.is_gone() && !e.is_deleted() } else { e.is_hidden() } {
            return None;
        }
        let (own, zero) = self.layer(e.layer());
        // "0" katmanı blok içinde yerleşiminkini alır
        let from_block = zero && inh.layer.is_some();
        let layer = if let (true, Some(l)) = (zero, inh.layer) { l } else { own };
        let own_layer = &self.layers[own as usize];
        let color = match (e.true_color(), e.color()) {
            (Some(c), _) => true_color(c as i32),
            (_, 0) => inh.color.unwrap_or(WHITE),
            (_, 256) => inh.color.filter(|_| zero).unwrap_or(own_layer.color),
            (_, c) if c < 0 => return None,
            (_, c) => aci(c),
        };
        let lw = match e.lineweight().unwrap_or(-1) {
            w if w >= 0 => w,
            -2 => inh.lw,
            -1 if from_block => inh.lw,
            -1 => own_layer.lineweight.max(0),
            _ => 0,
        };
        let r = if e.linetype() == NameId::NONE { LtRef::ByLayer } else { self.lt_refs[e.linetype().0 as usize] };
        let lt = match r {
            LtRef::ByLayer if from_block => inh.lt,
            LtRef::ByLayer => self.layer_lt[own as usize],
            LtRef::ByBlock => inh.lt,
            LtRef::Fixed(l) => l,
        };
        // donuk katmandaki blok içeriği de çizilmez (hakem çizer)
        if depth > 0 && !self.doc.reduced && !self.opt.deleted && self.is_frozen(e.layer()) {
            return None;
        }
        let layer_alpha = self.layer_alpha.get(own as usize).copied().unwrap_or(255);
        let alpha = match e.transparency() {
            Some(BY_BLOCK) => inh.alpha,
            Some(v) => alpha(v as f64),
            None if from_block => inh.alpha,
            None => layer_alpha,
        };
        Some(Style { color: color & 0xFF_FFFF | alpha << 24, layer, lw, lt, lts: e.linetype_scale(), alpha })
    }

    fn emit(&mut self, table: &'a EntityTable, range: impl IntoIterator<Item = usize>, tf: &Affine, inh: &Inherited, depth: u32) {
        for i in range {
            let e = table.get(i);
            if depth == 0 {
                self.source = if self.opt.by_index { i as i32 } else { e.source() as i32 };
                self.level = e.order();
            }
            if e.is_paper() {
                continue;
            }
            if let Some(st) = self.style(&e, inh, depth) {
                self.entity(&e, tf, &st, inh.lt, depth);
            }
        }
    }

    /// `block_lt`: içinde bulunulan blok yerleşiminin çizgi tipi.
    fn entity(&mut self, e: &EntRef<'a>, tf: &Affine, st: &Style, block_lt: Option<u32>, depth: u32) {
        let (f, ints, kind) = (e.f(), e.ints(), e.kind());
        // normal: (0,0,−1) → ayna; eğikse tam OCS dönüşümü (çizgi, nokta, 3B yüzey dünya koordinatlıdır)
        let (n, elev) = e.normal().unwrap_or(([0.0, 0.0, 1.0], 0.0));
        let tilted = (n[0].abs() > 1e-9 || n[1].abs() > 1e-9) && !matches!(kind, Kind::Line | Kind::Point | Kind::Face3d | Kind::Polyline);
        let flip = !tilted && n[2] < 0.0;
        let tfo = if tilted { tf.then(&Affine::ocs(n, elev)) } else { *tf };
        let pat = st.lt.map(|lt| Pattern {
            lt,
            scale: st.lts,
            plinegen: matches!(kind, Kind::LwPolyline | Kind::Polyline) && (self.doc.plinegen || ints[0] & 128 != 0),
        });
        match kind {
            Kind::Line => {
                self.path(&[f[0], f[1], f[3], f[4]], false, false, tf, st, Real::All, pat);
                self.counted(st);
            }
            Kind::LwPolyline => {
                if !self.doc.reduced && (e.width() > 0.0 || e.widths().is_some()) {
                    self.band(e, flip, &tfo, st);
                }
                self.bulge_path(f[1..].chunks_exact(3).map(|v| [v[0], v[1], v[2]]), ints[0] & 1 != 0, flip, &tfo, st, pat);
            }
            Kind::Polyline => self.old_polyline(f, ints, n[2] < 0.0, tf, st, pat),
            Kind::Hatch => self.hatch(e, flip, &tfo, st),
            Kind::Circle => {
                self.arc([f[0], f[1]], [f[3], 0.0], [0.0, f[3]], 0.0, 2.0 * PI, flip, &tfo);
                self.path(&arc_points(f[0], f[1], f[3], 0.0, 360.0), true, flip, &tfo, st, Real::None, pat);
                self.center(f[0], f[1], flip, &tfo, st);
                self.counted(st);
            }
            Kind::Arc => {
                let (s, mut end) = (f[4], f[5]);
                if end <= s {
                    end += 360.0;
                }
                let p = arc_points(f[0], f[1], f[3], s, end);
                self.arc([f[0], f[1]], [f[3], 0.0], [0.0, f[3]], s.to_radians(), end.to_radians(), flip, &tfo);
                self.path(&p, false, flip, &tfo, st, Real::Ends(p.len() / 2), pat);
                self.center(f[0], f[1], flip, &tfo, st);
                self.counted(st);
            }
            Kind::Face3d => {
                let q = [f[0], f[1], f[3], f[4], f[6], f[7], f[9], f[10]];
                self.path(&q, true, false, tf, st, Real::All, None);
                self.counted(st);
                // arazi modeli: 1-2-3 (+ dört köşeliyse 1-3-4)
                let w = |k: usize| [tf.x(f[3 * k], f[3 * k + 1]), tf.y(f[3 * k], f[3 * k + 1]), f[3 * k + 2]];
                let quad = (q[6] - q[4]).abs() > 1e-9 || (q[7] - q[5]).abs() > 1e-9;
                self.terrain([w(0), w(1), w(2)], quad.then(|| w(3)), st);
            }
            Kind::Solid | Kind::Trace => {
                // köşe sırası 1-2-4-3; AutoCAD'deki gibi dolu (tarama değil, içerik)
                let q = [f[0], f[1], f[3], f[4], f[9], f[10], f[6], f[7]];
                self.fill(&q, flip, &tfo, st, true, true);
                self.path(&q, true, flip, &tfo, st, Real::All, None);
                self.counted(st);
            }
            Kind::Leader => {
                if f.len() >= 4 {
                    self.path(&f[..f.len() & !1], false, false, &tfo, st, Real::All, None);
                    self.counted(st);
                }
            }
            Kind::Ellipse => self.ellipse(f, &tfo, st, pat),
            Kind::Ray if self.doc.reduced || !self.opt.guides => {}
            Kind::Ray => {
                // çizimin kutusunu büyütmez
                let bounds = self.bounds;
                let end = |k: f64| [f[0] + f[3] * k, f[1] + f[4] * k];
                let (a, b) = (end(if ints[0] != 0 { -RAY } else { 0.0 }), end(RAY));
                self.path(&[a[0], a[1], b[0], b[1]], false, false, tf, st, Real::None, None);
                self.bounds = bounds;
                self.grow(tf.x(f[0], f[1]), tf.y(f[0], f[1]));
                self.counted(st);
            }
            Kind::Spline if ints[4] > 0 && e.curve().is_some() => {
                let c = e.curve().unwrap_or_else(|| unreachable!());
                let p: Vec<f64> =
                    c.flatten(if self.opt.clip.is_some() { 0.004 } else { 0.03 }).iter().flat_map(|q| [q.1[0], q.1[1]]).collect();
                self.path(&p, false, false, &tfo, st, Real::Ends(p.len() / 2), pat);
                self.counted(st);
            }
            Kind::Spline => {
                let (ctl, rest) = f.split_at(ints[1] as usize);
                let fit = &rest[..ints[2] as usize];
                let src = if fit.len() >= 4 { fit } else { ctl };
                if src.len() >= 4 {
                    let p = &src[..src.len() & !1];
                    self.path(p, ints[0] & 1 != 0, false, &tfo, st, Real::Ends(p.len() / 2), pat);
                    self.counted(st);
                }
            }
            Kind::Point => {
                let (x, y) = (tf.x(f[0], f[1]), tf.y(f[0], f[1]));
                if self.clipped_out(x, y) {
                    return;
                }
                self.points.xy.push([x, y]);
                self.points.layer.push(st.layer);
                self.points.source.push(self.source);
                if self.level != 0 {
                    self.points.level.resize(self.points.xy.len() - 1, 0);
                    self.points.level.push(self.level);
                }
                self.points.name.push(e.str(0).map(str::to_owned));
                self.points.code.push(e.str(1).map(str::to_owned));
                self.points.z.push(if f[2].is_finite() && f[2] != 0.0 { f[2] as f32 } else { f32::NAN });
                self.grow(x, y);
                self.counted(st);
            }
            // görünmez öznitelik
            Kind::Text | Kind::Attrib if ints.get(5).is_some_and(|v| v & ATTRIB_HIDDEN != 0) => {}
            Kind::Text | Kind::Attrib => {
                let n = self.texts.len();
                self.text(f, ints, e.str(0).unwrap_or(""), &tfo, st);
                self.font(n, ints[3]);
            }
            Kind::MText => {
                let n = self.texts.len();
                self.mtext(f, ints, e.str(0).unwrap_or(""), &tfo, st);
                self.font(n, ints[2]);
            }
            Kind::Insert => {
                let frozen = !self.opt.deleted && self.is_frozen(e.layer());
                if !frozen {
                    self.insert(e, flip, &tfo, st, depth);
                }
            }
            Kind::Ole2Frame => {
                // gömülü OLE nesnesi (çoğunlukla Excel tablosu): içerik çizilemez; çerçeve ve etiket
                let (x1, y1, x2, y2) = (f[0], f[1], f[2], f[3]);
                if (x2 - x1).abs() > 1e-6 && (y2 - y1).abs() > 1e-6 {
                    self.path(&[x1, y1, x2, y1, x2, y2, x1, y2], true, false, tf, st, Real::All, None);
                    self.path(&[x1, y1, x2, y2], false, false, tf, st, Real::All, None);
                    let h = (x2 - x1).abs().min((y2 - y1).abs()) * 0.07;
                    let (cx, cy) = ((x1 + x2) / 2.0, (y1 + y2) / 2.0);
                    self.text(&[cx, cy, 0.0, h, 0.0, 1.0, 0.0, cx, cy], &[1, 2, 1], OLE_LABEL, tf, st);
                    self.counted(st);
                }
            }
            Kind::Dimension => {
                let doc = self.doc;
                if let Some(b) = e.str(0).and_then(|n| doc.block(n)).filter(|_| depth < 10) {
                    // hakemle aynı: ölçünün kendi çizgi tipi içeriğe geçmez, çevredeki yerleşiminki geçer
                    let inh = Inherited { color: Some(st.color), layer: Some(st.layer), lw: st.lw, lt: block_lt, alpha: st.alpha };
                    self.emit(&doc.block_entities, b.entities.start as usize..b.entities.end as usize, tf, &inh, depth + 1);
                }
            }
            Kind::Other | Kind::Attdef => {}
        }
    }

    fn counted(&mut self, st: &Style) {
        self.count += 1;
        self.layers[st.layer as usize].count += 1;
    }

    fn grow(&mut self, x: f64, y: f64) {
        if !x.is_nan() && !y.is_nan() {
            self.bounds.grow(x, y);
        }
    }

    fn clipped_out(&self, x: f64, y: f64) -> bool {
        !self.clips.is_empty() && !inside_all(&self.clips, x, y)
    }

    fn center(&mut self, x: f64, y: f64, flip: bool, tf: &Affine, st: &Style) {
        let px = if flip { -x } else { x };
        let (wx, wy) = (tf.x(px, y), tf.y(px, y));
        if !self.clipped_out(wx, wy) {
            self.centers.push([wx, wy]);
            self.center_layers.push(st.layer);
        }
    }

    /// Sonraki [`path`](Self::path)'in eğrisi; `u`, `v`: 0° ve 90° yarıçapları.
    #[allow(clippy::too_many_arguments)]
    fn arc(&mut self, c: [f64; 2], u: [f64; 2], v: [f64; 2], t0: f64, t1: f64, flip: bool, tf: &Affine) {
        let fx = if flip { -1.0 } else { 1.0 };
        let turned = |p: [f64; 2]| [tf.a * p[0] * fx + tf.c * p[1], tf.b * p[0] * fx + tf.d * p[1]];
        let c = [tf.x(c[0] * fx, c[1]), tf.y(c[0] * fx, c[1])];
        self.of_curve.push((0, self.curves.len() as i32));
        self.curves.push(Curve { c, u: turned(u), v: turned(v), t0, t1 });
    }

    // ------------------------------------------------------------ çoklu çizgiler

    fn bulge_path(
        &mut self,
        v: impl ExactSizeIterator<Item = [f64; 3]>,
        closed: bool,
        flip: bool,
        tf: &Affine,
        st: &Style,
        pat: Option<Pattern>,
    ) {
        let v: Vec<[f64; 3]> = v.collect();
        let n = v.len();
        if n < 2 {
            return;
        }
        let mut out = Vec::with_capacity(n * 2);
        let mut real = Vec::with_capacity(n);
        out.extend(&v[0][..2]);
        real.push(true);
        for s in 0..if closed { n } else { n - 1 } {
            let j = (s + 1) % n;
            let (p, q) = (v[s], v[j]);
            let first = out.len() / 2 - 1;
            if p[2].abs() > 1e-9 {
                let (c, u, v, sweep) = bulge_circle(p, q);
                self.arc(c, u, v, 0.0, sweep, flip, tf);
                if let Some(l) = self.of_curve.last_mut() {
                    l.0 = first;
                }
                bulge_arc(p[0], p[1], q[0], q[1], p[2], &mut out);
                real.resize(out.len() / 2, false);
            } else if !self.of_curve.is_empty() {
                self.of_curve.push((first, -1));
            }
            if j != 0 {
                out.extend(&q[..2]);
                real.push(true);
            }
        }
        self.path(&out, closed, flip, tf, st, Real::Mask(&real), pat);
        self.counted(st);
    }

    fn old_polyline(&mut self, f: &[f64], ints: &[i32], down: bool, tf: &Affine, st: &Style, pat: Option<Pattern>) {
        let flags = ints[0];
        let nv = f.len() / 4;
        let vflags = &ints[3..3 + nv];
        let v = |k: usize| [f[4 * k], f[4 * k + 1], f[4 * k + 2]];
        if flags & 64 != 0 {
            // çok yüzlü ağ: köşeler (70 & 64) + yüzler (71–74; 1'den, eksi: görünmez kenar)
            let faces = &ints[3 + nv..];
            let mut p = Vec::new();
            let mut fc = Vec::new();
            for (k, fl) in vflags.iter().enumerate() {
                if fl & 64 != 0 {
                    p.push(v(k));
                } else if fl & 128 != 0 {
                    fc.push([0, 1, 2, 3].map(|q| {
                        let i = faces[4 * k + q];
                        (i.wrapping_abs().wrapping_sub(1), i > 0)
                    }));
                }
            }
            self.mesh(&p, &fc, tf, st, pat);
        } else if flags & 16 != 0 {
            // ızgara ağ: M × N köşe; 70 & 1 M yönünde, 70 & 32 N yönünde kapalı
            let (m, n) = (ints[1], ints[2]);
            if m < 2 || n < 2 || (nv as i64) < m as i64 * n as i64 {
                return;
            }
            let p: Vec<_> = (0..(m * n) as usize).map(v).collect();
            let mut fc = Vec::new();
            for i in 0..if flags & 1 != 0 { m } else { m - 1 } {
                for j in 0..if flags & 32 != 0 { n } else { n - 1 } {
                    let (i2, j2) = ((i + 1) % m, (j + 1) % n);
                    fc.push([i * n + j, i * n + j2, i2 * n + j2, i2 * n + j].map(|k| (k, true)));
                }
            }
            self.mesh(&p, &fc, tf, st, pat);
        } else {
            let flip = flags & 8 == 0 && down;
            let vs: Vec<[f64; 3]> = (0..nv).filter(|k| vflags[*k] & 16 == 0).map(|k| [f[4 * k], f[4 * k + 1], f[4 * k + 3]]).collect();
            self.bulge_path(vs.into_iter(), flags & 1 != 0, flip, tf, st, pat);
        }
    }

    /// Ağ yüzleri: görünen kenarlar bir kez çizgi, yüzler arazi modeline (1-2-3, dörtgense 1-3-4).
    fn mesh(&mut self, p: &[[f64; 3]], faces: &[[(i32, bool); 4]], tf: &Affine, st: &Style, pat: Option<Pattern>) {
        if p.is_empty() {
            return;
        }
        let mut seen = HashSet::new();
        let mut any = false;
        for f in faces {
            let (mut c, mut vis, mut k) = ([0usize; 4], [false; 4], 0);
            for (q, (i, v)) in f.iter().enumerate() {
                if *i < 0 || *i as usize >= p.len() {
                    continue;
                }
                let i = *i as usize;
                if (k > 0 && i == c[k - 1]) || (q == 3 && k > 0 && i == c[0]) {
                    continue;
                }
                (c[k], vis[k]) = (i, *v);
                k += 1;
            }
            if k < 3 {
                continue;
            }
            any = true;
            for e in 0..k {
                let (a, b) = (c[e], c[(e + 1) % k]);
                if vis[e] && seen.insert((a.min(b), a.max(b))) {
                    self.path(&[p[a][0], p[a][1], p[b][0], p[b][1]], false, false, tf, st, Real::All, pat);
                }
            }
            let w = |i: usize| [tf.x(p[i][0], p[i][1]), tf.y(p[i][0], p[i][1]), p[i][2]];
            self.terrain([w(c[0]), w(c[1]), w(c[2])], (k == 4).then(|| w(c[3])), st);
        }
        if any {
            self.counted(st);
        }
    }

    fn terrain(&mut self, t: [[f64; 3]; 3], fourth: Option<[f64; 3]>, st: &Style) {
        let [a, b, c] = t;
        if self.tin_full || self.clipped_out((a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0) {
            return;
        }
        let mut r = self.tin.add(t, st.layer);
        if let (Ok(()), Some(d)) = (r, fourth) {
            r = self.tin.add([a, c, d], st.layer);
        }
        self.tin_full = r.is_err();
    }

    fn ellipse(&mut self, f: &[f64], tf: &Affine, st: &Style, pat: Option<Pattern>) {
        let (cx, cy, mx, my, ratio, t0, mut t1) = (f[0], f[1], f[3], f[4], f[6], f[7], f[8]);
        if t1 <= t0 {
            t1 += 2.0 * PI;
        }
        let full = (t1 - t0 - 2.0 * PI).abs() < 1e-9;
        let steps = (((t1 - t0) / (2.0 * PI) * 72.0).ceil() as i32).max(8);
        let count = if full { steps } else { steps + 1 };
        let mut p = Vec::with_capacity(count as usize * 2);
        for i in 0..count {
            let t = t0 + (t1 - t0) * i as f64 / steps as f64;
            p.push(cx + mx * cos(t) - ratio * my * sin(t));
            p.push(cy + my * cos(t) + ratio * mx * sin(t));
        }
        let real = if full { Real::None } else { Real::Ends(count as usize) };
        self.arc([cx, cy], [mx, my], [-ratio * my, ratio * mx], t0, t1, false, tf);
        self.path(&p, full, false, tf, st, real, pat);
        self.center(cx, cy, false, tf, st);
        self.counted(st);
    }

    // ------------------------------------------------------------ yazı

    fn text(&mut self, f: &[f64], ints: &[i32], raw: &str, tf: &Affine, st: &Style) {
        let (mut x, mut y, h, mut rot, x2, y2) = (f[0], f[1], f[3], f[4], f[7], f[8]);
        let (mut ha, mut va, second) = (ints[0], ints[1], ints[2] != 0);
        let wf = if f[5] < 0.05 || f[5] > 20.0 { 1.0 } else { f[5] };
        let obl = if f[6] > 180.0 { f[6] - 360.0 } else { f[6] }.clamp(-80.0, 80.0);
        let mut fit = 0.0;
        if (ha == 3 || ha == 5) && second {
            // iki nokta arasına: bağlantı ilk nokta, yön ve genişlik iki noktadan
            let (ax, ay, bx, by) = (tf.x(x, y), tf.y(x, y), tf.x(x2, y2), tf.y(x2, y2));
            fit = hypot(bx - ax, by - ay);
            if fit > 1e-9 {
                rot = to_degrees(atan2(by - ay, bx - ax)) - tf.rot_deg();
            }
            va = 0;
        } else {
            if (ha == 4 || ha != 0 || va != 0) && second {
                (x, y) = (x2, y2);
            }
            if ha == 4 {
                (ha, va) = (1, 2);
            }
        }
        if !(0..=5).contains(&ha) {
            ha = 0;
        }
        if !(0..=3).contains(&va) {
            va = 0;
        }
        let t = mtext::clean_common(raw);
        let t = t.trim_matches(['\n', ' ']).to_owned();
        self.push_text(x, y, h, rot, t, tf, st, |t| {
            (t.h_align, t.v_align, t.width_factor, t.oblique_deg, t.fit_width) = (ha, va, wf, obl, fit);
        });
    }

    /// `n`'den sonra eklenen yazının tipi, stilinden.
    fn font(&mut self, n: usize, style: i32) {
        if self.doc.reduced {
            return;
        }
        let Some(t) = self.texts.get_mut(n).filter(|t| t.font.is_none()) else { return };
        t.font = self.fonts.get(style as u32 as usize).cloned().flatten();
    }

    fn mtext(&mut self, f: &[f64], ints: &[i32], raw: &str, tf: &Affine, st: &Style) {
        let m = mtext::parse(raw);
        let rot = if ints[1] != 0 { to_degrees(atan2(f[8], f[7])) } else { f[4] };
        let at = ints[0].clamp(1, 9);
        let k = tf.scale().abs();
        let t = mtext::clean_common(&m.text);
        let t = t.trim_end_matches(['\n', ' ']).to_owned();
        let (runs, font) = if self.doc.reduced { (None, None) } else { mtext::runs(raw, &t) };
        let columns = (!self.doc.reduced).then(|| (f.get(9).copied().unwrap_or(1.0), f.get(10).copied().unwrap_or(0.0) * k));
        self.push_text(f[0], f[1], f[3], rot, t, tf, st, |t| {
            t.mtext = true;
            t.h_align = (at - 1) % 3;
            t.v_align = 3 - (at - 1) / 3;
            t.width_factor = m.width_factor;
            t.wrap_width = f[5] * k;
            t.line_spacing = f[6].clamp(0.25, 4.0);
            let scaled = |v: Option<Vec<f64>>| v.map(|v| v.into_iter().map(|x| x * k).collect());
            t.para_first = scaled(m.first);
            t.para_left = scaled(m.left);
            t.para_align = m.align;
            t.para_height = m.heights;
            t.para_color = m.colors;
            t.serif = m.serif;
            (t.runs, t.font) = (runs, font);
            t.columns = columns.filter(|c| c.0 >= 2.0).map(|c| (c.0 as u32, c.1));
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn push_text(&mut self, x: f64, y: f64, h: f64, rot: f64, text: String, tf: &Affine, st: &Style, set: impl FnOnce(&mut TextItem)) {
        if text.chars().all(crate::text::is_space) {
            return;
        }
        let (wx, wy) = (tf.x(x, y), tf.y(x, y));
        if self.clipped_out(wx, wy) {
            return;
        }
        if self.group >= 0 {
            self.refs[self.group as usize].bbox.grow(wx, wy);
        }
        let mut t = plain_text(wx, wy, h * tf.scale().abs(), rot + tf.rot_deg(), text, st, self.source);
        t.level = self.level;
        set(&mut t);
        self.texts.push(t);
        self.grow(wx, wy);
        self.counted(st);
    }

    // ------------------------------------------------------------ blok yerleşimi

    fn insert(&mut self, e: &EntRef<'a>, flip: bool, tf: &Affine, st: &Style, depth: u32) {
        let doc = self.doc;
        let (f, ints) = (e.f(), e.ints());
        let Some(name) = e.str(0).filter(|_| depth <= 10) else { return };
        let Some(blk) = doc.block(name) else { return };
        let (x, y, sx, sy, rot, cs, rs) = (f[0], f[1], f[3], f[4], f[6], f[7], f[8]);
        let (cols, rows) = (ints[0].clamp(1, 50), ints[1].clamp(1, 50));
        let base = Affine::translate(x, y).then(&Affine::rotate(rot));
        let tail = Affine::scaling(sx, sy).then(&Affine::translate(-blk.base[0], -blk.base[1]));
        let clip = e.clip();
        let prev = self.group;
        if depth == 0 {
            // model alanındaki yerleşim: seçimde tek nesne (iç içe bloklar dahil)
            self.refs.push(BlockRef {
                name: name.to_owned(),
                layer: st.layer,
                x: tf.x(x, y),
                y: tf.y(x, y),
                rot_deg: rot + tf.rot_deg(),
                sx,
                sy,
                clipped: clip.is_some(),
                bbox: Bounds::default(),
                segs: 0,
            });
            self.group = self.refs.len() as i32 - 1;
        }
        let inh = Inherited { color: Some(st.color), layer: Some(st.layer), lw: st.lw, lt: st.lt, alpha: st.alpha };
        for ci in 0..cols {
            for ri in 0..rows {
                let mut m = base.then(&Affine::translate(ci as f64 * cs, ri as f64 * rs)).then(&tail);
                if flip {
                    m = Affine::scaling(-1.0, 1.0).then(&m);
                }
                let t = tf.then(&m);
                if let Some(c) = clip {
                    self.clips.push(c.chunks_exact(2).flat_map(|p| [t.x(p[0], p[1]), t.y(p[0], p[1])]).collect());
                }
                self.emit(&doc.block_entities, blk.entities.start as usize..blk.entities.end as usize, &t, &inh, depth + 1);
                if clip.is_some() {
                    self.clips.pop();
                }
            }
        }
        self.group = prev;
    }

    // ------------------------------------------------------------ tarama ve dolgu

    fn hatch(&mut self, e: &EntRef<'a>, flip: bool, tf: &Affine, st: &Style) {
        let Some(h) = e.hatch() else { return };
        // gradyan dolgu: ilk rengiyle düz dolgu
        let mut st = h.grad_color.map_or(*st, |color| Style { color, lt: None, lts: 1.0, ..*st });
        // nesnenin kendi saydamlığı taramanınkinden önce gelir
        let a = if h.transparency > 0.0 && e.transparency().is_none() { alpha(h.transparency) } else { st.alpha };
        st.color = st.color & 0xFF_FFFF | a << 24;
        let st = &st;
        if h.solid {
            h.loops.iter().for_each(|p| self.fill(p, flip, tf, st, true, false));
        } else {
            h.pattern(|x1, y1, x2, y2| self.path(&[x1, y1, x2, y2], false, flip, tf, st, Real::None, None));
        }
    }

    fn fill(&mut self, p: &[f64], flip: bool, tf: &Affine, st: &Style, solid: bool, keep: bool) {
        let w = transform(p, flip, tf);
        w.chunks_exact(2).for_each(|q| self.grow(q[0], q[1]));
        let [ox, oy] = *self.origin.get_or_insert([w[0].floor(), w[1].floor()]);
        let t = ear_clip(&w);
        if t.is_empty() {
            return;
        }
        let fills = &mut self.fills;
        let fi = *self.fill_index.entry((st.layer, st.color, solid, keep, self.level)).or_insert_with(|| {
            fills.push(Fill { layer: st.layer, color: st.color, solid, keep, tris: vec![], source: Runs::default(), level: self.level });
            fills.len() - 1
        });
        if let Some(q) = self.opt.clip {
            let l = |p: [f64; 2]| [(p[0] - ox) as f32, (p[1] - oy) as f32];
            for t in t.chunks_exact(3) {
                let p = clip_area(&q, [t[0], t[1], t[2]].map(|i| [w[2 * i as usize], w[2 * i as usize + 1]]).to_vec());
                for i in 2..p.len() {
                    let (a, b, c) = (l(p[0]), l(p[i - 1]), l(p[i]));
                    let f = &mut self.fills[fi];
                    f.tris.push([a[0], a[1], b[0], b[1], c[0], c[1]]);
                    f.source.push(self.source);
                }
            }
            return;
        }
        for t in t.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| [w[2 * i as usize], w[2 * i as usize + 1]]);
            if self.clipped_out((a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0) {
                continue;
            }
            let l = |p: [f64; 2]| [(p[0] - ox) as f32, (p[1] - oy) as f32];
            let (a, b, c) = (l(a), l(b), l(c));
            let f = &mut self.fills[fi];
            f.tris.push([a[0], a[1], b[0], b[1], c[0], c[1]]);
            f.source.push(self.source);
        }
    }

    /// Genişliği olan çoklu çizginin dolu kuşağı: köşelerde gönye, keskin dönüşte küt.
    fn band(&mut self, e: &EntRef<'a>, flip: bool, tf: &Affine, st: &Style) {
        let (v, closed): (Vec<&[f64]>, bool) = (e.f()[1..].chunks_exact(3).collect(), e.ints()[0] & 1 != 0);
        let n = v.len();
        let widths = e.widths();
        let at = |k: usize| widths.and_then(|w| Some([*w.get(2 * k)?, *w.get(2 * k + 1)?])).unwrap_or([e.width(); 2]);
        // yolun kırıkları: yer, o yerde biten ve başlayan genişlik
        let mut p: Vec<([f64; 2], f64, f64)> = vec![];
        for s in 0..if closed { n } else { n.saturating_sub(1) } {
            let (a, b, w) = (v[s], v[(s + 1) % n], at(s));
            let mut m = vec![a[0], a[1]];
            if a[2].abs() > 1e-9 {
                bulge_arc(a[0], a[1], b[0], b[1], a[2], &mut m);
            }
            m.extend(&b[..2]);
            let k = m.len() / 2 - 1;
            if let Some(l) = p.last_mut() {
                l.2 = w[0];
            } else {
                p.push(([a[0], a[1]], w[0], w[0]));
            }
            p.extend((1..=k).map(|i| {
                let x = w[0] + (w[1] - w[0]) * i as f64 / k as f64;
                ([m[2 * i], m[2 * i + 1]], x, x)
            }));
        }
        p.dedup_by(|b, a| b.0 == a.0);
        if p.len() < 2 {
            return;
        }
        let dir = |a: [f64; 2], b: [f64; 2]| {
            let l = hypot(b[0] - a[0], b[1] - a[1]);
            [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
        };
        let d: Vec<[f64; 2]> = p.windows(2).map(|w| dir(w[0].0, w[1].0)).collect();
        // köşenin sol yanı, yarı genişlik başına; gönye uzunsa yok
        let side = |k: usize, own: [f64; 2], other: Option<[f64; 2]>| {
            let m = other.map(|o| {
                let c = 1.0 + own[0] * o[0] + own[1] * o[1];
                (c, [-(own[1] + o[1]), own[0] + o[0]])
            });
            let u = m.filter(|m| m.0 > 0.5).map_or([-own[1], own[0]], |(c, m)| [m[0] / c, m[1] / c]);
            (p[k].0, u)
        };
        let last = d.len() - 1;
        for k in 0..=last {
            let before = if k > 0 { Some(d[k - 1]) } else { closed.then(|| d[last]) };
            let after = if k < last { Some(d[k + 1]) } else { closed.then(|| d[0]) };
            let ((a, u), (b, w)) = (side(k, d[k], before), side(k + 1, d[k], after));
            let (r, s) = (p[k].2 / 2.0, p[k + 1].1 / 2.0);
            let q = [
                a[0] + u[0] * r,
                a[1] + u[1] * r,
                b[0] + w[0] * s,
                b[1] + w[1] * s,
                b[0] - w[0] * s,
                b[1] - w[1] * s,
                a[0] - u[0] * r,
                a[1] - u[1] * r,
            ];
            if r > 0.0 || s > 0.0 {
                self.fill(&q, flip, tf, st, true, true);
            }
        }
    }

    // ------------------------------------------------------------ çizgi parçaları

    #[allow(clippy::too_many_arguments)]
    fn path(&mut self, p: &[f64], closed: bool, flip: bool, tf: &Affine, st: &Style, real: Real, pat: Option<Pattern>) {
        let n = p.len() / 2;
        let curves = std::mem::take(&mut self.of_curve);
        if n < 2 {
            return;
        }
        let w = transform(p, flip, tf);
        self.origin.get_or_insert([w[0].floor(), w[1].floor()]);
        let buckets = &mut self.buckets;
        let b = *self.bucket_index.entry((st.layer, st.lw as u8, st.color, self.level)).or_insert_with(|| {
            buckets.push(RawBucket::new(st.layer, st.color, st.lw, self.level));
            buckets.len() - 1
        });
        if let Some(pt) = pat.filter(|_| self.opt.line_types && self.dash_segs < DASH_LIMIT) {
            let lt = &self.doc.line_types()[pt.lt as usize];
            let sc = self.doc.linetype_scale * pt.scale * tf.scale().abs();
            if lt.total * sc > 1e-9 {
                self.dash_path(w, n, closed, &real, lt, sc, pt.plinegen, st, b);
                return;
            }
        }
        for i in 0..if closed && n > 2 { n } else { n - 1 } {
            let j = (i + 1) % n;
            let fl = real.at(i) as u8 | (real.at(j) as u8) << 1;
            let (ax, ay, bx, by) = (w[2 * i], w[2 * i + 1], w[2 * j], w[2 * j + 1]);
            if self.clips.is_empty() {
                let k = curves.partition_point(|c| c.0 <= i);
                self.put_on(b, ax, ay, bx, by, fl, if k > 0 { curves[k - 1].1 } else { -1 });
                continue;
            }
            // XCLIP: yalnızca sınır içindeki kısımlar; kesim noktası gerçek köşe sayılmaz
            for (t0, t1) in clip_segment(&self.clips, ax, ay, bx, by) {
                let ff = (if t0 == 0.0 { fl & 1 } else { 0 }) | (if t1 == 1.0 { fl & 2 } else { 0 });
                let (dx, dy) = (bx - ax, by - ay);
                self.put(b, ax + dx * t0, ay + dy * t0, ax + dx * t1, ay + dy * t1, ff);
            }
        }
    }

    #[inline]
    fn put(&mut self, b: usize, x1: f64, y1: f64, x2: f64, y2: f64, fl: u8) {
        self.put_on(b, x1, y1, x2, y2, fl, -1);
    }
    /// `curve`: parçanın kirişi olduğu eğri.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn put_on(&mut self, b: usize, x1: f64, y1: f64, x2: f64, y2: f64, fl: u8, curve: i32) {
        let [ox, oy] = self.origin.unwrap_or_default();
        let (mut x1, mut y1, mut x2, mut y2, mut fl) = (x1, y1, x2, y2, fl);
        if let Some(q) = &self.opt.clip {
            match clip_line(q, x1, y1, x2, y2) {
                Some((t0, t1)) => {
                    let (x, y, dx, dy) = (x1, y1, x2 - x1, y2 - y1);
                    if t0 > 0.0 {
                        (x1, y1, fl) = (x + dx * t0, y + dy * t0, fl & 2);
                    }
                    if t1 < 1.0 {
                        (x2, y2, fl) = (x + dx * t1, y + dy * t1, fl & 1);
                    }
                }
                // kirişi dışarıda kalan yayın kendisi içeride olabilir: bağı kalsın
                None if curve >= 0 => ([x1, y1, x2, y2], fl) = ([ox, oy, ox, oy], 0),
                None => return,
            }
        }
        let s = [(x1 - ox) as f32, (y1 - oy) as f32, (x2 - ox) as f32, (y2 - oy) as f32];
        self.buckets[b].add(s, fl, self.group, self.source, curve);
        self.grow(x1, y1);
        self.grow(x2, y2);
        if self.group >= 0 {
            let r = &mut self.refs[self.group as usize];
            r.bbox.grow(x1, y1);
            r.bbox.grow(x2, y2);
            r.segs += 1;
        }
    }

    /// Çizgi tipi deseni: yol gerçek köşelerden koşulara bölünür (PLINEGEN açıksa / daire-yay ise tek koşu); her koşuda
    /// desen baştan uygulanır. Koşu bir desen boyundan kısaysa ya da çok fazla kesik çıkacaksa (çok küçük ölçek) AutoCAD
    /// gibi düz çizilir. Yazılı öğeler (GRO, TML…) koşu doğrultusunda yazı olur. Kesikler gerçek köşe sayılmaz.
    #[allow(clippy::too_many_arguments)]
    fn dash_path(
        &mut self,
        mut w: Vec<f64>,
        n: usize,
        closed: bool,
        real: &Real,
        lt: &LineType,
        sc: f64,
        plinegen: bool,
        st: &Style,
        b: usize,
    ) {
        if closed && n > 2 {
            w.extend([w[0], w[1]]);
        }
        let m = w.len() / 2;
        let is_real = |i: usize| match real {
            Real::All => true,
            r => i < n && r.at(i),
        };
        let mut cuts = vec![0];
        if !plinegen {
            cuts.extend((1..m - 1).filter(|i| is_real(*i)));
        }
        cuts.push(m - 1);
        let pat = lt.total * sc;
        for c in cuts.windows(2) {
            let mut wk = Walker { p: &w, a: c[0], b: c[1], i: c[0], acc: 0.0 };
            let mut len = 0.0;
            for i in c[0]..c[1] {
                len += wk.seg_len(i);
            }
            // desen çizgiye göre çok küçükse kesikler ekranda zaten birleşir: düz çizilir
            if len < pat || len / pat > 300.0 || !self.clips.is_empty() {
                for i in c[0]..c[1] {
                    self.put(b, w[2 * i], w[2 * i + 1], w[2 * i + 2], w[2 * i + 3], is_real(i) as u8 | (is_real(i + 1) as u8) << 1);
                }
                continue;
            }
            let mut d = 0.0;
            let mut guard = 0;
            while d < len && guard < 200_000 {
                guard += 1;
                for el in &lt.elements {
                    if d >= len {
                        break;
                    }
                    let l = el.len.abs() * sc;
                    if el.len > 0.0 {
                        self.dash(&mut wk, d, len.min(d + l), b);
                    } else if el.len == 0.0 {
                        self.dash(&mut wk, d, len.min(d + pat * 0.004 + 1e-9), b);
                    }
                    if let Some(tx) = el.text.as_deref().filter(|t| el.flags & 2 != 0 && !trim(t).is_empty()) {
                        let (px, py, dir) = wk.locate(d);
                        let ang = if el.flags & 1 != 0 { el.rot } else { dir + el.rot };
                        let (ca, sa) = (cos(dir), sin(dir));
                        let (ox, oy) = (el.dx * sc, el.dy * sc);
                        let (tx_, ty_) = (px + ox * ca - oy * sa, py + ox * sa + oy * ca);
                        let h = if el.scale > 1e-9 { el.scale } else { 1.0 } * sc;
                        // okunur yön: yazı sola bakıyorsa 180° çevrilir; sağa hizalı + normal yönde h kaydırma aynı yeri kaplar
                        let flip = cos(ang) < -1e-6;
                        let (rx, ry) = if flip { (tx_ - sin(ang) * h, ty_ + cos(ang) * h) } else { (tx_, ty_) };
                        if self.lt_texts.len() < MAX_LT_TEXTS {
                            let deg = to_degrees(if flip { ang + PI } else { ang });
                            let mut t = plain_text(rx, ry, h, deg, trim(tx).to_owned(), st, self.source);
                            t.h_align = if flip { 2 } else { 0 };
                            t.level = self.level;
                            self.lt_texts.push(t);
                        }
                    }
                    d += l;
                }
            }
        }
    }

    fn dash(&mut self, wk: &mut Walker, d0: f64, d1: f64, b: usize) {
        let mut d = d0;
        while d < d1 - 1e-12 {
            let (px, py, _) = wk.locate(d);
            let e = if wk.i < wk.b - 1 { d1.min(wk.acc + wk.seg_len(wk.i)) } else { d1 };
            let (qx, qy, _) = wk.locate(e);
            self.put(b, px, py, qx, qy, 0);
            self.dash_segs += 1;
            if e <= d + 1e-12 {
                break;
            }
            d = e;
        }
    }

    fn finish(mut self) -> Drawing {
        if !self.lt_texts.is_empty() && !self.bounds.is_empty() {
            // ölçüt: olağan yazıların ortanca yüksekliğinin %2'si (yoksa çizim köşegeninin milyonda ikisi)
            let min_h = if self.texts.len() >= 5 {
                let mut hs: Vec<f64> = self.texts.iter().map(|t| t.height).collect();
                hs.sort_unstable_by(f64::total_cmp);
                hs[hs.len() / 2] * 0.02
            } else {
                let b = &self.bounds;
                hypot(b.max[0] - b.min[0], b.max[1] - b.min[1]) * 2e-6
            };
            self.texts.extend(self.lt_texts.into_iter().filter(|t| t.height >= min_h));
        }
        let origin = self.origin.unwrap_or_default();
        for f in &mut self.fills {
            if f.tris.is_empty() {
                f.source = Runs::single(-1, 0);
            }
        }
        Drawing {
            origin,
            bounds: self.bounds,
            layers: self.layers,
            buckets: finish_buckets(self.buckets, &self.bounds, origin),
            fills: self.fills,
            texts: self.texts,
            points: self.points,
            centers: self.centers,
            center_layers: self.center_layers,
            block_refs: self.refs,
            curves: self.curves,
            tin: self.tin.build(),
            entity_count: self.count,
        }
    }
}

/// Doğru parçasının kutunun içinde kalan aralığı (Liang–Barsky).
fn clip_line(q: &[f64; 4], x1: f64, y1: f64, x2: f64, y2: f64) -> Option<(f64, f64)> {
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    let (dx, dy) = (x2 - x1, y2 - y1);
    for (d, room) in [(-dx, x1 - q[0]), (dx, q[2] - x1), (-dy, y1 - q[1]), (dy, q[3] - y1)] {
        if d == 0.0 {
            if room < 0.0 {
                return None;
            }
        } else if d < 0.0 {
            t0 = t0.max(room / d);
        } else {
            t1 = t1.min(room / d);
        }
    }
    (t0 <= t1).then_some((t0, t1))
}

/// Dışbükey alanın kutunun içinde kalan parçası (Sutherland–Hodgman).
fn clip_area(q: &[f64; 4], mut p: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    for (axis, limit, sign) in [(0, q[0], 1.0), (0, q[2], -1.0), (1, q[1], 1.0), (1, q[3], -1.0)] {
        let room = |p: &[f64; 2]| (p[axis] - limit) * sign;
        let mut out = Vec::with_capacity(p.len() + 1);
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            let (ra, rb) = (room(&a), room(&b));
            if ra >= 0.0 {
                out.push(a);
            }
            if (ra < 0.0) != (rb < 0.0) {
                let t = ra / (ra - rb);
                out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
        }
        p = out;
    }
    p
}

fn transform(p: &[f64], flip: bool, tf: &Affine) -> Vec<f64> {
    let mut w = Vec::with_capacity(p.len() + 2);
    for q in p.chunks_exact(2) {
        let x = if flip { -q[0] } else { q[0] };
        w.push(tf.x(x, q[1]));
        w.push(tf.y(x, q[1]));
    }
    w
}

fn fonts(doc: &Document) -> Vec<Option<Arc<str>>> {
    if doc.reduced || doc.styles.is_empty() {
        return vec![];
    }
    let of: HashMap<String, &str> =
        doc.styles.iter().filter_map(|s| Some((crate::text::sym_key(&s.name), mtext::family(&s.font)?))).collect();
    doc.names().iter().map(|n| of.get(&crate::text::sym_key(n)).map(|f| Arc::from(*f))).collect()
}

/// Kabarıklıklı parçanın çemberi: merkez, başlangıç yarıçapı, ona dik yarıçap (yayın yönünde), açıklık (artı).
fn bulge_circle(p: [f64; 3], q: [f64; 3]) -> ([f64; 2], [f64; 2], [f64; 2], f64) {
    let b = p[2];
    let k = (1.0 - b * b) / (4.0 * b);
    let c = [(p[0] + q[0]) / 2.0 - (q[1] - p[1]) * k, (p[1] + q[1]) / 2.0 + (q[0] - p[0]) * k];
    let u = [p[0] - c[0], p[1] - c[1]];
    let s = b.signum();
    (c, u, [-u[1] * s, u[0] * s], 4.0 * atan(b.abs()))
}

fn plain_text(x: f64, y: f64, height: f64, rot_deg: f64, text: String, st: &Style, source: i32) -> TextItem {
    TextItem {
        x,
        y,
        height,
        rot_deg,
        text,
        color: st.color,
        layer: st.layer,
        h_align: 0,
        v_align: 0,
        width_factor: 1.0,
        oblique_deg: 0.0,
        mtext: false,
        wrap_width: 0.0,
        line_spacing: 1.0,
        fit_width: 0.0,
        para_first: None,
        para_left: None,
        para_align: None,
        para_height: None,
        para_color: None,
        serif: false,
        runs: None,
        font: None,
        columns: None,
        source,
        level: 0,
    }
}

/// Koşu boyunca uzaklık → nokta / doğrultu.
struct Walker<'a> {
    p: &'a [f64],
    a: usize,
    b: usize,
    i: usize,
    acc: f64,
}

impl Walker<'_> {
    fn seg_len(&self, i: usize) -> f64 {
        hypot(self.p[2 * i + 2] - self.p[2 * i], self.p[2 * i + 3] - self.p[2 * i + 1])
    }
    fn locate(&mut self, d: f64) -> (f64, f64, f64) {
        while self.i > self.a && d < self.acc {
            self.i -= 1;
            self.acc -= self.seg_len(self.i);
        }
        while self.i < self.b - 1 {
            let l = self.seg_len(self.i);
            if self.acc + l >= d {
                break;
            }
            self.acc += l;
            self.i += 1;
        }
        let k = 2 * self.i;
        let (x0, y0, x1, y1) = (self.p[k], self.p[k + 1], self.p[k + 2], self.p[k + 3]);
        let l = self.seg_len(self.i);
        let t = if l > 0.0 { ((d - self.acc) / l).clamp(0.0, 1.0) } else { 0.0 };
        (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, atan2(y1 - y0, x1 - x0))
    }
}

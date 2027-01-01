//! Belgeden kaydedilecek model. Şartname: `kaynak/kotlin/CadModel.kt` (`fromRecords`, ad kuralları, `bounds`).
//!
//! Belge okunan veriyi olduğu gibi tutar; dosyaya yazılan nesne ([`Ent`]) dünya koordinatındadır: aynalı ve eğik
//! normaller açılmış, blok içerikleri taban noktasına göre kaydırılmış, elips ve eğriler çoklu çizgiye, ağlar yüzlere,
//! ölçüler blok yerleşimine çevrilmiştir. Nesneler yazılırken teker teker üretilir; modelin kopyası bellekte durmaz.

mod bounds;

pub use bounds::java_order;

use crate::color::{aci, true_color, WHITE};
use crate::document::{Datum, LayerMore};
use crate::hatch::Hatch;
use crate::text::{eq_ignore_case, fold_case, is_space, trim};
use crate::{Document, EntRef, EntityTable, Kind, NameId};
use pegax_geom::math::{atan2, cos, sin, to_degrees, to_radians};
use pegax_geom::{Affine, Nurbs};
use regex::Regex;
use std::borrow::Cow;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::LazyLock;

/// Bozuk açılarla sınırsız nokta üretilmesin.
const MAX_STEPS: f64 = 100_000.0;

/// Yalnız kayıt sırasını koruyan, içeriği olmayan kayıtlar.
const FILLERS: [&str; 3] = ["PXC_YER_TUTUCU", "SEQEND", "VERTEX"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Color {
    ByLayer,
    ByBlock,
    /// ARGB
    Rgb(i32),
}

/// Yazı ve öznitelik.
#[derive(Clone, Debug, PartialEq)]
pub struct Text<'a> {
    /// biçim kodları temizlenmiş, kırpılmış
    pub text: Cow<'a, str>,
    pub height: f64,
    /// derece
    pub rot: f64,
    pub style: NameId,
    pub h_align: i32,
    pub v_align: i32,
    /// hizalı yazıda dosyadaki ilk nokta (nesnenin yeri hizalama noktasıdır)
    pub first: Option<[f64; 3]>,
    pub width_factor: f64,
    pub oblique: f64,
    pub mtext: Option<MText<'a>>,
    /// öznitelik bayrakları
    pub flags: i32,
    /// öznitelik tanımı: etiket, soru
    pub define: Option<(&'a str, &'a str)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MText<'a> {
    /// biçim kodlarıyla
    pub raw: &'a str,
    pub attach: i32,
    pub width: f64,
    pub line_spacing: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape<'a> {
    Point,
    Line,
    /// `bulge` boşsa hepsi düz
    Path {
        closed: bool,
        bulge: Vec<f64>,
        width: f64,
        /// her parçanın başı ve sonu; boşsa hepsi `width`
        widths: Vec<f64>,
        solid: bool,
    },
    /// `p`: kontrol noktaları
    Curve {
        curve: Nurbs,
        closed: bool,
    },
    Ellipse {
        axis: [f64; 3],
        ratio: f64,
        t: [f64; 2],
    },
    Ray {
        d: [f64; 3],
        both: bool,
    },
    Circle {
        r: f64,
    },
    Arc {
        r: f64,
        start: f64,
        end: f64,
    },
    Text(Text<'a>),
    Insert {
        name: &'a str,
        sx: f64,
        sy: f64,
        rot: f64,
        /// XCLIP sınırı, kaydırılmış blok içeriğinin koordinatında
        clip: Option<Vec<f64>>,
    },
    Face,
    /// Tarama; `outline` dosyadaki ham sınır noktaları. Tanımı çözülemeyen tarama (`hatch` yok) sınır çizgileriyle kalır.
    Hatch {
        hatch: Option<&'a Hatch>,
        tf: Affine,
        outline: Vec<f64>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ent<'a> {
    pub shape: Shape<'a>,
    /// x,y,z…
    pub p: Vec<f64>,
    pub layer: NameId,
    pub color: Color,
    pub lineweight: i32,
    /// katmandan ise [`NameId::NONE`]
    pub linetype: NameId,
    pub linetype_scale: f64,
    /// öznitelik etiketi
    pub tag: Option<NameId>,
    /// [`EntRef::transparency`]
    pub transparency: Option<i8>,
    pub data: &'a [Datum],
    pub point: Option<PointInfo<'a>>,
}

/// Noktanın dosya biçimlerinde alanı olmayan bilgisi.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointInfo<'a> {
    pub name: &'a str,
    pub code: &'a str,
    /// kotu yazılmamış (nesnede 0 durur)
    pub flat: bool,
}
impl PointInfo<'_> {
    pub fn is_named(&self) -> bool {
        !self.name.is_empty() || !self.code.is_empty()
    }
}
/// Nokta adının ve kodunun genişletilmiş verideki alan adları.
pub const POINT_FIELDS: [&str; 2] = ["NO", "KOD"];

impl Ent<'_> {
    pub fn n(&self) -> usize {
        self.p.len() / 3
    }
    pub fn x(&self, i: usize) -> f64 {
        self.p[3 * i]
    }
    pub fn y(&self, i: usize) -> f64 {
        self.p[3 * i + 1]
    }
    pub fn z(&self, i: usize) -> f64 {
        self.p[3 * i + 2]
    }
    /// Yazılabilir mi: sonlu koordinat, artı yarıçap.
    pub fn is_valid(&self) -> bool {
        self.p.iter().all(|v| v.is_finite())
            && match self.shape {
                Shape::Circle { r } | Shape::Arc { r, .. } => r > 0.0,
                Shape::Path { .. } => self.n() >= 2,
                _ => true,
            }
    }

    /// Eğik düzlemdeki (OCS) nesneyi dünyaya çevirir; aynalı dönüşümde açılar ve yay yönleri ters döner.
    fn apply_ocs(&mut self, t: &Affine, keep_rot: bool) {
        let mirror = det(t) < 0.0;
        let th = to_degrees(atan2(t.b, t.a));
        self.move_points(t);
        match &mut self.shape {
            Shape::Arc { start, end, .. } => {
                if mirror {
                    (*start, *end) = (th - *end, th - *start);
                } else {
                    *start += th;
                    *end += th;
                }
            }
            Shape::Ellipse { axis, .. } | Shape::Ray { d: axis, .. } => {
                (axis[0], axis[1]) = (t.a * axis[0] + t.c * axis[1], t.b * axis[0] + t.d * axis[1]);
            }
            Shape::Path { bulge, .. } if mirror => bulge.iter_mut().for_each(|b| *b = -*b),
            Shape::Text(x) => {
                if !keep_rot {
                    x.rot = if mirror { th - x.rot } else { th + x.rot };
                }
                if let Some(q) = &mut x.first {
                    (q[0], q[1]) = (t.x(q[0], q[1]), t.y(q[0], q[1]));
                }
            }
            Shape::Insert { rot, sy, .. } => {
                if mirror {
                    *rot = th - *rot;
                    *sy = -*sy;
                } else {
                    *rot += th;
                }
            }
            Shape::Hatch { tf, outline, .. } => {
                move_outline(outline, t);
                *tf = *t;
            }
            _ => {}
        }
    }

    /// Blok içeriğini taban noktasına göre kaydırır.
    fn shift(&mut self, t: &Affine) {
        if let Shape::Arc { r, start, end } = &mut self.shape {
            // açılar uç noktalarından yeniden hesaplanır
            let (cx, cy) = (self.p[0], self.p[1]);
            let (ox, oy) = (t.x(cx, cy), t.y(cx, cy));
            for a in [start, end] {
                let (x, y) = (cx + *r * cos(to_radians(*a)), cy + *r * sin(to_radians(*a)));
                *a = to_degrees(atan2(t.y(x, y) - oy, t.x(x, y) - ox));
            }
        }
        self.move_points(t);
        match &mut self.shape {
            Shape::Text(x) => {
                x.rot += 0.0;
                if let Some(q) = &mut x.first {
                    (q[0], q[1]) = (t.x(q[0], q[1]), t.y(q[0], q[1]));
                }
            }
            Shape::Insert { rot, .. } => *rot += 0.0,
            Shape::Hatch { tf, outline, .. } => {
                move_outline(outline, t);
                *tf = t.then(tf);
            }
            _ => {}
        }
    }

    fn move_points(&mut self, t: &Affine) {
        for q in self.p.chunks_exact_mut(3) {
            (q[0], q[1]) = (t.x(q[0], q[1]), t.y(q[0], q[1]));
        }
    }
}

pub fn det(t: &Affine) -> f64 {
    t.a * t.d - t.b * t.c
}

fn move_outline(p: &mut [f64], t: &Affine) {
    for q in p.chunks_exact_mut(2).filter(|q| !q[0].is_nan()) {
        (q[0], q[1]) = (t.x(q[0], q[1]), t.y(q[0], q[1]));
    }
}

/// Kaydedilecek katman.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub name: String,
    pub color: i32,
    pub visible: bool,
    pub lineweight: i32,
    /// sürekli ise yok
    pub linetype: Option<String>,
    pub locked: bool,
    pub more: LayerMore,
}

pub struct Model<'a> {
    pub doc: &'a Document,
    pub layers: Vec<Layer>,
    /// ad sırası → katman
    layer_of: Vec<Option<u32>>,
    /// biçim elipsi, eğriyi ve yardımcı çizgiyi tanır; tanımazsa kırık yazılır, yardımcı çizgi yazılmaz
    pub curves: bool,
}

/// Model alanı ya da bir blok tanımı.
#[derive(Clone, Copy)]
pub struct Space<'a> {
    pub table: &'a EntityTable,
    pub start: usize,
    pub end: usize,
    base: [f64; 2],
}

impl<'a> Model<'a> {
    pub fn new(doc: &'a Document) -> Self {
        let mut index = HashMap::from([(fold_case("0"), 0u32)]);
        let mut m = Model { doc, layers: vec![new_layer("0")], layer_of: vec![None; doc.names().len()], curves: !doc.reduced };
        let mut find = |layers: &mut Vec<Layer>, name: &str| {
            *index.entry(fold_case(name)).or_insert_with(|| {
                layers.push(new_layer(name));
                layers.len() as u32 - 1
            })
        };
        for l in doc.layers.iter().filter(|l| !l.more.gone) {
            let k = find(&mut m.layers, &l.name) as usize;
            let o = &mut m.layers[k];
            o.color = l.saved.color;
            o.visible = l.saved.visible;
            o.locked = l.locked;
            o.more = l.more.clone();
            if l.more.frozen && !doc.reduced {
                o.visible = !l.more.off;
            }
            if l.saved.lineweight != -3 {
                o.lineweight = l.saved.lineweight;
            }
            if let Some(t) = l.linetype.as_ref().filter(|t| !t.is_empty() && !eq_ignore_case(t, "Continuous")) {
                o.linetype = Some(t.clone());
            }
        }
        // tabloda olmayan katmanlar nesnelerin dosyadaki sırasıyla eklenir
        for t in [&doc.block_entities, &doc.entities] {
            for e in t.iter().filter(|e| e.layer() != NameId::NONE && !ignored(e)) {
                let slot = &mut m.layer_of[e.layer().0 as usize];
                if slot.is_none() {
                    *slot = Some(find(&mut m.layers, doc.name(e.layer()).unwrap_or("0")));
                }
            }
        }
        m
    }

    /// Nesnenin katmanı ([`Model::layers`] sırası).
    pub fn layer(&self, name: NameId) -> usize {
        self.layer_of.get(name.0 as usize).copied().flatten().unwrap_or(0) as usize
    }

    pub fn space(&self) -> Space<'a> {
        Space { table: &self.doc.entities, start: 0, end: self.doc.entities.len(), base: [0.0; 2] }
    }
    pub fn block(&self, name: &str) -> Option<Space<'a>> {
        let b = self.doc.block(name)?;
        Some(Space { table: &self.doc.block_entities, start: b.entities.start as usize, end: b.entities.end as usize, base: b.base })
    }

    /// Belgedeki nesnenin kaydedilecek karşılığı; ağlarda her yüz ayrı nesnedir. Kaydedilmeyen nesne eklenmez.
    pub fn convert(&self, s: &Space<'a>, i: usize, out: &mut Vec<Ent<'a>>) {
        let e = s.table.get(i);
        if ignored(&e) {
            return;
        }
        let from = out.len();
        self.shapes(&e, out);
        for x in &mut out[from..] {
            if s.base != [0.0; 2] {
                x.shift(&Affine::translate(-s.base[0], -s.base[1]));
            }
            // sınır dosyada blok tanımının koordinatındadır
            if let Shape::Insert { name, clip: Some(c), .. } = &mut x.shape {
                if let Some(b) = self.doc.block(name).map(|b| b.base).filter(|b| *b != [0.0; 2]) {
                    c.chunks_exact_mut(2).for_each(|q| {
                        q[0] -= b[0];
                        q[1] -= b[1];
                    });
                }
            }
        }
    }

    fn shapes(&self, e: &EntRef<'a>, out: &mut Vec<Ent<'a>>) {
        let (f, i, kind) = (e.f(), e.ints(), e.kind());
        let (n, elev) = e.normal().unwrap_or(([0.0, 0.0, 1.0], 0.0));
        let tilted = n[0].abs() > 1e-9 || n[1].abs() > 1e-9;
        // (0,0,−1): x aynalanır
        let flip = n[2] < 0.0 && n[0].abs() < 1e-9 && n[1].abs() < 1e-9;
        let fx = |x: f64| if flip { -x } else { x };
        let lt = Some(e.linetype())
            .filter(|n| self.doc.name(*n).is_some_and(|n| !n.is_empty() && !eq_ignore_case(n, "ByLayer")))
            .unwrap_or(NameId::NONE);
        let mut push = |shape: Shape<'a>, p: Vec<f64>| {
            let mut x = Ent {
                shape,
                p,
                layer: e.layer(),
                color: match (e.true_color(), e.color()) {
                    (Some(c), _) => Color::Rgb(true_color(c as i32)),
                    (_, c @ 1..=255) => Color::Rgb(aci(c)),
                    (_, 0) => Color::ByBlock,
                    _ => Color::ByLayer,
                },
                lineweight: e.lineweight().unwrap_or(-1),
                linetype: lt,
                linetype_scale: Some(e.linetype_scale()).filter(|s| (s - 1.0).abs() > 1e-9).unwrap_or(1.0),
                tag: e.tag(),
                transparency: e.transparency(),
                data: e.data(),
                point: (kind == Kind::Point && self.curves).then(|| PointInfo {
                    name: e.str(0).unwrap_or(""),
                    code: e.str(1).unwrap_or(""),
                    flat: f[2].is_nan(),
                }),
            };
            let planar = match kind {
                Kind::Circle | Kind::Arc | Kind::LwPolyline | Kind::Solid | Kind::Trace => true,
                Kind::Text | Kind::Attrib | Kind::Attdef | Kind::MText | Kind::Insert | Kind::Hatch => true,
                Kind::Polyline => i[0] & (8 | 16 | 64) == 0,
                _ => false,
            };
            if tilted && planar {
                x.apply_ocs(&Affine::ocs(n, elev), kind == Kind::MText && i[1] != 0);
            }
            if let Some(z) = e.elevation() {
                x.p.chunks_exact_mut(3).for_each(|q| q[2] = z);
                if let Shape::Text(Text { first: Some(q), .. }) = &mut x.shape {
                    q[2] = z;
                }
            }
            out.push(x);
        };
        let path = |closed, bulge| Shape::Path { closed, bulge, width: 0.0, widths: vec![], solid: false };
        match kind {
            Kind::Line => push(Shape::Line, f.to_vec()),
            Kind::Point => push(Shape::Point, vec![f[0], f[1], if f[2].is_nan() { 0.0 } else { f[2] }]),
            Kind::Circle => push(Shape::Circle { r: f[3] }, vec![fx(f[0]), f[1], f[2]]),
            Kind::Arc => {
                let (start, end) = if flip { (180.0 - f[5], 180.0 - f[4]) } else { (f[4], f[5]) };
                push(Shape::Arc { r: f[3], start, end }, vec![fx(f[0]), f[1], f[2]]);
            }
            Kind::LwPolyline => {
                let v = f[1..].chunks_exact(3);
                if v.len() >= 2 {
                    let bulge = bulges(v.clone().map(|q| if q[2] == 0.0 { 0.0 } else { q[2] * if flip { -1.0 } else { 1.0 } }));
                    let p = v.flat_map(|q| [fx(q[0]), q[1], f[0]]).collect();
                    push(
                        Shape::Path {
                            closed: i[0] & 1 != 0,
                            bulge,
                            width: e.width(),
                            widths: e.widths().map_or(vec![], <[f64]>::to_vec),
                            solid: false,
                        },
                        p,
                    );
                }
            }
            Kind::Polyline if i[0] & (16 | 64) != 0 => mesh_faces(f, i, |p| push(Shape::Face, p)),
            Kind::Polyline => {
                let v = f.chunks_exact(4).zip(&i[3..]).filter(|(_, fl)| *fl & 16 == 0).map(|(q, _)| q);
                let p: Vec<f64> = v.clone().flat_map(|q| [fx(q[0]), q[1], q[2]]).collect();
                if p.len() >= 6 {
                    push(path(i[0] & 1 != 0, bulges(v.map(|q| q[3] * if flip { -1.0 } else { 1.0 }))), p);
                }
            }
            Kind::Face3d => {
                // son iki köşe planda aynıysa üçgen
                let tri = (f[9] - f[6]).abs() < 1e-9 && (f[10] - f[7]).abs() < 1e-9;
                push(Shape::Face, f[..if tri { 9 } else { 12 }].to_vec());
            }
            Kind::Solid | Kind::Trace => {
                let p = [0, 1, 3, 2].iter().flat_map(|k| [f[3 * k], f[3 * k + 1], 0.0]).collect();
                push(Shape::Path { closed: true, bulge: vec![], width: 0.0, widths: vec![], solid: true }, p);
            }
            Kind::Text | Kind::Attrib | Kind::MText => {
                if let Some((t, x, y)) = text(e, fx) {
                    push(Shape::Text(t), vec![x, y, f[2]]);
                }
            }
            Kind::Attdef if self.curves => {
                if let Some((mut t, x, y)) = text(e, fx) {
                    t.define = Some((e.str(1).unwrap_or(""), e.str(2).unwrap_or("")));
                    push(Shape::Text(t), vec![x, y, f[2]]);
                }
            }
            Kind::Insert => {
                if let Some(name) = e.str(0) {
                    let clip = e.clip().map(<[f64]>::to_vec);
                    push(Shape::Insert { name, sx: f[3], sy: f[4], rot: f[6], clip }, vec![fx(f[0]), f[1], f[2]]);
                }
            }
            Kind::Dimension => {
                if let Some(name) = e.str(0) {
                    push(Shape::Insert { name, sx: 1.0, sy: 1.0, rot: 0.0, clip: None }, vec![0.0; 3]);
                }
            }
            Kind::Ellipse if self.curves => {
                push(Shape::Ellipse { axis: [f[3], f[4], f[5]], ratio: f[6], t: [f[7], f[8]] }, f[..3].to_vec());
            }
            Kind::Ellipse => {
                let (full, p) = ellipse(f);
                push(path(full, vec![]), p);
            }
            Kind::Spline => {
                let curve = e.curve();
                if let Some(c) = curve.as_ref().filter(|_| self.curves) {
                    let p = c.ctrl.iter().flat_map(|q| [q[0], q[1], q[2]]).collect();
                    return push(Shape::Curve { curve: c.clone(), closed: i[0] & 1 != 0 }, p);
                }
                // eğriyi tanımayan biçime sık kırığı yazılır
                let p = curve.map_or_else(|| spline(f, i), |c| c.flatten(0.02).into_iter().flat_map(|q| q.1).collect());
                if p.len() >= 6 {
                    push(path(i[0] & 1 != 0 && i[4] == 0, vec![]), p);
                }
            }
            Kind::Ray if self.curves => push(Shape::Ray { d: [f[3], f[4], f[5]], both: i[0] != 0 }, f[..3].to_vec()),
            Kind::Leader => {
                if f.len() >= 4 {
                    push(path(false, vec![]), f.chunks_exact(2).flat_map(|q| [fx(q[0]), q[1], 0.0]).collect());
                }
            }
            Kind::Hatch => {
                let Some(outline) = e.outline().filter(|o| o.len() >= 6) else { return };
                let p = vec![outline[0], outline[1], f[0]];
                let tf = if flip { Affine::scaling(-1.0, 1.0) } else { Affine::IDENTITY };
                push(Shape::Hatch { hatch: e.hatch(), tf, outline: outline.into_owned() }, p);
            }
            Kind::Ole2Frame | Kind::Other | Kind::Ray | Kind::Attdef => {}
        }
    }

    /// Kaydedilmeyen nesne sayısı: kâğıt alanı, karşılığı olmayan ve hiç okunmayan türler.
    pub fn dropped(&self) -> usize {
        let lost = |e: &EntRef| match e.kind() {
            Kind::Other => !FILLERS.contains(&e.type_name()),
            Kind::Ray | Kind::Attdef => !self.curves,
            k => k == Kind::Ole2Frame || e.is_paper(),
        };
        self.doc.unread + self.doc.entities.iter().filter(|e| !e.is_derived() && !e.is_deleted() && lost(e)).count()
    }

    // ------------------------------------------------------------------ adlar

    pub fn layer_name(&self, k: usize) -> String {
        sym_name(Some(self.layers[k].name.as_str()).filter(|n| !n.is_empty()).unwrap_or("0"))
    }

    /// Çizgi tipinin tablodaki adı; tanımsızsa sürekli (AutoCAD tanımsız çizgi tipini reddeder).
    pub fn linetype_name(&self, n: &str) -> String {
        if let Some(s) = ["ByBlock", "ByLayer", "Continuous"].iter().find(|s| eq_ignore_case(n, s)) {
            return (*s).to_owned();
        }
        let key = crate::text::sym_key(n);
        let rec = self.doc.line_type_records.iter().find(|l| crate::text::sym_key(&l.name) == key);
        rec.map_or("Continuous".to_owned(), |l| sym_name(&l.name))
    }
}

fn ignored(e: &EntRef) -> bool {
    e.is_paper() || e.is_derived() || e.is_deleted() || e.kind() == Kind::Other && e.type_name() == FILLERS[0]
}

fn new_layer(name: &str) -> Layer {
    Layer { name: name.to_owned(), color: WHITE, visible: true, lineweight: -3, linetype: None, locked: false, more: LayerMore::default() }
}

/// AutoCAD'in ad kuralları: yasak karakterler `_` olur, boş ad "0".
pub fn sym_name(s: &str) -> String {
    let s = s.replace(['\n', '\r'], " ");
    let bad = |c: char| "<>/\\\":;?*|,=`\u{FFFD}".contains(c) || c < ' ';
    let t: String = trim(&s).chars().map(|c| if bad(c) { '_' } else { c }).collect();
    if t.is_empty() {
        "0".to_owned()
    } else {
        t
    }
}

/// Bloğun dosyadaki adı: tanım ve yerleşimde aynı, büyük harf. Adsız bloklar (*D, *U…) adlı bloğa çevrilir.
pub fn block_name(n: &str) -> String {
    let u = trim(n).to_uppercase();
    match u.strip_prefix('*') {
        Some(rest) => format!("PX_{}", sym_name(rest)),
        None => sym_name(&u),
    }
}

/// Bütün değerler sıfırsa boş.
fn bulges(v: impl Iterator<Item = f64>) -> Vec<f64> {
    let v: Vec<f64> = v.collect();
    if v.iter().any(|b| *b != 0.0) {
        v
    } else {
        vec![]
    }
}

/// MTEXT'in düz metni: biçim kodları silinir, paragraf sonu boşluk olur.
fn clean_mtext(s: &str) -> String {
    static CODES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\[fFHWQTACcp][^;]*;|\\[LlOoKkNn]|[{}]").expect("kalıp sabittir"));
    CODES.replace_all(&s.replace("\\P", " "), "").replace("\\~", " ")
}

/// Yazı ve görünen hizalama noktası; boş yazı kaydedilmez.
fn text<'a>(e: &EntRef<'a>, fx: impl Fn(f64) -> f64) -> Option<(Text<'a>, f64, f64)> {
    let (f, i) = (e.f(), e.ints());
    let raw = e.str(0).unwrap_or("");
    let is_mtext = e.kind() == Kind::MText;
    let text: Cow<str> = if is_mtext { trim(&clean_mtext(raw)).to_owned().into() } else { trim(raw).into() };
    // değeri boş tanım ve görünmez öznitelik de tanımdır
    if text.chars().all(is_space) && e.kind() != Kind::Attdef && i.get(5).is_none_or(|v| *v == 0) {
        return None;
    }
    let mut t = Text {
        text,
        height: f[3],
        rot: f[4],
        style: NameId(i[if is_mtext { 2 } else { 3 }] as u32),
        h_align: 0,
        v_align: 0,
        first: None,
        width_factor: 1.0,
        oblique: 0.0,
        mtext: None,
        flags: i.get(5).copied().unwrap_or(0),
        define: None,
    };
    let (mut x, mut y) = (f[0], f[1]);
    if is_mtext {
        t.mtext = Some(MText { raw, attach: i[0], width: f[5], line_spacing: f[6] });
        if i[1] != 0 {
            t.rot = to_degrees(atan2(f[8], f[7]));
        }
    } else {
        // öznitelikte de DXF 73 okunur
        (t.h_align, t.v_align, t.width_factor, t.oblique) = (i[0], i[4], f[5], f[6]);
        if (t.h_align != 0 || t.v_align != 0) && i[2] != 0 {
            t.first = Some([fx(x), y, f[2]]);
            (x, y) = (f[7], f[8]);
        }
    }
    Some((t, fx(x), y))
}

/// Tam çevrimde 72 parça, en az 16. Dönüş: kapalı mı, x,y,z…
fn ellipse(f: &[f64]) -> (bool, Vec<f64>) {
    let (cx, cy, z, mx, my, ratio, t0, mut t1) = (f[0], f[1], f[2], f[3], f[4], f[6], f[7], f[8]);
    if t1 <= t0 {
        t1 += 2.0 * PI;
    }
    let full = (t1 - t0 - 2.0 * PI).abs() < 1e-9;
    let steps = ((t1 - t0) / (2.0 * PI) * 72.0).ceil().clamp(16.0, MAX_STEPS) as usize;
    let p = (0..if full { steps } else { steps + 1 })
        .flat_map(|k| {
            let t = t0 + (t1 - t0) * k as f64 / steps as f64;
            [cx + mx * cos(t) - ratio * my * sin(t), cy + my * cos(t) + ratio * mx * sin(t), z]
        })
        .collect();
    (full, p)
}

/// Geçiş noktaları (en az iki değer çifti varsa), yoksa kontrol noktaları.
fn spline(f: &[f64], i: &[i32]) -> Vec<f64> {
    let (ctl, rest) = f.split_at(i[1] as usize);
    let (fit, rest) = rest.split_at(i[2] as usize);
    let (ctl_z, rest) = rest.split_at(i[3] as usize);
    // geçiş kotlarından sonra düğüm ve ağırlıklar gelir
    let fit_z = &rest[..rest.len().saturating_sub(i[5].unsigned_abs() as usize)];
    // hakem x,y,z'yi tek dizide sayar: en az 6 değer
    let (xy, z) = if fit.len() + fit_z.len() >= 6 { (fit, fit_z) } else { (ctl, ctl_z) };
    // kot bazı noktalarda eksikse hangisinin olduğu bilinmez (hakem koordinatları kaydırır, izlenmez): hepsi 0
    let z = if 2 * z.len() == xy.len() { z } else { &[] };
    xy.chunks_exact(2).enumerate().flat_map(|(k, q)| [q[0], q[1], z.get(k).copied().unwrap_or(0.0)]).collect()
}

/// Çok yüzlü (64) ya da ızgara (16) ağın yüzleri: üçgen 9, dörtgen 12 değer.
fn mesh_faces(f: &[f64], ints: &[i32], mut out: impl FnMut(Vec<f64>)) {
    let nv = f.len() / 4;
    let (flags, m, n) = (ints[0], ints[1], ints[2]);
    let vflags = &ints[3..3 + nv];
    let mut face = |pts: &[&[f64]], idx: [i64; 4]| {
        let mut c: Vec<i64> = vec![];
        for (q, i) in idx.into_iter().enumerate() {
            let repeated = c.last() == Some(&i) || q == 3 && c.first() == Some(&i);
            if i >= 0 && i < pts.len() as i64 && !repeated {
                c.push(i);
            }
        }
        if c.len() >= 3 {
            out(c.iter().flat_map(|i| pts[*i as usize][..3].iter().copied()).collect());
        }
    };
    let all = f.chunks_exact(4);
    if flags & 64 != 0 {
        let pts: Vec<&[f64]> = all.zip(vflags).filter(|(_, fl)| *fl & 64 != 0).map(|(q, _)| q).collect();
        for (k, q) in ints[3 + nv..].chunks_exact(4).enumerate() {
            if vflags[k] & (64 | 128) == 128 {
                face(&pts, [0, 1, 2, 3].map(|j| (q[j] as i64).abs() - 1));
            }
        }
        return;
    }
    let pts: Vec<&[f64]> = all.collect();
    if m < 2 || n < 2 || (pts.len() as i64) < m as i64 * n as i64 {
        return;
    }
    let (m, n) = (m as i64, n as i64);
    for i in 0..if flags & 1 != 0 { m } else { m - 1 } {
        for j in 0..if flags & 32 != 0 { n } else { n - 1 } {
            let (i2, j2) = ((i + 1) % m, (j + 1) % n);
            face(&pts, [i * n + j, i * n + j2, i2 * n + j2, i2 * n + j]);
        }
    }
}

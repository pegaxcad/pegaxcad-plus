//! Seçme: imlecin altındaki, pencerenin ya da çitin aldığı nesneler.

use crate::index::{holds, parallel};
use crate::prims::{self, dist, Box4, El, Prim, P2};
use crate::region::{Fence, FenceMode, Region};
use crate::track::Track;
use crate::{ops, Editor};
use pegax_geom::math::{cos, sin};
use pegax_geom::Affine;
use pegax_model::{Document, EntRef, Entity, Kind, NameId};
use serde::Serialize;

/// Boyu, alanı ve kapalılığı.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Measure {
    pub length: f64,
    pub area: f64,
    pub closed: bool,
}
/// Çizgisel nesnenin ölçüsü; ötekilerde yok.
pub(crate) fn measure(doc: &Document, e: &EntRef) -> Option<Measure> {
    let f = e.f();
    match e.kind() {
        Kind::Line => {
            let length = dist([f[0], f[1]], [f[3], f[4]]);
            (length > 0.0).then_some(Measure { length, ..Default::default() })
        }
        Kind::LwPolyline | Kind::Polyline | Kind::Circle | Kind::Arc => {
            let t = ops::to_track(&Entity::of(doc, e))?;
            Some(Measure { length: t.length(), area: if t.closed { t.area().abs() } else { 0.0 }, closed: t.closed })
        }
        Kind::Ellipse | Kind::Spline => {
            let (_, s) = ops::smooth(&Entity::of(doc, e))?;
            let v: Vec<P2> = s.samples(0.005).into_iter().map(|p| p.1).collect();
            let area = match &s {
                _ if !s.closed() => 0.0,
                crate::Smooth::Ellipse(f) => std::f64::consts::PI * f[6] * (f[3] * f[3] + f[4] * f[4]),
                _ => Track { els: crate::bond::closed(&v), closed: true, ..Default::default() }.area().abs(),
            };
            Some(Measure { length: s.length(), area, closed: s.closed() })
        }
        _ => None,
    }
}
/// Kullanıcının gördüğü tür: kapalı çoklu çizgi poligondur.
pub fn type_of(e: &EntRef) -> &'static str {
    match e.kind() {
        Kind::LwPolyline if e.ints()[0] & 1 != 0 => "Polygon",
        Kind::Polyline if e.ints()[0] & 1 != 0 && e.ints()[0] & (16 | 64) == 0 => "Polygon",
        Kind::Other => "Other",
        Kind::Line => "Line",
        Kind::LwPolyline => "LwPolyline",
        Kind::Polyline => "Polyline",
        Kind::Circle => "Circle",
        Kind::Arc => "Arc",
        Kind::Point => "Point",
        Kind::Face3d => "Face3d",
        Kind::Solid => "Solid",
        Kind::Trace => "Trace",
        Kind::Text => "Text",
        Kind::Attrib => "Attrib",
        Kind::Attdef => "Attdef",
        Kind::MText => "MText",
        Kind::Insert => "Insert",
        Kind::Dimension => "Dimension",
        Kind::Ellipse => "Ellipse",
        Kind::Spline => "Spline",
        Kind::Ray => "Ray",
        Kind::Leader => "Leader",
        Kind::Ole2Frame => "Ole2Frame",
        Kind::Hatch => "Hatch",
    }
}

/// Tıklamanın kuralları.
#[derive(Clone, Debug, Default)]
pub struct Aim<'a> {
    /// seçim kutusunun yarısı ve bir ekran pikseli, m
    pub max: f64,
    pub pixel: f64,
    pub visible: &'a [bool],
    /// seçili olanlar eşitlikte geri kalır
    pub selected: &'a [u32],
    /// dolu nesne içinden de seçilir
    pub fill: bool,
    /// içine tıklanınca seçilen kapalı çizgilerin (parsel) katmanları
    pub areas: &'a [String],
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Candidate {
    pub id: u32,
    pub kind: &'static str,
    pub layer: String,
    pub length: Option<f64>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Choice {
    /// tıklanınca seçilme sırasıyla
    pub list: Vec<Candidate>,
    /// baştan kaçı bir piksel içinde, birbirinden ayırt edilemez
    pub ties: usize,
    /// seçilebilen yoksa: imlecin altındaki kilitli nesnenin katmanı
    pub locked: Option<String>,
}

impl Editor {
    /// Eksik kutuları hesaplar: ilk kullanımda bütün çizim, sonra yalnız eklenenler.
    pub fn prepare(&mut self) {
        let (from, doc) = (self.index.len(), &self.doc);
        // silinmiş nesne geri alınabilir: onun da kutusu bulunur
        let more = parallel(doc.entities.len() - from, |i| prims::bounds(&prims::of(doc, from + i)));
        if !more.is_empty() {
            self.index.extend(more);
        }
    }
    /// Katman sırası; [`Document::layers`].
    pub(crate) fn layer_index(&self) -> impl Fn(NameId) -> usize + '_ {
        let index: std::collections::HashMap<String, usize> =
            self.doc.layers.iter().enumerate().map(|(i, l)| (l.name.to_uppercase(), i)).collect();
        let of: Vec<usize> = self.doc.names().iter().map(|n| index.get(&n.to_uppercase()).copied().unwrap_or(0)).collect();
        let zero = index.get("0").copied().unwrap_or(0);
        move |n| of.get(n.0 as usize).copied().unwrap_or(zero)
    }
    /// Görünen ve kilitsiz katmanlar: seçilebilenler.
    pub fn free(&self, visible: &[bool]) -> Vec<bool> {
        self.doc.layers.iter().enumerate().map(|(i, l)| visible.get(i).copied().unwrap_or(true) && !l.locked).collect()
    }
    /// Nesne ekranda ve `visible` katmanlarından birinde mi?
    pub(crate) fn on(&self, visible: &[bool]) -> impl Fn(u32) -> bool + Sync + '_ {
        let layer = self.layer_index();
        // ad başına bir kez: bir milyon nesnede katman aranmaz
        let on: Vec<bool> = (0..=self.doc.names().len() as u32).map(|n| visible.get(layer(NameId(n))).copied().unwrap_or(true)).collect();
        move |i| {
            let e = self.doc.entities.get(i as usize);
            !e.is_hidden() && !e.is_paper() && on[(e.layer().0 as usize).min(on.len() - 1)] && !self.veil.contains(&i)
        }
    }
    /// Kutusu `b`'ye değen, görünen nesneler.
    pub(crate) fn near(&mut self, b: &Box4, visible: &[bool]) -> Vec<u32> {
        self.prepare();
        let mut ids = self.index.query(b);
        let on = self.on(visible);
        ids.retain(|i| on(*i));
        ids
    }
    /// Görünen katmanlardaki nesneler, çizim sırasında.
    pub fn on_layers(&self, visible: &[bool]) -> Vec<u32> {
        let on = self.on(visible);
        (0..self.doc.entities.len() as u32).filter(|i| on(*i)).collect()
    }

    /// `max` içindeki en yakın nesne; eşitlikte üstte çizilen.
    pub fn pick(&mut self, p: P2, max: f64, visible: &[bool]) -> Option<u32> {
        self.choose(p, &Aim { max, visible, ..Default::default() }).list.first().map(|c| c.id)
    }
    /// Noktanın nesneye uzaklığı; alanın içi, yakındaki çizgiden sonra gelir.
    fn reach(&self, p: P2, id: u32, aim: &Aim) -> f64 {
        let solid = matches!(self.doc.entities.get(id as usize).kind(), Kind::Hatch | Kind::Solid | Kind::Trace);
        let d = prims::of(&self.doc, id as usize).into_iter().map(|q| match q {
            Prim::Curve { el, .. } => dist(p, el.at(el.nearest(p))),
            Prim::Node { p: q, insert: false } => dist(p, [q[0], q[1]]),
            Prim::Node { .. } => f64::INFINITY,
            Prim::Area(a) if (!solid || aim.fill) && prims::inside(&a, p) => aim.max * 0.95,
            Prim::Area(_) => f64::INFINITY,
        });
        d.fold(f64::INFINITY, f64::min)
    }
    /// Tıklamanın adayları: en yakın önce; bir pikselden az farkta seçili olmayan, taramadan önce sınırı, sonra üstteki, sonra
    /// küçük olan.
    pub fn choose(&mut self, p: P2, aim: &Aim) -> Choice {
        let b = [p[0] - aim.max, p[1] - aim.max, p[0] + aim.max, p[1] + aim.max];
        let near: Vec<(f64, u32)> =
            self.near(&b, aim.visible).into_iter().map(|i| (self.reach(p, i, aim), i)).filter(|c| c.0 <= aim.max).collect();
        let (locked, mut open): (Vec<_>, Vec<_>) = near.into_iter().partition(|c| self.on_locked_layer(c.1));
        let first = open.iter().map(|c| c.0).fold(f64::INFINITY, f64::min);
        let size = |i: u32| {
            let b = self.index.get(i);
            (b[2] - b[0]) + (b[3] - b[1])
        };
        let selected: std::collections::HashSet<u32> = aim.selected.iter().copied().collect();
        let tied = |d: f64| d == first || d - first < aim.pixel;
        let order = |i: u32| self.doc.entities.get(i as usize).order();
        let fill = |i: u32| self.doc.entities.get(i as usize).kind() == Kind::Hatch;
        open.sort_by(|a, b| {
            let far = |c: &(f64, u32)| if tied(c.0) { 0.0 } else { c.0 };
            let had = |c: &(f64, u32)| selected.contains(&c.1);
            far(a)
                .total_cmp(&far(b))
                .then(had(a).cmp(&had(b)))
                .then(fill(a.1).cmp(&fill(b.1)))
                .then((order(b.1), b.1).cmp(&(order(a.1), a.1)))
                .then(size(a.1).total_cmp(&size(b.1)))
        });
        let ties = open.iter().filter(|c| tied(c.0)).count();
        if open.is_empty() && locked.is_empty() && !aim.areas.is_empty() {
            let named = |l: &pegax_model::Layer| aim.areas.iter().any(|a| a.to_uppercase() == l.name.to_uppercase());
            let on: Vec<bool> = self.free(aim.visible).iter().zip(&self.doc.layers).map(|(on, l)| *on && named(l)).collect();
            open.extend(self.around(p, &on).map(|i| (0.0, i)));
        }
        let candidate = |c: &(f64, u32)| {
            let e = self.doc.entities.get(c.1 as usize);
            let layer = self.doc.name(e.layer()).unwrap_or("0").to_owned();
            Candidate { id: c.1, kind: type_of(&e), layer, length: measure(&self.doc, &e).map(|m| m.length) }
        };
        let under = locked.first().filter(|_| open.is_empty()).map(|c| candidate(c).layer);
        Choice { list: open.iter().take(20).map(candidate).collect(), ties: ties.max(open.len().min(1)), locked: under }
    }

    /// Kenarları `turn` (radyan, saat yönünün tersine) dönük pencere: görünüm döndürülmüşken ekrandaki dikdörtgen.
    pub fn window_turned(&mut self, a: P2, b: P2, turn: f64, crossing: bool, visible: &[bool]) -> Vec<u32> {
        if turn == 0.0 {
            return self.window(a, b, crossing, visible);
        }
        let (c, s) = (cos(turn), sin(turn));
        // pencerenin kendi eksenlerinde, `a` başlangıç
        let t = Affine { a: c, b: -s, c: s, d: c, e: 0.0, f: 0.0 }.then(&Affine::translate(-a[0], -a[1]));
        let q = [t.x(b[0], b[1]), t.y(b[0], b[1])];
        let w = [q[0].min(0.0), q[1].min(0.0), q[0].max(0.0), q[1].max(0.0)];
        let mut out = prims::EMPTY;
        for (x, y) in [(w[0], w[1]), (w[2], w[1]), (w[2], w[3]), (w[0], w[3])] {
            prims::put(&mut out, [a[0] + x * c - y * s, a[1] + x * s + y * c]);
        }
        let ids = self.near(&out, visible);
        let on = parallel(ids.len(), |k| {
            let list: Vec<Prim> = prims::of(&self.doc, ids[k] as usize).iter().map(|p| p.moved(&t)).collect();
            holds(&w, &prims::bounds(&list)) || crossing && ops::touches(&list, &w)
        });
        kept(ids, &on)
    }
    /// Pencere içindeki nesneler; `crossing` ise değenler de.
    pub fn window(&mut self, a: P2, b: P2, crossing: bool, visible: &[bool]) -> Vec<u32> {
        let w = [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])];
        let mut ids = self.near(&w, visible);
        if !crossing {
            ids.retain(|i| holds(&w, self.index.get(*i)));
            return ids;
        }
        let on = parallel(ids.len(), |k| holds(&w, self.index.get(ids[k])) || ops::touches(&prims::of(&self.doc, ids[k] as usize), &w));
        kept(ids, &on)
    }

    /// Çitin aldığı nesneler. Açık çizgide içerisi yoktur: kestikleri ya da ([`FenceMode::Outside`]…) kesmedikleri.
    pub fn fenced(&mut self, r: &Region, mode: FenceMode, visible: &[bool]) -> Vec<u32> {
        use FenceMode::*;
        let ids = self.near(&r.bounds, visible);
        let whole = matches!(mode, Inside | OutsideCrossing | OutsideClip) && r.is_closed();
        let on = parallel(ids.len(), |k| {
            let v = r.relation(&prims::of(&self.doc, ids[k] as usize));
            if whole {
                v.inside
            } else {
                v.touches
            }
        });
        let hit = kept(ids, &on);
        if matches!(mode, Inside | Crossing | Clip) {
            return hit;
        }
        let mut hit = hit.into_iter().peekable();
        let mut all = self.on_layers(visible);
        // çizilmeyen tanınmayan nesnenin yeri yoktur: dışarıda da sayılmaz
        all.retain(|i| hit.next_if_eq(i).is_none() && self.index.get(*i)[0] <= self.index.get(*i)[2]);
        all
    }
    /// Kapalı nesneden çit.
    pub fn fence_of(&self, id: u32) -> Option<Fence> {
        let t = ops::to_track(&self.entity(id).ok()?).filter(|t| t.closed)?;
        if let [El::Arc(a)] = &t.els[..] {
            return Some(Fence::Circle { c: a.c, r: a.r });
        }
        Some(Fence::Polygon { points: t.els.iter().map(corner).collect() })
    }

    /// `visible` katmanlarında noktayı içine alan en küçük kapalı çizgi; en küçüğü önce sınanır.
    pub fn around(&mut self, p: P2, visible: &[bool]) -> Option<u32> {
        let list = self.containing(p, visible);
        list.first().map(|c| c.1)
    }
    /// Noktayı içine alan kapalı çizgiler, alanıyla; küçükten büyüğe.
    pub(crate) fn containing(&mut self, p: P2, visible: &[bool]) -> Vec<(f64, u32)> {
        let ids = self.near(&[p[0], p[1], p[0], p[1]], visible);
        let mut out = vec![];
        for id in ids {
            let e = self.doc.entities.get(id as usize);
            if !matches!(e.kind(), Kind::LwPolyline | Kind::Polyline | Kind::Circle | Kind::Spline) {
                continue;
            }
            let Some(t) = ops::to_track(&Entity::of(&self.doc, &e)).filter(|t| t.closed) else { continue };
            if prims::inside(&outline(&t), p) {
                out.push((t.area().abs(), id));
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }
    /// Kapalı çizginin içindeki yazılardan ortasına en yakın olanı ve yeri: parsel, yapı, alan adı. Nokta bulunan
    /// katmandaki yazı o noktanın adı ya da kotudur, alana ad olmaz.
    pub(crate) fn name_in(&mut self, t: &Track) -> Option<(String, P2, u32)> {
        let v = outline(t);
        let c = crate::centroid(&v);
        let mut b = prims::EMPTY;
        t.els.iter().for_each(|e| e.grow(&mut b));
        let points = self.point_layers();
        let texts = self.near(&b, &[]).into_iter().filter_map(|i| {
            let e = self.doc.entities.get(i as usize);
            let p = [*e.f().first()?, *e.f().get(1)?];
            let on = is_label(&e, &points) && prims::inside(&v, p);
            on.then(|| (dist(p, c), i))
        });
        let id = texts.min_by(|a, b| a.0.total_cmp(&b.0))?.1;
        let e = self.doc.entities.get(id as usize);
        let s = plain_text(&e)?;
        let at = [e.f()[0], e.f()[1]];
        Some((s.lines().next()?.trim().to_owned(), at, id)).filter(|s| !s.0.is_empty())
    }
    /// Nokta bulunan katmanlar.
    pub(crate) fn point_layers(&self) -> Vec<bool> {
        self.points.iter().map(|n| *n > 0).collect()
    }
}

/// Alan adı olabilecek yazı; `points`: [`Editor::point_layers`].
pub(crate) fn is_label(e: &EntRef, points: &[bool]) -> bool {
    matches!(e.kind(), Kind::Text | Kind::MText) && !points.get(e.layer().0 as usize).copied().unwrap_or(false)
}
/// Yazının biçim kodları ayıklanmış hali.
/// Yazının biçimsiz metni.
pub fn plain_text(e: &EntRef) -> Option<String> {
    let s = e.str(0)?;
    Some(if e.kind() == Kind::MText { pegax_model::mtext::parse(s).text } else { s.to_owned() })
}

fn kept(ids: Vec<u32>, on: &[bool]) -> Vec<u32> {
    ids.into_iter().zip(on).filter(|v| *v.1).map(|v| v.0).collect()
}
/// Elemanın başı ve kabarıklığı.
fn corner(e: &El) -> [f64; 3] {
    let p = e.at(0.0);
    [p[0], p[1], if let El::Arc(a) = e { pegax_geom::math::tan(a.sweep / 4.0) } else { 0.0 }]
}
/// Çizginin köşeleri; yaylar 16 kirişle.
pub(crate) fn outline(t: &Track) -> Vec<P2> {
    let of = |e: &El| if matches!(e, El::Arc(_)) { 16 } else { 1 };
    t.els.iter().flat_map(|e| (0..of(e)).map(move |k| e.at(k as f64 / of(e) as f64))).collect()
}

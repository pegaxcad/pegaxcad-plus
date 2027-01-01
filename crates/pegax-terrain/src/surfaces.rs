//! Adlı yüzeyler: kaynakları, kırık hatları, sınırları ve stilleri ayrı; biri ötekinin kaynağı olabilir. Her yüzey grafta kendi
//! düğümleriyle durur, döngü reddedilir.

use crate::{by_place, Base, Ground, Settings, Shade, Source};
use pegax_tin::repair::{repair, Fixed, Options};
use pegax_tin::surface::{self, Surface};
use pegax_tin::{shape, Tin};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

type P2 = [f64; 2];
type P3 = [f64; 3];

/// Yüzeyin bir kaynağı. Katman, çizimin katman sırasıdır; `None`: bütün katmanlar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Input {
    /// kotlu noktalar ve 3B çoklu çizgiler
    Points { layer: Option<u32> },
    /// eşyükselti eğrileri: 3B ya da kotu olan 2B çoklu çizgi; hepsi kırık hattır
    Contours { layer: Option<u32> },
    /// 3B yüzler, Netcad ve LandXML üçgenleri
    Triangles { layer: Option<u32> },
    /// nokta grubu
    Group { name: String },
    /// tek tek seçilen nesneler: çizimdeki gizli grubun üyeleri. `zero`: kotu tam 0 olan nokta da alınır
    Objects {
        group: String,
        #[serde(default)]
        zero: bool,
    },
    /// başka bir adlı yüzey
    Surface { id: u32 },
}
impl Input {
    pub fn layer_mut(&mut self) -> Option<&mut u32> {
        match self {
            Input::Points { layer } | Input::Contours { layer } | Input::Triangles { layer } => layer.as_mut(),
            _ => None,
        }
    }
}

/// Eğrilerin ve boyamanın görünüşü.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Style {
    /// ara eğri aralığı; yoksa önerilen
    pub interval: Option<f64>,
    /// kaç eğride bir ana eğri
    pub major: u32,
    /// eğimi az yerde ara eğrilerin arasına yarım eğri
    pub half: bool,
    /// ara eğrileri birbirinden bundan uzaksa yarım eğri çizilir, m
    pub half_gap: f64,
    /// köşe yumuşatma sayısı; 0: yok
    pub smooth: u32,
    /// ana eğrilere kot
    pub labels: bool,
    /// kot yazılarının arası, m; 0: eğri başına bir
    pub label_gap: f64,
    /// yazı yüksekliği, m; 0: yüzeyin boyuna göre
    pub label_height: f64,
    /// ara, ana ve yarım eğri rengi (`0xRRGGBB`); yoksa hazır renk
    pub colors: [Option<u32>; 3],
    /// ara, ana ve yarım eğri kalınlığı, mm'nin yüzde biri; 0: ince
    pub weights: [u32; 3],
    pub triangles: bool,
    pub shade: Shade,
    /// üçgen köşelerine kot
    pub vertex_levels: bool,
}
impl Default for Style {
    fn default() -> Self {
        Style {
            interval: None,
            major: 5,
            half: false,
            half_gap: 20.0,
            smooth: 0,
            labels: true,
            label_gap: 0.0,
            label_height: 0.0,
            colors: [None; 3],
            weights: [0; 3],
            triangles: false,
            shade: Shade::None,
            vertex_levels: false,
        }
    }
}
pub(crate) fn is_default(s: &Style) -> bool {
    *s == Style::default()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Named {
    /// projede tektir ve değişmez
    pub id: u32,
    pub name: String,
    /// sırayla: noktalardan kurulan yüzeyin üstüne üçgen ve yüzeyler; üste gelen geçerlidir
    pub inputs: Vec<Input>,
    /// noktaların katmanındaki 3B çoklu çizgiler kırık hat olsun
    pub breaklines: bool,
    /// elle eklenen kırık hatlar
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub breaks: Vec<Vec<P3>>,
    /// dıştaki daha uzun kenarlı üçgenler budanır; 0: budama yok
    pub max_edge: f64,
    /// eğriden kurulurken aynı eğride kalan düz üçgenlere ara nokta
    pub fit: bool,
    /// dış sınır; boşsa yok
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outer: Vec<P2>,
    /// buralarda yüzey yoktur
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Vec<P2>>,
    /// buralarda yüzey vardır, eğrisi ve üçgeni çizilmez
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hide: Vec<Vec<P2>>,
    #[serde(skip_serializing_if = "is_default")]
    pub style: Style,
}

impl Settings {
    pub fn surface(&self, id: u32) -> Option<&Named> {
        self.surfaces.iter().find(|s| s.id == id)
    }
    pub fn surface_mut(&mut self, id: u32) -> Option<&mut Named> {
        self.surfaces.iter_mut().find(|s| s.id == id)
    }
    /// Kaynağın görünüşü: adlı yüzeyde kendisinin, ötekilerde panelin ayarı.
    pub fn style_of(&self, source: Source) -> Style {
        match source {
            Source::Named { id } => self.surface(id).map(|s| s.style.clone()).unwrap_or_default(),
            _ => Style { interval: self.interval, triangles: self.show_triangles, shade: self.shade, ..self.style.clone() },
        }
    }
    /// Kullanılmayan en küçük kimlik.
    pub fn next_surface(&self) -> u32 {
        self.surfaces
            .iter()
            .map(|s| s.id)
            .chain(self.edits.iter().filter_map(|e| if let Source::Named { id } = e.source { Some(id) } else { None }))
            .max()
            .unwrap_or(0)
            + 1
    }
}

/// Nokta gruplarının kotlu noktaları.
pub type Groups = BTreeMap<String, Vec<P3>>;

/// Yüzey için tek tek seçilen nesneler.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Members {
    pub points: Vec<P3>,
    /// kotlu çizgiler; hepsi kırık hattır
    pub lines: Vec<Vec<P3>>,
    /// 3B yüzlerin üçgenleri
    pub faces: Vec<[P3; 3]>,
}
pub type Objects = BTreeMap<String, Members>;
/// Çizimden, belgenin dışında toplanan kaynaklar.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Gathered {
    pub groups: Groups,
    pub objects: Objects,
}

impl Members {
    /// Yalnız bu nesnelerden kurulan yüzey ve `max_edge` budamasının sildiği üçgen sayısı.
    pub fn build(&self, zero: bool, max_edge: f64) -> Option<(Tin, usize)> {
        let group = String::new();
        let n = Named { inputs: vec![Input::Objects { group: group.clone(), zero }], max_edge, ..Default::default() };
        let of = Gathered { objects: Objects::from([(group, self.clone())]), ..Default::default() };
        let whole = Named { max_edge: 0.0, ..n.clone() }.build(&Base::default(), &of, &[])?;
        if max_edge <= 0.0 {
            return Some((Arc::into_inner(whole.tin)?, 0));
        }
        let g = n.build(&Base::default(), &of, &[])?;
        let removed = whole.tin.m.triangle_count() - g.tin.m.triangle_count();
        Some((Arc::into_inner(g.tin)?, removed))
    }
    /// 3B yüzler yüzey olarak.
    fn plate(&self) -> Option<pegax_tin::surface::Surface> {
        let mut b = pegax_tin::Builder::default();
        for f in &self.faces {
            b.add(*f, 0).ok()?;
        }
        Some(crate::edit::surface_of(&b.build()?))
    }
}

impl Named {
    /// Yüzeyin görünüşü ve adı dışındaki, geometrisini belirleyen kısmı.
    pub(crate) fn shape(&self) -> Named {
        Named { name: String::new(), style: Style::default(), hide: vec![], ..self.clone() }
    }
    /// Kaynak olan yüzeyler.
    pub(crate) fn needs(&self) -> impl Iterator<Item = u32> + '_ {
        self.inputs.iter().filter_map(|i| if let Input::Surface { id } = i { Some(*id) } else { None })
    }

    /// `others`: [`needs`](Self::needs) sırasıyla kurulmuş yüzeyler.
    pub(crate) fn build(&self, base: &Base, of: &Gathered, others: &[Option<&Tin>]) -> Option<Ground> {
        let mut p: Vec<P3> = vec![];
        let mut breaks: Vec<[usize; 2]> = vec![];
        let mut contours = false;
        let mut chain = |p: &mut Vec<P3>, v: &[P3], hard: bool| {
            if hard {
                breaks.extend((1..v.len()).map(|i| [p.len() + i - 1, p.len() + i]));
            }
            p.extend(v);
        };
        for i in &self.inputs {
            let on = |l: &u32, layer: &Option<u32>| layer.is_none_or(|k| k == *l);
            match i {
                Input::Points { layer } => {
                    p.extend(base.points.iter().filter(|q| on(&q.1, layer)).map(|q| q.0));
                    base.lines.iter().filter(|l| on(&l.1, layer)).for_each(|(v, _)| chain(&mut p, v, self.breaklines));
                }
                Input::Contours { layer } => {
                    contours = true;
                    base.lines.iter().chain(&base.flats).filter(|l| on(&l.1, layer)).for_each(|(v, _)| chain(&mut p, v, true));
                }
                Input::Group { name } => p.extend(of.groups.get(name).into_iter().flatten()),
                Input::Objects { group, zero } => {
                    if let Some(m) = of.objects.get(group) {
                        p.extend(m.points.iter().filter(|q| *zero || q[2] != 0.0));
                        m.lines.iter().for_each(|v| chain(&mut p, v, true));
                    }
                }
                _ => {}
            }
        }
        self.breaks.iter().for_each(|v| chain(&mut p, v, true));
        let p = by_place(p, &mut breaks);
        let fixed = Fixed::new(breaks.iter().map(|e| e.map(|i| [p[i][0], p[i][1]])));
        let b = surface::build(&p, &breaks, None, self.max_edge.max(0.0), "");
        let mut s = b.surface.map(Surface::ordered);
        if let (Some(t), true) = (&s, contours && self.fit) {
            s = Some(repair(t, &fixed, &Options { spikes: false, thin: false, angle: 1.0, ..Default::default() }).0);
        }
        let mut others = others.iter();
        for i in &self.inputs {
            let top = match i {
                Input::Triangles { layer } => base.tin.as_ref().and_then(|t| match layer {
                    None => Some(crate::edit::surface_of(t)),
                    Some(l) => pegax_tin::analysis::subset(t, |k| k == *l).map(|m| crate::edit::surface_of(&m)),
                }),
                Input::Objects { group, .. } => of.objects.get(group).filter(|m| !m.faces.is_empty()).and_then(Members::plate),
                Input::Surface { .. } => others.next().copied().flatten().map(|t| crate::edit::surface_of(&t.m)),
                _ => None,
            };
            if let Some(mut top) = top {
                top.tri_layer.iter_mut().for_each(|l| *l = 0);
                top.layers = vec![String::new()];
                s = Some(s.map_or(top.clone(), |s| shape::paste(&s, &top)));
            }
        }
        let mut s = s?;
        if self.outer.len() > 2 {
            s = shape::clip(&s, &self.outer, true);
        }
        for h in self.holes.iter().filter(|h| h.len() > 2) {
            s = shape::clip(&s, h, false);
        }
        let tin = Arc::new(Tin::new(s.to_tin()?));
        Some(Ground { tin, duplicates: b.duplicates, failed_breaklines: b.failed_breaklines, skipped: vec![], fixed: Arc::new(fixed) })
    }
}

/// Bir yüzeyin çalışma sonucu.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NamedReport {
    pub id: u32,
    /// kurulamadıysa `None`
    pub info: Option<crate::SurfaceInfo>,
    /// yüzeyler birbirinin kaynağı: bu yüzeyin bağı kurulmadı
    pub cycle: bool,
    /// uygulanamayan düzeltmelerin [`Settings::edits`] içindeki sıraları
    pub skipped: Vec<usize>,
}

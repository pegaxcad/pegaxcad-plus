//! Bağlı etiket: yazısı ve yeri bir çizgiden türetilir. Kaynağı değişince aynı adımda yeniden üretilir; bu yüzden geri alma
//! ayrıca bir şey saklamaz. Bağ, etiketin kimliğine yazılır: kimlikler değişmediği için eski hali eski bağıyla geri gelir.

use crate::note::Outside;
use crate::prims::{dist, P2};
use crate::track::Track;
use crate::{request, Editor};
use pegax_geom::Affine;
use pegax_model::{Entity, Kind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Etiketin gösterdiği.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Shows {
    Area,
    /// kaçıncı kenarın boyu
    Length(usize),
    /// kaçıncı köşenin kotu
    Corner(usize),
    /// noktanın adı ve kotu
    Point,
    /// çizginin bütünü (boru), ortasında
    Line,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    /// kaynak nesne
    pub source: u32,
    pub shows: Shows,
    pub digits: usize,
    /// elle verilen yer; yoksa kaynaktan bulunur
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<P2>,
    /// etiketin kalıbı: `{malik} · {alan:1} m²`; süslü ayraçta ek veri alanı ya da ölçü adı. Yoksa alan ya da uzunluk yazılır
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    /// etiket stili; değişince etiket de değişir
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    /// `at`'ı çakışmasız yerleşim buldu: yeniden yerleştirilebilir ve kaynağıyla birlikte gider
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub placed: bool,
    /// alanın adını veren yazı
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<u32>,
}
impl Link {
    pub fn new(source: u32, shows: Shows, digits: usize) -> Link {
        Link { source, shows, digits, at: None, form: None, style: None, placed: false, name: None }
    }
}

/// Etiketin okuduğu değerler.
pub(crate) struct Facts<'a> {
    pub source: &'a Entity,
    pub track: Option<&'a Track>,
    pub edge: Option<usize>,
    pub name: Option<&'a str>,
    pub outside: &'a Outside,
    pub digits: usize,
}
impl Facts<'_> {
    /// Ölçülen parçanın iki ucu ve kotları.
    fn ends(&self) -> Option<([P2; 2], [f64; 2])> {
        let t = self.track?;
        let n = t.els.len();
        let (a, b) = self.edge.map_or((0, n), |k| (k, k + 1));
        let z = |k: usize| t.z.get(k).or(if t.closed { t.z.first() } else { t.z.last() }).copied().unwrap_or(0.0);
        Some(([t.els.get(a)?.at(0.0), t.els.get(b - 1)?.at(1.0)], [z(a), z(b)]))
    }
    fn text(&self, name: &str) -> Option<String> {
        let (name, digits) = match name.split_once(':') {
            Some((n, d)) => (n, d.trim().parse::<usize>().map_or(self.digits, |d| d.min(8))),
            None => (name, self.digits),
        };
        let key = crate::fold(name.trim());
        if let Some(d) = self.source.data.iter().find(|d| crate::fold(&d.0) == key) {
            return Some(d.1.clone());
        }
        let num = |v: f64| Some(format!("{v:.digits$}"));
        let e = self.source;
        let point = e.kind == Kind::Point;
        let outside = |key: &str| {
            // bütün çizgide ortadaki parça
            let t = self.track?;
            let el = t.els.get(self.edge.unwrap_or(t.els.len() / 2))?;
            self.outside.measure.as_ref()?(key, &[el.at(0.0), el.at(0.5), el.at(1.0)])
        };
        match &key[..] {
            "ad" | "no" | "name" if point => e.s.first().cloned().flatten(),
            "kod" | "code" if point => e.s.get(1).cloned().flatten(),
            "ad" | "no" | "name" => self.name.map(str::to_owned),
            "kot" | "z" | "level" => match point {
                true => e.f.get(2).copied().filter(|z| !z.is_nan()).and_then(num),
                false => self.ends().and_then(|(_, z)| num(z[0])),
            },
            "y" | "sagadeger" | "dogu" | "east" => e.f.first().copied().filter(|_| point).and_then(num),
            "x" | "yukaridgr" | "yukarideger" | "kuzey" | "north" => e.f.get(1).copied().filter(|_| point).and_then(num),
            "alan" | "area" => self.track.and_then(|t| num(t.area().abs())),
            "cevre" | "perimeter" => self.track.and_then(|t| num(t.length())),
            "uzunluk" | "length" => {
                self.track.and_then(|t| num(self.edge.map_or_else(|| t.length(), |k| t.els.get(k).map_or(0.0, |e| e.length()))))
            }
            "arazi" | "ground" => {
                let (p, z) = self.ends()?;
                let l = self.track.map(|t| self.edge.map_or_else(|| t.length(), |k| t.els.get(k).map_or(0.0, |e| e.length())))?;
                let mean = (z[0] + z[1]) / 2.0;
                num(l * self.outside.ground.as_ref().and_then(|g| g(p[0], p[1], (mean != 0.0).then_some(mean))).unwrap_or(1.0))
            }
            "semt" | "bearing" => {
                let ([a, b], _) = self.ends()?;
                let deg = pegax_geom::math::to_degrees(pegax_geom::math::atan2(b[0] - a[0], b[1] - a[1])).rem_euclid(360.0);
                // yuvarlanınca 400 olmaz
                let s = format!("{:.digits$}", deg / 0.9);
                Some(if s.starts_with("400") { format!("{:.digits$}", 0.0) } else { s })
            }
            "egim" | "slope" => {
                let v = outside("egim").or_else(|| {
                    let ([a, b], z) = self.ends()?;
                    let l = dist(a, b);
                    (l > 0.0).then(|| (z[1] - z[0]) / l * 100.0)
                });
                v.and_then(num)
            }
            "kotfarki" | "kot_farki" | "rise" => self.ends().and_then(|(_, z)| num(z[1] - z[0])),
            "cap" | "diameter" => outside("cap").map(|v| format!("{v:.0}")),
            "katman" | "layer" => Some(e.layer.clone().unwrap_or_else(|| "0".into())),
            _ => self.outside.fields.get(&key).cloned(),
        }
    }
}
/// Kalıptaki alanları doldurur; bulunmayan alan boş kalır.
pub(crate) fn fill(form: &str, facts: &Facts) -> String {
    let mut out = String::new();
    let mut rest = form;
    while let Some((before, after)) = rest.split_once('{') {
        let Some((name, tail)) = after.split_once('}') else { break };
        out.push_str(before);
        out.push_str(&facts.text(name).unwrap_or_default());
        rest = tail;
    }
    out + rest
}

/// Kaynağı değişen etiketlere ne olacağı.
#[derive(Clone, Copy)]
pub(crate) enum Bind<'a> {
    /// yeni nesneler eskilerin devamı değildir: etiket düz yazı olur
    Break,
    /// kaynakla birlikte silinir
    Remove,
    /// eski nesne → `added` içindeki sırası; `turn`: hepsine uygulanan dönüşüm
    Follow { heirs: &'a [(u32, usize)], turn: Option<&'a Affine> },
    /// not ve etiketin kendisi yeniden üretildi: `f`'deki bağları geçerlidir
    Renew(&'a [(u32, usize)]),
    /// kopyalar: etiket kaynağıyla birlikte kopyalandıysa kopyası kopyaya bağlanır
    Copy(&'a [(u32, usize)], &'a Affine),
}

fn track(e: &Entity) -> Option<Track> {
    let mut e = e.clone();
    crate::flatten(&mut e).then(|| Track::of(&e)).flatten()
}
pub(crate) fn place(e: &Entity) -> P2 {
    [e.f[7], e.f[8]]
}

/// Etiketin kaynaktan sıfırdan üretilmiş hali; kaynak artık onu veremiyorsa yok. Katman, renk, yükseklik ve sıra `like`'ındır.
/// `d`: nokta etiketinin uzaklığı, yükseklik katı.
pub(crate) fn derive(like: &Entity, l: &Link, source: &Entity, name: Option<&str>, d: P2, outside: &Outside) -> Option<Entity> {
    let t = track(source);
    let h = like.f[3];
    let facts = |edge| Facts { source, track: t.as_ref(), edge, name, outside, digits: l.digits };
    let auto = match l.shows {
        Shows::Point => {
            let p = [*source.f.first()?, *source.f.get(1)?];
            if source.kind != Kind::Point {
                return None;
            }
            let ha = if d[0] < 0.0 { 2 } else { 0 };
            let mut e = request::text([p[0] + d[0] * h, p[1] + d[1] * h, 0.0], h, 0.0, "", [ha, 0]);
            e.s = vec![Some(fill(l.form.as_deref().unwrap_or("{ad}"), &facts(None)))];
            e
        }
        Shows::Corner(k) => {
            let t = t.as_ref()?;
            let p = t.els.get(k).map(|e| e.at(0.0)).or_else(|| t.els.last().filter(|_| k == t.els.len()).map(|e| e.at(1.0)))?;
            let z = t.z.get(k).copied().filter(|z| !z.is_nan())?;
            request::text([p[0] + d[0] * h, p[1] + d[1] * h, 0.0], h, 0.0, &format!("{z:.*}", l.digits), [0, 0])
        }
        Shows::Line => {
            // ortadaki parçanın üstünde, okunur yönde
            let t = t.as_ref()?;
            let (mut left, mut k) = (t.length() / 2.0, 0);
            while k + 1 < t.els.len() && left > t.els[k].length() {
                left -= t.els[k].length();
                k += 1;
            }
            let part = Track { els: vec![t.els[k]], closed: false, z: vec![0.0; 2], w: vec![] };
            let mut out = vec![];
            request::labels(&part, false, h, l.digits, &mut out);
            let mut e = out.pop()?;
            e.s = vec![Some(fill(l.form.as_deref().unwrap_or("{uzunluk}"), &facts(None)))];
            e
        }
        Shows::Area | Shows::Length(_) => {
            let t = t.as_ref()?;
            let mut out = vec![];
            request::labels(t, l.shows == Shows::Area, h, l.digits, &mut out);
            let edge = if let Shows::Length(k) = l.shows { Some(k) } else { None };
            let k = edge.unwrap_or(0);
            let mut e = (k < out.len()).then(|| out.swap_remove(k))?;
            if let Some(form) = &l.form {
                e.s = vec![Some(fill(form, &facts(edge)))];
            }
            e
        }
    };
    let mut e = like.clone();
    (e.f, e.i, e.s) = (auto.f, auto.i, auto.s);
    if let Some(p) = l.at {
        (e.f[0], e.f[1], e.f[7], e.f[8]) = (p[0], p[1], p[0], p[1]);
        if !l.placed {
            e.f[4] = like.f[4];
        }
        e.i = like.i.clone();
    }
    // yazının kotu elle verilmişse kalır
    e.f[2] = like.f[2];
    Some(e)
}

/// Kaynağın kenar sayısı değişince hangi kenar hangisinin devamıdır: ortası en yakın olan, her kenar bir kez.
fn same_edge(old: &Entity, new: &Entity, k: usize) -> Option<usize> {
    let (a, b) = (track(old)?, track(new)?);
    if a.els.len() == b.els.len() {
        return Some(k);
    }
    let near = |p: P2, t: &Track| {
        let far = t.els.iter().map(|e| dist(p, e.at(0.5)));
        far.enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).map(|f| f.0)
    };
    let j = near(a.els.get(k)?.at(0.5), &b)?;
    // iki kenar aynı kenara düşerse yakın olan alır
    (near(b.els[j].at(0.5), &a) == Some(k)).then_some(j)
}

/// Bir adımın etiketlerde yaptıkları.
#[derive(Default)]
pub(crate) struct Derived {
    pub removed: Vec<u32>,
    /// son değer: yerine geçtiği etiket
    pub added: Vec<(Entity, Option<Link>, u32)>,
    /// `added`'ın kullanıcı nesnelerine verilen bağlar
    pub given: Vec<(usize, Link, Entity)>,
    /// bağı kopanlar
    pub broken: usize,
}

impl Editor {
    /// Yaşayan bağlı etiketler.
    pub fn links(&self) -> BTreeMap<u32, &Link> {
        self.links.iter().filter(|l| !self.doc.entities.get(*l.0 as usize).is_deleted()).map(|l| (*l.0, l.1)).collect()
    }
    pub fn link(&self, id: u32) -> Option<&Link> {
        self.links.get(&id)
    }
    /// Etiketin kaynağından sıfırdan üretilmiş hali.
    pub fn derived(&self, label: u32) -> Option<Entity> {
        let l = self.links.get(&label)?;
        self.label(&self.entity(label).ok()?, l, &self.entity(l.source).ok()?, |i| self.entity(i).ok())
    }
    fn label(&self, like: &Entity, l: &Link, source: &Entity, find: impl Fn(u32) -> Option<Entity>) -> Option<Entity> {
        let name = l.name.and_then(find).and_then(|e| first_line(&e));
        let style = l.style.as_ref().and_then(|n| self.tables.labels.iter().find(|s| s.name == *n));
        derive(like, l, source, name.as_deref(), style.map_or([0.6, 0.4], |s| s.d), &self.outside)
    }
    /// Kaynağıyla giden yer: elle verilen kalır (ya da `turn` ile döner), yerleşimin bulduğu kaynağın ötelenmesini izler.
    fn carried(&self, l: &Link, like: &Entity, old: &Entity, new: &Entity, turn: Option<&Affine>) -> Option<P2> {
        let p = l.at?;
        if let Some(t) = turn {
            return Some([t.x(p[0], p[1]), t.y(p[0], p[1])]);
        }
        if !l.placed {
            return Some(p);
        }
        let free = Link { at: None, ..l.clone() };
        let of = |s: &Entity| self.label(like, &free, s, |_| None).map(|e| place(&e));
        let (a, b) = (of(old)?, of(new)?);
        Some([p[0] + b[0] - a[0], p[1] + b[1] - a[1]])
    }
    /// `removed`'un yerine gelecek etiketler. `first`: `added`'ın alacağı ilk kimlik. Etiketin yazısı elle değişmişse `None`.
    pub(crate) fn follow(&self, removed: &[u32], added: &[Entity], first: u32, bind: Bind) -> Option<Derived> {
        let mut out = Derived::default();
        if self.links.is_empty() {
            return Some(out);
        }
        let gone: BTreeMap<u32, ()> = removed.iter().map(|i| (*i, ())).collect();
        let (heirs, turn) = match bind {
            Bind::Follow { heirs, turn } => (heirs, turn),
            Bind::Copy(pairs, _) => {
                let of: BTreeMap<u32, usize> = pairs.iter().copied().collect();
                for (label, k) in pairs {
                    let Some(l) = self.links.get(label) else { continue };
                    if let Some(s) = of.get(&l.source) {
                        let at = l.at.map(|_| place(&added[*k]));
                        let name = l.name.map(|n| of.get(&n).map_or(n, |k| first + *k as u32));
                        let l = Link { source: first + *s as u32, at, name, ..l.clone() };
                        let find = |i: u32| if i >= first { added.get((i - first) as usize).cloned() } else { self.entity(i).ok() };
                        out.given.extend(self.label(&added[*k], &l, &added[*s], find).map(|e| (*k, l, e)));
                    }
                }
                return Some(out);
            }
            _ => (&[][..], None),
        };
        let heir: BTreeMap<u32, usize> = heirs.iter().copied().collect();
        let find = |i: u32| if i >= first { added.get((i - first) as usize).cloned() } else { self.entity(i).ok() };
        for (label, l) in self.links() {
            let source = heir.get(&l.source).copied();
            // adı veren yazı silindiyse etiket adsız kalır
            let name = l.name.and_then(|n| if gone.contains_key(&n) { heir.get(&n).map(|k| first + *k as u32) } else { Some(n) });
            if gone.contains_key(&label) {
                // etiketin kendisi değişti: yeri artık elle verilmiştir
                let Some(k) = heir.get(&label) else { continue };
                let (old, new) = (self.entity(label).ok()?, &added[*k]);
                if old.s != new.s {
                    return None;
                }
                let moved = place(&old) != place(new);
                let at = if source.is_some() && l.at.is_none() || !moved { l.at } else { Some(place(new)) };
                let placed = l.placed && (source.is_some() || !moved);
                let l = Link { source: source.map_or(l.source, |s| first + s as u32), at, placed, name, ..l.clone() };
                // dönüşen etiket de kaynaktan üretilir: döndürülen yazının okunur yönü değişebilir
                let e = match source {
                    Some(s) => self.label(new, &l, &added[s], find),
                    None => self.label(new, &l, &self.entity(l.source).ok()?, find),
                };
                out.given.extend(e.map(|e| (*k, l, e)));
            } else if gone.contains_key(&l.source) || name != l.name {
                let e = self.entity(label).ok()?;
                let next = if gone.contains_key(&l.source) { source.map(|s| (first + s as u32, added[s].clone())) } else { None };
                let next = next.or_else(|| Some((l.source, self.entity(l.source).ok()?)).filter(|s| !gone.contains_key(&s.0)));
                let next = next.and_then(|(id, new)| {
                    let old = self.entity(l.source).ok()?;
                    let shows = match l.shows {
                        Shows::Length(k) => Shows::Length(same_edge(&old, &new, k)?),
                        s => s,
                    };
                    let at = self.carried(l, &e, &old, &new, turn.filter(|_| source.is_some()));
                    let l = Link { source: id, shows, at, name, ..l.clone() };
                    self.label(&e, &l, &new, find).map(|e| (e, Some(l), label))
                });
                out.removed.push(label);
                match next {
                    Some(n) => out.added.push(n),
                    // kaynağıyla silinir; kenarı kalmayan etiket de
                    None if source.is_some() || matches!(bind, Bind::Remove) => {}
                    None => {
                        out.broken += 1;
                        out.added.push((e, None, label));
                    }
                }
            }
        }
        Some(out)
    }
}
/// Yazının biçimsiz ilk satırı.
pub(crate) fn first_line(e: &Entity) -> Option<String> {
    let s = e.s.first()?.as_deref()?;
    let s = if e.kind == Kind::MText { pegax_model::mtext::parse(s).text } else { s.to_owned() };
    s.lines().next().map(|l| l.trim().to_owned()).filter(|l| !l.is_empty())
}

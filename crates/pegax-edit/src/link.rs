//! Bağlı etiket: yazısı ve yeri bir çizgiden türetilir. Kaynağı değişince aynı adımda yeniden üretilir; bu yüzden geri alma
//! ayrıca bir şey saklamaz. Bağ, etiketin kimliğine yazılır: kimlikler değişmediği için eski hali eski bağıyla geri gelir.

use crate::prims::{dist, P2};
use crate::track::Track;
use crate::{request, Editor};
use pegax_geom::Affine;
use pegax_model::Entity;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Etiketin gösterdiği.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Shows {
    Area,
    /// kaçıncı kenarın boyu
    Length(usize),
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
    /// alan etiketinin kalıbı: `{malik} · {alan} m²`; süslü ayraçta ek veri alanı ya da ölçü adı. Yoksa alan yazılır
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
}

/// Kalıptaki alanları kaynağın değerleriyle doldurur; bulunmayan alan boş kalır.
pub(crate) fn fill(form: &str, source: &Entity, t: &Track, digits: usize) -> String {
    let mut out = String::new();
    let mut rest = form;
    while let Some((before, after)) = rest.split_once('{') {
        let Some((name, tail)) = after.split_once('}') else { break };
        out.push_str(before);
        let key = crate::fold(name.trim());
        match (source.data.iter().find(|d| crate::fold(&d.0) == key), &key[..]) {
            (Some(d), _) => out.push_str(&d.1),
            (_, "alan" | "area") => out.push_str(&format!("{:.*}", digits, t.area().abs())),
            (_, "cevre" | "uzunluk" | "perimeter" | "length") => out.push_str(&format!("{:.*}", digits, t.length())),
            (_, "katman" | "layer") => out.push_str(source.layer.as_deref().unwrap_or("0")),
            _ => {}
        }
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
fn derive(like: &Entity, l: &Link, source: &Entity) -> Option<Entity> {
    let t = track(source)?;
    let mut out = vec![];
    request::labels(&t, l.shows == Shows::Area, like.f[3], l.digits, &mut out);
    let k = if let Shows::Length(k) = l.shows { k } else { 0 };
    let auto = (k < out.len()).then(|| out.swap_remove(k))?;
    let mut e = like.clone();
    (e.f, e.i, e.s) = (auto.f, auto.i, auto.s);
    if let (Some(form), Shows::Area) = (&l.form, l.shows) {
        e.s = vec![Some(fill(form, source, &t, l.digits))];
    }
    if let Some(p) = l.at {
        (e.f[0], e.f[1], e.f[7], e.f[8]) = (p[0], p[1], p[0], p[1]);
        e.f[4] = like.f[4];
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
        derive(&self.entity(label).ok()?, l, &self.entity(l.source).ok()?)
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
                        let l = Link { source: first + *s as u32, at, ..l.clone() };
                        out.given.extend(derive(&added[*k], &l, &added[*s]).map(|e| (*k, l, e)));
                    }
                }
                return Some(out);
            }
            _ => (&[][..], None),
        };
        let heir: BTreeMap<u32, usize> = heirs.iter().copied().collect();
        for (label, l) in self.links() {
            let source = heir.get(&l.source).copied();
            if gone.contains_key(&label) {
                // etiketin kendisi değişti: yeri artık elle verilmiştir
                let Some(k) = heir.get(&label) else { continue };
                let (old, new) = (self.entity(label).ok()?, &added[*k]);
                if old.s != new.s {
                    return None;
                }
                let moved = place(&old) != place(new);
                let at = if source.is_some() && l.at.is_none() || !moved { l.at } else { Some(place(new)) };
                let l = Link { source: source.map_or(l.source, |s| first + s as u32), at, ..l.clone() };
                // dönüşen etiket de kaynaktan üretilir: döndürülen yazının okunur yönü değişebilir
                let e = match source {
                    Some(s) => derive(new, &l, &added[s]),
                    None => derive(new, &l, &self.entity(l.source).ok()?),
                };
                out.given.extend(e.map(|e| (*k, l, e)));
            } else if gone.contains_key(&l.source) {
                let e = self.entity(label).ok()?;
                let next = source.and_then(|s| {
                    let old = self.entity(l.source).ok()?;
                    let shows = match l.shows {
                        Shows::Length(k) => Shows::Length(same_edge(&old, &added[s], k)?),
                        Shows::Area => Shows::Area,
                    };
                    let at = l.at.map(|p| turn.map_or(p, |t| [t.x(p[0], p[1]), t.y(p[0], p[1])]));
                    let l = Link { source: first + s as u32, shows, at, ..l.clone() };
                    derive(&e, &l, &added[s]).map(|e| (e, Some(l), label))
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

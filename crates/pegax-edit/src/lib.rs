//! Açık çizimi düzenleme.
//!
//! Nesne tablosu yalnız büyür: değişen nesnenin yeni hali sona eklenir, eskisi silindi işaretlenir. Geri alma işaretleri çevirir;
//! hiçbir nesnenin sırası değişmez. Ekran da böyle güncellenir: açılışta yüklenen tamponda silinenlerin parçaları gizlenir,
//! yalnız eklenenler yeniden üretilir ([`Editor::additions`]).

mod history;
mod link;
mod ops;
pub mod prims;
mod request;
mod shown;
mod track;
mod transform;

pub use history::{Done, Entry};
use link::Bind;
pub use link::{Link, Shows};
pub use ops::to_track;
pub use request::{centroid, circle3, move_vertices, path, set_z, text, Request, Shape};
pub use track::Track;
pub use transform::{flatten, transform};

use pegax_geom::math::{cos, sin};
use pegax_geom::Affine;
use pegax_model::{Document, Drawing, Entity, Kind, Layer, LineType, LineTypeElement, LineTypeRecord, NameId};
use prims::{dist, Box4, El, Prim, P2, P3};
use serde::{Deserialize, Serialize};
pub use shown::Hidden;
use shown::Shown;
use std::collections::{BTreeSet, HashMap, HashSet};

/// Neden yapılamadı; arayüz çevirir.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Fault {
    /// seçili nesne yok ya da silinmiş
    Nothing,
    /// bu tür böyle değiştirilemez
    Unsupported,
    NoIntersection,
    Parallel,
    /// yarıçap ya da öteleme sığmıyor
    TooLarge,
    NotTouching,
    /// geçersiz sayı
    Invalid,
    /// nesne kilitli katmanda
    Locked,
    /// yazısı başka nesneden türetilir; elle değişmesi için bağ koparılmalı
    Derived,
    /// bu adda katman var
    Taken,
}

/// Bir komutun değiştirdikleri.
#[derive(Clone, Debug)]
struct Step {
    id: u64,
    removed: Vec<u32>,
    added: Vec<u32>,
    layers: Vec<(usize, Layer, Layer)>,
    /// katman başına nesne sayısının değişimi
    counts: Vec<i32>,
    done: Done,
}

/// Katmanın değişen özellikleri; boş alan olduğu gibi kalır.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LayerStyle {
    /// ARGB
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<i32>,
    /// 1/100 mm; −3 varsayılan
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lineweight: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linetype: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked: Option<bool>,
}

/// DXF ve DWG'nin tanıdığı kalınlıklar, 1/100 mm.
pub const LINEWEIGHTS: [i32; 24] = [0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];

/// Çizimde bulunmasa da verilebilen çizgi tipleri: ad ve parçalar (+ çizgi, − boşluk, 0 nokta), kâğıt mm'si; ISO oranlarında.
pub const LINETYPES: [(&str, &[f64]); 5] = [
    ("DASHED", &[12.0, -3.0]),
    ("HIDDEN", &[6.0, -3.0]),
    ("CENTER", &[24.0, -3.0, 6.0, -3.0]),
    ("DASHDOT", &[12.0, -3.0, 0.0, -3.0]),
    ("DOT", &[0.0, -3.0]),
];

/// Belgenin açıldığı halinden farkı: projeye ve kurtarma kopyasına yazılır.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Changes {
    /// açılan çizimin silinen nesneleri ([`Document::entities`] sırası)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added: Vec<Entity>,
    /// eklenen ya da değişen katmanlar: ad, renk (ARGB)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<(String, i32)>,
    /// katmanların değişen kalınlığı, çizgi tipi ve kilidi
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub styles: Vec<(String, LayerStyle)>,
    /// adı değişen katmanlar: dosyadaki, şimdiki
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub renamed: Vec<(String, String)>,
    /// bağlı etiketler: `added` içindeki sırası; bağın kaynağı, dosyadaki nesnelerden sonra `added` sırasıyla sayılır
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<(u32, Link)>,
}
impl Changes {
    pub fn is_empty(&self) -> bool {
        self.removed.is_empty() && self.added.is_empty() && self.layers.is_empty() && self.styles.is_empty() && self.renamed.is_empty()
    }
}

pub struct Editor {
    doc: Document,
    /// açılan çizimin nesne sayısı ve katmanları
    base: u32,
    base_layers: Vec<Layer>,
    steps: Vec<Step>,
    /// uygulanmış adım sayısı
    at: usize,
    next: u64,
    shown: Shown,
    /// ekrana yüklenen tamponla şimdiki hali ayrı olan nesneler
    differ: BTreeSet<u32>,
    /// ekran tamponu baştan üretilmeli (katman rengi değişti, fark çok büyüdü)
    stale: bool,
    boxes: Vec<Box4>,
    /// katman başına nesne (bloklar içeriğiyle)
    counts: Vec<i32>,
    /// projeden gelen fark uygulandı: ilk adım geri alınamaz
    restored: bool,
    /// geçici olarak gösterilmeyenler (yalıt, gizle): çizilmez, seçilmez, yakalanmaz; dosyaya ve projeye yazılmaz
    veil: HashSet<u32>,
    /// bağlı etiketler; silinenlerinki de durur (geri alınabilir)
    links: HashMap<u32, Link>,
    /// son işlemde bağı kopan etiket
    broken: usize,
}

/// Bu kadar nesne değişince ekran tamponu baştan kurulur.
const REBUILD: usize = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SnapKind {
    End,
    Mid,
    Center,
    Node,
    Quadrant,
    Intersection,
    Perpendicular,
    Nearest,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Snap {
    pub kind: SnapKind,
    pub x: f64,
    pub y: f64,
    /// yakalanan nesnenin o yerdeki kotu; kotsuzda 0
    pub z: f64,
}

fn finite(v: &[f64]) -> Result<(), Fault> {
    if v.iter().all(|v| v.is_finite() && v.abs() < 1e12) {
        Ok(())
    } else {
        Err(Fault::Invalid)
    }
}

impl Editor {
    /// Çizimi devralır; ekran verisini de üretir ([`Drawing::tin`] çağıranındır).
    pub fn new(mut doc: Document) -> (Editor, Drawing) {
        doc.ensure_layer0();
        let drawing = shown::draw(&doc, &HashSet::new());
        // tabloda olmayan katmanlar da belgeye girer: çizim ve belge katmanları aynı sırada olsun
        for l in &drawing.layers[doc.layers.len().min(drawing.layers.len())..] {
            doc.add_layer(&l.name, l.color as u32);
        }
        let base_layers = doc.layers.clone();
        let e = Editor {
            base: doc.entities.len() as u32,
            base_layers,
            steps: vec![],
            at: 0,
            next: 1,
            shown: Shown::new(&doc, &drawing, &HashSet::new()),
            differ: BTreeSet::new(),
            stale: false,
            boxes: vec![],
            counts: drawing.layers.iter().map(|l| l.count as i32).collect(),
            restored: false,
            veil: HashSet::new(),
            links: HashMap::new(),
            broken: 0,
            doc,
        };
        (e, drawing)
    }
    pub fn doc(&self) -> &Document {
        &self.doc
    }
    /// Şimdiki halin numarası: geri alınıp aynı hale dönülünce aynıdır. Açılıştaki hal 0.
    pub fn revision(&self) -> u64 {
        self.at.checked_sub(1).map_or(0, |i| self.steps[i].id)
    }

    // ------------------------------------------------------------ değiştirme

    fn alive(&self, id: u32) -> bool {
        (id as usize) < self.doc.entities.len() && !self.doc.entities.get(id as usize).is_hidden()
    }
    fn mark(&mut self, id: u32, deleted: bool) {
        self.doc.entities.set_deleted(id, deleted);
        self.compare(id);
    }
    /// Nesnenin ekranda olması gereken hali ile tampondaki halini karşılaştırır.
    fn compare(&mut self, id: u32) {
        let wanted = !self.doc.entities.get(id as usize).is_deleted() && !self.veil.contains(&id);
        if self.shown.has(id) != wanted {
            self.differ.insert(id);
        } else {
            self.differ.remove(&id);
        }
        self.stale |= self.differ.len() > REBUILD;
    }

    fn locked(&self, id: u32) -> bool {
        let name = self.doc.entities.get(id as usize).layer();
        let Some(name) = self.doc.name(name).filter(|_| self.doc.layers.iter().any(|l| l.locked)) else { return false };
        self.doc.layers.iter().any(|l| l.locked && l.name.to_uppercase() == name.to_uppercase())
    }
    /// Kilitli katmandakileri çıkarır; sayılarını verir.
    pub(crate) fn unlocked(&self, ids: &mut Vec<u32>) -> Result<usize, Fault> {
        let n = ids.len();
        ids.retain(|i| !self.alive(*i) || !self.locked(*i));
        if ids.is_empty() && n > 0 {
            return Err(Fault::Locked);
        }
        Ok(n - ids.len())
    }

    /// Tek adımda siler ve ekler; eklenenlerin sıralarını verir.
    pub fn commit(&mut self, removed: Vec<u32>, added: &[Entity]) -> Result<Vec<u32>, Fault> {
        self.commit_on(removed, added, &[])
    }
    /// [`commit`](Self::commit); çizimde olmayan katmanlar `layers`'taki renkle (ARGB) açılır, ötekiler beyaz.
    pub fn commit_on(&mut self, removed: Vec<u32>, added: &[Entity], layers: &[(&str, u32)]) -> Result<Vec<u32>, Fault> {
        self.commit_bound(removed, added, layers, Bind::Break)
    }
    /// Kaynağı değişen etiketler aynı adımda yeniden üretilir. Dönen kimlikler `added`'ınkilerdir.
    fn commit_bound(&mut self, mut removed: Vec<u32>, added: &[Entity], layers: &[(&str, u32)], bind: Bind) -> Result<Vec<u32>, Fault> {
        if removed.is_empty() && added.is_empty() {
            return Err(Fault::Nothing);
        }
        if removed.iter().any(|i| self.locked(*i)) {
            return Err(Fault::Locked);
        }
        let first = self.doc.entities.len() as u32;
        for e in added {
            if e.f.iter().any(|v| v.is_infinite()) {
                return Err(Fault::Invalid);
            }
        }
        let mut follow = self.follow(&removed, added, first, bind).ok_or(Fault::Derived)?;
        for (name, color) in layers {
            self.doc.add_layer(name, *color);
        }
        let mut list: Vec<Entity> = added.to_vec();
        for (k, l, e) in follow.given {
            list[k] = e;
            self.links.insert(first + k as u32, l);
        }
        for (e, l) in follow.added {
            if let Some(l) = l {
                self.links.insert(first + list.len() as u32, l);
            }
            list.push(e);
        }
        removed.append(&mut follow.removed);
        self.broken = follow.broken;
        for e in &list {
            let id = self.doc.push(e);
            if let Some(l) = &e.layer {
                self.doc.add_layer(l, 0xFFFF_FFFF);
            }
            self.mark(id, false);
        }
        removed.iter().for_each(|i| self.mark(*i, true));
        let mine = first + added.len() as u32;
        let added: Vec<u32> = (first..self.doc.entities.len() as u32).collect();
        let mut counts = vec![0; self.doc.layers.len()];
        let mut tally = |ids: &mut dyn Iterator<Item = u32>, sign: i32| {
            let d = shown::deleted(&self.doc, ids.map(|i| i as usize));
            counts.iter_mut().zip(&d.layers).for_each(|(n, l)| *n += sign * l.count as i32);
        };
        tally(&mut removed.iter().copied(), -1);
        tally(&mut added.iter().copied(), 1);
        self.count(&counts, 1);
        self.push_step(removed, added, vec![]);
        self.steps[self.at - 1].counts = counts;
        Ok((first..mine).collect())
    }
    fn count(&mut self, delta: &[i32], sign: i32) {
        self.counts.resize(self.doc.layers.len(), 0);
        self.counts.iter_mut().zip(delta).for_each(|(n, d)| *n += sign * d);
    }
    fn push_step(&mut self, removed: Vec<u32>, added: Vec<u32>, layers: Vec<(usize, Layer, Layer)>) {
        self.steps.truncate(self.at);
        self.steps.push(Step { id: self.next, removed, added, layers, counts: vec![], done: Done::default() });
        self.next += 1;
        self.at += 1;
    }
    pub fn undo(&mut self) -> bool {
        let Some(i) = self.at.checked_sub(1).filter(|i| *i > 0 || !self.restored) else { return false };
        self.at = i;
        self.replay(i, true);
        true
    }
    pub fn redo(&mut self) -> bool {
        if self.at == self.steps.len() {
            return false;
        }
        self.at += 1;
        self.replay(self.at - 1, false);
        true
    }
    fn replay(&mut self, i: usize, back: bool) {
        let s = self.steps[i].clone();
        self.count(&s.counts, if back { -1 } else { 1 });
        s.added.iter().for_each(|id| self.mark(*id, back));
        s.removed.iter().for_each(|id| self.mark(*id, !back));
        // birleştirilmiş adımda aynı katman birkaç kez değişmiş olabilir
        let layers: Vec<_> = if back { s.layers.into_iter().rev().collect() } else { s.layers };
        for (k, old, new) in layers {
            self.stale |= looks(&old) != looks(&new);
            let (from, to) = if back { (new, old) } else { (old, new) };
            if from.name != to.name {
                self.doc.rename_layer(&from.name, &to.name);
            }
            self.doc.layers[k] = to;
        }
    }

    /// Katmana verilebilecek çizgi tipleri: çizimdekiler ve [`LINETYPES`].
    pub fn linetypes(&self) -> Vec<String> {
        let mut out: Vec<String> = vec!["Continuous".into()];
        let own = self.doc.line_types().iter().map(|l| l.name.as_str());
        for n in own.chain(LINETYPES.iter().map(|l| l.0)) {
            if !out.iter().any(|o| o.to_uppercase() == n.to_uppercase()) {
                out.push(n.to_owned());
            }
        }
        out
    }
    /// Çizgi tipinin tanımı çizimde yoksa bilinenlerden eklenir.
    fn define(&mut self, name: &str) -> Result<(), Fault> {
        let upper = name.to_uppercase();
        if upper == "CONTINUOUS" || self.doc.line_type_id(&upper).is_some() {
            return Ok(());
        }
        let (n, dashes) = LINETYPES.iter().find(|l| l.0 == upper).ok_or(Fault::Invalid)?;
        let total = dashes.iter().map(|d| d.abs()).sum();
        let part = |len: &f64| LineTypeElement { len: *len, flags: 0, scale: 1.0, rot: 0.0, dx: 0.0, dy: 0.0, text: None };
        self.doc.set_line_type(LineType { name: upper, total, elements: dashes.iter().map(part).collect() });
        self.doc.line_type_records.push(LineTypeRecord { name: (*n).into(), description: String::new(), total, dashes: dashes.to_vec() });
        Ok(())
    }

    /// Katman ekler ya da özelliklerini değiştirir.
    pub fn set_layer(&mut self, name: &str, style: &LayerStyle) -> Result<(), Fault> {
        let name = name.trim();
        if name.is_empty() || name.chars().any(|c| c.is_control() || "<>/\\\":;?*|=`".contains(c)) {
            return Err(Fault::Invalid);
        }
        if style.lineweight.is_some_and(|w| w != -3 && !LINEWEIGHTS.contains(&w)) {
            return Err(Fault::Invalid);
        }
        if let Some(l) = &style.linetype {
            self.define(l)?;
        }
        let n = self.doc.layers.len();
        self.doc.add_layer(name, 0xFFFF_FFFF);
        let fresh = self.doc.layers.len() > n;
        let k = self.doc.layers.iter().position(|l| l.name.to_uppercase() == name.to_uppercase()).ok_or(Fault::Invalid)?;
        let old = self.doc.layers[k].clone();
        let mut new = old.clone();
        if let Some(c) = style.color {
            let argb = c | 0xFF00_0000u32 as i32;
            (new.color, new.saved.color) = (argb, argb);
        }
        if let Some(w) = style.lineweight {
            (new.lineweight, new.saved.lineweight) = (w, w);
        }
        if style.linetype.is_some() {
            new.linetype.clone_from(&style.linetype);
        }
        new.locked = style.locked.unwrap_or(old.locked);
        if fresh {
            // geri alınınca katman boş kalır; adım, kaydedilmemiş değişikliği gösterir
            self.doc.layers[k] = new;
            self.push_step(vec![], vec![], vec![]);
            return Ok(());
        }
        if new == old {
            return Ok(());
        }
        self.doc.layers[k] = new.clone();
        self.stale |= looks(&old) != looks(&new);
        self.push_step(vec![], vec![], vec![(k, old, new)]);
        Ok(())
    }
    /// Katmanın adını değiştirir; nesneleri ve ayarları kalır.
    pub fn rename_layer(&mut self, old: &str, new: &str) -> Result<(), Fault> {
        let new = new.trim();
        if new.is_empty() || new.chars().any(|c| c.is_control() || "<>/\\\":;?*|=`".contains(c)) {
            return Err(Fault::Invalid);
        }
        let k = self.doc.layers.iter().position(|l| l.name == old && old != "0").ok_or(Fault::Invalid)?;
        let before = self.doc.layers[k].clone();
        if new == old {
            return Ok(());
        }
        if !self.doc.rename_layer(old, new) {
            return Err(Fault::Taken);
        }
        let after = self.doc.layers[k].clone();
        self.push_step(vec![], vec![], vec![(k, before, after)]);
        Ok(())
    }

    pub fn entity(&self, id: u32) -> Result<Entity, Fault> {
        if !self.alive(id) {
            return Err(Fault::Nothing);
        }
        Ok(Entity::of(&self.doc, &self.doc.entities.get(id as usize)))
    }
    /// Seçimi tamamlar: öznitelik bloğuyla, blok öznitelikleriyle birlikte değişir. Sıralı, yinelenmeyen, yaşayan.
    fn group(&self, ids: &[u32]) -> Vec<u32> {
        let t = &self.doc.entities;
        let tagged = |i: u32| (i as usize) < t.len() && t.get(i as usize).tag().is_some();
        let mut out = BTreeSet::new();
        for &id in ids.iter().filter(|i| self.alive(**i)) {
            let mut head = id;
            while head > 0 && tagged(head) {
                head -= 1;
            }
            if t.get(head as usize).kind() != Kind::Insert || !self.alive(head) {
                out.insert(id);
                continue;
            }
            out.insert(head);
            out.extend((head + 1..).take_while(|i| tagged(*i)).filter(|i| self.alive(*i)));
        }
        out.into_iter().collect()
    }

    /// Dönüştürür; `copy` ise asılları kalır. Dönüştürülemeyen nesne atlanır, sayısı ikinci değerdir.
    pub fn transform(&mut self, ids: &[u32], t: &Affine, copy: bool) -> Result<(Vec<u32>, usize), Fault> {
        finite(&[t.a, t.b, t.c, t.d, t.e, t.f])?;
        let mut ids = self.group(ids);
        let locked = if copy { 0 } else { self.unlocked(&mut ids)? };
        let (mut done, mut out) = (vec![], vec![]);
        for id in &ids {
            let mut e = self.entity(*id)?;
            if e.kind == Kind::Dimension {
                e = ops::dimension_as_insert(&self.doc, &e).unwrap_or(e);
            }
            if transform(&mut e, t) {
                done.push(*id);
                out.push(e);
            }
        }
        if done.is_empty() {
            return Err(if ids.is_empty() { Fault::Nothing } else { Fault::Unsupported });
        }
        let skipped = locked + ids.len() - done.len();
        let pairs = pairs(&done);
        let made = if copy {
            self.commit_bound(vec![], &out, &[], Bind::Copy(&pairs))?
        } else {
            self.commit_bound(done, &out, &[], Bind::Follow { heirs: &pairs, turn: Some(t) })?
        };
        Ok((made, skipped))
    }

    /// Her nesneyi `f` ile değiştirir; `None` dönen olduğu gibi kalır.
    pub fn edit(&mut self, ids: &[u32], mut f: impl FnMut(&mut Entity) -> bool) -> Result<Vec<u32>, Fault> {
        let (mut old, mut new) = (vec![], vec![]);
        for id in ids.iter().copied().collect::<BTreeSet<_>>() {
            let mut e = self.entity(id)?;
            if f(&mut e) {
                old.push(id);
                new.push(e);
            }
        }
        if old.is_empty() {
            return Err(if ids.is_empty() { Fault::Nothing } else { Fault::Unsupported });
        }
        self.replace(old, &new)
    }
    /// Sırayla yerine geçen nesneler: bağlı etiketler yenisini izler. `new` daha uzun olabilir.
    fn replace(&mut self, old: Vec<u32>, new: &[Entity]) -> Result<Vec<u32>, Fault> {
        let heirs = pairs(&old[..old.len().min(new.len())]);
        self.commit_bound(old, new, &[], Bind::Follow { heirs: &heirs, turn: None })
    }

    // ------------------------------------------------------------ seçme

    /// Eksik kutuları hesaplar: ilk kullanımda bütün çizim, sonra yalnız eklenenler.
    fn ensure_boxes(&mut self) {
        let (from, n) = (self.boxes.len(), self.doc.entities.len());
        let doc = &self.doc;
        let of = |i: usize| {
            // silinmiş nesne geri alınabilir: kutusu gerektiğinde bulunur
            prims::bounds(&prims::of(doc, i))
        };
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
        if n - from < 5000 || threads == 1 {
            self.boxes.extend((from..n).map(of));
        } else {
            let step = (n - from).div_ceil(threads);
            let parts = std::thread::scope(|s| {
                let run = |a: usize| s.spawn(move || (a..(a + step).min(n)).map(of).collect::<Vec<_>>());
                let all: Vec<_> = (from..n).step_by(step).map(run).collect();
                all.into_iter().map(|h| h.join().expect("kutu hesabı")).collect::<Vec<_>>()
            });
            parts.into_iter().for_each(|p| self.boxes.extend(p));
        }
    }
    /// Katman sırası; [`Document::layers`].
    fn layer_index(&self) -> impl Fn(NameId) -> usize + '_ {
        let index: std::collections::HashMap<String, usize> =
            self.doc.layers.iter().enumerate().map(|(i, l)| (l.name.to_uppercase(), i)).collect();
        let of: Vec<usize> = self.doc.names().iter().map(|n| index.get(&n.to_uppercase()).copied().unwrap_or(0)).collect();
        let zero = index.get("0").copied().unwrap_or(0);
        move |n| of.get(n.0 as usize).copied().unwrap_or(zero)
    }
    /// Kutusu `b`'ye değen, görünen nesneler.
    fn near(&mut self, b: &Box4, visible: &[bool]) -> Vec<u32> {
        self.ensure_boxes();
        let t = &self.doc.entities;
        let layer = self.layer_index();
        // görünür parçası olmayan nesnenin kutusu terstir
        let hit = |q: &Box4| q[0] <= q[2] && q[0] <= b[2] && q[2] >= b[0] && q[1] <= b[3] && q[3] >= b[1];
        let ids = self.boxes.iter().enumerate().filter(|(_, q)| hit(q)).map(|(i, _)| i);
        let on = |i: &usize| {
            let e = t.get(*i);
            !e.is_hidden() && !e.is_paper() && !self.veil.contains(&(*i as u32)) && visible.get(layer(e.layer())).copied().unwrap_or(true)
        };
        ids.filter(on).map(|i| i as u32).collect()
    }

    /// Görünen katmanlardaki nesneler, çizim sırasında.
    pub fn on_layers(&self, visible: &[bool]) -> Vec<u32> {
        let layer = self.layer_index();
        let on = |i: &usize| {
            let e = self.doc.entities.get(*i);
            !e.is_hidden() && !e.is_paper() && !self.veil.contains(&(*i as u32)) && visible.get(layer(e.layer())).copied().unwrap_or(true)
        };
        (0..self.doc.entities.len()).filter(on).map(|i| i as u32).collect()
    }

    /// `max` içindeki en yakın nesne; eşitlikte sonra çizilen.
    pub fn pick(&mut self, p: P2, max: f64, visible: &[bool]) -> Option<u32> {
        let mut best: Option<(f64, u32)> = None;
        for id in self.near(&[p[0] - max, p[1] - max, p[0] + max, p[1] + max], visible) {
            let list = prims::of(&self.doc, id as usize);
            let d = list.iter().map(|q| match q {
                Prim::Curve { el, .. } => dist(p, el.at(el.nearest(p))),
                Prim::Node { p: q, insert: false } => dist(p, [q[0], q[1]]),
                Prim::Node { .. } => f64::INFINITY,
                // alanın içi, yakındaki çizgiden sonra gelir
                Prim::Area(a) if prims::inside(a, p) => max * 0.95,
                Prim::Area(_) => f64::INFINITY,
            });
            let d = d.fold(f64::INFINITY, f64::min);
            if d <= max && best.is_none_or(|b| d <= b.0) {
                best = Some((d, id));
            }
        }
        best.map(|b| b.1)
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
        let mut ids = self.near(&out, visible);
        ids.retain(|id| {
            let list: Vec<Prim> = prims::of(&self.doc, *id as usize).iter().map(|p| p.moved(&t)).collect();
            let q = prims::bounds(&list);
            let inside = q[0] >= w[0] && q[1] >= w[1] && q[2] <= w[2] && q[3] <= w[3];
            inside || crossing && ops::touches(&list, &w)
        });
        ids
    }

    /// Pencere içindeki nesneler; `crossing` ise değenler de.
    pub fn window(&mut self, a: P2, b: P2, crossing: bool, visible: &[bool]) -> Vec<u32> {
        let w = [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])];
        let mut ids = self.near(&w, visible);
        ids.retain(|id| {
            let q = self.boxes[*id as usize];
            let inside = q[0] >= w[0] && q[1] >= w[1] && q[2] <= w[2] && q[3] <= w[3];
            inside || crossing && ops::touches(&prims::of(&self.doc, *id as usize), &w)
        });
        ids
    }

    /// Yakalama noktası. `from`: çizilen hattın önceki noktası (dik için). `skip`: taşınan nesneler.
    pub fn snap(&mut self, p: P2, max: f64, from: Option<P2>, visible: &[bool]) -> Option<Snap> {
        self.snap_to(p, max, from, visible, None)
    }
    /// [`snap`](Self::snap); `only` verilirse yalnız o tür, nesnenin herhangi bir yerine gelince de:
    /// dairenin üstünde merkezi, doğrunun üstünde ortası yakalanır.
    pub fn snap_to(&mut self, p: P2, max: f64, from: Option<P2>, visible: &[bool], only: Option<SnapKind>) -> Option<Snap> {
        const PRIMS: usize = 400;
        let ids = self.near(&[p[0] - max, p[1] - max, p[0] + max, p[1] + max], visible);
        let mut near: Vec<El> = vec![];
        let mut found: Vec<(f64, u8, Snap)> = vec![];
        let mut add = |kind, q: P3, rank, over: bool| {
            let d = dist(p, [q[0], q[1]]);
            if (d <= max || (over && only.is_some())) && only.is_none_or(|o| o == kind) {
                found.push((d, rank, Snap { kind, x: q[0], y: q[1], z: q[2] }));
            }
        };
        for id in ids {
            for q in prims::of(&self.doc, id as usize) {
                let (el, ends, z) = match q {
                    Prim::Curve { el, ends, z } => (el, ends, z),
                    Prim::Node { p, .. } => {
                        add(SnapKind::Node, p, 0, false);
                        continue;
                    }
                    Prim::Area(_) => continue,
                };
                let t = el.nearest(p);
                let over = dist(p, el.at(t)) <= max;
                if let El::Arc(a) = el {
                    add(SnapKind::Center, [a.c[0], a.c[1], z[0]], 1, over);
                }
                if !over {
                    continue;
                }
                let at = |t: f64| {
                    let q = el.at(t);
                    [q[0], q[1], z[0] + (z[1] - z[0]) * t]
                };
                for (end, t) in ends.into_iter().zip([0.0, 1.0]) {
                    if end {
                        add(SnapKind::End, at(t), 0, true);
                    }
                }
                if ends == [true; 2] {
                    add(SnapKind::Mid, at(0.5), 1, true);
                }
                if let El::Arc(a) = el {
                    for q in 0..4 {
                        let t = a.param(q as f64 * std::f64::consts::FRAC_PI_2);
                        if t <= 1.0 {
                            add(SnapKind::Quadrant, at(t), 1, true);
                        }
                    }
                }
                if let Some(o) = from {
                    // önceki noktadan inen dikin ayağı
                    let t = match el {
                        El::Seg(a, b) => {
                            let d = [b[0] - a[0], b[1] - a[1]];
                            ((o[0] - a[0]) * d[0] + (o[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1])
                        }
                        El::Arc(a) => a.param_of(o),
                    };
                    if (0.0..=1.0).contains(&t) {
                        add(SnapKind::Perpendicular, at(t), 1, true);
                    }
                }
                add(SnapKind::Nearest, at(t), 3, true);
                if near.len() < PRIMS {
                    for o in &near {
                        for (s, t) in el.meets(o) {
                            if (-1e-9..=1.0 + 1e-9).contains(&s) && (-1e-9..=1.0 + 1e-9).contains(&t) {
                                add(SnapKind::Intersection, at(s), 0, false);
                            }
                        }
                    }
                    near.push(el);
                }
            }
        }
        // türün sırası önce: köşe varken orta ya da en yakın önerilmez
        found.into_iter().min_by(|a, b| (a.1, a.0).partial_cmp(&(b.1, b.0)).unwrap()).map(|f| f.2)
    }

    /// Budama ve uzatmada sınır olabilecek, görünen öteki nesneler.
    fn others(&mut self, id: u32, b: &Box4, visible: &[bool]) -> Vec<Prim> {
        let ids = self.near(b, visible);
        ids.into_iter().filter(|i| *i != id).flat_map(|i| prims::of(&self.doc, i as usize)).collect()
    }

    // ------------------------------------------------------------ ekran

    /// Açılışta yüklenen tamponda artık görünmeyecek aralıklar.
    pub fn hidden(&self) -> Hidden {
        self.shown.hidden(self.differ.iter().copied().filter(|i| self.shown.has(*i)))
    }
    /// Tamponda olmayan, yaşayan nesneler.
    pub fn additions(&self) -> Drawing {
        let ids = self.differ.iter().filter(|i| !self.shown.has(**i)).map(|i| *i as usize);
        shown::some(&self.doc, ids, self.shown.origin)
    }

    /// Kutunun içindeki çizim, çok yakın bakış için: f32 başlangıcı kutunun ortasındadır ve uzun çizgiler kutuya kırpılır.
    /// `limit`'ten çok nesne varsa yok.
    pub fn detail(&mut self, q: Box4, limit: usize) -> Option<Drawing> {
        let ids = self.near(&q, &[]);
        (ids.len() <= limit).then(|| shown::part(&self.doc, ids.into_iter().map(|i| i as usize), q))
    }
    /// Yalnız bu nesneler: seçim ve üzerine gelme vurgusu.
    pub fn glow(&self, ids: &[u32]) -> Drawing {
        let ids = ids.iter().filter(|i| self.alive(**i)).map(|i| *i as usize);
        shown::some(&self.doc, ids, [0.0; 2])
    }

    // ------------------------------------------------------------ geçici görünürlük

    /// Yalnız `ids`'i gösterir (`only`) ya da onları gizler; öncekine eklenir. Geri alma adımı değildir.
    pub fn veil(&mut self, ids: &[u32], only: bool) {
        let ids: HashSet<u32> = self.group(ids).into_iter().collect();
        let all = 0..self.doc.entities.len() as u32;
        self.veil.extend(all.filter(|i| ids.contains(i) != only));
        self.compare_all();
    }
    /// Geçici olarak gizlenenleri geri getirir.
    pub fn unveil(&mut self) {
        self.veil.clear();
        self.compare_all();
    }
    pub fn is_veiled(&self) -> bool {
        !self.veil.is_empty()
    }
    fn compare_all(&mut self) {
        (0..self.doc.entities.len() as u32).for_each(|i| self.compare(i));
    }

    // ------------------------------------------------------------ çizim sırası

    /// Nesnelerin düzeyini değiştirir. `front`: hepsinin üstüne ya da altına; `of` verilirse yalnız onun üstüne ya da altına.
    pub fn arrange(&mut self, ids: &[u32], front: bool, of: Option<u32>) -> Result<Vec<u32>, Fault> {
        let ids: BTreeSet<u32> = self.group(ids).into_iter().collect();
        let level = match of {
            Some(o) if !self.alive(o) || ids.contains(&o) => return Err(Fault::Nothing),
            Some(o) => self.doc.entities.get(o as usize).order() + if front { 1 } else { -1 },
            None => {
                let others = (0..self.doc.entities.len() as u32).filter(|i| self.alive(*i) && !ids.contains(i));
                let levels = others.map(|i| self.doc.entities.get(i as usize).order());
                if front {
                    levels.max().map_or(0, |l| l + 1)
                } else {
                    levels.min().map_or(0, |l| l - 1)
                }
            }
        };
        let ids: Vec<u32> = ids.into_iter().filter(|i| self.doc.entities.get(*i as usize).order() != level).collect();
        self.edit(&ids, |e| {
            e.order = level;
            true
        })
    }
    /// Çizim sırası değiştirilmişse, nesneleri o sırada duran belge: öteki programlar sonraki kaydı üstte çizer.
    pub fn ordered(&self) -> Option<Document> {
        let t = &self.doc.entities;
        if t.is_flat() {
            return None;
        }
        // öznitelik, bloğunun hemen ardında kalır
        let mut level = 0;
        let mut list: Vec<(i32, usize)> = vec![];
        for (i, e) in t.iter().enumerate() {
            if e.tag().is_none() {
                level = e.order();
            }
            if !e.is_deleted() {
                list.push((level, i));
            }
        }
        list.sort_by_key(|v| v.0);
        let mut out = self.doc.clone();
        out.entities = Default::default();
        for (_, i) in list {
            out.push(&Entity::of(&self.doc, &t.get(i)));
        }
        Some(out)
    }
    pub fn is_stale(&self) -> bool {
        self.stale
    }
    /// Ekran tamponunu baştan üretir.
    pub fn redraw(&mut self) -> Drawing {
        let d = shown::draw(&self.doc, &self.veil);
        self.shown = Shown::new(&self.doc, &d, &self.veil);
        self.differ.clear();
        self.stale = false;
        d
    }
    /// Katman başına nesne sayısı.
    pub fn counts(&self) -> Vec<u32> {
        let mut n: Vec<u32> = self.counts.iter().map(|n| *n as u32).collect();
        n.resize(self.doc.layers.len(), 0);
        n
    }

    // ------------------------------------------------------------ kayıt

    pub fn changes(&self) -> Changes {
        let t = &self.doc.entities;
        let deleted = |i: &u32| t.get(*i as usize).is_deleted();
        let same = |i: usize, l: &Layer| self.base_layers.get(i).is_some_and(|b| b.color == l.color);
        let style = |i: usize, l: &Layer| {
            let b = self.base_layers.get(i);
            let base = b.map_or((-3, None, false), |b| (b.saved.lineweight, b.linetype.clone(), b.locked));
            let s = LayerStyle {
                color: None,
                lineweight: Some(l.saved.lineweight).filter(|w| *w != base.0),
                linetype: l.linetype.clone().filter(|t| Some(t) != base.1.as_ref()),
                locked: Some(l.locked).filter(|k| *k != base.2),
            };
            (s != LayerStyle::default()).then(|| (l.name.clone(), s))
        };
        let added: Vec<u32> = (self.base..t.len() as u32).filter(|i| !deleted(i)).collect();
        // kaydedilince eklenenler baştan numaralanır
        let place = |i: u32| if i < self.base { Some(i) } else { added.binary_search(&i).ok().map(|k| self.base + k as u32) };
        let links =
            self.links().into_iter().filter_map(|(id, l)| Some((place(id)? - self.base, Link { source: place(l.source)?, ..l.clone() })));
        let renamed = self.base_layers.iter().zip(&self.doc.layers).filter(|(b, l)| b.name != l.name);
        Changes {
            links: links.collect(),
            renamed: renamed.map(|(b, l)| (b.name.clone(), l.name.clone())).collect(),
            removed: if self.steps.is_empty() { vec![] } else { (0..self.base).filter(deleted).collect() },
            added: added.iter().map(|i| Entity::of(&self.doc, &t.get(*i as usize))).collect(),
            layers: self.doc.layers.iter().enumerate().filter(|(i, l)| !same(*i, l)).map(|(_, l)| (l.name.clone(), l.color)).collect(),
            styles: self.doc.layers.iter().enumerate().filter_map(|(i, l)| style(i, l)).collect(),
        }
    }
    /// Kaydedilmiş farkı uygular; geri alınamaz. `same`: çizim, fark kaydedildiğindekiyle aynı dosya. Değilse nesne sıraları
    /// kaymış olabilir: silinenler uygulanmaz. Atlanan silme sayısını verir.
    pub fn restore(&mut self, c: &Changes, same: bool) -> usize {
        // iki katmanın adı yer değiştirmiş olabilir: önce hepsi boştaki adlara
        let part = |i: usize| format!("$ad{i}");
        let found: Vec<bool> = c.renamed.iter().enumerate().map(|(i, (old, _))| self.doc.rename_layer(old, &part(i))).collect();
        for (i, (old, new)) in c.renamed.iter().enumerate().filter(|r| found[r.0]) {
            if !self.doc.rename_layer(&part(i), new) {
                self.doc.rename_layer(&part(i), old);
            }
        }
        for (name, color) in &c.layers {
            // geçersiz ad yalnız elle bozulmuş dosyada olur
            let _ = self.set_layer(name, &LayerStyle { color: Some(*color), ..Default::default() });
        }
        // kilit sonda: aynı farktaki silme kilitlenmeden önce yapılmıştır
        let removed: Vec<u32> =
            if same { c.removed.iter().copied().filter(|i| *i < self.base && self.alive(*i)).collect() } else { vec![] };
        // çizimin kendi kilidi de silmeyi durdurmaz: fark, kilit açıkken yapılmış olabilir
        let locks: Vec<bool> = self.doc.layers.iter_mut().map(|l| std::mem::take(&mut l.locked)).collect();
        let first = self.doc.entities.len() as u32;
        let _ = self.commit(removed, &c.added);
        // başka dosyada, dosyanın kendi nesnesine bağ tutmaz: etiket düz yazı kalır
        for (label, l) in &c.links {
            let source = if l.source >= first || same { l.source } else { continue };
            if first + label < self.doc.entities.len() as u32 && self.alive(source) {
                self.links.insert(first + label, l.clone());
            }
        }
        self.doc.layers.iter_mut().zip(locks).for_each(|(l, k)| l.locked = k);
        for (name, style) in &c.styles {
            let _ = self.set_layer(name, style);
        }
        let id = self.revision();
        self.steps = vec![Step { id, removed: vec![], added: vec![], layers: vec![], counts: vec![], done: Done::default() }];
        self.at = 1;
        if c.is_empty() {
            (self.steps, self.at) = (vec![], 0);
        }
        self.restored = !c.is_empty();
        if same {
            0
        } else {
            c.removed.len()
        }
    }
}

fn pairs(ids: &[u32]) -> Vec<(u32, usize)> {
    ids.iter().enumerate().map(|(k, i)| (*i, k)).collect()
}

/// Ekranı etkileyen özellikler.
fn looks(l: &Layer) -> (i32, i32, Option<&str>) {
    (l.color, l.lineweight, l.linetype.as_deref())
}

/// Yeni çizim: yalnız "0" katmanı.
pub fn blank() -> Document {
    let mut d = Document::default();
    d.ensure_layer0();
    d
}

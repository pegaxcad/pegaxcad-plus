//! Açık çizimi düzenleme.
//!
//! Nesne tablosu yalnız büyür: değişen nesnenin yeni hali sona eklenir, eskisi silindi işaretlenir. Geri alma işaretleri çevirir;
//! hiçbir nesnenin sırası değişmez. Ekran da böyle güncellenir: açılışta yüklenen tamponda silinenlerin parçaları gizlenir,
//! yalnız eklenenler yeniden üretilir ([`Editor::additions`]).

mod bond;
mod clean;
mod cloud;
mod fence;
mod grip;
mod history;
mod index;
mod link;
mod ops;
mod patterns;
pub mod prims;
mod query;
pub mod region;
mod request;
mod select;
mod sets;
mod shown;
mod smooth;
mod snap;
mod stretch;
mod trace;
mod track;
mod transform;

use bond::Flow;
pub use bond::{Bound, Series, Spec};
pub use history::{Done, Entry};
use index::Index;
use link::Bind;
pub use link::{Link, Shows};
pub use ops::to_track;
pub use patterns::{Fill, PATTERNS};
pub use request::{centroid, circle3, move_vertices, path, set_z, text, Request, Shape};
pub use smooth::Smooth;
pub use track::Track;
pub use transform::{flatten, transform};

use pegax_geom::Affine;
use pegax_model::document::FLAG_LOCKED;
use pegax_model::{Document, Drawing, Entity, Kind, Layer, LineType, LineTypeElement, LineTypeRecord, NameId};
use prims::{Box4, Prim};
pub use query::{fold, Mistake, Query, Scope};
pub use region::{Fence, FenceMode, Region};
pub use select::{Aim, Candidate, Choice};
use serde::{Deserialize, Serialize};
pub use sets::{Group, SetRow};
pub use shown::Hidden;
use shown::Shown;
pub use snap::{mass_center, usual, Height, Seek, Snap, SnapKind};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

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
    /// yol kurulmamış
    NoRoad,
    /// yolda böyle bir km yok
    OffRoad,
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
    /// grupların önceki ve sonraki hali
    groups: Option<(Vec<Group>, Vec<Group>)>,
    done: Done,
}

/// Denenen isteğin sonucu ([`Editor::attempt`]).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trial {
    /// oluşacak nesnelerin çizgileri
    pub lines: Vec<Vec<prims::P2>>,
    /// yerini bırakacak ya da silinecek nesneler
    pub removed: Vec<u32>,
    /// değişen nesnelerin katmanları
    pub layers: Vec<String>,
    /// değişen nesnelerin katmanı ve türü
    #[serde(skip)]
    pub touched: Vec<(String, Kind)>,
    /// yeniden üretilen ya da silinen bağlı etiket, tarama ve dizi
    pub labels: usize,
    pub fills: usize,
    pub arrays: usize,
    /// bağı kopacak olanlar
    pub broken: usize,
    pub report: serde_json::Value,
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
    /// gruplar; üyeler, bağın kaynağı gibi sayılır
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<Group>,
    /// bağlı taramalar; `links` gibi sayılır
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fills: Vec<(u32, Bound)>,
    /// diziler; üyeler, bağın kaynağı gibi sayılır
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub series: Vec<Series>,
}
impl Changes {
    pub fn is_empty(&self) -> bool {
        self.removed.is_empty()
            && self.added.is_empty()
            && self.layers.is_empty()
            && self.styles.is_empty()
            && self.renamed.is_empty()
            && self.groups.is_empty()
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
    /// nesnelerin kutuları
    index: Index,
    /// katman başına nesne (bloklar içeriğiyle)
    counts: Vec<i32>,
    /// projeden gelen fark uygulandı: ilk adım geri alınamaz
    restored: bool,
    /// geçici olarak gösterilmeyenler (yalıt, gizle): çizilmez, seçilmez, yakalanmaz; dosyaya ve projeye yazılmaz
    veil: HashSet<u32>,
    /// bağlı etiketler; silinenlerinki de durur (geri alınabilir)
    links: HashMap<u32, Link>,
    /// bağlı taramalar ve diziler; ölü üyesi olanlar geçersizdir
    fills: HashMap<u32, Bound>,
    series: Vec<Series>,
    /// yalnız deneniyor: yanıt özet olmaz
    trying: bool,
    /// nesne kilidi açılıyor
    unlocking: bool,
    /// son işlemde bağı kopan etiket, tarama ve dizi
    broken: usize,
    /// ad sırasına göre, o katmandaki nokta sayısı
    points: Vec<i32>,
    /// değişen nesnenin yeni kimliği → ilk hali
    origins: HashMap<u32, u32>,
    groups: Vec<Group>,
    live: Vec<sets::Live>,
    /// sorgudaki yol ekseni
    axis: Option<Track>,
}

/// Bu kadar nesne değişince ekran tamponu baştan kurulur.
const REBUILD: usize = 60_000;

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
        let mut e = Editor {
            base: doc.entities.len() as u32,
            base_layers,
            steps: vec![],
            at: 0,
            next: 1,
            shown: Shown::new(&doc, &drawing, &HashSet::new()),
            differ: BTreeSet::new(),
            stale: false,
            index: Index::default(),
            counts: drawing.layers.iter().map(|l| l.count as i32).collect(),
            restored: false,
            veil: HashSet::new(),
            links: HashMap::new(),
            fills: HashMap::new(),
            series: vec![],
            trying: false,
            unlocking: false,
            broken: 0,
            points: vec![],
            origins: HashMap::new(),
            groups: vec![],
            live: vec![],
            axis: None,
            doc,
        };
        (0..e.base).for_each(|i| e.count_point(i, 1));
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
    fn count_point(&mut self, id: u32, by: i32) {
        let e = self.doc.entities.get(id as usize);
        if e.kind() == Kind::Point && !e.is_paper() && !e.is_hidden() {
            let k = e.layer().0 as usize;
            self.points.resize(self.points.len().max(self.doc.names().len() + 1), 0);
            if let Some(n) = self.points.get_mut(k) {
                *n += by;
            }
        }
    }
    /// Nesnesiz çizim: katmanları, blokları ve biçemleriyle.
    pub(crate) fn shell(&mut self) -> Document {
        // tablo kopyalanmaz: milyonlarca nesne olabilir
        let entities = std::mem::take(&mut self.doc.entities);
        let d = self.doc.clone();
        self.doc.entities = entities;
        d
    }
    /// Yol ekseni; sorguda `eksen`.
    pub fn set_axis(&mut self, axis: Option<Track>) {
        self.axis = axis;
    }
    fn mark(&mut self, id: u32, deleted: bool) {
        // gizlinin sayısı yoktur: silinmeden önce ve geri geldikten sonra sayılır
        self.count_point(id, -1);
        self.doc.entities.set_deleted(id, deleted);
        self.count_point(id, 1);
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
        (self.doc.entities.get(id as usize).is_locked() && !self.unlocking) || self.on_locked_layer(id)
    }
    /// Kendisi kilitli nesne seçilebilir (yoksa kilidi açılamaz); kilitli katmandaki seçilemez.
    fn on_locked_layer(&self, id: u32) -> bool {
        let name = self.doc.entities.get(id as usize).layer();
        let Some(name) = self.doc.name(name).filter(|_| self.doc.layers.iter().any(|l| l.locked)) else { return false };
        self.doc.layers.iter().any(|l| l.locked && l.name.to_uppercase() == name.to_uppercase())
    }
    /// Kilitlileri ve kilitli katmandakileri çıkarır; sayılarını verir.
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
        if let Bind::Follow { heirs, .. } = bind {
            for (old, k) in heirs {
                let root = self.origin(*old);
                self.origins.insert(first + *k as u32, root);
            }
        }
        let mut f = Flow { first, removed, list: added.to_vec(), links: vec![], fills: vec![], series: vec![], grown: vec![], broken: 0 };
        self.follow_all(&mut f, bind)?;
        for (name, color) in layers {
            self.doc.add_layer(name, *color);
        }
        self.links.extend(f.links.into_iter().map(|(k, l)| (first + k as u32, l)));
        self.fills.extend(f.fills.into_iter().map(|(k, b)| (first + k as u32, b)));
        self.series.extend(f.series);
        self.broken = f.broken;
        let list = f.list;
        removed = f.removed;
        for e in &list {
            let id = self.doc.push(e);
            if let Some(l) = &e.layer {
                self.doc.add_layer(l, 0xFFFF_FFFF);
            }
            self.count_point(id, 1);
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
        self.steps.push(Step { id: self.next, removed, added, layers, counts: vec![], groups: None, done: Done::default() });
        self.next += 1;
        self.at += 1;
    }
    /// İsteği dener ve iz bırakmadan geri sarar. Sonuç, onaylanınca oluşacak olanın aynısıdır.
    pub fn attempt(&mut self, r: Request) -> Result<Trial, Fault> {
        let n = self.doc.entities.len();
        let later = self.steps.split_off(self.at);
        let (at, next, stale, layers) = (self.at, self.next, self.stale, self.doc.layers.len());
        let (series, broken) = (self.series.len(), self.broken);
        // silinen taramanın kendisi "etkilenen tarama" değildir
        let own: BTreeSet<u32> = match &r {
            Request::Delete { ids } | Request::Explode { ids } => ids.iter().copied().collect(),
            _ => BTreeSet::new(),
        };
        self.trying = true;
        let made = self.call(r);
        self.trying = false;
        let out = made.map(|report| {
            let s = &self.steps[at..];
            let made: BTreeSet<u32> = s.iter().flat_map(|s| &s.added).copied().filter(|i| self.alive(*i)).collect();
            let gone: BTreeSet<u32> = s.iter().flat_map(|s| &s.removed).copied().filter(|i| (*i as usize) < n).collect();
            let old = |i: &u32| (*i as usize) < n && gone.contains(i);
            let of = |i: &u32| {
                let e = self.doc.entities.get(*i as usize);
                (e.layer(), e.kind())
            };
            // ad kimliğiyle toplanır: nesne sayısı kadar metin üretilmesin
            let mut touched: Vec<(NameId, Kind)> = gone.iter().chain(&made).map(of).collect();
            touched.sort_unstable_by_key(|t| (t.0 .0, t.1 as u8));
            touched.dedup();
            let touched: Vec<(String, Kind)> = touched.into_iter().map(|t| (self.doc.name(t.0).unwrap_or("0").to_owned(), t.1)).collect();
            let ids: Vec<u32> = made.iter().copied().collect();
            Trial {
                lines: self.outline(&ids),
                layers: touched.iter().map(|t| t.0.clone()).collect::<BTreeSet<_>>().into_iter().collect(),
                touched,
                labels: self.links.keys().filter(|i| old(i) && !own.contains(i)).count(),
                fills: self.fills.keys().filter(|i| old(i) && !own.contains(i)).count(),
                arrays: self.series[..series].iter().filter(|s| s.copies.iter().flatten().any(&old)).count(),
                broken: self.broken,
                removed: gone.into_iter().collect(),
                report,
            }
        });
        while self.at > at && self.undo() {}
        self.steps.truncate(at);
        self.steps.extend(later);
        self.doc.entities.truncate(n);
        self.doc.truncate_layers(layers);
        self.counts.truncate(layers);
        self.index.truncate(n);
        self.differ.retain(|i| (*i as usize) < n);
        self.links.retain(|i, _| (*i as usize) < n);
        self.fills.retain(|i, _| (*i as usize) < n);
        self.origins.retain(|i, _| (*i as usize) < n);
        self.series.truncate(series);
        (self.next, self.stale, self.broken) = (next, stale, broken);
        out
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
        if let Some((old, new)) = s.groups {
            self.groups = if back { old } else { new };
        }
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
            if copy {
                e.flags &= !FLAG_LOCKED;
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
            self.commit_bound(vec![], &out, &[], Bind::Copy(&pairs, t))?
        } else {
            self.commit_bound(done, &out, &[], Bind::Follow { heirs: &pairs, turn: Some(t) })?
        };
        Ok((made, skipped))
    }

    /// Her nesneyi `f` ile değiştirir; `false` dönen olduğu gibi kalır. Blok ile öznitelikleri ardışık durur: biri değişince ötekiler de
    /// yeniden yazılır. Dönen kimlikler yalnız değişenlerindir.
    pub fn edit(&mut self, ids: &[u32], mut f: impl FnMut(&mut Entity) -> bool) -> Result<Vec<u32>, Fault> {
        let mut changed = BTreeMap::new();
        for id in ids.iter().copied().collect::<BTreeSet<_>>() {
            let mut e = self.entity(id)?;
            if f(&mut e) {
                changed.insert(id, e);
            }
        }
        if changed.is_empty() {
            return Err(if ids.is_empty() { Fault::Nothing } else { Fault::Unsupported });
        }
        let old = self.group(&changed.keys().copied().collect::<Vec<_>>());
        let new = old.iter().map(|i| changed.get(i).cloned().map_or_else(|| self.entity(*i), Ok)).collect::<Result<Vec<_>, _>>()?;
        let made = self.replace(old.clone(), &new)?;
        Ok(old.iter().zip(made).filter(|(i, _)| changed.contains_key(i)).map(|(_, m)| m).collect())
    }
    /// Sırayla yerine geçen nesneler: bağlı etiketler yenisini izler. `new` daha uzun olabilir.
    fn replace(&mut self, old: Vec<u32>, new: &[Entity]) -> Result<Vec<u32>, Fault> {
        let heirs = pairs(&old[..old.len().min(new.len())]);
        let root = if let [id] = old[..] { Some(self.origin(id)) } else { None };
        let made = self.commit_bound(old, new, &[], Bind::Follow { heirs: &heirs, turn: None })?;
        // bölünen nesnenin bütün parçaları onun yerini tutar
        if let Some(root) = root {
            made.iter().for_each(|i| {
                self.origins.insert(*i, root);
            });
        }
        Ok(made)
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
        let groups = self.groups().into_iter().map(|g| Group { name: g.name, ids: g.ids.into_iter().filter_map(place).collect() });
        Changes {
            groups: groups.collect(),
            fills: self
                .fills()
                .into_iter()
                .filter_map(|(id, b)| {
                    let sources = b.sources.iter().map(|i| place(*i)).collect::<Option<_>>()?;
                    Some((place(id)?.checked_sub(self.base)?, Bound { sources, seed: b.seed }))
                })
                .collect(),
            series: self.series().filter_map(|s| s.mapped(place)).collect(),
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
        let known = |e: &Editor, i: u32| (i >= first || same) && e.alive(i);
        for (id, b) in &c.fills {
            if known(self, first + id) && b.sources.iter().all(|i| known(self, *i)) {
                self.fills.insert(first + id, b.clone());
            }
        }
        for s in &c.series {
            if s.all().all(|i| known(self, i)) {
                self.series.push(s.clone());
            }
        }
        for g in &c.groups {
            let ids: Vec<u32> = g.ids.iter().copied().filter(|i| (*i >= first || same) && self.alive(*i)).collect();
            if !ids.is_empty() {
                self.groups.push(Group { name: g.name.clone(), ids });
            }
        }
        self.doc.layers.iter_mut().zip(locks).for_each(|(l, k)| l.locked = k);
        for (name, style) in &c.styles {
            let _ = self.set_layer(name, style);
        }
        let id = self.revision();
        self.steps = vec![Step { id, removed: vec![], added: vec![], layers: vec![], counts: vec![], groups: None, done: Done::default() }];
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

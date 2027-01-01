//! Açık çizimi düzenleme.
//!
//! Nesne tablosu yalnız büyür: değişen nesnenin yeni hali sona eklenir, eskisi silindi işaretlenir. Geri alma işaretleri çevirir;
//! hiçbir nesnenin sırası değişmez. Ekran da böyle güncellenir: açılışta yüklenen tamponda silinenlerin parçaları gizlenir,
//! yalnız eklenenler yeniden üretilir ([`Editor::additions`]).
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

mod area;
mod block;
mod bond;
mod clean;
mod cloud;
mod fence;
mod grip;
mod history;
mod index;
mod job;
mod layers;
pub mod linetypes;
mod link;
mod merge;
mod note;
mod ops;
mod paper;
mod patterns;
mod place;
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
mod table;
mod tags;
mod tie;
mod trace;
mod track;
mod transform;
mod wording;

pub use block::{attribute_text, valid_name as valid_block_name, AttributeRow, BlockRow, Seat};
use bond::Flow;
pub use bond::{Bound, Series, Spec};
pub use history::{Done, Entry};
pub use index::Index;
pub use job::{CodeRule, DimKind, Job, Pick, Spot};
use link::Bind;
pub use link::{Link, Shows};
pub use merge::{flat_parts, reproject};
pub use note::{AngleUnit, At, Auto, Data, DimStyle, LabelStyle, Note, Outside, Shape as NoteShape, Sign, Tables, Target, Tie, Tip};
pub use ops::{dimension_as_insert, explode, to_track};
pub use paper::{paper_size, DRAWING_SCALE, PAPER_SIZE};
pub use patterns::{Fill, PATTERNS};
pub use place::Decluttered;
pub use request::{centroid, circle3, move_vertices, path, set_z, text, Request, Shape};
pub use smooth::Smooth;
pub use tags::{Shown as TagKind, Tag, Tags, View as TagView};
pub use tie::PREFIX as NOTE_PREFIX;
pub use track::Track;
pub use transform::{flatten, transform};
pub use wording::{Hit, Search};

use pegax_geom::Affine;
use pegax_model::document::FLAG_LOCKED;
use pegax_model::{Block, Document, Drawing, Entity, Kind, Layer, NameId};
use prims::{Box4, Prim};
pub use query::{fold, Mistake, Query, Scope};
pub use region::{Fence, FenceMode, Region};
pub use select::{plain_text, type_of, Aim, Candidate, Choice};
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
    /// programın kendi hatası: işlem geri sarıldı, ayrıntısı hata günlüğünde
    Broken,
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
    /// çizgi tiplerinin genel ölçeği
    scale: Option<(f64, f64)>,
    done: Done,
    /// değişen kullanıcı blokları: sırası, eski ve yeni tanımı
    blocks: Vec<(usize, Block, Block)>,
    /// biçem tabloları
    tables: Option<Box<(Tables, Tables)>>,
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
    /// donuk: çizime, yakalamaya ve hesaplara girmez
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frozen: Option<bool>,
    /// kâğıda basılır
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plot: Option<bool>,
    /// yüzde, 0–90
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transparency: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted: Option<bool>,
}

/// DXF ve DWG'nin tanıdığı kalınlıklar, 1/100 mm.
pub const LINEWEIGHTS: [i32; 24] = [0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];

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
    /// çizgi tiplerinin değişen genel ölçeği
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linetype_scale: Option<f64>,
    /// eklenen ya da değişen bloklar; notların adsız blokları da buradadır
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<BlockDef>,
    /// silinen bloklar
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub no_blocks: Vec<String>,
    /// ölçü, işaret çizgisi, tablo ve semboller; `links` gibi sayılır
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<(u32, Note)>,
    /// çizimin açılıştakinden ayrı biçem tabloları
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tables: Option<Tables>,
}
/// Blok tanımı ve içeriği.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlockDef {
    pub name: String,
    pub base: prims::P2,
    pub entities: Vec<Entity>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dynamic: bool,
}
impl Changes {
    pub fn is_empty(&self) -> bool {
        self.removed.is_empty()
            && self.added.is_empty()
            && self.layers.is_empty()
            && self.styles.is_empty()
            && self.renamed.is_empty()
            && self.groups.is_empty()
            && self.linetype_scale.is_none()
            && self.blocks.is_empty()
            && self.no_blocks.is_empty()
            && self.tables.is_none()
    }
}

#[derive(Clone)]
pub struct Editor {
    doc: Document,
    /// açılan çizimin nesne sayısı ve katmanları
    base: u32,
    base_layers: Vec<Layer>,
    base_scale: f64,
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
    /// ölçü, işaret çizgisi, tablo ve semboller; silinenlerinki de durur
    notes: HashMap<u32, Note>,
    /// yazı stilleri `doc.styles`'ın aynısıdır
    tables: Tables,
    base_tables: Tables,
    base_blocks: Vec<Block>,
    /// çizimin dışından gelen değerler
    outside: Outside,
    /// yerinde düzenlenen blok
    opened: Option<block::Opened>,
    /// yalnız deneniyor: yanıt özet olmaz
    trying: bool,
    /// nesne kilidi açılıyor
    unlocking: bool,
    /// pafta penceresinin ölçeğine geçiliyor: kilit sorulmaz
    scaling: bool,
    /// donuk katmanın nesneleri de değiştiriliyor
    unfrozen: bool,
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
    /// son adımdan beri işareti değişen nesneler ve eski işaretleri: yarıda kalan adım bununla geri sarılır
    marked: Vec<(u32, bool)>,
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
        let mut drawing = shown::draw(&doc, &HashSet::new());
        // tabloda olmayan katmanlar da belgeye girer: çizim ve belge katmanları aynı sırada olsun
        for l in &drawing.layers[doc.layers.len().min(drawing.layers.len())..] {
            doc.add_layer(&l.name, l.color as u32);
        }
        let base_layers = doc.layers.clone();
        let mut e = Editor {
            base: doc.entities.len() as u32,
            base_layers,
            base_scale: doc.linetype_scale,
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
            notes: HashMap::new(),
            tables: Tables { texts: doc.styles.clone(), ..Default::default() },
            base_tables: Tables { texts: doc.styles.clone(), ..Default::default() },
            base_blocks: doc.blocks().to_vec(),
            outside: Outside::default(),
            opened: None,
            trying: false,
            unlocking: false,
            scaling: false,
            unfrozen: false,
            broken: 0,
            points: vec![],
            origins: HashMap::new(),
            groups: vec![],
            live: vec![],
            axis: None,
            marked: vec![],
            doc,
        };
        (0..e.base).for_each(|i| e.count_point(i, 1));
        if e.doc.layers.iter().any(|l| l.more.frozen) {
            // sayımlar donuk nesneleri ve blokların donuk içeriğini de içerir, çizim içermez
            let all = shown::deleted(&e.doc, (0..e.doc.entities.len()).filter(|i| !e.doc.entities.get(*i).is_deleted()));
            e.counts = all.layers.iter().map(|l| l.count as i32).collect();
            e.freeze();
            drawing = e.redraw();
            drawing.layers.iter_mut().zip(&e.counts).for_each(|(l, n)| l.count = *n as u32);
        }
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
        (id as usize) < self.doc.entities.len() && !self.doc.entities.get(id as usize).is_gone()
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
        self.marked.push((id, self.doc.entities.get(id as usize).is_deleted()));
        self.count_point(id, -1);
        self.doc.entities.set_deleted(id, deleted);
        self.count_point(id, 1);
        self.compare(id);
    }
    /// Nesnenin ekranda olması gereken hali ile tampondaki halini karşılaştırır.
    fn compare(&mut self, id: u32) {
        let e = self.doc.entities.get(id as usize);
        let wanted = !e.is_deleted() && !e.is_frozen() && !self.veil.contains(&id);
        if self.shown.has(id) != wanted {
            self.differ.insert(id);
        } else {
            self.differ.remove(&id);
        }
        self.stale |= self.differ.len() > REBUILD;
    }

    fn locked(&self, id: u32) -> bool {
        let e = self.doc.entities.get(id as usize);
        (e.is_locked() && !self.unlocking)
            || self.opened().is_some_and(|_| self.opened.as_ref().is_some_and(|o| id < o.first))
            || (e.is_frozen() && !self.unfrozen)
            || self.on_locked_layer(id)
    }
    /// Kendisi kilitli nesne seçilebilir (yoksa kilidi açılamaz); kilitli katmandaki seçilemez.
    fn on_locked_layer(&self, id: u32) -> bool {
        !self.scaling && self.layer_of(id).is_some_and(|l| l.locked)
    }
    fn layer_of(&self, id: u32) -> Option<&Layer> {
        let name = self.doc.name(self.doc.entities.get(id as usize).layer()).unwrap_or("0");
        self.doc.layer_id(name).map(|k| &self.doc.layers[k])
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
    fn commit_bound(&mut self, removed: Vec<u32>, added: &[Entity], layers: &[(&str, u32)], bind: Bind) -> Result<Vec<u32>, Fault> {
        self.commit_flow(removed, Flow::new(self.doc.entities.len() as u32, vec![], added.to_vec()), layers, bind)
    }
    /// `f`: eklenecekler ve onlara verilmiş bağlar.
    fn commit_flow(&mut self, removed: Vec<u32>, f: Flow, layers: &[(&str, u32)], bind: Bind) -> Result<Vec<u32>, Fault> {
        self.guarded(|e| e.commit_now(removed, f, layers, bind)).unwrap_or(Err(Fault::Broken))
    }
    fn commit_now(&mut self, removed: Vec<u32>, mut f: Flow, layers: &[(&str, u32)], bind: Bind) -> Result<Vec<u32>, Fault> {
        if removed.is_empty() && f.list.is_empty() && f.defs.is_empty() {
            return Err(Fault::Nothing);
        }
        if removed.iter().any(|i| self.locked(*i)) {
            return Err(Fault::Locked);
        }
        let first = self.doc.entities.len() as u32;
        for e in &f.list {
            if e.f.iter().any(|v| v.is_infinite()) {
                return Err(Fault::Invalid);
            }
        }
        let mine = f.list.len() as u32;
        if let Bind::Follow { heirs, .. } | Bind::Renew(heirs) = bind {
            for (old, k) in heirs {
                let root = self.origin(*old);
                self.origins.insert(first + *k as u32, root);
            }
        }
        f.removed = removed;
        self.follow_all(&mut f, bind)?;
        self.label_new(&mut f, mine as usize, bind);
        for (name, color) in layers {
            self.doc.add_layer(name, *color);
        }
        self.links.extend(f.links.into_iter().map(|(k, l)| (first + k as u32, l)));
        self.fills.extend(f.fills.into_iter().map(|(k, b)| (first + k as u32, b)));
        self.series.extend(f.series);
        self.notes.extend(f.notes.into_iter().map(|(k, n)| (first + k as u32, n)));
        for (name, base, list) in f.blocks {
            let entities = self.doc.push_content(&list);
            self.doc.set_block(Block::new(name, base, entities));
        }
        self.broken = f.broken;
        let list = f.list;
        let mut removed = f.removed;
        removed.sort_unstable();
        removed.dedup();
        let mut back: Vec<(usize, Layer, Layer)> = vec![];
        let mut counts = vec![0; self.doc.layers.len()];
        let tally = |doc: &Document, counts: &mut Vec<i32>, ids: &[u32], sign: i32| {
            let d = shown::deleted(doc, ids.iter().map(|i| *i as usize));
            counts.resize(doc.layers.len(), 0);
            counts.iter_mut().zip(&d.layers).for_each(|(n, l)| *n += sign * l.count as i32);
        };
        let mut blocks = vec![];
        if !f.defs.is_empty() {
            // eskiler kendi tanımıyla sayılır ve ölçülür
            tally(&self.doc, &mut counts, &removed, -1);
            self.prepare();
            blocks = f.defs.iter().map(|d| self.put_def(d)).collect();
        }
        for e in &list {
            let id = self.doc.push(e);
            let name = e.layer.as_deref().unwrap_or("0");
            self.doc.add_layer(name, 0xFFFF_FFFF);
            if let Some(k) = self.doc.layer_id(name) {
                let l = &mut self.doc.layers[k];
                if l.more.gone {
                    // silinmiş katmana nesne gelince katman döner
                    let old = l.clone();
                    l.more.gone = false;
                    back.push((k, old, l.clone()));
                }
                if l.more.frozen {
                    self.doc.entities.set_frozen_one(id, true);
                }
            }
            self.count_point(id, 1);
            self.mark(id, false);
        }
        removed.iter().for_each(|i| self.mark(*i, true));
        let mine = first + mine;
        let added: Vec<u32> = (first..self.doc.entities.len() as u32).collect();
        if blocks.is_empty() {
            tally(&self.doc, &mut counts, &removed, -1);
        }
        tally(&self.doc, &mut counts, &added, 1);
        self.count(&counts, 1);
        self.push_step(removed, added, back);
        self.steps[self.at - 1].counts = counts;
        self.steps[self.at - 1].blocks = blocks;
        Ok((first..mine).collect())
    }
    fn count(&mut self, delta: &[i32], sign: i32) {
        self.counts.resize(self.doc.layers.len(), 0);
        self.counts.iter_mut().zip(delta).for_each(|(n, d)| *n += sign * d);
    }
    fn push_step(&mut self, removed: Vec<u32>, added: Vec<u32>, layers: Vec<(usize, Layer, Layer)>) {
        self.steps.truncate(self.at);
        self.steps.push(Step {
            id: self.next,
            removed,
            added,
            layers,
            counts: vec![],
            groups: None,
            scale: None,
            done: Done::default(),
            blocks: vec![],
            tables: None,
        });
        self.next += 1;
        self.at += 1;
        self.marked.clear();
    }
    /// `act` paniklerse çizim çağrıdan önceki haline döner ve `None` gelir; paniğin kendisi kancada yazılmıştır.
    pub fn guarded<T>(&mut self, act: impl FnOnce(&mut Self) -> T) -> Option<T> {
        use std::panic::{catch_unwind, AssertUnwindSafe};
        let (n, at, steps, layers) = (self.doc.entities.len(), self.at, self.steps.len(), self.doc.layers.len());
        let (series, blocks, content) = (self.series.len(), self.doc.blocks().len(), self.doc.block_entities.len());
        let (next, opened) = (self.next, self.opened.clone());
        self.marked.clear();
        if let Ok(v) = catch_unwind(AssertUnwindSafe(|| act(self))) {
            return Some(v);
        }
        // geri sarma da paniklerse durum bilinmez; çağıran yine hata alır, program yaşar
        let _ = catch_unwind(AssertUnwindSafe(|| {
            (self.trying, self.unlocking, self.scaling, self.unfrozen) = (false, false, false, false);
            // tamamlanmamış adım, sonra tamamlananlar
            for (id, was) in std::mem::take(&mut self.marked).into_iter().rev() {
                self.mark(id, was);
            }
            while self.at > at && self.undo() {}
            while self.at < at && self.redo() {}
            if self.steps.len() > steps.max(at) {
                self.steps.truncate(at);
            }
            self.wind_back(n, blocks, content, layers, series);
            (self.next, self.opened) = (next, opened);
            self.stale = true;
        }));
        self.marked.clear();
        None
    }
    /// Sonradan eklenen nesne, blok, katman ve bağları atar.
    fn wind_back(&mut self, n: usize, blocks: usize, content: usize, layers: usize, series: usize) {
        self.doc.entities.truncate(n);
        self.doc.truncate_blocks(blocks, content);
        self.doc.truncate_layers(layers);
        self.notes.retain(|i, _| (*i as usize) < n);
        self.counts.truncate(layers);
        self.index.truncate(n);
        self.differ.retain(|i| (*i as usize) < n);
        self.links.retain(|i, _| (*i as usize) < n);
        self.fills.retain(|i, _| (*i as usize) < n);
        self.origins.retain(|i, _| (*i as usize) < n);
        self.series.truncate(series);
    }
    /// [`sandbox`](Self::sandbox) dışarıya: `act` belgede iz bırakmaz.
    pub fn dry_run<T>(&mut self, act: impl FnOnce(&mut Self) -> T) -> T {
        self.sandbox(act)
    }
    /// `act`'in yaptığı bütün değişiklikler, sonucu alındıktan sonra iz bırakmadan geri sarılır.
    pub(crate) fn sandbox<T>(&mut self, act: impl FnOnce(&mut Self) -> T) -> T {
        let n = self.doc.entities.len();
        let later = self.steps.split_off(self.at);
        let (at, next, stale, layers) = (self.at, self.next, self.stale, self.doc.layers.len());
        let (series, broken) = (self.series.len(), self.broken);
        let (blocks, content) = (self.doc.blocks().len(), self.doc.block_entities.len());
        let opened = self.opened.clone();
        self.trying = true;
        let out = act(self);
        self.trying = false;
        while self.at > at && self.undo() {}
        self.steps.truncate(at);
        self.steps.extend(later);
        self.wind_back(n, blocks, content, layers, series);
        (self.next, self.stale, self.broken, self.opened) = (next, stale, broken, opened);
        out
    }
    /// İsteği dener ve iz bırakmadan geri sarar. Sonuç, onaylanınca oluşacak olanın aynısıdır.
    pub fn attempt(&mut self, r: Request) -> Result<Trial, Fault> {
        let (n, at, series) = (self.doc.entities.len(), self.at, self.series.len());
        // silinen taramanın kendisi "etkilenen tarama" değildir
        let own: BTreeSet<u32> = match &r {
            Request::Delete { ids } | Request::Explode { ids } => ids.iter().copied().collect(),
            _ => BTreeSet::new(),
        };
        // düzenlemeyi bitirmek önceki adımları da değiştirir: denenmez
        if matches!(&r, Request::Note { job } if matches!(**job, Job::Close { .. })) {
            return Err(Fault::Unsupported);
        }
        self.sandbox(|e| {
            let report = e.call(r)?;
            Ok(e.trial(report, n, at, series, &own))
        })
    }
    fn trial(&self, report: serde_json::Value, n: usize, at: usize, series: usize, own: &BTreeSet<u32>) -> Trial {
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
        self.put_layers(&s.layers, back);
        if let Some((old, new)) = s.scale {
            self.doc.linetype_scale = if back { old } else { new };
            self.stale = true;
        }
        if back {
            s.blocks.into_iter().rev().for_each(|(k, old, _)| self.doc.put_block(k, old));
        } else {
            s.blocks.into_iter().for_each(|(k, _, new)| self.doc.put_block(k, new));
        }
        if let Some(t) = s.tables {
            self.put_tables(if back { t.0 } else { t.1 });
        }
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
        let ids = ids.iter().filter(|i| self.alive(**i) && !self.doc.entities.get(**i as usize).is_frozen()).map(|i| *i as usize);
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
            let s = LayerStyle::between(self.base_layers.get(i), l);
            (s != LayerStyle::default()).then(|| (l.name.clone(), s))
        };
        // açılan çizimde olmayıp silinen katmanın izi kalmaz
        let kept = |i: usize, l: &Layer| i < self.base_layers.len() || !l.more.gone;
        let added: Vec<u32> = (self.base..t.len() as u32).filter(|i| !deleted(i)).collect();
        // kaydedilince eklenenler baştan numaralanır
        let place = |i: u32| if i < self.base { Some(i) } else { added.binary_search(&i).ok().map(|k| self.base + k as u32) };
        let links = self.links().into_iter().filter_map(|(id, l)| {
            Some((place(id)? - self.base, Link { source: place(l.source)?, name: l.name.and_then(place), ..l.clone() }))
        });
        let renamed = self.base_layers.iter().zip(&self.doc.layers).filter(|(b, l)| b.name != l.name);
        let groups = self.groups().into_iter().map(|g| Group { name: g.name, ids: g.ids.into_iter().filter_map(place).collect() });
        let notes = self.notes().into_iter().filter_map(|(id, n)| {
            let mut n = n.clone();
            n.ties.iter_mut().for_each(|t| *t = t.and_then(|t| Some(note::Tie { source: place(t.source)?, ..t })));
            n.uses = n.uses.iter().filter_map(|i| place(*i)).collect();
            Some((place(id)?.checked_sub(self.base)?, n))
        });
        let notes: Vec<(u32, Note)> = notes.collect();
        let (blocks, no_blocks) = self.changed_blocks();
        Changes {
            notes,
            blocks,
            no_blocks,
            tables: Some(&self.tables).filter(|t| **t != self.base_tables).cloned(),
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
            layers: self
                .doc
                .layers
                .iter()
                .enumerate()
                .filter(|(i, l)| !same(*i, l) && kept(*i, l))
                .map(|(_, l)| (l.name.clone(), l.color))
                .collect(),
            styles: self.doc.layers.iter().enumerate().filter(|(i, l)| kept(*i, l)).filter_map(|(i, l)| style(i, l)).collect(),
            linetype_scale: Some(self.doc.linetype_scale).filter(|v| *v != self.base_scale),
        }
    }
    /// Kaydedilmiş farkı uygular; geri alınamaz. `same`: çizim, fark kaydedildiğindekiyle aynı dosya. Değilse nesne sıraları
    /// kaymış olabilir: silinenler uygulanmaz. Atlanan silme sayısını verir.
    pub fn restore(&mut self, c: &Changes, same: bool) -> usize {
        let names: Vec<(usize, String)> = c.renamed.iter().filter_map(|(old, new)| Some((self.doc.layer_id(old)?, new.clone()))).collect();
        if !names.is_empty() {
            // başka dosyada ad doluysa katmanlar kendi adıyla kalır
            self.doc.rename_layers(&names);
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
        self.restore_blocks(c);
        if let Some(t) = &c.tables {
            self.put_tables(t.clone());
        }
        let _ = self.commit(removed, &c.added);
        // başka dosyada, dosyanın kendi nesnesine bağ tutmaz: etiket düz yazı kalır
        for (label, l) in &c.links {
            let source = if l.source >= first || same { l.source } else { continue };
            if first + label < self.doc.entities.len() as u32 && self.alive(source) {
                let name = l.name.filter(|n| (*n >= first || same) && self.alive(*n));
                self.links.insert(first + label, Link { name, ..l.clone() });
            }
        }
        let known = |e: &Editor, i: u32| (i >= first || same) && e.alive(i);
        for (id, b) in &c.fills {
            if known(self, first + id) && b.sources.iter().all(|i| known(self, *i)) {
                self.fills.insert(first + id, b.clone());
            }
        }
        for (id, n) in &c.notes {
            if known(self, first + id) {
                let mut n = n.clone();
                n.ties.iter_mut().for_each(|t| *t = t.filter(|t| known(self, t.source)));
                n.uses.retain(|i| known(self, *i));
                self.notes.insert(first + id, n);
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
        let mut used = vec![false; self.doc.layers.len()];
        {
            let of = self.layer_index();
            self.doc.entities.iter().filter(|e| !e.is_deleted()).for_each(|e| used[of(e.layer())] = true);
        }
        let styles: Vec<(String, LayerStyle)> = c
            .styles
            .iter()
            .cloned()
            .map(|(name, mut s)| {
                // başka dosyada silinen katmanın nesnesi olabilir
                s.deleted = s.deleted.filter(|_| self.doc.layer_id(&name).is_none_or(|k| !used[k]));
                (name, s)
            })
            .collect();
        for s in &styles {
            let _ = self.set_layers(std::slice::from_ref(s));
        }
        if let Some(v) = c.linetype_scale {
            let _ = self.set_linetype_scale(v);
        }
        let id = self.revision();
        self.steps = vec![Step {
            id,
            removed: vec![],
            added: vec![],
            layers: vec![],
            counts: vec![],
            groups: None,
            scale: None,
            done: Done::default(),
            blocks: vec![],
            tables: None,
        }];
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

/// Yeni çizim: yalnız "0" katmanı.
pub fn blank() -> Document {
    let mut d = Document::default();
    d.ensure_layer0();
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(x: f64) -> Entity {
        Entity::new(Kind::Line, vec![x, 0.0, 0.0, x + 1.0, 1.0, 0.0], vec![])
    }

    /// Yarıda kalan adım ve tamamlanmış adımdan sonraki panik: çizim aynı haline döner, sonraki işler çalışır.
    #[test]
    fn a_panic_leaves_no_trace() {
        std::panic::set_hook(Box::new(|_| {}));
        let (mut e, _) = Editor::new(blank());
        let ids = e.commit(vec![], &[line(0.0), line(5.0)]).unwrap();
        let state = |e: &Editor| (serde_json::to_value(e.changes()).unwrap(), e.revision(), e.counts.clone(), e.doc.layers.len());
        let before = state(&e);
        let broken: Option<()> = e.guarded(|e| {
            e.doc.add_layer("YENI", 0xFFFF_0000);
            let id = e.doc.push(&line(9.0));
            e.mark(id, false);
            e.mark(ids[0], true);
            panic!("deneme");
        });
        assert!(broken.is_none());
        assert_eq!(state(&e), before);
        let broken: Option<()> = e.guarded(|e| {
            e.commit(vec![ids[1]], &[line(7.0)]).unwrap();
            e.undo();
            e.undo();
            panic!("deneme");
        });
        assert!(broken.is_none());
        assert_eq!(state(&e), before);
        e.commit(vec![ids[0]], &[line(3.0)]).unwrap();
        assert!(e.undo());
        assert_eq!(state(&e), before);
        let _ = std::panic::take_hook();
    }
}

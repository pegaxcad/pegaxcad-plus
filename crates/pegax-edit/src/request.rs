//! Arayüzün istekleri: JSON'dan gelir, JSON döner. Masaüstü kabuğu ve arayüz testi aynı yoldan geçer.

use crate::bond::{self, Bound, Spec, ARRAY};
use crate::clean::Flaw;
use crate::grip::{grips, GripKind};
use crate::index::parallel;
use crate::link::{Bind, Link, Shows};
use crate::prims::{self, dist, El, Prim, P2, P3};
use crate::region::{Fence, FenceMode, Region};
use crate::select::{measure, type_of};
use crate::sets::SetRow;
use crate::shown::Hidden;
use crate::snap::Seek;
use crate::stretch::stretch;
use crate::track::{polyline3, Track};
use crate::{cloud, finite, ops, Aim, Done, Editor, Fault, Fill, LayerStyle, Scope, Smooth, SnapKind};
use pegax_geom::math::{atan2, hypot, to_degrees};
use pegax_geom::Affine;
use pegax_model::document::{BY_BLOCK, FLAG_LOCKED};
use pegax_model::{Entity, Kind};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

/// Kopyalanan nesneler ve sol alt köşeleri. Sekmeler arasında ortaktır.
static CLIP: Mutex<(Vec<Entity>, P2)> = Mutex::new((vec![], [0.0; 2]));

/// Çizilecek nesne.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Shape {
    /// köşeler: x, y, kot, kabarıklık. İki köşe çizgi olur; kotları farklıysa 3B çoklu çizgi
    Path {
        points: Vec<[f64; 4]>,
        #[serde(default)]
        closed: bool,
        /// köşeden çıkan parçaların başı ve sonu, m; boşsa ince çizgi
        #[serde(default)]
        widths: Vec<P2>,
    },
    Circle {
        c: P2,
        r: f64,
        #[serde(default)]
        z: f64,
    },
    /// üç noktadan yay
    Arc {
        a: P2,
        b: P2,
        c: P2,
        #[serde(default)]
        z: f64,
    },
    Point {
        p: P3,
        #[serde(default)]
        name: String,
        #[serde(default)]
        code: String,
    },
    Text {
        p: P3,
        height: f64,
        #[serde(default)]
        rot: f64,
        text: String,
        /// 0 sol, 1 orta, 2 sağ; 0 taban, 2 orta, 3 üst
        #[serde(default)]
        align: [i32; 2],
    },
    /// dolu alan
    Fill {
        points: Vec<P2>,
    },
    /// merkez, yarıçap, başlangıç doğrultusu ve işaretli açıklık (derece)
    Sector {
        c: P2,
        r: f64,
        start: f64,
        sweep: f64,
        #[serde(default)]
        z: f64,
    },
    /// noktalardan geçen (`fit`) ya da onların çektiği eğri
    Spline {
        points: Vec<P3>,
        #[serde(default)]
        closed: bool,
        fit: bool,
    },
    /// `axis`: büyük eksenin ucu, merkeze göre; `from`, `to`: elips yayı, eksenden derece (çevre üzerindeki gerçek açı)
    Ellipse {
        c: P2,
        axis: P2,
        ratio: f64,
        #[serde(default)]
        from: f64,
        #[serde(default = "turn")]
        to: f64,
        #[serde(default)]
        z: f64,
    },
    Cloud {
        ring: Vec<P2>,
        size: f64,
    },
    /// yardımcı çizgi; `both`: iki yöne de sonsuz
    Ray {
        p: P3,
        d: P2,
        both: bool,
    },
    /// iki nesneye teğet daire
    Tangent {
        a: u32,
        pa: P2,
        b: u32,
        pb: P2,
        r: f64,
    },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Request {
    State,
    /// yazı, ölçü, etiket ve bloklar
    Note {
        job: Box<crate::job::Job>,
    },
    /// isteği dener, sonucunu gösterir, geri sarar ([`Editor::attempt`])
    Preview {
        request: Box<Request>,
    },
    /// `area` içindeki köşeleri taşır
    Stretch {
        ids: Vec<u32>,
        area: Vec<P2>,
        d: P2,
    },
    /// kaynak–hedef nokta çiftleriyle taşır ve döndürür; `scale`: ölçekler de. İkiden çok çiftte en küçük kareler
    Align {
        ids: Vec<u32>,
        pairs: Vec<[P2; 2]>,
        scale: bool,
        copy: bool,
    },
    /// ilişkili dizi
    Series {
        ids: Vec<u32>,
        path: Option<u32>,
        spec: Spec,
    },
    /// nesnenin içinde olduğu dizi
    SeriesOf {
        id: u32,
    },
    SeriesEdit {
        id: u32,
        spec: Spec,
    },
    /// öğeler bağsız nesne olur
    SeriesBreak {
        id: u32,
    },
    /// `at`'ı çevreleyen sınırı ya da `ids`'teki kapalı nesneleri tarar; sınır açıksa `gaps` döner
    Hatch {
        at: Option<P2>,
        /// sınırın aranacağı kutu (görünen alan)
        #[serde(default)]
        area: Option<[f64; 4]>,
        #[serde(default)]
        visible: Vec<bool>,
        #[serde(default)]
        ids: Vec<u32>,
        style: Fill,
        layer: Option<String>,
        color: Option<i32>,
    },
    HatchEdit {
        ids: Vec<u32>,
        style: Fill,
    },
    Patterns,
    /// kapalı nesneden bulut; `keep`: nesne kalır
    CloudOf {
        ids: Vec<u32>,
        size: f64,
        #[serde(default)]
        keep: bool,
    },
    /// çekilen çizginin değdiği nesneleri orada budar ya da uzatır
    TrimLine {
        path: Vec<P2>,
        extend: bool,
        visible: Vec<bool>,
    },
    /// iki yer arasını çıkarır
    Break {
        id: u32,
        a: P2,
        b: P2,
    },
    Pline {
        ids: Vec<u32>,
        op: Pline,
    },
    /// `from`'un seçilen özelliklerini aktarır
    Match {
        from: u32,
        ids: Vec<u32>,
        what: Vec<Trait>,
    },
    Lock {
        ids: Vec<u32>,
        on: bool,
    },
    Audit {
        #[serde(default)]
        ids: Vec<u32>,
        visible: Vec<bool>,
        tol: f64,
    },
    Clean {
        #[serde(default)]
        ids: Vec<u32>,
        visible: Vec<bool>,
        tol: f64,
        what: Vec<Flaw>,
    },
    /// seçimin tutamakları; `limit`'ten çok nesnede yok
    Grips {
        ids: Vec<u32>,
        limit: usize,
    },
    /// ilk tutamak `to`'ya gelir, ötekiler aynı kadar taşınır
    Grip {
        items: Vec<Held>,
        to: P2,
        #[serde(default)]
        z: Option<f64>,
        #[serde(default)]
        copy: bool,
        /// köşeyi paylaşan komşu parseller de taşınır
        #[serde(default)]
        shared: bool,
    },
    Pick {
        x: f64,
        y: f64,
        max: f64,
        visible: Vec<bool>,
    },
    Window {
        a: P2,
        b: P2,
        /// görünümün dönüklüğü, radyan
        #[serde(default)]
        turn: f64,
        crossing: bool,
        visible: Vec<bool>,
    },
    All {
        visible: Vec<bool>,
    },
    /// tıklamanın adayları ([`Editor::choose`])
    Choose {
        x: f64,
        y: f64,
        max: f64,
        pixel: f64,
        visible: Vec<bool>,
        #[serde(default)]
        selected: Vec<u32>,
        #[serde(default)]
        fill: bool,
        #[serde(default)]
        areas: Vec<String>,
    },
    /// yakalama adayları, sırayla
    Snaps {
        x: f64,
        y: f64,
        max: f64,
        from: Option<P2>,
        visible: Vec<bool>,
        #[serde(default)]
        kinds: Vec<SnapKind>,
        #[serde(default)]
        order: Vec<SnapKind>,
        #[serde(default)]
        only: Option<SnapKind>,
        /// 2B nesnede kot yüzeyden
        #[serde(default)]
        surface: bool,
    },
    /// çitin (kementin) aldığı nesneler
    Fenced {
        fence: Fence,
        mode: FenceMode,
        visible: Vec<bool>,
    },
    /// kapalı nesneden çit
    FenceOf {
        id: u32,
    },
    /// çitle kesmenin önizlemesi: alınan ve kalan parçaların çizgileri
    FencePreview {
        fence: Fence,
        mode: FenceMode,
        visible: Vec<bool>,
    },
    FenceDelete {
        fence: Fence,
        mode: FenceMode,
        visible: Vec<bool>,
    },
    FenceMove {
        fence: Fence,
        mode: FenceMode,
        visible: Vec<bool>,
        d: P2,
        copy: bool,
    },
    /// yazılı sorgu
    Ask {
        text: String,
        visible: Vec<bool>,
        #[serde(default)]
        selection: Vec<u32>,
        #[serde(default)]
        fence: Option<Fence>,
    },
    /// canlı kümeler: ad ve sorgu
    Sets {
        list: Vec<(String, String)>,
    },
    Members {
        name: String,
    },
    /// grup kurar; üye yoksa dağıtır
    Group {
        name: String,
        ids: Vec<u32>,
    },
    Groups,
    /// seçime gruplarını katar
    WithGroups {
        ids: Vec<u32>,
    },
    /// verilenlerin şimdiki halleri: önceki seçime dönüş
    Heirs {
        ids: Vec<u32>,
    },
    /// adı verilen noktanın yeri: x, y, kot
    Named {
        name: String,
    },
    /// yol ekseninde yazılan km'nin yeri; `side`: eksenden sağa, m (`pegax-project`)
    Station {
        at: f64,
        side: f64,
    },
    Snap {
        x: f64,
        y: f64,
        max: f64,
        from: Option<P2>,
        visible: Vec<bool>,
        /// tek seferlik yakalama: yalnız bu tür
        #[serde(default)]
        only: Option<SnapKind>,
    },
    /// seçimin çizgileri: vurgu ve taşıma önizlemesi
    Outline {
        ids: Vec<u32>,
    },
    Info {
        ids: Vec<u32>,
    },
    /// nokta sayısı, katman katman
    Points,
    Add {
        shapes: Vec<Shape>,
        layer: Option<String>,
        color: Option<i32>,
        /// yeni nesnenin çizgi tipi ve kalınlığı; yoksa katmanınki
        linetype: Option<String>,
        lineweight: Option<i32>,
    },
    Delete {
        ids: Vec<u32>,
    },
    Move {
        ids: Vec<u32>,
        d: P2,
        copy: bool,
    },
    Rotate {
        ids: Vec<u32>,
        c: P2,
        deg: f64,
        copy: bool,
    },
    Scale {
        ids: Vec<u32>,
        c: P2,
        k: f64,
        copy: bool,
    },
    Mirror {
        ids: Vec<u32>,
        a: P2,
        b: P2,
        copy: bool,
    },
    Offset {
        id: u32,
        distance: f64,
        side: P2,
        /// verilirse uzaklık bu noktaya kadardır
        #[serde(default)]
        through: Option<P2>,
        /// asıl nesne silinir: paralel taşıma
        #[serde(default)]
        replace: bool,
        /// yeni nesnenin katmanı; yoksa kaynağınki
        #[serde(default)]
        layer: Option<String>,
        #[serde(default = "once")]
        count: usize,
    },
    Trim {
        id: u32,
        x: f64,
        y: f64,
        visible: Vec<bool>,
    },
    Extend {
        id: u32,
        x: f64,
        y: f64,
        visible: Vec<bool>,
    },
    /// `a` ve `b` aynı çoklu çizgi ise bütün köşeleri
    Fillet {
        a: u32,
        pa: P2,
        b: u32,
        pb: P2,
        r: f64,
        /// yuvarlatma yerine pah: iki yandan boy
        #[serde(default)]
        chamfer: Option<P2>,
        /// çoklu çizginin yalnız bu köşesi
        #[serde(default)]
        index: Option<usize>,
    },
    Explode {
        ids: Vec<u32>,
    },
    Join {
        ids: Vec<u32>,
        #[serde(default)]
        tol: f64,
    },
    Split {
        id: u32,
        x: f64,
        y: f64,
    },
    /// köşeyi taşır; `to` yoksa siler
    Vertex {
        id: u32,
        index: usize,
        to: Option<P3>,
        /// köşeyi paylaşan komşu parseller de taşınır
        #[serde(default)]
        shared: bool,
    },
    InsertVertex {
        id: u32,
        x: f64,
        y: f64,
    },
    /// verilen alanlar değişir
    Props {
        ids: Vec<u32>,
        layer: Option<String>,
        color: Option<i32>,
        height: Option<f64>,
        z: Option<f64>,
        text: Option<String>,
        /// çizgi tipi; `ByLayer` katmandan, `ByBlock` bloktan
        #[serde(default)]
        linetype: Option<String>,
        #[serde(default)]
        linetype_scale: Option<f64>,
        /// 1/100 mm; −1 katmandan, −2 bloktan, −3 varsayılan
        #[serde(default)]
        lineweight: Option<i32>,
        /// yüzde; −1 katmandan, −2 bloktan
        #[serde(default)]
        transparency: Option<i32>,
        /// ek veri: boş değer alanı siler
        #[serde(default)]
        data: Vec<(String, String)>,
        /// bağlı etiketin bağını koparıp değiştirir
        #[serde(default)]
        unlink: bool,
    },
    /// kenar uzunluklarını ya da alanı yazar
    Label {
        ids: Vec<u32>,
        area: bool,
        height: f64,
        digits: usize,
        layer: Option<String>,
        /// yazı, nesne değiştikçe yenilenir
        #[serde(default)]
        linked: bool,
        /// alan etiketinin kalıbı ([`Link::form`])
        #[serde(default)]
        form: Option<String>,
    },
    /// kenarı kendine paralel taşıyarak alanı `area` yapar; komşu kenarlar kendi doğrultusunda uzar ya da kısalır
    EdgeArea {
        id: u32,
        index: usize,
        area: f64,
    },
    /// satır × sütun; `d`: sütunun ve satırın adımı
    Array {
        ids: Vec<u32>,
        rows: usize,
        columns: usize,
        d: P2,
    },
    /// köşeden sonraki kenarı yay (çeyrek daire) ya da düz çizgi yapar
    Bend {
        id: u32,
        index: usize,
        arc: bool,
    },
    /// seçimle aynı türde olup `by`'daki özellikleri de eşleşenler
    Similar {
        ids: Vec<u32>,
        visible: Vec<bool>,
        #[serde(default = "Like::usual")]
        by: Vec<Like>,
    },
    /// verilenlerden bu türde olanlar
    Narrow {
        ids: Vec<u32>,
        kind: String,
    },
    /// türü, katmanı ve rengi verilene uyanlar; verilmeyen aranmaz
    Query {
        kind: Option<String>,
        layer: Option<String>,
        color: Option<i32>,
        visible: Vec<bool>,
    },
    /// panoya kopyalar
    Clip {
        ids: Vec<u32>,
    },
    /// panodakilerin çizgileri, yapıştırılacak noktaya göre
    ClipOutline,
    /// panodakileri sol alt köşeleri `at`'a gelecek biçimde ekler
    Paste {
        at: P2,
    },
    RenameLayer {
        name: String,
        to: String,
    },
    RenameLayers {
        list: Vec<[String; 2]>,
    },
    MergeLayers {
        names: Vec<String>,
        to: String,
    },
    /// boş olanları siler
    DeleteLayers {
        names: Vec<String>,
    },
    /// birçok katmanın özelliği, tek adım
    Layers {
        list: Vec<(String, LayerStyle)>,
    },
    /// çizgi tiplerinin genel ölçeği
    LinetypeScale {
        value: f64,
    },
    /// katmanın nesnelerini ötekine taşır, boşalan katmanı siler
    MergeLayer {
        name: String,
        to: String,
    },
    History,
    /// geçmişteki bir hale döner
    Goto {
        revision: u64,
    },
    /// `from`'dan sonraki adımları tek adım yapar
    Merge {
        from: u64,
        done: Done,
    },
    /// katman ekler ya da verilen özelliklerini değiştirir
    Layer {
        name: String,
        #[serde(flatten)]
        style: LayerStyle,
    },
    /// seçili nesnelerin katmanları ([`Document::layers`] sırası)
    LayersOf {
        ids: Vec<u32>,
    },
    Linetypes,
    /// çizim sırası: öne ya da arkaya; `of` verilirse yalnız onun üstüne ya da altına
    Arrange {
        ids: Vec<u32>,
        front: bool,
        of: Option<u32>,
    },
    /// bütün taramaları ya da yazıları öne ya da arkaya
    ArrangeAll {
        what: Order,
        front: bool,
    },
    /// geçici olarak yalnız bunları gösterir ya da bunları gizler
    Veil {
        ids: Vec<u32>,
        only: bool,
    },
    Unveil,
    /// seçimin kutusu: x0, y0, x1, y1
    Extent {
        ids: Vec<u32>,
    },
    /// adında (nokta) ya da yazısında `text` geçenler; öyle başlayanlar önce, en çok `limit` tane
    Find {
        text: String,
        limit: usize,
    },
    /// noktayı içine alan en küçük kapalı çizginin kimliği (ada, parsel)
    Around {
        x: f64,
        y: f64,
    },
    Undo,
    Redo,
}

/// Benzerlikte eşleşecek özellik.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Like {
    Layer,
    Color,
    Linetype,
    /// blok adı
    Block,
    /// nokta kodu
    Code,
}
impl Like {
    fn usual() -> Vec<Like> {
        vec![Like::Layer]
    }
}

/// Çoklu çizgi düzenlemesi.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Pline {
    Reverse,
    /// yayları düz çizgi yapar
    Decurve,
    /// bütün parçalar, ya da `index` köşesinden çıkan
    Width {
        start: f64,
        end: f64,
        #[serde(default)]
        index: Option<usize>,
    },
    /// ardışık çift köşeleri siler
    Clean {
        tol: f64,
    },
    Close,
    Open,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Trait {
    Layer,
    Color,
    Linetype,
    Lineweight,
    /// yazı yüksekliği
    Height,
    /// yazı stili
    Style,
    /// çoklu çizgi genişliği
    Width,
    /// tarama deseni
    Fill,
}
/// Tutulan tutamak.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Held {
    pub id: u32,
    pub kind: GripKind,
    pub index: usize,
}
fn once() -> usize {
    1
}
fn turn() -> f64 {
    360.0
}

/// Birlikte sıralanan nesneler.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Order {
    Hatches,
    Texts,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LayerRow<'a> {
    name: &'a str,
    color: i32,
    visible: bool,
    count: u32,
    locked: bool,
    lineweight: i32,
    linetype: &'a str,
    frozen: bool,
    plot: bool,
    transparency: u8,
    #[serde(skip_serializing_if = "str::is_empty")]
    description: &'a str,
    /// silinmiş: sıra bozulmasın diye listededir
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    gone: bool,
}
/// Değişiklikten sonraki hal.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct State<'a> {
    revision: u64,
    can_undo: bool,
    can_redo: bool,
    /// ekran tamponu baştan alınmalı
    stale: bool,
    /// geçici olarak gizlenen nesne var
    veiled: bool,
    hidden: Hidden,
    layers: Vec<LayerRow<'a>>,
    /// komutun eklediği nesneler
    added: Vec<u32>,
    /// değiştirilemeyip atlanan nesne sayısı
    skipped: usize,
    /// bağı kopan etiket sayısı
    broken: usize,
    /// yaşayan bağlı etiket sayısı
    linked: usize,
    /// canlı kümeler
    sets: Vec<SetRow>,
    groups: usize,
    linetype_scale: f64,
    /// yerinde düzenlenen blok
    opened: Option<String>,
    /// not, bağı kopmuş not
    notes: [usize; 2],
}

/// Vurgulanacak nesnelerin en çok çizilecek noktası.
const OUTLINE: usize = 60_000;

impl Editor {
    pub fn call(&mut self, r: Request) -> Result<Value, Fault> {
        use Request::*;
        let mut skipped = 0;
        // çitin aldığı nesne, geçmişe yazılır
        let mut count = 0;
        let mut done = described(&r);
        let before = self.next;
        self.broken = 0;
        let mut report = Value::Null;
        let added = match r {
            State => vec![],
            Note { job } => {
                let (made, r, name) = self.job(*job)?;
                let Some(name) = name else { return Ok(r) };
                report = r;
                count = made.len();
                done = Some(Done { cmd: name.into(), ..Default::default() });
                made
            }
            Preview { request } => return self.attempt(*request).map(|t| json!(t)),
            Stretch { ids, area, d } => {
                finite(&d)?;
                let mut ids = self.group(&ids);
                skipped = self.unlocked(&mut ids)?;
                self.edit(&ids, |e| stretch(e, &|p| prims::inside(&area, p), d))?
            }
            Align { ids, pairs, scale, copy } => {
                let (t, r) = helmert(&pairs, scale)?;
                report = r;
                self.turned(&ids, &t, copy, &mut skipped)?
            }
            Series { ids, path, spec } => {
                let ids: Vec<u32> = self.group(&ids).into_iter().filter(|i| Some(*i) != path).collect();
                if ids.is_empty() {
                    return Err(Fault::Nothing);
                }
                let list = ids.iter().map(|i| self.entity(*i)).collect::<Result<Vec<_>, _>>()?;
                let along = path.map(|p| self.entity(p)).transpose()?;
                let copies = spec.copies(&list, along.as_ref())?;
                if copies.is_empty() {
                    return Err(Fault::TooLarge);
                }
                let made = self.commit(vec![], &copies.concat())?;
                let copies = made.chunks(ids.len()).map(<[u32]>::to_vec).collect();
                self.series.push(bond::Series { sources: ids, path, spec, copies });
                made
            }
            SeriesOf { id } => {
                let s = self.series_of(id);
                return Ok(json!(s.map(|s| json!({"spec": s.spec, "ids": s.members().collect::<Vec<_>>(), "path": s.path}))));
            }
            SeriesEdit { id, spec } => {
                let k = self.series.iter().position(|s| s.members().any(|i| i == id) && s.all().all(|i| self.alive(i)));
                let k = k.ok_or(Fault::Nothing)?;
                let s = self.series[k].clone();
                let list = s.sources.iter().map(|i| self.entity(*i)).collect::<Result<Vec<_>, _>>()?;
                let along = s.path.map(|p| self.entity(p)).transpose()?;
                let new = spec.copies(&list, along.as_ref())?.concat();
                let old: Vec<u32> = s.copies.concat();
                // eski kayıt yerinde kalır: geri alınınca yeniden geçerlidir
                let kept = self.series.remove(k);
                let made = self.replace(old, &new);
                self.series.insert(k, kept);
                let made = made?;
                let copies = made.chunks(s.sources.len()).map(<[u32]>::to_vec).collect();
                self.series.push(bond::Series { spec, copies, ..s });
                made
            }
            SeriesBreak { id } => {
                let k = self.series.iter().position(|s| s.members().any(|i| i == id) && s.all().all(|i| self.alive(i)));
                let k = k.ok_or(Fault::Nothing)?;
                let kept = self.series.remove(k);
                let made = self.edit(&kept.sources[..1], |_| true);
                self.series.insert(k, kept);
                made?
            }
            Hatch { at, area, visible, ids, style, layer, color } => {
                if !style.is_valid() {
                    return Err(Fault::Invalid);
                }
                let (mut out, mut bounds) = (vec![], vec![]);
                if let Some(p) = at {
                    finite(&p)?;
                    let area = area.unwrap_or([f64::NEG_INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY]);
                    match self.boundary(p, &area, &visible) {
                        Ok((_, b)) => bounds.push(b),
                        Err(gaps) => return Ok(json!({"gaps": gaps.as_chunks::<2>().0})),
                    }
                } else {
                    let ids = self.group(&ids);
                    bounds.extend(ids.iter().map(|i| Bound { sources: vec![*i], seed: None }));
                }
                let n = bounds.len();
                bounds.retain(|b| match self.fill_from(&style, b) {
                    Ok(mut e) => {
                        e.layer = Some(layer.clone().unwrap_or_else(|| "0".into()));
                        e.color = color.unwrap_or(256);
                        out.push(e);
                        true
                    }
                    Err(_) => false,
                });
                if out.is_empty() {
                    return Err(if n == 0 { Fault::Nothing } else { Fault::Unsupported });
                }
                skipped = n - out.len();
                let made = self.commit(vec![], &out)?;
                self.fills.extend(made.iter().copied().zip(bounds));
                made
            }
            HatchEdit { mut ids, style } => {
                if !style.is_valid() {
                    return Err(Fault::Invalid);
                }
                skipped = self.unlocked(&mut ids)?;
                self.edit(&ids, |e| {
                    let h = e.hatch.as_mut().filter(|_| e.kind == Kind::Hatch);
                    h.map(|h| style.apply(h)).is_some()
                })?
            }
            Patterns => return Ok(json!(std::iter::once("SOLID").chain(crate::PATTERNS.iter().map(|p| p.0)).collect::<Vec<_>>())),
            CloudOf { ids, size, keep } => {
                let mut ids = self.group(&ids);
                if !keep {
                    skipped = self.unlocked(&mut ids)?;
                }
                let (mut old, mut new) = (vec![], vec![]);
                for id in &ids {
                    let e = self.entity(*id)?;
                    let base = cloud::ring_of(&e).map(|r| r.1).or_else(|| bond::ring(&e));
                    if let Some(c) = base.and_then(|r| cloud::cloud(&r, size, &e.like(Kind::LwPolyline, vec![0.0], vec![1]))) {
                        old.push(*id);
                        new.push(c);
                    }
                }
                if new.is_empty() {
                    return Err(Fault::Unsupported);
                }
                if keep {
                    self.commit(vec![], &new)?
                } else {
                    self.replace(old, &new)?
                }
            }
            TrimLine { path, extend, visible } => {
                finite(path.as_flattened())?;
                let (made, n) = self.trim_line(&path, extend, &visible)?;
                count = n;
                made
            }
            Break { id, a, b } => {
                let e = self.entity(id)?;
                self.replace(vec![id], &ops::split_between(&e, a, b)?)?
            }
            Pline { mut ids, op } => {
                skipped = self.unlocked(&mut ids)?;
                let n = ids.len();
                let made = self.edit(&ids, |e| pline(e, op))?;
                skipped += n - made.len();
                made
            }
            Match { from, mut ids, what } => {
                let s = self.entity(from)?;
                ids.retain(|i| *i != from);
                skipped = self.unlocked(&mut ids)?;
                self.edit(&ids, |e| alike(e, &s, &what))?
            }
            Lock { ids, on } => {
                self.unlocking = true;
                let made = self.edit(&ids, |e| {
                    let was = e.flags;
                    e.flags = if on { was | FLAG_LOCKED } else { was & !FLAG_LOCKED };
                    e.flags != was
                });
                self.unlocking = false;
                made?
            }
            Audit { ids, visible, tol } => return Ok(json!(self.audit(&ids, &visible, tol)?)),
            Clean { ids, visible, tol, what } => {
                let a = self.audit(&ids, &visible, tol)?;
                let on = |f, n: usize| if what.contains(&f) { n } else { 0 };
                count = on(Flaw::Zero, a.zero.len())
                    + on(Flaw::Twin, a.twins.len())
                    + on(Flaw::Overlap, a.overlaps.len())
                    + on(Flaw::Vertex, a.vertices.len());
                self.clean(&a, &what, tol)?
            }
            Grips { ids, limit } => {
                let ids = self.group(&ids);
                if ids.len() > limit {
                    return Ok(json!([]));
                }
                let mut out = vec![];
                for id in ids {
                    let locked = self.locked(id);
                    if let Some(p) = self.note_grips(id) {
                        let row = |(k, p)| json!({"id": id, "kind": GripKind::Vertex, "index": k, "p": p, "locked": locked});
                        out.extend(p.iter().enumerate().map(row));
                        continue;
                    }
                    for g in grips(&self.entity(id)?) {
                        out.push(json!({"id": id, "kind": g.kind, "index": g.index, "p": g.p, "locked": locked}));
                    }
                }
                return Ok(json!(out));
            }
            Grip { items, to, z, copy, shared } => self.hold(&items, to, z, copy, shared)?,
            Pick { x, y, max, visible } => return Ok(json!(self.pick([x, y], max, &visible))),
            Window { a, b, turn, crossing, visible } => {
                let free = self.free(&visible);
                return Ok(json!(self.window_turned(a, b, turn, crossing, &free)));
            }
            All { visible } => {
                let free = self.free(&visible);
                return Ok(json!(self.window([f64::NEG_INFINITY; 2], [f64::INFINITY; 2], false, &free)));
            }
            Snap { x, y, max, from, visible, only } => {
                return Ok(json!(self.snap([x, y], &Seek { max, from, visible: &visible, only, ..Default::default() })))
            }
            Snaps { x, y, max, from, visible, kinds, order, only, surface: _ } => {
                return Ok(json!(self.snaps([x, y], &Seek { max, from, visible: &visible, kinds: &kinds, order: &order, only })))
            }
            Choose { x, y, max, pixel, visible, selected, fill, areas } => {
                return Ok(json!(self.choose([x, y], &Aim { max, pixel, visible: &visible, selected: &selected, fill, areas: &areas })))
            }
            Fenced { fence, mode, visible } => {
                let r = Region::of(&fence).ok_or(Fault::Invalid)?;
                let free = self.free(&visible);
                return Ok(json!(self.fenced(&r, mode, &free)));
            }
            FenceOf { id } => return Ok(json!(self.fence_of(id).ok_or(Fault::Unsupported)?)),
            FencePreview { fence, mode, visible } => {
                let t = self.take(&fence, mode, &visible)?;
                return Ok(
                    json!({"parts": self.lines_of(&t.parts), "rest": self.lines_of(&t.rest), "count": t.ids.len(), "cut": t.cut, "whole": t.whole}),
                );
            }
            FenceDelete { fence, mode, visible } => {
                let t = self.take(&fence, mode, &visible)?;
                count = t.ids.len();
                self.fence_delete(t)?
            }
            FenceMove { fence, mode, visible, d, copy } => {
                let t = self.take(&fence, mode, &visible)?;
                count = t.ids.len();
                self.fence_move(t, d, copy)?
            }
            Ask { text, visible, selection, fence } => {
                let free = self.free(&visible);
                let scope = Scope { selection: &selection, fence: fence.as_ref() };
                return Ok(match crate::Query::parse(&text).and_then(|q| self.ask(&q, &scope, &free)) {
                    Ok(ids) => json!({"ids": ids}),
                    Err(m) => json!({"error": m}),
                });
            }
            Sets { list } => {
                self.set_live(&list);
                return Ok(json!(self.sets()));
            }
            Members { name } => return Ok(json!(self.members(&name))),
            Group { name, ids } => {
                self.set_group(&name, &ids)?;
                vec![]
            }
            Groups => return Ok(json!(self.shown_groups())),
            WithGroups { ids } => return Ok(json!(self.with_groups(ids))),
            Heirs { ids } => return Ok(json!(self.heirs(&ids))),
            Named { name } => {
                let id = self.point_named(&name).ok_or(Fault::Nothing)?;
                let f = self.doc.entities.get(id as usize).f();
                return Ok(json!([f[0], f[1], if f[2].is_nan() { 0.0 } else { f[2] }]));
            }
            // yolu olan çalışma yanıtlar
            Station { .. } => return Err(Fault::Unsupported),
            Outline { ids } => return Ok(json!(self.outline(&ids))),
            Info { ids } => return Ok(self.info(&ids)),
            Points => return Ok(json!(self.points())),
            LayersOf { ids } => {
                let of = self.layer_index();
                let list: BTreeSet<usize> =
                    ids.iter().filter(|i| self.alive(**i)).map(|i| of(self.doc.entities.get(*i as usize).layer())).collect();
                return Ok(json!(list));
            }
            Extent { ids } => {
                self.prepare();
                let b = ids.iter().filter(|i| self.alive(**i)).fold(prims::EMPTY, |mut b, i| {
                    let q = *self.index.get(*i);
                    prims::put(&mut b, [q[0], q[1]]);
                    prims::put(&mut b, [q[2], q[3]]);
                    b
                });
                return Ok(if b[0] <= b[2] { json!(b) } else { Value::Null });
            }
            Linetypes => return Ok(json!(self.linetypes())),
            Find { text, limit } => return Ok(self.find(&text, limit)),
            Around { x, y } => {
                return Ok(json!(self.around([x, y], &[])));
            }
            Add { shapes, layer, color, linetype, lineweight } => {
                if let Some(l) = &linetype {
                    self.define(l)?;
                }
                if lineweight.is_some_and(|w| !(-3..=-1).contains(&w) && !crate::LINEWEIGHTS.contains(&w)) {
                    return Err(Fault::Invalid);
                }
                let resolved = |s: &Shape| match s {
                    Shape::Tangent { a, pa, b, pb, r } => self.tangent((*a, *pa), (*b, *pb), *r),
                    s => Ok(s.clone()),
                };
                let of = |s| {
                    let mut e = shape(&resolved(s)?, layer.as_deref(), color)?;
                    e.linetype = linetype.clone().filter(|l| !l.eq_ignore_ascii_case("bylayer"));
                    e.lineweight = lineweight.filter(|w| *w != -1);
                    Ok(e)
                };
                let list = shapes.iter().map(of).collect::<Result<Vec<_>, _>>()?;
                self.commit(vec![], &list)?
            }
            Delete { ids } => {
                let mut ids = self.group(&ids);
                skipped = self.unlocked(&mut ids)?;
                self.commit_bound(ids, &[], &[], Bind::Remove)?
            }
            Move { ids, d, copy } => self.turned(&ids, &Affine::translate(d[0], d[1]), copy, &mut skipped)?,
            Rotate { ids, c, deg, copy } => self.turned(&ids, &about(c, Affine::rotate(deg)), copy, &mut skipped)?,
            Scale { ids, c, k, copy } => {
                if k <= 0.0 {
                    return Err(Fault::Invalid);
                }
                self.turned(&ids, &about(c, Affine::scaling(k, k)), copy, &mut skipped)?
            }
            Mirror { ids, a, b, copy } => {
                let l = dist(a, b);
                if l < 1e-9 {
                    return Err(Fault::Invalid);
                }
                let (ux, uy) = ((b[0] - a[0]) / l, (b[1] - a[1]) / l);
                let (p, q) = (ux * ux - uy * uy, 2.0 * ux * uy);
                self.turned(&ids, &about(a, Affine { a: p, b: q, c: q, d: -p, e: 0.0, f: 0.0 }), copy, &mut skipped)?
            }
            Offset { id, distance, side, through, replace, layer, count: times } => {
                let mut e = self.entity(id)?;
                if !crate::flatten(&mut e) {
                    return Err(Fault::Unsupported);
                }
                finite(&[distance, side[0], side[1]])?;
                if times == 0 || times > 1000 {
                    return Err(Fault::Invalid);
                }
                let side = through.unwrap_or(side);
                let s = Smooth::of(&e);
                let t = Track::of(&e);
                let (left, near) = match (&s, &t) {
                    (Some(s), _) => (s.left(side), s.nearest(side).1),
                    (_, Some(t)) => (left_of(t, side), t.nearest(side).1),
                    _ => return Err(Fault::Unsupported),
                };
                let d = if through.is_some() { near } else { distance.abs() } * if left { 1.0 } else { -1.0 };
                let mut out = vec![];
                for k in 1..=times {
                    let d = d * k as f64;
                    let mut o = match (&s, &t) {
                        (Some(s), _) => s.offset(d, &e)?,
                        (_, Some(t)) => t.offset(d).ok_or(Fault::TooLarge)?.entity(&e),
                        _ => return Err(Fault::Unsupported),
                    };
                    if let Some(l) = &layer {
                        o.layer = Some(l.clone());
                    }
                    out.push(o);
                }
                if replace {
                    self.replace(vec![id], &out)?
                } else {
                    self.commit(vec![], &out)?
                }
            }
            Trim { id, x, y, visible } => {
                let e = self.entity(id)?;
                self.prepare();
                let b = *self.index.get(id);
                let others = self.others(id, &b, &visible);
                self.replace(vec![id], &ops::trim(&e, [x, y], &others)?)?
            }
            Extend { id, x, y, visible } => {
                let e = self.entity(id)?;
                let others = self.others(id, &[f64::NEG_INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY], &visible);
                self.replace(vec![id], &[ops::extend(&e, [x, y], &others)?])?
            }
            Fillet { a, pa, b, pb, r, chamfer, index } => {
                let [p, q] = chamfer.unwrap_or([r; 2]);
                finite(&[r, p, q])?;
                if r < 0.0 || p < 0.0 || q < 0.0 {
                    return Err(Fault::Invalid);
                }
                let cut = if chamfer.is_some() { ops::Cut::Chamfer(p, q) } else { ops::Cut::Round(r) };
                let x = self.entity(a)?;
                if a == b {
                    self.replace(vec![a], &[ops::cut_corners(&x, cut, index)?])?
                } else {
                    let y = self.entity(b)?;
                    let lines = [&x, &y].iter().all(|e| ops::to_track(e).is_some_and(|t| matches!(t.els[..], [El::Seg(..)])));
                    let made =
                        if lines && chamfer.is_none() { ops::fillet(&x, pa, &y, pb, r)? } else { ops::corner_of(&x, pa, &y, pb, cut)? };
                    self.replace(vec![a, b], &made)?
                }
            }
            Explode { ids } => {
                let mut ids = self.group(&ids);
                let locked = self.unlocked(&mut ids)?;
                let (mut done, mut out) = (vec![], vec![]);
                for id in &ids {
                    let mut e = self.entity(*id)?;
                    // blok gidince özniteliği düz yazıdır
                    let r = if e.tag.take().is_some() {
                        e.kind = Kind::Text;
                        Ok(vec![e])
                    } else {
                        ops::explode(&self.doc, &e)
                    };
                    if let Ok(parts) = r {
                        done.push(*id);
                        out.extend(parts);
                    }
                }
                skipped = locked + ids.len() - done.len();
                if done.is_empty() {
                    return Err(if ids.is_empty() { Fault::Nothing } else { Fault::Unsupported });
                }
                self.commit(done, &out)?
            }
            Join { mut ids, tol } => {
                finite(&[tol])?;
                let locked = self.unlocked(&mut ids)?;
                let list = ids.iter().map(|i| self.entity(*i)).collect::<Result<Vec<_>, _>>()?;
                let made = ops::join(&list, tol)?;
                let used: Vec<u32> = made.iter().flat_map(|m| m.1.iter().map(|k| ids[*k])).collect();
                skipped = locked + ids.len() - used.len();
                self.commit(used, &made.into_iter().map(|m| m.0).collect::<Vec<_>>())?
            }
            Split { id, x, y } => {
                let e = self.entity(id)?;
                self.replace(vec![id], &ops::split(&e, [x, y])?)?
            }
            Vertex { id, index, to, shared } => {
                if let Some(p) = to {
                    finite(&p)?;
                }
                if let (Some(p), true) = (to, shared) {
                    let mut e = self.entity(id)?;
                    crate::flatten(&mut e);
                    if let Some(q) = vertices(&e).get(index).filter(|q| q[2] == p[2]) {
                        let made = self.share(id, [q[0], q[1]], [p[0], p[1]])?;
                        self.describe(done.unwrap_or_default());
                        return Ok(self.answer(made, 0, report));
                    }
                }
                self.edit(&[id], |e| vertex(e, index, to))?
            }
            InsertVertex { id, x, y } => self.edit(&[id], |e| insert_vertex(e, [x, y]))?,
            Props { mut ids, layer, color, height, z, text, linetype, linetype_scale, lineweight, transparency, data, unlink } => {
                skipped = self.unlocked(&mut ids)?;
                finite(&[height.unwrap_or(1.0), z.unwrap_or(0.0), linetype_scale.unwrap_or(1.0)])?;
                if let Some(l) = &linetype {
                    self.define(l)?;
                }
                // DWG'de bir değer 255 bayttır; ad ile değer `=` ile ayrılır
                let named = |d: &(String, String)| {
                    let clean = |s: &str| !s.chars().any(char::is_control);
                    !d.0.trim().is_empty()
                        && !d.0.contains(['=', '{', '}', '[', ']'])
                        && clean(&d.0)
                        && clean(&d.1)
                        && d.0.chars().count() <= 40
                        && d.1.chars().count() <= 200
                };
                if height.is_some_and(|h| h <= 0.0)
                    || linetype_scale.is_some_and(|s| s <= 1e-9)
                    || lineweight.is_some_and(|w| !(-3..=-1).contains(&w) && !crate::LINEWEIGHTS.contains(&w))
                    || transparency.is_some_and(|t| !(-2..=90).contains(&t))
                    || !data.iter().all(named)
                {
                    return Err(Fault::Invalid);
                }
                // eski nesnenin bağı geri konur: geri alınca yazı yeniden bağlıdır
                let cut: Vec<_> = ids.iter().filter(|_| unlink).filter_map(|i| Some((*i, self.links.remove(i)?))).collect();
                let done = self.edit(&ids, |e| {
                    let before = e.clone();
                    let is_text = matches!(e.kind, Kind::Text | Kind::Attrib | Kind::MText);
                    if let Some(l) = &layer {
                        e.layer = Some(l.clone());
                    }
                    if let Some(c) = color {
                        (e.color, e.true_color) = (c, None);
                    }
                    if let (Some(h), true) = (height, is_text) {
                        e.f[3] = h;
                    }
                    if let (Some(s), true) = (&text, is_text) {
                        e.s = vec![Some(if e.kind == Kind::MText { s.replace('\n', "\\P") } else { s.replace('\n', " ") })];
                    }
                    if let Some(z) = z {
                        set_z(e, z);
                    }
                    if let Some(l) = &linetype {
                        e.linetype = Some(l.clone()).filter(|l| !l.eq_ignore_ascii_case("bylayer"));
                    }
                    e.linetype_scale = linetype_scale.unwrap_or(e.linetype_scale);
                    if let Some(w) = lineweight {
                        e.lineweight = Some(w).filter(|w| *w != -1);
                    }
                    if let Some(t) = transparency {
                        e.transparency = match t {
                            -1 => None,
                            -2 => Some(BY_BLOCK),
                            t => Some(t as i8),
                        };
                    }
                    for (name, value) in &data {
                        let (name, value) = (name.trim(), value.trim());
                        let at = e.data.iter().position(|d| crate::fold(&d.0) == crate::fold(name));
                        match (at, value.is_empty()) {
                            (Some(k), true) => drop(e.data.remove(k)),
                            (Some(k), false) => e.data[k].1 = value.to_owned(),
                            (None, true) => {}
                            (None, false) => e.data.push((name.to_owned(), value.to_owned())),
                        }
                    }
                    *e != before || unlink
                });
                self.links.extend(cut);
                done?
            }
            EdgeArea { id, index, area } => {
                let e = crate::area::edge_to(&self.entity(id)?, index, area)?;
                report = json!({"area": Track::of(&e).map(|t| t.area().abs())});
                self.replace(vec![id], &[e])?
            }
            Label { ids, area, height, digits, layer, linked, form } => {
                let form = form.filter(|f| area && !f.trim().is_empty());
                if form.as_ref().is_some_and(|f| f.chars().count() > 200 || f.chars().any(char::is_control)) {
                    return Err(Fault::Invalid);
                }
                if height.is_nan() || height <= 0.0 {
                    return Err(Fault::Invalid);
                }
                let (mut out, mut links) = (vec![], vec![]);
                for id in &ids {
                    let mut e = self.entity(*id)?;
                    if crate::flatten(&mut e) {
                        if let Some(t) = Track::of(&e) {
                            let n = out.len();
                            labels(&t, area, height, digits.min(6), &mut out);
                            if let Some(f) = &form {
                                let facts = crate::link::Facts {
                                    source: &e,
                                    track: Some(&t),
                                    edge: None,
                                    name: None,
                                    outside: &self.outside,
                                    digits: digits.min(6),
                                };
                                let s = crate::link::fill(f, &facts);
                                out[n..].iter_mut().for_each(|l| l.s = vec![Some(s.clone())]);
                            }
                            let shows = |k| if area { Shows::Area } else { Shows::Length(k) };
                            links
                                .extend((0..out.len() - n).map(|k| Link { form: form.clone(), ..Link::new(*id, shows(k), digits.min(6)) }));
                        }
                    }
                }
                out.iter_mut().for_each(|e| e.layer = Some(layer.clone().unwrap_or_else(|| "0".into())));
                if out.is_empty() {
                    return Err(Fault::Unsupported);
                }
                let made = self.commit(vec![], &out)?;
                if linked {
                    self.links.extend(made.iter().copied().zip(links));
                }
                made
            }
            Array { ids, rows, columns, d } => {
                finite(&d)?;
                let ids = self.group(&ids);
                if ids.is_empty() {
                    return Err(Fault::Nothing);
                }
                if rows * columns < 2 || rows.saturating_mul(columns).saturating_mul(ids.len()) > ARRAY {
                    return Err(Fault::Invalid);
                }
                let from = self.revision();
                let mut made = vec![];
                for k in 1..rows * columns {
                    let t = Affine::translate(d[0] * (k % columns) as f64, d[1] * (k / columns) as f64);
                    let r = self.transform(&ids, &t, true);
                    if r.is_err() && k > 1 {
                        self.go_to(from);
                    }
                    let (a, n) = r?;
                    skipped = n;
                    made.extend(a);
                }
                self.merge(from, Done::default());
                made
            }
            Bend { id, index, arc } => self.edit(&[id], |e| bend(e, index, arc))?,
            Similar { ids, visible, by } => {
                let t = &self.doc.entities;
                let of = |i: u32| {
                    let e = t.get(i as usize);
                    let on = |l| by.contains(&l);
                    let text = |on: bool, k: usize| if on { e.str(k).unwrap_or("").trim().to_uppercase() } else { String::new() };
                    (
                        e.kind(),
                        on(Like::Layer).then(|| e.layer()),
                        on(Like::Color).then(|| (e.color(), e.true_color())),
                        on(Like::Linetype).then(|| e.linetype()),
                        text(on(Like::Block) && e.kind() == Kind::Insert, 0),
                        text(on(Like::Code) && e.kind() == Kind::Point, 1),
                    )
                };
                let like: std::collections::HashSet<_> = ids.iter().filter(|i| self.alive(**i)).map(|i| of(*i)).collect();
                let kinds: std::collections::HashSet<Kind> = like.iter().map(|l| l.0).collect();
                let fits = |i: &u32| kinds.contains(&t.get(*i as usize).kind()) && like.contains(&of(*i));
                return Ok(json!(self.on_layers(&self.free(&visible)).into_iter().filter(fits).collect::<Vec<_>>()));
            }
            Narrow { ids, kind } => {
                let on = |i: &u32| self.alive(*i) && type_of(&self.doc.entities.get(*i as usize)) == kind;
                return Ok(json!(ids.into_iter().filter(on).collect::<Vec<_>>()));
            }
            Query { kind, layer, color, visible } => {
                let on = |i: &u32| {
                    let e = self.doc.entities.get(*i as usize);
                    kind.as_ref().is_none_or(|k| type_of(&e) == *k)
                        && layer.as_ref().is_none_or(|l| self.doc.name(e.layer()).unwrap_or("0").to_uppercase() == l.to_uppercase())
                        && color.is_none_or(|c| e.color() == c)
                };
                return Ok(json!(self.on_layers(&self.free(&visible)).into_iter().filter(on).collect::<Vec<_>>()));
            }
            Clip { ids } => {
                self.prepare();
                let ids = self.group(&ids);
                if ids.is_empty() {
                    return Err(Fault::Nothing);
                }
                let corner = ids
                    .iter()
                    .map(|i| self.index.get(*i))
                    .filter(|b| b[0] <= b[2])
                    .fold([f64::INFINITY; 2], |c, b| [c[0].min(b[0]), c[1].min(b[1])]);
                let list = ids.iter().map(|i| self.entity(*i)).collect::<Result<Vec<_>, _>>()?;
                let n = list.len();
                *CLIP.lock().unwrap_or_else(|e| e.into_inner()) = (list, if corner[0].is_finite() { corner } else { [0.0; 2] });
                return Ok(json!(n));
            }
            ClipOutline => {
                let (list, at) = CLIP.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let mut d = pegax_model::Document::default();
                list.iter().for_each(|e| {
                    d.push(e);
                });
                let ids: Vec<u32> = (0..list.len() as u32).collect();
                let mut lines = Editor::new(d).0.outline(&ids);
                lines.iter_mut().flatten().for_each(|p| *p = [p[0] - at[0], p[1] - at[1]]);
                return Ok(json!(lines));
            }
            Paste { at } => {
                finite(&at)?;
                let (mut list, from) = CLIP.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let n = list.len();
                let t = Affine::translate(at[0] - from[0], at[1] - from[1]);
                // başka çizimin bloğu burada yoktur
                let known = |e: &Entity| {
                    e.kind != Kind::Insert || e.s.first().and_then(|s| s.as_deref()).is_some_and(|s| self.doc.block(s).is_some())
                };
                list.retain(|e| known(e) && e.tag.is_none());
                list.retain_mut(|e| crate::transform(e, &t));
                skipped = n - list.len();
                self.commit(vec![], &list)?
            }
            RenameLayer { name, to } => {
                self.rename_layer(&name, &to)?;
                vec![]
            }
            RenameLayers { list } => {
                self.rename_layers(&list)?;
                vec![]
            }
            MergeLayer { name, to } => {
                report = self.merge_report(&[name], &to)?;
                vec![]
            }
            MergeLayers { names, to } => {
                report = self.merge_report(&names, &to)?;
                vec![]
            }
            DeleteLayers { names } => {
                report = json!({"kept": self.delete_layers(&names)?});
                vec![]
            }
            Layers { list } => {
                self.set_layers(&list)?;
                vec![]
            }
            LinetypeScale { value } => {
                self.set_linetype_scale(value)?;
                vec![]
            }
            History => {
                let (steps, at) = self.history();
                return Ok(json!({"steps": steps, "at": at, "first": if self.restored { self.steps[0].id } else { 0 }}));
            }
            Goto { revision } => {
                if !self.go_to(revision) {
                    return Err(Fault::Nothing);
                }
                vec![]
            }
            Merge { from, done } => {
                self.merge(from, done);
                vec![]
            }
            Layer { name, style } => {
                self.set_layer(&name, &style)?;
                vec![]
            }
            Arrange { mut ids, front, of } => {
                skipped = self.unlocked(&mut ids)?;
                self.arrange(&ids, front, of)?
            }
            ArrangeAll { what, front } => {
                let of = |e: &pegax_model::EntRef| match what {
                    Order::Hatches => matches!(e.kind(), Kind::Hatch | Kind::Solid | Kind::Trace),
                    Order::Texts => matches!(e.kind(), Kind::Text | Kind::MText),
                };
                let t = &self.doc.entities;
                let mut ids: Vec<u32> = (0..t.len()).filter(|i| of(&t.get(*i)) && self.alive(*i as u32)).map(|i| i as u32).collect();
                skipped = self.unlocked(&mut ids)?;
                self.arrange(&ids, front, None)?
            }
            Veil { ids, only } => {
                self.veil(&ids, only);
                vec![]
            }
            Unveil => {
                self.unveil();
                vec![]
            }
            Undo => {
                self.undo();
                vec![]
            }
            Redo => {
                self.redo();
                vec![]
            }
        };
        if let Some(mut d) = done.filter(|_| self.next != before) {
            if matches!(&d.cmd[..], "add" | "label" | "array" | "paste" | "hatch") {
                d.count = added.len();
            }
            if count > 0 {
                d.count = count;
            }
            self.describe(d);
        }
        Ok(self.answer(added, skipped, report))
    }
    /// Denenirken özet çıkarılmaz: her fare hareketinde bütün katmanlar sayılmasın.
    fn answer(&mut self, added: Vec<u32>, skipped: usize, report: Value) -> Value {
        if self.trying {
            return json!({"added": added.len(), "skipped": skipped, "report": report});
        }
        let mut v = self.state(added, skipped);
        if !report.is_null() {
            v["report"] = report;
        }
        v
    }

    /// Değişiklikten sonra arayüzün bilmesi gerekenler.
    pub fn state(&mut self, added: Vec<u32>, skipped: usize) -> Value {
        let sets = self.sets();
        let rows = self.doc.layers.iter().zip(self.counts());
        json!(State {
            revision: self.revision(),
            can_undo: self.at > self.restored as usize,
            can_redo: self.at < self.steps.len(),
            stale: self.stale,
            veiled: self.is_veiled(),
            hidden: self.hidden(),
            layers: rows
                .map(|(l, count)| LayerRow {
                    name: &l.name,
                    color: l.color,
                    visible: l.visible,
                    count,
                    locked: l.locked,
                    lineweight: l.saved.lineweight,
                    linetype: l.linetype.as_deref().filter(|t| !t.is_empty()).unwrap_or("Continuous"),
                    frozen: l.more.frozen,
                    plot: !l.more.no_plot,
                    transparency: l.more.transparency,
                    description: &l.more.description,
                    gone: l.more.gone,
                })
                .collect(),
            added,
            skipped,
            broken: self.broken,
            linked: self.links().len(),
            groups: self.groups().len(),
            linetype_scale: self.doc.linetype_scale,
            sets,
            opened: self.opened().map(str::to_owned),
            notes: {
                let n = self.notes();
                [n.len(), n.values().filter(|n| n.broken).count()]
            },
        })
    }

    /// İki nesneye teğet, `r` yarıçaplı daire: merkezi, ikisinin `r` uzaktaki paralellerinin tıklanan yerlere yakın kesişimi.
    fn tangent(&self, a: (u32, P2), b: (u32, P2), r: f64) -> Result<Shape, Fault> {
        finite(&[r])?;
        if r <= 0.0 {
            return Err(Fault::Invalid);
        }
        let pick = |(id, p): (u32, P2)| -> Result<(El, f64), Fault> {
            let t = ops::to_track(&self.entity(id)?).ok_or(Fault::Unsupported)?;
            Ok((t.els[(t.nearest(p).0 as usize).min(t.els.len() - 1)], t.z[0]))
        };
        let ((x, z), (y, _)) = (pick(a)?, pick(b)?);
        // yayda içeriden de değebilir: yarıçaptan büyük dairenin merkezi öteki yandadır
        let shifted = |e: &El| -> Vec<El> {
            match e {
                El::Seg(..) => {
                    let t = Track { els: vec![*e], closed: false, z: vec![0.0; 2], w: vec![] };
                    [r, -r].iter().filter_map(|d| t.offset(*d)).map(|t| t.els[0]).collect()
                }
                El::Arc(k) => [k.r + r, (k.r - r).abs()]
                    .iter()
                    .filter(|r| **r > 1e-12)
                    .map(|r| El::Arc(prims::Arc { r: *r, start: 0.0, sweep: std::f64::consts::TAU, ..*k }))
                    .collect(),
            }
        };
        // dairenin değdiği yer: taşıyan doğru ya da çember üzerinde
        let foot = |e: &El, c: P2| match e {
            El::Seg(p, q) => {
                let (l, d) = (dist(*p, *q), [q[0] - p[0], q[1] - p[1]]);
                prims::lerp(*p, *q, ((c[0] - p[0]) * d[0] + (c[1] - p[1]) * d[1]) / (l * l))
            }
            El::Arc(k) => {
                let l = dist(k.c, c).max(1e-300);
                let s = if (l - (k.r - r).abs()).abs() < (l - k.r - r).abs() && k.r < r { -k.r / l } else { k.r / l };
                [k.c[0] + (c[0] - k.c[0]) * s, k.c[1] + (c[1] - k.c[1]) * s]
            }
        };
        let (px, py) = (shifted(&x), shifted(&y));
        let all = px.iter().flat_map(|p| py.iter().flat_map(move |q| p.meets(q).into_iter().map(move |m| p.at(m.0))));
        let far = |c: &P2| dist(foot(&x, *c), a.1) + dist(foot(&y, *c), b.1);
        let c = all.min_by(|p, q| far(p).total_cmp(&far(q))).ok_or(Fault::NoIntersection)?;
        Ok(Shape::Circle { c, r, z })
    }
    /// Tutamakları sürükler.
    fn hold(&mut self, items: &[Held], to: P2, z: Option<f64>, copy: bool, shared: bool) -> Result<Vec<u32>, Fault> {
        finite(&to)?;
        let at = |s: &Self, h: &Held| -> Result<P3, Fault> {
            if let Some(p) = s.note_grips(h.id) {
                return p.get(h.index).copied().ok_or(Fault::Nothing);
            }
            let list = grips(&s.entity(h.id)?);
            list.into_iter().find(|g| g.kind == h.kind && g.index == h.index).map(|g| g.p).ok_or(Fault::Nothing)
        };
        let from = at(self, items.first().ok_or(Fault::Nothing)?)?;
        if let ([h], false) = (items, copy) {
            if self.note_grips(h.id).is_some() {
                return self.drag_note(h.id, h.index, to);
            }
        }
        let d = [to[0] - from[0], to[1] - from[1]];
        let mut by: BTreeMap<u32, Vec<(Held, P3)>> = BTreeMap::new();
        for h in items {
            by.entry(h.id).or_default().push((*h, at(self, h)?));
        }
        if shared && !copy && z.is_none_or(|z| z == from[2]) {
            // tek köşe ya da tek kenar; aynı yerdeki tutamaklar birdir
            let one = items.iter().all(|h| at(self, h).is_ok_and(|p| dist([p[0], p[1]], [from[0], from[1]]) <= crate::stretch::SHARED));
            let e = self.entity(items[0].id)?;
            let ring = matches!(e.kind, Kind::LwPolyline | Kind::Polyline) && cloud::ring_of(&e).is_none();
            if one && ring && ops::to_track(&e).is_some_and(|t| t.closed) {
                if items[0].kind == GripKind::Vertex {
                    return self.share(items[0].id, [from[0], from[1]], to);
                }
                let mut e = e;
                crate::flatten(&mut e);
                let v = vertices(&e);
                let (a, b) = (v[items[0].index], v[(items[0].index + 1) % v.len()]);
                let straight = Track::of(&e).is_some_and(|t| t.els.len() == v.len() && matches!(t.els[items[0].index], El::Seg(..)));
                if straight {
                    let start = self.revision();
                    let made = self.share(items[0].id, [a[0], a[1]], [a[0] + d[0], a[1] + d[1]])?;
                    let next = made.iter().copied().find(|i| {
                        self.entity(*i)
                            .is_ok_and(|e| vertices(&e).iter().any(|p| dist([p[0], p[1]], [b[0], b[1]]) <= crate::stretch::SHARED))
                    });
                    if let Some(id) = next {
                        self.share(id, [b[0], b[1]], [b[0] + d[0], b[1] + d[1]])?;
                    }
                    self.merge(start, Done::default());
                    let last = self.steps[self.at - 1].added.clone();
                    return Ok(last.into_iter().filter(|i| self.alive(*i)).collect());
                }
            }
        }
        let mut ids: Vec<u32> = by.keys().copied().collect();
        if !copy {
            self.unlocked(&mut ids)?;
        }
        let (mut old, mut new) = (vec![], vec![]);
        for id in ids {
            let mut e = self.entity(id)?;
            let all =
                by[&id].iter().all(|(h, p)| crate::grip::drag(&mut e, h.kind, h.index, [p[0] + d[0], p[1] + d[1], z.unwrap_or(p[2])]));
            if all {
                old.push(id);
                new.push(e);
            }
        }
        if old.is_empty() {
            return Err(Fault::Unsupported);
        }
        if copy {
            new.iter_mut().for_each(|e| e.flags &= !FLAG_LOCKED);
            return self.commit(vec![], &new);
        }
        let changed: BTreeMap<u32, Entity> = old.iter().copied().zip(new).collect();
        let mut queue = changed.into_values();
        self.edit(&old, |e| queue.next().map(|n| *e = n).is_some())
    }
    /// Çizginin değdiği nesneleri orada budar ya da o yandaki uçlarını uzatır. İkinci değer: değişen nesne sayısı.
    fn trim_line(&mut self, path: &[P2], extend: bool, visible: &[bool]) -> Result<(Vec<u32>, usize), Fault> {
        let line: Vec<El> = path.windows(2).filter(|w| w[0] != w[1]).map(|w| El::Seg(w[0], w[1])).collect();
        let mut b = prims::EMPTY;
        line.iter().for_each(|e| e.grow(&mut b));
        let mut ids = self.near(&b, visible);
        self.unlocked(&mut ids)?;
        let this = &*self;
        let on = this.on(visible);
        let near = |b: &prims::Box4, id: u32| -> Vec<Prim> {
            let ids = this.index.query(b).into_iter().filter(|i| *i != id && on(*i));
            ids.flat_map(|i| prims::of(&this.doc, i as usize)).collect()
        };
        let one = |k: usize| -> Option<Vec<Entity>> {
            let id = ids[k];
            let mut hits: Vec<P2> = vec![];
            for p in prims::of(&this.doc, id as usize) {
                let Prim::Curve { el, .. } = p else { continue };
                for l in &line {
                    let within = |t: f64| (-1e-9..=1.0 + 1e-9).contains(&t);
                    hits.extend(l.meets(&el).into_iter().filter(|m| within(m.0) && within(m.1)).map(|m| l.at(m.0)));
                }
            }
            if hits.is_empty() {
                return None;
            }
            let e = this.entity(id).ok()?;
            if extend {
                let bounds = *this.index.get(id);
                // sınır, genişleyen çevrede aranır
                let mut r = dist([bounds[0], bounds[1]], [bounds[2], bounds[3]]).max(1.0);
                while r < 1e7 {
                    let b = crate::index::grown(&bounds, r);
                    if let Ok(x) = ops::extend(&e, hits[0], &near(&b, id)) {
                        let own = ops::to_track(&x).zip(ops::to_track(&e)).map(|(x, e)| x.length() - e.length());
                        if own.is_none_or(|d| d <= r) {
                            return Some(vec![x]);
                        }
                    }
                    r *= 4.0;
                }
                return None;
            }
            let others = near(this.index.get(id), id);
            let mut parts = vec![e];
            let mut any = false;
            for h in hits {
                // çizgi nesneyi birkaç yerde kesebilir: her yer, onu taşıyan parçada budanır
                let far = |e: &Entity| match ops::to_track(e) {
                    Some(t) => t.nearest(h).1,
                    None => ops::smooth(e).map_or(f64::INFINITY, |s| s.1.nearest(h).1),
                };
                let Some(k) = (0..parts.len()).find(|k| far(&parts[*k]) < 1e-6) else { continue };
                if let Ok(p) = ops::trim(&parts[k], h, &others) {
                    parts.splice(k..=k, p);
                    any = true;
                }
            }
            any.then_some(parts)
        };
        let made = parallel(ids.len(), one);
        let mut hit: Vec<(u32, Vec<Entity>)> = ids.iter().copied().zip(made).filter_map(|(i, m)| Some((i, m?))).collect();
        if hit.is_empty() {
            return Err(Fault::NoIntersection);
        }
        drop(on);
        // her nesnenin ilk parçası onun devamıdır; bütünüyle silinenler sonda
        hit.sort_by_key(|h| h.1.is_empty());
        let old: Vec<u32> = hit.iter().map(|h| h.0).collect();
        let n = old.len();
        let mut new: Vec<Entity> = hit.iter_mut().filter(|h| !h.1.is_empty()).map(|h| h.1.remove(0)).collect();
        new.extend(hit.into_iter().flat_map(|h| h.1));
        Ok((self.replace(old, &new)?, n))
    }

    fn turned(&mut self, ids: &[u32], t: &Affine, copy: bool, skipped: &mut usize) -> Result<Vec<u32>, Fault> {
        let (added, n) = self.transform(ids, t, copy)?;
        *skipped = n;
        Ok(added)
    }

    pub fn outline(&self, ids: &[u32]) -> Vec<Vec<P2>> {
        let mut out: Vec<Vec<P2>> = vec![];
        let mut n = 0;
        for id in self.group(ids) {
            let mut add = |p: Vec<P2>| {
                n += p.len();
                // art arda gelen parçalar tek çizgidir
                match out.last_mut() {
                    Some(l) if l.last() == p.first() => l.extend(&p[1..]),
                    _ => out.push(p),
                }
            };
            for q in prims::of(&self.doc, id as usize) {
                match q {
                    Prim::Curve { el: El::Seg(a, b), .. } => add(vec![a, b]),
                    Prim::Curve { el: el @ El::Arc(a), .. } => {
                        let k = ((a.sweep.abs() * 12.0).ceil() as usize).max(2);
                        add((0..=k).map(|i| el.at(i as f64 / k as f64)).collect());
                    }
                    Prim::Area(mut a) => {
                        a.push(a[0]);
                        add(a);
                    }
                    // sıfır boylu çizgi: arayüz işaret koyar
                    Prim::Node { p, .. } => add(vec![[p[0], p[1]]; 2]),
                }
            }
            if n > OUTLINE {
                break;
            }
        }
        out
    }

    /// Çizimde olmayan nesnelerin çizgileri.
    pub(crate) fn lines_of(&mut self, list: &[Entity]) -> Vec<Vec<P2>> {
        let mut d = self.shell();
        list.iter().for_each(|e| {
            d.push(e);
        });
        let ids: Vec<u32> = (0..list.len() as u32).collect();
        Editor::new(d).0.outline(&ids)
    }
    /// Bloğun öznitelikleri: kimlik, etiket, değer.
    pub(crate) fn attributes(&self, id: u32) -> Vec<(u32, String, String)> {
        let t = &self.doc.entities;
        if t.get(id as usize).kind() != Kind::Insert {
            return vec![];
        }
        let of = |i: &u32| {
            let e = t.get(*i as usize);
            Some((*i, self.doc.name(e.tag()?)?.to_owned(), e.str(0).unwrap_or("").to_owned()))
        };
        self.group(&[id]).iter().filter_map(of).collect()
    }
    /// Katman adı, nokta sayısı; çok noktalıdan aza.
    fn points(&self) -> Vec<(String, usize)> {
        let mut n: BTreeMap<String, usize> = BTreeMap::new();
        for e in self.doc().entities.iter().filter(|e| e.kind() == Kind::Point && !e.is_hidden() && !e.is_paper()) {
            *n.entry(self.doc().name(e.layer()).unwrap_or("0").to_owned()).or_default() += 1;
        }
        let mut n: Vec<_> = n.into_iter().collect();
        n.sort_by_key(|(_, k)| std::cmp::Reverse(*k));
        n
    }
    fn find(&self, text: &str, limit: usize) -> Value {
        let q = text.trim().to_lowercase();
        let mut found = vec![];
        for e in self.doc().entities.iter().filter(|e| !q.is_empty() && !e.is_hidden() && !e.is_paper()) {
            let point = e.kind() == Kind::Point;
            if !point && !matches!(e.kind(), Kind::Text | Kind::MText) {
                continue;
            }
            let Some(s) = e.str(0) else { continue };
            // biçimli yazının kodları ancak eşleşebilecekse ayıklanır
            let s = if e.kind() == Kind::MText { pegax_model::mtext::parse(s).text } else { s.to_owned() };
            let Some(at) = s.to_lowercase().find(&q) else { continue };
            if let [x, y, ..] = *e.f() {
                let rank = (at > 0, s.chars().count(), !point);
                found.push((rank, e.id(), json!({"id": e.id(), "point": point, "name": s.lines().next().unwrap_or("").trim(), "layer": self.doc().name(e.layer()), "x": x, "y": y})));
            }
        }
        found.sort_by_key(|f| (f.0, f.1));
        found.into_iter().take(limit).map(|f| f.2).collect()
    }
    fn merge_report(&mut self, names: &[String], to: &str) -> Result<Value, Fault> {
        let (skipped, kept) = self.merge_layers(names, to)?;
        Ok(json!({"skipped": skipped, "kept": kept}))
    }
    /// Seçimin ek verisi: ad ve ortak değer; nesneler ayrıysa değer yoktur.
    fn data_of(&self, ids: &[u32]) -> Vec<(String, Option<String>)> {
        let mut out: Vec<(String, Option<String>, usize)> = vec![];
        for id in ids {
            for (name, value) in self.doc.entities.get(*id as usize).data() {
                match out.iter_mut().find(|d| crate::fold(&d.0) == crate::fold(name)) {
                    Some(d) => {
                        d.2 += 1;
                        if d.1.as_ref() != Some(value) {
                            d.1 = None;
                        }
                    }
                    None => out.push((name.clone(), Some(value.clone()), 1)),
                }
            }
        }
        out.into_iter().map(|(n, v, k)| (n, v.filter(|_| k == ids.len()))).collect()
    }
    fn info(&mut self, ids: &[u32]) -> Value {
        let ids: Vec<u32> = ids.iter().copied().filter(|i| self.alive(*i)).collect();
        let t = &self.doc.entities;
        let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
        ids.iter().for_each(|i| *kinds.entry(type_of(&t.get(*i as usize))).or_default() += 1);
        let sizes = parallel(ids.len(), |k| measure(&self.doc, &t.get(ids[k] as usize)));
        let measured = sizes.iter().any(Option::is_some);
        let (length, area) = sizes.iter().flatten().fold((0.0, 0.0), |s, m| (s.0 + m.length, s.1 + m.area));
        let common = |f: &dyn Fn(&pegax_model::EntRef) -> Value| {
            let of = |i: &u32| f(&t.get(*i as usize));
            let first = ids.first().map(of);
            first.filter(|v| ids.iter().all(|i| of(i) == *v)).unwrap_or(Value::Null)
        };
        let layer = common(&|e| json!(self.doc.name(e.layer()).unwrap_or("0")));
        let color = common(&|e| json!(e.color()));
        // null: nesneler ayrı değer taşır
        let linetype = common(&|e| json!(self.doc.name(e.linetype()).filter(|n| !n.is_empty()).unwrap_or("ByLayer")));
        let linetype_scale = common(&|e| json!(e.linetype_scale()));
        let lineweight = common(&|e| json!(e.lineweight().unwrap_or(-1)));
        let transparency = common(&|e| {
            json!(match e.transparency() {
                None => -1,
                Some(BY_BLOCK) => -2,
                Some(t) => t as i32,
            })
        });
        let shapes = parallel(ids.len(), |k| figure(&self.doc, &t.get(ids[k] as usize)));
        let vertices: usize = shapes.iter().map(|s| s.0).sum();
        let levels = shapes.iter().filter_map(|s| s.1).reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])]);
        let level = common(&|e| json!(figure(&self.doc, e).1.filter(|z| z[0] == z[1]).map(|z| z[0])));
        let height = common(&|e| json!(matches!(e.kind(), Kind::Text | Kind::Attrib | Kind::MText).then(|| e.f()[3])));
        let slope = if let [s] = &shapes[..] { s.2 } else { None };
        let data = self.data_of(&ids);
        let one = if let [id] = ids[..] { self.entity(id).ok() } else { None };
        let mut single = one.as_ref().map_or(Value::Null, single);
        if let Some(e) = &one {
            let name = ops::to_track(e).filter(|t| t.closed).and_then(|t| self.name_in(&t));
            single["title_at"] = json!(name.as_ref().map(|n| n.1));
            single["title_id"] = json!(name.as_ref().map(|n| n.2));
            single["title"] = json!(name.map(|n| n.0));
            single["linked"] = json!(ids.iter().any(|i| self.links.contains_key(i)));
            single["attributes"] = json!(self.attributes(ids[0]));
            single["fill"] = json!(e.hatch.as_ref().map(Fill::of));
            single["bound"] = json!(self.fills().contains_key(&ids[0]));
            single["cloud"] = json!(cloud::ring_of(e).map(|r| r.0));
            single["form"] = json!(self.links.get(&ids[0]).and_then(|l| l.form.as_ref()));
            single["series"] = json!(self.series_of(ids[0]).map(|s| &s.spec));
            let note = self.note(ids[0]);
            single["note"] = json!(note);
            single["measured"] =
                json!(note.filter(|n| n.is_dimension()).and_then(|n| crate::note::value(n, &self.dim_style(&n.style), &self.outside)));
            single["label"] = json!(self.links.get(&ids[0]));
            single["block"] =
                json!((e.kind == Kind::Insert && note.is_none_or(|n| !n.owns_block())).then(|| e.s.first().cloned().flatten()));
            single["width"] = json!((e.kind == Kind::LwPolyline).then_some(e.width));
            single["widths"] = json!(e.widths);
        }
        json!({
            "count": ids.len(),
            "kinds": kinds,
            "layer": layer,
            "color": color,
            "linetype": linetype,
            "linetypeScale": linetype_scale,
            "lineweight": lineweight,
            "transparency": transparency,
            "vertices": vertices,
            "levels": levels,
            "level": level,
            "height": height,
            "slope": slope,
            "data": data,
            "length": measured.then_some(length),
            "area": (area > 0.0).then_some(area),
            "locked": ids.iter().filter(|i| self.doc.entities.get(**i as usize).is_locked()).count(),
            "single": single,
        })
    }
}

/// İsteğin geçmişteki adı ve özeti; çizimi değiştirmeyen isteklerin yoktur.
fn described(r: &Request) -> Option<Done> {
    use Request::*;
    let (cmd, count, value) = match r {
        Add { shapes, .. } => ("add", shapes.len(), None),
        Delete { ids } => ("delete", ids.len(), None),
        Move { ids, d, copy } => (if *copy { "copy" } else { "move" }, ids.len(), Some(hypot(d[0], d[1]))),
        Rotate { ids, deg, .. } => ("rotate", ids.len(), Some(*deg)),
        Scale { ids, k, .. } => ("scale", ids.len(), Some(*k)),
        Mirror { ids, .. } => ("mirror", ids.len(), None),
        Offset { distance, through, .. } => ("offset", 1, through.is_none().then_some(distance.abs())),
        Stretch { ids, d, .. } => ("stretch", ids.len(), Some(hypot(d[0], d[1]))),
        Align { ids, .. } => ("align", ids.len(), None),
        Series { .. } | SeriesEdit { .. } | SeriesBreak { .. } => ("array", 1, None),
        Hatch { .. } => ("hatch", 1, None),
        HatchEdit { ids, .. } => ("props", ids.len(), None),
        CloudOf { ids, .. } => ("cloud", ids.len(), None),
        TrimLine { extend, .. } => (if *extend { "extend" } else { "trim" }, 0, None),
        Break { .. } => ("split", 1, None),
        Pline { ids, .. } => ("pline", ids.len(), None),
        Match { ids, .. } => ("match", ids.len(), None),
        Lock { ids, on } => (if *on { "lock" } else { "unlock" }, ids.len(), None),
        Clean { .. } => ("clean", 0, None),
        Grip { .. } => ("vertex", 1, None),
        Fillet { chamfer: Some(c), .. } => ("chamfer", 1, Some(c[0])),
        Trim { .. } => ("trim", 1, None),
        Extend { .. } => ("extend", 1, None),
        Fillet { r, .. } => ("fillet", 1, Some(*r)),
        Explode { ids } => ("explode", ids.len(), None),
        Join { ids, .. } => ("join", ids.len(), None),
        Split { .. } => ("split", 1, None),
        Vertex { .. } | InsertVertex { .. } | Bend { .. } => ("vertex", 1, None),
        Props { ids, .. } => ("props", ids.len(), None),
        Label { .. } => ("label", 1, None),
        Array { .. } => ("array", 1, None),
        Paste { .. } => ("paste", 1, None),
        Arrange { .. } | ArrangeAll { .. } => ("arrange", 1, None),
        FenceDelete { .. } => ("delete", 0, None),
        FenceMove { d, copy, .. } => (if *copy { "copy" } else { "move" }, 0, Some(hypot(d[0], d[1]))),
        Group { .. } => ("group", 0, None),
        EdgeArea { area, .. } => ("edgeArea", 1, Some(*area)),
        Layer { .. } | RenameLayer { .. } | MergeLayer { .. } => ("layer", 1, None),
        Layers { list } => ("layer", list.len(), None),
        RenameLayers { list } => ("layer", list.len(), None),
        MergeLayers { names, .. } | DeleteLayers { names } => ("layer", names.len(), None),
        LinetypeScale { value } => ("linetypeScale", 0, Some(*value)),
        _ => return None,
    };
    Some(Done { cmd: cmd.into(), count, value, name: None })
}

/// Kaynak–hedef çiftlerinden benzerlik dönüşümü ve raporu. Koordinatlar ağırlık merkezine indirgenir: büyük değerlerde
/// basamak yitmez.
fn helmert(pairs: &[[P2; 2]], scale: bool) -> Result<(Affine, Value), Fault> {
    finite(pairs.as_flattened().as_flattened())?;
    let n = pairs.len() as f64;
    if pairs.is_empty() {
        return Err(Fault::Nothing);
    }
    let mean = |k: usize| [0, 1].map(|c| pairs.iter().map(|p| p[k][c] - pairs[0][k][c]).sum::<f64>() / n + pairs[0][k][c]);
    let (s, d) = (mean(0), mean(1));
    let (mut p, mut q, mut l) = (0.0, 0.0, 0.0);
    for [a, b] in pairs {
        let (u, v) = ([a[0] - s[0], a[1] - s[1]], [b[0] - d[0], b[1] - d[1]]);
        p += u[0] * v[0] + u[1] * v[1];
        q += u[0] * v[1] - u[1] * v[0];
        l += u[0] * u[0] + u[1] * u[1];
    }
    let (mut a, mut b) = if pairs.len() == 1 { (1.0, 0.0) } else { (p / l, q / l) };
    let k = hypot(a, b);
    if !k.is_finite() || k < 1e-12 {
        return Err(Fault::Invalid);
    }
    if !scale {
        (a, b) = (a / k, b / k);
    }
    let t = Affine { a, b, c: -b, d: a, e: d[0] - (a * s[0] - b * s[1]), f: d[1] - (b * s[0] + a * s[1]) };
    let left: Vec<P2> = pairs
        .iter()
        .map(|[x, y]| {
            let u = [x[0] - s[0], x[1] - s[1]];
            [a * u[0] - b * u[1] - (y[0] - d[0]), b * u[0] + a * u[1] - (y[1] - d[1])]
        })
        .collect();
    let sum: f64 = left.as_flattened().iter().map(|v| v * v).sum();
    let free = 2.0 * n - if scale { 4.0 } else { 3.0 };
    let m0 = (pairs.len() > 2).then(|| (sum / free).sqrt());
    let r = json!({"scale": if scale { k } else { 1.0 }, "rotation": to_degrees(atan2(b, a)), "a": a, "b": b, "e": t.e, "f": t.f, "residuals": left, "m0": m0});
    Ok((t, r))
}

/// Çoklu çizgi düzenlemesi; değişen yoksa `false`.
fn pline(e: &mut Entity, op: Pline) -> bool {
    if !crate::flatten(e) {
        return false;
    }
    if let Pline::Reverse = op {
        if e.kind == Kind::Spline {
            let (mut p, fit) = crate::grip::spline_points(e);
            let closed = e.i[0] & 1 != 0;
            p.reverse();
            return match (Smooth::of(e), fit) {
                (Some(Smooth::Spline(c, _)), false) => {
                    *e = crate::smooth::spline(&c.reversed(), &[], closed, e);
                    true
                }
                _ => crate::grip::respline(e, &p, fit, closed).map(|s| *e = s).is_some(),
            };
        }
    } else if e.kind == Kind::Line {
        // genişlik ancak çoklu çizgide durur
        let (Pline::Width { .. }, Some(t)) = (op, Track::of(e)) else { return false };
        if t.z[0] != t.z[1] {
            return false;
        }
        *e = t.entity(&e.like(Kind::LwPolyline, vec![0.0], vec![0]));
    }
    let Some(mut t) = Track::of(e).filter(|_| matches!(e.kind, Kind::Line | Kind::LwPolyline | Kind::Polyline)) else { return false };
    let before = e.clone();
    match op {
        Pline::Reverse => {
            t = t.reversed();
            *e = t.entity(e);
        }
        Pline::Decurve => {
            t.els.iter_mut().for_each(|e| *e = El::Seg(e.at(0.0), e.at(1.0)));
            if t.els.iter().any(|e| e.length() < 1e-9) {
                return false;
            }
            *e = t.entity(e);
        }
        Pline::Width { start, end, index } => {
            if e.kind != Kind::LwPolyline || [start, end].iter().any(|w| !w.is_finite() || *w < 0.0) {
                return false;
            }
            let n = (e.f.len() - 1) / 3;
            let mut w = e.widths.take().unwrap_or_else(|| vec![e.width; 2 * n]);
            w.resize(2 * n, 0.0);
            for (k, p) in w.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                if index.is_none_or(|i| i == k) {
                    *p = [start, end];
                }
            }
            let same = w.iter().all(|x| *x == w[0]);
            (e.width, e.widths) = if same { (w[0], None) } else { (0.0, Some(w)) };
        }
        Pline::Clean { tol } => return crate::clean::dedupe(e, tol.max(0.0)) > 0,
        Pline::Close | Pline::Open => {
            let on = matches!(op, Pline::Close);
            if t.closed == on || e.kind == Kind::Line || on && vertices(e).len() < 3 {
                return false;
            }
            e.i[0] ^= 1;
        }
    }
    *e != before
}

/// `s`'nin özelliklerini aktarır; değişen yoksa `false`.
fn alike(e: &mut Entity, s: &Entity, what: &[Trait]) -> bool {
    let before = e.clone();
    let is_text = |e: &Entity| matches!(e.kind, Kind::Text | Kind::Attrib | Kind::MText);
    for t in what {
        match t {
            Trait::Layer => e.layer.clone_from(&s.layer),
            Trait::Color => (e.color, e.true_color) = (s.color, s.true_color),
            Trait::Linetype => {
                e.linetype.clone_from(&s.linetype);
                e.linetype_scale = s.linetype_scale;
            }
            Trait::Lineweight => e.lineweight = s.lineweight,
            Trait::Height if is_text(e) && is_text(s) => e.f[3] = s.f[3],
            Trait::Style if is_text(e) && is_text(s) => e.style.clone_from(&s.style),
            Trait::Width if e.kind == Kind::LwPolyline && s.kind == Kind::LwPolyline && s.widths.is_none() => {
                (e.width, e.widths) = (s.width, None);
            }
            Trait::Fill => {
                if let (Some(h), Some(o)) = (&mut e.hatch, &s.hatch) {
                    let loops = (std::mem::take(&mut h.loops), std::mem::take(&mut h.loop_flags));
                    *h = o.clone();
                    (h.loops, h.loop_flags) = loops;
                }
            }
            _ => {}
        }
    }
    *e != before
}

pub(crate) fn about(c: P2, t: Affine) -> Affine {
    Affine::translate(c[0], c[1]).then(&t).then(&Affine::translate(-c[0], -c[1]))
}

/// Nokta, yolun en yakın parçasının solunda mı?
fn left_of(t: &Track, p: P2) -> bool {
    let (k, _) = t.nearest(p);
    let i = (k as usize).min(t.els.len() - 1);
    let side = |e: &El| match e {
        El::Seg(a, b) => (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]),
        El::Arc(a) => (a.r - dist(p, a.c)) * a.sweep.signum(),
    };
    let s = side(&t.els[i]);
    // en yakın yer köşeyse komşu parçaya da bakılır: dışarıdaki köşenin iki yanı ayrı söyleyebilir
    let u = k - i as f64;
    let n = t.els.len();
    let other = if u < 1e-9 && (i > 0 || t.closed) {
        Some((i + n - 1) % n)
    } else if u > 1.0 - 1e-9 && (i + 1 < n || t.closed) {
        Some((i + 1) % n)
    } else {
        None
    };
    match other.map(|j| (side(&t.els[j]), if j == (i + 1) % n { (i, j) } else { (j, i) })) {
        Some((o, (a, b))) if (o > 0.0) != (s > 0.0) => {
            // dışbükey köşede ikisi de solda olmalı, içbükeyde biri yeter
            let (d, e) = (heading(&t.els[a], 1.0), heading(&t.els[b], 0.0));
            d[0] * e[1] - d[1] * e[0] <= 0.0
        }
        _ => s > 0.0,
    }
}
/// Parçanın bir ucundaki doğrultu.
pub(crate) fn heading(e: &El, t: f64) -> P2 {
    match e {
        El::Seg(a, b) => [b[0] - a[0], b[1] - a[1]],
        El::Arc(a) => {
            let p = a.at(t);
            [-(p[1] - a.c[1]) * a.sweep.signum(), (p[0] - a.c[0]) * a.sweep.signum()]
        }
    }
}

/// Üç noktadan geçen çember: merkez, yarıçap.
pub fn circle3(a: P2, b: P2, c: P2) -> Option<(P2, f64)> {
    let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
    let d = 2.0 * (u[0] * v[1] - u[1] * v[0]);
    let (p, q) = (u[0] * u[0] + u[1] * u[1], v[0] * v[0] + v[1] * v[1]);
    if d.abs() < 1e-12 * p.max(q) {
        return None;
    }
    let o = [(v[1] * p - u[1] * q) / d, (u[0] * q - v[0] * p) / d];
    Some(([a[0] + o[0], a[1] + o[1]], hypot(o[0], o[1])))
}

/// Tek satır yazı.
pub fn text(p: P3, height: f64, rot: f64, s: &str, align: [i32; 2]) -> Entity {
    let second = align != [0, 0];
    let f = vec![p[0], p[1], p[2], height, rot, 1.0, 0.0, p[0], p[1]];
    let mut e = Entity::new(Kind::Text, f, vec![align[0], align[1], second as i32, -1, align[1]]);
    e.s = vec![Some(s.to_owned())];
    e
}
/// Kabarıklıklı köşelerden (x, y, kot, kabarıklık) nesne; kotları farklıysa 3B çoklu çizgi.
pub fn path(points: &[[f64; 4]], closed: bool) -> Option<Entity> {
    let mut v: Vec<[f64; 4]> = vec![];
    points.iter().for_each(|p| {
        if v.last().is_none_or(|q| q[..2] != p[..2]) {
            v.push(*p);
        }
    });
    if closed && v.len() > 2 && v[0][..2] == v[v.len() - 1][..2] {
        v.pop();
    }
    if v.len() < 2 {
        return None;
    }
    let straight = v.iter().all(|p| p[3] == 0.0);
    if v.len() == 2 && straight {
        return Some(Entity::new(Kind::Line, vec![v[0][0], v[0][1], v[0][2], v[1][0], v[1][1], v[1][2]], vec![]));
    }
    if v.iter().all(|p| p[2] == v[0][2]) {
        let mut f = vec![v[0][2]];
        v.iter().for_each(|p| f.extend([p[0], p[1], p[3]]));
        return Some(Entity::new(Kind::LwPolyline, f, vec![closed as i32]));
    }
    let like = Entity::new(Kind::Polyline, vec![], vec![8, 0, 0]);
    Some(polyline3(&like, &v.iter().map(|p| [p[0], p[1], p[2]]).collect::<Vec<_>>(), closed))
}

fn shape(s: &Shape, layer: Option<&str>, color: Option<i32>) -> Result<Entity, Fault> {
    let mut e = match s {
        Shape::Path { points, closed, widths } => {
            finite(points.as_flattened())?;
            finite(widths.as_flattened())?;
            let mut e = path(points, *closed).ok_or(Fault::Invalid)?;
            if widths.as_flattened().iter().any(|w| *w > 0.0) {
                if e.kind == Kind::Line {
                    e = Track::of(&e).filter(|t| t.z[0] == t.z[1]).ok_or(Fault::Invalid)?.entity(&Entity::new(
                        Kind::LwPolyline,
                        vec![0.0],
                        vec![0],
                    ));
                }
                let n = vertices(&e).len();
                let mut w = widths.clone();
                w.resize(n, [0.0; 2]);
                let used = if *closed { n } else { n - 1 };
                if w[..used].as_flattened().iter().all(|x| *x == w[0][0]) {
                    e.width = w[0][0];
                } else {
                    e.widths = Some(w.as_flattened().to_vec());
                }
            }
            e
        }
        Shape::Sector { c, r, start, sweep, z } => {
            finite(&[c[0], c[1], *r, *start, *sweep, *z])?;
            if *r <= 0.0 || *sweep == 0.0 || sweep.abs() >= 360.0 {
                return Err(Fault::Invalid);
            }
            let (s, t) = if *sweep < 0.0 { (start + sweep, *start) } else { (*start, start + sweep) };
            Entity::new(Kind::Arc, vec![c[0], c[1], *z, *r, s.rem_euclid(360.0), t.rem_euclid(360.0)], vec![])
        }
        Shape::Spline { points, closed, fit } => {
            finite(points.as_flattened())?;
            crate::grip::respline(&Entity::new(Kind::Other, vec![], vec![]), points, *fit, *closed).ok_or(Fault::Invalid)?
        }
        Shape::Ellipse { c, axis, ratio, from, to, z } => {
            finite(&[c[0], c[1], axis[0], axis[1], *ratio, *from, *to, *z])?;
            let l = hypot(axis[0], axis[1]);
            if l < 1e-9 || *ratio <= 0.0 {
                return Err(Fault::Invalid);
            }
            let quarter = std::f64::consts::FRAC_PI_2;
            // çevredeki gerçek açıdan parametreye
            let param = |deg: f64| {
                let a = pegax_geom::math::to_radians(deg);
                let p = atan2(pegax_geom::math::sin(a) / ratio, pegax_geom::math::cos(a));
                p + ((a - p) / (4.0 * quarter)).round() * 4.0 * quarter
            };
            let whole = (to - from - 360.0).abs() < 1e-9;
            let (mut s, mut t) = if whole { (0.0, 4.0 * quarter) } else { (param(*from), param(*to)) };
            let (mut a, mut k) = (*axis, *ratio);
            if k > 1.0 {
                (a, k) = ([-a[1] * k, a[0] * k], 1.0 / k);
                if !whole {
                    (s, t) = (s - quarter, t - quarter);
                }
            }
            Entity::new(Kind::Ellipse, vec![c[0], c[1], *z, a[0], a[1], 0.0, k, s, t], vec![])
        }
        Shape::Cloud { ring, size } => {
            finite(ring.as_flattened())?;
            cloud::cloud(ring, *size, &Entity::new(Kind::Other, vec![], vec![])).ok_or(Fault::Invalid)?
        }
        Shape::Ray { p, d, both } => {
            finite(&[p[0], p[1], p[2], d[0], d[1]])?;
            let l = hypot(d[0], d[1]);
            if l < 1e-9 {
                return Err(Fault::Invalid);
            }
            Entity::new(Kind::Ray, vec![p[0], p[1], p[2], d[0] / l, d[1] / l, 0.0], vec![*both as i32])
        }
        // çağıran nesneleri bilir ve daireye çevirir
        Shape::Tangent { .. } => return Err(Fault::Unsupported),
        Shape::Circle { c, r, z } => {
            finite(&[c[0], c[1], *r, *z])?;
            if *r <= 0.0 {
                return Err(Fault::Invalid);
            }
            Entity::new(Kind::Circle, vec![c[0], c[1], *z, *r], vec![])
        }
        Shape::Arc { a, b, c, z } => {
            let (m, r) = circle3(*a, *b, *c).ok_or(Fault::Invalid)?;
            let angle = |p: &P2| to_degrees(atan2(p[1] - m[1], p[0] - m[0])).rem_euclid(360.0);
            let (s, t) = (angle(a), angle(c));
            // yay saat yönünün tersine çizilir: ortadaki nokta arada kalmalı
            let inner = (angle(b) - s).rem_euclid(360.0) < (t - s).rem_euclid(360.0);
            let (s, t) = if inner { (s, t) } else { (t, s) };
            Entity::new(Kind::Arc, vec![m[0], m[1], *z, r, s, t], vec![])
        }
        Shape::Point { p, name, code } => {
            finite(&p[..2])?;
            let mut e = Entity::new(Kind::Point, p.to_vec(), vec![]);
            let some = |s: &String| Some(s.trim().to_owned()).filter(|s| !s.is_empty());
            e.s = vec![some(name), some(code)];
            e
        }
        Shape::Text { p, height, rot, text: s, align } => {
            finite(&[p[0], p[1], p[2], *height, *rot])?;
            if *height <= 0.0 || s.trim().is_empty() {
                return Err(Fault::Invalid);
            }
            text(*p, *height, *rot, s, *align)
        }
        Shape::Fill { points } => {
            finite(points.as_flattened())?;
            if points.len() < 3 {
                return Err(Fault::Invalid);
            }
            let mut e = Entity::new(Kind::Hatch, vec![0.0], vec![]);
            let loops = vec![points.as_flattened().to_vec()];
            // 92: 1 dış sınır + 2 çoklu çizgi
            let h = pegax_model::hatch::Hatch {
                loops,
                loop_flags: vec![3],
                solid: true,
                scale: 1.0,
                kind: 1,
                name: "SOLID".into(),
                ..Default::default()
            };
            e.hatch = Some(h);
            e
        }
    };
    e.layer = Some(layer.unwrap_or("0").to_owned());
    if let Some(c) = color {
        e.color = c;
    }
    Ok(e)
}

/// Köşelerin yeri: `f` içindeki ilk sıra, adım, kotu var mı.
fn layout(e: &Entity) -> Option<(usize, usize, bool)> {
    match e.kind {
        Kind::Line => Some((0, 3, true)),
        Kind::LwPolyline => Some((1, 3, false)),
        Kind::Polyline if e.i[0] & (16 | 64) == 0 => Some((0, 4, true)),
        Kind::Leader => Some((0, 2, false)),
        _ => None,
    }
}

pub(crate) fn vertices(e: &Entity) -> Vec<P3> {
    match layout(e) {
        Some((first, step, z)) => e.f[first..]
            .chunks_exact(step)
            .map(|p| [p[0], p[1], if z { p[2] } else { e.z.unwrap_or(if first == 1 { e.f[0] } else { 0.0 }) }])
            .collect(),
        None if matches!(
            e.kind,
            Kind::Circle | Kind::Arc | Kind::Point | Kind::Text | Kind::Attrib | Kind::MText | Kind::Insert | Kind::Ellipse
        ) =>
        {
            let anchored = e.kind == Kind::Text && e.i[2] != 0 && (e.i[0] != 0 || e.i[1] != 0) && !matches!(e.i[0], 3 | 5);
            let (x, y) = if anchored { (e.f[7], e.f[8]) } else { (e.f[0], e.f[1]) };
            vec![[x, y, if e.f[2].is_nan() { 0.0 } else { e.f[2] }]]
        }
        None => vec![],
    }
}

pub(crate) fn vertex(e: &mut Entity, k: usize, to: Option<P3>) -> bool {
    if !crate::flatten(e) {
        return false;
    }
    if e.kind == Kind::Spline {
        return match to {
            Some(p) => crate::grip::drag(e, GripKind::Vertex, k, p),
            None => crate::grip::spline_edit(e, k, None),
        };
    }
    let v = vertices(e);
    let (Some(old), Some((first, step, z))) = (v.get(k), layout(e)) else {
        // tek yerli nesne: bütünü taşınır
        let (Some(p), Some(q)) = (to, v.get(k)) else { return false };
        let moved = crate::transform(e, &Affine::translate(p[0] - q[0], p[1] - q[1]));
        if moved && p[2] != q[2] {
            set_z(e, p[2]);
        }
        return moved;
    };
    let at = first + k * step;
    match to {
        Some(p) => {
            (e.f[at], e.f[at + 1]) = (p[0], p[1]);
            if z {
                e.f[at + 2] = p[2];
            } else if e.kind == Kind::LwPolyline && p[2] != old[2] {
                // tek köşesinin kotu değişen düz çoklu çizgi 3B olur; yayı varsa olamaz
                if e.f[1..].as_chunks::<3>().0.iter().any(|v| v[2] != 0.0) {
                    return false;
                }
                let mut v = v;
                v[k] = p;
                let closed = e.i[0] & 1 != 0;
                *e = polyline3(e, &v, closed);
            }
        }
        None => {
            if e.kind == Kind::Line || v.len() <= 2 {
                return false;
            }
            e.f.drain(at..at + step);
            if e.kind == Kind::Polyline {
                e.i.remove(3 + k);
            }
            if let Some(w) = e.widths.as_mut().filter(|w| w.len() >= 2 * k + 2) {
                w.drain(2 * k..2 * k + 2);
            }
        }
    }
    true
}

/// Nesnenin `from`'daki köşelerini `to`'ya taşır; kotları ve öteki köşeleri kalır.
pub fn move_vertices(e: &mut Entity, from: P2, to: P2, tol: f64) -> bool {
    let near = |p: &P3| crate::prims::dist([p[0], p[1]], from) <= tol;
    let hits: Vec<(usize, P3)> = vertices(e).into_iter().enumerate().filter(|v| near(&v.1)).collect();
    hits.into_iter().fold(false, |done, (k, p)| vertex(e, k, Some([to[0], to[1], p[2]])) || done)
}

/// Köşeden sonraki kenarın kabarıklığı: çeyrek daire ya da düz.
fn bend(e: &mut Entity, k: usize, arc: bool) -> bool {
    if e.kind == Kind::Line && arc && k == 0 && e.f[2] == e.f[5] {
        let f = &e.f;
        *e = e.like(Kind::LwPolyline, vec![f[2], f[0], f[1], pegax_geom::math::tan(std::f64::consts::PI / 8.0), f[3], f[4], 0.0], vec![0]);
        return true;
    }
    if !crate::flatten(e) || e.kind != Kind::LwPolyline {
        return false;
    }
    let n = (e.f.len() - 1) / 3;
    if k >= if e.i[0] & 1 != 0 { n } else { n - 1 } {
        return false;
    }
    let was = std::mem::replace(&mut e.f[1 + 3 * k + 2], if arc { pegax_geom::math::tan(std::f64::consts::PI / 8.0) } else { 0.0 });
    was != e.f[1 + 3 * k + 2]
}

pub(crate) fn insert_vertex(e: &mut Entity, p: P2) -> bool {
    if e.kind == Kind::Spline {
        return crate::flatten(e) && crate::grip::spline_edit(e, 0, Some(p));
    }
    if !crate::flatten(e) || !matches!(e.kind, Kind::LwPolyline | Kind::Polyline | Kind::Line) {
        return false;
    }
    let Some(mut t) = Track::of(e) else { return false };
    let (k, _) = t.nearest(p);
    let i = (k as usize).min(t.els.len() - 1);
    let u = k - i as f64;
    if !(1e-9..=1.0 - 1e-9).contains(&u) {
        return false;
    }
    let z = t.z_at(k);
    let el = t.els[i];
    t.els.splice(i..=i, [el.part(0.0, u), el.part(u, 1.0)]);
    t.z.insert(i + 1, z);
    if let Some([a, b]) = t.w.get(i).copied() {
        let m = a + (b - a) * u;
        t.w.splice(i..=i, [[a, m], [m, b]]);
    }
    if e.kind == Kind::Line {
        e.kind = Kind::LwPolyline;
        e.i = vec![0];
    }
    *e = t.entity(e);
    true
}

/// Nesneyi bir kota indirir.
pub fn set_z(e: &mut Entity, z: f64) {
    match e.kind {
        Kind::Line | Kind::Face3d => e.f.as_chunks_mut::<3>().0.iter_mut().for_each(|p| p[2] = z),
        Kind::Polyline => e.f.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[2] = z),
        Kind::LwPolyline | Kind::Hatch => e.f[0] = z,
        Kind::Circle | Kind::Arc | Kind::Point | Kind::Text | Kind::Attrib | Kind::MText | Kind::Insert | Kind::Ellipse => e.f[2] = z,
        _ => return,
    }
    if e.z.is_some() {
        e.z = Some(z);
    }
}

fn single(e: &Entity) -> Value {
    let mut w = e.clone();
    crate::flatten(&mut w);
    let t = ops::to_track(e);
    let is_text = matches!(e.kind, Kind::Text | Kind::Attrib | Kind::MText);
    let s = |k: usize| e.s.get(k).cloned().flatten();
    json!({
        "kind": format!("{:?}", e.kind),
        "vertices": vertices(&w),
        "closed": t.as_ref().map_or_else(|| ops::smooth(e).is_some_and(|s| s.1.closed()), |t| t.closed),
        "curved": t.as_ref().is_some_and(|t| t.els.iter().any(|e| matches!(e, El::Arc(_)))),
        "text": is_text.then(|| if e.kind == Kind::MText { pegax_model::mtext::parse(&s(0).unwrap_or_default()).text } else { s(0).unwrap_or_default() }),
        "height": is_text.then(|| e.f[3]),
        "radius": matches!(e.kind, Kind::Circle | Kind::Arc).then(|| w.f[3]),
        "name": if matches!(e.kind, Kind::Point | Kind::Insert | Kind::Dimension) { s(0) } else { None },
        "code": if e.kind == Kind::Point { s(1) } else { None },
    })
}

/// Köşe sayısı, en düşük ve en yüksek kot, baştan sona boyuna eğim (%).
fn figure(doc: &pegax_model::Document, e: &pegax_model::EntRef) -> (usize, Option<[f64; 2]>, Option<f64>) {
    if matches!(e.kind(), Kind::Hatch | Kind::Dimension | Kind::Other | Kind::Ole2Frame) {
        return (0, None, None);
    }
    let mut e = Entity::of(doc, e);
    if !crate::flatten(&mut e) {
        return (0, None, None);
    }
    let v = vertices(&e);
    let count = if matches!(e.kind, Kind::Line | Kind::LwPolyline | Kind::Polyline) { v.len() } else { 0 };
    let levels = v.iter().map(|p| [p[2]; 2]).reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])]);
    let slope =
        Track::of(&e).filter(|t| !t.closed && t.length() > 0.0 && count > 1).map(|t| (v[count - 1][2] - v[0][2]) / t.length() * 100.0);
    (count, levels, slope)
}

/// Kenarın ortasına, okunur yönde, dışında kalacak biçimde uzunluğu; alanda ağırlık merkezine alanı.
pub(crate) fn labels(t: &Track, area: bool, height: f64, digits: usize, out: &mut Vec<Entity>) {
    if area {
        if !t.closed {
            return;
        }
        let v: Vec<P2> = t.els.iter().map(|e| e.at(0.0)).collect();
        let c = centroid(&v);
        out.push(text([c[0], c[1], 0.0], height, 0.0, &format!("{:.*} m²", digits, t.area().abs()), [1, 2]));
        return;
    }
    let inside = if t.closed { t.area().signum() } else { -1.0 };
    for e in &t.els {
        let m = e.at(0.5);
        let d = heading(e, 0.5);
        let l = hypot(d[0], d[1]);
        // dışarı bakan dik
        let n = [d[1] / l * inside, -d[0] / l * inside];
        let gap = height * 0.4;
        let mut rot = to_degrees(atan2(d[1], d[0])).rem_euclid(360.0);
        let turn = rot > 90.0 + 1e-6 && rot <= 270.0 + 1e-6;
        if turn {
            rot -= 180.0;
        }
        // yazının üst yönü dışarıyı gösteriyorsa taban, yoksa üst kenar çizgiye yakındır
        let up = [-pegax_geom::math::sin(rot.to_radians()), pegax_geom::math::cos(rot.to_radians())];
        let v = if up[0] * n[0] + up[1] * n[1] > 0.0 { 1 } else { 3 };
        let p = [m[0] + n[0] * gap, m[1] + n[1] * gap, 0.0];
        out.push(text(p, height, rot, &format!("{:.*}", digits, e.length()), [1, v]));
    }
}

/// Çokgenin ağırlık merkezi; içinde değilse içindeki bir nokta.
pub fn centroid(v: &[P2]) -> P2 {
    let o = v[0];
    let (mut a, mut x, mut y) = (0.0, 0.0, 0.0);
    for i in 0..v.len() {
        let (p, q) = (v[i], v[(i + 1) % v.len()]);
        let (p, q) = ([p[0] - o[0], p[1] - o[1]], [q[0] - o[0], q[1] - o[1]]);
        let c = p[0] * q[1] - q[0] * p[1];
        a += c;
        x += (p[0] + q[0]) * c;
        y += (p[1] + q[1]) * c;
    }
    if a == 0.0 {
        return o;
    }
    let c = [o[0] + x / (3.0 * a), o[1] + y / (3.0 * a)];
    if prims::inside(v, c) {
        return c;
    }
    // yatay kesitin en geniş iç aralığının ortası
    let mut xs: Vec<f64> = (0..v.len())
        .map(|i| (v[i], v[(i + 1) % v.len()]))
        .filter(|(p, q)| (p[1] > c[1]) != (q[1] > c[1]))
        .map(|(p, q)| p[0] + (q[0] - p[0]) * (c[1] - p[1]) / (q[1] - p[1]))
        .collect();
    xs.sort_by(f64::total_cmp);
    xs.as_chunks::<2>().0.iter().max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0]))).map_or(c, |w| [(w[0] + w[1]) / 2.0, c[1]])
}

//! Proje dosyası (`.pegax`): çizimi ve onun üstünde yapılan çalışmayı bir arada tutan kap ([`container`], [`file`]).
//!
//! 0.2 ve öncesinin dosyası çıplak JSON'dur ve çizimin yalnız yerini tutar; okunur, ilk kayıtta yeni biçime geçer. Kurtarma kopyası
//! hâlâ öyle yazılır: çizimi yinelemez.
//!
//! Yüzey kaynakları çalışırken katman sırasıyla, dosyada katman adıyla bağlanır: çizim başka bir programda değişince katmanların
//! sırası kayar, adı kalır.
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

mod aim;
mod cadastre;
pub mod compare;
pub mod container;
mod dig;
pub mod exchange;
pub mod faults;
pub mod file;
mod junction;
mod layers;
pub mod measure;
mod notes;
mod objects;
mod output;
pub mod package;
pub mod part;
mod points;
pub mod recovery;
pub mod refs;
mod road;
mod route;
pub mod sheets;
mod site;
mod standard;
mod surface;
mod survey;
mod symbols;
pub mod tabs;
mod tags;
mod task;
mod template;
mod utility;
mod work;

pub use cadastre::Settings as CadastreSettings;
pub use dig::{DigSettings, DigStage, RoadBench};
pub use junction::Settings as JunctionSettings;
pub use objects::Buildings;
pub use output::{Job, Output, View};
pub use package::Package;
pub use part::Inbox;
pub use pegax_edit::{Changes, LayerStyle};
pub use site::{GradingSettings, PitSettings, VolumeSettings};
pub use standard::{Rule, Standard};
pub use symbols::{symbols, Symbol};
pub use task::{Task, TaskError};
pub use utility::Settings as UtilitySettings;
pub use work::{glimpse, SaveError, SceneQuery, Work};

use pegax_model::{Document, Drawing};
use pegax_terrain::{Settings, Source};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

pub const EXTENSION: &str = "pegax";
const FORMAT: &str = "PegaXCad+";
/// Eski sürümün yanlış okuyacağı bir değişiklikte artar; eklenen isteğe bağlı alan artırmaz.
/// 2: çizimde düzenleme var ([`Project::edits`]); düzenlemesiz proje 1 yazılır, eski sürüm de açar.
const VERSION: u32 = 2;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    /// Çizim okunamadı.
    Drawing(pegax_io::Error),
    /// Proje dosyası değil ya da bozuk; ayrıntı.
    Corrupt(String),
    /// Daha yeni bir program sürümünün dosyası.
    Newer(u32),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => e.fmt(f),
            Error::Drawing(e) => e.fmt(f),
            Error::Corrupt(e) => write!(f, "proje dosyası bozuk: {e}"),
            Error::Newer(v) => write!(f, "proje dosyası daha yeni bir sürümün: {v}"),
        }
    }
}
impl std::error::Error for Error {}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}
impl From<pegax_io::Error> for Error {
    fn from(e: pegax_io::Error) -> Self {
        Error::Drawing(e)
    }
}

/// Dosya içeriğinin özeti: çizim, projeden sonra değişmiş mi?
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stamp {
    pub size: u64,
    pub hash: String,
}
impl Stamp {
    /// 8 baytlık parçalarla FNV-1a; güvenlik için değil, değişikliği fark etmek için.
    pub fn of(bytes: &[u8]) -> Stamp {
        let step = |h: u64, w: u64| (h ^ w).wrapping_mul(0x0000_0100_0000_01B3).rotate_left(29);
        let (chunks, rest) = bytes.as_chunks::<8>();
        let mut last = [0; 8];
        last[..rest.len()].copy_from_slice(rest);
        let h = chunks.iter().fold(0xCBF2_9CE4_8422_2325, |h, c| step(h, u64::from_le_bytes(*c)));
        Stamp { size: bytes.len() as u64, hash: format!("{:016x}", step(h, u64::from_le_bytes(last))) }
    }
}

/// Açık çizimin projeye giren yanı.
#[derive(Clone, Debug)]
pub struct Origin {
    pub path: PathBuf,
    pub stamp: Stamp,
    /// katmanların adı ve çizimdeki görünürlüğü, [`Drawing::layers`] sırasında
    pub layers: Vec<(String, bool)>,
    /// çizimde yapılan düzenlemeler
    pub changes: Changes,
}
impl Origin {
    /// Çizimi okur ve özetini çıkarır.
    pub fn read(path: &Path) -> Result<(Document, Stamp), pegax_io::Error> {
        pegax_io::with_bytes(path, |b| Ok((pegax_io::read_named(path, b)?, Stamp::of(b))))?
    }
    pub fn new(path: PathBuf, stamp: Stamp, drawing: &Drawing) -> Origin {
        Origin { path, stamp, layers: drawing.layers.iter().map(|l| (l.name.clone(), l.visible)).collect(), changes: Changes::default() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Reference {
    /// proje dosyasının klasörüne göre, `/` ile; başka sürücüdeyse yok
    relative: Option<String>,
    path: String,
    #[serde(flatten)]
    stamp: Stamp,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Terrain {
    settings: Settings,
    /// ayarlardaki katman sıralarının adları
    layers: BTreeMap<u32, String>,
}

/// Adıyla saklanan görünüm.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedView {
    pub name: String,
    /// tek basışla açan rakam ya da harf; yoksa boş
    pub key: String,
    pub x: f64,
    pub y: f64,
    /// ekran pikseli / m
    pub scale: f64,
    /// radyan, saat yönünün tersine
    pub turn: f64,
    /// kapalı katmanlar
    pub hidden: Vec<String>,
}

/// Nokta kodu ile sembolünün bloğu; boş ad: sembol konmaz.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CodeRule {
    pub code: String,
    pub block: String,
}

/// Öteki çalışmaların ayarları; dokunulmamışsa yok.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Modules {
    /// pafta ve çıktı
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plot: Option<pegax_plot::Settings>,
    /// ölçü ve nokta işleri
    #[serde(skip_serializing_if = "Option::is_none")]
    pub survey: Option<pegax_survey::Settings>,
    /// kadastro ve imar
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cadastre: Option<CadastreSettings>,
    /// altyapı
    #[serde(skip_serializing_if = "Option::is_none")]
    pub utility: Option<UtilitySettings>,
    /// kavşak
    #[serde(skip_serializing_if = "Option::is_none")]
    pub junction: Option<JunctionSettings>,
    /// yüzey kübajı
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume: Option<VolumeSettings>,
    /// temel kazısı
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pit: Option<PitSettings>,
    /// platformlu arazi düzenleme
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grading: Option<GradingSettings>,
    /// aşamalı kazı
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dig: Option<DigSettings>,
    /// üç boyutlu görünümde yükseltilen yapılar
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buildings: Option<Buildings>,
    /// kayıtlı görünümler
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<SavedView>,
    /// kayıtlı sorgular ve canlı kümeler
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub queries: Vec<SavedQuery>,
    /// kayıtlı çitler
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fences: Vec<SavedFence>,
    /// çit durumdaysa
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fence: Option<SavedFence>,
    /// katman durumları
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layer_states: Vec<LayerSet>,
    /// katman filtreleri
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layer_filters: Vec<LayerFilter>,
    /// elle kurulan katman grupları
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layer_groups: Vec<LayerGroup>,
    /// çizimin uyacağı katman standardı; kitaplık değişse de proje kendi kopyasını tutar
    #[serde(skip_serializing_if = "Option::is_none")]
    pub standard: Option<Standard>,
    /// ek veri alanları
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub data_fields: Vec<String>,
    /// nokta kodunun sembolü; hazır kodlardan önce gelir
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub code_rules: Vec<CodeRule>,
    /// açı birimi ve yönü
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angles: Option<Angles>,
    /// seçilen datum dönüşüm parametreleri, EPSG işlem kodları; verilmeyen datumda kütüphanenin seçimi
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shifts: Vec<i32>,
    /// paftalar, sekmelerin sırasında
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sheets: Vec<pegax_plot::Layout>,
    /// adlı sayfa ayarları
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub setups: Vec<pegax_plot::Setup>,
    /// referans dosyalar
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<refs::Attached>,
    /// projenin kurulduğu paket
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package: Option<package::Stamp>,
    /// sayıların gösterimi; hesap hep metredir
    #[serde(skip_serializing_if = "Option::is_none")]
    pub units: Option<Units>,
    /// işlem günlüğü, eskiden yeniye
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub journal: Vec<Act>,
    /// daha yeni bir sürümün ayarları: anlaşılmaz ama kayıtta korunur
    #[serde(flatten)]
    pub more: serde_json::Map<String, serde_json::Value>,
}

/// Uzunluk, alan ve hacmin gösterim birimi ve basamakları.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Units {
    /// `m`, `km`, `cm`, `mm`, `ft`
    pub length: String,
    /// `m2`, `da`, `ha`, `km2`, `ft2`, `ac`
    pub area: String,
    /// `m3`, `ft3`, `yd3`
    pub volume: String,
    /// uzunluk, alan, hacim, açı
    pub digits: [u8; 4],
}
impl Default for Units {
    fn default() -> Self {
        Units { length: "m".into(), area: "m2".into(), volume: "m3".into(), digits: [3, 2, 2, 4] }
    }
}
/// Günlüğün bir satırı.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Act {
    /// Unix milisaniyesi
    pub at: u64,
    pub who: String,
    /// komutun kimliği; `undo`, `redo`, `save`, `open` de olur
    pub cmd: String,
    /// değişen nesne
    #[serde(skip_serializing_if = "is_zero")]
    pub count: usize,
    /// makro, paket ya da dosya adı
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
}
fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// Katman durumu: görünürlük ve özelliklerin adlı kopyası.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerSet {
    pub name: String,
    /// ad, görünür mü, özellikler
    pub layers: Vec<(String, bool, LayerStyle)>,
}
/// Katman filtresi; boş koşul aranmaz.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayerFilter {
    pub name: String,
    /// ad kalıbı (`YOL_*`); virgülle birden çok
    pub text: String,
    /// `used`, `empty`, `hidden`, `frozen`, `locked`, `noPlot`, `current`, `odd` (standarda uymayan)
    pub states: Vec<String>,
    /// çizgi tipi
    pub linetype: String,
    /// `#RRGGBB`
    pub color: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerGroup {
    pub name: String,
    pub layers: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedQuery {
    pub name: String,
    pub text: String,
    /// canlı küme: çizim değiştikçe yenilenir
    #[serde(default)]
    pub live: bool,
    /// nokta grubu: üyeleri çizimde bu renkle işaretlenir
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedFence {
    #[serde(default)]
    pub name: String,
    pub fence: pegax_edit::Fence,
    #[serde(default)]
    pub mode: pegax_edit::FenceMode,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Angles {
    pub unit: AngleUnit,
    /// jeodezik: kuzeyden saat yönünde; değilse doğudan saat yönünün tersine
    pub geodetic: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AngleUnit {
    Grad,
    Degree,
}

/// Dosyanın içeriği.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    format: String,
    version: u32,
    drawing: Reference,
    /// EPSG
    pub crs: i32,
    /// katman görünürlükleri, adıyla
    #[serde(default)]
    layers: BTreeMap<String, bool>,
    /// arazi paneli açık mı
    #[serde(default)]
    pub terrain_open: bool,
    /// arazi ve yol çalışması; yoksa dokunulmamış
    #[serde(default)]
    terrain: Option<Terrain>,
    #[serde(default)]
    pub modules: Modules,
    /// çizimin düzenlemeleri
    #[serde(default, skip_serializing_if = "Changes::is_empty")]
    edits: Changes,
    /// çizim ve düzenlemeleri bu dosyanın içinde: düzenlemeleri açılan çalışma zaten tutar
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    embedded: bool,
}

/// Arayüzün kaydedilecek durumu.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub crs: i32,
    /// [`Drawing::layers`] sırasında
    pub visible: Vec<bool>,
    pub terrain_open: bool,
    pub terrain: Option<Settings>,
    #[serde(default)]
    pub modules: Modules,
}

/// Projenin açık çizime uygulanmışı.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Restored {
    pub visible: Vec<bool>,
    pub terrain: Option<Settings>,
    pub modules: Modules,
    /// çalışmanın dayandığı, çizimde artık bulunmayan katmanlar; onlara bağlı ayarlar düşer
    pub missing: Vec<String>,
    /// çizim, proje kaydedildikten sonra değişmiş
    pub changed: bool,
    /// çizim değiştiği için uygulanamayan silme sayısı
    pub skipped: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Opened {
    pub project: Project,
    /// bulunan çizim; `None`: ne projeye göre ne de eski yerinde
    pub drawing: Option<PathBuf>,
    /// projedeki yolu
    pub wanted: String,
    /// dosyasız çizim: boş çizimle başlanır
    pub blank: bool,
}

fn layer_of(s: &mut Source) -> Option<&mut u32> {
    match s {
        Source::None | Source::Named { .. } => None,
        Source::Triangles { layer } | Source::Points { layer } => layer.as_mut(),
    }
}

/// `to`'nun `folder`'a göre yolu.
fn relative(folder: &Path, to: &Path) -> Option<String> {
    let (a, b): (Vec<_>, Vec<_>) = (folder.components().collect(), to.components().collect());
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    // ortak kök yoksa (başka sürücü, göreli yol) anlatılamaz
    if same == 0 {
        return None;
    }
    let mut parts = vec!["..".to_owned(); a.len() - same];
    for c in &b[same..] {
        let Component::Normal(n) = c else { return None };
        parts.push(n.to_str()?.to_owned());
    }
    Some(parts.join("/"))
}

impl Project {
    fn new(file: &Path, origin: &Origin, state: State) -> Project {
        let full = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_owned());
        let blank = origin.path.as_os_str().is_empty();
        let mut modules = state.modules;
        let (file, drawing) = (full(file), if blank { PathBuf::new() } else { full(&origin.path) });
        let terrain = state.terrain.map(|mut settings| {
            let mut used: BTreeSet<u32> = settings.sources_mut().filter_map(|s| layer_of(s).copied()).collect();
            used.extend(settings.surfaces.iter_mut().flat_map(|n| &mut n.inputs).filter_map(|i| i.layer_mut().copied()));
            let name = |l: u32| origin.layers.get(l as usize).map(|n| (l, n.0.clone()));
            Terrain { layers: used.into_iter().filter_map(name).collect(), settings }
        });
        for r in &mut modules.references {
            let folder = file.parent().filter(|_| !r.absolute);
            r.relative = folder.and_then(|f| relative(f, &full(Path::new(&r.path))));
        }
        Project {
            format: FORMAT.into(),
            version: if origin.changes.is_empty() && !blank { 1 } else { VERSION },
            drawing: Reference {
                relative: if blank { None } else { file.parent().and_then(|f| relative(f, &drawing)) },
                path: drawing.to_string_lossy().into_owned(),
                stamp: origin.stamp.clone(),
            },
            crs: state.crs,
            layers: origin.layers.iter().zip(&state.visible).map(|(l, v)| (l.0.clone(), *v)).collect(),
            terrain_open: state.terrain_open,
            terrain,
            modules,
            edits: origin.changes.clone(),
            embedded: false,
        }
    }
    fn is_blank(&self) -> bool {
        self.drawing.path.is_empty()
    }

    pub fn parse(bytes: &[u8]) -> Result<Project, Error> {
        #[derive(Deserialize)]
        struct Head {
            format: String,
            version: u32,
        }
        let corrupt = |e: serde_json::Error| Error::Corrupt(e.to_string());
        let head: Head = serde_json::from_slice(bytes).map_err(corrupt)?;
        if head.format != FORMAT {
            return Err(Error::Corrupt(head.format));
        }
        if head.version > VERSION {
            return Err(Error::Newer(head.version));
        }
        serde_json::from_slice(bytes).map_err(corrupt)
    }

    /// Çalışmayı açık çizimin katmanlarına bağlar.
    pub fn restore(&self, origin: &Origin) -> Restored {
        let mut missing = BTreeSet::new();
        let terrain = self.terrain.clone().map(|Terrain { mut settings, layers }| {
            for n in &mut settings.surfaces {
                n.inputs.retain_mut(|i| {
                    let Some(l) = i.layer_mut() else { return true };
                    let name = layers.get(l);
                    let at = name.and_then(|n| origin.layers.iter().position(|o| o.0 == *n));
                    match at {
                        Some(i) => *l = i as u32,
                        None => drop(missing.insert(name.cloned().unwrap_or_else(|| l.to_string()))),
                    }
                    at.is_some()
                });
            }
            for s in settings.sources_mut() {
                let Some(l) = layer_of(s) else { continue };
                let name = layers.get(l);
                if let Some(i) = name.and_then(|n| origin.layers.iter().position(|o| o.0 == *n)) {
                    *l = i as u32;
                } else {
                    missing.insert(name.cloned().unwrap_or_else(|| l.to_string()));
                    *s = Source::None;
                }
            }
            // kaynağı kalmayan düzeltme uygulanamaz
            settings.edits.retain(|e| e.source != Source::None);
            settings
        });
        Restored {
            visible: origin.layers.iter().map(|(n, v)| self.layers.get(n).copied().unwrap_or(*v)).collect(),
            terrain,
            modules: self.modules.clone(),
            missing: missing.into_iter().collect(),
            changed: self.drawing.stamp != origin.stamp,
            skipped: 0,
        }
    }
}

/// Projenin çizimi: önce projeye göre (klasör birlikte taşınmış olabilir), sonra kayıttaki yerinde.
fn find(project: &Project, file: &Path) -> Option<PathBuf> {
    let near = project.drawing.relative.as_ref().and_then(|r| {
        let mut p = std::path::absolute(file).ok()?.parent()?.to_owned();
        for part in r.split('/') {
            if part == ".." {
                p.pop();
            } else {
                p.push(part);
            }
        }
        Some(p)
    });
    near.into_iter().chain([PathBuf::from(&project.drawing.path)]).find(|p| p.is_file())
}

/// Projeyi okur ve çizimini arar; çizimi içindeyse dosyanın kendisidir.
pub fn open(file: &Path) -> Result<Opened, Error> {
    let project = pegax_io::with_bytes(file, |b| if container::is_container(b) { file::project(b) } else { Project::parse(b) })??;
    if project.embedded {
        let wanted = file.to_string_lossy().into_owned();
        return Ok(Opened { drawing: Some(file.to_owned()), wanted, blank: false, project });
    }
    Ok(Opened { drawing: find(&project, file), wanted: project.drawing.path.clone(), blank: project.is_blank(), project })
}

/// Uzantı eksikse eklenir.
fn with_extension(file: &Path, extension: &str) -> PathBuf {
    if file.extension().is_some_and(|e| e.eq_ignore_ascii_case(extension)) {
        return file.to_owned();
    }
    let mut name = file.as_os_str().to_owned();
    name.push(format!(".{extension}"));
    name.into()
}

/// 0.2'nin proje dosyası (JSON; çizimin yalnız yeri): eski dosyaların açıldığını sınamak için. Program [`Work::save_project`] ile yazar.
pub fn save(file: &Path, origin: &Origin, state: State) -> std::io::Result<PathBuf> {
    let file = with_extension(file, EXTENSION);
    let project = Project::new(&file, origin, state);
    pegax_io::replace(&file, |out| -> std::io::Result<()> {
        serde_json::to_writer_pretty(&mut *out, &project)?;
        out.write_all(b"\n")
    })?;
    Ok(file)
}

/// Yolu (`road`) ya da zemini yeni bir dosyaya yazar; biçimi uzantı belirler: DWG, NCZ (çizim) ya da LandXML (güzergâh, üçgenler).
pub fn export(terrain: &pegax_terrain::Terrain, path: &Path, road: bool) -> Result<pegax_io::Summary, pegax_io::SaveError> {
    if pegax_landxml::is_path(path) {
        let name = path.file_stem().map_or_else(Default::default, |n| n.to_string_lossy());
        return pegax_io::replace(path, |out| Ok(pegax_io::Summary { written: terrain.landxml(road, &name, out)?, ..Default::default() }));
    }
    let doc = if road { terrain.road_document() } else { terrain.document() };
    pegax_io::save(path, &doc.ok_or_else(|| std::io::Error::other("yazılacak yol ya da yüzey yok"))?)
}

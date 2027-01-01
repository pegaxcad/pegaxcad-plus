//! Açık çizim: düzenleyici, arazi çalışması ve dosyanın kendisi birlikte. Masaüstü kabuğu ve arayüz testi bunu kullanır.

use crate::cadastre::Land;
use crate::objects::{buildings, objects, Buildings};
use crate::utility::solids;
use crate::{Origin, Project, Restored, Stamp, UtilitySettings};
use pegax_cadastre::polygon::Arcs;
use pegax_edit::Editor;
use pegax_model::{wire, Drawing};
use pegax_terrain::Terrain;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

/// Pafta ölçeğine göre çizimler: ölçek, çizim.
type Scaled = Vec<(f64, Arc<Drawing>)>;

pub struct Work {
    editor: Mutex<Editor>,
    terrain: Arc<Terrain>,
    /// arazi yüzeylerinin kurulduğu çizimin numarası ([`Editor::revision`])
    based: Mutex<u64>,
    /// çizimin okunduğu dosya: ona kendiliğinden hiçbir şey yazılmaz. Yeni çizimde boş
    source: PathBuf,
    /// çizimin kurtarma kopyasında gösterilen yeri ve özeti: proje kaydedilince proje dosyasının kendisidir
    pub(crate) home: Mutex<(PathBuf, Stamp)>,
    pub(crate) store: Mutex<crate::file::Store>,
    /// çizimin şimdiki halinin ekran geometrisi, düzenleme numarasıyla
    drawn: Mutex<(u64, Scaled)>,
    pub(crate) refs: Mutex<crate::refs::Open>,
    pub(crate) batch: Mutex<crate::sheets::Batch>,
    /// son karşılaştırmanın ekran verisi
    pub(crate) compared: Mutex<Vec<u8>>,
}

/// Üç boyutlu görünümde istenenler.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SceneQuery {
    /// araziye serilecek katmanlar
    pub visible: Option<Vec<bool>>,
    /// 3B yüzler ve kotlu çizgiler kendi kotunda
    pub objects: bool,
    pub utility: Option<UtilitySettings>,
    pub buildings: Option<Buildings>,
    /// zeminin karşılaştırılan yüzeyle farkı
    pub difference: bool,
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Büyük çizim açılırken gösterilecek seyrek görüntünün ekran verisi ([`pegax_io::glimpse`]); yoksa boş.
pub fn glimpse(path: &Path) -> Vec<u8> {
    pegax_io::glimpse(path).map_or(vec![], |d| wire::encode(&pegax_model::tessellate(&d, Default::default())))
}

impl Work {
    /// Çizimi açar; ekran verisini ikili tampon olarak verir (`pegax_model::wire`).
    ///
    /// Proje dosyası verilirse içindeki çizimdir; düzenlemeleri [`Work::restore`] uygular.
    pub fn open(path: PathBuf) -> Result<(Work, Vec<u8>), crate::Error> {
        let inner = pegax_io::with_bytes(&path, |b| crate::container::is_container(b).then(|| crate::file::Inside::read(b)))?;
        if let Some(inner) = inner {
            let crate::file::Inside { doc, stamp, store } = inner?;
            return Ok(Work::new(doc, path, stamp, Some(store)));
        }
        let (doc, stamp) = Origin::read(&path)?;
        Ok(Work::new(doc, path, stamp, None))
    }
    /// Boş çizim.
    pub fn blank() -> (Work, Vec<u8>) {
        Work::new(pegax_edit::blank(), PathBuf::new(), Stamp::default(), None)
    }
    fn new(doc: pegax_model::Document, path: PathBuf, stamp: Stamp, store: Option<crate::file::Store>) -> (Work, Vec<u8>) {
        let store = store.unwrap_or_else(|| crate::file::Store::start(&doc));
        let (editor, mut drawing) = Editor::new(doc);
        let terrain = Arc::new(Terrain::new(editor.doc(), &mut drawing));
        let bytes = wire::encode(&drawing);
        let work = Work {
            editor: Mutex::new(editor),
            terrain,
            based: Mutex::new(0),
            source: path.clone(),
            home: Mutex::new((path, stamp)),
            store: Mutex::new(store),
            drawn: Default::default(),
            refs: Default::default(),
            batch: Default::default(),
            compared: Default::default(),
        };
        (work, bytes)
    }
    /// Kendi içinde kilitlenir: [`Work::edit`](Self::edit) ile aynı iş parçacığında iç içe kullanılmaz.
    pub fn editor(&self) -> MutexGuard<'_, Editor> {
        lock(&self.editor)
    }
    /// Ekranın düzenleme sonrası verisi: `redraw` ise bütün çizim baştan, değilse yalnız eklenenler.
    pub fn view(&self, redraw: bool) -> Vec<u8> {
        let mut e = self.editor();
        wire::encode(&if redraw { e.redraw() } else { e.additions() })
    }
    /// Çok yakın bakışta kutunun kesin çizimi ([`Editor::detail`]); çok nesne varsa boş.
    pub fn detail(&self, q: [f64; 4]) -> Vec<u8> {
        self.editor().detail(q, 20_000).map_or(vec![], |d| wire::encode(&d))
    }
    /// Vurgulanacak nesneler ([`Editor::glow`]).
    pub fn glow(&self, ids: &[u32]) -> Vec<u8> {
        wire::encode(&self.editor().glow(ids))
    }
    /// Son kurulduğu haliyle arazi.
    pub fn terrain(&self) -> &Terrain {
        &self.terrain
    }
    pub(crate) fn terrain_shared(&self) -> Arc<Terrain> {
        self.terrain.clone()
    }
    /// Çizimin şimdiki haline göre arazi: düzenleme olduysa yüzey kaynakları yenilenir, ona bağlı zincir yeniden hesaplanır.
    pub fn current_terrain(&self) -> &Terrain {
        // süren hesap eski çizimindir
        let e = self.editor();
        let mut based = lock(&self.based);
        if *based != e.revision() {
            *based = e.revision();
            let mut d: Drawing = pegax_model::tessellate(e.doc(), Default::default());
            self.terrain.rebase(e.doc(), &mut d);
        }
        &self.terrain
    }
    /// Çizimin şimdiki hali (çıktı ve ölçümler için); düzenleme olmadıkça bir kez üretilir.
    pub fn drawing(&self) -> Arc<Drawing> {
        let scale = self.editor().drawing_scale();
        self.drawing_at(scale)
    }
    /// Çizimin bu ölçekli pafta penceresindeki hali.
    pub(crate) fn drawing_at(&self, scale: f64) -> Arc<Drawing> {
        /// saklanan ölçek sayısı
        const KEPT: usize = 4;
        let mut e = self.editor();
        let mut drawn = lock(&self.drawn);
        if drawn.0 != e.revision() {
            *drawn = (e.revision(), vec![]);
        }
        if let Some(d) = drawn.1.iter().find(|d| d.0 == scale) {
            return d.1.clone();
        }
        let d = drawn_at(&mut e, scale);
        if drawn.1.len() == KEPT {
            drawn.1.remove(0);
        }
        drawn.1.push((scale, d.clone()));
        d
    }
    /// Üç boyutlu görünüm ([`pegax_terrain::scene::Scene::encode`]); yüzey kurulmadıysa boş. `visible` katmanlar araziye serilir,
    /// `utility` verilirse borular da eklenir.
    pub fn scene(&self, q: &SceneQuery) -> Vec<u8> {
        let drawing = q.visible.as_ref().map(|_| self.drawing());
        let terrain = self.terrain();
        let o = q.visible.as_ref().filter(|_| q.objects).map(|v| {
            let e = self.editor();
            objects(e.doc(), terrain, &e.on_layers(v))
        });
        let taken = o.as_ref().map_or_else(Default::default, |o| o.taken.clone());
        let drawn = drawing.as_deref().zip(q.visible.as_deref()).map(|(d, v)| (d, v, &taken));
        let Some(mut s) = terrain.scene(drawn, q.difference) else { return vec![] };
        if let Some(o) = o {
            s.meshes.extend(o.meshes);
            s.partial |= o.partial;
        }
        let e = self.editor();
        let mut land = Land { editor: &e, arcs: Arcs::default() };
        if let Some(u) = &q.utility {
            s.meshes.extend(solids(&mut land, terrain, u));
        }
        if let Some(b) = &q.buildings {
            let (mesh, count) = buildings(&mut land, terrain, b);
            s.meshes.push(mesh);
            s.buildings = count;
        }
        s.encode()
    }
    /// Projeye girecek hali.
    pub fn origin(&self) -> Origin {
        let e = self.editor();
        let (path, stamp) = lock(&self.home).clone();
        Origin { path, stamp, layers: e.doc().layers.iter().map(|l| (l.name.clone(), l.visible)).collect(), changes: e.changes() }
    }
    /// Projedeki düzenlemeleri uygular, çalışmayı çizimin katmanlarına bağlar. Yeni açılmış çizimde çağrılır.
    pub fn restore(&self, p: &Project) -> Restored {
        let skipped = {
            let inside = lock(&self.store).pending.take().filter(|_| p.embedded);
            let same = p.drawing.stamp == lock(&self.home).1;
            let mut e = self.editor();
            if e.revision() == 0 {
                e.restore(inside.as_ref().unwrap_or(&p.edits), same)
            } else {
                0
            }
        };
        Restored { skipped, ..p.restore(&self.origin()) }
    }
    /// Çizimin açıldığı dosya mı?
    pub(crate) fn is_own(&self, path: &Path) -> bool {
        std::fs::canonicalize(path).is_ok_and(|p| std::fs::canonicalize(&self.source).is_ok_and(|q| p == q))
    }
    /// Çizimi uzantısına göre DWG 2000 ya da NCZ olarak yazar. Düzenlenmiş çizim kendi dosyasının üstüne yazılmaz: proje,
    /// düzenlemeleri o dosyaya göre tutar.
    pub fn save(&self, path: &Path) -> Result<pegax_io::Summary, SaveError> {
        let e = self.editor();
        if !e.changes().is_empty() && self.is_own(path) {
            return Err(SaveError::InPlace);
        }
        Ok(pegax_io::save(path, e.ordered().as_ref().unwrap_or(e.doc()))?)
    }
}

/// Çizimin kâğıda gidecek hali.
pub(crate) fn drawn_at(e: &mut Editor, scale: f64) -> Arc<Drawing> {
    let options = pegax_model::tessellate::Options { line_types: true, by_index: true, guides: false, ..Default::default() };
    Arc::new(e.at_scale(scale, |doc| pegax_model::tessellate(doc, options)))
}

#[derive(Debug)]
pub enum SaveError {
    /// düzenlenmiş çizim, açıldığı dosyanın üstüne kaydedilmek isteniyor
    InPlace,
    Io(pegax_io::SaveError),
}
impl From<pegax_io::SaveError> for SaveError {
    fn from(e: pegax_io::SaveError) -> Self {
        SaveError::Io(e)
    }
}

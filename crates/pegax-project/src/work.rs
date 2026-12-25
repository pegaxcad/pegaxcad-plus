//! Açık çizim: düzenleyici, arazi çalışması ve dosyanın kendisi birlikte. Masaüstü kabuğu ve arayüz testi bunu kullanır.

use crate::cadastre::Land;
use crate::utility::solids;
use crate::{Origin, Project, Restored, Stamp, UtilitySettings};
use pegax_cadastre::polygon::Arcs;
use pegax_edit::Editor;
use pegax_model::{wire, Drawing};
use pegax_terrain::Terrain;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

pub struct Work {
    editor: Mutex<Editor>,
    terrain: Arc<Terrain>,
    /// arazi yüzeylerinin kurulduğu çizimin numarası ([`Editor::revision`])
    based: Mutex<u64>,
    /// dosyası olmayan yeni çizimde boş
    path: PathBuf,
    stamp: Stamp,
    /// çizimin şimdiki halinin ekran geometrisi, düzenleme numarasıyla
    drawn: Mutex<Option<(u64, Arc<Drawing>)>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Work {
    /// Çizimi açar; ekran verisini ikili tampon olarak verir (`pegax_model::wire`).
    pub fn open(path: PathBuf) -> Result<(Work, Vec<u8>), pegax_io::Error> {
        let (doc, stamp) = Origin::read(&path)?;
        Ok(Work::new(doc, path, stamp))
    }
    /// Boş çizim.
    pub fn blank() -> (Work, Vec<u8>) {
        Work::new(pegax_edit::blank(), PathBuf::new(), Stamp::default())
    }
    fn new(doc: pegax_model::Document, path: PathBuf, stamp: Stamp) -> (Work, Vec<u8>) {
        let (editor, mut drawing) = Editor::new(doc);
        let terrain = Arc::new(Terrain::new(editor.doc(), &mut drawing));
        let bytes = wire::encode(&drawing);
        (Work { editor: Mutex::new(editor), terrain, based: Mutex::new(0), path, stamp, drawn: Mutex::new(None) }, bytes)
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
        let e = self.editor();
        let mut drawn = lock(&self.drawn);
        match &*drawn {
            Some((n, d)) if *n == e.revision() => d.clone(),
            _ => {
                let options = pegax_model::tessellate::Options { line_types: true, guides: false, ..Default::default() };
                let d = Arc::new(pegax_model::tessellate(e.doc(), options));
                *drawn = Some((e.revision(), d.clone()));
                d
            }
        }
    }
    /// Üç boyutlu görünüm ([`pegax_terrain::scene::Scene::encode`]); yüzey kurulmadıysa boş. `visible` katmanlar araziye serilir,
    /// `utility` verilirse borular da eklenir.
    pub fn scene(&self, visible: Option<&[bool]>, utility: Option<&UtilitySettings>) -> Vec<u8> {
        let drawing = visible.map(|_| self.drawing());
        let terrain = self.terrain();
        let Some(mut s) = terrain.scene(drawing.as_deref().zip(visible)) else { return vec![] };
        if let Some(u) = utility {
            let e = self.editor();
            s.meshes.extend(solids(&mut Land { editor: &e, arcs: Arcs::default() }, terrain, u));
        }
        s.encode()
    }
    /// Projeye girecek hali.
    pub fn origin(&self) -> Origin {
        let e = self.editor();
        Origin {
            path: self.path.clone(),
            stamp: self.stamp.clone(),
            layers: e.doc().layers.iter().map(|l| (l.name.clone(), l.visible)).collect(),
            changes: e.changes(),
        }
    }
    /// Projedeki düzenlemeleri uygular, çalışmayı çizimin katmanlarına bağlar. Yeni açılmış çizimde çağrılır.
    pub fn restore(&self, p: &Project) -> Restored {
        let skipped = {
            let mut e = self.editor();
            if e.revision() == 0 {
                e.restore(&p.edits, p.drawing.stamp == self.stamp)
            } else {
                0
            }
        };
        Restored { skipped, ..p.restore(&self.origin()) }
    }
    /// Çizimin açıldığı dosya mı?
    pub(crate) fn is_own(&self, path: &Path) -> bool {
        std::fs::canonicalize(path).is_ok_and(|p| std::fs::canonicalize(&self.path).is_ok_and(|q| p == q))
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

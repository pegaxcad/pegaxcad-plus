//! Çizimi içinde taşıyan proje dosyası ve onun parçaları.
//!
//! Bölümler: `PROJE` (JSON: [`Project`]), `CIZIM` (çizimin açıldığı hali, [`pegax_model::codec`]), `DEGISIKLIK` (JSON: [`Changes`], eklenen
//! nesneler olmadan), `EKLENEN` (eklenen nesneler, `codec`). Çizim açıldıktan sonra `CIZIM` değişmez: kimlikler ona göre sayılır; her
//! kayıtta aynı baytlar yazılır, yalnız değişiklikler yeniden sıkıştırılır.

use crate::container::{self, Section};
use crate::work::lock;
use crate::{Changes, Error, Project, Stamp, State, Work, EXTENSION};
use pegax_model::{codec, Document, Entity};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;

const PROJECT: &str = "PROJE";
const DRAWING: &str = "CIZIM";
const CHANGES: &str = "DEGISIKLIK";
const ADDED: &str = "EKLENEN";
/// Eski biçimin, üstüne yazılmadan önceki kopyası.
const KEPT: &str = "yedek";

/// Çizimin dosyaya girecek hali. İçe aktarılan çizimde arkada hazırlanır: açılış beklemez.
pub(crate) enum Base {
    Running(JoinHandle<Section>),
    Ready(Section),
}
pub(crate) struct Store {
    base: Option<Base>,
    /// dosyadaki düzenlemeler, uygulanana kadar
    pub(crate) pending: Option<Changes>,
    /// daha yeni sürümün bölümleri: anlaşılmaz, kayıtta korunur
    unknown: Vec<Section>,
}
impl Store {
    pub(crate) fn start(doc: &Document) -> Store {
        let copy = Arc::new(doc.clone());
        let base = std::thread::spawn(move || Section::new(DRAWING, &codec::encode(&copy)));
        Store { base: Some(Base::Running(base)), pending: None, unknown: vec![] }
    }
    fn base(&mut self) -> Result<Section, Error> {
        let section = match self.base.take() {
            Some(Base::Ready(s)) => s,
            Some(Base::Running(h)) => h.join().map_err(|_| Error::Corrupt(DRAWING.into()))?,
            None => return Err(Error::Corrupt(DRAWING.into())),
        };
        self.base = Some(Base::Ready(section.clone()));
        Ok(section)
    }
}

/// Proje dosyasından okunan çizim.
pub(crate) struct Inside {
    pub doc: Document,
    pub stamp: Stamp,
    pub store: Store,
}
fn find<'a>(list: &'a [Section], name: &str) -> Result<&'a Section, Error> {
    list.iter().find(|s| s.name == name).ok_or_else(|| Error::Corrupt(name.to_owned()))
}
fn decode(s: &Section) -> Result<Document, Error> {
    codec::decode(&s.unpack()?).map_err(|e| Error::Corrupt(format!("{}: {}", s.name, e.0)))
}
impl Inside {
    pub(crate) fn read(bytes: &[u8]) -> Result<Inside, Error> {
        let list = container::read(bytes)?;
        let base = find(&list, DRAWING)?.clone();
        let doc = decode(&base)?;
        let mut changes: Changes = find(&list, CHANGES)?.read_json()?;
        let added = decode(find(&list, ADDED)?)?;
        changes.added = added.block_entities.iter().map(|e| Entity::of(&added, &e)).collect();
        let known = [PROJECT, DRAWING, CHANGES, ADDED];
        let unknown = list.into_iter().filter(|s| !known.contains(&&s.name[..])).collect();
        Ok(Inside { doc, stamp: base.stamp(), store: Store { base: Some(Base::Ready(base)), pending: Some(changes), unknown } })
    }
}
/// Dosyadaki proje; düzenlemeleri okunmaz, çizim açılınca gelir.
pub(crate) fn project(bytes: &[u8]) -> Result<Project, Error> {
    let p = Project::parse(&find(&container::read(bytes)?, PROJECT)?.unpack()?)?;
    Ok(Project { embedded: true, ..p })
}
/// Proje dosyası, 0.2'nin JSON'una eş hali: çizimin yeri dosyanın kendisidir, düzenlemeleri içindedir. İnceleme ve sınama için.
pub fn describe(path: &Path) -> Result<Project, Error> {
    let mut p = crate::open(path)?.project;
    if p.embedded {
        p.edits = pegax_io::with_bytes(path, Inside::read)??.store.pending.unwrap_or_default();
        p.embedded = false;
        p.drawing.path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned()).to_string_lossy().into_owned();
        p.drawing.relative = None;
    }
    Ok(p)
}
/// Proje dosyasının içindeki çizim, düzenlemeleriyle.
pub(crate) fn editor(path: &Path) -> Result<pegax_edit::Editor, Error> {
    let Inside { doc, store, .. } = pegax_io::with_bytes(path, Inside::read)??;
    let mut e = pegax_edit::Editor::new(doc).0;
    e.restore(&store.pending.unwrap_or_default(), true);
    Ok(e)
}

impl Work {
    /// Çalışmayı çizimiyle birlikte `.pegax` dosyasına yazar; yazılan yolu verir. Üstüne yazılan dosya eski biçimdeyse `Ad.pegax.yedek`
    /// olarak saklanır.
    pub fn save_project(&self, path: &Path, state: State) -> Result<PathBuf, Error> {
        let file = crate::with_extension(path, EXTENSION);
        let mut origin = self.origin();
        let changes = std::mem::take(&mut origin.changes);
        let mut store = lock(&self.store);
        let base = store.base()?;
        let mut added = Document::default();
        added.push_content(&changes.added);
        let added = Section::new(ADDED, &codec::encode(&added));
        let changes = Section::json(CHANGES, &Changes { added: vec![], ..changes })?;
        origin.stamp = base.stamp();
        origin.path.clone_from(&file);
        let project = Section::json(PROJECT, &Project::new(&file, &origin, state))?;
        let mut list = vec![project, base, changes, added];
        list.extend(store.unknown.iter().cloned());
        drop(store);
        keep_old(&file)?;
        pegax_io::replace(&file, |out| container::write(&list, out))?;
        *lock(&self.home) = (std::path::absolute(&file).unwrap_or_else(|_| file.clone()), origin.stamp);
        Ok(file)
    }
}

/// Eski biçimdeki dosyayı yanına `.yedek` olarak kopyalar; var olan yedek ezilmez.
fn keep_old(file: &Path) -> Result<(), Error> {
    let old = match pegax_io::with_bytes(file, |b| Project::parse(b).is_ok()) {
        Ok(old) => old,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(e.into()),
    };
    if !old {
        return Ok(());
    }
    let named = |k: usize| {
        let mut n = file.as_os_str().to_owned();
        n.push(if k == 0 { format!(".{KEPT}") } else { format!(".{KEPT}{}", k + 1) });
        PathBuf::from(n)
    };
    let to = (0..).map(named).find(|p| !p.exists()).unwrap_or_else(|| named(0));
    std::fs::copy(file, to)?;
    Ok(())
}

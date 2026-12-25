//! Otomatik kayıt: kaydedilmemiş çalışmanın kurtarma kopyası. Kullanıcının proje dosyasına dokunmaz.
//!
//! Her pencere kendi yuvasına yazar: `<ad>.pegax` (proje biçiminde, `recovery` alanı fazladan) ve yanında, pencere yaşadıkça kilitli
//! duran `<ad>.kilit`. Çalışma kaydedilince ya da bırakılınca yuva silinir. Program çökerse kilidi işletim sistemi bırakır: kilitsiz
//! kopya sahipsizdir, kurtarılabilir.

use crate::{find, Error, Origin, Project, State, EXTENSION};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Meta {
    /// yazıldığı an, Unix milisaniyesi
    saved: u64,
    /// çalışmanın proje dosyası; hiç kaydedilmediyse yok
    file: Option<PathBuf>,
}

/// Kurtarılabilecek çalışma.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Found {
    pub id: String,
    pub saved: u64,
    pub file: Option<PathBuf>,
    pub drawing: String,
    /// proje dosyası kopyadan sonra yeniden yazılmış: üstüne kaydetmek yeni çalışmayı siler
    pub newer: bool,
    /// bu pencerenin kendi kopyası
    pub own: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Recovered {
    pub project: Project,
    /// bulunan çizim ([`crate::Opened`] gibi)
    pub drawing: Option<PathBuf>,
    pub wanted: String,
    pub blank: bool,
    pub file: Option<PathBuf>,
    pub newer: bool,
}

/// Bir pencerenin kurtarma yuvası; ilk yazışta açılır. Bırakılınca (`drop`) kilit kalkar, kopya kalır.
#[derive(Debug)]
pub struct Recovery {
    folder: PathBuf,
    slot: Option<(String, File)>,
}

fn millis(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn remove(path: &Path) -> io::Result<()> {
    std::fs::remove_file(path).or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
}

impl Meta {
    fn newer(&self) -> bool {
        let written = self.file.as_ref().and_then(|f| std::fs::metadata(f).ok()?.modified().ok());
        written.is_some_and(|t| millis(t) > self.saved)
    }
}

impl Recovery {
    pub fn new(folder: PathBuf) -> Recovery {
        Recovery { folder, slot: None }
    }
    fn data(&self, id: &str) -> PathBuf {
        self.folder.join(format!("{id}.{EXTENSION}"))
    }
    fn key(&self, id: &str) -> PathBuf {
        self.folder.join(format!("{id}.kilit"))
    }
    /// Yuvayı kilitler; başka bir pencereninse hata.
    fn lock(&self, id: &str) -> io::Result<File> {
        // ad arayüzden gelir: klasörün dışını gösteremez
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let f = File::options().write(true).create(true).truncate(false).open(self.key(id))?;
        f.try_lock()?;
        Ok(f)
    }
    fn owns(&self, id: &str) -> bool {
        self.slot.as_ref().is_some_and(|s| s.0 == id)
    }
    fn read(&self, id: &str) -> Result<(Meta, Project), Error> {
        #[derive(Deserialize)]
        struct Copy {
            recovery: Meta,
        }
        let bytes = std::fs::read(self.data(id))?;
        let project = Project::parse(&bytes)?;
        let copy: Copy = serde_json::from_slice(&bytes).map_err(|e| Error::Corrupt(e.to_string()))?;
        Ok((copy.recovery, project))
    }

    /// Çalışmayı yuvaya yazar. `file`: açık proje dosyası.
    pub fn write(&mut self, origin: &Origin, file: Option<PathBuf>, state: State) -> io::Result<()> {
        #[derive(Serialize)]
        struct Copy {
            #[serde(flatten)]
            project: Project,
            recovery: Meta,
        }
        let now = millis(SystemTime::now());
        let id = match &self.slot {
            Some(s) => s.0.clone(),
            None => {
                std::fs::create_dir_all(&self.folder)?;
                // aynı milisaniyede yazan öteki sekmenin adı doludur: sıradaki boş ad alınır
                let mut at = now;
                loop {
                    let id = format!("{}-{at}", std::process::id());
                    match self.lock(&id) {
                        Ok(key) => {
                            self.slot = Some((id.clone(), key));
                            break id;
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => at += 1,
                        Err(e) => return Err(e),
                    }
                }
            }
        };
        let path = self.data(&id);
        let project = Project::new(file.as_deref().unwrap_or(&path), origin, state);
        let copy = Copy { project, recovery: Meta { saved: now, file } };
        pegax_io::replace(&path, |out| -> io::Result<()> {
            serde_json::to_writer(&mut *out, &copy)?;
            out.write_all(b"\n")
        })
    }

    /// Çalışma kaydedildi ya da bırakıldı: kopya silinir.
    pub fn clear(&mut self) -> io::Result<()> {
        let Some((id, _)) = &self.slot else { return Ok(()) };
        let (data, key) = (self.data(id), self.key(id));
        // önce kopya: kilitsiz kalan kopya başka pencerede kurtarılacak çalışma gibi görünür
        remove(&data)?;
        self.slot = None;
        remove(&key)
    }

    /// Sahipsiz kopyalar, yeniden eskiye. Bu pencerenin kendi kopyası da sayılır: arayüz yeniden yüklenmiş olabilir.
    pub fn list(&self) -> Vec<Found> {
        let mut out: Vec<Found> = std::fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .filter_map(|e| {
                let path = e.ok()?.path();
                let id = path.file_stem()?.to_str()?.to_owned();
                if path.extension()? != EXTENSION || !(self.owns(&id) || self.lock(&id).is_ok()) {
                    return None;
                }
                let (meta, project) = self.read(&id).ok()?;
                Some(Found {
                    newer: meta.newer(),
                    own: self.owns(&id),
                    id,
                    saved: meta.saved,
                    file: meta.file,
                    drawing: project.drawing.path,
                })
            })
            .collect();
        out.sort_by(|a, b| b.saved.cmp(&a.saved).then_with(|| a.id.cmp(&b.id)));
        out
    }

    /// Kopyayı okur ve yuvasını üstlenir: çalışma sürerken aynı kopya güncellenir, kaydedilince silinir.
    pub fn open(&mut self, id: &str) -> Result<Recovered, Error> {
        let lock = if self.owns(id) { None } else { Some(self.lock(id)?) };
        let (meta, project) = self.read(id)?;
        if let Some(lock) = lock {
            self.slot = Some((id.to_owned(), lock));
        }
        let drawing = find(&project, meta.file.as_deref().unwrap_or(&self.data(id)));
        Ok(Recovered {
            drawing,
            wanted: project.drawing.path.clone(),
            blank: project.is_blank(),
            project,
            newer: meta.newer(),
            file: meta.file,
        })
    }

    /// Kurtarma tamamlanamadı: kopya yerinde kalır, yeniden denenebilir.
    pub fn release(&mut self) {
        self.slot = None;
    }

    /// Kullanıcı kopyayı istemiyor.
    pub fn discard(&mut self, id: &str) -> io::Result<()> {
        if self.owns(id) {
            return self.clear();
        }
        let lock = self.lock(id)?;
        remove(&self.data(id))?;
        drop(lock);
        remove(&self.key(id))
    }
}

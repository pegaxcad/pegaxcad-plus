//! Bir pencerede açık çizimler (sekmeler). Her sekmenin kendi çizimi, geri alma geçmişi, arazi hesabı ve kurtarma yuvası vardır;
//! istekler geçerli sekmenin çizimine gider. Sekmenin numarasını arayüz verir.

use crate::recovery::Recovery;
use crate::Work;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub struct Tabs {
    /// kurtarma kopyalarının klasörü
    folder: PathBuf,
    current: u32,
    works: HashMap<u32, Arc<Work>>,
    slots: HashMap<u32, Arc<Mutex<Recovery>>>,
}

impl Tabs {
    pub fn new(folder: PathBuf) -> Tabs {
        Tabs { folder, current: 0, works: HashMap::new(), slots: HashMap::new() }
    }
    /// Okunan çizimi sekmeye koyar ve onu geçerli yapar; sekmedeki eski çizim bırakılır.
    pub fn put(&mut self, tab: u32, work: Work) {
        self.works.insert(tab, Arc::new(work));
        self.current = tab;
    }
    /// Sekmeye geçer; çizimi yoksa geçerli sekme değişmez.
    pub fn select(&mut self, tab: u32) -> bool {
        let found = self.works.contains_key(&tab);
        if found {
            self.current = tab;
        }
        found
    }
    pub fn current(&self) -> Option<Arc<Work>> {
        self.works.get(&self.current).cloned()
    }
    pub fn get(&self, tab: u32) -> Option<Arc<Work>> {
        self.works.get(&tab).cloned()
    }
    /// Sekmenin kurtarma yuvası.
    pub fn recovery(&mut self, tab: u32) -> Arc<Mutex<Recovery>> {
        let folder = &self.folder;
        self.slots.entry(tab).or_insert_with(|| Arc::new(Mutex::new(Recovery::new(folder.clone())))).clone()
    }
    /// Sekmeyi bırakır. Yuvası temizlenmediyse kopya diskte kalır ve sahipsiz olur.
    pub fn close(&mut self, tab: u32) {
        self.works.remove(&tab);
        self.slots.remove(&tab);
    }
    /// Arayüz yeniden yüklendi: hiçbir sekme kalmaz, kopyaları kurtarılabilir olur.
    pub fn reset(&mut self) {
        self.works.clear();
        self.slots.clear();
    }
}

//! Adlandırılmış gruplar ve canlı kümeler.
//!
//! Grup, üyelerin ilk hallerinin kimliğini tutar: değişen nesnenin yeni kimliği [`Editor::origin`] ile ilk haline bağlıdır; bu
//! yüzden geri alma gruba dokunmaz. Canlı küme bir sorgudur; yalnız eklenen nesneler sınanır, silinenler elenir.

use crate::query::{Query, Scope};
use crate::{Editor, Fault};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    pub ids: Vec<u32>,
}

/// Kurala bağlı küme.
#[derive(Clone)]
pub(crate) struct Live {
    pub name: String,
    pub query: Option<Query>,
    /// uyanlar; silinenler de içinde olabilir
    ids: BTreeSet<u32>,
    /// kaç nesne sınandı ve hangi halde
    seen: u32,
    revision: u64,
    /// katmanların hali: adı ya da çizgi tipi değişince baştan sınanır
    layers: Vec<(String, Option<String>)>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SetRow {
    pub name: String,
    pub count: usize,
}

impl Editor {
    /// Nesnenin, değişmeden önceki ilk hali.
    pub fn origin(&self, id: u32) -> u32 {
        self.origins.get(&id).copied().unwrap_or(id)
    }
    /// Gruplar ve yaşayan üyeleri; üyesi kalmayan çıkmaz.
    pub fn groups(&self) -> Vec<Group> {
        if self.groups.is_empty() {
            return vec![];
        }
        let roots: HashSet<u32> = self.groups.iter().flat_map(|g| &g.ids).copied().collect();
        let mut out: Vec<Group> = self.groups.iter().map(|g| Group { name: g.name.clone(), ids: vec![] }).collect();
        // ilk halin kendisi ya da ondan türeyenler
        let mut add = |id: u32, root: u32| {
            if roots.contains(&root) && self.alive(id) {
                for (g, o) in self.groups.iter().zip(&mut out) {
                    if g.ids.contains(&root) {
                        o.ids.push(id);
                    }
                }
            }
        };
        roots.iter().for_each(|r| add(*r, *r));
        self.origins.iter().for_each(|(id, r)| add(*id, *r));
        out.iter_mut().for_each(|g| g.ids.sort_unstable());
        out.retain(|g| !g.ids.is_empty());
        out
    }
    /// Kullanıcının grupları: `*` ile başlayanlar programındır (yüzeyin seçilen nesneleri), seçimi ve listeyi etkilemez.
    pub fn shown_groups(&self) -> Vec<Group> {
        self.groups().into_iter().filter(|g| !g.name.starts_with('*')).collect()
    }
    /// Verilenlerden yaşayanlar; değişmiş ya da bölünmüş olanın yerine ondan gelenler.
    pub fn heirs(&self, ids: &[u32]) -> Vec<u32> {
        let had: HashSet<u32> = ids.iter().copied().collect();
        let gone: HashSet<u32> = ids.iter().filter(|i| !self.alive(**i)).map(|i| self.origin(*i)).collect();
        let mut more: BTreeSet<u32> = BTreeSet::new();
        if !gone.is_empty() {
            more.extend(gone.iter().filter(|i| self.alive(**i)));
            more.extend(self.origins.iter().filter(|(i, r)| gone.contains(r) && self.alive(**i)).map(|(i, _)| *i));
        }
        let all = ids.iter().copied().filter(|i| self.alive(*i)).chain(more.into_iter().filter(|i| !had.contains(i)));
        all.filter(|i| !self.doc.entities.get(*i as usize).is_frozen()).collect()
    }
    /// Seçime, üyelerinin gruplarını katar.
    pub fn with_groups(&self, ids: Vec<u32>) -> Vec<u32> {
        if self.groups.is_empty() {
            return ids;
        }
        let had: HashSet<u32> = ids.iter().copied().collect();
        let more: BTreeSet<u32> = self
            .shown_groups()
            .into_iter()
            .filter(|g| g.ids.iter().any(|i| had.contains(i)))
            .flat_map(|g| g.ids)
            .filter(|i| !had.contains(i))
            .collect();
        ids.into_iter().chain(more).collect()
    }
    /// Grup kurar; aynı adlısı yenilenir. Üye verilmezse grup dağılır.
    pub fn set_group(&mut self, name: &str, ids: &[u32]) -> Result<(), Fault> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Fault::Invalid);
        }
        let before = self.groups.clone();
        let ids: BTreeSet<u32> = self.group(ids).into_iter().map(|i| self.origin(i)).collect();
        self.groups.retain(|g| g.name != name);
        if !ids.is_empty() {
            self.groups.push(Group { name: name.to_owned(), ids: ids.into_iter().collect() });
        }
        if self.groups == before {
            return Err(Fault::Nothing);
        }
        let after = self.groups.clone();
        self.push_step(vec![], vec![], vec![]);
        self.steps[self.at - 1].groups = Some((before, after));
        Ok(())
    }

    /// Canlı kümeleri değiştirir: ad ve sorgu. Anlaşılmayan sorgunun kümesi boştur.
    pub fn set_live(&mut self, list: &[(String, String)]) {
        self.live = list
            .iter()
            .map(|(name, q)| Live {
                name: name.clone(),
                query: Query::parse(q).ok(),
                ids: BTreeSet::new(),
                seen: 0,
                revision: 0,
                layers: vec![],
            })
            .collect();
    }
    /// Kümeleri çizimin şimdiki haline getirir ve sayar.
    pub fn sets(&mut self) -> Vec<SetRow> {
        if self.live.is_empty() {
            return vec![];
        }
        let (n, revision) = (self.doc.entities.len() as u32, self.revision());
        let mut live = std::mem::take(&mut self.live);
        for s in &mut live {
            let Some(q) = s.query.clone() else { continue };
            let local = q.is_local();
            let layers: Vec<_> = self.doc.layers.iter().map(|l| (l.name.clone(), l.linetype.clone())).collect();
            // nesnenin kaydı değişmez: yalnız yenileri sınanır. Başka nesneye bağlı sorgu her değişiklikte baştan
            let fresh =
                s.seen == 0 || !local && (s.revision != revision || s.seen != n) || s.layers.get(..) != layers.get(..s.layers.len());
            if fresh {
                (s.ids, s.seen) = (BTreeSet::new(), 0);
            }
            if s.seen < n {
                // silinmişken sınanmayan nesne geri alınınca dönebilir: silinenler de sınanır
                let ids: Vec<u32> = (s.seen..n).filter(|i| !self.doc.entities.get(*i as usize).is_paper()).collect();
                s.ids.extend(self.ask_among(&q, &Scope::default(), ids).unwrap_or_default());
            }
            (s.seen, s.revision, s.layers) = (n, revision, layers);
        }
        self.live = live;
        self.live.iter().map(|s| SetRow { name: s.name.clone(), count: s.ids.iter().filter(|i| self.alive(**i)).count() }).collect()
    }
    /// Kümenin yaşayan üyeleri.
    pub fn members(&mut self, name: &str) -> Vec<u32> {
        self.sets();
        let found = self.live.iter().find(|s| s.name == name);
        found.map_or(vec![], |s| s.ids.iter().copied().filter(|i| self.alive(*i)).collect())
    }
}

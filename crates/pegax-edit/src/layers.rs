//! Katman tablosu: özellikler, dondurma, yeniden adlandırma, birleştirme, silme. Kaç katman değişirse değişsin bir istek bir
//! adımdır. Silinen katman tabloda kalır (`LayerMore::gone`): katman sıraları hiç değişmez, geri alma işareti çevirir.

use crate::linetypes::{Standard, LINETYPES};
use crate::{Editor, Fault, Index, LayerStyle, LINEWEIGHTS};
use pegax_model::document::LayerMore;
use pegax_model::{Entity, Layer, LayerState};
use std::collections::{BTreeMap, HashMap};

/// Geçerli katman adı (AutoCAD'in yasak karakterleri).
pub fn is_name(s: &str) -> bool {
    !s.trim().is_empty() && !s.chars().any(|c| c.is_control() || "<>/\\\":;?*|=`".contains(c))
}

/// Ekranı etkileyen özellikler.
fn looks(l: &Layer) -> (i32, i32, Option<&str>, bool, u8) {
    (l.color, l.lineweight, l.linetype.as_deref(), l.more.frozen, l.more.transparency)
}

fn styled(l: &mut Layer, s: &LayerStyle) {
    if let Some(c) = s.color {
        let argb = c | 0xFF00_0000u32 as i32;
        (l.color, l.saved.color) = (argb, argb);
    }
    if let Some(w) = s.lineweight {
        (l.lineweight, l.saved.lineweight) = (w, w);
    }
    if s.linetype.is_some() {
        l.linetype.clone_from(&s.linetype);
    }
    l.locked = s.locked.unwrap_or(l.locked);
    let m = &mut l.more;
    if s.frozen == Some(false) && m.frozen && !m.off {
        // dosyadan donuk gelen katman, çözülünce görünür
        (l.visible, l.saved.visible) = (true, true);
    }
    m.frozen = s.frozen.unwrap_or(m.frozen);
    m.no_plot = s.plot.map_or(m.no_plot, |p| !p);
    m.transparency = s.transparency.unwrap_or(m.transparency);
    if let Some(d) = &s.description {
        m.description.clone_from(d);
    }
    m.gone = s.deleted.unwrap_or(m.gone);
}

impl LayerStyle {
    /// Katmanın bütün özellikleri.
    pub fn of(l: &Layer) -> LayerStyle {
        LayerStyle { color: Some(l.color), ..LayerStyle::between(None, l) }
    }
    /// `b`'den `l`'ye değişenler; rengi [`Changes::layers`](crate::Changes) taşır.
    pub(crate) fn between(b: Option<&Layer>, l: &Layer) -> LayerStyle {
        let fresh = fresh(&l.name);
        let b = b.unwrap_or(&fresh);
        LayerStyle {
            color: None,
            lineweight: Some(l.saved.lineweight).filter(|w| *w != b.saved.lineweight),
            linetype: l.linetype.clone().filter(|t| Some(t) != b.linetype.as_ref()),
            locked: Some(l.locked).filter(|k| *k != b.locked),
            frozen: Some(l.more.frozen).filter(|k| *k != b.more.frozen),
            plot: (l.more.no_plot != b.more.no_plot).then_some(!l.more.no_plot),
            transparency: Some(l.more.transparency).filter(|k| *k != b.more.transparency),
            description: Some(l.more.description.clone()).filter(|k| *k != b.more.description),
            deleted: Some(l.more.gone).filter(|k| *k != b.more.gone),
        }
    }
}
fn fresh(name: &str) -> Layer {
    let color = 0xFFFF_FFFFu32 as i32;
    Layer {
        name: name.into(),
        color,
        visible: true,
        lineweight: -3,
        saved: LayerState { color, ..Default::default() },
        linetype: None,
        locked: false,
        more: LayerMore::default(),
    }
}

impl Editor {
    /// Verilebilecek çizgi tipleri: çizimdekiler ve [`LINETYPES`].
    pub fn linetypes(&self) -> Vec<String> {
        let mut out: Vec<String> = vec!["Continuous".into()];
        let own = self.doc.line_types().iter().map(|l| l.name.as_str());
        for n in own.chain(LINETYPES.iter().map(|l| l.name)) {
            if !out.iter().any(|o| o.to_uppercase() == n.to_uppercase()) {
                out.push(n.to_owned());
            }
        }
        out
    }
    /// Çizgi tipinin tanımı çizimde yoksa bilinenlerden eklenir.
    pub(crate) fn define(&mut self, name: &str) -> Result<(), Fault> {
        let upper = name.to_uppercase();
        if matches!(&upper[..], "CONTINUOUS" | "BYLAYER" | "BYBLOCK") || self.doc.line_type_id(&upper).is_some() {
            return Ok(());
        }
        let (l, r) = Standard::find(&upper).ok_or(Fault::Invalid)?.build();
        self.doc.set_line_type(l);
        self.doc.line_type_records.push(r);
        Ok(())
    }

    /// Katman ekler ya da özelliklerini değiştirir.
    pub fn set_layer(&mut self, name: &str, style: &LayerStyle) -> Result<(), Fault> {
        self.set_layers(&[(name.to_owned(), style.clone())])
    }
    /// Birçok katman, tek adım. Çizimde olmayan ad yeni katman olur.
    pub fn set_layers(&mut self, list: &[(String, LayerStyle)]) -> Result<(), Fault> {
        for (name, s) in list {
            if !is_name(name)
                || s.lineweight.is_some_and(|w| w != -3 && !LINEWEIGHTS.contains(&w))
                || s.transparency.is_some_and(|t| t > 90)
                || s.description.as_ref().is_some_and(|d| d.chars().any(char::is_control))
                || s.deleted == Some(true) && name.trim() == "0"
            {
                return Err(Fault::Invalid);
            }
            if let Some(l) = &s.linetype {
                self.define(l)?;
            }
        }
        let mut changed: BTreeMap<usize, (Layer, Layer)> = BTreeMap::new();
        for (name, s) in list {
            let name = name.trim();
            let k = match self.doc.layer_id(name) {
                Some(k) => k,
                None => {
                    // geri alınınca silinmiş sayılır
                    let k =
                        self.doc.layer_or_insert(name, || Layer { more: LayerMore { gone: true, ..Default::default() }, ..fresh(name) });
                    self.counts.resize(self.doc.layers.len(), 0);
                    k
                }
            };
            let entry = changed.entry(k).or_insert_with(|| (self.doc.layers[k].clone(), self.doc.layers[k].clone()));
            // silinmiş ad yeniden istenince katman baştan başlar
            if entry.1.more.gone && s.deleted != Some(true) {
                entry.1 = fresh(name);
            }
            styled(&mut entry.1, s);
        }
        let layers: Vec<_> = changed.into_iter().filter(|(_, (a, b))| a != b).map(|(k, (a, b))| (k, a, b)).collect();
        if !layers.is_empty() {
            self.put_layers(&layers, false);
            self.push_step(vec![], vec![], layers);
        }
        Ok(())
    }
    /// Katmanların önceki ya da sonraki halini tabloya koyar; ad, donukluk ve görünüş değişikliğinin gereğini yapar.
    pub(crate) fn put_layers(&mut self, list: &[(usize, Layer, Layer)], back: bool) {
        // birleştirilmiş adımda aynı katman birkaç kez geçer: sonuncusu kalır
        let mut last: BTreeMap<usize, Layer> = BTreeMap::new();
        if back {
            list.iter().rev().for_each(|(k, old, _)| drop(last.insert(*k, old.clone())));
        } else {
            list.iter().for_each(|(k, _, new)| drop(last.insert(*k, new.clone())));
        }
        let names: Vec<(usize, String)> =
            last.iter().filter(|(k, l)| self.doc.layers[**k].name != l.name).map(|(k, l)| (*k, l.name.clone())).collect();
        if !names.is_empty() {
            self.doc.rename_layers(&names);
        }
        let mut frost = false;
        for (k, l) in last {
            let old = std::mem::replace(&mut self.doc.layers[k], l);
            let new = &self.doc.layers[k];
            self.stale |= looks(&old) != looks(new);
            frost |= old.more.frozen != new.more.frozen;
        }
        if frost {
            self.freeze();
        }
    }
    /// Nesnelerin donukluğunu katmanlarınkine uydurur. Donuk nesne ekran tamponuna, indekse ve hesaplara girmez.
    pub(crate) fn freeze(&mut self) {
        let of: Vec<Option<bool>> = self.doc.names().iter().map(|n| self.doc.layer_id(n).map(|k| self.doc.layers[k].more.frozen)).collect();
        for frozen in [true, false] {
            let on: Vec<bool> = of.iter().map(|f| *f == Some(frozen)).collect();
            for id in self.doc.entities.set_frozen(&on, frozen) {
                // sayaç yalnız çözük noktaları sayar
                self.doc.entities.set_frozen_one(id, false);
                self.count_point(id, if frozen { -1 } else { 1 });
                self.doc.entities.set_frozen_one(id, frozen);
            }
        }
        // donuk nesnenin kutusu boştur: ağaç onsuz kurulur
        self.index = Index::default();
        self.stale = true;
    }

    /// Katmanın adını değiştirir; nesneleri ve ayarları kalır.
    pub fn rename_layer(&mut self, old: &str, new: &str) -> Result<(), Fault> {
        self.rename_layers(&[[old.to_owned(), new.to_owned()]])
    }
    /// Birçok katmanın adı, tek adım; adlar yer değiştirebilir.
    pub fn rename_layers(&mut self, list: &[[String; 2]]) -> Result<(), Fault> {
        let mut to: BTreeMap<usize, String> = BTreeMap::new();
        for [old, new] in list {
            let k = self.doc.layer_id(old).filter(|k| *k < self.doc.layers.len() && !self.doc.layers[*k].more.gone);
            let k = k.filter(|_| old != "0" && is_name(new) && new.trim() != "0").ok_or(Fault::Invalid)?;
            to.insert(k, new.trim().to_owned());
        }
        to.retain(|k, n| self.doc.layers[*k].name != *n);
        if to.is_empty() {
            return Ok(());
        }
        let mut taken: HashMap<String, usize> = HashMap::new();
        for (k, l) in self.doc.layers.iter().enumerate() {
            let name = to.get(&k).unwrap_or(&l.name);
            if let Some(o) = taken.insert(name.to_uppercase(), k) {
                // silinmiş katmanın adı boştur
                let dead = [k, o].into_iter().find(|i| self.doc.layers[*i].more.gone && !to.contains_key(i)).ok_or(Fault::Taken)?;
                taken.insert(name.to_uppercase(), if dead == k { o } else { k });
                taken.insert(format!("$SIL{dead}"), dead);
            }
        }
        for (name, k) in &taken {
            if name.starts_with("$SIL") && self.doc.layers[*k].more.gone {
                to.insert(*k, name.clone());
            }
        }
        let changed = to.into_iter().map(|(k, name)| (k, self.doc.layers[k].clone(), Layer { name, ..self.doc.layers[k].clone() }));
        let layers: Vec<_> = changed.collect();
        self.put_layers(&layers, false);
        self.push_step(vec![], vec![], layers);
        Ok(())
    }

    /// Katmanların nesnelerini `to`'ya taşır, boşalan katmanları siler; tek adım. Kilitli nesneler ve blok tanımlarında geçen
    /// katmanlar kalır. Değişmeyen nesne ve silinemeyen katman sayısı.
    pub fn merge_layers(&mut self, names: &[String], to: &str) -> Result<(usize, usize), Fault> {
        let alive = |k: &usize| !self.doc.layers[*k].more.gone;
        let target = self.doc.layer_id(to).filter(alive).ok_or(Fault::Invalid)?;
        let from: Option<Vec<usize>> = names.iter().map(|n| self.doc.layer_id(n).filter(alive)).collect();
        let from = from.filter(|f| !f.is_empty() && !f.contains(&target)).ok_or(Fault::Invalid)?;
        let of = self.layer_index();
        let on = |i: &u32| !self.doc.entities.get(*i as usize).is_gone() && from.contains(&of(self.doc.entities.get(*i as usize).layer()));
        let mut ids: Vec<u32> = (0..self.doc.entities.len() as u32).filter(on).collect();
        drop(of);
        if from.iter().chain([&target]).any(|k| self.doc.layers[*k].locked) {
            return Err(Fault::Locked);
        }
        let before = self.revision();
        let all = ids.len();
        // donuk nesne de taşınır
        ids.retain(|i| !self.doc.entities.get(*i as usize).is_locked());
        let skipped = all - ids.len();
        let to = self.doc.layers[target].name.clone();
        if !ids.is_empty() {
            self.thawed(|e| {
                e.edit(&ids, |x: &mut Entity| {
                    x.layer = Some(to.clone());
                    true
                })
            })?;
        }
        let names: Vec<String> = from.iter().map(|k| self.doc.layers[*k].name.clone()).collect();
        let kept = self.delete_layers(&names)?;
        if self.revision() != before {
            let done = self.steps[self.at - 1].done.clone();
            self.merge(before, done);
        }
        Ok((skipped, kept))
    }
    /// Donuk katmandaki nesneye de işlem yapılır.
    pub(crate) fn thawed<T>(&mut self, f: impl FnOnce(&mut Editor) -> T) -> T {
        self.unfrozen = true;
        let out = f(self);
        self.unfrozen = false;
        out
    }
    /// Boş katmanları siler, tek adım. Nesnesi olan, blok tanımında geçen katman ve "0" kalır; kalanların sayısı.
    pub fn delete_layers(&mut self, names: &[String]) -> Result<usize, Fault> {
        let blocks = self.doc.layers_in_blocks();
        let counts = self.counts();
        // nesne sayısı ekrandakidir; hiç çizilmeyen nesnenin katmanı da doludur
        let mut used = vec![false; self.doc.layers.len()];
        {
            let of = self.layer_index();
            self.doc.entities.iter().filter(|e| !e.is_deleted()).for_each(|e| used[of(e.layer())] = true);
        }
        let free = |n: &&String| {
            let k = self.doc.layer_id(n);
            k.is_some_and(|k| !used[k] && counts[k] == 0 && !blocks.contains(&k) && self.doc.layers[k].name != "0")
        };
        let gone = LayerStyle { deleted: Some(true), ..Default::default() };
        let list: Vec<_> = names.iter().filter(free).map(|n| (n.clone(), gone.clone())).collect();
        let kept = names.len() - list.len();
        self.set_layers(&list)?;
        Ok(kept)
    }
    /// Çizgi tiplerinin genel ölçeği (LTSCALE).
    pub fn set_linetype_scale(&mut self, v: f64) -> Result<(), Fault> {
        if !(v.is_finite() && v > 0.0 && v < 1e9) {
            return Err(Fault::Invalid);
        }
        let old = std::mem::replace(&mut self.doc.linetype_scale, v);
        if old != v {
            self.stale = true;
            self.push_step(vec![], vec![], vec![]);
            self.steps[self.at - 1].scale = Some((old, v));
        }
        Ok(())
    }
}

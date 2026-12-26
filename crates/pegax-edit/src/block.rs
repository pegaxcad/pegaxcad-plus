//! Kullanıcının blokları: tanımlama, yerleştirme, yerinde düzenleme, öznitelikler. Tanım değişince yerleşimlerin hepsi aynı adımda
//! yeniden yazılır; böylece ekran, indeks ve geri alma öteki nesnelerdekiyle aynı yoldan yürür.

use crate::link::Bind;
use crate::prims::P2;
use crate::tie::PREFIX;
use crate::{finite, flatten, transform, BlockDef, Changes, Editor, Fault, Flow};
use pegax_geom::Affine;
use pegax_model::document::ATTRIB_HIDDEN;
use pegax_model::{Block, Entity, Kind};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Çizimde duran öznitelik tanımının ek veri alanı; değeri `[etiket, soru, varsayılan, bayrak]` (JSON).
pub const ATTRIBUTE: &str = "ATTDEF";

/// Yerinde düzenlenen blok.
#[derive(Clone, Debug)]
pub(crate) struct Opened {
    pub name: String,
    /// açan adım ve öncesi
    step: u64,
    from: u64,
    /// içeriğin ilk kimliği: bundan sonraki her nesne bloktadır
    pub first: u32,
    /// blok koordinatından çizime
    seat: Affine,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockRow {
    pub name: String,
    /// model alanındaki yerleşim sayısı
    pub count: usize,
    pub dynamic: bool,
    pub attributes: Vec<String>,
    /// önizleme çizgileri, taban noktasına göre
    pub lines: Vec<Vec<P2>>,
}

/// Yerleşim, yeri ve öznitelik değerleri.
pub type AttributeRow = (u32, P2, Vec<String>);

/// Blok adı: DWG'nin kabul ettiği karakterler, adsız blokların önü yok.
pub fn valid_name(s: &str) -> bool {
    let s = s.trim();
    !s.is_empty()
        && s.chars().count() <= 100
        && !s.starts_with('*')
        && !s.contains(['<', '>', '/', '\\', '"', ':', ';', '?', '*', '|', ',', '=', '`'])
        && !s.chars().any(char::is_control)
}
/// Blok tablosunun anahtarı.
pub(crate) fn key(s: &str) -> String {
    s.trim().to_uppercase()
}

/// Çizimdeki öznitelik tanımı yazısı → blok içindeki tanım.
fn define(e: &Entity) -> Option<Entity> {
    let v = &e.data.iter().find(|d| d.0 == ATTRIBUTE)?.1;
    let (tag, prompt, default, flags): (String, String, String, i32) = serde_json::from_str(v).ok()?;
    let mut d = e.clone();
    d.kind = Kind::Attdef;
    d.data.retain(|d| d.0 != ATTRIBUTE);
    d.i.truncate(5);
    d.i.resize(5, 0);
    d.i.push(flags);
    d.s = vec![Some(default), Some(tag), Some(prompt)];
    Some(d)
}
/// Blok içindeki tanım → çizimde görünen yazısı.
fn undefine(d: &Entity) -> Entity {
    let part = |k: usize| d.s.get(k).cloned().flatten().unwrap_or_default();
    let mut e = d.clone();
    e.kind = Kind::Text;
    let v = serde_json::json!([part(1), part(2), part(0), d.i.get(5).copied().unwrap_or(0)]);
    e.data.push((ATTRIBUTE.into(), v.to_string()));
    e.i.truncate(5);
    e.s = vec![Some(part(1))];
    e
}
/// Öznitelik tanımı yazısı.
pub fn attribute_text(mut e: Entity, tag: &str, prompt: &str, default: &str, hidden: bool) -> Option<Entity> {
    let tag = tag.trim().to_uppercase().replace(' ', "_");
    if tag.is_empty() || tag.chars().count() > 60 || tag.chars().any(char::is_control) {
        return None;
    }
    let v = serde_json::json!([tag, prompt, default, if hidden { ATTRIB_HIDDEN } else { 0 }]);
    e.data.push((ATTRIBUTE.into(), v.to_string()));
    e.s = vec![Some(tag)];
    Some(e)
}

/// Yerleşimin blok koordinatından çizime dönüşümü.
fn seat_of(e: &Entity, base: P2) -> Affine {
    let f = &e.f;
    let t = Affine::translate(f[0], f[1]).then(&Affine::rotate(f[6])).then(&Affine::scaling(f[3], f[4]));
    t.then(&Affine::translate(-base[0], -base[1]))
}
/// Tanımdan yerleşimin özniteliği.
fn filled(d: &Entity, seat: &Affine, like: &Entity, value: Option<&str>) -> Option<Entity> {
    let mut e = d.clone();
    let part = |k: usize| d.s.get(k).cloned().flatten().unwrap_or_default();
    e.kind = Kind::Text;
    e.tag = Some(part(1).replace(' ', "_"));
    e.s = vec![Some(value.map_or_else(|| part(0), str::to_owned))];
    if e.i.get(5) == Some(&0) {
        e.i.truncate(5);
    }
    if !transform(&mut e, seat) {
        return None;
    }
    if e.layer.as_deref().is_none_or(|l| l == "0") {
        e.layer.clone_from(&like.layer);
    }
    e.order = like.order;
    Some(e)
}

/// Bloğun nasıl yerleşeceği.
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    pub p: P2,
    pub scale: P2,
    pub rot: f64,
}

impl Editor {
    /// Kullanıcının blokları ve kaç kez yerleştirildikleri; ada göre.
    pub fn blocks(&self) -> Vec<BlockRow> {
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        for e in self.doc.entities.iter().filter(|e| e.kind() == Kind::Insert && !e.is_hidden() && !e.is_paper()) {
            *count.entry(e.str(0).unwrap_or("")).or_default() += 1;
        }
        let mut by: BTreeMap<String, usize> = BTreeMap::new();
        count.into_iter().for_each(|(n, k)| *by.entry(key(n)).or_default() += k);
        let list = self.doc.blocks().iter().filter(|b| !b.gone && !b.name.starts_with('*'));
        let mut out: Vec<BlockRow> = list
            .map(|b| BlockRow {
                name: b.name.clone(),
                count: by.get(&b.name).copied().unwrap_or(0),
                dynamic: b.dynamic,
                attributes: self.tags_of(b),
                lines: vec![],
            })
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }
    fn tags_of(&self, b: &Block) -> Vec<String> {
        let all = b.entities.clone().map(|i| self.doc.block_entities.get(i as usize));
        all.filter(|e| e.kind() == Kind::Attdef).filter_map(|e| e.str(1).map(str::to_owned)).collect()
    }
    /// Bloğun soruları: etiket, soru, varsayılan, görünmez.
    pub fn block_fields(&self, name: &str) -> Vec<(String, String, String, bool)> {
        let Some(b) = self.doc.block(name) else { return vec![] };
        let all = b.entities.clone().map(|i| self.doc.block_entities.get(i as usize));
        let part = |e: &pegax_model::EntRef, k: usize| e.str(k).unwrap_or("").to_owned();
        all.filter(|e| e.kind() == Kind::Attdef)
            .map(|e| (part(&e, 1), part(&e, 2), part(&e, 0), e.ints().get(5).is_some_and(|v| v & ATTRIB_HIDDEN != 0)))
            .collect()
    }
    /// Bloğun çizgileri, taban noktasına göre.
    pub fn block_lines(&mut self, name: &str) -> Vec<Vec<P2>> {
        let Some(b) = self.doc.block(name) else { return vec![] };
        let mut e = Entity::new(Kind::Insert, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0], vec![1, 1]);
        e.s = vec![Some(b.name.clone())];
        self.lines_of(&[e])
    }
    /// Tanım: içeriği ve taban noktası.
    pub fn block_def(&self, name: &str) -> Option<BlockDef> {
        let b = self.doc.block(name)?;
        Some(BlockDef { name: b.name.clone(), base: b.base, entities: self.block_content(b), dynamic: b.dynamic })
    }
    /// Tanım ve içindeki öteki bloklar, iç içe olanlar önce.
    pub fn block_defs(&self, name: &str) -> Vec<BlockDef> {
        let mut out: Vec<BlockDef> = vec![];
        fn walk(e: &Editor, name: &str, out: &mut Vec<BlockDef>, depth: u32) {
            if depth > 10 || out.iter().any(|d| d.name == key(name)) {
                return;
            }
            let Some(d) = e.block_def(name) else { return };
            for i in d.entities.iter().filter(|i| matches!(i.kind, Kind::Insert | Kind::Dimension)) {
                if let Some(Some(n)) = i.s.first() {
                    walk(e, n, out, depth + 1);
                }
            }
            out.push(d);
        }
        walk(self, name, &mut out, 0);
        out
    }

    /// Yeni blok. `convert`: nesnelerin yerine bloğun kendisi gelir. Aynı adda blok varsa `Taken`.
    pub fn define_block(&mut self, name: &str, base: P2, ids: &[u32], convert: bool, layer: Option<&str>) -> Result<Vec<u32>, Fault> {
        finite(&base)?;
        if !valid_name(name) {
            return Err(Fault::Invalid);
        }
        if self.doc.block(&key(name)).is_some() {
            return Err(Fault::Taken);
        }
        let mut ids = self.group(ids);
        if convert {
            self.unlocked(&mut ids)?;
        }
        if ids.is_empty() {
            return Err(Fault::Nothing);
        }
        let list = ids.iter().map(|i| self.entity(*i)).collect::<Result<Vec<_>, _>>()?;
        let entities = list
            .iter()
            .map(|e| {
                let mut d = define(e).unwrap_or_else(|| e.clone());
                d.flags = 0;
                d
            })
            .collect();
        let def = BlockDef { name: key(name), base, entities, dynamic: false };
        let mut f = Flow::new(self.doc.entities.len() as u32, vec![], vec![]);
        if !convert {
            f.defs.push(def);
            return self.commit_flow(vec![], f, &[], Bind::Break);
        }
        let mut like = Entity::new(Kind::Insert, vec![base[0], base[1], 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0], vec![1, 1]);
        like.layer = layer.map(str::to_owned).or_else(|| list[0].layer.clone());
        like.s = vec![Some(def.name.clone())];
        f.list = self.with_attributes(&like, &def, &BTreeMap::new());
        f.defs.push(def);
        self.commit_flow(ids, f, &[], Bind::Break)
    }
    /// Yerleşim ve ardında öznitelikleri.
    fn with_attributes(&self, like: &Entity, d: &BlockDef, values: &BTreeMap<String, String>) -> Vec<Entity> {
        let seat = seat_of(like, d.base);
        let defs = d.entities.iter().filter(|e| e.kind == Kind::Attdef);
        let of = |e: &Entity| values.get(&crate::fold(e.s.get(1)?.as_deref()?)).map(String::as_str).map(str::to_owned);
        let list = defs.filter_map(|e| filled(e, &seat, like, of(e).as_deref()));
        std::iter::once(like.clone()).chain(list).collect()
    }
    /// Bloğu yerleştirir. `defs`: başka dosyadan gelen tanımlar; çizimde aynı adda blok varsa çizimdeki kullanılır. `relative`: içeriğin
    /// katmanları `layer`'ın altına kayar (`KATMAN-içerik`).
    #[allow(clippy::too_many_arguments)]
    pub fn place_block(
        &mut self,
        name: &str,
        seats: &[Seat],
        layer: Option<&str>,
        values: &BTreeMap<String, String>,
        defs: Vec<BlockDef>,
        layers: &[(&str, u32)],
        relative: bool,
    ) -> Result<Vec<u32>, Fault> {
        let mut f = Flow::new(self.doc.entities.len() as u32, vec![], vec![]);
        f.defs = defs.into_iter().filter(|d| self.doc.block(&d.name).is_none()).collect();
        let mut name = key(name);
        let found = f.defs.iter().find(|d| d.name == name).cloned().or_else(|| self.block_def(&name));
        let mut d = found.ok_or(Fault::Nothing)?;
        if let (true, Some(layer)) = (relative, layer.filter(|l| *l != "0")) {
            name = format!("{name}${}", key(layer));
            d.name.clone_from(&name);
            for e in &mut d.entities {
                if let Some(l) = e.layer.as_mut().filter(|l| *l != "0") {
                    *l = format!("{layer}-{l}");
                }
            }
            match self.block_def(&name) {
                Some(old) => d = old,
                None => f.defs.push(d.clone()),
            }
        }
        for s in seats {
            finite(&[s.p[0], s.p[1], s.scale[0], s.scale[1], s.rot])?;
            if s.scale.contains(&0.0) {
                return Err(Fault::Invalid);
            }
            let mut e =
                Entity::new(Kind::Insert, vec![s.p[0], s.p[1], 0.0, s.scale[0], s.scale[1], s.scale[0].abs(), s.rot, 0.0, 0.0], vec![1, 1]);
            e.layer = layer.map(str::to_owned);
            e.s = vec![Some(name.clone())];
            f.list.extend(self.with_attributes(&e, &d, values));
        }
        self.commit_flow(vec![], f, layers, Bind::Break)
    }
    /// Tanımları çizime alır; aynı adlı blok yalnız `replace` ise ve içeriği ayrıysa değişir (yerleşimleri yenilenir). Eklenen ve
    /// değişen sayısı.
    pub fn bring_blocks(&mut self, defs: &[BlockDef], replace: bool) -> Result<usize, Fault> {
        let from = self.revision();
        let mut n = 0;
        let mut fresh = vec![];
        for d in defs {
            match self.block_def(&d.name) {
                None => fresh.push(d.clone()),
                Some(old) if replace && old != *d => {
                    self.redefine(d.clone())?;
                    n += 1;
                }
                Some(_) => {}
            }
        }
        if !fresh.is_empty() {
            n += fresh.len();
            let mut f = Flow::new(self.doc.entities.len() as u32, vec![], vec![]);
            f.defs = fresh;
            self.commit_flow(vec![], f, &[], Bind::Break)?;
        }
        if n > 0 {
            self.merge(from, crate::Done { cmd: "bringBlocks".into(), count: n, ..Default::default() });
        }
        Ok(n)
    }
    /// Kullanılmayan bloğun tanımını siler; başka bloğun içinde kullanılan da kalır.
    pub fn purge_blocks(&mut self, names: &[String]) -> Result<usize, Fault> {
        let mut used: BTreeSet<String> = self.blocks().into_iter().filter(|b| b.count > 0).map(|b| b.name).collect();
        for (i, b) in self.doc.blocks().iter().enumerate().filter(|b| !b.1.gone) {
            for e in b.entities.clone().map(|k| self.doc.block_entities.get(k as usize)) {
                if e.kind() == Kind::Insert && e.str(0).is_some_and(|n| self.doc.block_id(n) != Some(i)) {
                    used.insert(key(e.str(0).unwrap_or("")));
                }
            }
        }
        let list = names.iter().map(|n| key(n)).filter(|n| !used.contains(n));
        let steps: Vec<(usize, Block, Block)> = list
            .filter_map(|n| {
                let i = self.doc.block_id(&n)?;
                let old = self.doc.blocks()[i].clone();
                Some((i, old.clone(), Block { gone: true, ..old }))
            })
            .collect();
        if steps.is_empty() {
            return Err(Fault::Nothing);
        }
        steps.iter().for_each(|(i, _, new)| self.doc.put_block(*i, new.clone()));
        let n = steps.len();
        self.push_step(vec![], vec![], vec![]);
        self.steps[self.at - 1].blocks = steps;
        Ok(n)
    }

    /// Tanımı değiştirir; yerleşimlerin hepsi (başka bloğun içindekiler de) yenilenir, özniteliklerin değerleri kalır.
    pub(crate) fn redefine(&mut self, d: BlockDef) -> Result<Vec<u32>, Fault> {
        // kendini içeren blok çizilemez
        let holds = |d: &BlockDef, name: &str| {
            d.entities
                .iter()
                .any(|e| matches!(e.kind, Kind::Insert) && e.s.first().is_some_and(|s| s.as_deref().is_some_and(|s| key(s) == name)))
        };
        let mut affected = BTreeSet::from([d.name.clone()]);
        loop {
            let n = affected.len();
            for b in self.doc.blocks().iter().filter(|b| !b.gone && !affected.contains(&b.name)).cloned().collect::<Vec<_>>() {
                let inside = b.entities.clone().map(|k| self.doc.block_entities.get(k as usize));
                let hit = inside.filter(|e| e.kind() == Kind::Insert).any(|e| e.str(0).is_some_and(|s| affected.contains(&key(s))));
                if hit {
                    affected.insert(b.name);
                }
            }
            if affected.len() == n {
                break;
            }
        }
        if affected.iter().any(|a| holds(&d, a)) {
            return Err(Fault::Unsupported);
        }
        let heads: Vec<u32> = (0..self.doc.entities.len() as u32)
            .filter(|i| {
                let e = self.doc.entities.get(*i as usize);
                e.kind() == Kind::Insert && self.alive(*i) && e.str(0).is_some_and(|s| affected.contains(&key(s)))
            })
            .collect();
        let had: BTreeSet<String> =
            self.doc.block(&d.name).map(|b| self.tags_of(b)).unwrap_or_default().iter().map(|t| crate::fold(t)).collect();
        let mut f = Flow::new(self.doc.entities.len() as u32, vec![], vec![]);
        let (mut old, mut pairs) = (vec![], vec![]);
        for id in heads {
            let e = self.entity(id)?;
            let members = self.group(&[id]);
            if e.s.first().is_some_and(|s| s.as_deref().is_some_and(|s| key(s) == d.name)) {
                let tagged: Vec<(u32, Entity)> = members[1..].iter().map(|i| Ok((*i, self.entity(*i)?))).collect::<Result<_, _>>()?;
                let tag = |e: &Entity| crate::fold(e.tag.as_deref().unwrap_or(""));
                let values: BTreeMap<String, String> =
                    tagged.iter().map(|(_, t)| (tag(t), t.s.first().cloned().flatten().unwrap_or_default())).collect();
                let first = f.list.len();
                f.list.extend(self.with_attributes(&e, &d, &values));
                let now: BTreeSet<String> = f.list[first + 1..].iter().map(tag).collect();
                pairs.push((id, first));
                for (i, t) in tagged {
                    // tanımda olmayan öznitelik ancak tanımdan silindiyse gider
                    match (first + 1..f.list.len()).find(|k| tag(&f.list[*k]) == tag(&t)) {
                        Some(k) => pairs.push((i, k)),
                        None if had.contains(&tag(&t)) && !now.contains(&tag(&t)) => {}
                        None => {
                            pairs.push((i, f.list.len()));
                            f.list.push(t);
                        }
                    }
                }
            } else {
                for i in &members {
                    pairs.push((*i, f.list.len()));
                    f.list.push(self.entity(*i)?);
                }
            }
            old.extend(members);
        }
        f.defs.push(d);
        // kilitli katmandaki yerleşim de aynı bloktur
        let (unlocking, layers) = (std::mem::replace(&mut self.unlocking, true), self.open_layers());
        let unfrozen = std::mem::replace(&mut self.unfrozen, true);
        let made = self.commit_flow(old, f, &[], Bind::Follow { heirs: &pairs, turn: None });
        (self.unlocking, self.unfrozen) = (unlocking, unfrozen);
        self.close_layers(layers);
        made
    }
    /// Kilitli katmanları açar; eski hallerini verir.
    fn open_layers(&mut self) -> Vec<bool> {
        self.doc.layers.iter_mut().map(|l| std::mem::take(&mut l.locked)).collect()
    }
    fn close_layers(&mut self, locks: Vec<bool>) {
        self.doc.layers.iter_mut().zip(locks).for_each(|(l, k)| l.locked = k);
    }

    /// Yerinde düzenlenen bloğun adı.
    pub fn opened(&self) -> Option<&str> {
        let o = self.opened.as_ref()?;
        self.steps[..self.at].iter().any(|s| s.id == o.step).then_some(&o.name)
    }
    /// Bloğu yerinde açar: yerleşimin yerine içeriği gelir, öteki nesneler değişmez. İçeriğin kimliklerini verir.
    pub fn open_block(&mut self, id: u32) -> Result<Vec<u32>, Fault> {
        if self.opened().is_some() {
            return Err(Fault::Taken);
        }
        let ids = self.group(&[id]);
        let mut e = self.entity(*ids.first().ok_or(Fault::Nothing)?)?;
        if e.kind != Kind::Insert || !flatten(&mut e) || e.clip.is_some() || e.i.iter().any(|n| *n > 1) || self.notes.contains_key(&ids[0])
        {
            return Err(Fault::Unsupported);
        }
        let name = key(e.s.first().and_then(|s| s.as_deref()).unwrap_or(""));
        let d = self.block_def(&name).filter(|d| !d.name.starts_with('*')).ok_or(Fault::Unsupported)?;
        let seat = seat_of(&e, d.base);
        if (e.f[3].abs() - e.f[4].abs()).abs() > 1e-9 * e.f[3].abs() || seat.inverse().is_none() {
            return Err(Fault::Unsupported);
        }
        let mut list = vec![];
        for x in &d.entities {
            let mut x = if x.kind == Kind::Attdef { undefine(x) } else { x.clone() };
            if !transform(&mut x, &seat) {
                return Err(Fault::Unsupported);
            }
            list.push(x);
        }
        let (from, first) = (self.revision(), self.doc.entities.len() as u32);
        let made = if list.is_empty() { return Err(Fault::Unsupported) } else { self.commit(ids, &list)? };
        self.opened = Some(Opened { name, step: self.revision(), from, first, seat });
        Ok(made)
    }
    /// Düzenlemeyi bitirir. `save`: içerik bloğun yeni tanımı olur ve bütün yerleşimlere yansır; yoksa çizim açılmadan önceki haline döner.
    pub fn close_block(&mut self, save: bool) -> Result<Vec<u32>, Fault> {
        self.opened().ok_or(Fault::Nothing)?;
        let o = self.opened.clone().ok_or(Fault::Nothing)?;
        let ids: Vec<u32> = (o.first..self.doc.entities.len() as u32).filter(|i| self.alive(*i)).collect();
        let back = o.seat.inverse().ok_or(Fault::Unsupported)?;
        let mut entities = vec![];
        if save {
            if ids.is_empty() {
                return Err(Fault::Nothing);
            }
            for id in &ids {
                let mut e = self.entity(*id)?;
                if !transform(&mut e, &back) {
                    return Err(Fault::Unsupported);
                }
                e.flags = 0;
                entities.push(define(&e).unwrap_or(e));
            }
        }
        // düzenleme sırasındaki yeni blok ve biçemler kalır, adımlar gider
        let base = self.doc.block(&o.name).map_or([0.0; 2], |b| b.base);
        let made: Vec<BlockDef> = {
            let k = self.steps.iter().position(|s| s.id == o.step).unwrap_or(0);
            let new: BTreeSet<usize> = self.steps[k..self.at].iter().flat_map(|s| s.blocks.iter().map(|b| b.0)).collect();
            let names: Vec<String> = new.into_iter().map(|i| &self.doc.blocks()[i]).filter(|b| !b.gone).map(|b| b.name.clone()).collect();
            names.iter().filter(|n| **n != o.name).filter_map(|n| self.block_def(n)).collect()
        };
        self.opened = None;
        self.go_to(o.from);
        self.steps.truncate(self.at);
        if !save {
            return Ok(vec![]);
        }
        if !made.is_empty() {
            let mut f = Flow::new(self.doc.entities.len() as u32, vec![], vec![]);
            f.defs = made;
            self.commit_flow(vec![], f, &[], Bind::Break)?;
        }
        let out = self.redefine(BlockDef { name: o.name, base, entities, dynamic: false })?;
        if self.revision() != o.from {
            self.merge(o.from, Default::default());
        }
        Ok(out)
    }

    /// Öznitelik tablosu: bloğun yerleşimleri, yeri ve değerleri.
    pub fn attribute_table(&self, name: &str) -> (Vec<String>, Vec<AttributeRow>) {
        let name = key(name);
        let mut tags = self.doc.block(&name).map(|b| self.tags_of(b)).unwrap_or_default();
        let heads: Vec<u32> = (0..self.doc.entities.len() as u32)
            .filter(|i| {
                let e = self.doc.entities.get(*i as usize);
                e.kind() == Kind::Insert && self.alive(*i) && e.str(0).is_some_and(|s| key(s) == name)
            })
            .collect();
        let all: Vec<_> = heads.iter().map(|i| self.attributes(*i)).collect();
        for (_, t, _) in all.iter().flatten() {
            if !tags.iter().any(|x| crate::fold(x) == crate::fold(t)) {
                tags.push(t.clone());
            }
        }
        let rows = heads.iter().zip(all).map(|(id, a)| {
            let f = self.doc.entities.get(*id as usize);
            let of = |t: &String| a.iter().find(|a| crate::fold(&a.1) == crate::fold(t)).map_or(String::new(), |a| a.2.clone());
            (*id, [f.f()[0], f.f()[1]], tags.iter().map(of).collect())
        });
        let rows = rows.collect();
        (tags, rows)
    }

    /// Çizimin açılıştakinden ayrı blokları ve silinenler.
    pub(crate) fn changed_blocks(&self) -> (Vec<BlockDef>, Vec<String>) {
        let live: BTreeSet<&str> = self.notes().keys().filter_map(|i| self.doc.entities.get(*i as usize).str(0)).collect();
        let (mut out, mut gone) = (vec![], vec![]);
        for (i, b) in self.doc.blocks().iter().enumerate() {
            let base = self.base_blocks.get(i);
            if base == Some(b) || base.is_none() && (b.gone || b.name.starts_with(PREFIX) && !live.contains(&b.name[..])) {
                continue;
            }
            if b.gone {
                gone.push(b.name.clone());
            } else {
                out.push(BlockDef { name: b.name.clone(), base: b.base, entities: self.block_content(b), dynamic: b.dynamic });
            }
        }
        (out, gone)
    }
    pub(crate) fn restore_blocks(&mut self, c: &Changes) {
        for d in &c.blocks {
            self.put_def(d);
        }
        for n in &c.no_blocks {
            if let Some(i) = self.doc.block_id(n) {
                let b = Block { gone: true, ..self.doc.blocks()[i].clone() };
                self.doc.put_block(i, b);
            }
        }
    }
    /// Tanımları olduğu gibi tabloya koyar; geri alınmaz (kütüphanenin önizlemesi).
    pub fn put_defs(&mut self, list: &[BlockDef]) {
        list.iter().for_each(|d| drop(self.put_def(d)));
    }
    /// Tanımı tabloya koyar; sırasını ve eskisini verir.
    pub(crate) fn put_def(&mut self, d: &BlockDef) -> (usize, Block, Block) {
        for e in &d.entities {
            if let Some(l) = &e.layer {
                self.doc.add_layer(l, 0xFFFF_FFFF);
            }
        }
        let entities = self.doc.push_content(&d.entities);
        let new = Block { dynamic: d.dynamic, ..Block::new(key(&d.name), d.base, entities) };
        let at = self.doc.blocks().iter().position(|b| b.name == new.name);
        match at {
            Some(i) => {
                let old = self.doc.blocks()[i].clone();
                self.doc.put_block(i, new.clone());
                (i, old, new)
            }
            None => {
                self.doc.set_block(new.clone());
                (self.doc.blocks().len() - 1, Block { gone: true, ..new.clone() }, new)
            }
        }
    }
}

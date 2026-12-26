//! Geçmiş: bir komut bir adımdır. Adımın adı ve özeti listede görünür; listeden bir adıma dönülür, süren komutun ve makronun
//! adımları tek adıma toplanır.

use crate::Editor;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Adımın ne yaptığı. Arayüz çevirir.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Done {
    /// isteğin adı ("offset"); modüllerin işinde boş
    pub cmd: String,
    /// değişen ya da eklenen nesne
    pub count: usize,
    /// uzaklık, açı, yarıçap
    pub value: Option<f64>,
    /// kullanıcının verdiği ad: makro
    pub name: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entry {
    pub id: u64,
    #[serde(flatten)]
    pub done: Done,
}

impl Editor {
    /// Bütün adımlar ve kaçının uygulanmış olduğu. Projeden gelen fark adım değildir.
    pub fn history(&self) -> (Vec<Entry>, usize) {
        let skip = self.restored as usize;
        (self.steps[skip..].iter().map(|s| Entry { id: s.id, done: s.done.clone() }).collect(), self.at - skip)
    }
    /// Son adımın özeti.
    pub fn describe(&mut self, done: Done) {
        if let Some(k) = self.at.checked_sub(1) {
            self.steps[k].done = done;
        }
    }
    /// Verilen adımdan sonraki hale döner ([`revision`](Self::revision)); öyle bir adım yoksa olduğu gibi kalır.
    pub fn go_to(&mut self, revision: u64) -> bool {
        let first = if self.restored { self.steps[0].id } else { 0 };
        let to = if revision == first {
            self.restored as usize
        } else {
            self.steps.iter().position(|s| s.id == revision).map_or(usize::MAX, |k| k + 1)
        };
        if to == usize::MAX {
            return false;
        }
        while self.at > to && self.undo() {}
        while self.at < to && self.redo() {}
        true
    }
    /// `from` numaralı halden sonraki adımları tek adım yapar; şimdiki halin numarası değişmez.
    pub fn merge(&mut self, from: u64, done: Done) -> bool {
        let first = if from == 0 { 0 } else { self.steps.iter().position(|s| s.id == from).map_or(usize::MAX, |k| k + 1) };
        if first >= self.at || (self.restored && first == 0) {
            return false;
        }
        self.steps.truncate(self.at);
        let parts = self.steps.split_off(first);
        self.at = first + 1;
        let mut one = parts[parts.len() - 1].clone();
        let made: BTreeSet<u32> = parts.iter().flat_map(|s| &s.added).copied().collect();
        let gone: BTreeSet<u32> = parts.iter().flat_map(|s| &s.removed).copied().collect();
        // arada doğup ölenler hiçbir halde görünmez
        one.added = made.difference(&gone).copied().collect();
        one.removed = gone.difference(&made).copied().collect();
        one.layers = parts.iter().flat_map(|s| s.layers.clone()).collect();
        let groups = || parts.iter().filter_map(|s| s.groups.as_ref());
        one.groups = groups().next().zip(groups().next_back()).map(|(a, b)| (a.0.clone(), b.1.clone()));
        let scales = || parts.iter().filter_map(|s| s.scale);
        one.scale = scales().next().zip(scales().next_back()).map(|(a, b)| (a.0, b.1));
        one.blocks = parts.iter().flat_map(|s| s.blocks.clone()).collect();
        let tables = || parts.iter().filter_map(|s| s.tables.as_ref());
        one.tables = tables().next().zip(tables().next_back()).map(|(a, b)| Box::new((a.0.clone(), b.1.clone())));
        one.counts = vec![];
        for s in &parts {
            one.counts.resize(one.counts.len().max(s.counts.len()), 0);
            one.counts.iter_mut().zip(&s.counts).for_each(|(n, d)| *n += d);
        }
        one.done = done;
        self.steps.push(one);
        true
    }
}

//! Yazıların içeriği: bul ve değiştir, denetlenecek sözcükler. Yazı, çok satırlı yazı, öznitelik, tablo ve işaret çizgisi aynı yoldan gezilir.

use crate::note::{Note, Shape};
use crate::{Editor, Fault};
use pegax_model::{Entity, Kind};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Search {
    pub find: String,
    /// büyük küçük harf ayrılır
    pub exact: bool,
    /// bütün sözcük
    pub word: bool,
    /// boşsa bütün çizim
    pub ids: Vec<u32>,
    pub visible: Vec<bool>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Hit {
    pub id: u32,
    pub text: String,
    /// bu nesnede kaç kez geçer
    pub count: usize,
    /// yazı başka nesneden türer: değiştirilmez
    pub linked: bool,
}

/// Türkçe harfler korunur: "I" ile "ı", "İ" ile "i" eşleşir.
fn lower(c: char) -> char {
    match c {
        'I' => 'ı',
        'İ' => 'i',
        c => c.to_lowercase().next().unwrap_or(c),
    }
}
/// `find`'ın geçtiği yerler, bayt aralığı.
pub fn matches(text: &str, find: &str, exact: bool, word: bool) -> Vec<(usize, usize)> {
    let q: Vec<char> = if exact { find.chars().collect() } else { find.chars().map(lower).collect() };
    if q.is_empty() {
        return vec![];
    }
    let t: Vec<(usize, char)> = text.char_indices().collect();
    let end = |k: usize| t.get(k).map_or(text.len(), |c| c.0);
    let mut out = vec![];
    let mut k = 0;
    while k + q.len() <= t.len() {
        let same = q.iter().zip(&t[k..]).all(|(a, b)| *a == if exact { b.1 } else { lower(b.1) });
        let edge = |i: Option<usize>| i.and_then(|i| t.get(i)).is_none_or(|c| !c.1.is_alphanumeric());
        if same && (!word || edge(k.checked_sub(1)) && edge(Some(k + q.len()))) {
            out.push((t[k].0, end(k + q.len())));
            k += q.len();
        } else {
            k += 1;
        }
    }
    out
}
fn swap(text: &str, list: &[(usize, usize)], to: &str) -> String {
    let (mut out, mut at) = (String::new(), 0);
    for (a, b) in list {
        out.push_str(&text[at..*a]);
        out.push_str(to);
        at = *b;
    }
    out + &text[at..]
}
/// MTEXT'in biçim kodları dışında kalan parçaları.
fn free_parts(raw: &str) -> Vec<(usize, usize)> {
    let b = raw.as_bytes();
    let (mut out, mut from, mut k) = (vec![], 0, 0);
    while k < b.len() {
        let len = match b[k] {
            b'{' | b'}' => 1,
            b'\\' => match b.get(k + 1) {
                Some(b'f' | b'F' | b'H' | b'W' | b'Q' | b'T' | b'A' | b'C' | b'c' | b'p' | b'S') => {
                    raw[k..].find(';').map_or(b.len() - k, |i| i + 1)
                }
                Some(c) if c.is_ascii() => 2,
                _ => 1,
            },
            _ => {
                k += 1;
                continue;
            }
        };
        if from < k {
            out.push((from, k));
        }
        k += len;
        from = k;
    }
    if from < b.len() {
        out.push((from, b.len()));
    }
    out
}

/// Nesnenin değiştirilebilir metinleri.
fn words<'a>(e: &'a Entity, n: Option<&'a Note>) -> Vec<&'a str> {
    match n {
        Some(n) => match &n.shape {
            Shape::Table { cells, .. } => cells.iter().flatten().map(|s| &s[..]).collect(),
            Shape::Pin { .. } => vec![],
            _ => n.text.as_deref().into_iter().collect(),
        },
        None if matches!(e.kind, Kind::Text | Kind::Attrib | Kind::MText) => e.s.first().and_then(|s| s.as_deref()).into_iter().collect(),
        None => vec![],
    }
}

impl Editor {
    fn scope(&self, s: &Search) -> Vec<u32> {
        let ids: Vec<u32> = if s.ids.is_empty() { self.on_layers(&s.visible) } else { self.group(&s.ids) };
        let kinds = |i: &u32| {
            matches!(self.doc.entities.get(*i as usize).kind(), Kind::Text | Kind::Attrib | Kind::MText) || self.note(*i).is_some()
        };
        ids.into_iter().filter(kinds).collect()
    }
    /// Yazıların düz hali: nesne ve metinleri.
    pub fn texts(&self, s: &Search) -> Vec<(u32, Vec<String>)> {
        let of = |i: u32| {
            let e = self.entity(i).ok()?;
            let plain = |t: &str| if e.kind == Kind::MText { pegax_model::mtext::parse(t).text } else { t.to_owned() };
            Some((i, words(&e, self.note(i)).into_iter().map(plain).collect::<Vec<_>>()))
        };
        self.scope(s).into_iter().filter_map(of).filter(|t| !t.1.is_empty()).collect()
    }
    /// `find`'ın geçtiği yazılar.
    pub fn find_text(&self, s: &Search) -> Vec<Hit> {
        let mut out = vec![];
        for (id, list) in self.texts(s) {
            let count = list.iter().map(|t| matches(t, &s.find, s.exact, s.word).len()).sum();
            if count > 0 {
                let first = list.iter().find(|t| !matches(t, &s.find, s.exact, s.word).is_empty()).cloned().unwrap_or_default();
                out.push(Hit { id, text: first, count, linked: self.is_derived(id) });
            }
        }
        out
    }
    /// Yazısı başka nesneden ya da dışarıdan gelir.
    fn is_derived(&self, id: u32) -> bool {
        let field = self.note(id).is_some_and(|n| match &n.shape {
            Shape::Table { data, .. } => data.is_some(),
            Shape::Field { .. } => true,
            _ => false,
        });
        self.links.contains_key(&id) || field
    }
    /// Değiştirir; değişen nesneleri ve değiştirme sayısını verir. Bağlı etiket ve canlı tablo atlanır.
    pub fn replace_text(&mut self, s: &Search, to: &str) -> Result<(Vec<u32>, usize, usize), Fault> {
        if s.find.is_empty() || to.chars().any(|c| c.is_control()) {
            return Err(Fault::Invalid);
        }
        let mut count = 0;
        let (mut plain, mut notes): (BTreeMap<u32, String>, Vec<(u32, Note)>) = (BTreeMap::new(), vec![]);
        let mut skipped = 0;
        for h in self.find_text(s) {
            if h.linked || self.locked(h.id) {
                skipped += 1;
                continue;
            }
            let mut one = |t: &str| {
                let m = matches(t, &s.find, s.exact, s.word);
                count += m.len();
                swap(t, &m, to)
            };
            if let Some(n) = self.note(h.id) {
                let mut n = n.clone();
                if let Shape::Table { cells, .. } = &mut n.shape {
                    cells.iter_mut().flatten().for_each(|c| *c = one(c));
                } else if let Some(t) = &mut n.text {
                    *t = one(t);
                }
                notes.push((h.id, n));
                continue;
            }
            let e = self.entity(h.id)?;
            let raw = e.s.first().cloned().flatten().unwrap_or_default();
            let new = if e.kind == Kind::MText {
                // biçim kodlarının içi aranmaz; iki biçime bölünmüş sözcük değişmez
                let (mut out, mut at) = (String::new(), 0);
                for (a, b) in free_parts(&raw) {
                    out.push_str(&raw[at..a]);
                    out.push_str(&one(&raw[a..b]));
                    at = b;
                }
                out + &raw[at..]
            } else {
                one(&raw)
            };
            if new != raw {
                plain.insert(h.id, new);
            } else {
                skipped += 1;
            }
        }
        if plain.is_empty() && notes.is_empty() {
            return Err(if skipped > 0 { Fault::Derived } else { Fault::Nothing });
        }
        let from = self.revision();
        let mut made = vec![];
        if !plain.is_empty() {
            let ids: Vec<u32> = plain.keys().copied().collect();
            let mut list = plain.into_values();
            made = self.edit(&ids, |e| {
                e.s[0] = list.next();
                true
            })?;
        }
        if !notes.is_empty() {
            let list = notes.iter().map(|(i, n)| Ok((n.clone(), self.entity(*i)?))).collect::<Result<Vec<_>, Fault>>()?;
            made.extend(self.put_notes(notes.into_iter().map(|n| n.0).collect(), list)?);
        }
        self.merge(from, Default::default());
        Ok((made, count, skipped))
    }
    /// Yazılardaki sözcükler ve geçtikleri nesneler; sayı, kod ve tek harf girmez.
    pub fn vocabulary(&self, s: &Search) -> BTreeMap<String, BTreeSet<u32>> {
        let mut out: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
        for (id, list) in self.texts(s) {
            for w in list.iter().flat_map(|t| t.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’' || c == '_'))) {
                let w = w.trim_matches(['\'', '’']);
                if w.chars().count() > 1 && w.chars().all(|c| c.is_alphabetic() || c == '\'' || c == '’') {
                    out.entry(w.to_owned()).or_default().insert(id);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_respects_words_and_case() {
        let t = "IŞIK direği, ışıklık; Işık";
        assert_eq!(matches(t, "ışık", false, false).len(), 3);
        assert_eq!(matches(t, "ışık", false, true).len(), 2);
        assert_eq!(matches(t, "Işık", true, false).len(), 1);
        assert_eq!(swap(t, &matches(t, "ışık", false, true), "Lamba"), "Lamba direği, ışıklık; Lamba");
    }

    #[test]
    fn format_codes_are_not_text() {
        let raw = r"{\fArial|b1;Arial} yazı\PArial \S1^2;";
        let parts: Vec<&str> = free_parts(raw).into_iter().map(|(a, b)| &raw[a..b]).collect();
        assert_eq!(parts, ["Arial", " yazı", "Arial "]);
    }
}

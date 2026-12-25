//! Ölçek bilen boylar: yazı ve blok kâğıttaki boyunu (mm) taşır, ölçü ve etiketin boyu stilindedir. Çizimin ölçeği
//! ([`crate::Tables::scale`]) değişince hepsi birlikte yeniden boylanır; paftanın penceresi de aynı yolu kullanır.

use crate::{transform, Editor, Fault};
use pegax_geom::Affine;
use pegax_model::{Document, Entity, Kind};

/// Kâğıttaki boyu taşıyan ek veri: yazıda büyük harf yüksekliği, blokta ölçek katsayısının milimetresi.
pub const PAPER_SIZE: &str = "KAGIT_MM";
pub const DRAWING_SCALE: f64 = 1000.0;

/// Kâğıttaki boyu; ölçekle değişmeyen nesnede yok.
pub fn paper_size(e: &Entity) -> Option<f64> {
    if !matches!(e.kind, Kind::Text | Kind::MText | Kind::Insert) {
        return None;
    }
    e.data.iter().find(|d| d.0 == PAPER_SIZE)?.1.parse().ok().filter(|v: &f64| v.is_finite() && *v > 0.0)
}
/// Çizimdeki boyu, m.
fn size(e: &Entity) -> f64 {
    // yazının yüksekliği ile bloğun ölçeği aynı sıradadır
    e.f.get(3).map_or(0.0, |v| v.abs())
}
/// Yerleştiği nokta çevresinde `k` kat; değişmezse `false`.
fn grow(e: &mut Entity, k: f64) -> bool {
    let (x, y) = (e.f[0], e.f[1]);
    (k - 1.0).abs() > 1e-12 && transform(e, &Affine { a: k, b: 0.0, c: 0.0, d: k, e: x - k * x, f: y - k * y })
}

impl Editor {
    /// Çizimin ölçeği, 1:N.
    pub fn drawing_scale(&self) -> f64 {
        self.tables().scale.unwrap_or(DRAWING_SCALE)
    }
    /// Seçilen yazı ve blokların boyu kâğıda bağlanır (`mm`; verilmezse şimdiki boyunun karşılığı) ya da bağı kalkar.
    pub fn set_paper(&mut self, ids: &[u32], mm: Option<f64>, on: bool) -> Result<Vec<u32>, Fault> {
        if mm.is_some_and(|v| !(v.is_finite() && v > 0.0 && v < 1e4)) {
            return Err(Fault::Invalid);
        }
        let k = self.drawing_scale() / 1000.0;
        // etiketin ve notun boyu stilindedir
        let own = |s: &Self, i: &u32| s.link(*i).is_none() && s.note(*i).is_none_or(|n| !n.owns_block());
        let ids: Vec<u32> = ids.iter().copied().filter(|i| own(self, i)).collect();
        self.edit(&ids, |e| {
            if !matches!(e.kind, Kind::Text | Kind::MText | Kind::Insert) || size(e) <= 0.0 {
                return false;
            }
            let before = e.clone();
            e.data.retain(|d| d.0 != PAPER_SIZE);
            if on {
                let want = mm.unwrap_or_else(|| (size(e) / k * 1e6).round() / 1e6);
                grow(e, want * k / size(e));
                e.data.push((PAPER_SIZE.into(), want.to_string()));
            }
            *e != before
        })
    }
    /// Çizimin ölçeğini değiştirir: kâğıtta boyu olan her şey tek adımda yeniden boylanır. Boylananların sayısı.
    pub fn set_scale(&mut self, to: f64) -> Result<usize, Fault> {
        if !(1.0..=1e6).contains(&to) {
            return Err(Fault::Invalid);
        }
        let from = self.drawing_scale();
        let mut t = self.tables().clone();
        t.scale = Some(to);
        t.dims.iter_mut().for_each(|d| d.scale = to);
        t.labels.iter_mut().for_each(|l| l.height = (l.height / from * 1e12).round() / 1e12 * to);
        let start = self.revision();
        let mut n = self.set_tables(t)?;
        // etiket ve sembolün metre olarak yazılmış boyu da ölçekle gider
        let old: Vec<(u32, crate::Note)> = self.notes().iter().filter(|n| n.1.height.is_some()).map(|(i, n)| (*i, (*n).clone())).collect();
        let mut again = (vec![], vec![]);
        for (id, mut note) in old.into_iter().filter(|o| !self.on_locked_layer(o.0)) {
            crate::tie::sized(&mut note, to / from);
            let Ok(like) = self.entity(id) else { continue };
            again.0.push(id);
            again.1.push((note, like));
        }
        n += again.0.len();
        if !again.0.is_empty() {
            self.put_notes(again.0, again.1)?;
        }
        let sized = |s: &Self, i: u32| {
            let e = s.doc().entities.get(i as usize);
            matches!(e.kind(), Kind::Text | Kind::MText | Kind::Insert)
                && !e.is_deleted()
                && e.data().iter().any(|d| d.0 == PAPER_SIZE)
                && !s.on_locked_layer(i)
        };
        let ids: Vec<u32> = (0..self.doc().entities.len() as u32).filter(|i| sized(self, *i)).collect();
        if !ids.is_empty() {
            let made = self.edit(&ids, |e| paper_size(e).is_some_and(|mm| size(e) > 0.0 && grow(e, mm * to / 1000.0 / size(e))));
            n += made.map_or(0, |m| m.len());
        }
        self.merge(start, Default::default());
        Ok(n)
    }
    /// Çizimin başka ölçekteki hali: `see` geçici durumu görür, sonra iz bırakmadan geri sarılır.
    pub fn at_scale<T>(&mut self, scale: f64, see: impl FnOnce(&Document) -> T) -> T {
        if scale == self.drawing_scale() && self.tables().dims.iter().all(|d| d.scale == scale) {
            return see(self.doc());
        }
        self.sandbox(|e| {
            // kilitli nesnenin de kâğıttaki boyu doğru olur
            let was = (std::mem::replace(&mut e.unlocking, true), std::mem::replace(&mut e.scaling, true));
            let _ = e.set_scale(scale);
            (e.unlocking, e.scaling) = was;
            see(e.doc())
        })
    }
}

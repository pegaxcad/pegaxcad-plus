//! Çitle kesme: nesnenin çitin içinde ve dışında kalan parçaları, bunlarla kopyala, taşı, sil, dışa aktar.

use crate::link::Bind;
use crate::prims::{self, dist, El, Prim, P2};
use crate::region::{Fence, FenceMode, Region, Side, ON};
use crate::track::Track;
use crate::{ops, transform, Editor, Fault};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::overlay::FloatOverlay;
use pegax_geom::Affine;
use pegax_model::{Entity, Kind};

/// Kesilen nesne: içerideki ve dışarıdaki parçaları.
#[derive(Clone, Debug, Default)]
pub struct Cut {
    pub inside: Vec<Entity>,
    pub outside: Vec<Entity>,
    /// bu tür kesilmez (yazı, blok, ölçü): yerinin bulunduğu yana bütünüyle gitti
    pub whole: bool,
}

/// Çitin aldıkları.
#[derive(Clone, Debug, Default)]
pub struct Taken {
    /// işlenecek nesneler ve parçaları
    pub parts: Vec<Entity>,
    /// asılları
    pub ids: Vec<u32>,
    /// geride kalan parçalar
    pub rest: Vec<Entity>,
    /// kesilenler
    pub cut: usize,
    /// kesilemeyip bütün alınan ya da bırakılanlar
    pub whole: usize,
    /// `ids` sırası → `parts` sırası: kesilmeden alınanlar
    pub(crate) heirs: Vec<(u32, usize)>,
}

/// Yolun, çitin iki yanındaki parçaları. Dışarıdaki yolun yalnız sınırın üstünden geçen kısmı (komşu parselin ortak kenarı) kesilmez.
fn split(t: &Track, r: &Region) -> (Vec<Track>, Vec<Track>) {
    let n = t.els.len() as f64;
    let mut at = vec![0.0];
    for (i, e) in t.els.iter().enumerate() {
        at.extend(r.cuts(e).0.into_iter().map(|t| i as f64 + t));
        at.push(i as f64 + 1.0);
    }
    // ardışık aynı yanlı aralıklar tek parçadır
    let mut runs: Vec<(f64, f64, bool)> = vec![];
    let mut entered = false;
    for w in at.windows(2) {
        let i = (w[0] as usize).min(t.els.len() - 1);
        let mid = t.els[i].at((w[0] + w[1]) / 2.0 - i as f64);
        let side = r.side(mid);
        entered |= side == Side::In;
        let inside = side != Side::Out;
        match runs.last_mut() {
            Some(l) if l.2 == inside => l.1 = w[1],
            _ => runs.push((w[0], w[1], inside)),
        }
    }
    if runs.len() == 1 {
        return if runs[0].2 { (vec![t.clone()], vec![]) } else { (vec![], vec![t.clone()]) };
    }
    if !entered {
        return (vec![], vec![t.clone()]);
    }
    if t.closed && runs[0].2 == runs[runs.len() - 1].2 {
        // başlangıçtan geçen parça bütündür
        let last = runs.pop().expect("iki aralık");
        runs[0].0 = last.0;
    }
    let (mut a, mut b) = (vec![], vec![]);
    for (from, to, inside) in runs {
        let (from, to) = (if from >= n { 0.0 } else { from }, to);
        if let Some(p) = t.part(from, to) {
            (if inside { &mut a } else { &mut b }).push(p);
        }
    }
    (a, b)
}

/// Eğrinin ekranda ve seçimde kullanılan kirişleri.
fn chords(list: &[Prim]) -> Option<Track> {
    let mut t = Track { els: vec![], closed: false, z: vec![] };
    for p in list {
        let Prim::Curve { el, z, .. } = p else { continue };
        if t.els.last().is_some_and(|l| dist(l.at(1.0), el.at(0.0)) > ON) {
            return None;
        }
        if t.z.is_empty() {
            t.z.push(z[0]);
        }
        t.els.push(*el);
        t.z.push(z[1]);
    }
    let first = t.els.first()?.at(0.0);
    t.closed = t.els.len() > 2 && dist(first, t.els[t.els.len() - 1].at(1.0)) <= ON;
    Some(t)
}

fn rings(e: &El) -> usize {
    if let El::Arc(a) = e {
        ((a.sweep.abs() / std::f64::consts::TAU * 256.0).ceil() as usize).max(8)
    } else {
        1
    }
}
/// Taramanın sınırını keser; yaylı çit 1/256 daire kirişleriyle.
fn hatch(e: &Entity, r: &Region) -> Option<Cut> {
    let h = e.hatch.as_ref()?;
    let o = r.els[0].at(0.0);
    let local = |p: P2| [p[0] - o[0], p[1] - o[1]];
    let edge: Vec<P2> = r.els.iter().flat_map(|e| (0..rings(e)).map(move |k| e.at(k as f64 / rings(e) as f64))).map(local).collect();
    let loops: Vec<Vec<P2>> = h.loops.iter().map(|l| l.as_chunks::<2>().0.iter().map(|p| local([p[0], p[1]])).collect()).collect();
    let side = |rule| {
        let shapes: Vec<Vec<Vec<P2>>> = FloatOverlay::<P2, i64>::from_subj_and_clip(&loops, &edge).overlay(rule, FillRule::EvenOdd);
        let made = shapes.into_iter().map(|s| {
            let mut x = e.clone();
            let h = x.hatch.as_mut().expect("tarama");
            h.loops = s.into_iter().map(|l| l.into_iter().flat_map(|p| [p[0] + o[0], p[1] + o[1]]).collect()).collect();
            // 92: 1 dış sınır + 2 çoklu çizgi
            h.loop_flags = (0..h.loops.len()).map(|k| if k == 0 { 3 } else { 2 }).collect();
            x.outline = None;
            x
        });
        made.collect::<Vec<_>>()
    };
    Some(Cut { inside: side(OverlayRule::Intersect), outside: side(OverlayRule::Difference), whole: false })
}

impl Editor {
    /// Nesneyi çitte keser.
    pub fn cut(&self, id: u32, r: &Region) -> Result<Cut, Fault> {
        let list = prims::of(&self.doc, id as usize);
        let e = self.entity(id)?;
        let v = r.relation(&list);
        if v.inside {
            return Ok(Cut { inside: vec![e], ..Default::default() });
        }
        if !v.touches {
            return Ok(Cut { outside: vec![e], ..Default::default() });
        }
        let track = match e.kind {
            Kind::Ellipse | Kind::Spline | Kind::Leader => chords(&list).map(|t| (t, e.like(Kind::LwPolyline, vec![0.0], vec![0]))),
            Kind::Hatch if e.normal == [0.0, 0.0, 1.0] => {
                if let Some(c) = hatch(&e, r) {
                    return Ok(c);
                }
                None
            }
            _ => ops::to_track(&e).map(|t| {
                let mut e = e.clone();
                crate::flatten(&mut e);
                (t, e)
            }),
        };
        if let Some((t, like)) = track {
            let (a, b) = split(&t, r);
            if b.is_empty() {
                return Ok(Cut { inside: vec![e], ..Default::default() });
            }
            if a.is_empty() {
                return Ok(Cut { outside: vec![e], ..Default::default() });
            }
            let made = |v: Vec<Track>| v.iter().map(|t| t.entity(&like)).collect();
            return Ok(Cut { inside: made(a), outside: made(b), whole: false });
        }
        let b = prims::bounds(&list);
        let at = list.iter().find_map(|p| if let Prim::Node { p, .. } = p { Some([p[0], p[1]]) } else { None });
        let inside = r.side(at.unwrap_or([(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0])) != Side::Out;
        let (a, b) = if inside { (vec![e], vec![]) } else { (vec![], vec![e]) };
        Ok(Cut { inside: a, outside: b, whole: true })
    }

    /// Çitin ve kipin aldığı nesneler; kırpan kiplerde parçaları.
    pub fn take(&mut self, f: &Fence, mode: FenceMode, visible: &[bool]) -> Result<Taken, Fault> {
        let r = Region::of(f).ok_or(Fault::Invalid)?;
        if mode.clips() && !r.is_closed() {
            return Err(Fault::Unsupported);
        }
        let free = self.free(visible);
        let ids = self.fenced(&r, mode, &free);
        let ids = self.group(&ids);
        let mut out = Taken::default();
        // öznitelik, bloğunun gittiği yana gider
        let mut head = true;
        for id in ids {
            let tagged = self.doc.entities.get(id as usize).tag().is_some();
            let e = self.entity(id)?;
            let c = if !mode.clips() || tagged && head {
                Cut { inside: vec![e], ..Default::default() }
            } else if tagged {
                Cut { outside: vec![e], ..Default::default() }
            } else {
                let c = self.cut(id, &r)?;
                if mode == FenceMode::OutsideClip {
                    Cut { inside: c.outside, outside: c.inside, whole: c.whole }
                } else {
                    c
                }
            };
            if !tagged {
                head = !c.inside.is_empty();
            }
            out.whole += c.whole as usize;
            if c.inside.is_empty() {
                continue;
            }
            if c.outside.is_empty() {
                out.heirs.push((id, out.parts.len()));
            } else {
                out.cut += 1;
            }
            out.ids.push(id);
            out.parts.extend(c.inside);
            out.rest.extend(c.outside);
        }
        if out.ids.is_empty() {
            return Err(Fault::Nothing);
        }
        Ok(out)
    }
    /// Çit içindekileri siler; kırpan kipte dışarıda kalan parçalar durur.
    pub fn fence_delete(&mut self, t: Taken) -> Result<Vec<u32>, Fault> {
        self.commit_bound(t.ids, &t.rest, &[], Bind::Remove)
    }
    /// Çit içindekileri taşır ya da kopyalar.
    pub fn fence_move(&mut self, t: Taken, d: P2, copy: bool) -> Result<Vec<u32>, Fault> {
        crate::finite(&d)?;
        let shift = Affine::translate(d[0], d[1]);
        let mut made = t.parts;
        for e in &mut made {
            if e.kind == Kind::Dimension {
                *e = ops::dimension_as_insert(&self.doc, e).unwrap_or_else(|| e.clone());
            }
            if !transform(e, &shift) {
                return Err(Fault::Unsupported);
            }
        }
        if copy {
            return self.commit_bound(vec![], &made, &[], Bind::Copy(&t.heirs));
        }
        let n = made.len();
        made.extend(t.rest);
        let mut ids = self.commit_bound(t.ids, &made, &[], Bind::Follow { heirs: &t.heirs, turn: Some(&shift) })?;
        ids.truncate(n);
        Ok(ids)
    }
    /// Çit içindekiler, kaydedilebilir ayrı bir çizim olarak: katmanlar, bloklar ve biçemler birliktedir.
    pub fn fence_document(&mut self, t: &Taken) -> pegax_model::Document {
        let mut d = self.shell();
        t.parts.iter().for_each(|e| {
            d.push(e);
        });
        d
    }
}

//! Budama, uzatma, yuvarlatma, birleştirme, patlatma, bölme.

use crate::prims::{dist, lerp, Arc, Box4, El, Prim, P2};
use crate::request::heading;
use crate::smooth::Smooth;
use crate::track::{corner, Track};
use crate::transform::{flatten, transform};
use crate::Fault;
use pegax_geom::math::atan2;
use pegax_geom::Affine;
use pegax_model::{Document, Entity, Kind};
use std::f64::consts::TAU;

const TOUCH: f64 = 1e-9;

fn track(e: &Entity) -> Result<(Entity, Track), Fault> {
    let mut e = e.clone();
    if !flatten(&mut e) {
        return Err(Fault::Unsupported);
    }
    let t = Track::of(&e).ok_or(Fault::Unsupported)?;
    Ok((e, t))
}
pub fn to_track(e: &Entity) -> Option<Track> {
    track(e).ok().map(|t| t.1)
}

/// `t`'nin, ötekilerle kesiştiği yerler (parça sırası + yer), sıralı.
fn cuts(t: &Track, others: &[Prim]) -> Vec<f64> {
    let mut out = vec![];
    for (i, e) in t.els.iter().enumerate() {
        for p in others {
            let Prim::Curve { el, .. } = p else { continue };
            for (a, b) in e.meets(el) {
                // değen uç da keser
                let (ea, eb) = (TOUCH / e.length().max(TOUCH), TOUCH / el.length().max(TOUCH));
                let wrap = |e: &El, t: f64| match e {
                    El::Arc(k) if t > 1.0 && TAU / k.sweep.abs() - t < 1e-9 => 0.0,
                    _ => t,
                };
                let (a, b) = (wrap(e, a), wrap(el, b));
                if (-ea..=1.0 + ea).contains(&a) && (-eb..=1.0 + eb).contains(&b) {
                    out.push(i as f64 + a.clamp(0.0, 1.0));
                }
            }
        }
    }
    out.sort_by(f64::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    out
}

/// Elips ya da eğri; `flatten` edilmiş hali ve kendisi.
pub fn smooth(e: &Entity) -> Option<(Entity, Smooth)> {
    let mut e = e.clone();
    (matches!(e.kind, Kind::Ellipse | Kind::Spline) && flatten(&mut e)).then(|| Smooth::of(&e)).flatten().map(|s| (e, s))
}

/// Tıklanan yeri, iki yanındaki en yakın kesişimler arasında siler.
pub fn trim(e: &Entity, at: P2, others: &[Prim]) -> Result<Vec<Entity>, Fault> {
    if let Some((e, s)) = smooth(e) {
        return s.trim(at, others, &e);
    }
    let (e, t) = track(e)?;
    let n = t.els.len() as f64;
    let (k, _) = t.nearest(at);
    let cuts = cuts(&t, others);
    let before = cuts.iter().rev().find(|c| **c < k).copied();
    let after = cuts.iter().find(|c| **c > k).copied();
    let parts = if t.closed {
        // iki kesişim gerekir; başlangıçtan geçilir
        let (Some(first), Some(last)) = (cuts.first(), cuts.last()) else { return Err(Fault::NoIntersection) };
        if cuts.len() < 2 {
            return Err(Fault::NoIntersection);
        }
        vec![t.part(after.unwrap_or(*first), before.unwrap_or(*last))]
    } else {
        let inner = |c: &f64| *c > 1e-9 && *c < n - 1e-9;
        let (b, a) = (before.filter(inner), after.filter(inner));
        if b.is_none() && a.is_none() {
            return Err(Fault::NoIntersection);
        }
        vec![b.and_then(|b| t.part(0.0, b)), a.and_then(|a| t.part(a, n))]
    };
    Ok(parts.into_iter().flatten().map(|p| p.entity(&e)).collect())
}

/// Tıklanan yere yakın ucu, önündeki ilk nesneye kadar uzatır.
pub fn extend(e: &Entity, at: P2, others: &[Prim]) -> Result<Entity, Fault> {
    let (e, t) = track(e)?;
    if t.closed {
        return Err(Fault::Unsupported);
    }
    let start = t.nearest(at).0 < t.els.len() as f64 / 2.0;
    let mut t = if start { t.reversed() } else { t };
    let last = t.els.len() - 1;
    let el = t.els[last];
    let mut best = f64::INFINITY;
    for p in others {
        let Prim::Curve { el: o, .. } = p else { continue };
        let eps = TOUCH / o.length().max(TOUCH);
        for (a, b) in el.meets(o) {
            if a > 1.0 + TOUCH / el.length().max(TOUCH) && (-eps..=1.0 + eps).contains(&b) {
                best = best.min(a);
            }
        }
    }
    if let El::Arc(k) = el {
        // çember kendine dönmeden
        if best >= TAU / k.sweep.abs() - 1e-9 {
            return Err(Fault::NoIntersection);
        }
    }
    if !best.is_finite() {
        return Err(Fault::NoIntersection);
    }
    t.els[last] = match el {
        El::Seg(a, _) => El::Seg(a, el.at(best)),
        El::Arc(k) => El::Arc(Arc { sweep: k.sweep * best, ..k }),
    };
    // kot, son parçanın eğimiyle sürer
    let z = t.z[last] + (t.z[last + 1] - t.z[last]) * best;
    t.z[last + 1] = z;
    Ok(if start { t.reversed() } else { t }.entity(&e))
}

/// İki çizginin köşesini `r` yarıçapıyla yuvarlatır; 0 köşeyi keskin birleştirir. Tıklanan yanlar kalır.
pub fn fillet(a: &Entity, pa: P2, b: &Entity, pb: P2, r: f64) -> Result<Vec<Entity>, Fault> {
    let ((a, ta), (b, tb)) = (track(a)?, track(b)?);
    let ([El::Seg(a0, a1)], [El::Seg(b0, b1)]) = (&ta.els[..], &tb.els[..]) else { return Err(Fault::Unsupported) };
    let (sa, sb) = (El::Seg(*a0, *a1), El::Seg(*b0, *b1));
    let (u, v) = *sa.meets(&sb).first().ok_or(Fault::Parallel)?;
    let x = sa.at(u);
    // tıklanan nokta köşenin hangi yanındaysa o uç kalır
    let keep = |s: &El, p: P2, at: f64| if s.nearest(p) < at { 0 } else { 1 };
    let (ka, kb) = (keep(&sa, pa, u), keep(&sb, pb, v));
    let (fa, fb) = ([*a0, *a1][ka], [*b0, *b1][kb]);
    if dist(fa, x) < TOUCH || dist(fb, x) < TOUCH {
        return Err(Fault::NoIntersection);
    }
    let (p, q, arc) = if r > 0.0 {
        let (p, q, k) = corner(fa, x, fb, r).ok_or(Fault::TooLarge)?;
        (p, q, Some(k))
    } else {
        (x, x, None)
    };
    let side = |e: &Entity, t: &Track, far: P2, k: usize, end: P2| {
        // kot, çizginin kendi eğiminde
        let whole = El::Seg(t.els[0].at(0.0), t.els[0].at(1.0));
        let l = whole.length();
        let s = if let El::Seg(o, w) = whole { ((end[0] - o[0]) * (w[0] - o[0]) + (end[1] - o[1]) * (w[1] - o[1])) / (l * l) } else { 0.0 };
        let z = t.z[0] + (t.z[1] - t.z[0]) * s;
        let part = if k == 0 {
            Track { els: vec![El::Seg(far, end)], closed: false, z: vec![t.z[0], z], w: vec![] }
        } else {
            Track { els: vec![El::Seg(end, far)], closed: false, z: vec![z, t.z[1]], w: vec![] }
        };
        (part.els[0].length() > TOUCH).then(|| part.entity(e))
    };
    let mut out: Vec<Entity> = [side(&a, &ta, fa, ka, p), side(&b, &tb, fb, kb, q)].into_iter().flatten().collect();
    if let Some(k) = arc {
        let like = a.like(Kind::Arc, vec![], vec![]);
        out.push(Track { els: vec![El::Arc(k)], closed: false, z: vec![ta.z[0]; 2], w: vec![] }.entity(&like));
    }
    Ok(out)
}

/// Köşede ne yapılacağı: yuvarlatma yarıçapı ya da iki yandan pah boyu.
#[derive(Clone, Copy, Debug)]
pub enum Cut {
    Round(f64),
    Chamfer(f64, f64),
}

/// Çoklu çizginin düz köşelerini yuvarlatır ya da pahlar; sığmayan köşe keskin kalır. `only`: yalnız bu köşe.
pub fn cut_corners(e: &Entity, cut: Cut, only: Option<usize>) -> Result<Entity, Fault> {
    let Cut::Chamfer(p, q) = cut else {
        let Cut::Round(r) = cut else { return Err(Fault::Invalid) };
        return fillet_all(e, r, only);
    };
    let (e, t) = track(e)?;
    let n = t.els.len();
    let mut out = Track { els: vec![], closed: t.closed, z: vec![], w: vec![] };
    // her kenarın başından ve sonundan kesilecek boy
    let mut ends = vec![(0.0, 0.0); n];
    let mut cuts = vec![false; n];
    for i in 0..if t.closed { n } else { n - 1 } {
        let j = (i + 1) % n;
        let straight = matches!((t.els[i], t.els[j]), (El::Seg(..), El::Seg(..)));
        let room = |k: usize, used: f64, d: f64| used + d <= t.els[k].length() * (1.0 + 1e-12);
        if straight && only.is_none_or(|k| k == j) && room(i, ends[i].0, p) && room(j, ends[j].1, q) {
            (ends[i].1, ends[j].0, cuts[i]) = (p, q, true);
        }
    }
    if !cuts.contains(&true) {
        return Err(Fault::TooLarge);
    }
    for i in 0..n {
        let l = t.els[i].length();
        let (a, b) = (ends[i].0 / l, 1.0 - ends[i].1 / l);
        let z = |u: f64| t.z[i] + (t.z[i + 1] - t.z[i]) * u;
        let w = t.w.get(i).copied();
        if (b - a) * l > TOUCH {
            out.els.push(if (a, b) == (0.0, 1.0) { t.els[i] } else { t.els[i].part(a, b) });
            out.z.push(z(a));
            out.w.extend(w);
        }
        if cuts[i] {
            let j = (i + 1) % n;
            out.els.push(El::Seg(t.els[i].at(b), t.els[j].at(ends[j].0 / t.els[j].length())));
            out.z.push(z(b));
            out.w.extend(w.map(|w| [w[1]; 2]));
        }
    }
    out.z.push(if t.closed { out.z[0] } else { t.z[n] });
    Ok(out.entity(&e))
}

/// İki nesnenin tıklanan parçalarını tek köşede buluşturur: uzayan uzar, taşan kesilir. Parça yay da olabilir, nesne açık
/// çoklu çizgi de. Tıklanan yanlar kalır.
pub fn corner_of(a: &Entity, pa: P2, b: &Entity, pb: P2, cut: Cut) -> Result<Vec<Entity>, Fault> {
    let ((a, ta), (b, tb)) = (track(a)?, track(b)?);
    if ta.closed || tb.closed {
        return Err(Fault::Unsupported);
    }
    let pick = |t: &Track, p: P2| {
        let (k, _) = t.nearest(p);
        let i = (k as usize).min(t.els.len() - 1);
        (i, k - i as f64)
    };
    let ((i, u), (j, v)) = (pick(&ta, pa), pick(&tb, pb));
    let (x, y) = (ta.els[i], tb.els[j]);
    // yayda 1'den büyük yer, başlangıçtan geriye de okunabilir
    let around = |e: &El, t: f64| match e {
        El::Arc(k) if t > 1.0 => vec![t, t - TAU / k.sweep.abs()],
        _ => vec![t],
    };
    // `t` yeri köşe olursa tıklanan yer hangi yanda kalır: +1 baştan köşeye. Uzayan parça nesnenin ucunda olmalıdır
    let side = |t: &Track, i: usize, pick: f64, at: f64| {
        let sign = if at > pick { 1.0 } else { -1.0 };
        let l = t.els[i].length();
        let fits = if sign > 0.0 { at <= 1.0 + TOUCH / l || i + 1 == t.els.len() } else { at >= -TOUCH / l || i == 0 };
        ((at - pick).abs() * l > TOUCH && fits).then_some(sign)
    };
    type Found = (f64, f64, f64, Option<El>);
    let mut best: Option<Found> = None;
    let mut offer = |s: f64, t: f64, mid: Option<El>| {
        let far = (s - u).abs() * x.length() + (t - v).abs() * y.length();
        if best.is_none_or(|b| far < b.0) {
            best = Some((far, s, t, mid));
        }
    };
    match cut {
        Cut::Round(r) if r > 0.0 => {
            let shifted = |e: &El, d: f64| Track { els: vec![*e], closed: false, z: vec![0.0; 2], w: vec![] }.offset(d).map(|t| t.els[0]);
            for (d, e) in [(r, r), (r, -r), (-r, r), (-r, -r)] {
                let (Some(p), Some(q)) = (shifted(&x, d), shifted(&y, e)) else { continue };
                for (s0, t0) in p.meets(&q) {
                    for s in around(&p, s0) {
                        for t in around(&q, t0) {
                            let (Some(f), Some(g)) = (side(&ta, i, u, s), side(&tb, j, v, t)) else { continue };
                            let (c, m, n) = (p.at(s), x.at(s), y.at(t));
                            // yay, birinci parçanın gidiş yönünden çıkıp ikincisine teğet girer
                            let (h, w) = (heading(&x, s), heading(&y, t));
                            let turn = f * (h[0] * (c[1] - m[1]) - h[1] * (c[0] - m[0]));
                            let start = atan2(m[1] - c[1], m[0] - c[0]);
                            let end = atan2(n[1] - c[1], n[0] - c[0]);
                            let sweep = if turn > 0.0 { (end - start).rem_euclid(TAU) } else { -(start - end).rem_euclid(TAU) };
                            let k = Arc { c, r, start, sweep };
                            let o = heading(&El::Arc(k), 1.0);
                            // ikinci parçada köşeden tıklanan yere gidilir
                            if (o[0] * w[0] + o[1] * w[1]) * -g > 0.0 && sweep.abs() < TAU - 1e-9 {
                                offer(s, t, Some(El::Arc(k)));
                            }
                        }
                    }
                }
            }
        }
        _ => {
            for (s0, t0) in x.meets(&y) {
                for s in around(&x, s0) {
                    for t in around(&y, t0) {
                        let (Some(f), Some(g)) = (side(&ta, i, u, s), side(&tb, j, v, t)) else { continue };
                        match cut {
                            Cut::Chamfer(p, q) if p > 0.0 || q > 0.0 => {
                                if !matches!((x, y), (El::Seg(..), El::Seg(..))) {
                                    return Err(Fault::Unsupported);
                                }
                                let (s, t) = (s - f * p / x.length(), t - g * q / y.length());
                                offer(s, t, Some(El::Seg(x.at(s), y.at(t))));
                            }
                            _ => offer(s, t, None),
                        }
                    }
                }
            }
        }
    }
    let Some((_, s, t, mid)) = best else {
        return Err(if x.meets(&y).is_empty() { Fault::Parallel } else { Fault::TooLarge });
    };
    let keep = |e: &Entity, tr: &Track, i: usize, pick: f64, at: f64| {
        let n = tr.els.len() as f64;
        let mut tr = tr.clone();
        let first = at > pick;
        let el = tr.els[i];
        let z = tr.z[i] + (tr.z[i + 1] - tr.z[i]) * at;
        let inner = (0.0..=1.0).contains(&at);
        if first && !inner {
            tr.els[i] = el.part(0.0, at);
            tr.z[i + 1] = z;
        } else if !first && !inner {
            tr.els[i] = el.part(at, 1.0);
            tr.z[i] = z;
        }
        let at = if inner {
            at
        } else if first {
            1.0
        } else {
            0.0
        };
        if first { tr.part(0.0, i as f64 + at) } else { tr.part(i as f64 + at, n) }.map(|t| t.entity(e))
    };
    let mut out: Vec<Entity> = [keep(&a, &ta, i, u, s), keep(&b, &tb, j, v, t)].into_iter().flatten().collect();
    if out.len() < 2 {
        return Err(Fault::TooLarge);
    }
    if let Some(el) = mid {
        let like = a.like(if let El::Arc(_) = el { Kind::Arc } else { Kind::Line }, vec![], vec![]);
        let z = ta.z[i] + (ta.z[i + 1] - ta.z[i]) * s;
        out.push(
            Track { els: vec![el], closed: false, z: vec![if let El::Arc(_) = el { ta.z[0] } else { z }; 2], w: vec![] }.entity(&like),
        );
    }
    Ok(out)
}

/// Çoklu çizginin bütün düz köşelerini ya da yalnız `only` köşesini yuvarlatır; sığmayan köşe keskin kalır.
pub fn fillet_all(e: &Entity, r: f64, only: Option<usize>) -> Result<Entity, Fault> {
    let (e, t) = track(e)?;
    let n = t.els.len();
    let mut ends: Vec<(P2, P2)> = t.els.iter().map(|e| (e.at(0.0), e.at(1.0))).collect();
    let mut arcs: Vec<Option<Arc>> = vec![None; n];
    for i in 0..if t.closed { n } else { n - 1 } {
        let j = (i + 1) % n;
        let (El::Seg(..), El::Seg(..)) = (t.els[i], t.els[j]) else { continue };
        if only.is_some_and(|k| k != j) {
            continue;
        }
        if let Some((p, q, k)) = corner(ends[i].0, ends[i].1, ends[j].1, r) {
            (ends[i].1, ends[j].0, arcs[i]) = (p, q, Some(k));
        }
    }
    if arcs.iter().all(Option::is_none) {
        return Err(Fault::TooLarge);
    }
    let mut out = Track { els: vec![], closed: t.closed, z: vec![t.z[0]], w: vec![] };
    let wide = |out: &mut Track, w: Option<P2>| out.w.extend(w);
    for i in 0..n {
        let el = if let El::Seg(..) = t.els[i] { El::Seg(ends[i].0, ends[i].1) } else { t.els[i] };
        if el.length() > TOUCH {
            out.els.push(el);
            out.z.push(t.z[i + 1]);
            wide(&mut out, t.w.get(i).copied());
        }
        if let Some(k) = arcs[i] {
            out.els.push(El::Arc(k));
            out.z.push(t.z[i + 1]);
            wide(&mut out, t.w.get(i).map(|w| [w[1]; 2]));
        }
    }
    Ok(out.entity(&e))
}

/// Uçları `tol` kadar yakın çizgi, yay ve açık çoklu çizgileri tek çoklu çizgi yapar; zincirler ayrı ayrı. Aralık varsa iki uç
/// ortada buluşur; yayın ucu oynatılmaz, araya çizgi girer. İkinci değer: katılan nesneler.
pub fn join(list: &[Entity], tol: f64) -> Result<Vec<(Entity, Vec<usize>)>, Fault> {
    let mut left: Vec<(usize, Entity, Track)> = vec![];
    for (i, e) in list.iter().enumerate() {
        if let Ok((e, t)) = track(e) {
            if !t.closed {
                left.push((i, e, t));
            }
        }
    }
    let end = |t: &Track| t.els[t.els.len() - 1].at(1.0);
    let tol = tol.max(1e-6);
    let mut out = vec![];
    while !left.is_empty() {
        let (i, e, mut t) = left.remove(0);
        let mut used = vec![i];
        let near = |a: P2, b: P2| dist(a, b) <= tol;
        let wide = list.iter().any(|e| e.width > 0.0 || e.widths.is_some());
        let widths = |i: usize, t: &Track| {
            if t.w.is_empty() && wide {
                vec![[list[i].width; 2]; t.els.len()]
            } else {
                t.w.clone()
            }
        };
        t.w = widths(i, &t);
        while !(near(t.els[0].at(0.0), end(&t)) && used.len() > 1) {
            let (s, f) = (t.els[0].at(0.0), end(&t));
            // en yakın uç önce: tolerans içinde birkaç aday olabilir
            let far = |o: &Track| {
                let d = [o.els[0].at(0.0), end(o)].map(|p| dist(p, s).min(dist(p, f)));
                d[0].min(d[1])
            };
            let next = left.iter().enumerate().map(|(k, l)| (far(&l.2), k)).filter(|n| n.0 <= tol).min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, k)) = next else { break };
            let (i, _, mut o) = left.remove(k);
            o.w = widths(i, &o);
            used.push(i);
            let (os, of) = (o.els[0].at(0.0), end(&o));
            let (a, b) = if near(os, f) {
                (t, o)
            } else if near(of, f) {
                (t, o.reversed())
            } else if near(of, s) {
                (o, t)
            } else {
                (o.reversed(), t)
            };
            t = weld(a, b);
        }
        if used.len() > 1 {
            t.closed = near(t.els[0].at(0.0), end(&t));
            if t.closed {
                shut(&mut t);
            }
            let like = e.like(Kind::LwPolyline, vec![0.0], vec![0]);
            out.push((t.entity(&like), used));
        }
    }
    if out.is_empty() {
        return Err(Fault::NotTouching);
    }
    Ok(out)
}

/// İki parça ucunu ortada buluşturur; yay varsa aradaki çizgiyi verir.
fn meet(a: &mut El, b: &mut El) -> Option<El> {
    let (p, q) = (a.at(1.0), b.at(0.0));
    if dist(p, q) < 1e-6 {
        return None;
    }
    if let (El::Seg(_, x), El::Seg(y, _)) = (&mut *a, &mut *b) {
        let m = lerp(p, q, 0.5);
        (*x, *y) = (m, m);
        return None;
    }
    match (a, b) {
        (El::Seg(_, x), _) => *x = q,
        (_, El::Seg(y, _)) => *y = p,
        _ => return Some(El::Seg(p, q)),
    }
    None
}
fn weld(mut a: Track, mut b: Track) -> Track {
    let n = a.els.len() - 1;
    let gap = meet(&mut a.els[n], &mut b.els[0]);
    if let Some(g) = gap {
        a.els.push(g);
        a.z.push(b.z[0]);
        if let Some(w) = a.w.last().map(|w| [w[1]; 2]) {
            a.w.push(w);
        }
    }
    a.els.append(&mut b.els);
    a.z.extend(&b.z[1..]);
    a.w.append(&mut b.w);
    a
}
fn shut(t: &mut Track) {
    let n = t.els.len() - 1;
    let (mut a, mut b) = (t.els[n], t.els[0]);
    let gap = meet(&mut a, &mut b);
    (t.els[n], t.els[0]) = (a, b);
    if let Some(g) = gap {
        t.els.push(g);
        t.z.push(t.z[0]);
        if let Some(w) = t.w.last().map(|w| [w[1]; 2]) {
            t.w.push(w);
        }
    }
}

/// Çoklu çizgiyi parçalarına, bloğu içeriğine ayırır.
pub fn explode(doc: &Document, e: &Entity) -> Result<Vec<Entity>, Fault> {
    if matches!(e.kind, Kind::Insert | Kind::Dimension) {
        return insert_content(doc, e);
    }
    if !matches!(e.kind, Kind::LwPolyline | Kind::Polyline) {
        return Err(Fault::Unsupported);
    }
    if e.kind == Kind::Polyline && e.i[0] & (16 | 64) != 0 {
        return Err(Fault::Unsupported);
    }
    let (e, t) = track(e)?;
    let (line, arc) = (e.like(Kind::Line, vec![], vec![]), e.like(Kind::Arc, vec![], vec![]));
    let one = |i: usize, el: &El| {
        let like = if let El::Seg(..) = el { &line } else { &arc };
        let w = t.w.get(i).copied().into_iter().collect();
        Track { els: vec![*el], closed: false, z: vec![t.z[i], t.z[i + 1]], w }.entity(like)
    };
    Ok(t.els.iter().enumerate().map(|(i, el)| one(i, el)).collect())
}

/// Ölçü, bloğunun yerleşimine çevrilir: içeriği dünya koordinatındadır.
pub fn dimension_as_insert(doc: &Document, e: &Entity) -> Option<Entity> {
    let name = e.s.first()?.clone()?;
    let b = doc.block(&name)?.base;
    let mut x = e.like(Kind::Insert, vec![b[0], b[1], 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0], vec![1, 1]);
    x.s = vec![Some(name)];
    Some(x)
}

fn insert_content(doc: &Document, e: &Entity) -> Result<Vec<Entity>, Fault> {
    let mut e = if e.kind == Kind::Dimension { dimension_as_insert(doc, e).ok_or(Fault::Unsupported)? } else { e.clone() };
    if !flatten(&mut e) || e.clip.is_some() {
        return Err(Fault::Unsupported);
    }
    let block = e.s.first().and_then(|s| doc.block(s.as_deref()?)).ok_or(Fault::Unsupported)?;
    let f = &e.f;
    // enine boyuna ayrı ölçekli blokta daire daire kalmaz
    if (f[3].abs() - f[4].abs()).abs() > 1e-9 * f[3].abs() {
        return Err(Fault::Unsupported);
    }
    let mut out = vec![];
    for c in 0..e.i[0].clamp(1, 50) {
        for r in 0..e.i[1].clamp(1, 50) {
            let t = Affine::translate(f[0], f[1]).then(&Affine::rotate(f[6])).then(&Affine::translate(c as f64 * f[7], r as f64 * f[8]));
            let t = t.then(&Affine::scaling(f[3], f[4])).then(&Affine::translate(-block.base[0], -block.base[1]));
            for q in block.entities.clone() {
                let r = doc.block_entities.get(q as usize);
                if r.is_paper() || r.is_hidden() {
                    continue;
                }
                let mut x = Entity::of(doc, &r);
                if x.kind == Kind::Dimension {
                    x = dimension_as_insert(doc, &x).ok_or(Fault::Unsupported)?;
                }
                if !transform(&mut x, &t) {
                    return Err(Fault::Unsupported);
                }
                // bloktan alınan görünüm yerleşiminkidir
                if x.layer.as_deref().is_none_or(|l| l == "0") {
                    x.layer = e.layer.clone();
                    if x.color == 256 {
                        (x.color, x.true_color) = (e.color, e.true_color);
                    }
                }
                if x.color == 0 {
                    (x.color, x.true_color) = (e.color, e.true_color);
                }
                x.tag = None;
                out.push(x);
            }
        }
    }
    Ok(out)
}

/// İki yer arasını çıkarır. Kapalı yolda birinciden ikinciye, çizim yönündeki parça gider.
pub fn split_between(e: &Entity, a: P2, b: P2) -> Result<Vec<Entity>, Fault> {
    if let Some((e, s)) = smooth(e) {
        return s.split(a, b, &e);
    }
    let (e, t) = track(e)?;
    let n = t.els.len() as f64;
    let (u, v) = (t.nearest(a).0, t.nearest(b).0);
    if (u - v).abs() < 1e-9 {
        return split(&e, a);
    }
    let parts = if t.closed {
        vec![t.part(v, u)]
    } else {
        let (u, v) = (u.min(v), u.max(v));
        vec![if u > 1e-9 { t.part(0.0, u) } else { None }, if v < n - 1e-9 { t.part(v, n) } else { None }]
    };
    let out: Vec<Entity> = parts.into_iter().flatten().map(|p| p.entity(&e)).collect();
    if out.is_empty() {
        return Err(Fault::NoIntersection);
    }
    Ok(out)
}

/// Verilen yerde ikiye böler; kapalı yol o noktada açılır.
pub fn split(e: &Entity, at: P2) -> Result<Vec<Entity>, Fault> {
    if let Some((e, s)) = smooth(e) {
        return s.split(at, at, &e);
    }
    let (e, t) = track(e)?;
    let (k, _) = t.nearest(at);
    let n = t.els.len() as f64;
    if t.closed {
        let mut o = if k <= 1e-9 || k >= n - 1e-9 { t.clone() } else { t.part(k, k).ok_or(Fault::Unsupported)? };
        o.closed = false;
        if t.els.len() == 1 {
            // daire açılınca yine dairedir
            return Err(Fault::Unsupported);
        }
        return Ok(vec![o.entity(&e)]);
    }
    if k <= 1e-9 || k >= n - 1e-9 {
        return Err(Fault::NoIntersection);
    }
    Ok([t.part(0.0, k), t.part(k, n)].into_iter().flatten().map(|p| p.entity(&e)).collect())
}

/// Nesnenin dikdörtgenle ilgisi: tamamen içinde mi, en azından değiyor mu?
pub fn touches(p: &[Prim], b: &Box4) -> bool {
    let within = |p: P2| p[0] >= b[0] && p[0] <= b[2] && p[1] >= b[1] && p[1] <= b[3];
    let c = [[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]]];
    let sides = [0, 1, 2, 3].map(|i| El::Seg(c[i], c[(i + 1) % 4]));
    let hits = |e: &El| {
        let on = |t: f64| (0.0..=1.0).contains(&t);
        within(e.at(0.0)) || sides.iter().any(|s| s.meets(e).iter().any(|(a, b)| on(*a) && on(*b)))
    };
    p.iter().any(|p| match p {
        Prim::Curve { el, .. } => hits(el),
        Prim::Node { p, .. } => within([p[0], p[1]]),
        Prim::Area(a) => crate::prims::inside(a, c[0]) || (0..a.len()).any(|i| hits(&El::Seg(a[i], a[(i + 1) % a.len()]))),
    })
}

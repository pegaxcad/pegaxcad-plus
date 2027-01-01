//! Yolu bölme ve iki yolu birleştirme. İstasyonlar ve kotlar korunur; kesilen daire ve parabol iki parçada da aynı eğridir.

use crate::alignment::{Alignment, Pi};
use crate::profile::Pvi;
use crate::road::{Design, Road};
use pegax_geom::math::{atan2, hypot};
use std::f64::consts::PI as HALF_TURN;

/// Uçların birleşmesi: yer (m), kot (m) ve doğrultu (radyan).
const PLACE: f64 = 0.01;
const LEVEL: f64 = 0.005;
const TURN: f64 = 1e-4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    /// kesim yeri yolun ucunda ya da dışında
    Outside,
    /// kesim yeri klotoidin ya da iki daireli kurbun içinde: başı ve sonu (istasyon)
    Spiral(f64, f64),
    /// yollar uç uca değil: aradaki uzaklık
    Apart(f64),
    /// doğrultuları farklı (derece)
    Bent(f64),
    /// kotları farklı
    Step(f64),
}

fn meet(a: [f64; 2], u: [f64; 2], b: [f64; 2], v: [f64; 2]) -> Option<[f64; 2]> {
    let d = u[0] * v[1] - u[1] * v[0];
    let t = ((b[0] - a[0]) * v[1] - (b[1] - a[1]) * v[0]) / d;
    (d.abs() > 1e-9).then(|| [a[0] + u[0] * t, a[1] + u[1] * t])
}

/// Kurplar ve düşey kurplar açıkça yazılmış some noktaları.
fn explicit(r: &Road, d: &Design) -> (Vec<Pi>, Vec<Pvi>) {
    let mut pis = r.pis.clone();
    for c in &d.alignment.curves {
        let p = &mut pis[c.at];
        (p.r, p.ls, p.ls2) = (Some(c.r), Some(c.ls), Some(c.ls2));
    }
    let shown = d.profile.pvis.iter().map(|p| Pvi { s: p.s + d.start, k: None, ..*p }).collect();
    (pis, shown)
}

/// `s` (kesintisiz istasyon) yerinde ikiye böler; ikinci yolun başı orada yazılan istasyondur.
pub fn split(r: &Road, d: &Design, s: f64) -> Result<[Road; 2], Fault> {
    let a: &Alignment = &d.alignment;
    let q = s - d.start;
    if !(q > 0.1 && q < a.length - 0.1) {
        return Err(Fault::Outside);
    }
    let (pis, pvis) = explicit(r, d);
    let here = a.at(q);
    let end = |p: [f64; 2]| Pi { x: p[0], y: p[1], ..Default::default() };
    let (mut one, mut two): (Vec<Pi>, Vec<Pi>);
    if let Some(c) = a.curves.iter().find(|c| q > c.ts + 1e-6 && q < c.st - 1e-6) {
        if q < c.sc - 1e-6 || q > c.cs + 1e-6 || c.compound() {
            return Err(Fault::Spiral(c.ts + d.start, c.st + d.start));
        }
        // iki yarının some noktası: kesim yerindeki teğetin giriş ve çıkış teğetleriyle kesişimi
        let (from, to) = (a.at(c.ts), a.at(c.st));
        let half = |p: [f64; 2], u: [f64; 2]| meet(p, u, here.p, here.u);
        let whole = pis[c.at];
        one = pis[..c.at].to_vec();
        if let Some(p) = half(from.p, from.u) {
            one.push(Pi { x: p[0], y: p[1], ls2: Some(0.0), ..whole });
        }
        one.push(end(here.p));
        two = vec![end(here.p)];
        if let Some(p) = half(to.p, to.u) {
            two.push(Pi { x: p[0], y: p[1], ls2: Some(c.ls2), ls: Some(0.0), ..whole });
        }
        two.extend_from_slice(&pis[c.at + 1..]);
    } else {
        // kesimden önceki kurpların some noktaları ilk yolundur; kurpsuz kırıkta yer, köşenin istasyonudur
        let before = |k: usize| match a.curves.iter().find(|c| c.at == k) {
            Some(c) => c.st <= q + 1e-6,
            None => k == 0 || (k < pis.len() - 1 && a.project([pis[k].x, pis[k].y]).0 <= q),
        };
        let n = (0..pis.len()).take_while(|k| before(*k)).count();
        one = pis[..n].to_vec();
        one.push(end(here.p));
        two = vec![end(here.p)];
        two.extend_from_slice(&pis[n..]);
    }
    let z = d.profile.z(q);
    let cut = Pvi { s, z, l: Some(0.0), ..Default::default() };
    let (mut low, mut high): (Vec<Pvi>, Vec<Pvi>) = (vec![], vec![]);
    for (i, p) in pvis.iter().enumerate() {
        let l = p.l.unwrap_or(0.0);
        let (from, to) = (p.s - l / 2.0, p.s + l / 2.0);
        if l > 0.0 && s > from && s < to {
            // parabol parçasının some noktası parçanın ortasında, o yandaki eğim üstündedir
            let g = [d.profile.grade(i - 1), d.profile.grade(i)];
            low.push(Pvi { s: (from + s) / 2.0, z: p.z - g[0] * (p.s - (from + s) / 2.0), l: Some(s - from), ..*p });
            high.push(Pvi { s: (s + to) / 2.0, z: p.z + g[1] * ((s + to) / 2.0 - p.s), l: Some(to - s), ..*p });
        } else if p.s < s {
            low.push(*p);
        } else {
            high.push(*p);
        }
    }
    low.push(cut);
    high.insert(0, cut);
    let part = |pis, pvis, start: f64, [lo, hi]: [f64; 2]| {
        let mut n = Road { pis, pvis, start, ..r.clone() };
        let touches = |a: f64, b: f64| a < hi - 1e-6 && b > lo + 1e-6;
        n.equations.retain(|e| e.at > lo && e.at < hi);
        n.lane_changes.retain(|c| touches(c.s0, c.s1));
        n.types.retain(|t| touches(t.s0, t.s1));
        n.limits.retain(|t| touches(t.s0, t.s1));
        n.fixed.retain(|p| p[0] >= lo && p[0] <= hi);
        n.depots.retain(|p| p.s >= lo && p.s <= hi);
        n.station = n.station.filter(|s| *s >= lo && *s <= hi);
        n
    };
    let far = d.start + a.length;
    let mut out = [part(one, low, r.start, [d.start, s]), part(two, high, s, [s, far])];
    // önceki eşitlikler ikinci yolun başındaki istasyona girer: yazılan km'ler aynı kalır
    if let Some(e) = d.equations.iter().rfind(|e| e.at <= q).filter(|e| !e.decreasing) {
        shifted(&mut out[1], e.ahead + (q - e.at) - s);
    }
    // bağ, bağlı ucun parçasında kalır
    out[0].links.retain(|l| !l.end);
    out[1].links.retain(|l| l.end);
    Ok(out)
}

/// İstasyonla verilen her şeyi kaydırır.
fn shifted(r: &mut Road, by: f64) {
    r.start += by;
    r.pvis.iter_mut().for_each(|p| p.s += by);
    r.equations.iter_mut().for_each(|e| e.at += by);
    r.lane_changes.iter_mut().for_each(|c| (c.s0, c.s1) = (c.s0 + by, c.s1 + by));
    r.types.iter_mut().for_each(|c| (c.s0, c.s1) = (c.s0 + by, c.s1 + by));
    r.limits.iter_mut().for_each(|c| (c.s0, c.s1) = (c.s0 + by, c.s1 + by));
    r.fixed.iter_mut().for_each(|p| p[0] += by);
    r.depots.iter_mut().for_each(|p| p.s += by);
    r.slope_rules.iter_mut().for_each(|c| c.km = c.km.map(|s| s.map(|s| s + by)));
    r.station = r.station.map(|s| s + by);
}

/// `b`, `a`'nın bittiği yerden sürer. İstasyonlar `a`'nınkilerin devamıdır; `b`'ninkiler farklıysa dönen değer kadar kayar ve
/// yazılan km'ler birleşme yerindeki istasyon eşitliğiyle korunur.
pub fn join([a, b]: [&Road; 2], [da, db]: [&Design; 2]) -> Result<(Road, f64), Fault> {
    let (end, start) = (da.alignment.at(da.alignment.length), db.alignment.at(0.0));
    let gap = hypot(end.p[0] - start.p[0], end.p[1] - start.p[1]);
    if gap > PLACE {
        return Err(Fault::Apart(gap));
    }
    let turn = (atan2(start.u[1], start.u[0]) - atan2(end.u[1], end.u[0]) + 3.0 * HALF_TURN).rem_euclid(2.0 * HALF_TURN) - HALF_TURN;
    if turn.abs() > TURN {
        return Err(Fault::Bent(turn.to_degrees()));
    }
    let step = db.profile.z(0.0) - da.profile.z(da.alignment.length);
    if step.abs() > LEVEL {
        return Err(Fault::Step(step));
    }
    let shift = da.start + da.alignment.length - db.start;
    let shift = if shift.abs() < 1e-6 { 0.0 } else { shift };
    let ((mut pis, mut pvis), (next, levels)) = (explicit(a, da), explicit(b, db));
    pis.pop();
    // birleşme yeri aynı dairenin içindeyse iki yarı tek kurp olur
    let (la, lb) = (da.alignment.curves.last(), db.alignment.curves.first());
    let halves = la.zip(lb).filter(|(p, q)| {
        !p.compound()
            && !q.compound()
            && p.dir == q.dir
            && (p.r - q.r).abs() < 1e-6 * p.r
            && p.ls2 == 0.0
            && q.ls == 0.0
            && (p.st - da.alignment.length).abs() < PLACE
            && q.ts.abs() < PLACE
    });
    let mut rest = &next[1..];
    if let Some((p, q)) = halves {
        let (from, to) = (da.alignment.at(p.ts), db.alignment.at(q.st));
        if let Some(m) = meet(from.p, from.u, to.p, to.u) {
            let last = pis.last_mut().expect("kurbun some noktası");
            (last.x, last.y, last.ls2) = (m[0], m[1], Some(q.ls2));
            rest = &next[2..];
        }
    }
    pis.extend_from_slice(rest);
    let mut levels: Vec<Pvi> = levels.into_iter().map(|p| Pvi { s: p.s + shift, ..p }).collect();
    let at = da.start + da.alignment.length;
    // ucun ötesindeki düşey some noktaları, uçtaki kotla yer değiştirir
    let g = [slope(da, da.alignment.length), slope(db, 0.0)];
    let (z, smooth) = (da.profile.z(da.alignment.length), (g[0] - g[1]).abs() < 1e-6);
    pvis.retain(|p| p.s < at - 1e-6);
    levels.retain(|p| p.s > at + 1e-6);
    let near = |p: Option<&Pvi>, side: f64| {
        p.filter(|p| (p.s + side * p.l.unwrap_or(0.0) / 2.0 - at).abs() < 1e-6 && p.l.unwrap_or(0.0) > 0.0).copied()
    };
    match (near(pvis.last(), 1.0), near(levels.first(), -1.0)) {
        // aynı parabolün iki yarısı
        (Some(p), Some(q)) if smooth && (rate(da, &p) - rate(db, &Pvi { s: q.s - shift, ..q })).abs() < 1e-9 => {
            let l = p.l.unwrap_or(0.0) + q.l.unwrap_or(0.0);
            let s = p.s - p.l.unwrap_or(0.0) / 2.0 + l / 2.0;
            let k = da.profile.pvis.iter().rposition(|q| (q.s + da.start - p.s).abs() < 1e-6).unwrap_or(1).max(1);
            let first = da.profile.grade(k - 1);
            let i = pvis.len() - 1;
            pvis[i] = Pvi { s, z: p.z + first * (s - p.s), l: Some(l), ..p };
            levels.remove(0);
        }
        _ if smooth && !pvis.is_empty() && !levels.is_empty() => {}
        _ => pvis.push(Pvi { s: at, z, l: Some(0.0), ..Default::default() }),
    }
    pvis.extend(levels);
    let mut out = Road { pis, pvis, ..a.clone() };
    let mut moved = b.clone();
    shifted(&mut moved, shift);
    let last =
        da.equations.last().map_or(at, |e| if e.decreasing { e.ahead - (at - da.start - e.at) } else { e.ahead + (at - da.start - e.at) });
    if (last - b.start).abs() > 1e-6 {
        out.equations.push(crate::station::Equation { at, ahead: b.start, decreasing: false });
    }
    out.equations.extend(moved.equations);
    out.lane_changes.extend(moved.lane_changes);
    out.types.extend(moved.types);
    out.limits.extend(moved.limits);
    out.fixed.extend(moved.fixed);
    out.depots.extend(moved.depots);
    out.links.retain(|l| !l.end);
    out.links.extend(b.links.iter().filter(|l| l.end).cloned());
    // bölünürken iki yarıda da kalan aralık bir kez
    fn once<T: PartialEq>(v: &mut Vec<T>) {
        let mut i = 0;
        while i < v.len() {
            if v[..i].contains(&v[i]) {
                v.remove(i);
            } else {
                i += 1;
            }
        }
    }
    once(&mut out.lane_changes);
    once(&mut out.types);
    once(&mut out.limits);
    Ok((out, shift))
}
/// `q`'daki (yolun başından) eğim, ondalık.
fn slope(d: &Design, q: f64) -> f64 {
    let (a, b) = ((q - 1e-3).max(0.0), (q + 1e-3).min(d.alignment.length));
    let (a, b) = if q <= 0.0 {
        (0.0, 1e-3)
    } else if q >= d.alignment.length {
        (q - 1e-3, q)
    } else {
        (a, b)
    };
    // uçtaki bir parabolde eğim, kısa kirişinkinden ayrılır; yarım boyda düzeltilir
    let mid = (a + b) / 2.0;
    let g = (d.profile.z(b) - d.profile.z(a)) / (b - a);
    let i = d.profile.pvis.iter().position(|p| (p.s - mid).abs() < p.l.unwrap_or(0.0) / 2.0);
    g + i.map_or(0.0, |i| rate_at(d, i) * (q - mid))
}
fn rate_at(d: &Design, i: usize) -> f64 {
    let l = d.profile.pvis[i].l.unwrap_or(0.0);
    if i == 0 || i + 1 >= d.profile.pvis.len() || l == 0.0 {
        return 0.0;
    }
    (d.profile.grade(i) - d.profile.grade(i - 1)) / l
}
fn rate(d: &Design, p: &Pvi) -> f64 {
    d.profile.pvis.iter().position(|q| (q.s + d.start - p.s).abs() < 1e-6).map_or(0.0, |i| rate_at(d, i))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn road() -> Road {
        let pi = |x: f64, y: f64, r: Option<f64>, ls: f64| Pi { x, y, r, ls: Some(ls), ..Default::default() };
        let pvi = |s: f64, z: f64, l: f64| Pvi { s, z, l: Some(l), ..Default::default() };
        Road {
            pis: vec![
                pi(0.0, 0.0, None, 0.0),
                pi(400.0, 0.0, Some(300.0), 60.0),
                pi(700.0, 350.0, None, 0.0),
                pi(1100.0, 380.0, None, 0.0),
            ],
            pvis: vec![pvi(1000.0, 100.0, 0.0), pvi(1400.0, 116.0, 200.0), pvi(2100.0, 90.0, 0.0)],
            start: 1000.0,
            ..Default::default()
        }
    }
    fn design(r: &Road) -> Design {
        Design::new(r, |a| vec![[0.0, 100.0], [a.length, 100.0]]).map_err(|e| format!("{e:?}")).unwrap()
    }
    /// Bölünen parçalar asıl yolla aynı yerde ve kottadır; birleşince asıl yol geri gelir.
    #[test]
    fn split_and_joined() {
        let r = road();
        let d = design(&r);
        // aliyman, düşey kurbun içi, dairenin içi
        for s in [1150.0, 1350.0, 1400.0, d.start + (d.alignment.curves[0].sc + d.alignment.curves[0].cs) / 2.0, 1800.0] {
            let [a, b] = split(&r, &d, s).unwrap();
            assert_eq!((a.start, b.start), (1000.0, s));
            let (da, db) = (design(&a), design(&b));
            assert!((da.alignment.length + db.alignment.length - d.alignment.length).abs() < 1e-6, "{s}");
            for i in 0..=200 {
                let q = d.alignment.length * i as f64 / 200.0;
                let (e, t) = if q <= s - 1000.0 { (&da, q) } else { (&db, q - (s - 1000.0)) };
                let (p, w) = (e.alignment.at(t).p, d.alignment.at(q).p);
                assert!(hypot(p[0] - w[0], p[1] - w[1]) < 1e-5, "{s} {q} {p:?} {w:?}");
                assert!((e.profile.z(t) - d.profile.z(q)).abs() < 1e-6, "{s} {q}");
            }
            let (j, shift) = join([&a, &b], [&da, &db]).unwrap();
            let dj = design(&j);
            assert_eq!(shift, 0.0);
            assert_eq!((j.pis.len(), j.start), if s == 1150.0 || s == 1350.0 || s == 1800.0 { (j.pis.len(), 1000.0) } else { (4, 1000.0) });
            for i in 0..=200 {
                let q = d.alignment.length * i as f64 / 200.0;
                let (p, w) = (dj.alignment.at(q).p, d.alignment.at(q).p);
                assert!(hypot(p[0] - w[0], p[1] - w[1]) < 1e-5 && (dj.profile.z(q) - d.profile.z(q)).abs() < 1e-6, "{s} {q}");
            }
        }
        let c = &d.alignment.curves[0];
        assert!(matches!(split(&r, &d, 1000.0 + c.ts + 10.0), Err(Fault::Spiral(..))));
        assert_eq!(split(&r, &d, 1000.0), Err(Fault::Outside));
    }
    /// Eşitlikten sonra bölünen yolun yazılan km'leri değişmez; birleşince eşitlik geri gelir.
    #[test]
    fn written_stations_stay() {
        let r = Road { equations: vec![crate::station::Equation { at: 1100.0, ahead: 5000.0, decreasing: false }], ..road() };
        let d = design(&r);
        let [a, b] = split(&r, &d, 1150.0).unwrap();
        assert_eq!((a.equations.len(), b.equations.len(), b.start), (1, 0, 5050.0));
        let (j, shift) = join([&a, &b], [&design(&a), &design(&b)]).unwrap();
        assert_eq!((shift, &j.equations), (-3900.0, &r.equations));
    }
    #[test]
    fn roads_that_do_not_meet() {
        let r = road();
        let d = design(&r);
        assert!(matches!(join([&r, &r], [&d, &d]), Err(Fault::Apart(_))));
        let [a, mut b] = split(&r, &d, 1150.0).unwrap();
        b.pvis[0].z += 0.5;
        assert!(matches!(join([&a, &b], [&design(&a), &design(&b)]), Err(Fault::Step(_))));
        // başka km'den başlayan yol, sürdürdüğü yolun km'sine kayar
        let [a, mut b] = split(&r, &d, 1150.0).unwrap();
        b.start = 0.0;
        b.pvis.iter_mut().for_each(|p| p.s -= 1150.0);
        let (j, shift) = join([&a, &b], [&design(&a), &design(&b)]).unwrap();
        assert_eq!((j.equations.len(), j.equations[0].ahead), (1, 0.0));
        assert!((shift - 1150.0).abs() < 1e-6 && (j.pvis.last().unwrap().s - 2100.0).abs() < 1e-6);
    }
}

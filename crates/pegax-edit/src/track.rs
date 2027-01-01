//! Çizgi, yay, daire ve çoklu çizginin ortak hali: art arda parçalar. Budama, uzatma, öteleme ve yuvarlatma bunun üstünde çalışır.

use crate::prims::{dist, Arc, El, P2, P3};
use pegax_geom::math::{atan2, tan, to_degrees, to_radians};
use pegax_model::{Entity, Kind};
use std::f64::consts::TAU;

#[derive(Clone, Debug, Default)]
pub struct Track {
    pub els: Vec<El>,
    pub closed: bool,
    /// köşe kotları: parça sayısından bir fazla
    pub z: Vec<f64>,
    /// parçaların başındaki ve sonundaki genişlik; boşsa hepsi nesneninkidir
    pub w: Vec<P2>,
}

fn bulge_of(e: &El) -> f64 {
    match e {
        El::Seg(..) => 0.0,
        El::Arc(a) => tan(a.sweep / 4.0),
    }
}

/// Bir kabarıklıkla yazılamayacak kadar açık yay.
fn halved(e: &El) -> bool {
    matches!(e, El::Arc(a) if a.sweep.abs() > TAU * 0.75)
}

impl Track {
    /// Dünya koordinatındaki ([`crate::transform::flatten`]) nesneden; bu türde değilse `None`.
    pub fn of(e: &Entity) -> Option<Track> {
        let f = &e.f;
        let bulged = |v: &[[f64; 4]], closed: bool| {
            let n = v.len();
            let (mut els, mut z, mut w) = (vec![], vec![v.first()?[2]], vec![]);
            for i in 0..if closed { n } else { n - 1 } {
                let (a, b) = (v[i], v[(i + 1) % n]);
                let (p, q) = ([a[0], a[1]], [b[0], b[1]]);
                if p == q {
                    continue;
                }
                els.push(if a[3].abs() > 1e-9 { El::Arc(Arc::bulge(p, q, a[3])) } else { El::Seg(p, q) });
                z.push(b[2]);
                if let Some(l) = &e.widths {
                    w.push([l.get(2 * i).copied().unwrap_or(0.0), l.get(2 * i + 1).copied().unwrap_or(0.0)]);
                }
            }
            (!els.is_empty()).then_some(Track { els, closed, z, w })
        };
        match e.kind {
            Kind::Line => bulged(&[[f[0], f[1], f[2], 0.0], [f[3], f[4], f[5], 0.0]], false),
            Kind::LwPolyline => {
                let z = e.z.unwrap_or(f[0]);
                bulged(&f[1..].as_chunks::<3>().0.iter().map(|v| [v[0], v[1], z, v[2]]).collect::<Vec<_>>(), e.i[0] & 1 != 0)
            }
            Kind::Polyline if e.i[0] & (16 | 64) == 0 => {
                let v: Vec<_> = f
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(&e.i[3..])
                    .filter(|(_, b)| **b & 16 == 0)
                    .map(|(v, _)| [v[0], v[1], v[2], v[3]])
                    .collect();
                bulged(&v, e.i[0] & 1 != 0)
            }
            Kind::Circle => {
                let a = Arc { c: [f[0], f[1]], r: f[3], start: 0.0, sweep: TAU };
                Some(Track { els: vec![El::Arc(a)], closed: true, z: vec![f[2]; 2], w: vec![] })
            }
            Kind::Arc => {
                let s = (f[5] - f[4]).rem_euclid(360.0);
                let a = Arc { c: [f[0], f[1]], r: f[3], start: to_radians(f[4]), sweep: to_radians(if s == 0.0 { 360.0 } else { s }) };
                Some(Track { els: vec![El::Arc(a)], closed: false, z: vec![f[2]; 2], w: vec![] })
            }
            _ => None,
        }
    }

    /// `like`'ın görünümünde nesne; olabildiğince onun türünde.
    pub fn entity(&self, like: &Entity) -> Entity {
        let flat = self.z.iter().all(|z| *z == self.z[0]);
        if let ([El::Seg(a, b)], false, Kind::Line) = (&self.els[..], self.closed, like.kind) {
            return like.like(Kind::Line, vec![a[0], a[1], self.z[0], b[0], b[1], self.z[1]], vec![]);
        }
        if let ([El::Arc(a)], Kind::Arc | Kind::Circle) = (&self.els[..], like.kind) {
            if a.full() {
                return like.like(Kind::Circle, vec![a.c[0], a.c[1], self.z[0], a.r], vec![]);
            }
            let (s, t) = if a.sweep < 0.0 { (a.start + a.sweep, a.start) } else { (a.start, a.start + a.sweep) };
            let (s, t) = (to_degrees(s).rem_euclid(360.0), to_degrees(t).rem_euclid(360.0));
            return like.like(Kind::Arc, vec![a.c[0], a.c[1], self.z[0], a.r, s, t], vec![]);
        }
        let v = self.vertices();
        let mut e = if flat && !(like.kind == Kind::Polyline && like.i[0] & 8 != 0) {
            let mut f = vec![self.z[0]];
            v.iter().for_each(|(p, k)| f.extend([p[0], p[1], *k]));
            like.like(Kind::LwPolyline, f, vec![self.closed as i32 | plinegen(like)])
        } else {
            polyline3(like, &v.iter().map(|v| v.0).collect::<Vec<_>>(), self.closed)
        };
        if e.kind == Kind::LwPolyline {
            e.width = like.width;
            if !self.w.is_empty() {
                let mut w = vec![];
                for (el, [a, b]) in self.els.iter().zip(&self.w) {
                    if halved(el) {
                        w.extend([*a, (a + b) / 2.0, (a + b) / 2.0, *b]);
                    } else {
                        w.extend([*a, *b]);
                    }
                }
                w.resize(2 * v.len(), 0.0);
                (e.width, e.widths) = (0.0, Some(w));
            }
        }
        e
    }
    /// Köşeler ve her köşeden çıkan parçanın kabarıklığı. Tek parçalı tam çember iki yarım olur.
    fn vertices(&self) -> Vec<(P3, f64)> {
        let mut v = vec![];
        for (i, e) in self.els.iter().enumerate() {
            let p = e.at(0.0);
            match e {
                El::Arc(a) if halved(e) => {
                    let m = e.at(0.5);
                    let k = tan(a.sweep / 8.0);
                    v.extend([([p[0], p[1], self.z[i]], k), ([m[0], m[1], (self.z[i] + self.z[i + 1]) / 2.0], k)]);
                }
                e => v.push(([p[0], p[1], self.z[i]], bulge_of(e))),
            }
        }
        if !self.closed {
            let p = self.els[self.els.len() - 1].at(1.0);
            v.push(([p[0], p[1], self.z[self.els.len()]], 0.0));
        }
        v
    }

    pub fn length(&self) -> f64 {
        self.els.iter().map(El::length).sum()
    }
    /// Kapalı eğrinin işaretli alanı (sola dönüşte artı); açıkta uçlar birleştirilmiş sayılır.
    pub fn area(&self) -> f64 {
        let o = self.els[0].at(0.0);
        let mut s = 0.0;
        let mut add = |p: P2, q: P2| s += (p[0] - o[0]) * (q[1] - o[1]) - (q[0] - o[0]) * (p[1] - o[1]);
        let mut segments = 0.0;
        for e in &self.els {
            if let El::Arc(a) = e {
                // kiriş ile yay arası
                segments += a.r * a.r * (a.sweep - pegax_geom::math::sin(a.sweep));
            }
            add(e.at(0.0), e.at(1.0));
        }
        add(self.els[self.els.len() - 1].at(1.0), o);
        (s + segments) / 2.0
    }
    /// En yakın yer: parça sırası + parçadaki yer, ve uzaklığı.
    pub fn nearest(&self, p: P2) -> (f64, f64) {
        let each = self.els.iter().enumerate().map(|(i, e)| {
            let t = e.nearest(p);
            (i as f64 + t, dist(p, e.at(t)))
        });
        each.min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0.0, f64::INFINITY))
    }
    pub fn z_at(&self, t: f64) -> f64 {
        let i = (t as usize).min(self.els.len() - 1);
        let u = t - i as f64;
        self.z[i] + (self.z[i + 1] - self.z[i]) * u
    }
    /// `t0`–`t1` arası; kapalı yolda `t1 < t0` başlangıçtan geçer. Boşsa `None`.
    pub fn part(&self, t0: f64, t1: f64) -> Option<Track> {
        let n = self.els.len() as f64;
        if let ([El::Arc(a)], true) = (&self.els[..], self.closed) {
            let sweep = if t1 > t0 { t1 - t0 } else { t1 - t0 + 1.0 };
            let el = El::Arc(Arc { start: a.start + a.sweep * t0, sweep: a.sweep * sweep, ..*a });
            return Some(Track { els: vec![el], closed: false, z: self.z.clone(), w: self.w.clone() });
        }
        let ranges = if t1 > t0 { vec![(t0, t1)] } else { vec![(t0, n), (0.0, t1)] };
        let mut out = Track { els: vec![], closed: false, z: vec![self.z_at(t0)], w: vec![] };
        for (a, b) in ranges {
            for i in a as usize..(b.ceil() as usize).min(self.els.len()) {
                let (u, v) = ((a - i as f64).max(0.0), (b - i as f64).min(1.0));
                let e = if (u, v) == (0.0, 1.0) { self.els[i] } else { self.els[i].part(u, v) };
                if v > u && e.length() > 1e-9 {
                    out.els.push(e);
                    if let Some([a, b]) = self.w.get(i) {
                        out.w.push([a + (b - a) * u, a + (b - a) * v]);
                    }
                    out.z.push(self.z_at(i as f64 + v.min(1.0 - f64::EPSILON)).min(f64::MAX));
                    if v == 1.0 {
                        *out.z.last_mut().expect("az önce eklendi") = self.z[i + 1];
                    }
                }
            }
        }
        (!out.els.is_empty()).then_some(out)
    }

    pub fn reversed(&self) -> Track {
        let turn = |e: &El| match e {
            El::Seg(a, b) => El::Seg(*b, *a),
            El::Arc(a) => El::Arc(Arc { start: a.start + a.sweep, sweep: -a.sweep, ..*a }),
        };
        Track {
            els: self.els.iter().rev().map(turn).collect(),
            closed: self.closed,
            z: self.z.iter().rev().copied().collect(),
            w: self.w.iter().rev().map(|w| [w[1], w[0]]).collect(),
        }
    }

    /// `d` kadar yana (sola artı) paralel. Kaybolan parçalar atılır, komşular kesiştirilir.
    pub fn offset(&self, d: f64) -> Option<Track> {
        let mut els: Vec<(El, usize)> = vec![];
        for (i, e) in self.els.iter().enumerate() {
            match e {
                El::Seg(a, b) => {
                    let l = dist(*a, *b);
                    let n = [-(b[1] - a[1]) / l * d, (b[0] - a[0]) / l * d];
                    els.push((El::Seg([a[0] + n[0], a[1] + n[1]], [b[0] + n[0], b[1] + n[1]]), i));
                }
                El::Arc(a) => {
                    let r = a.r - d * a.sweep.signum();
                    if r > 1e-9 * a.r {
                        els.push((El::Arc(Arc { r, ..*a }), i));
                    }
                }
            }
        }
        // ters dönen parça kısa kalmıştır: çıkarılır ve komşuları yeniden kesiştirilir
        for _ in 0..=self.els.len() {
            if els.is_empty() {
                return None;
            }
            let (joined, lost) = join(&els, self.closed && els.len() > 1);
            let Some(k) = lost else {
                let mut z: Vec<f64> = joined.iter().map(|(_, i)| self.z[*i]).collect();
                z.push(if self.closed { z[0] } else { self.z[joined[joined.len() - 1].1 + 1] });
                let w = joined.iter().filter_map(|(_, i)| self.w.get(*i).copied()).collect();
                let out = Track { els: joined.into_iter().map(|e| e.0).collect(), closed: self.closed, z, w };
                // kapalı şekil ters döndüyse öteleme sığmamıştır
                let mid = |e: &El| self.nearest(e.at(0.5)).1 >= d.abs() * (1.0 - 1e-6);
                let fits = !self.closed || out.area() * self.area() > 0.0 && out.els.iter().all(mid);
                return fits.then_some(out);
            };
            els.remove(k);
        }
        None
    }
}

fn plinegen(e: &Entity) -> i32 {
    if matches!(e.kind, Kind::LwPolyline | Kind::Polyline) {
        e.i[0] & 128
    } else {
        0
    }
}

pub fn polyline3(like: &Entity, p: &[P3], closed: bool) -> Entity {
    let f = p.iter().flat_map(|p| [p[0], p[1], p[2], 0.0]).collect();
    let i = [8 | closed as i32, 0, 0].into_iter().chain(p.iter().map(|_| 32)).collect();
    like.like(Kind::Polyline, f, i)
}

/// Ardışık parçaları uçlarından birleştirir. Yönü ters dönen parçanın sırası ikinci değerdir.
fn join(els: &[(El, usize)], closed: bool) -> (Vec<(El, usize)>, Option<usize>) {
    let n = els.len();
    let mut cuts = vec![(0.0, 1.0); n];
    let mut extra: Vec<Option<El>> = vec![None; n];
    for i in 0..if closed { n } else { n - 1 } {
        let j = (i + 1) % n;
        let (a, b) = (&els[i].0, &els[j].0);
        let (p, q) = (a.at(1.0), b.at(0.0));
        if dist(p, q) < 1e-9 * (1.0 + a.length()) {
            continue;
        }
        // yayın yeri uçtan geriye ya da ileriye olabilir
        let near = |e: &El, t: f64, end: f64| match e {
            El::Seg(..) => t,
            El::Arc(k) => {
                let turn = TAU / k.sweep.abs();
                [t - turn, t, t + turn].into_iter().min_by(|x, y| (x - end).abs().total_cmp(&(y - end).abs())).expect("üç aday")
            }
        };
        let hits = a.meets(b).into_iter().map(|(s, t)| (near(a, s, 1.0), near(b, t, 0.0)));
        let best = hits.min_by(|x, y| dist(a.at(x.0), p).total_cmp(&dist(a.at(y.0), p)));
        match best {
            Some((s, t)) => {
                cuts[i].1 = s;
                cuts[j].0 = t;
            }
            None => extra[i] = Some(El::Seg(p, q)),
        }
    }
    if let Some(k) = cuts.iter().position(|c| c.1 <= c.0) {
        return (vec![], Some(k));
    }
    let mut out = vec![];
    for (i, ((e, k), (a, b))) in els.iter().zip(cuts).enumerate() {
        out.push((if (a, b) == (0.0, 1.0) { *e } else { e.part(a, b) }, *k));
        if let Some(x) = extra[i] {
            out.push((x, *k));
        }
    }
    (out, None)
}

/// İki doğrultunun köşesine `r` yarıçaplı yay: (birinci teğet noktası, ikinci, yay). `a` ve `b` kalan yanların uzak uçları.
pub fn corner(a: P2, x: P2, b: P2, r: f64) -> Option<(P2, P2, Arc)> {
    let (la, lb) = (dist(a, x), dist(b, x));
    let (u, v) = ([(a[0] - x[0]) / la, (a[1] - x[1]) / la], [(b[0] - x[0]) / lb, (b[1] - x[1]) / lb]);
    let cross = u[0] * v[1] - u[1] * v[0];
    let half = atan2(cross.abs(), u[0] * v[0] + u[1] * v[1]) / 2.0;
    if cross.abs() < 1e-12 {
        return None;
    }
    let t = r / tan(half);
    let (p, q) = ([x[0] + u[0] * t, x[1] + u[1] * t], [x[0] + v[0] * t, x[1] + v[1] * t]);
    let n = if cross > 0.0 { [-u[1], u[0]] } else { [u[1], -u[0]] };
    let c = [p[0] + n[0] * r, p[1] + n[1] * r];
    let start = atan2(p[1] - c[1], p[0] - c[0]);
    let sweep = (std::f64::consts::PI - 2.0 * half) * -cross.signum();
    (t <= la * (1.0 + 1e-12) && t <= lb * (1.0 + 1e-12)).then_some((p, q, Arc { c, r, start, sweep }))
}

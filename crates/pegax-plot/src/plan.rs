//! Ölçekli plan paftaları.

use crate::font::Font;
use crate::pdf::{turn, Label, Page, Pdf, P};
use crate::sheet::{self, Settings, Split, Words};
use crate::text;
use pegax_geom::math::{atan2, hypot};
use pegax_model::drawing::{BOLD, ITALIC, STRIKE, UNDERLINE};
use pegax_model::Drawing;

/// Yazı tipinin kalını ve eğiği yoktur: kalın harfin çevresi çizilir (em payı), italik eğilir. Ekranda da böyledir.
const WEIGHT: f64 = 0.04;
const SLANT: f64 = 0.2;

/// Çizim ve katmanlarının görünürlüğü (katman sırasıyla; eksikse görünür).
pub struct Layered<'a> {
    pub drawing: &'a Drawing,
    pub visible: &'a [bool],
    /// basılmayacak katmanlar
    pub skip: Vec<bool>,
}
impl Layered<'_> {
    fn shows(&self, layer: u32) -> bool {
        self.visible.get(layer as usize).copied().unwrap_or(true) && !self.skip.get(layer as usize).copied().unwrap_or(false)
    }
}

/// Bir paftanın gösterdiği alan.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub name: String,
    pub center: [f64; 2],
    /// kâğıdın sağının yöneldiği doğrultu, derece (doğudan saat yönünün tersine)
    pub rot: f64,
    /// harita penceresi, mm
    pub window: [f64; 2],
    pub scale: f64,
}
impl Sheet {
    /// Kâğıt mm'si (pencerenin ortasından) → dünya.
    fn world(&self, p: P) -> P {
        let (s, c) = turn(self.rot);
        let k = self.scale / 1000.0;
        [self.center[0] + (p[0] * c - p[1] * s) * k, self.center[1] + (p[0] * s + p[1] * c) * k]
    }
    pub fn corners(&self) -> [P; 4] {
        let [w, h] = self.window.map(|v| v / 2.0);
        [[-w, -h], [w, -h], [w, h], [-w, h]].map(|p| self.world(p))
    }
}

/// Haritanın çerçevesiyle paftanınki arasında koordinat yazılarına kalan yer, mm.
pub(crate) const BAND: f64 = 7.0;
/// Bir seferde en çok bu kadar pafta.
pub const MAX_SHEETS: usize = 500;

fn free(s: &Settings) -> [f64; 2] {
    let [x0, y0, x1, y1] = sheet::room(s);
    [x1 - x0 - 2.0 * BAND, y1 - y0 - 2.0 * BAND]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// çizilecek görünür nesne yok
    Empty,
    /// [`MAX_SHEETS`]'ten çok pafta gerekiyor
    TooMany,
    /// kot farkı düşey ölçekle kâğıda sığmıyor
    Height,
    /// yol boyunca bölmek için yol yok
    NoRoad,
    /// ölçek ya da kalınlık geçersiz
    Invalid,
}

/// Görünen parçaların kutusu, dünya.
pub fn bounds(parts: &[Layered]) -> Option<[f64; 4]> {
    let font = Font::new();
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    let mut add = |x: f64, y: f64| b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    for l in parts {
        let o = l.drawing.origin;
        for k in l.drawing.buckets.iter().filter(|k| l.shows(k.layer)) {
            for c in &k.chunks {
                add(o[0] + c.bbox[0] as f64, o[1] + c.bbox[1] as f64);
                add(o[0] + c.bbox[2] as f64, o[1] + c.bbox[3] as f64);
            }
        }
        for f in l.drawing.fills.iter().filter(|f| l.shows(f.layer)) {
            f.tris.iter().for_each(|t| (0..3).for_each(|i| add(o[0] + t[2 * i] as f64, o[1] + t[2 * i + 1] as f64)));
        }
        let texts = l.drawing.texts.iter().filter(|t| l.shows(t.layer));
        texts.flat_map(|t| text::boxes(t, &font)).flatten().for_each(|p| add(p[0], p[1]));
        let p = &l.drawing.points;
        p.xy.iter().zip(&p.layer).filter(|(_, k)| l.shows(**k)).for_each(|(p, _)| add(p[0], p[1]));
    }
    (b[0] <= b[2]).then_some(b)
}

/// Çizimin tek paftaya sığdığı en büyük alışılmış ölçek.
pub fn fitting(s: &Settings, b: [f64; 4]) -> f64 {
    let [w, h] = free(s);
    let need = ((b[2] - b[0]) / w).max((b[3] - b[1]) / h) * 1000.0;
    let mut ten = 10.0;
    loop {
        for k in [1.0, 2.0, 2.5, 5.0] {
            if k * ten >= need || ten >= 1e6 {
                return k * ten;
            }
        }
        ten *= 10.0;
    }
}

/// Paftalar. `axis`: [`Split::Strip`] için yolun ekseni.
pub fn sheets(s: &Settings, parts: &[Layered], axis: &[P]) -> Result<Vec<Sheet>, Fault> {
    if !s.valid() {
        return Err(Fault::Invalid);
    }
    let b = bounds(parts).ok_or(Fault::Empty)?;
    let [w, h] = free(s);
    let k = s.scale / 1000.0;
    let make = |name: String, center, rot, window| Sheet { name, center, rot, window, scale: s.scale };
    match s.split {
        Split::One => Ok(vec![make("1".into(), s.center.unwrap_or([(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]), 0.0, [w, h])]),
        Split::Grid => {
            // 10 cm'lik karelere tam bölünen pencere
            let window = [w, h].map(|v| (v / 100.0).floor() * 100.0).map(|v| if v > 0.0 { v } else { 50.0 });
            let [dx, dy] = window.map(|v| v * k);
            let (x0, y1) = ((b[0] / (100.0 * k)).floor() * 100.0 * k, (b[3] / (100.0 * k)).ceil() * 100.0 * k);
            let [nx, ny] = [(b[2] - x0) / dx, (y1 - b[1]) / dy].map(|n| n.ceil().max(1.0));
            if nx * ny > 1e6 {
                return Err(Fault::TooMany);
            }
            let (nx, ny) = (nx as usize, ny as usize);
            let used = occupied(parts, [x0, y1], [dx, dy], [nx, ny]);
            let cells: Vec<usize> = (0..nx * ny).filter(|i| used[*i]).collect();
            if cells.len() > MAX_SHEETS {
                return Err(Fault::TooMany);
            }
            let sheet = |(n, i): (usize, &usize)| {
                let (c, r) = ((i % nx) as f64, (i / nx) as f64);
                make((n + 1).to_string(), [x0 + (c + 0.5) * dx, y1 - (r + 0.5) * dy], 0.0, window)
            };
            Ok(cells.iter().enumerate().map(sheet).collect())
        }
        Split::Strip => {
            if axis.len() < 2 {
                return Err(Fault::NoRoad);
            }
            let (long, tall) = (w * k * 0.9, h * k * 0.6);
            let mut out = vec![];
            let mut i = 0;
            let mut from = axis[0];
            while i + 1 < axis.len() {
                // boyu ve sapması paftaya sığan en uzun parça
                let mut last = (i, from);
                let mut ends = None;
                for (j, q) in axis.iter().enumerate().skip(i + 1) {
                    if fits(from, &axis[i + 1..=j], long, tall) {
                        last = (j, *q);
                        continue;
                    }
                    // sığmayan parçanın içinde kesilir
                    let a = last.1;
                    let (mut lo, mut hi) = (0.0, 1.0);
                    let at = |t: f64| [a[0] + (q[0] - a[0]) * t, a[1] + (q[1] - a[1]) * t];
                    let mut run = axis[i + 1..j].to_vec();
                    for _ in 0..40 {
                        let t = (lo + hi) / 2.0;
                        run.push(at(t));
                        *(if fits(from, &run, long, tall) { &mut lo } else { &mut hi }) = t;
                        run.pop();
                    }
                    ends = Some(at(lo));
                    break;
                }
                let to = ends.unwrap_or(last.1);
                let rot = atan2(to[1] - from[1], to[0] - from[0]).to_degrees();
                out.push(make((out.len() + 1).to_string(), [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0], rot, [w, h]));
                if out.len() > MAX_SHEETS || (to == from) {
                    return Err(Fault::TooMany);
                }
                (i, from) = (last.0, to);
            }
            Ok(out)
        }
    }
}

/// `from`'dan başlayan parça, uçları arasındaki doğrultuda `long` × `tall` kutuya sığıyor mu (ortası kutunun ortasında).
fn fits(from: P, run: &[P], long: f64, tall: f64) -> bool {
    let to = run[run.len() - 1];
    let l = hypot(to[0] - from[0], to[1] - from[1]);
    if l == 0.0 {
        return true;
    }
    let u = [(to[0] - from[0]) / l, (to[1] - from[1]) / l];
    l <= long
        && run.iter().all(|p| {
            let d = [p[0] - from[0], p[1] - from[1]];
            let (along, aside) = (d[0] * u[0] + d[1] * u[1], d[1] * u[0] - d[0] * u[1]);
            (along - l / 2.0).abs() <= long / 2.0 + 1e-9 * long && aside.abs() <= tall / 2.0
        })
}

/// Hangi kareden çizgi, dolgu, yazı ya da nokta geçiyor.
fn occupied(parts: &[Layered], [x0, y1]: P, [dx, dy]: P, [nx, ny]: [usize; 2]) -> Vec<bool> {
    let mut used = vec![false; nx * ny];
    let cell = |x: f64, y: f64| {
        let c = |v: f64, n: usize| (v.floor().max(0.0) as usize).min(n - 1);
        [c((x - x0) / dx, nx), c((y1 - y) / dy, ny)]
    };
    let segment = |used: &mut Vec<bool>, a: P, b: P| {
        let (p, q) = (cell(a[0], a[1]), cell(b[0], b[1]));
        if p == q {
            used[p[1] * nx + p[0]] = true;
            return;
        }
        for r in p[1].min(q[1])..=p[1].max(q[1]) {
            for c in p[0].min(q[0])..=p[0].max(q[0]) {
                let (x, y) = (x0 + c as f64 * dx, y1 - (r + 1) as f64 * dy);
                if clip([x, y, x + dx, y + dy], a, b).is_some() {
                    used[r * nx + c] = true;
                }
            }
        }
    };
    // dışbükey alan: içinde kalan kareler de sayılır (ayıran doğru aranır)
    let convex = |used: &mut Vec<bool>, q: &[P]| {
        let r = |i: usize| q.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |b, p| (b.0.min(p[i]), b.1.max(p[i])));
        let ((ax, bx), (ay, by)) = (r(0), r(1));
        let (p, s) = (cell(ax, by), cell(bx, ay));
        for r in p[1]..=s[1] {
            for c in p[0]..=s[0] {
                let (x, y) = (x0 + c as f64 * dx, y1 - (r + 1) as f64 * dy);
                let corners = [[x, y], [x + dx, y], [x + dx, y + dy], [x, y + dy]];
                let apart = (0..q.len()).any(|i| {
                    let (a, b) = (q[i], q[(i + 1) % q.len()]);
                    let side = |p: &P| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
                    let own = q.iter().map(side).fold(0.0, |m: f64, v| if v.abs() > m.abs() { v } else { m });
                    own != 0.0 && corners.iter().all(|p| side(p) * own < 0.0)
                });
                if !apart {
                    used[r * nx + c] = true;
                }
            }
        }
    };
    let font = Font::new();
    for l in parts {
        let o = l.drawing.origin;
        let w = |x: f32, y: f32| [o[0] + x as f64, o[1] + y as f64];
        for k in l.drawing.buckets.iter().filter(|k| l.shows(k.layer)) {
            k.segs.iter().for_each(|s| segment(&mut used, w(s[0], s[1]), w(s[2], s[3])));
        }
        for f in l.drawing.fills.iter().filter(|f| l.shows(f.layer)) {
            for t in &f.tris {
                convex(&mut used, &[w(t[0], t[1]), w(t[2], t[3]), w(t[4], t[5])]);
            }
        }
        let texts = l.drawing.texts.iter().filter(|t| l.shows(t.layer) && !t.text.trim().is_empty());
        texts.flat_map(|t| text::boxes(t, &font)).for_each(|q| convex(&mut used, &q));
        let p = &l.drawing.points;
        p.xy.iter().zip(&p.layer).filter(|(_, k)| l.shows(**k)).for_each(|(p, _)| segment(&mut used, *p, *p));
    }
    used
}

/// Doğru parçasının kutu içindeki bölümü (Liang–Barsky).
pub(crate) fn clip([x0, y0, x1, y1]: [f64; 4], a: P, b: P) -> Option<[P; 2]> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let (mut s, mut e) = (0f64, 1f64);
    for (p, q) in [(-d[0], a[0] - x0), (d[0], x1 - a[0]), (-d[1], a[1] - y0), (d[1], y1 - a[1])] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else if p < 0.0 {
            s = s.max(q / p);
        } else {
            e = e.min(q / p);
        }
    }
    if s > e {
        return None;
    }
    let at = |t: f64| [a[0] + d[0] * t, a[1] + d[1] * t];
    Some([if s == 0.0 { a } else { at(s) }, if e == 1.0 { b } else { at(e) }])
}

/// Rengin opaklığı, yüzde; alfası yazılmamış renk tamdır.
fn opacity(argb: i32) -> u8 {
    match argb as u32 >> 24 {
        0 => 100,
        a => (a as f64 / 2.55).round().max(1.0) as u8,
    }
}

pub(crate) struct Place {
    pub(crate) center: P,
    sin: f64,
    cos: f64,
    /// metreden mm'ye
    k: f64,
    /// pencerenin kâğıttaki ortası
    mid: P,
    pub(crate) window: [f64; 4],
}
impl Place {
    fn new(s: &Sheet, st: &Settings) -> Place {
        let [x0, y0, x1, y1] = sheet::room(st);
        Place::centered(s, [(x0 + x1) / 2.0, (y0 + y1) / 2.0])
    }
    /// Penceresinin ortası kâğıtta `mid`.
    pub(crate) fn centered(s: &Sheet, mid: P) -> Place {
        let [w, h] = s.window.map(|v| v / 2.0);
        let (sin, cos) = turn(s.rot);
        Place { center: s.center, sin, cos, k: 1000.0 / s.scale, mid, window: [mid[0] - w, mid[1] - h, mid[0] + w, mid[1] + h] }
    }
    pub(crate) fn at(&self, x: f64, y: f64) -> P {
        let d = [x - self.center[0], y - self.center[1]];
        [self.mid[0] + (d[0] * self.cos + d[1] * self.sin) * self.k, self.mid[1] + (d[1] * self.cos - d[0] * self.sin) * self.k]
    }
    fn sees(&self, p: P, pad: f64) -> bool {
        let [x0, y0, x1, y1] = self.window;
        p[0] >= x0 - pad && p[0] <= x1 + pad && p[1] >= y0 - pad && p[1] <= y1 + pad
    }
}

/// Paftanın harita penceresini kaplayan arka plan haritası.
#[derive(Clone, Debug, Default)]
pub struct Backdrop {
    pub jpeg: Vec<u8>,
    /// kaynağın istediği anma
    pub credit: String,
}

/// Bütün paftalar; gerekiyorsa önünde pafta bölümü. `maps`: paftaların sırasında, boş olabilir.
pub fn draw(pdf: &mut Pdf, s: &Settings, w: &Words, parts: &[Layered], list: &[Sheet], maps: Vec<Backdrop>) {
    if s.key && list.len() > 1 {
        key(pdf, s, w, parts, list);
    }
    let n = list.len();
    let maps: Vec<_> = maps.into_iter().map(|m| pdf.image(m.jpeg).map(|i| (i, m.credit))).collect();
    for (i, sh) in list.iter().enumerate() {
        pdf.page(s.size(), |p| {
            map(p, s, w, parts, sh, maps.get(i).and_then(Option::as_ref));
            sheet::frame(p, s, w, "", &sheet::scale_text(s.scale), &format!("{} / {n}", i + 1));
        });
    }
}

fn map(p: &mut Page, s: &Settings, w: &Words, parts: &[Layered], sh: &Sheet, back: Option<&(usize, String)>) {
    let v = Place::new(sh, s);
    if let Some((i, credit)) = back {
        p.image(*i, v.window);
        p.ink(0);
        p.text([v.window[0] + 1.5, v.window[1] + 1.5], credit, Label::new(1.5));
    }
    p.clipped(v.window, |p| parts.iter().for_each(|l| content(p, &v, s, w, l)));
    if s.grid {
        coordinates(p, &v, s.scale);
    }
    p.pen(0, 0.35);
    p.rect(v.window, false);
    let [_, _, x1, y1] = v.window;
    sheet::north(p, [x1 - 9.0, y1 - 14.0], -sh.rot, &w.north);
    sheet::scale_bar(p, [x1 - 18.0, y1 - 3.0], s.scale, w);
}

pub(crate) fn content(p: &mut Page, v: &Place, s: &Settings, words: &Words, l: &Layered) {
    let (d, o) = (l.drawing, l.drawing.origin);
    let name = |layer: u32| d.layers.get(layer as usize).map_or("0", |l| &l.name[..]);
    let w = |x: f32, y: f32| v.at(o[0] + x as f64, o[1] + y as f64);
    for f in d.fills.iter().filter(|f| l.shows(f.layer)) {
        let near = |t: &[P; 3]| {
            let r = |i: usize| t.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |b, q| (b.0.min(q[i]), b.1.max(q[i])));
            let ((x0, x1), (y0, y1)) = (r(0), r(1));
            x1 >= v.window[0] && x0 <= v.window[2] && y1 >= v.window[1] && y0 <= v.window[3]
        };
        p.on_layer(name(f.layer), |p| {
            p.ink(s.pen(name(f.layer), f.color).0);
            p.fade(opacity(f.color));
            p.triangles(f.tris.iter().map(|t| [w(t[0], t[1]), w(t[2], t[3]), w(t[4], t[5])]).filter(near));
        });
    }
    let mut run: Vec<P> = vec![];
    for b in d.buckets.iter().filter(|b| l.shows(b.layer)) {
        p.on_layer(name(b.layer), |p| {
            p.fade(opacity(b.color));
            let (ink, own) = s.pen(name(b.layer), b.color);
            p.pen(ink, own.unwrap_or(if b.lineweight > 0 { b.lineweight as f64 / 100.0 } else { s.line_width }));
            for c in &b.chunks {
                let [x0, y0, x1, y1] = c.bbox;
                let q = [w(x0, y0), w(x1, y0), w(x1, y1), w(x0, y1)];
                let out = |i: usize, k: usize| q.iter().all(|q| if k == 0 { q[i] < v.window[i] } else { q[i] > v.window[i + 2] });
                if out(0, 0) || out(0, 1) || out(1, 0) || out(1, 1) {
                    continue;
                }
                for g in &b.segs[c.start as usize..(c.start + c.count) as usize] {
                    let Some([a, b]) = clip(v.window, w(g[0], g[1]), w(g[2], g[3])) else { continue };
                    if run.last() != Some(&a) || run.len() > 1000 {
                        p.line(&run);
                        run.clear();
                        run.push(a);
                    }
                    run.push(b);
                }
            }
            p.line(&run);
            run.clear();
        });
    }
    for t in d.texts.iter().filter(|t| l.shows(t.layer)) {
        let at = v.at(t.x, t.y);
        // yazının ulaşabileceği en uzak yer
        let reach = t.text.len() as f64 * t.height.max(t.fit_width).max(t.wrap_width) * 2.0 * t.width_factor.max(1.0) * v.k;
        if !v.sees(at, reach) || t.height * v.k < 0.05 {
            continue;
        }
        let (lines, sx) = text::layout(t, p.font());
        let (a, b) = turn(t.rot_deg);
        let (sin, cos) = (a * v.cos - b * v.sin, b * v.cos + a * v.sin);
        let lean = turn(t.oblique_deg);
        let lean = lean.0 / lean.1;
        p.begin_layer(name(t.layer));
        for q in lines {
            let (x, y) = (q.x * v.k, q.y * v.k);
            let base = if q.color != 0 { q.color } else { t.color };
            let em = q.em * v.k;
            for (part, along, style, own) in text::pieces(t, &q, p.font()) {
                let color = if own != 0 { own } else { base };
                p.fade(opacity(color));
                let color = s.pen(name(t.layer), color).0;
                p.ink(color);
                let lean = lean + if style & ITALIC != 0 { SLANT } else { 0.0 };
                let m = [cos * sx, sin * sx, cos * lean - sin, sin * lean + cos];
                let to = |x: f64, y: f64| [at[0] + x * cos - y * sin, at[1] + x * sin + y * cos];
                let x = x + along * em * sx;
                if style & BOLD != 0 {
                    p.pen(color, em * WEIGHT);
                    p.bold(to(x, y), m, em, part);
                } else {
                    p.glyphs(to(x, y), m, em, part);
                }
                for (_, h) in [(UNDERLINE, -0.12), (STRIKE, 0.25)].iter().filter(|k| style & k.0 != 0) {
                    p.pen(color, em * 0.05);
                    p.line(&[to(x, y + h * em), to(x + p.font().width(part) * em * sx, y + h * em)]);
                }
            }
        }
        p.end_layer();
    }
    p.fade(100);
    let q = &d.points;
    for i in (0..q.xy.len()).filter(|i| l.shows(q.layer[*i])) {
        let at = v.at(q.xy[i][0], q.xy[i][1]);
        if !v.sees(at, 20.0) {
            continue;
        }
        let color = s.pen(name(q.layer[i]), d.layers.get(q.layer[i] as usize).map_or(0, |l| l.color)).0;
        p.begin_layer(name(q.layer[i]));
        p.pen(color, 0.13);
        p.line(&[[at[0] - 0.8, at[1]], [at[0] + 0.8, at[1]]]);
        p.line(&[[at[0], at[1] - 0.8], [at[0], at[1] + 0.8]]);
        if s.point_labels {
            p.ink(color);
            if let Some(n) = &q.name[i] {
                p.text([at[0] + 1.2, at[1] + 0.4], n, Label::new(1.5));
            }
            if q.z[i].is_finite() {
                p.text([at[0] + 1.2, at[1] - 0.4], &words.num(q.z[i] as f64, 2), Label::new(1.5).at(0.0, 1.0));
            }
        }
        p.end_layer();
    }
}

/// Kâğıtta 10 cm'lik koordinat kareleri: içeride artı işaretleri, kenarda değerler.
pub(crate) fn coordinates(p: &mut Page, v: &Place, scale: f64) {
    let step = 100.0 * scale / 1000.0;
    let [x0, y0, x1, y1] = v.window;
    let half = [(x1 - x0) / 2.0, (y1 - y0) / 2.0];
    let r = hypot(half[0], half[1]) / v.k;
    let ticks = |c: f64| ((c - r) / step).ceil() as i64..=((c + r) / step).floor() as i64;
    let digits = if step.fract() == 0.0 { 0 } else { 2 };
    p.pen(0, 0.1);
    for i in ticks(v.center[0]) {
        for j in ticks(v.center[1]) {
            let (x, y) = (i as f64 * step, j as f64 * step);
            let arm = 2.5 / v.k;
            for (a, b) in [([x - arm, y], [x + arm, y]), ([x, y - arm], [x, y + arm])] {
                if let Some(l) = clip(v.window, v.at(a[0], a[1]), v.at(b[0], b[1])) {
                    p.line(&l);
                }
            }
        }
    }
    p.ink(0);
    // dönük paftada iki eksenin yazıları aynı kenarda buluşabilir
    let mut placed: Vec<P> = vec![];
    for axis in 0..2 {
        for i in ticks(v.center[axis]) {
            let g = i as f64 * step;
            let end = |s: f64| if axis == 0 { v.at(g, v.center[1] + s * r) } else { v.at(v.center[0] + s * r, g) };
            let Some(l) = clip(v.window, end(-1.0), end(1.0)) else { continue };
            let text = format!("{g:.digits$}");
            // kenarın üstünde ona koşut giden çizgi o kenara değil, uçlarındaki kenarlara çıkar
            let along = |k: usize| (l[0][k] - l[1][k]).abs() < 1e-6;
            for q in l {
                // çıktığı kenara dik kısa çizgi; yazı kenar boyunca
                let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
                let (d, turn) = if near(q[1], y0) && !along(1) {
                    ([0.0, -1.0], 0.0)
                } else if near(q[1], y1) && !along(1) {
                    ([0.0, 1.0], 0.0)
                } else if near(q[0], x0) {
                    ([-1.0, 0.0], 90.0)
                } else {
                    ([1.0, 0.0], 90.0)
                };
                p.line(&[q, [q[0] + 2.0 * d[0], q[1] + 2.0 * d[1]]]);
                let half = p.text_width(&text, 1.7) / 2.0;
                let at = [q[0] + 3.6 * d[0], q[1] + 3.6 * d[1]];
                // köşede yazı çerçeveye taşmasın
                let at =
                    [at[0].clamp(x0 - 4.0 + if turn == 0.0 { half } else { 0.0 }, x1 + 4.0 - if turn == 0.0 { half } else { 0.0 }), at[1]];
                if placed.iter().all(|o| hypot(o[0] - at[0], o[1] - at[1]) > 2.0 * half + 1.0) {
                    p.text(at, &text, Label::new(1.7).at(0.5, 0.5).turn(turn));
                    placed.push(at);
                }
            }
        }
    }
}

/// Pafta bölümü: çizimin tamamı ve paftaların yerleri.
fn key(pdf: &mut Pdf, s: &Settings, w: &Words, parts: &[Layered], list: &[Sheet]) {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for q in list.iter().flat_map(Sheet::corners) {
        b = [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])];
    }
    let s = &Settings { scale: fitting(s, b), point_labels: false, line_width: 0.05, ..s.clone() };
    let whole =
        Sheet { name: String::new(), center: [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0], rot: 0.0, window: free(s), scale: s.scale };
    pdf.page(s.size(), |p| {
        map(p, s, w, parts, &whole, None);
        let v = Place::new(&whole, s);
        for sh in list {
            let c = sh.corners().map(|q| v.at(q[0], q[1]));
            p.pen(0xc00000, 0.35);
            p.line(&[c[0], c[1], c[2], c[3], c[0]]);
            p.ink(0xc00000);
            let tall = hypot(c[3][0] - c[0][0], c[3][1] - c[0][1]);
            p.text(v.at(sh.center[0], sh.center[1]), &sh.name, Label::new((tall * 0.3).clamp(1.5, 8.0)).at(0.5, 0.5));
        }
        sheet::frame(p, s, w, &w.key, &sheet::scale_text(s.scale), "");
    });
}

//! Boy kesit ve en kesit paftaları.

use crate::pdf::{Label, Page, Pdf, P};
use crate::plan::clip;
use crate::plan::Fault;
use crate::sheet::{self, scale_text, Settings, Words};
use pegax_geom::math::{cos, sin};

/// Yatay kurp: istasyonları ve değerleri. `dir`: +1 sola.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    pub ts: f64,
    pub sc: f64,
    pub cs: f64,
    pub st: f64,
    pub r: f64,
    /// ikinci daire; tek daireli kurpta `r` ile aynı
    pub r2: f64,
    pub ls: f64,
    pub ls2: f64,
    pub dir: f64,
}

/// Boy kesit; istasyonlar kesintisiz.
#[derive(Default)]
pub struct Profile {
    /// istasyon, kot; yüzey dışı NaN
    pub ground: Vec<[f64; 2]>,
    /// proje ya da karşılaştırılan yüzey; yoksa boş
    pub design: Vec<[f64; 2]>,
    /// çizelgeye yazılacak istasyonlar, sıralı
    pub stations: Vec<f64>,
    /// düşey some noktaları: istasyon, kot, kurp boyu
    pub pvis: Vec<[f64; 3]>,
    pub bends: Vec<Bend>,
    /// altyapı: borular, bacaların adları, kesişen hatlar (istasyon, alt ve üst kot). `design` akar kotudur, fark satırı derinlik olur
    pub pipes: Vec<Tube>,
    pub names: Vec<(f64, String)>,
    pub crossings: Vec<[f64; 3]>,
}
/// Boy kesitte boru; kotlar içten, akardır.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tube {
    pub ends: [f64; 2],
    pub inverts: [f64; 2],
    pub d: f64,
    pub wall: f64,
    /// aşağıya doğru eğim
    pub slope: f64,
}

/// En kesit: eksenden uzaklık (sol eksi), kot.
#[derive(Clone, Debug, Default)]
pub struct Cross {
    pub name: String,
    pub ground: Vec<[f64; 2]>,
    pub design: Vec<[f64; 2]>,
    /// sıyrılmış zemin; yoksa boş, NaN ile bölünür
    pub stripped: Vec<[f64; 2]>,
    /// kazı, dolgu, sıyırma alanı, m²
    pub areas: [f64; 3],
    /// yazılan istasyon; eşitlik yerinde iki tane. Yoksa `name` kullanılır
    pub stations: Vec<f64>,
    /// eksendeki proje kotu (kırmızı çizgi)
    pub axis: Option<f64>,
    /// eksendeki boru: akar kotu, iç ve dış çap
    pub pipe: Option<[f64; 3]>,
    /// şablonun öteki değişkenleri
    pub extra: Vec<(&'static str, f64)>,
}

const GROUND: u32 = 0x2e7d32;
const DESIGN: u32 = 0xc62828;
const STRIPPED: u32 = 0x8d6e63;
const GRID: u32 = 0xc8c8c8;

/// Kırık çizginin `x`'teki değeri; dışında NaN.
pub fn value(l: &[[f64; 2]], x: f64) -> f64 {
    let i = l.partition_point(|p| p[0] <= x);
    match (i.checked_sub(1).map(|j| l[j]), l.get(i)) {
        (Some(p), _) if p[0] == x => p[1],
        (Some(p), Some(q)) => p[1] + (q[1] - p[1]) * (x - p[0]) / (q[0] - p[0]),
        _ => f64::NAN,
    }
}

/// NaN'da bölünen çizgiyi kutunun içinde çizer.
fn curve(p: &mut Page, window: [f64; 4], l: &[[f64; 2]], at: impl Fn(f64, f64) -> P) {
    let mut run: Vec<P> = vec![];
    for w in l.windows(2) {
        let seg = if (w[0][1] + w[1][1]).is_nan() { None } else { clip(window, at(w[0][0], w[0][1]), at(w[1][0], w[1][1])) };
        match seg {
            Some([a, b]) => {
                if run.last() != Some(&a) {
                    p.line(&run);
                    run = vec![a];
                }
                run.push(b);
            }
            None => {
                p.line(&run);
                run.clear();
            }
        }
    }
    p.line(&run);
}

/// `[a, b]` aralığındaki en küçük ve en büyük kot.
fn range(lines: [&[[f64; 2]]; 2], a: f64, b: f64) -> Option<[f64; 2]> {
    let ends = lines.iter().flat_map(|l| [value(l, a), value(l, b)]);
    let inside = lines.iter().flat_map(|l| l.iter().filter(|p| p[0] > a && p[0] < b).map(|p| p[1]));
    let r = ends.chain(inside).filter(|z| !z.is_nan()).fold([f64::INFINITY, f64::NEG_INFINITY], |r, z| [r[0].min(z), r[1].max(z)]);
    (r[0] <= r[1]).then_some(r)
}

/// Başlık sütunu ve sağ boşluk, mm.
pub const HEAD: f64 = 30.0;
const TAIL: f64 = 6.0;
/// Çizimin üstünde düşey kurp yazılarına kalan yer.
const TOP: f64 = 14.0;

/// Paftaların istasyon aralıkları ve alt kotları: kâğıdın boyuna ya da kot farkına sığmayan yerde yeni pafta başlar.
pub fn pages(s: &Settings, d: &Profile) -> Result<Vec<[f64; 3]>, Fault> {
    let [x0, y0, x1, y1] = sheet::room(s);
    let height = y1 - y0 - TOP - rows(d).iter().sum::<f64>();
    let long = ((x1 - x0 - HEAD - TAIL) / 10.0).floor() * 10.0 * s.profile_scale / 1000.0;
    // alt kot 10 mm'nin katı; altta en az 5 mm kalır
    let step = s.profile_height / 100.0;
    let tall = (height - 15.0) * s.profile_height / 1000.0;
    let ends = |l: &[[f64; 2]]| Some((l.first()?[0], l.last()?[0]));
    let Some((start, end)) = ends(&d.ground).into_iter().chain(ends(&d.design)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) else {
        return Err(Fault::Empty);
    };
    let lines = [&d.ground[..], &d.design[..]];
    let mut out: Vec<[f64; 3]> = vec![];
    let mut a = start;
    while a < end - 1e-6 {
        if out.len() == crate::plan::MAX_SHEETS {
            return Err(Fault::TooMany);
        }
        let mut b = (a + long).min(end);
        let fits = |b: f64| range(lines, a, b).is_none_or(|r| r[1] - r[0] <= tall);
        if !fits(b) {
            let (mut lo, mut hi) = (a, b);
            for _ in 0..40 {
                let m = (lo + hi) / 2.0;
                *(if fits(m) { &mut lo } else { &mut hi }) = m;
            }
            // kâğıdın onda biri bile dolmuyorsa düşey ölçek uygun değildir
            if lo - a < (long / 10.0).min(end - a) - 1e-6 {
                return Err(Fault::Height);
            }
            b = lo;
        }
        let low = range(lines, a, b).map_or(0.0, |r| r[0]);
        out.push([a, b, ((low - step / 2.0) / step).floor() * step]);
        a = b;
    }
    if out.is_empty() {
        return Err(Fault::Empty);
    }
    Ok(out)
}

/// Çizelge satırlarının yükseklikleri, yukarıdan aşağıya: eğim, proje kotu, zemin kotu, fark, istasyon, kurplar.
fn rows(d: &Profile) -> [f64; 6] {
    let on = |b: bool, h: f64| if b { h } else { 0.0 };
    let design = !d.design.is_empty();
    [on(d.pvis.len() > 1 || !d.pipes.is_empty(), 9.0), on(design, 13.0), 13.0, on(design, 12.0), 17.0, on(!d.bends.is_empty(), 12.0)]
}

/// Boy kesit paftaları. `shown`: istasyonun yazılışı.
pub fn profile(pdf: &mut Pdf, s: &Settings, w: &Words, d: &Profile, shown: &dyn Fn(f64) -> String) -> Result<(), Fault> {
    let list = pages(s, d)?;
    let n = list.len();
    let scales = format!("{} {} · {} {}", w.horizontal, scale_text(s.profile_scale), w.vertical, scale_text(s.profile_height));
    for (i, [a, b, low]) in list.iter().copied().enumerate() {
        pdf.page(s.size(), |p| {
            strip(p, sheet::room(s), s, w, d, shown, [a, b, low]);
            sheet::frame(p, s, w, &w.profile, &scales, &format!("{} / {n}", i + 1));
        });
    }
    Ok(())
}

/// `[a, b]` istasyonlarının boy kesiti verilen pencerede; kot farkı sığmıyorsa düşey ölçek küçülür. Kullanılan düşey ölçek.
pub fn window(p: &mut Page, room: [f64; 4], s: &Settings, w: &Words, d: &Profile, shown: &dyn Fn(f64) -> String, [a, b]: [f64; 2]) -> f64 {
    let height = room[3] - room[1] - TOP - rows(d).iter().sum::<f64>() - 15.0;
    let Some([low, high]) = range([&d.ground[..], &d.design[..]], a, b) else { return s.profile_height };
    let need = (high - low) * 1000.0 / height.max(1.0);
    let round = [20.0, 50.0, 100.0, 200.0, 250.0, 500.0, 1000.0, 2000.0, 5000.0].into_iter().find(|k| *k >= need).unwrap_or(need.max(1.0));
    let s = Settings { profile_height: if need <= s.profile_height { s.profile_height } else { round }, ..s.clone() };
    let step = s.profile_height / 100.0;
    strip(p, room, &s, w, d, shown, [a, b, ((low - step / 2.0) / step).floor() * step]);
    s.profile_height
}

fn strip(
    p: &mut Page,
    [fx0, fy0, fx1, fy1]: [f64; 4],
    s: &Settings,
    w: &Words,
    d: &Profile,
    shown: &dyn Fn(f64) -> String,
    [a, b, low]: [f64; 3],
) {
    let rows = rows(d);
    let (x0, y0, y1) = (fx0 + HEAD, fy0 + rows.iter().sum::<f64>(), fy1 - TOP);
    let (kx, ky) = (1000.0 / s.profile_scale, 1000.0 / s.profile_height);
    let at = |q: f64, z: f64| [x0 + (q - a) * kx, y0 + (z - low) * ky];
    let x1 = at(b, 0.0)[0];
    let black = |c: u32| s.ink_of(c);
    // 10 mm'lik kareler ve kot yazıları
    p.pen(GRID, 0.08);
    let up = ((y1 - y0) / 10.0).floor() as usize;
    for i in 0..=up {
        let y = y0 + 10.0 * i as f64;
        p.line(&[[x0, y], [x1, y]]);
    }
    let grid = 10.0 / kx;
    for i in (a / grid).ceil() as i64..=(b / grid).floor() as i64 {
        let x = at(i as f64 * grid, 0.0)[0];
        p.line(&[[x, y0], [x, y0 + 10.0 * up as f64]]);
    }
    p.ink(0);
    let digits = if s.profile_height < 100.0 { 2 } else { 1 };
    for i in 0..=up {
        let y = y0 + 10.0 * i as f64;
        p.text([x0 - 2.0, y], &w.num(low + 10.0 * i as f64 / ky, digits), Label::new(1.8).at(1.0, 0.5));
    }
    p.pen(0, 0.25);
    p.line(&[[x0, y0], [x0, y1]]);

    // sütunlar: yazılar birbirine binmesin
    let mut columns: Vec<f64> = vec![];
    for q in [a].into_iter().chain(d.stations.iter().copied().filter(|q| *q > a && *q < b)).chain([b]) {
        while columns.len() > 1 && q == b && at(q, 0.0)[0] - at(columns[columns.len() - 1], 0.0)[0] < 3.4 {
            columns.pop();
        }
        if columns.last().is_none_or(|c| at(q, 0.0)[0] - at(*c, 0.0)[0] >= 3.4) {
            columns.push(q);
        }
    }
    let read = |q: f64| (value(&d.ground, q), value(&d.design, q));
    p.pen(GRID, 0.1);
    for q in &columns {
        let (g, z) = read(*q);
        if let Some(top) = [g, z].into_iter().filter(|v| !v.is_nan()).reduce(f64::max) {
            p.line(&[at(*q, low), at(*q, top)]);
        }
    }
    let window = [x0, y0, x1, fy1];
    p.pen(black(GROUND), 0.3);
    curve(p, window, &d.ground, at);
    p.pen(black(DESIGN), 0.45);
    curve(p, window, &d.design, at);
    tubes(p, s, d, [a, b], window, &at);

    // düşey kurplar
    for i in 1..d.pvis.len().saturating_sub(1) {
        let [q, z, l] = d.pvis[i];
        if q < a || q > b {
            continue;
        }
        let g = |i: usize| (d.pvis[i + 1][1] - d.pvis[i][1]) / (d.pvis[i + 1][0] - d.pvis[i][0]);
        let turn = (g(i) - g(i - 1)).abs();
        let c = at(q, z);
        p.pen(black(DESIGN), 0.13);
        p.line(&[[c[0], c[1].min(y1)], [c[0], y1 + 1.0]]);
        p.ink(0);
        let mut text = vec![format!("{}  {}", shown(q), w.num(z, 2))];
        if l > 0.0 && turn > 1e-12 {
            text.push(format!("L={}  R={}  e={}", w.num(l, 2), w.num(l / turn, 0), w.num(l * turn / 8.0, 2)));
        }
        for (k, t) in text.iter().enumerate() {
            // kenardaki yazı çerçevede kalır
            let half = p.text_width(t, 1.7) / 2.0;
            p.text([c[0].clamp(x0 + half, (fx1 - 2.0 - half).max(x0 + half)), y1 + 8.0 - 3.4 * k as f64], t, Label::new(1.7).at(0.5, 0.0));
        }
    }

    // çizelge
    let mut y = y0;
    let names = [&w.grade, &w.design, &w.ground, &w.difference, &w.station, &w.curves];
    for (k, h) in rows.into_iter().enumerate().filter(|r| r.1 > 0.0) {
        let (top, bottom) = (y, y - h);
        y = bottom;
        p.pen(0, 0.2);
        p.rect([fx0, bottom, x1, top], false);
        p.line(&[[x0, bottom], [x0, top]]);
        p.ink(0);
        p.fit([fx0 + 2.0, (top + bottom) / 2.0], names[k], Label::new(2.2).at(0.0, 0.5), HEAD - 4.0);
        match k {
            0 if !d.pipes.is_empty() => labels(p, w, d, [a, b], [bottom, top], &at),
            0 => grades(p, w, d, [a, b], [bottom, top], &at),
            5 => bends(p, w, d, [a, b], [bottom, top], &at),
            _ => {
                for q in &columns {
                    let (g, z) = read(*q);
                    let text = match k {
                        1 => w.num(z, 2),
                        2 => w.num(g, 2),
                        3 if !d.pipes.is_empty() => w.num(g - z, 2),
                        3 if z - g >= 0.0 => format!("+{}", w.num(z - g, 2)),
                        3 => w.num(z - g, 2),
                        _ => shown(*q),
                    };
                    let x = at(*q, 0.0)[0];
                    p.pen(0, 0.1);
                    p.line(&[[x, top], [x, top - 0.8]]);
                    if !text.contains("NaN") {
                        // ilk ve son sütunun yazısı çizgiye binmez
                        let x = x.min(x1 - 1.4).max(x0 + 1.4);
                        p.text([x, (top + bottom) / 2.0 - 0.4], &text, Label::new(1.6).at(0.5, 0.5).turn(90.0));
                    }
                }
            }
        }
    }
}

/// Boruların dış tepesi, bacalar ve adları, kesişen hatlar.
fn tubes(p: &mut Page, s: &Settings, d: &Profile, [a, b]: [f64; 2], window: [f64; 4], at: &impl Fn(f64, f64) -> P) {
    let color = s.ink_of(DESIGN);
    p.pen(color, 0.3);
    for t in &d.pipes {
        let up = t.d + t.wall;
        curve(p, window, &[[t.ends[0], t.inverts[0] + up], [t.ends[1], t.inverts[1] + up]], at);
    }
    p.ink(0);
    for (q, name) in d.names.iter().filter(|n| n.0 >= a - 1e-6 && n.0 <= b + 1e-6) {
        let low = d.pipes.iter().flat_map(|t| [0, 1].map(|k| (t.ends[k], t.inverts[k]))).filter(|e| (e.0 - q).abs() < 1e-6);
        let low = low.map(|e| e.1).fold(f64::INFINITY, f64::min);
        let top = at(*q, value(&d.ground, *q));
        p.pen(0, 0.2);
        for side in [-0.6, 0.6] {
            curve(p, window, &[[0.0, 0.0], [1.0, 1.0]], |k, _| [top[0] + side, if k == 0.0 { top[1] } else { at(*q, low)[1] }]);
        }
        p.text([top[0], (top[1] + 1.5).min(window[3] - 3.0)], name, Label::new(2.0).at(0.5, 0.0));
    }
    p.pen(0, 0.25);
    for [q, bottom, top] in d.crossings.iter().filter(|c| c[0] >= a && c[0] <= b) {
        let (x, y0, y1) = (at(*q, 0.0)[0], at(0.0, *bottom)[1], at(0.0, *top)[1]);
        let r = ((y1 - y0) / 2.0).max(0.5);
        let ring: Vec<P> =
            (0..=24).map(|i| i as f64 * std::f64::consts::PI / 12.0).map(|t| [x + 0.5 * cos(t), (y0 + y1) / 2.0 + r * sin(t)]).collect();
        p.line(&ring);
    }
}
/// Boruların çapı, boyu ve eğimi.
fn labels(p: &mut Page, w: &Words, d: &Profile, [a, b]: [f64; 2], [y0, y1]: [f64; 2], at: &impl Fn(f64, f64) -> P) {
    for t in &d.pipes {
        let (x0, x1) = (at(t.ends[0].max(a), 0.0)[0], at(t.ends[1].min(b), 0.0)[0]);
        if x1 <= x0 {
            continue;
        }
        p.pen(0, 0.13);
        p.line(&[[x1, y0], [x1, y1]]);
        let room = x1 - x0 - 2.0;
        if room > 3.0 {
            let mid = (x0 + x1) / 2.0;
            p.fit(
                [mid, y1 - 1.5],
                &format!("Ø{}  L={}", w.num(t.d * 1000.0, 0), w.num(t.ends[1] - t.ends[0], 2)),
                Label::new(1.8).at(0.5, 1.0),
                room,
            );
            p.fit([mid, y0 + 1.5], &format!("J=‰{}", w.num(t.slope * 1000.0, 2)), Label::new(1.8).at(0.5, 0.0), room);
        }
    }
}

fn grades(p: &mut Page, w: &Words, d: &Profile, [a, b]: [f64; 2], [y0, y1]: [f64; 2], at: &impl Fn(f64, f64) -> P) {
    for v in d.pvis.windows(2) {
        let (from, to) = (v[0][0].max(a), v[1][0].min(b));
        if to <= from {
            continue;
        }
        let g = (v[1][1] - v[0][1]) / (v[1][0] - v[0][0]) * 100.0;
        let (x0, x1) = (at(from, 0.0)[0], at(to, 0.0)[0]);
        let (l, r) = if g > 0.0 {
            (y0 + 1.0, y1 - 1.0)
        } else if g < 0.0 {
            (y1 - 1.0, y0 + 1.0)
        } else {
            ((y0 + y1) / 2.0, (y0 + y1) / 2.0)
        };
        p.pen(0, 0.13);
        p.line(&[[x0, l], [x1, r]]);
        p.line(&[[x1, y0], [x1, y1]]);
        let room = (x1 - x0) / 2.0 - 2.0;
        if room > 3.0 {
            // eğim çizginin boş köşesine, boy ötekine
            let (hi, lo) = if g > 0.0 { (0.0, 1.0) } else { (1.0, 0.0) };
            let side = |s: f64| if s == 0.0 { x0 + 1.0 } else { x1 - 1.0 };
            p.fit([side(hi), y1 - 1.0], &format!("%{}", w.num(g, 2)), Label::new(1.8).at(hi, 1.0), room);
            p.fit([side(lo), y0 + 1.0], &format!("{} m", w.num(v[1][0] - v[0][0], 2)), Label::new(1.8).at(lo, 0.0), room);
        }
    }
}

fn bends(p: &mut Page, w: &Words, d: &Profile, [a, b]: [f64; 2], [y0, y1]: [f64; 2], at: &impl Fn(f64, f64) -> P) {
    let mid = (y0 + y1) / 2.0;
    let window = [at(a, 0.0)[0], y0, at(b, 0.0)[0], y1];
    // sağ kurp yukarı, sol kurp aşağı
    let mut line = vec![[a.min(d.bends[0].ts), mid]];
    for c in &d.bends {
        let y = mid - c.dir * 3.0;
        line.extend([[c.ts, mid], [c.sc, y], [c.cs, y], [c.st, mid]]);
    }
    line.push([b.max(d.bends[d.bends.len() - 1].st), mid]);
    p.pen(0, 0.25);
    curve(p, window, &line, |s, y| [at(s, 0.0)[0], y]);
    for c in &d.bends {
        let (x0, x1) = (at(c.ts.max(a), 0.0)[0], at(c.st.min(b), 0.0)[0]);
        if x1 - x0 < 4.0 {
            continue;
        }
        let r = if c.r2 == c.r { w.num(c.r, 0) } else { format!("{}/{}", w.num(c.r, 0), w.num(c.r2, 0)) };
        let ls = if c.ls + c.ls2 == 0.0 {
            String::new()
        } else if c.ls == c.ls2 {
            format!("  Ls={}", w.num(c.ls, 0))
        } else {
            format!("  Ls={}/{}", w.num(c.ls, 0), w.num(c.ls2, 0))
        };
        p.fit([(x0 + x1) / 2.0, mid + c.dir * 1.6], &format!("R={r}{ls}"), Label::new(1.8).at(0.5, 0.5), x1 - x0 - 1.0);
    }
}

/// Bir en kesitin kâğıttaki yeri.
struct Cell {
    /// eksenden sola ve sağa çizilen, m
    x: [f64; 2],
    low: f64,
    /// çizimin yüksekliği, mm
    h: f64,
}
const TABLE: f64 = 28.0;
const CAPTION: f64 = 8.0;
const GAP: f64 = 5.0;
const NAMES: f64 = 17.0;

fn cell(s: &Settings, c: &Cross) -> Cell {
    let k = s.cross_scale / 1000.0;
    let main = if c.design.is_empty() { &c.ground } else { &c.design };
    let x = main.iter().fold([0f64; 2], |x, p| [x[0].min(p[0]), x[1].max(p[0])]);
    let pad = if c.design.is_empty() { 0.0 } else { 8.0 * k };
    let x = [x[0] - pad, x[1] + pad];
    let r = range([&c.ground, &c.design], x[0], x[1]).unwrap_or([0.0; 2]);
    let step = 10.0 * k;
    let low = ((r[0] - step * 0.3) / step).floor() * step;
    Cell { x, low, h: ((r[1] - low) / k + 3.0).max(15.0) }
}

/// En kesit paftaları: sütunlarda yukarıdan aşağıya. Kâğıda sığmayan kesitlerin sayısını verir.
pub fn cross(pdf: &mut Pdf, s: &Settings, w: &Words, list: &[Cross]) -> usize {
    let [x0, y0, x1, y1] = sheet::room(s);
    let k = s.cross_scale / 1000.0;
    let cells: Vec<Cell> = list.iter().map(|c| cell(s, c)).collect();
    let [left, right] = cells.iter().fold([0f64; 2], |m, c| [m[0].max(-c.x[0] / k), m[1].max(c.x[1] / k)]);
    let (wide, tall) = (left + right + NAMES + GAP, y1 - y0 - 4.0);
    let columns = ((x1 - x0) / wide).floor().max(1.0) as usize;
    let mut places: Vec<(usize, usize, f64)> = vec![];
    let (mut page, mut column, mut y) = (0, 0, 0.0);
    let mut large = 0;
    for c in &cells {
        let h = c.h + TABLE + CAPTION + GAP;
        large += (h > tall || wide > x1 - x0) as usize;
        if y > 0.0 && y + h > tall {
            (column, y) = (column + 1, 0.0);
        }
        if column == columns {
            (page, column) = (page + 1, 0);
        }
        places.push((page, column, y));
        y += h;
    }
    let n = places.last().map_or(0, |p| p.0 + 1);
    let mut next = 0;
    for i in 0..n {
        pdf.page(s.size(), |p| {
            p.clipped([x0, y0, x1, y1], |p| {
                while next < list.len() && places[next].0 == i {
                    let (_, column, y) = places[next];
                    let axis = x0 + column as f64 * ((x1 - x0) / columns as f64) + NAMES + left + GAP / 2.0;
                    one(p, s, w, &list[next], &cells[next], [axis, y1 - 2.0 - y]);
                    next += 1;
                }
            });
            sheet::frame(p, s, w, &w.cross, &scale_text(s.cross_scale), &format!("{} / {n}", i + 1));
        });
    }
    large
}

/// `at`: eksenin kâğıttaki yeri ve hücrenin üstü.
fn one(p: &mut Page, s: &Settings, w: &Words, c: &Cross, cell: &Cell, at: P) {
    let k = 1000.0 / s.cross_scale;
    let black = |c: u32| s.ink_of(c);
    let y0 = at[1] - CAPTION - cell.h;
    let to = |d: f64, z: f64| [at[0] + d * k, y0 + (z - cell.low) * k];
    let (x0, x1) = (to(cell.x[0], 0.0)[0], to(cell.x[1], 0.0)[0]);
    p.ink(0);
    p.text([at[0], at[1] - 3.0], &c.name, Label::new(2.4).at(0.5, 0.5));
    if !c.design.is_empty() {
        let mut t = format!("{} {} m²   {} {} m²", w.cut, w.num(c.areas[0], 2), w.fill, w.num(c.areas[1], 2));
        if c.areas[2] > 0.0 {
            t += &format!("   {} {} m²", w.strip, w.num(c.areas[2], 2));
        }
        p.fit([at[0], at[1] - 6.4], &t, Label::new(1.7).at(0.5, 0.5), x1 - x0 + NAMES);
    }
    p.pen(0, 0.1);
    p.dash(&[3.0, 1.0, 0.5, 1.0]);
    p.line(&[[at[0], y0], [at[0], at[1] - CAPTION]]);
    p.dash(&[]);
    let window = [x0, y0, x1, at[1] - CAPTION];
    p.pen(black(GROUND), 0.25);
    curve(p, window, &c.ground, to);
    p.pen(black(STRIPPED), 0.13);
    p.dash(&[1.0, 0.6]);
    curve(p, window, &c.stripped, to);
    p.dash(&[]);
    p.pen(black(DESIGN), 0.4);
    curve(p, window, &c.design, to);
    // altta: alt kot ve çizelge
    p.pen(0, 0.2);
    p.line(&[[x0 - NAMES, y0], [x1, y0]]);
    p.text([x0 - 1.0, y0 + 1.0], &w.num(cell.low, 2), Label::new(1.5).at(1.0, 0.0));
    let main = if c.design.is_empty() { &c.ground } else { &c.design };
    let mut last = f64::NEG_INFINITY;
    // eksen her zaman yazılır
    let mut points: Vec<f64> = main.iter().map(|q| q[0]).filter(|d| (d * k).abs() >= 2.8).chain([0.0]).collect();
    points.sort_by(f64::total_cmp);
    let rows = [(&w.offset, 8.0), (&w.formation, 10.0), (&w.ground, 10.0)];
    let mut y = y0;
    for (name, h) in rows {
        p.pen(0, 0.1);
        p.line(&[[x0 - NAMES, y - h], [x1, y - h]]);
        p.fit([x0 - NAMES + 0.5, y - h / 2.0], name, Label::new(1.6).at(0.0, 0.5), NAMES - 1.0);
        y -= h;
    }
    for d in points {
        let x = to(d, 0.0)[0];
        if x - last < 2.6 && d != 0.0 {
            continue;
        }
        last = x;
        let (g, z) = (value(&c.ground, d), value(&c.design, d));
        p.pen(GRID, 0.08);
        if let Some(top) = [g, z].into_iter().filter(|v| !v.is_nan()).reduce(f64::max) {
            p.line(&[[x, y0], to(d, top)]);
        }
        let mut y = y0;
        for (v, h) in [(d, 8.0), (z, 10.0), (g, 10.0)] {
            if !v.is_nan() {
                p.text([x, y - h / 2.0], &w.num(v, 2), Label::new(1.4).at(0.5, 0.5).turn(90.0));
            }
            y -= h;
        }
    }
}

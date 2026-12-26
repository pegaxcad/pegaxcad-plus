//! Yüzey hakemi (`referans/src/Yuzey.kt`): aynı işlemler aynı sırayla çalıştırılır, satırlar değer değer (sayılar bit bit)
//! karşılaştırılır.

use pegax_tin::surface::{self, Surface};
use pegax_tin::{analysis, Tin, TinModel};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// `java.util.Random`.
struct Random(u64);

impl Random {
    fn new(seed: u64) -> Self {
        Random((seed ^ 0x5_DEEC_E66D) & ((1 << 48) - 1))
    }
    fn bits(&mut self, n: u32) -> i32 {
        self.0 = self.0.wrapping_mul(0x5_DEEC_E66D).wrapping_add(0xB) & ((1 << 48) - 1);
        (self.0 >> (48 - n)) as i32
    }
    fn double(&mut self) -> f64 {
        let hi = (self.bits(26) as i64) << 27;
        (hi + self.bits(27) as i64) as f64 / (1i64 << 53) as f64
    }
    fn int(&mut self, bound: usize) -> usize {
        let b = bound as i32;
        if b & (b - 1) == 0 {
            return ((b as i64 * self.bits(31) as i64) >> 31) as usize;
        }
        loop {
            let u = self.bits(31);
            let r = u % b;
            if u.wrapping_sub(r).wrapping_add(b - 1) >= 0 {
                return r as usize;
            }
        }
    }
    fn pairs(&mut self, n: usize, k: usize) -> Vec<[usize; 2]> {
        (0..k).map(|_| [self.int(n), self.int(n)]).collect()
    }
    fn points(&mut self, n: usize, size: f64) -> Vec<[f64; 3]> {
        (0..n).map(|_| [OX + self.double() * size, OY + self.double() * size, self.double() * 9.0]).collect()
    }
}

const OX: f64 = 434_000.0;
const OY: f64 = 4_188_000.0;

enum Value {
    F(f64),
    I(i64),
    S(String),
}
impl From<f64> for Value {
    fn from(v: f64) -> Self {
        Value::F(v)
    }
}
impl From<usize> for Value {
    fn from(v: usize) -> Self {
        Value::I(v as i64)
    }
}
impl From<u32> for Value {
    fn from(v: u32) -> Self {
        Value::I(v as i64)
    }
}
/// Yok = −1.
impl From<Option<usize>> for Value {
    fn from(v: Option<usize>) -> Self {
        Value::I(v.map_or(-1, |v| v as i64))
    }
}
impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Value::S(v.to_owned())
    }
}

macro_rules! line {
    ($w:expr, $name:expr $(, $v:expr)* $(,)?) => { $w.line($name, [$(Value::from($v)),*]) };
}

struct Check<'a> {
    lines: std::str::Lines<'a>,
    rnd: Random,
    at: usize,
    values: BTreeMap<String, usize>,
    differences: usize,
    context: String,
}

impl Check<'_> {
    fn line<T: Into<Value>>(&mut self, name: &str, values: impl IntoIterator<Item = T>) {
        self.at += 1;
        let Some(l) = self.lines.next() else {
            return self.fail(format!("hakemde satır yok, Rust: {name}"));
        };
        let mut f = l.split('|');
        if f.next() != Some(name) {
            return self.fail(format!("hakem {}, Rust {name}", l.chars().take(60).collect::<String>()));
        }
        let mut n = 0;
        for (k, v) in values.into_iter().enumerate() {
            n += 1;
            let want = f.next().unwrap_or("(yok)");
            let (same, got) = match v.into() {
                Value::F(v) => (want.parse().is_ok_and(|w: f64| w.to_bits() == v.to_bits() || w.is_nan() && v.is_nan()), v.to_string()),
                Value::I(v) => (want == v.to_string(), v.to_string()),
                Value::S(v) => (want == v, v),
            };
            if !same {
                self.fail(format!("{name}[{k}]: hakem {want}, Rust {got}"));
                break;
            }
        }
        if let Some(more) = f.next() {
            self.fail(format!("{name}: hakemde fazla değer: {more}"));
        }
        *self.values.entry(name.to_owned()).or_default() += n;
    }
    fn fail(&mut self, what: String) {
        self.differences += 1;
        if self.differences <= 20 {
            println!("    {} (satır {}): {what}", self.context, self.at);
        }
    }

    fn model(&mut self, name: &str, m: &TinModel) {
        self.context = name.to_owned();
        let t = Tin::new(m.clone());
        let (a, b) = (t.min, t.max);
        let counts = [name.into(), m.x.len().into(), m.triangle_count().into()];
        let rest = [a[0], a[1], a[2], b[0], b[1], b[2], m.plan_area()].map(Value::F);
        self.line("model", counts.into_iter().chain(rest));
        self.line("kenar", m.edges().into_iter().flatten());
        for k in 0..m.triangle_count() {
            self.line("egim", m.slope_at(k));
        }
        let (gx, gy) = (b[0] - a[0], b[1] - a[1]);
        let point = |r: &mut Random| {
            let x = a[0] - gx * 0.05 + r.double() * gx * 1.1;
            [x, a[1] - gy * 0.05 + r.double() * gy * 1.1]
        };
        for _ in 0..3000 {
            let [x, y] = point(&mut self.rnd);
            line!(self, "kot", t.triangle_at(x, y), t.z_at(x, y));
        }
        for v in 0..m.x.len().min(500) {
            let [x, y, _] = m.world(v);
            line!(self, "kose", t.z_at(x, y));
        }
        for i in 0..4 {
            let path = [(); 4].map(|_| point(&mut self.rnd));
            let p = analysis::profile(&t, &path, if i % 2 == 0 && gx.max(gy) < 20_000.0 { 0.0 } else { gx.max(gy) / 700.0 });
            let length = p.d[p.d.len() - 1];
            self.line("kesit", p.d.iter().copied());
            self.line("kesit z", p.z.iter().copied());
            self.line("kesit k", p.breaks.iter().copied());
            for s in [-1.0, 0.0, length * 0.37, length, length + 1.0] {
                line!(self, "kesit kot", p.z_at(s));
            }
            let e = analysis::cross_section(&t, &path, length * self.rnd.double(), 25.0);
            self.line("enkesit", e.d);
            self.line("enkesit z", e.z);
            let segs: Vec<[f64; 4]> = (0..20)
                .map(|_| {
                    let (p, q) = (point(&mut self.rnd), point(&mut self.rnd));
                    [p[0], p[1], q[0], q[1]]
                })
                .collect();
            for run in analysis::drape(&t, &segs, 3.0, 4000) {
                self.line("oturt", run.into_iter().flatten());
            }
            let polygon = [(); 6].map(|_| point(&mut self.rnd));
            self.volume(analysis::volume(&t, |_, _| (a[2] + b[2]) / 2.0, Some(&polygon), 5000));
        }
        let z0 = a[2] + (b[2] - a[2]) * 0.3;
        let design = |x: f64, y: f64| if x < a[0] + gx * 0.1 { f64::NAN } else { z0 + (y - a[1]) * 0.02 };
        self.volume(analysis::volume(&t, design, None, 40_000));
        let interval = analysis::suggest_interval(b[2] - a[2]);
        line!(self, "aralik", interval);
        for (interval, limit) in [(interval, analysis::MAX_SEGMENTS), (interval / 3.0, analysis::MAX_SEGMENTS), (1.0, 500)] {
            for c in analysis::contours(&t, interval, limit) {
                let head = [c.level.into(), Value::S(c.major.to_string())];
                self.line("egri", head.into_iter().chain(c.points.into_iter().flatten().map(Value::F)));
            }
        }
        self.line("egim alani", analysis::slope_areas(m));
        let (arrows, mut sinks) = analysis::flow(&t, 300);
        for f in arrows {
            self.line("akis", [f.at[0], f.at[1], f.at[2], f.dir[0], f.dir[1], f.slope]);
        }
        sinks.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        for s in sinks {
            self.line("cukur", s);
        }
        let first = m.tri_layer[0];
        let s = analysis::subset(m, |l| l == first).unwrap_or_default();
        line!(self, "katman", first, s.x.len(), s.triangle_count(), s.plan_area());
        self.operations(&Surface::from_tin(m, |_| true, |l| format!("Katman {l}")));
    }

    fn volume(&mut self, v: analysis::Volume) {
        self.line("hacim", [v.cut, v.fill, v.cut_area, v.fill_area, v.area, v.cell]);
    }

    fn surface(&mut self, name: &str, s: Option<&Surface>) {
        let Some(s) = s else { return line!(self, name, "yok") };
        line!(self, name, s.x.len(), s.tri.len(), s.plan_area());
        if name != "yuzey" {
            let ints = s.tri.iter().flatten().chain(&s.tri_layer).map(|v| *v as i64);
            let bits = [&s.x, &s.y, &s.z].into_iter().flatten().map(|v| v.to_bits() as i64);
            return line!(self, "ozet", Value::I(ints.chain(bits).fold(17i64, |h, v| h.wrapping_mul(31).wrapping_add(v))));
        }
        self.line("ucgen", s.tri.iter().flatten().copied());
        self.line("ucgen k", s.tri_layer.iter().copied());
        self.line("z", s.z.iter().copied());
    }

    fn operations(&mut self, s: &Surface) {
        self.surface("yuzey", Some(s));
        if s.tri.is_empty() {
            return;
        }
        for (long, angle) in [(6.0, 3.0), (2.0, 20.0)] {
            let q = surface::inspect(s, long, angle);
            for (k, v) in [q.long_edge, q.thin, q.spikes, q.steep, q.flat].into_iter().enumerate() {
                self.line("kalite", std::iter::once(k).chain(v));
            }
        }
        let range = |v: &[f64]| v.iter().fold((f64::MAX, -f64::MAX), |(a, b), v| (a.min(*v), b.max(*v)));
        let ((x0, x1), (y0, y1)) = (range(&s.x), range(&s.y));
        let size = pegax_geom::math::hypot(x1 - x0, y1 - y0);
        self.surface("buda", Some(&surface::trim(s, size / 20.0)));
        self.surface("sil", Some(&s.keep(|t| t % 3 != 0)));
        for _ in 0..25 {
            let x = x0 + self.rnd.double() * (x1 - x0);
            let y = y0 + self.rnd.double() * (y1 - y0);
            let near = (surface::nearest_edge(s, x, y, size / 30.0), surface::nearest_vertex(s, x, y, size / 30.0));
            line!(self, "bul", surface::triangle_at(s, x, y), near.0, near.1);
            let (e, v) = (self.rnd.int(s.tri.len() * 3), self.rnd.int(s.x.len()));
            self.surface("cevir", surface::flip_edge(s, e).as_ref());
            self.surface("cikar", Some(&surface::remove_vertex(s, v)));
        }
        let t = s.to_tin().unwrap_or_default();
        line!(self, "tin", t.x.len(), t.triangle_count(), t.plan_area());
        let mut other = s.clone();
        other.layers.iter_mut().for_each(|l| l.push_str(" 2"));
        self.surface("birles", Some(&surface::merge(&[s.clone(), other, s.clone()])));
    }

    fn build(&mut self, name: &str, p: &[[f64; 3]], breaks: &[[usize; 2]], boundary: Option<&[[f64; 2]]>, max_edge: f64, all: bool) {
        self.context = name.to_owned();
        let r = surface::build(p, breaks, boundary, max_edge, "ARAZİ");
        line!(self, "kur", name, r.used, r.duplicates, r.failed_breaklines, r.removed);
        match &r.surface {
            Some(s) if all => self.operations(s),
            s => self.surface("yuzey", s.as_ref()),
        }
    }

    fn synthetic(&mut self) {
        for n in 0..=60 {
            let p = self.rnd.points(n, 100.0);
            self.build(&format!("az {n}"), &p, &[], None, 0.0, false);
        }
        for n in [300, 5000] {
            let p = self.rnd.points(n, 500.0);
            self.build(&format!("rastgele {n}"), &p, &[], None, 0.0, n < 1000);
        }
        for i in 0..30 {
            let p = self.rnd.points(200, 100.0);
            let b = self.rnd.pairs(210, 1 + 2 * i);
            self.build(&format!("kirik {i}"), &p, &b, None, if i % 3 == 0 { 15.0 } else { 0.0 }, false);
        }
        let grid: Vec<[f64; 3]> =
            (0..900).map(|i| [OX + (i % 30) as f64 * 10.0, OY + (i / 30) as f64 * 10.0, (i * 37 % 11) as f64]).collect();
        self.build("izgara", &grid, &[[0, 899], [29, 870], [5, 305], [40, 51]], None, 0.0, true);
        let mut mixed = grid.clone();
        (2..=900).rev().for_each(|i| mixed.swap(i - 1, self.rnd.int(i)));
        let b = self.rnd.pairs(900, 25);
        self.build("izgara karisik", &mixed, &b, None, 0.0, false);
        let boundary = [[21.0, 13.0], [255.0, 40.0], [180.0, 140.0], [240.0, 260.0], [33.0, 201.0]].map(|[x, y]| [OX + x, OY + y]);
        self.build("sinir", &grid, &[], Some(&boundary), 0.0, true);
        let p = [self.rnd.points(150, 0.3), self.rnd.points(150, 0.3)].concat();
        let b = self.rnd.pairs(300, 10);
        self.build("tekrar", &p, &b, None, 0.0, false);
        let mut p: Vec<[f64; 3]> = (0..40).map(|i| [OX + i as f64, OY + 2.0 * i as f64, 1.0]).collect();
        self.build("dogru", &p, &[[0, 39]], None, 0.0, false);
        p.push([OX, OY + 50.0, 3.0]);
        self.build("dogru + 1", &p, &[[0, 39]], None, 0.0, true);
        let mut p = self.rnd.points(20, 10.0);
        p.extend([[f64::NAN, 0.0, 1.0], [OX, OY, f64::INFINITY]]);
        self.build("sonsuz", &p, &[[20, 3], [1, 2], [99, 4], [5, 5]], None, 0.0, false);
        use pegax_geom::math::{cos, sin};
        let circle = (0..240).map(|i| {
            let t = i as f64 * std::f64::consts::PI / 120.0;
            [OX + 50.0 * cos(t), OY + 50.0 * sin(t), 2.0]
        });
        let p: Vec<[f64; 3]> = circle.chain(self.rnd.points(60, 30.0)).collect();
        let b: Vec<[usize; 2]> = (0..240).map(|i| [i, (i + 1) % 240]).collect();
        self.build("daire", &p, &b, None, 0.0, true);
    }
}

pub fn compare(path: &Path, inputs: &[PathBuf]) -> Result<bool, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut c = Check { lines: text.lines(), rnd: Random::new(7), at: 0, values: BTreeMap::new(), differences: 0, context: String::new() };
    for f in inputs {
        let mut doc = pegax_io::read_file(f).map_err(|e| format!("{}: {e}", f.display()))?;
        // donuk katmandaki blok içeriğini hakem de okur
        doc.reduce();
        let d = pegax_model::tessellate(&doc, Default::default());
        let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if let Some(t) = &d.tin {
            c.model(&name, t);
        }
        let points = d.points.xy.iter().zip(&d.points.z).filter(|p| !p.1.is_nan());
        let points: Vec<[f64; 3]> = points.map(|(p, z)| [p[0], p[1], *z as f64]).collect();
        if points.len() >= 100 {
            let b = c.rnd.pairs(points.len(), 40);
            c.build(&format!("nokta {name}"), &points, &b, None, 60.0, true);
        }
    }
    c.synthetic();
    if c.lines.next().is_some() {
        c.fail("hakemde fazla satır var".into());
    }
    let total: usize = c.values.values().sum();
    let mark = if c.differences == 0 { "✓" } else { "✗" };
    println!("{mark} yüzey: {} satır, {total} değer bit bit karşılaştırıldı, {} fark", c.at, c.differences);
    println!("    {}", c.values.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", "));
    Ok(c.differences == 0)
}

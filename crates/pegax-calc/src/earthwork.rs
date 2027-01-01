//! Toprak işi: en kesitte tasarımın zeminle buluşması, kazı ve dolgu alanı; ortalama alan yöntemiyle hacim ve kütle.

use crate::alignment::Alignment;
use crate::profile::Pvi;
use crate::road::{Design, Road, Top};
use crate::slope::{self, Place};
use crate::station;
use pegax_tin::{analysis, Tin};
use serde::Serialize;

/// En kesitin bir yandaki sonu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum End {
    Cut,
    Fill,
    /// yüzey, şev zeminle buluşmadan bitiyor
    Open,
}

/// En kesit; noktalar (eksenden uzaklık, kot), soldan sağa.
#[derive(Clone, Debug, PartialEq)]
pub struct CrossSection {
    pub s: f64,
    /// toprak işi yüzeyi (platformda üstyapının altı), şevler dahil
    pub design: Vec<[f64; 2]>,
    pub ground: Vec<[f64; 2]>,
    /// bitkisel toprağı sıyrılmış zemin; şevde kalan yerde NaN ile bölünür, sıyırma yoksa boş
    pub stripped: Vec<[f64; 2]>,
    pub area: Area,
    pub ends: [End; 2],
    /// sol ve sağ şevin palyeleri, platformdan dışarı
    pub benches: [Vec<Step>; 2],
    /// platformun altında yüzey eksik
    pub missing: bool,
    /// iki yanda uygulanan şev kuralları (içten dışa) ve istinat duvarının yüksekliği
    pub rules: [Vec<usize>; 2],
    pub walls: [f64; 2],
    /// kazının tabakalara göre alanı ve momenti, üstten alta; tabaka yoksa boş
    pub classes: Vec<[f64; 2]>,
}

/// Palyenin platforma yakın ve uzak kenarı (eksenden uzaklık, kot). Şev palye bitmeden zeminle buluşuyorsa uzak kenar yoktur.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub cut: bool,
    pub near: [f64; 2],
    pub far: Option<[f64; 2]>,
}

/// Kazı, dolgu ve bitkisel toprak sıyırma alanı (m²) ve eksene göre alan momentleri (m³; sağ +).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub cut: f64,
    pub fill: f64,
    pub cut_moment: f64,
    pub fill_moment: f64,
    pub strip: f64,
    pub strip_moment: f64,
}

/// Parçalı doğrunun `x`'i içeren parçasındaki değeri (`x` parçanın içinden seçilir, `at`'te okunur).
pub(crate) fn read(line: &[[f64; 2]], x: f64, at: f64) -> f64 {
    let i = line.partition_point(|p| p[0] <= x);
    if i == 0 || i == line.len() {
        return f64::NAN;
    }
    let ([x0, y0], [x1, y1]) = (line[i - 1], line[i]);
    y0 + (y1 - y0) * (at - x0) / (x1 - x0)
}

/// Zemin ile tasarım arasındaki alanlar; ikincisi, tasarımın altında zemin eksik kalan genişlik.
pub fn area(ground: &[[f64; 2]], design: &[[f64; 2]]) -> (Area, f64) {
    let (mut out, mut missing) = (Area::default(), 0.0);
    for w in design.windows(2) {
        let ([x0, y0], [x1, y1]) = (w[0], w[1]);
        if x1 - x0 < 1e-9 {
            continue;
        }
        let first = ground.partition_point(|p| p[0] <= x0);
        let inside = ground[first..].iter().map(|p| p[0]).take_while(|x| *x < x1);
        let mut a = x0;
        for b in inside.chain([x1]) {
            if b - a < 1e-12 {
                continue;
            }
            let mid = (a + b) / 2.0;
            // zemin üstte ise kazı
            let diff = |x: f64| read(ground, mid, x) - (y0 + (y1 - y0) * (x - x0) / (x1 - x0));
            let (da, db) = (diff(a), diff(b));
            if (da + db).is_nan() {
                missing += b - a;
            } else if da * db < 0.0 {
                let c = a + (b - a) * da / (da - db);
                out.add(a, c, da, 0.0);
                out.add(c, b, 0.0, db);
            } else {
                out.add(a, b, da, db);
            }
            a = b;
        }
    }
    (out, missing)
}

impl Area {
    fn add(&mut self, a: f64, b: f64, da: f64, db: f64) {
        let (w, sum) = (b - a, da + db);
        let v = sum.abs() / 2.0 * w;
        let m = (da.abs() * (2.0 * a + b) + db.abs() * (a + 2.0 * b)) * w / 6.0;
        if sum > 0.0 {
            self.cut += v;
            self.cut_moment += m;
        } else {
            self.fill += v;
            self.fill_moment += m;
        }
    }
}

/// Zeminin `path`'i (dışarı doğru artan uzaklık) ilk kestiği yer. `above`: başta zemin üstte.
pub(crate) fn meet(ground: &[[f64; 2]], path: &[[f64; 2]], above: bool) -> Option<[f64; 2]> {
    let sign = if above { 1.0 } else { -1.0 };
    for w in path.windows(2) {
        let ([x0, y0], [x1, y1]) = (w[0], w[1]);
        if x1 - x0 < 1e-12 {
            continue;
        }
        let first = ground.partition_point(|p| p[0] <= x0);
        let inside = ground[first..].iter().map(|p| p[0]).take_while(|x| *x < x1);
        let mut a = x0;
        for b in inside.chain([x1]) {
            if b - a < 1e-12 {
                continue;
            }
            let mid = (a + b) / 2.0;
            let line = |x: f64| y0 + (y1 - y0) * (x - x0) / (x1 - x0);
            let diff = |x: f64| (read(ground, mid, x) - line(x)) * sign;
            let (da, db) = (diff(a), diff(b));
            if (da + db).is_nan() {
                return None;
            }
            if da <= 0.0 {
                return Some([a, line(a)]);
            }
            if db <= 0.0 {
                let x = a + (b - a) * da / (da - db);
                return Some([x, line(x)]);
            }
            a = b;
        }
    }
    None
}

/// İlk aranan yarı genişlik (platform kenarından), m; şev bulunamazsa büyütülür.
const REACH: f64 = 60.0;

pub fn cross_section(d: &Design, t: &Tin, s: f64) -> CrossSection {
    let (at, z, sides) = (d.alignment.at(s), d.profile.z(s), d.sides(s));
    let widest = [0, 1].map(|i| d.outer(s, i, &sides[i])).into_iter().fold(0.0, f64::max);
    let limit = widest + pegax_geom::math::hypot(t.max[0] - t.min[0], t.max[1] - t.min[1]);
    let mut reach = widest + REACH;
    loop {
        reach = reach.min(limit);
        let ground: Vec<[f64; 2]> =
            analysis::ground_line(t, at.aside(-reach), at.aside(reach)).into_iter().map(|p| [p[0] - reach, p[1]]).collect();
        let line =
            |t: &Tin| analysis::ground_line(t, at.aside(-reach), at.aside(reach)).into_iter().map(|p| [p[0] - reach, p[1]]).collect();
        // alttaki tabaka üsttekini aşamaz
        let mut tops: Vec<Vec<[f64; 2]>> = vec![];
        for top in &d.strata {
            tops.push(match top {
                Top::Depth(h) => ground.iter().map(|p| [p[0], p[1] - h]).collect(),
                Top::Surface(t) => line(t),
            });
        }
        let mirror_line = |l: &[[f64; 2]]| -> Vec<[f64; 2]> { l.iter().rev().map(|p| [-p[0], p[1]]).collect() };
        let mut halves = vec![];
        for (side, q) in sides.iter().enumerate() {
            let half = if side == 1 {
                half(d, (s, side), q, z, &ground, &tops, reach)
            } else {
                let tops: Vec<_> = tops.iter().map(|t| mirror_line(t)).collect();
                half(d, (s, side), q, z, &mirror_line(&ground), &tops, reach)
            };
            halves.push(half);
        }
        let open = |h: &Half| h.end == End::Open && h.far;
        if halves.iter().any(open) && reach < limit {
            reach *= 4.0;
            continue;
        }
        let (right, left) = (halves.pop().expect("iki yan"), halves.pop().expect("iki yan"));
        let (ends, cuts) = ([left.end, right.end], [left.cut, right.cut]);
        let mirror = |p: [f64; 2]| [-p[0], p[1]];
        let benches = [left.steps.iter().map(|b| Step { near: mirror(b.near), far: b.far.map(mirror), ..*b }).collect(), right.steps];
        let mut design: Vec<[f64; 2]> = left.line.iter().rev().map(|p| [-p[0], p[1]]).collect();
        design.extend(&right.line);
        design.dedup();
        let edge = [-d.outer(s, 0, &sides[0]), d.outer(s, 1, &sides[1])];
        let (area, stripped) = match d.used.topsoil {
            t if t > 0.0 => (stripped(&ground, &design, t, edge, cuts), stripped_line(&ground, &design, t, edge, cuts)),
            _ => (area(&ground, &design).0, vec![]),
        };
        let missing = self::area(&ground, &[[edge[0], 0.0], [edge[1], 0.0]]).1 > 1e-6;
        // çizimde kesitin iki yanından biraz zemin de görünsün
        let (a, b) = (design[0][0], design[design.len() - 1][0]);
        let margin = (b - a) * 0.15 + 2.0;
        let shown = clip(&ground, a - margin, b + margin);
        let mut classes = vec![];
        if !tops.is_empty() {
            // tabakanın altında kalan kazı; aradaki fark bir üsttekinin payıdır
            let below = |l: &[[f64; 2]]| {
                let a = self::area(l, &design).0;
                [a.cut, a.cut_moment]
            };
            let mut last = [area.cut, area.cut_moment];
            for t in &tops {
                let b = below(t);
                let b = if b[0] <= last[0] { b } else { last };
                classes.push([last[0] - b[0], last[1] - b[1]]);
                last = b;
            }
            classes.push(last);
        }
        let (rules, walls) = ([left.rules, right.rules], [left.wall, right.wall]);
        return CrossSection { s, design, ground: shown, stripped, area, ends, benches, missing, rules, walls, classes };
    }
}

/// Bitkisel toprağı (`depth`) sıyrılmış zeminden alanlar. Platformun ve dolgunun altında bütün kalınlık alınır, yeri dolguyla
/// tamamlanır; kazı şevinde (`cuts`) yalnız şevin üstünde kalan toprak alınır. Her yerde dolgu − kazı − sıyırma = tasarım − zemin.
fn stripped(ground: &[[f64; 2]], design: &[[f64; 2]], depth: f64, edge: [f64; 2], cuts: [bool; 2]) -> Area {
    let below: Vec<[f64; 2]> = ground.iter().map(|p| [p[0], p[1] - depth]).collect();
    let mut out = Area::default();
    let slope = |cut: bool| if cut { 1.0 } else { 0.0 };
    // sol şev, platform, sağ şev; kenardaki basamağın iki noktası da iki parçada bulunabilir, genişliği yoktur
    let parts = [(f64::NEG_INFINITY, edge[0], slope(cuts[0])), (edge[0], edge[1], 0.0), (edge[1], f64::INFINITY, slope(cuts[1]))];
    for (a, b, in_cut) in parts {
        let part: Vec<[f64; 2]> = design.iter().filter(|p| p[0] >= a && p[0] <= b).copied().collect();
        let (Some(first), Some(last)) = (part.first(), part.last()) else { continue };
        let work = area(&below, &part).0;
        out.cut += work.cut;
        out.cut_moment += work.cut_moment;
        // kazı şevinin ucunda sıyrılmış zemin şevin altındadır: aradaki toprak yerinde kalır
        out.fill += work.fill * (1.0 - in_cut);
        out.fill_moment += work.fill_moment * (1.0 - in_cut);
        out.strip -= work.fill * in_cut;
        out.strip_moment -= work.fill_moment * in_cut;
        // bütün katman: zeminin bilindiği genişlik × kalınlık
        for w in ground.windows(2).filter(|w| !(w[0][1] + w[1][1]).is_nan()) {
            let (a, b) = (w[0][0].max(first[0]), w[1][0].min(last[0]));
            if b > a {
                out.strip += depth * (b - a);
                out.strip_moment += depth * (b - a) * (a + b) / 2.0;
            }
        }
    }
    out
}

/// Sıyrılmış zeminin çizgisi, [`stripped`]'ın saydığı yerlerde: tasarımın iki ucu arasında, kazı şevinde yalnız şevin üstünde.
fn stripped_line(ground: &[[f64; 2]], design: &[[f64; 2]], depth: f64, edge: [f64; 2], cuts: [bool; 2]) -> Vec<[f64; 2]> {
    let below: Vec<[f64; 2]> = ground.iter().map(|p| [p[0], p[1] - depth]).collect();
    let [first, last] = [design[0][0], design[design.len() - 1][0]];
    let mut out: Vec<[f64; 2]> = vec![];
    let mut add = |p: [f64; 2]| {
        // art arda boşluklar ve yinelenen noktalar bir kez
        let same = |q: &[f64; 2]| *q == p || (q[1].is_nan() && p[1].is_nan());
        if !out.last().is_some_and(same) {
            out.push(p);
        }
    };
    for (a, b, cut) in [(first, edge[0], cuts[0]), (edge[0], edge[1], false), (edge[1], last, cuts[1])] {
        let mut xs = vec![a, b];
        xs.extend(below.iter().chain(design).map(|p| p[0]).filter(|x| *x > a && *x < b));
        xs.sort_by(f64::total_cmp);
        xs.dedup();
        for w in xs.windows(2).filter(|w| w[1] > w[0]) {
            let mid = (w[0] + w[1]) / 2.0;
            let [p, q] = [w[0], w[1]].map(|x| [x, read(&below, mid, x)]);
            // tasarımın üstünde kalan: kazı şevinin dışında her yer
            let [da, db] = [p, q].map(|p| if cut { p[1] - read(design, mid, p[0]) } else { 1.0 });
            let at = |x: f64| [x, read(&below, mid, x)];
            if (da + db).is_nan() || (da <= 0.0 && db <= 0.0) {
                add([mid, f64::NAN]);
            } else if da * db < 0.0 {
                let cross = at(w[0] + (w[1] - w[0]) * da / (da - db));
                let gap = |x: f64| [(cross[0] + x) / 2.0, f64::NAN];
                if da > 0.0 {
                    [p, cross, gap(w[1])].into_iter().for_each(&mut add);
                } else {
                    [gap(w[0]), cross, q].into_iter().for_each(&mut add);
                }
            } else {
                [p, q].into_iter().for_each(&mut add);
            }
        }
    }
    out
}

fn clip(line: &[[f64; 2]], a: f64, b: f64) -> Vec<[f64; 2]> {
    let mut out = vec![];
    let edge = |x: f64| Some([x, read(line, x, x)]).filter(|p| !p[1].is_nan());
    out.extend(edge(a));
    out.extend(line.iter().filter(|p| p[0] > a && p[0] < b));
    out.extend(edge(b));
    out
}

/// Bir yan, eksenden dışarı.
struct Half {
    line: Vec<[f64; 2]>,
    end: End,
    /// (açıksa) zemin aranan genişliğin sonuna dek sürüyor
    far: bool,
    /// şev kazı
    cut: bool,
    steps: Vec<Step>,
    rules: Vec<usize>,
    wall: f64,
}
fn half(
    d: &Design,
    (s, side): (f64, usize),
    q: &crate::road::Side,
    z: f64,
    ground: &[[f64; 2]],
    tops: &[Vec<[f64; 2]>],
    reach: f64,
) -> Half {
    let u = &d.used;
    let mut hinge = d.half_width(q);
    let mut edge = z + q.slope * (hinge - q.median);
    let mut out = vec![[0.0, z - u.pavement], [q.median, z - u.pavement], [hinge, edge - u.pavement]];
    for p in d.parts(s, side) {
        // parçanın toprak işi kendi yapısının altındadır
        edge += p.height;
        out.push([hinge, edge - p.depth]);
        (hinge, edge) = (hinge + p.width, edge + p.width * p.slope / 100.0);
        out.push([hinge, edge - p.depth]);
    }
    out.dedup();
    let g = read(ground, hinge, hinge);
    if g.is_nan() {
        return Half { line: out, end: End::Open, far: false, cut: false, steps: vec![], rules: vec![], wall: 0.0 };
    }
    let above = g > edge;
    let mut path = vec![[hinge, edge]];
    if above && u.ditch_depth > 0.0 {
        path.push([hinge + u.ditch_depth * u.ditch_slope, edge - u.ditch_depth]);
        path.push([hinge + u.ditch_depth * u.ditch_slope + u.ditch_width, edge - u.ditch_depth]);
    }
    let end = if above { End::Cut } else { End::Fill };
    let from = path[path.len() - 1];
    // hendek zeminin üstüne çıkabilir: şev, zemin hendekte bitmediyse sürer
    let early = meet(ground, &path, above);
    let place = Place { cut: above, side, s: s + d.start };
    let w = match early {
        Some(_) => slope::Walk { path: vec![from], toe: early, ..Default::default() },
        None => slope::walled(&d.rules, place, ground, tops, from, reach, d.limit(s, side), d.walls),
    };
    path.extend(&w.path[1..]);
    path.dedup();
    let toe = w.toe;
    // buluşma yoksa zeminin kesintisiz sürdüğü yere kadar
    let known = || ground.iter().filter(|p| p[0] > hinge).take_while(|p| !p[1].is_nan()).last().map_or(hinge, |p| p[0]);
    let stop = toe.map_or_else(known, |t| t[0]);
    let kept = |p: &&[f64; 2]| p[0] < stop || p[0] == hinge || (w.wall > 0.0 && p[0] == from[0]);
    out.extend(path.iter().filter(kept));
    out.extend(toe.or_else(|| Some([stop, read(&path, stop.min(reach - 1e-9), stop)])).filter(|p| p[0] > hinge && !p[1].is_nan()));
    out.dedup();
    let reached = w.benches.into_iter().take_while(|b| b[0][0] < stop);
    let steps = reached.map(|[near, far]| Step { cut: above, near, far: Some(far).filter(|p| p[0] < stop) }).collect();
    let (end, far) = if toe.is_some() { (end, false) } else { (End::Open, stop >= reach - 1e-6) };
    Half { line: out, end, far, cut: above, steps, rules: w.rules, wall: w.wall }
}

/// Kübaj tablosunun satırı.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub s: f64,
    /// zemin (eksende; yoksa NaN) ve proje kotu
    pub ground: f64,
    pub z: f64,
    pub cut: f64,
    pub fill: f64,
    /// önceki satırdan buraya kadar, m³
    pub cut_volume: f64,
    pub fill_volume: f64,
    /// sıyrılan bitkisel toprağın alanı ve önceki satırdan buraya hacmi
    pub strip: f64,
    pub strip_volume: f64,
    /// kütle: birikimli kazı − katsayı × birikimli dolgu (bitkisel toprak dolguda kullanılmaz)
    pub mass: f64,
    /// şev uçlarının eksenden uzaklığı (sol eksi); açıksa NaN
    pub toes: [f64; 2],
    /// platform kenarlarının eksenden uzaklığı (sol eksi)
    pub edges: [f64; 2],
    pub ends: [End; 2],
    /// istinat duvarları
    pub walls: [f64; 2],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    /// her satırda iki yanda uygulanan şev kuralları
    pub rules: Vec<[Vec<usize>; 2]>,
    /// tabakalara göre kazı hacmi, üstten alta; tabaka yoksa boş
    pub classes: Vec<f64>,
    pub rows: Vec<Row>,
    pub cut: f64,
    pub fill: f64,
    pub strip: f64,
    /// palyeler: satırın sırası, yan (0 sol), o yanda platformdan kaçıncı olduğu
    pub benches: Vec<(usize, usize, usize, Step)>,
    /// şevi zeminle buluşmayan ve platformunun altında zemin eksik olan kesitler
    pub open: usize,
    pub missing: usize,
}

const MAX_ROWS: f64 = 20_000.0;

/// Aralığın katları (km'ye göre: başlangıç 12+345 ise 20 m'de ilk kesit 12+360), ana noktalar ve istasyon eşitlikleri; yolun başından ölçülür.
pub fn stations(d: &Design) -> Vec<f64> {
    let l = d.alignment.length;
    let step = d.used.interval.max(l / MAX_ROWS);
    let mut v = d.alignment.main_points();
    let vertical = (1..d.profile.pvis.len() - 1).flat_map(|i| d.profile.curve_ends(i)).filter(|s| *s > 0.0 && *s < l);
    v.extend(vertical);
    v.extend(station::multiples(&d.regions(), step).map(|m| m.1));
    v.extend(d.equations.iter().map(|e| e.at));
    v.extend(d.taper_ends().filter(|s| *s > 0.0 && *s < l));
    v.sort_by(f64::total_cmp);
    // çok yakın iki kesitten ilki kalır; son nokta korunur
    v.dedup_by(|b, a| *b - *a < 0.01);
    if let Some(last) = v.last_mut() {
        *last = l;
    }
    v
}

pub fn table(d: &Design, t: &Tin) -> Table {
    let mut out = Table::default();
    let mut last: Option<(f64, Area, Vec<[f64; 2]>)> = None;
    let mut mass = 0.0;
    for s in stations(d) {
        let c = cross_section(d, t, s);
        out.open += c.ends.contains(&End::Open) as usize;
        out.missing += c.missing as usize;
        let (mut cut, mut fill, mut strip) = (0.0, 0.0, 0.0);
        if let Some((s0, a, classes)) = &last {
            let s0 = *s0;
            out.classes.resize(c.classes.len(), 0.0);
            for ((sum, a), b) in out.classes.iter_mut().zip(classes).zip(&c.classes) {
                *sum += (a[0] + b[0]) / 2.0 * (s - s0);
                if d.curve_correction {
                    let k = [s0 + (s - s0) * 1e-6, s - (s - s0) * 1e-6].map(|s| d.alignment.at(s).k);
                    *sum += (k[0] * a[1] + k[1] * b[1]) / 2.0 * (s - s0);
                }
            }
            let (ds, b) = (s - s0, c.area);
            (cut, fill, strip) = ((a.cut + b.cut) / 2.0 * ds, (a.fill + b.fill) / 2.0 * ds, (a.strip + b.strip) / 2.0 * ds);
            if d.curve_correction {
                // Pappus–Guldin: eksenden sağa x'teki şeridin boyu (1 + k·x)·ds; eğrilik aralığın iç yanından okunur
                let k = [s0 + ds * 1e-6, s - ds * 1e-6].map(|s| d.alignment.at(s).k);
                cut += (k[0] * a.cut_moment + k[1] * b.cut_moment) / 2.0 * ds;
                fill += (k[0] * a.fill_moment + k[1] * b.fill_moment) / 2.0 * ds;
                strip += (k[0] * a.strip_moment + k[1] * b.strip_moment) / 2.0 * ds;
            }
        }
        last = Some((s, c.area, c.classes));
        out.rules.push(c.rules);
        out.cut += cut;
        out.fill += fill;
        out.strip += strip;
        mass += cut - d.used.compaction * fill;
        // bu satırla öncekinin arasındaki depo ve ariyet; ilk satır yolun başındakini de alır
        let from = out.rows.last().map_or(f64::NEG_INFINITY, |r| r.s);
        mass += d.depots.iter().filter(|p| p[0] > from && p[0] <= s).map(|p| p[1]).sum::<f64>();
        let (row, sides) = (out.rows.len(), d.sides(s));
        out.benches.extend(c.benches.iter().enumerate().flat_map(|(i, b)| b.iter().enumerate().map(move |(k, b)| (row, i, k, *b))));
        let p = d.alignment.at(s).p;
        let toe = |i: usize, p: Option<&[f64; 2]>| if c.ends[i] == End::Open { f64::NAN } else { p.map_or(f64::NAN, |p| p[0]) };
        out.rows.push(Row {
            s,
            ground: t.z_at(p[0], p[1]),
            z: d.profile.z(s),
            cut: c.area.cut,
            fill: c.area.fill,
            cut_volume: cut,
            fill_volume: fill,
            strip: c.area.strip,
            strip_volume: strip,
            mass,
            toes: [toe(0, c.design.first()), toe(1, c.design.last())],
            edges: [-d.half_width(&sides[0]), d.half_width(&sides[1])],
            ends: c.ends,
            walls: c.walls,
        });
    }
    out
}

/// Dengenin arandığı en büyük kot farkı, m.
const REACH_Z: f64 = 256.0;

/// Kırmızı çizginin kazı ile (sıkışma katsayılı) dolguyu eşitleyen kaydırması, cm'ye yuvarlanmış. `pvi`: yalnız bu some noktası
/// (istasyon sırasıyla), yoksa bütün çizgi. Yol kurulamıyorsa ya da denge bulunamıyorsa `None`.
pub fn balance(r: &Road, t: &Tin, pvi: Option<usize>, ground: impl Fn(&Alignment) -> Vec<[f64; 2]>) -> Option<(f64, Vec<Pvi>)> {
    let first = Design::new(r, &ground).ok()?;
    let mut line = r.pvis.clone();
    line.sort_by(|a, b| a.s.total_cmp(&b.s));
    if line.len() < 2 {
        line = first.profile.pvis.iter().map(|p| Pvi { s: p.s + first.start, z: p.z, l: None, ..Default::default() }).collect();
    }
    if pvi.is_some_and(|i| i >= line.len()) {
        return None;
    }
    let moved = |by: f64| -> Vec<Pvi> {
        let z = |i: usize, z: f64| if pvi.is_none_or(|k| k == i) { ((z + by) * 100.0).round() / 100.0 } else { z };
        line.iter().enumerate().map(|(i, p)| Pvi { z: z(i, p.z), ..*p }).collect()
    };
    let spare = |by: f64| {
        let d = Design::new(&Road { pvis: moved(by), ..r.clone() }, &ground).ok()?;
        table(&d, t).rows.last().map(|r| r.mass)
    };
    // kot arttıkça kazı azalır, dolgu artar
    let now = spare(0.0)?;
    let (mut a, mut b) = (0.0, if now > 0.0 { 1.0 } else { -1.0 });
    while (spare(b)? > 0.0) == (now > 0.0) {
        (a, b) = (b, b * 2.0);
        if b.abs() > REACH_Z {
            return None;
        }
    }
    while (b - a).abs() > 0.01 {
        let m = (a + b) / 2.0;
        if (spare(m)? > 0.0) == (now > 0.0) {
            a = m;
        } else {
            b = m;
        }
    }
    let best = if spare(a)?.abs() < spare(b)?.abs() { a } else { b };
    Some((best, moved(best)))
}

//! Yol geometri kuralları (KGM El Kitabı). Şartname: `RoadCheck.kt`'deki `checkHorizontal`, `checkVertical` ve `coordination`; aynı elemanlarla
//! hakemle karşılaştırılır (`pegax-diff --yol`). Şartname elemanları ölçülmüş eksenden kestirir, burada tasarımdan bilinirler.

use crate::road::Design;
use crate::standard::{self as std_, at, RoadClass, Super};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    Info,
    Warning,
    Error,
}

/// Kural. Arayüzde i18n anahtarı `road_<ad>`; `values` metindeki yerlerin sırasıyladır.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Rule {
    /// sapma°
    Break,
    /// R, asgari R, güvenli hız
    RadiusSmall,
    /// boy, asgari
    CurveShort,
    /// sapma°, boy, gereken
    SmallDeflection,
    /// R, sınır, asgari Ls
    NoSpiral,
    /// Ls, sınır
    SpiralShort,
    SpiralLong,
    /// A, alt, üst
    SpiralParameter,
    /// genişletme, R
    Widening,
    WideningUnknown,
    /// aliyman, gereken
    SameDirection,
    ReverseGap,
    /// R1, R2
    RadiusDrop,
    /// aliyman, R
    SharpAfterStraight,
    /// aliyman, sınır
    LongStraight,
    /// eğim %, sınır
    GradeSteep,
    /// eğim %
    GradeFlat,
    /// K, asgari
    CrestSharp,
    SagSharp,
    /// L, asgari
    CrestShort,
    SagShort,
    /// K, gereken
    NoPassing,
    /// R; keskin kurp tepe ya da dere kurbunun başında, en üst ya da en alt noktasında başlıyor
    CurveAtCrestStart,
    CurveAtCrestTop,
    CurveAtSagStart,
    CurveAtSagBottom,
    /// R, eğim %; inişin sonunda keskin kurp, artan ya da azalan istasyon yönünde gidişte
    CurveAfterDescent,
    CurveAfterDescentBack,
    /// görülen, gereken mesafe; artan ya da azalan istasyon yönünde gidişte ([`crate::sight`])
    SightAhead,
    SightBack,
    /// elle verilen dever %, el kitabının istediği; dever %, azami
    SuperelevationLow,
    SuperelevationHigh,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Issue {
    pub s0: f64,
    pub s1: f64,
    pub severity: Severity,
    pub rule: Rule,
    pub values: Vec<f64>,
    /// El Kitabı'ndaki yeri
    pub reference: &'static str,
}

/// Yatay eleman.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Horizontal {
    Tangent,
    Break {
        /// derece
        delta: f64,
    },
    Curve {
        r: f64,
        ls1: f64,
        ls2: f64,
        delta: f64,
        dir: i32,
    },
}
/// Düşey eleman; eğimler ondalık.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Vertical {
    Grade(f64),
    Curve { g1: f64, g2: f64 },
}
/// Başı, sonu ve kendisi.
pub type Span<T> = (f64, f64, T);

/// Kuralların bağlı olduğu yol özellikleri.
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    pub class: &'a RoadClass,
    pub v: f64,
    pub emax: f64,
    pub max_grade: f64,
    /// şerit genişliği
    pub lane: f64,
    pub vehicle: &'a str,
}

/// Kurpta hesaplanan değerler.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurveValues {
    /// dever, %
    pub e: f64,
    pub state: Super,
    /// dever rakortmanı
    pub lr: f64,
    pub widening: f64,
    /// yanal görüş açıklığı
    pub lateral: f64,
    pub safe_speed: f64,
}

pub fn curve_values(c: &Context, r: f64) -> CurveValues {
    let (e, state) = std_::superelevation(c.v, r, c.emax, 2.0);
    let lanes = if c.class.divided { 2.0 } else { 1.0 };
    CurveValues {
        e,
        state,
        lr: std_::lr(c.v, e, lanes, 3.5),
        widening: std_::widening(r, c.v, c.lane * 2.0, c.vehicle, if c.class.divided { 4 } else { 2 }),
        lateral: std_::lateral_clearance(r, std_::dgm(c.v, 0.0)),
        safe_speed: (127.0 * r * (c.emax / 100.0 + at(&std_::FMAX, c.v))).sqrt(),
    }
}

pub fn horizontal(c: &Context, h: &[Span<Horizontal>]) -> Vec<Issue> {
    use {Rule::*, Severity::*};
    let mut out = vec![];
    let mut add =
        |s0, s1, severity, rule, values: &[f64], reference| out.push(Issue { s0, s1, severity, rule, values: values.to_vec(), reference });
    let v = c.v;
    let rmin = std_::rmin(v, c.emax);
    let lanes = if c.class.divided { 2.0 } else { 1.0 };
    for (i, (s0, s1, e)) in h.iter().enumerate() {
        let (s0, s1) = (*s0, *s1);
        let length = s1 - s0;
        let (r, ls1, ls2, delta, dir) = match *e {
            Horizontal::Break { delta } => {
                add(s0, s1, Error, Break, &[delta], "Bölüm 3.2.2");
                continue;
            }
            Horizontal::Tangent => {
                if length > 20.0 * v {
                    add(s0, s1, Info, LongStraight, &[length, 20.0 * v], "Bölüm 3.2.1, 3.2.5 madde 7");
                }
                continue;
            }
            Horizontal::Curve { r, ls1, ls2, delta, dir } => (r, ls1, ls2, delta, dir),
        };
        let cv = curve_values(c, r);
        if r < rmin - 0.5 {
            add(s0, s1, Error, RadiusSmall, &[r, rmin, cv.safe_speed], "Tablo 3-5, Denklem 3-4");
        }
        let lmin = at(&std_::LMIN_CURVE, v);
        if length < lmin {
            add(s0, s1, Warning, CurveShort, &[length, lmin], "Tablo 3-6");
        }
        if delta < 5.0 {
            let need = 150.0 + 30.0 * (5.0 - delta);
            if length < need {
                add(s0, s1, Warning, SmallDeflection, &[delta, length, need], "Bölüm 3.2.5 madde 5");
            }
        }
        let limit = at(&std_::RMAX_SPIRAL, v);
        let (ls_min, ls_max) = (std_::ls_min(v, r), std_::ls_max(r));
        if r <= limit && ls1 < 0.3 * ls_min && ls2 < 0.3 * ls_min {
            add(s0, s0, Warning, NoSpiral, &[r, limit, ls_min], "Tablo 3-9, Denklem 3-18/3-19");
        }
        for ls in [ls1, ls2].into_iter().filter(|l| *l > 0.0) {
            let a = (r * ls).sqrt();
            if ls < ls_min * 0.9 {
                add(s0, s1, Warning, SpiralShort, &[ls, ls_min], "Denklem 3-18, 3-19");
            }
            if ls > ls_max * 1.1 {
                add(s0, s1, Warning, SpiralLong, &[ls, ls_max], "Denklem 3-20");
            }
            if a < r / 3.0 * 0.95 || a > r * 1.05 {
                add(s0, s1, Warning, SpiralParameter, &[a, r / 3.0, r], "Denklem 3-21");
            }
        }
        if cv.widening >= 0.6 {
            add(s0, s1, Info, Widening, &[cv.widening, r], "Tablo 3-7, 3-8");
        }
        if cv.widening.is_nan() {
            add(s0, s1, Info, WideningUnknown, &[r], "Bölüm 5.2.7.1");
        }
        let curve = |p: &&Span<Horizontal>| matches!(p.2, Horizontal::Curve { .. });
        if let Some(&(p0, p1, Horizontal::Curve { r: pr, ls2: pls2, dir: pdir, .. })) = h[..i].iter().rfind(curve) {
            let gap = s0 - p1;
            if pdir == dir && gap < 6.0 * v {
                add(p1, s0, Warning, SameDirection, &[gap, 6.0 * v], "Bölüm 3.2.1, 3.2.5 madde 10");
            }
            if pdir != dir {
                let p = std_::lr_on_tangent(v, lanes);
                let part = |ls: f64, lr: f64| if ls > 0.0 { 0.0 } else { p * lr };
                let need = part(pls2, curve_values(c, pr).lr) + part(ls1, cv.lr);
                if gap + 0.5 < need {
                    add(p1, s0, Warning, ReverseGap, &[gap, need], "Tablo 3-15, Denklem 3-22");
                }
            }
            if r < pr && pr.max(r) / pr.min(r) > 1.5 && r < 1.5 * rmin && gap < 6.0 * v {
                add(p0, s1, Warning, RadiusDrop, &[pr, r], "Bölüm 3.2.5 madde 8, 12");
            }
        }
        if let Some((t0, t1, Horizontal::Tangent)) = i.checked_sub(1).map(|j| h[j]) {
            if t1 - t0 > 20.0 * v && r < 1.5 * rmin {
                add(t0, s1, Warning, SharpAfterStraight, &[t1 - t0, r], "Bölüm 3.2.5 madde 3");
            }
        }
    }
    out
}

pub fn vertical(c: &Context, elements: &[Span<Vertical>]) -> Vec<Issue> {
    use {Rule::*, Severity::*};
    let mut out = vec![];
    let v = c.v;
    for &(s0, s1, e) in elements {
        let length = s1 - s0;
        let mut add =
            |severity, rule, values: &[f64], reference| out.push(Issue { s0, s1, severity, rule, values: values.to_vec(), reference });
        match e {
            Vertical::Grade(g) => {
                let gp = g.abs() * 100.0;
                if gp > c.max_grade + 0.05 {
                    add(Error, GradeSteep, &[gp, c.max_grade], "Tablo 3-16");
                }
                if gp < 0.5 && length >= 60.0 {
                    add(Warning, GradeFlat, &[gp], "Bölüm 3.3.2.1, 3.3.6 madde 9");
                }
            }
            Vertical::Curve { g1, g2 } => {
                let crest = g2 < g1;
                let a = (g2 - g1).abs() * 100.0;
                let k = if a > 1e-9 { length / a } else { f64::INFINITY };
                let kmin = at(if crest { &std_::K_CREST } else { &std_::K_SAG }, v);
                if k < kmin * 0.95 {
                    let r = if crest { "Tablo 3-18, Denklem 3-30/3-31" } else { "Tablo 3-18, Denklem 3-35/3-36" };
                    add(Error, if crest { CrestSharp } else { SagSharp }, &[k, kmin], r);
                }
                let lmin = 0.6 * v;
                if length < lmin {
                    add(Warning, if crest { CrestShort } else { SagShort }, &[length, lmin], "Denklem 3-32");
                }
                if crest && !c.class.divided {
                    let kg = at(&std_::K_CREST_GGM, v);
                    if !kg.is_nan() && k < kg && k >= kmin * 0.95 {
                        add(Info, NoPassing, &[k, kg], "Tablo 3-18, Denklem 3-33");
                    }
                }
            }
        }
    }
    out
}

/// Yatay ve düşey geometrinin uyumu; `z` yol kotu.
pub fn coordination(c: &Context, h: &[Span<Horizontal>], v: &[Span<Vertical>], z: impl Fn(f64) -> f64, end: f64) -> Vec<Issue> {
    use Rule::*;
    let mut out = vec![];
    if v.is_empty() {
        return out;
    }
    let rmin = std_::rmin(c.v, c.emax);
    let mut add = |s0, s1, rule, values: &[f64], reference| {
        out.push(Issue { s0, s1, severity: Severity::Warning, rule, values: values.to_vec(), reference })
    };
    for &(s0, s1, e) in h {
        let Horizontal::Curve { r, .. } = e else { continue };
        if r > 1.5 * rmin {
            continue;
        }
        for &(q0, q1, q) in v {
            let Vertical::Curve { g1, g2 } = q else { continue };
            let (mid, length) = ((q0 + q1) / 2.0, q1 - q0);
            let near_top = s0 >= q0 - 10.0 && s0 <= mid + 0.25 * length;
            if near_top || (s0 - q0).abs() < (0.25 * length).max(30.0) {
                let rule = match (g2 < g1, near_top) {
                    (true, true) => CurveAtCrestTop,
                    (true, false) => CurveAtCrestStart,
                    (false, true) => CurveAtSagBottom,
                    (false, false) => CurveAtSagStart,
                };
                add(s0.min(q0), s0.max(mid), rule, &[r], "Bölüm 3.4 madde 2");
                break;
            }
        }
        // kurptan önceki ve sonraki 300 m'nin ortalama eğimi
        const BACK: f64 = 300.0;
        let into = (z(s0) - z((s0 - BACK).max(0.0))) / BACK.min(s0.max(1.0));
        let out_of = (z((s1 + BACK).min(end)) - z(s1)) / BACK.min((end - s1).max(1.0));
        let steep = (c.max_grade - 1.0) / 100.0;
        let values = [r, 100.0 * (-into).max(out_of)];
        if into <= -steep {
            add((s0 - BACK).max(0.0), s1, CurveAfterDescent, &values, "Bölüm 3.4 madde 2, 3.3.6 madde 6");
        } else if out_of >= steep {
            add(s0, (s1 + BACK).min(end), CurveAfterDescentBack, &values, "Bölüm 3.4 madde 2, 3.3.6 madde 6");
        }
    }
    out
}

/// Bulgular yol boyunca, aynı yerde ağır olan önce.
pub fn sort(issues: &mut [Issue]) {
    issues.sort_by(|a, b| a.s0.total_cmp(&b.s0).then(b.severity.cmp(&a.severity)));
}

/// Sağlanan ana koşul: `rule`, çiğnenseydi çıkacak bulgu; değerler en kritik eleman ve sınırı.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Passed {
    pub rule: Rule,
    pub values: Vec<f64>,
}

/// Yarıçap (R, asgari), klotoid (A, R; en küçük yarıçaplı daireninki), eğim (%, azami), tepe ve dere kurbu (K, asgari).
/// `issues`: [`check`]'in bulguları; orada geçen kural sağlanmış sayılmaz.
pub fn passed(d: &Design, issues: &[Issue]) -> Vec<Passed> {
    let v = d.used.speed;
    let (h, w) = elements(d);
    let mut out = vec![];
    let mut add = |rule: Rule, values: Option<Vec<f64>>| {
        if let Some(values) = values.filter(|_| issues.iter().all(|i| i.rule != rule)) {
            out.push(Passed { rule, values });
        }
    };
    let least = |a: Option<f64>, b: f64| Some(a.map_or(b, |a: f64| a.min(b)));
    let curves = || h.iter().filter_map(|e| if let Horizontal::Curve { r, ls1, ls2, .. } = e.2 { Some((r, ls1, ls2)) } else { None });
    add(Rule::RadiusSmall, curves().map(|c| c.0).fold(None, least).map(|r| vec![r, std_::rmin(v, d.used.emax)]));
    let spirals = curves().flat_map(|(r, a, b)| [(r, a), (r, b)]).filter(|c| c.1 > 0.0);
    add(Rule::SpiralParameter, spirals.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(r, l)| vec![(r * l).sqrt(), r]));
    let grade = w.iter().filter_map(|e| if let Vertical::Grade(g) = e.2 { Some(g.abs() * 100.0) } else { None });
    add(Rule::GradeSteep, grade.reduce(f64::max).map(|g| vec![g, d.used.max_grade]));
    for (crest, rule, table) in [(true, Rule::CrestSharp, &std_::K_CREST), (false, Rule::SagSharp, &std_::K_SAG)] {
        let k = w.iter().filter_map(|e| match e.2 {
            Vertical::Curve { g1, g2 } if (g2 < g1) == crest => Some((e.1 - e.0) / ((g2 - g1).abs() * 100.0)),
            _ => None,
        });
        add(rule, k.fold(None, least).map(|k| vec![k, at(table, v)]));
    }
    out
}

/// Tasarımın yatay ve düşey elemanları.
pub(crate) fn elements(d: &Design) -> (Vec<Span<Horizontal>>, Vec<Span<Vertical>>) {
    let (a, p) = (&d.alignment, &d.profile);
    let mut h: Vec<Span<Horizontal>> = vec![];
    let mut end = 0.0;
    let curve = |s: f64| a.curves.iter().find(|c| (c.ts - s).abs() < 1e-6);
    for s in a.main_points() {
        if s < end {
            continue;
        }
        if s - end > 0.5 {
            h.push((end, s, Horizontal::Tangent));
        }
        end = s;
        if let Some(c) = curve(s) {
            let (delta, dir) = (std_::degrees(c.delta), c.dir as i32);
            if c.compound() {
                // iki daire, kurbun bütün boyuyla: kurp boyu ve sapma kuralları parçaya değil kurba bakar; ara klotoid kurpla
                // aliyman arasında olmadığından klotoid kurallarına girmez
                h.push((c.ts, c.st, Horizontal::Curve { r: c.r, ls1: c.ls, ls2: 0.0, delta, dir }));
                h.push((c.ts, c.st, Horizontal::Curve { r: c.r2, ls1: 0.0, ls2: c.ls2, delta, dir }));
            } else {
                h.push((c.ts, c.st, Horizontal::Curve { r: c.r, ls1: c.ls, ls2: c.ls2, delta, dir }));
            }
            end = c.st;
        } else if s > 0.0 && s < a.length {
            let (q, r) = (a.at(s - 1e-6).u, a.at(s + 1e-6).u);
            let turn = pegax_geom::math::atan2(q[0] * r[1] - q[1] * r[0], q[0] * r[0] + q[1] * r[1]);
            if turn.abs() > 1e-3 {
                h.push((s, s, Horizontal::Break { delta: std_::degrees(turn.abs()) }));
            }
        }
    }
    // yolun dışında kalan eğimler sayılmaz
    let mut v: Vec<Span<Vertical>> = vec![];
    let mut end = 0.0;
    let grade = |a: f64, b: f64, i: usize| (b - a > 1.0).then(|| (a, b, Vertical::Grade(p.grade(i))));
    let last = p.pvis.len() - 1;
    for i in 1..last {
        let [s0, s1] = p.curve_ends(i);
        let (g1, g2) = (p.grade(i - 1), p.grade(i));
        if s1 < 0.0 || s0 > a.length {
            continue;
        }
        v.extend(grade(end, s0, i - 1));
        // şartnamede %0,5'ten küçük eğim farkı düşey kurp sayılmaz
        if (g2 - g1).abs() >= 0.005 {
            v.push((s0, s1, Vertical::Curve { g1, g2 }));
        }
        end = s1;
    }
    let i = (0..last).rev().find(|i| p.pvis[*i].s < a.length).unwrap_or(0);
    v.extend(grade(end, a.length, i));
    (h, v)
}

/// Tasarımın elemanlarını denetler; bulgular yol boyunca, aynı yerde ağır olan önce.
pub fn check(d: &Design) -> Vec<Issue> {
    let (u, a, p) = (&d.used, &d.alignment, &d.profile);
    let lane = u.lanes / if d.class.divided { 2.0 } else { 1.0 };
    let c = Context { class: d.class, v: u.speed, emax: u.emax, max_grade: u.max_grade, lane, vehicle: "WB-12" };
    let (h, v) = elements(d);
    let mut out = horizontal(&c, &h);
    out.extend(coordination(&c, &h, &v, |s| p.z(s), a.length));
    // iki dairenin birbirine uzaklığı yoktur; ortak bulguları bir kez yazılır
    out.retain(|i| i.s0 <= i.s1);
    let mut seen: Vec<Issue> = vec![];
    out.retain(|i| !seen.contains(i) && (seen.push(i.clone()), true).1);
    out.extend(vertical(&c, &v));
    for ([s0, s1], e, need) in d.given_banking() {
        let mut add =
            |severity, rule, limit| out.push(Issue { s0, s1, severity, rule, values: vec![e, limit], reference: "Tablo 3-12–3-14" });
        if e > u.emax + 0.01 {
            add(Severity::Warning, Rule::SuperelevationHigh, u.emax);
        } else if e < need - 0.05 && need > u.crossfall {
            add(Severity::Warning, Rule::SuperelevationLow, need);
        }
    }
    sort(&mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alignment::Pi;
    use crate::profile::Pvi;
    use crate::road::Road;

    fn rules(pis: &[(f64, f64, Option<f64>, Option<f64>)], pvis: &[(f64, f64, Option<f64>)]) -> Vec<Rule> {
        let r = Road {
            pis: pis.iter().map(|p| Pi { x: p.0, y: p.1, r: p.2, ls: p.3, ls2: None, ..Default::default() }).collect(),
            pvis: pvis.iter().map(|p| Pvi { s: p.0, z: p.1, l: p.2, ..Default::default() }).collect(),
            speed: Some(70.0),
            ..Default::default()
        };
        check(&Design::new(&r, |_| vec![]).unwrap()).into_iter().map(|i| i.rule).collect()
    }

    /// İki daireli kurpta her daireye kendi yarıçapıyla bakılır; ortak bulgu bir kez çıkar, daireler arası aliyman aranmaz.
    #[test]
    fn both_circles_of_a_curve_are_checked() {
        let find = |r: f64, r2: f64| {
            let mut pis: Vec<Pi> = [(0.0, 0.0), (500.0, 0.0), (900.0, 300.0)].map(|p| Pi { x: p.0, y: p.1, ..Default::default() }).into();
            pis[1] = Pi { r: Some(r), r2: Some(r2), ls: Some(0.0), lm: Some(20.0), ..pis[1] };
            let pvis =
                vec![Pvi { s: 0.0, z: 100.0, l: None, ..Default::default() }, Pvi { s: 900.0, z: 110.0, l: None, ..Default::default() }];
            let v = check(&Design::new(&Road { pis, pvis, speed: Some(70.0), ..Default::default() }, |_| vec![]).unwrap());
            assert!(v.iter().all(|i| i.s0 <= i.s1), "{v:?}");
            assert!(v.iter().enumerate().all(|(k, i)| !v[..k].contains(i)), "{v:?}");
            v.iter().filter(|i| i.rule == Rule::RadiusSmall).map(|i| i.values[0]).collect::<Vec<_>>()
        };
        assert_eq!((find(400.0, 100.0), find(100.0, 400.0), find(400.0, 300.0)), (vec![100.0], vec![100.0], vec![]));
        assert_eq!(find(100.0, 90.0).len(), 2);
    }

    #[test]
    fn suggested_values_pass_and_bad_ones_are_named() {
        let mid = |r, ls| [(0.0, 0.0, None, None), (500.0, 0.0, r, ls), (900.0, 300.0, None, None)];
        let flat = [(0.0, 100.0, None), (900.0, 110.0, None)];
        assert_eq!(rules(&mid(None, None), &flat), [Rule::Widening]);
        assert!(rules(&mid(Some(100.0), Some(0.0)), &flat).starts_with(&[Rule::RadiusSmall]));
        assert!(rules(&mid(Some(200.0), Some(0.0)), &flat).contains(&Rule::NoSpiral));
        assert_eq!(rules(&mid(Some(0.0), None), &flat), [Rule::Break]);
        let hill = |l| [(0.0, 100.0, None), (400.0, 128.0, l), (900.0, 103.0, None)];
        assert_eq!(rules(&mid(None, None), &hill(None)), [Rule::CurveAtCrestTop, Rule::NoPassing, Rule::Widening]);
        assert!(rules(&mid(None, None), &hill(Some(30.0))).contains(&Rule::CrestSharp));
        assert!(rules(&mid(None, None), &[(0.0, 100.0, None), (900.0, 200.0, None)]).contains(&Rule::GradeSteep));
        assert!(rules(&mid(None, None), &[(0.0, 100.0, None), (900.0, 101.0, None)]).contains(&Rule::GradeFlat));
    }

    /// Elle: R = 350, Ls = 90 → A = √31500 = 177,48; %2 çıkış, %−1 iniş, L = 150 → K = 50. Çiğnenen kural sağlananlarda yoktur.
    #[test]
    fn passed_rules_carry_the_critical_values() {
        let find = |r: f64, l: f64| {
            let mut pis: Vec<Pi> = [(0.0, 0.0), (500.0, 0.0), (900.0, 300.0)].map(|p| Pi { x: p.0, y: p.1, ..Default::default() }).into();
            pis[1] = Pi { r: Some(r), ls: Some(r.min(270.0) / 3.0), ..pis[1] };
            let pvis = [(0.0, 100.0, None), (400.0, 108.0, Some(l)), (900.0, 103.0, None)]
                .map(|p| Pvi { s: p.0, z: p.1, l: p.2, ..Default::default() })
                .into();
            let d = Design::new(&Road { pis, pvis, speed: Some(70.0), emax: Some(8.0), ..Default::default() }, |_| vec![]).unwrap();
            passed(&d, &check(&d))
        };
        let v = find(350.0, 150.0);
        assert_eq!(
            v.iter().map(|p| p.rule).collect::<Vec<_>>(),
            [Rule::RadiusSmall, Rule::SpiralParameter, Rule::GradeSteep, Rule::CrestSharp]
        );
        assert_eq!(v[0].values, [350.0, 170.0]);
        assert!((v[1].values[0] - 177.482_393_492_988_5).abs() < 1e-9 && v[1].values[1] == 350.0);
        assert!((v[2].values[0] - 2.0).abs() < 1e-9);
        assert!((v[3].values[0] - 50.0).abs() < 1e-9 && v[3].values[1] == 21.0);
        let bad: Vec<_> = find(100.0, 30.0).iter().map(|p| p.rule).collect();
        assert!(!bad.contains(&Rule::RadiusSmall) && !bad.contains(&Rule::CrestSharp), "{bad:?}");
    }
}

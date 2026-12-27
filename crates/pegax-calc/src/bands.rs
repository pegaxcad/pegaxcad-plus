//! Boy kesitin altındaki uygunluk bantları: yatay kurp, dever, düşey kurp, duruş görüşü, su akışı. Renk [`crate::check`]'in
//! bulgularındandır; kendi kuralı yoktur. Düzeltme önerisi yalnız ölçüsü kuraldan doğrudan çıkan hatalarda verilir.

use crate::check::{elements, Horizontal, Issue, Rule, Severity, Vertical};
use crate::road::Design;
use crate::standard::{at, rmin, K_CREST, K_SAG};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Band {
    Curve,
    Superelevation,
    Vertical,
    Sight,
    Water,
}
pub const BANDS: [Band; 5] = [Band::Curve, Band::Superelevation, Band::Vertical, Band::Sight, Band::Water];

/// Hatayı kaldıran ölçü.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Fix {
    /// `pvi`. düşey some noktasının kurp boyu; `z` sırası kullanılan noktalarındır ([`crate::profile::Profile::pvis`])
    Length { pvi: usize, l: f64 },
    /// `pi`. some noktasının yarıçapı
    Radius { pi: usize, r: f64 },
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cell {
    pub s0: f64,
    pub s1: f64,
    /// bulgu yoksa boş
    pub severity: Option<Severity>,
    /// [`Issue`] sıraları, ağırı önce
    pub issues: Vec<usize>,
    /// yatayda R, deverde %, düşeyde K (düz eğimde %), suda boyuna eğim %
    pub value: Option<f64>,
    pub fix: Option<Fix>,
}

fn band(r: Rule) -> Band {
    use Rule::*;
    match r {
        SuperelevationLow | SuperelevationHigh => Band::Superelevation,
        GradeSteep
        | CrestSharp
        | SagSharp
        | CrestShort
        | SagShort
        | CurveAtCrestStart
        | CurveAtCrestTop
        | CurveAtSagStart
        | CurveAtSagBottom
        | CurveAfterDescent
        | CurveAfterDescentBack => Band::Vertical,
        SightAhead | SightBack | NoPassing => Band::Sight,
        GradeFlat => Band::Water,
        _ => Band::Curve,
    }
}
/// 5'in katına yukarı.
fn round(v: f64) -> f64 {
    (v / 5.0 - 1e-9).ceil() * 5.0
}

/// K hatasını kaldıran en kısa, 5 m'ye yuvarlanmış kurp boyu; asgari boy (0,6 V) da sağlanır.
pub fn curve_length(v: f64, g1: f64, g2: f64) -> f64 {
    round((at(if g2 < g1 { &K_CREST } else { &K_SAG }, v) * (g2 - g1).abs() * 100.0).max(0.6 * v))
}

pub fn bands(d: &Design, issues: &[Issue]) -> Vec<(Band, Vec<Cell>)> {
    let end = d.alignment.length;
    let (h, w) = elements(d);
    let v = d.used.speed;
    let cell = |s0: f64, s1: f64, value| Cell { s0, s1, severity: None, issues: vec![], value, fix: None };
    let rates = d.curve_rates();
    BANDS
        .iter()
        .map(|b| {
            let mut out: Vec<Cell> = match b {
                Band::Curve => h
                    .iter()
                    .map(|e| match e.2 {
                        Horizontal::Curve { r, .. } => cell(e.0, e.1, Some(r)),
                        _ => cell(e.0, e.1, None),
                    })
                    .collect(),
                Band::Superelevation => d.alignment.curves.iter().zip(&rates).map(|(c, r)| cell(c.ts, c.st, Some(r[0]))).collect(),
                Band::Vertical => w
                    .iter()
                    .map(|e| match e.2 {
                        Vertical::Grade(g) => cell(e.0, e.1, Some(g * 100.0)),
                        Vertical::Curve { g1, g2 } => cell(e.0, e.1, Some((e.1 - e.0) / ((g2 - g1).abs() * 100.0))),
                    })
                    .collect(),
                Band::Sight => vec![cell(0.0, end, None)],
                Band::Water => w
                    .iter()
                    .map(|e| match e.2 {
                        Vertical::Grade(g) => cell(e.0, e.1, Some(g * 100.0)),
                        Vertical::Curve { .. } => cell(e.0, e.1, None),
                    })
                    .collect(),
            };
            for (i, issue) in issues.iter().enumerate().filter(|i| band(i.1.rule) == *b) {
                let fix = match issue.rule {
                    Rule::CrestSharp | Rule::SagSharp => d.profile.pvis.iter().enumerate().find_map(|(k, _)| {
                        let last = d.profile.pvis.len() - 1;
                        let on = k > 0 && k < last && (d.profile.curve_ends(k)[0] - issue.s0).abs() < 1e-6;
                        on.then(|| Fix::Length { pvi: k, l: curve_length(v, d.profile.grade(k - 1), d.profile.grade(k)) })
                    }),
                    Rule::RadiusSmall => d
                        .alignment
                        .curves
                        .iter()
                        .find(|c| (c.ts - issue.s0).abs() < 1e-6 && !c.compound())
                        .map(|c| Fix::Radius { pi: c.at, r: round(rmin(v, d.used.emax)) }),
                    _ => None,
                };
                let same = out.iter_mut().find(|c| (c.s0 - issue.s0).abs() < 1e-6 && (c.s1 - issue.s1).abs() < 1e-6);
                let c = match same {
                    Some(c) => c,
                    None => {
                        out.push(cell(issue.s0, issue.s1, None));
                        out.last_mut().expect("yeni eklendi")
                    }
                };
                c.issues.push(i);
                c.severity = c.severity.max(Some(issue.severity));
                c.fix = c.fix.or(fix);
            }
            // aynı bantta ağır olan üstte çizilir
            out.sort_by(|a, b| a.severity.cmp(&b.severity).then(a.s0.total_cmp(&b.s0)));
            out.iter_mut().for_each(|c| c.issues.sort_by_key(|i| std::cmp::Reverse(issues[*i].severity)));
            (*b, out)
        })
        .collect()
}

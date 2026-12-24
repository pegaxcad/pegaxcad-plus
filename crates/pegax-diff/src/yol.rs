//! Yol hakemi (`referans/src/Yol.kt`): KGM değerleri ve geometri kuralları, aynı girdiyle bit bit.

use crate::koordinat::Check;
use pegax_calc::check::{self, Context, Horizontal, Issue, Span, Vertical};
use pegax_calc::standard::{self as std_, at};
use std::path::Path;

/// Bir sınama yolunun toplanan elemanları ve hakemin sonuçları.
#[derive(Default)]
struct Case<'a> {
    head: Vec<&'a str>,
    h: Vec<Span<Horizontal>>,
    v: Vec<Span<Vertical>>,
    values: Vec<Vec<&'a str>>,
    issues: Vec<Vec<&'a str>>,
}

/// Kuralların başlıklarında geçen sabitler.
const CONSTANTS: [f64; 4] = [0.5, 0.6, 20.0, 70.0];

/// Başlıktaki yuvarlanmış her sayı, bulgunun değerlerinden biri (ya da sabit) mi?
fn title_agrees(title: &str, vehicle: &str, values: &[f64]) -> bool {
    let text = title.replace(vehicle, "").replace(',', ".");
    let numbers = text.split(|c: char| !c.is_ascii_digit() && c != '.').map(|n| n.trim_matches('.')).filter(|n| !n.is_empty());
    numbers.into_iter().all(|n| {
        let digits = n.split_once('.').map_or(0, |d| d.1.len()) as i32;
        let n: f64 = n.parse().unwrap_or(f64::NAN);
        values.iter().any(|v| (v - n).abs() <= 0.5 * 10f64.powi(-digits) + 1e-9) || CONSTANTS.contains(&n)
    })
}

fn finish(c: &mut Check, k: &Case) -> usize {
    let x = |s: &str| s.parse::<f64>().unwrap_or(f64::NAN);
    let class = std_::class(k.head[1]);
    let t: usize = k.head[2].parse().unwrap_or(0);
    let ctx =
        Context { class, v: x(k.head[3]), emax: x(k.head[4]), max_grade: class.max_grade[t], lane: class.lane[t], vehicle: k.head[5] };
    let line = k.head.join("|");
    let radii = k.h.iter().filter_map(|e| if let Horizontal::Curve { r, .. } = e.2 { Some(r) } else { None });
    for (r, want) in radii.zip(&k.values) {
        let v = check::curve_values(&ctx, r);
        for (i, (what, got)) in [
            ("dever", v.e),
            ("durum", v.state as usize as f64),
            ("Lr", v.lr),
            ("genişletme", v.widening),
            ("açıklık", v.lateral),
            ("hız", v.safe_speed),
        ]
        .into_iter()
        .enumerate()
        {
            c.num(&line, what, want[1 + i], got);
        }
    }
    let mut got: Vec<Issue> = check::horizontal(&ctx, &k.h);
    got.extend(check::vertical(&ctx, &k.v));
    c.num(&line, "bulgu sayısı", &k.issues.len().to_string(), got.len() as f64);
    for (w, g) in k.issues.iter().zip(&got) {
        c.num(&line, "başı", w[1], g.s0);
        c.num(&line, "sonu", w[2], g.s1);
        c.num(&line, "ağırlık", w[3], g.severity as usize as f64);
        c.text(&line, "kaynak", w[4], &g.reference);
        c.values += 1;
        if !title_agrees(w[5], k.head[5], &g.values) {
            c.fail(&line, "başlık", w[5], &format!("{:?} {:?}", g.rule, g.values));
        }
    }
    got.len()
}

pub fn compare(path: &Path) -> Result<bool, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut c = Check::default();
    let mut k = Case::default();
    let (mut roads, mut issues) = (0, 0);
    for l in text.lines() {
        let f: Vec<&str> = l.split('|').collect();
        let x = |k: usize| f[k].parse::<f64>().unwrap_or(f64::NAN);
        match f[0] {
            "tablo" => {
                let v = x(1);
                let tables = [
                    &std_::DGM,
                    &std_::GGM,
                    &std_::FMAX,
                    &std_::LMIN_CURVE,
                    &std_::RMAX_SPIRAL,
                    &std_::DELTA_G,
                    &std_::K_CREST,
                    &std_::K_SAG,
                    &std_::K_CREST_GGM,
                    &std_::V_RUN,
                ];
                let got = tables.map(|t| at(t, v)).into_iter().chain([4.0, 6.0, 8.0].map(|e| std_::rmin(v, e)));
                got.enumerate().for_each(|(i, g)| c.num(l, "tablo", f[2 + i], g));
            }
            "dgm" => c.num(l, "dgm", f[3], std_::dgm(x(1), x(2))),
            "kurp" => {
                let (v, r, en, lanes) = (x(1), x(2), x(4), x(5));
                let (e, state) = std_::superelevation(v, r, x(3), en);
                let lr = std_::lr(v, e, lanes, 3.5);
                let got = [
                    e,
                    state as usize as f64,
                    lr,
                    std_::lt(lr, e, en),
                    std_::lr_on_tangent(v, lanes),
                    std_::ls_min(v, r),
                    std_::ls_max(r),
                    std_::lateral_clearance(r, std_::dgm(v, 0.0)),
                ];
                got.into_iter().enumerate().for_each(|(i, g)| c.num(l, "kurp", f[6 + i], g));
                c.num(l, "genişletme", f[17], std_::widening(r, v, x(14), f[15], x(16) as u32));
            }
            "sinif" => {
                let (s, t) = (std_::class(f[1]), x(2) as usize);
                c.text(l, "sınıf", f[1], &s.id);
                c.text(l, "bölünmüş", f[3], &s.divided);
                let got = [s.emax, s.speeds[t][0], s.speeds[t][1], s.max_grade[t], s.lane[t], s.shoulder[t], s.platform[t]];
                got.into_iter().enumerate().for_each(|(i, g)| c.num(l, "sınıf", f[4 + i], g));
            }
            "yol" => k = Case { head: f, ..Default::default() },
            "yatay" => {
                let e = match f[1] {
                    "0" => Horizontal::Tangent,
                    "1" => Horizontal::Curve { r: x(4), ls1: x(5), ls2: x(6), delta: x(7), dir: x(8) as i32 },
                    _ => Horizontal::Break { delta: x(7) },
                };
                k.h.push((x(2), x(3), e));
            }
            "dusey" => {
                let e = if f[1] == "0" { Vertical::Grade(x(4)) } else { Vertical::Curve { g1: x(4), g2: x(5) } };
                k.v.push((x(2), x(3), e));
            }
            "deger" => k.values.push(f),
            "bulgu" => k.issues.push(f),
            "bitti" => {
                roads += 1;
                issues += finish(&mut c, &k);
            }
            other => return Err(format!("bilinmeyen satır: {other}")),
        }
    }
    let ok = c.differences == 0 && c.values > 0;
    let mark = if ok { "✓" } else { "✗" };
    println!("{mark} yol: {roads} yol, {issues} bulgu, {} değer bit bit karşılaştırıldı, {} fark", c.values, c.differences);
    Ok(ok)
}

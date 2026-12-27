//! Şev kuralları: zemin tabakası, yükseklik, km ve yana göre şev, basamak ve palye; sınırı aşan yanda istinat duvarı.
//! Yol ve kazı aynı kuralları kullanır. Şev yatay/düşeydir (`2` = 2:1 yatık, `1/3` = 1:3 dik).

use crate::earthwork::{meet, read};
use serde::{Deserialize, Serialize};

type P = [f64; 2];

/// Üst zeminin altındaki tabaka (ör. kaya). Üstü, zeminden sabit derinlikte ya da ayrı bir yüzeydir.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Stratum {
    pub name: String,
    pub depth: f64,
    /// adlı yüzey; verilirse `depth` kullanılmaz
    pub surface: Option<u32>,
}

/// Kural; sıradaki ilk uyan uygulanır. Boş koşul her yere uyar.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SlopeRule {
    pub name: String,
    pub cut: bool,
    /// 0: üst zemin, 1…: `strata` sırası
    pub layer: Option<usize>,
    /// şevin bütün yüksekliği bu aralıkta (alt sınır hariç, üst sınır dahil)
    pub height: [Option<f64>; 2],
    /// istasyon aralığı
    pub km: [Option<f64>; 2],
    /// 0 sol, 1 sağ
    pub side: Option<usize>,
    pub slope: f64,
    /// tabakanın üstünde bırakılan basamak
    pub step: f64,
    /// palye: her bu kadar yükseklikte bir; 0 yok
    pub bench_height: f64,
    pub bench_width: f64,
    pub bench_slope: f64,
}

/// Şevin geçemeyeceği sınır: `s0`–`s1` arasında, eksenden `distance` ötede.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Limit {
    pub s0: f64,
    pub s1: f64,
    pub side: usize,
    pub distance: f64,
}

pub(crate) const STEEPEST: f64 = 0.001;
const MIN_BENCH: f64 = 0.5;

impl SlopeRule {
    fn fits(&self, cut: bool, side: usize, s: f64) -> bool {
        self.cut == cut
            && self.side.is_none_or(|i| i == side)
            && self.km[0].is_none_or(|k| s >= k)
            && self.km[1].is_none_or(|k| s <= k)
    }
    fn high(&self, h: f64) -> bool {
        self.height[0].is_none_or(|a| h > a) && self.height[1].is_none_or(|b| h <= b)
    }
    fn bench(&self) -> [f64; 2] {
        let h = if self.bench_height > 0.0 { self.bench_height.max(MIN_BENCH) } else { 0.0 };
        [h, if self.bench_width > 0.0 { self.bench_width.max(MIN_BENCH) } else { 3.0 }]
    }
}

/// Şevin `from`'dan `reach`'e kadarki noktaları; `up`: yükselen kazı şevi. Her `height`'ta `width` genişliğinde palye; dönen, palyelerin iç ve dış kenarları.
pub(crate) fn slope(path: &mut Vec<P>, reach: f64, up: f64, m: f64, [height, width]: P, tilt: f64) -> Vec<[P; 2]> {
    let mut benches = vec![];
    let [mut x, mut z] = path[path.len() - 1];
    while height > 0.0 && x + height * m < reach {
        (x, z) = (x + height * m, z + up * height);
        let near = [x, z];
        // eğim aşağıya: kazıda dışarı doğru yükselir, dolguda alçalır
        (x, z) = (x + width, z + up * width * tilt / 100.0);
        path.extend([near, [x, z]]);
        benches.push([near, [x, z]]);
    }
    if x < reach {
        path.push([reach, z + up * (reach - x) / m]);
    }
    benches
}

/// Şevin çizgisi, başladığı noktadan `reach`'e; zeminle buluştuğu yer `toe`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Walk {
    pub path: Vec<P>,
    pub benches: Vec<[P; 2]>,
    /// uygulanan kuralların sırası, içten dışa
    pub rules: Vec<usize>,
    pub toe: Option<P>,
    /// istinat duvarının yüksekliği
    pub wall: f64,
}

/// Şevin yeri: hangi yan, hangi istasyon, kazı mı.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub cut: bool,
    pub side: usize,
    pub s: f64,
}

/// `from`'dan dışarı, kurallara göre zemine kadar. `tops`: tabakaların üst çizgileri, yukarıdan aşağı; bütün çizgiler dışarı artandır.
pub fn walk(rules: &[SlopeRule], at: Place, ground: &[P], tops: &[Vec<P>], from: P, reach: f64, wall: f64) -> Walk {
    let on: Vec<(usize, &SlopeRule)> = rules.iter().enumerate().filter(|r| r.1.fits(at.cut, at.side, at.s)).collect();
    let mut steps: Vec<f64> = on.iter().flat_map(|r| r.1.height).flatten().filter(|h| *h > 0.0 && h.is_finite()).collect();
    steps.sort_by(f64::total_cmp);
    steps.dedup();
    steps.push(f64::INFINITY);
    let mut low = 0.0;
    let mut out = Walk::default();
    for top in steps {
        // sınıfın içinden bir yükseklik; sonuç da o sınıfa düşerse kabul
        let h = if top.is_finite() { (low + top) / 2.0 } else { low + 1.0 };
        let fit: Vec<(usize, &SlopeRule)> = on.iter().filter(|r| r.1.high(h)).copied().collect();
        out = one(&fit, at.cut, ground, tops, from, reach, wall);
        if out.toe.is_some_and(|t| (t[1] - from[1]).abs() <= top) {
            break;
        }
        low = top;
    }
    out
}

fn one(rules: &[(usize, &SlopeRule)], cut: bool, ground: &[P], tops: &[Vec<P>], from: P, reach: f64, wall: f64) -> Walk {
    let up = if cut { 1.0 } else { -1.0 };
    let mut out = Walk { path: vec![from], wall, ..Default::default() };
    if wall > 0.0 {
        out.path.push([from[0], from[1] + up * wall]);
    }
    let start = out.path[out.path.len() - 1];
    let mut layer = if cut { tops.iter().take_while(|t| start[1] < read(t, start[0], start[0])).count() } else { 0 };
    let plain = SlopeRule { slope: 1.5, ..Default::default() };
    loop {
        let rule = rules.iter().find(|r| r.1.layer.is_none_or(|l| l == layer)).copied();
        let (index, r) = rule.map_or((None, &plain), |r| (Some(r.0), r.1));
        let begin = out.path.len() - 1;
        let benches = slope(&mut out.path, reach, up, r.slope.max(STEEPEST), r.bench(), r.bench_slope.clamp(-50.0, 50.0));
        out.rules.extend(index.filter(|i| out.rules.last() != Some(i)));
        let toe = meet(ground, &out.path[begin..], cut);
        let edge = if layer > 0 { meet(&tops[layer - 1], &out.path[begin..], true) } else { None };
        match edge.filter(|e| toe.is_none_or(|t| e[0] < t[0])) {
            Some(e) => {
                let keep = out.path[begin..].iter().take_while(|p| p[0] < e[0]).count().max(1);
                out.path.truncate(begin + keep);
                out.benches.extend(benches.into_iter().take_while(|b| b[0][0] < e[0]));
                if out.path[out.path.len() - 1] != e {
                    out.path.push(e);
                }
                if r.step > 0.0 {
                    let far = [e[0] + r.step, e[1]];
                    out.path.push(far);
                    out.benches.push([e, far]);
                    if let Some(t) = meet(ground, &[e, far], cut) {
                        out.toe = Some(t);
                        return out;
                    }
                }
                layer -= 1;
            }
            None => {
                out.benches.extend(benches);
                out.toe = toe;
                return out;
            }
        }
    }
}

/// [`walk`]; ucu `limit`'i aşarsa sığana kadar `step` adımla yükselen duvar (`most` yükseklikle sınırlı).
#[allow(clippy::too_many_arguments)]
pub fn walled(rules: &[SlopeRule], at: Place, ground: &[P], tops: &[Vec<P>], from: P, reach: f64, limit: Option<f64>, [step, most]: P) -> Walk {
    let out = walk(rules, at, ground, tops, from, reach, 0.0);
    let past = |w: &Walk| limit.is_some_and(|l| w.toe.is_none_or(|t| t[0] > l + 1e-9));
    if !past(&out) || step <= 0.0 {
        return out;
    }
    let room = (read(ground, from[0], from[0]) - from[1]).abs();
    let mut best = out;
    let mut h = step;
    while h <= most + 1e-9 {
        best = walk(rules, at, ground, tops, from, reach, h.min(room));
        if !past(&best) || h >= room {
            break;
        }
        h += step;
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUT: Place = Place { cut: true, side: 1, s: 0.0 };
    fn rock() -> Vec<SlopeRule> {
        let r = |layer, slope, step| SlopeRule { cut: true, layer: Some(layer), slope, step, ..Default::default() };
        vec![r(1, 0.5, 2.0), r(0, 1.0, 0.0)]
    }

    /// Düz zemin +10, kaya üstü +6: kayada 0,5·6 = 3 m, basamak 2 m, toprakta 4 m.
    #[test]
    fn rock_step_and_soil() {
        let g = [[-100.0, 10.0], [100.0, 10.0]];
        let top = vec![vec![[-100.0, 6.0], [100.0, 6.0]]];
        let w = walk(&rock(), CUT, &g, &top, [5.0, 0.0], 100.0, 0.0);
        assert_eq!(w.toe, Some([14.0, 10.0]));
        assert_eq!((&w.path[..4], &w.rules[..]), (&[[5.0, 0.0], [8.0, 6.0], [10.0, 6.0], [100.0, 96.0]][..], &[0, 1][..]));
        // sınır 12: kaya duvarı 0,5 adımla; h duvarda uç 14 − h/2, h = 4
        let w = walled(&rock(), CUT, &g, &top, [5.0, 0.0], 100.0, Some(12.0), [0.5, 8.0]);
        assert_eq!((w.wall, w.toe), (4.0, Some([12.0, 10.0])));
        // hiç sığmıyorsa en yüksek duvar
        assert_eq!(walled(&rock(), CUT, &g, &top, [5.0, 0.0], 100.0, Some(5.0), [0.5, 8.0]).wall, 8.0);
        // zeminden yüksek duvar yapılmaz
        assert_eq!(walled(&rock(), CUT, &g, &top, [5.0, 7.0], 100.0, Some(5.0), [2.0, 8.0]).wall, 3.0);
    }

    /// Dolgu 3 m'ye kadar 2:1, yükseği 1,5:1.
    #[test]
    fn height_chooses_the_rule() {
        let r = |height, slope| SlopeRule { height, slope, ..Default::default() };
        let rules = [r([None, Some(3.0)], 2.0), r([Some(3.0), None], 1.5)];
        let g = [[-100.0, 0.0], [100.0, 0.0]];
        let at = Place { cut: false, ..CUT };
        let toe = |z: f64| walk(&rules, at, &g, &[], [0.0, z], 90.0, 0.0).toe.unwrap()[0];
        assert_eq!((toe(3.0), toe(4.0)), (6.0, 6.0));
        // km ve yan koşulu
        let far = [SlopeRule { km: [Some(100.0), None], side: Some(0), slope: 9.0, ..Default::default() }, r([None, None], 1.0)];
        let at = |side, s| walk(&far, Place { cut: false, side, s }, &g, &[], [0.0, 1.0], 90.0, 0.0).rules[0];
        assert_eq!([at(0, 50.0), at(0, 150.0), at(1, 150.0)], [1, 0, 1]);
    }
}

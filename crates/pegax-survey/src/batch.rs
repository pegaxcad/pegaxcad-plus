//! Noktaların toplu işlemleri: sırayla uygulanan adımlar, eski ve yeni değer yan yana. Kotsuz nokta hiçbir işlemde 0 sayılmaz.

use crate::{distance, P2};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Nokta: `at` [Y (doğu), X (kuzey)].
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Row {
    pub name: String,
    pub at: P2,
    pub z: Option<f64>,
    pub code: String,
}

/// Numaralama sırası.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Order {
    #[default]
    List,
    /// kuzeyden güneye
    North,
    /// batıdan doğuya
    West,
    /// kuzeybatıdaki noktadan başlayıp hep en yakın komşuya
    Nearest,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Step {
    /// Y ile X yer değiştirir
    Swap,
    Shift {
        dy: f64,
        dx: f64,
    },
    /// koordinatın virgülden sonraki basamağı
    Round {
        digits: u32,
    },
    Raise {
        dz: f64,
    },
    Level {
        z: f64,
    },
    /// kot, `Context::surface`'ten
    Drape,
    /// kot, `max` uzaklık içindeki tek kot yazısından
    LevelText {
        max: f64,
    },
    Times {
        k: f64,
    },
    /// kotu siler
    Clear,
    Number {
        prefix: String,
        start: u64,
        step: u64,
        width: usize,
        order: Order,
    },
    Affix {
        prefix: String,
        suffix: String,
    },
    Replace {
        find: String,
        to: String,
    },
    /// ad, `max` uzaklık içindeki tek yazıdan
    NameText {
        max: f64,
    },
    Code {
        code: String,
    },
}

/// Adımların noktaların dışından okudukları.
pub struct Context<'a> {
    /// seçilen yüzeyin kotu; dışında `None`
    pub surface: &'a dyn Fn(P2) -> Option<f64>,
    /// çizimdeki yazılar
    pub texts: &'a [(P2, String)],
}

/// Bir adımın sonucu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Count {
    pub changed: usize,
    /// yüzeyin dışında, yanında yazı olmayan ya da kotsuz olduğu için değişmeyen
    pub skipped: usize,
    /// iki aday yazı olduğu için değişmeyen
    pub unsure: usize,
}

/// Adımlar geçerli mi: sayılar sonlu, numara taşmıyor.
pub fn valid(steps: &[Step]) -> bool {
    steps.iter().all(|s| match s {
        Step::Shift { dy, dx } => dy.is_finite() && dx.is_finite(),
        Step::Raise { dz: v } | Step::Level { z: v } | Step::Times { k: v } => v.is_finite(),
        Step::Round { digits } => *digits <= 6,
        Step::LevelText { max } | Step::NameText { max } => max.is_finite() && *max > 0.0,
        Step::Number { step, start, width, .. } => *step > 0 && *width <= 18 && *start < 1 << 60 && *step < 1 << 30,
        Step::Replace { find, .. } => !find.is_empty(),
        _ => true,
    })
}

/// Adımları sırayla uygular.
pub fn run(rows: &mut [Row], steps: &[Step], c: &Context) -> Vec<Count> {
    steps.iter().map(|s| one(rows, s, c)).collect()
}

fn one(rows: &mut [Row], s: &Step, c: &Context) -> Count {
    let mut n = Count::default();
    let mut each = |f: &mut dyn FnMut(&mut Row, &mut Count)| {
        for r in rows.iter_mut() {
            let old = r.clone();
            f(r, &mut n);
            n.changed += usize::from(*r != old);
        }
    };
    /// Kotu olan noktanın kotunu değiştirir.
    fn level(r: &mut Row, n: &mut Count, f: impl Fn(f64) -> f64) {
        match &mut r.z {
            Some(z) => *z = f(*z),
            None => n.skipped += 1,
        }
    }
    match s {
        Step::Swap => each(&mut |r, _| r.at.swap(0, 1)),
        Step::Shift { dy, dx } => each(&mut |r, _| r.at = [r.at[0] + dy, r.at[1] + dx]),
        Step::Round { digits } => {
            let k = 10f64.powi(*digits as i32);
            each(&mut |r, _| r.at = r.at.map(|v| (v * k).round() / k));
        }
        Step::Raise { dz } => each(&mut |r, n| level(r, n, |z| z + dz)),
        Step::Times { k } => each(&mut |r, n| level(r, n, |z| z * k)),
        Step::Level { z } => each(&mut |r, _| r.z = Some(*z)),
        Step::Clear => each(&mut |r, _| r.z = None),
        Step::Drape => each(&mut |r, n| match (c.surface)(r.at) {
            Some(z) => r.z = Some(z),
            None => n.skipped += 1,
        }),
        Step::LevelText { max } => {
            let near = Near::new(c.texts.iter().filter_map(|(p, s)| Some((*p, level_of(s)?))).collect(), *max);
            each(&mut |r, n| match near.only(r.at) {
                Found::One(z) => r.z = Some(*z),
                Found::None => n.skipped += 1,
                Found::Many => n.unsure += 1,
            });
        }
        Step::NameText { max } => {
            // kot yazısı ad sayılmaz
            let names = c.texts.iter().filter(|(_, s)| !s.contains(['.', ',']) || level_of(s).is_none());
            let near = Near::new(names.filter_map(|(p, s)| Some((*p, s.split_whitespace().next()?.to_owned()))).collect(), *max);
            each(&mut |r, n| match near.only(r.at) {
                Found::One(s) => r.name.clone_from(s),
                Found::None => n.skipped += 1,
                Found::Many => n.unsure += 1,
            });
        }
        Step::Affix { prefix, suffix } => each(&mut |r, n| {
            if r.name.is_empty() {
                n.skipped += 1;
            } else {
                r.name = format!("{prefix}{}{suffix}", r.name);
            }
        }),
        Step::Replace { find, to } => each(&mut |r, _| r.name = r.name.replace(&find[..], to)),
        Step::Code { code } => each(&mut |r, _| r.code.clone_from(code)),
        Step::Number { prefix, start, step, width, order } => {
            for (k, i) in sequence(rows, *order).into_iter().enumerate() {
                let name = format!("{prefix}{:0w$}", start + step * k as u64, w = *width);
                n.changed += usize::from(rows[i].name != name);
                rows[i].name = name;
            }
        }
    }
    n
}

/// Yazının tamamı bir sayıysa kot olarak: "924.35", "+924,35", "K:924.35".
pub fn level_of(s: &str) -> Option<f64> {
    let s = s.trim();
    let s = s.strip_prefix(['K', 'k', 'Z', 'z', 'H', 'h']).map_or(s, |r| r.trim_start_matches([':', '=', ' ']));
    crate::number(s)
}

/// Satırların numara sırası.
pub fn sequence(rows: &[Row], order: Order) -> Vec<usize> {
    let mut v: Vec<usize> = (0..rows.len()).collect();
    let by = |a: usize, b: usize, k: usize| rows[a].at[k].total_cmp(&rows[b].at[k]);
    match order {
        Order::List => {}
        Order::North => v.sort_by(|a, b| by(*b, *a, 1).then(by(*a, *b, 0))),
        Order::West => v.sort_by(|a, b| by(*a, *b, 0).then(by(*b, *a, 1))),
        Order::Nearest => return walk(rows),
    }
    v
}

/// Hep en yakın, gezilmemiş noktaya gider; kareli ağda halka halka aranır.
fn walk(rows: &[Row]) -> Vec<usize> {
    let n = rows.len();
    if n < 2 {
        return (0..n).collect();
    }
    let lo = [0, 1].map(|k| rows.iter().map(|r| r.at[k]).fold(f64::INFINITY, f64::min));
    let hi = [0, 1].map(|k| rows.iter().map(|r| r.at[k]).fold(f64::NEG_INFINITY, f64::max));
    let area = (hi[0] - lo[0]).max(1e-3) * (hi[1] - lo[1]).max(1e-3);
    // çok ince alanda da hücre sayısı nokta sayısını aşmasın
    let cell = (area / n as f64).sqrt().max((hi[0] - lo[0]).max(hi[1] - lo[1]) / n as f64).max(1e-6);
    let key = |p: P2| [0, 1].map(|k| ((p[k] - lo[k]) / cell) as i64);
    let size = key(hi);
    let mut cells: HashMap<[i64; 2], Vec<usize>> = HashMap::new();
    rows.iter().enumerate().for_each(|(i, r)| cells.entry(key(r.at)).or_default().push(i));
    let corner = |i: &usize| rows[*i].at[1] - rows[*i].at[0];
    let mut now = (0..n).max_by(|a, b| corner(a).total_cmp(&corner(b)).then(b.cmp(a))).expect("en az iki nokta");
    let mut out = Vec::with_capacity(n);
    loop {
        out.push(now);
        let at = rows[now].at;
        let c = key(at);
        let own = cells.get_mut(&c).expect("noktanın hücresi");
        own.retain(|i| *i != now);
        if own.is_empty() {
            cells.remove(&c);
        }
        if out.len() == n {
            return out;
        }
        let mut best: Option<(f64, usize)> = None;
        let look = |c: [i64; 2], best: &mut Option<(f64, usize)>| {
            for i in cells.get(&c).into_iter().flatten() {
                let d = (distance(at, rows[*i].at), *i);
                if best.is_none_or(|b| d < b) {
                    *best = Some(d);
                }
            }
        };
        // halkalar boş kaldıkça kalan hücrelerin hepsine bakmak daha kısadır
        let mut ring = 0i64;
        while best.is_none_or(|b| b.0 > (ring - 1).max(0) as f64 * cell) && ring <= size[0].max(size[1]) + 1 {
            if (8 * ring) as usize > cells.len() + 8 {
                cells.keys().copied().collect::<Vec<_>>().into_iter().for_each(|k| look(k, &mut best));
                break;
            }
            for a in -ring..=ring {
                for b in if a.abs() == ring { (-ring..=ring).step_by(1) } else { (-ring..=ring).step_by((2 * ring) as usize) } {
                    look([c[0] + a, c[1] + b], &mut best);
                }
            }
            ring += 1;
        }
        now = best.expect("gezilmemiş nokta").1;
    }
}

/// `max` uzaklıktaki yazıları bulan kareli ağ.
struct Near<T> {
    max: f64,
    cells: HashMap<[i64; 2], Vec<(P2, T)>>,
}
enum Found<'a, T> {
    None,
    One(&'a T),
    Many,
}
impl<T: PartialEq> Near<T> {
    fn new(list: Vec<(P2, T)>, max: f64) -> Near<T> {
        let mut cells: HashMap<[i64; 2], Vec<(P2, T)>> = HashMap::new();
        for (p, v) in list {
            cells.entry(p.map(|v| (v / max).floor() as i64)).or_default().push((p, v));
        }
        Near { max, cells }
    }
    /// Uzaklık sınırı içindeki tek aday; aynı değerli ikinci yazı kuşku doğurmaz.
    fn only(&self, p: P2) -> Found<'_, T> {
        let c = p.map(|v| (v / self.max).floor() as i64);
        let mut found = Found::None;
        for k in 0..9 {
            for (q, v) in self.cells.get(&[c[0] + k % 3 - 1, c[1] + k / 3 - 1]).into_iter().flatten() {
                if distance(p, *q) > self.max {
                    continue;
                }
                match found {
                    Found::One(o) if o != v => return Found::Many,
                    _ => found = Found::One(v),
                }
            }
        }
        found
    }
}

/// Adı değişen satırlardan, başka bir satırla ya da `taken` ile (çizimin öteki noktaları) aynı adı alanlar.
pub fn clashes(old: &[Row], new: &[Row], taken: &HashSet<String>) -> Vec<usize> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    new.iter().for_each(|r| *seen.entry(&r.name).or_default() += 1);
    let bad = |i: &usize| {
        let n = &new[*i].name;
        !n.is_empty() && *n != old[*i].name && (seen[&n[..]] > 1 || taken.contains(n))
    };
    (0..new.len()).filter(bad).collect()
}

/// Aynı yerdeki noktalar (`max` içinde): her kümenin ilki dışındakiler.
pub fn doubles(at: &[P2], max: f64) -> Vec<usize> {
    let key = |p: &P2| p.map(|v| (v / max).floor() as i64);
    let mut kept: HashMap<[i64; 2], Vec<P2>> = HashMap::new();
    let mut out = vec![];
    for (i, p) in at.iter().enumerate() {
        let c = key(p);
        // ızgaraya tam sığan uzaklıkta yuvarlama payı
        let near =
            |k: i64| kept.get(&[c[0] + k % 3 - 1, c[1] + k / 3 - 1]).is_some_and(|l| l.iter().any(|q| distance(*p, *q) <= max * 1.000_001));
        if (0..9).any(near) {
            out.push(i);
        } else {
            kept.entry(c).or_default().push(*p);
        }
    }
    out
}

/// Çizgi boyunca `step` aralıkla yerler; baş ve son dahil. Köşenin kotu ([`f64::NAN`] olabilir) doğrusal dağılır.
pub fn along(line: &[[f64; 3]], step: f64) -> Vec<[f64; 3]> {
    if line.len() < 2 || !(step.is_finite() && step > 0.0) {
        return vec![];
    }
    let mut out = vec![line[0]];
    let (mut done, mut next) = (0.0, step);
    for w in line.windows(2) {
        let l = distance([w[0][0], w[0][1]], [w[1][0], w[1][1]]);
        while next < done + l - 1e-6 {
            let t = (next - done) / l;
            out.push([0, 1, 2].map(|k| w[0][k] + (w[1][k] - w[0][k]) * t));
            next += step;
        }
        done += l;
        if (next - done).abs() <= 1e-6 {
            out.push(w[1]);
            next += step;
        }
    }
    let end = line[line.len() - 1];
    let last = out[out.len() - 1];
    if distance([last[0], last[1]], [end[0], end[1]]) > 1e-6 {
        out.push(end);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, y: f64, x: f64, z: Option<f64>) -> Row {
        Row { name: name.into(), at: [y, x], z, code: String::new() }
    }
    fn number(order: Order) -> Step {
        Step::Number { prefix: "P.".into(), start: 101, step: 1, width: 0, order }
    }
    const NO: Context = Context { surface: &|_| None, texts: &[] };

    /// `tasarim/v3/referans/nokta`: Y–X değiştir, ötele, kota ekle, numarala.
    #[test]
    fn reference() {
        let read = |f: &str| {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tasarim/v3/referans/nokta");
            let s = std::fs::read_to_string(dir.join(f)).unwrap();
            s.lines().skip(1).map(|l| l.split(',').map(str::to_owned).collect::<Vec<_>>()).collect::<Vec<_>>()
        };
        let num = |s: &str| s.parse::<f64>().unwrap();
        let mut rows: Vec<Row> = read("ham.csv")
            .iter()
            .map(|c| Row { name: c[0].clone(), at: [num(&c[1]), num(&c[2])], z: Some(num(&c[3])), code: c[4].clone() })
            .collect();
        // sıra: düzeltilmiş koordinatla önce yuvarla(X / 9) büyükten küçüğe, sonra Y
        let key = |r: &Row| ((r.at[0] - 0.085) / 9.0).round();
        rows.sort_by(|a, b| key(b).total_cmp(&key(a)).then(a.at[1].total_cmp(&b.at[1])));
        let old: Vec<String> = rows.iter().map(|r| r.name.clone()).collect();
        let steps = [Step::Swap, Step::Shift { dy: 0.120, dx: -0.085 }, Step::Raise { dz: 1.250 }, number(Order::List)];
        let n = run(&mut rows, &steps, &NO);
        assert!(n.iter().all(|c| c.changed == rows.len() && c.skipped == 0));
        let want = read("beklenen.csv");
        assert_eq!(rows.len(), want.len());
        for ((r, old), w) in rows.iter().zip(&old).zip(&want) {
            assert_eq!((old, &r.name, &r.code), (&w[0], &w[1], &w[5]));
            for (a, b) in [r.at[0], r.at[1], r.z.unwrap()].iter().zip(&w[2..5]) {
                assert!((a - num(b)).abs() < 1e-3, "{old}: {a} {b}");
            }
        }
        assert!(clashes(&rows, &rows, &HashSet::new()).is_empty());
    }

    #[test]
    fn missing_level_is_not_zero() {
        let mut r = vec![row("1", 0.0, 0.0, None), row("2", 5.0, 0.0, Some(2.0))];
        let n = run(&mut r, &[Step::Raise { dz: 1.0 }, Step::Times { k: 1000.0 }], &NO);
        assert_eq!((r[0].z, r[1].z), (None, Some(3000.0)));
        assert_eq!((n[0].changed, n[0].skipped), (1, 1));
        // yüzey dışında kalan değişmez, sayılır
        let c = Context { surface: &|p| (p[0] < 1.0).then_some(7.0), texts: &[] };
        let n = run(&mut r, &[Step::Drape], &c);
        assert_eq!((r[0].z, r[1].z, n[0].skipped), (Some(7.0), Some(3000.0), 1));
    }

    #[test]
    fn texts_give_level_and_name_only_when_sure() {
        let texts = [([0.5, 0.0], "924.35".into()), ([0.0, 0.6], "P7".into()), ([10.2, 0.0], "1.5".into()), ([9.8, 0.0], "2.5".into())];
        let c = Context { surface: &|_| None, texts: &texts };
        let mut r = vec![row("", 0.0, 0.0, None), row("b", 10.0, 0.0, None), row("c", 50.0, 0.0, Some(1.0))];
        let n = run(&mut r, &[Step::LevelText { max: 1.0 }, Step::NameText { max: 1.0 }], &c);
        assert_eq!(r[0], row("P7", 0.0, 0.0, Some(924.35)));
        assert_eq!((r[1].z, r[2].z), (None, Some(1.0)));
        assert_eq!(n[0], Count { changed: 1, skipped: 1, unsure: 1 });
        assert_eq!(n[1], Count { changed: 1, skipped: 2, unsure: 0 });
    }

    #[test]
    fn orders_and_clashes() {
        let mut r: Vec<Row> =
            [[0.0, 0.0], [10.0, 0.0], [1.0, 9.0], [11.0, 10.0], [5.0, 5.0]].iter().map(|p| row("", p[0], p[1], None)).collect();
        assert_eq!(sequence(&r, Order::North), [3, 2, 4, 0, 1]);
        assert_eq!(sequence(&r, Order::West), [0, 2, 4, 1, 3]);
        assert_eq!(sequence(&r, Order::Nearest), [2, 4, 0, 1, 3]);
        let old = r.clone();
        run(&mut r, &[Step::Number { prefix: "N".into(), start: 8, step: 2, width: 3, order: Order::List }], &NO);
        assert_eq!(r.iter().map(|r| &r.name[..]).collect::<Vec<_>>(), ["N008", "N010", "N012", "N014", "N016"]);
        assert_eq!(clashes(&old, &r, &["N012".to_owned()].into()), [2]);
        run(&mut r, &[Step::Replace { find: "N0".into(), to: "K".into() }, Step::Affix { prefix: "a".into(), suffix: "z".into() }], &NO);
        assert_eq!(r[0].name, "aK08z");
    }

    /// En yakın komşu, kaba kuvvetle aynı yolu verir.
    #[test]
    fn nearest_walk_matches_brute_force() {
        let mut seed = 7u64;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as f64 / (1u64 << 31) as f64
        };
        for wide in [1.0, 40.0] {
            let r: Vec<Row> = (0..400).map(|_| row("", next() * 100.0 * wide, next() * 100.0, None)).collect();
            let got = sequence(&r, Order::Nearest);
            let mut left: Vec<usize> = (0..r.len()).filter(|i| *i != got[0]).collect();
            for w in got.windows(2) {
                let at = r[w[0]].at;
                let best = *left.iter().min_by(|a, b| distance(at, r[**a].at).total_cmp(&distance(at, r[**b].at))).unwrap();
                assert_eq!(w[1], best);
                left.retain(|i| *i != best);
            }
        }
    }

    #[test]
    fn doubles_and_along() {
        assert_eq!(doubles(&[[0.0, 0.0], [0.0005, 0.0], [0.003, 0.0], [0.0, 0.001]], 0.001), [1, 3]);
        let p = along(&[[0.0, 0.0, 0.0], [10.0, 0.0, 5.0], [10.0, 5.0, f64::NAN]], 4.0);
        let xy: Vec<P2> = p.iter().map(|q| [q[0], q[1]]).collect();
        assert_eq!(xy, [[0.0, 0.0], [4.0, 0.0], [8.0, 0.0], [10.0, 2.0], [10.0, 5.0]]);
        assert_eq!(p[2][2], 4.0);
        assert!(p[3][2].is_nan());
        assert_eq!(along(&[[0.0; 3], [8.0, 0.0, 0.0]], 4.0).len(), 3);
    }
}

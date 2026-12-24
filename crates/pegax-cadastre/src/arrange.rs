//! Arazi ve arsa düzenlemesi (İmar Kanunu md. 18; 22.2.2020 tarihli, 11.9.2025'te değişen yönetmelik): düzenleme ortaklık payı
//! ve imar parsellerine dağıtım.

/// Kanundaki en büyük düzenleme ortaklık payı oranı.
pub const LIMIT: f64 = 0.45;
/// Dağıtımda parsel sayılarının toplamı.
pub const MAX: usize = 1500;

/// Düzenlemeye giren parsel (giren kısmıyla), m².
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Entry {
    pub area: f64,
    /// daha önce bedelsiz terk edilen ya da kesilen alan (md. 14/6)
    pub ceded: f64,
    /// kesinti yapılmayan parsel (md. 16/4)
    pub exempt: bool,
    /// umumi ve kamu hizmet alanlarına isabet eden kısım
    pub public: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Contribution {
    /// oran, virgülden sonra yedi basamak (md. 4)
    pub rate: f64,
    /// sınır uygulanmasaydı çıkacak oran
    pub wanted: f64,
    /// parsellerden kesilen
    pub cut: Vec<f64>,
    /// sınırı aşan ihtiyaç için kamulaştırılacak kısım (md. 15/2)
    pub taken: Vec<f64>,
    /// imar parsellerine tahsis edilecek
    pub left: Vec<f64>,
    /// karşılanamayan ihtiyaç
    pub missing: f64,
    /// ihtiyaç eksiyse artan alan: idare adına tescil edilir (md. 14/5)
    pub surplus: f64,
}

fn cut(e: &Entry, rate: f64) -> f64 {
    if e.exempt {
        0.0
    } else {
        (rate * (e.area + e.ceded) - e.ceded).clamp(0.0, e.area)
    }
}

/// `need`: düzenleme ortaklık payından karşılanacak alan. Önceden terki olan parselden orana tamamlayan fark kesildiği için oran,
/// kesintilerin toplamı ihtiyaca eşit olacak biçimde bulunur; terk yoksa ihtiyaç / toplam alandır.
pub fn contribution(list: &[Entry], need: f64, limit: f64) -> Contribution {
    let total = |r: f64| list.iter().map(|e| cut(e, r)).sum::<f64>();
    let wanted = if need <= 0.0 {
        0.0
    } else if total(1.0) < need {
        1.0
    } else {
        // toplam, oranla artan parçalı doğrudur
        let (mut a, mut b) = (0.0, 1.0);
        for _ in 0..100 {
            let m = (a + b) / 2.0;
            if total(m) < need {
                a = m;
            } else {
                b = m;
            }
        }
        b
    };
    let round = |v: f64| (v * 1e7).round() / 1e7;
    let rate = round(wanted).min(limit);
    let cuts: Vec<f64> = list.iter().map(|e| cut(e, rate)).collect();
    let mut left: Vec<f64> = list.iter().zip(&cuts).map(|(e, c)| e.area - c).collect();
    let mut missing = if round(wanted) > limit { (need - cuts.iter().sum::<f64>()).max(0.0) } else { 0.0 };
    let mut taken = vec![0.0; list.len()];
    // isabet eden alanları oranında; hakkı biten parselin payı ötekilere kalır
    while missing > 1e-6 {
        let open: Vec<usize> = (0..list.len()).filter(|&i| !list[i].exempt && list[i].public > 0.0 && left[i] > 1e-9).collect();
        let sum: f64 = open.iter().map(|&i| list[i].public).sum();
        if open.is_empty() {
            break;
        }
        let k = missing / sum;
        for i in open {
            let v = (list[i].public * k).min(left[i]);
            taken[i] += v;
            left[i] -= v;
            missing -= v;
        }
    }
    Contribution { rate, wanted: round(wanted), cut: cuts, taken, left, missing: missing.max(0.0), surplus: (-need).max(0.0) }
}

/// Bir kadastro parselinin bir imar parselindeki payı; `area` 0,01 m² birimindedir.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lot {
    pub from: usize,
    pub to: usize,
    pub area: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    TooLarge,
    Empty,
    /// elle verilen dağıtım bu kadastro parselinin hakkını ya da bu imar parselinin alanını aşıyor
    From(usize),
    To(usize),
}

/// Toplamı `sum` olan tam sayılara, en büyük artıklar yukarı yuvarlanarak bölünür.
pub fn apportion(v: &[f64], sum: i64) -> Vec<i64> {
    let total: f64 = v.iter().sum();
    let exact: Vec<f64> = v.iter().map(|x| if total > 0.0 { x / total * sum as f64 } else { 0.0 }).collect();
    let mut out: Vec<i64> = exact.iter().map(|x| x.floor() as i64).collect();
    let mut order: Vec<usize> = (0..v.len()).collect();
    order.sort_by(|a, b| (exact[*b] - exact[*b].floor()).total_cmp(&(exact[*a] - exact[*a].floor())));
    let rest = (sum - out.iter().sum::<i64>()).max(0) as usize;
    order.into_iter().take(rest).for_each(|i| out[i] += 1);
    out
}

/// Hakları imar parsellerine, toplam yer değiştirme (alan × `cost`) en az olacak biçimde dağıtır. En ucuz akışın çözümü bir ağaçtır:
/// hisseli parça sayısı da en çok `kadastro + imar − 1` olur. `cost` metre; `fixed` elle verilen (kadastro, imar, 0,01 m²).
/// Haklar, imar parsellerinin toplam alanına orantılı denkleştirilir.
pub fn distribute(left: &[f64], plots: &[f64], cost: impl Fn(usize, usize) -> f64, fixed: &[Lot]) -> Result<Vec<Lot>, Fault> {
    let (n, m) = (left.len(), plots.len());
    if n + m > MAX {
        return Err(Fault::TooLarge);
    }
    let mut to: Vec<i64> = plots.iter().map(|v| (v * 100.0).round() as i64).collect();
    let sum: i64 = to.iter().sum();
    if sum <= 0 || left.iter().sum::<f64>() <= 0.0 {
        return Err(Fault::Empty);
    }
    let mut from = apportion(left, sum);
    let mut flow = vec![0i64; n * m];
    for f in fixed {
        if f.area > from[f.from] {
            return Err(Fault::From(f.from));
        }
        if f.area > to[f.to] {
            return Err(Fault::To(f.to));
        }
        from[f.from] -= f.area;
        to[f.to] -= f.area;
    }
    let c: Vec<i64> = (0..n * m).map(|k| (cost(k / m, k % m).max(0.0) * 1000.0) as i64).collect();
    let mut potential = vec![0i64; n + m];
    for i in 0..n {
        while from[i] > 0 {
            // i'den, indirgenmiş maliyetlerle en kısa yollar
            let mut dist = vec![i64::MAX; n + m];
            let mut via = vec![usize::MAX; n + m];
            let mut done = vec![false; n + m];
            dist[i] = 0;
            let mut end = None;
            while let Some(a) = (0..n + m).filter(|&k| !done[k] && dist[k] < i64::MAX).min_by_key(|&k| dist[k]) {
                done[a] = true;
                if a >= n && to[a - n] > 0 {
                    end = Some(a);
                    break;
                }
                let mut relax = |b: usize, w: i64| {
                    let d = dist[a] + w + potential[a] - potential[b];
                    if !done[b] && d < dist[b] {
                        dist[b] = d;
                        via[b] = a;
                    }
                };
                if a < n {
                    (0..m).for_each(|j| relax(n + j, c[a * m + j]));
                } else {
                    (0..n).filter(|k| flow[k * m + a - n] > 0).for_each(|k| relax(k, -c[k * m + a - n]));
                }
            }
            let Some(end) = end else { break };
            for k in 0..n + m {
                if done[k] {
                    potential[k] += dist[k] - dist[end];
                }
            }
            let mut amount = from[i].min(to[end - n]);
            // geri kenarda taşınan kadar
            let mut b = end;
            while via[b] != usize::MAX {
                let a = via[b];
                if a >= n {
                    amount = amount.min(flow[b * m + a - n]);
                }
                b = a;
            }
            let mut b = end;
            while via[b] != usize::MAX {
                let a = via[b];
                if a < n {
                    flow[a * m + b - n] += amount;
                } else {
                    flow[b * m + a - n] -= amount;
                }
                b = a;
            }
            from[i] -= amount;
            to[end - n] -= amount;
        }
    }
    fixed.iter().for_each(|f| flow[f.from * m + f.to] += f.area);
    Ok((0..n * m).filter(|&k| flow[k] > 0).map(|k| Lot { from: k / m, to: k % m, area: flow[k] }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(a: &[f64]) -> Vec<Entry> {
        a.iter().map(|&area| Entry { area, ..Default::default() }).collect()
    }

    #[test]
    fn rate_is_need_over_total() {
        let c = contribution(&plain(&[150_000.0, 250_000.0]), 80_000.0, LIMIT);
        assert_eq!((c.rate, c.wanted, &c.cut[..]), (0.2, 0.2, &[30_000.0, 50_000.0][..]));
        // yedi basamak
        assert_eq!(contribution(&plain(&[3.0]), 1.0, LIMIT).rate, 0.3333333);
        assert_eq!(contribution(&plain(&[3.0]), -1.0, LIMIT).surplus, 1.0);
    }

    #[test]
    fn earlier_cession_is_completed() {
        // ikinci parsel 1000 m²'nin 200'ünü terk etmiş; oran r için kesinti r·1000 + (r·1000 − 200) = 400 → r = 0,30
        let list = [
            Entry { area: 1000.0, ..Default::default() },
            Entry { area: 800.0, ceded: 200.0, ..Default::default() },
            Entry { area: 500.0, exempt: true, ..Default::default() },
        ];
        let c = contribution(&list, 400.0, LIMIT);
        assert_eq!(c.rate, 0.3);
        assert!((c.cut[0] - 300.0).abs() < 1e-9 && (c.cut[1] - 100.0).abs() < 1e-9 && c.cut[2] == 0.0);
        // terki orandan çok olandan kesilmez, iade de edilmez
        assert_eq!(contribution(&list, 100.0, LIMIT).cut, [100.0, 0.0, 0.0]);
    }

    #[test]
    fn need_over_the_limit_is_expropriated() {
        // ihtiyaç %55: %45'i kesilir, 200 m² isabet eden alanlar oranında (3 : 1) kamulaştırılır
        let mut list = plain(&[1000.0, 1000.0]);
        (list[0].public, list[1].public) = (600.0, 200.0);
        let c = contribution(&list, 1100.0, LIMIT);
        assert_eq!((c.rate, c.wanted), (0.45, 0.55));
        assert!((c.taken[0] - 150.0).abs() < 1e-9 && (c.taken[1] - 50.0).abs() < 1e-9 && c.missing < 1e-6);
        assert!((c.left.iter().sum::<f64>() - 900.0).abs() < 1e-6);
        // hakkı yetmeyenin payı ötekine kalır
        list[1].public = 0.1;
        let c = contribution(&list, 1650.0, LIMIT);
        assert!((c.left[0]).abs() < 1e-6 && (c.taken[1] - 200.0).abs() < 1e-6);
    }

    #[test]
    fn transport_optimum() {
        // ulaştırma probleminin bilinen örneği: en az maliyet 2850
        let c = [[3.0, 1.0, 7.0, 4.0], [2.0, 6.0, 5.0, 9.0], [8.0, 3.0, 3.0, 2.0]];
        let (from, to) = ([300.0, 400.0, 500.0], [250.0, 350.0, 400.0, 200.0]);
        let l = distribute(&from, &to, |i, j| c[i][j], &[]).unwrap();
        assert_eq!(l.iter().map(|l| l.area as f64 / 100.0 * c[l.from][l.to]).sum::<f64>(), 2850.0);
        assert!(l.len() < 7);
        for (i, f) in from.iter().enumerate() {
            assert_eq!(l.iter().filter(|l| l.from == i).map(|l| l.area).sum::<i64>(), *f as i64 * 100);
        }
        for (j, t) in to.iter().enumerate() {
            assert_eq!(l.iter().filter(|l| l.to == j).map(|l| l.area).sum::<i64>(), *t as i64 * 100);
        }
        // elle verilen pay korunur
        let hand = Lot { from: 0, to: 0, area: 10_000 };
        let l = distribute(&from, &to, |i, j| c[i][j], &[hand]).unwrap();
        assert!(l.iter().any(|l| l.from == 0 && l.to == 0 && l.area >= 10_000));
        assert_eq!(distribute(&from, &to, |_, _| 0.0, &[Lot { area: 40_000, ..hand }]), Err(Fault::From(0)));
    }

    #[test]
    fn rounding_keeps_the_sum() {
        assert_eq!(apportion(&[1.0, 1.0, 1.0], 100), [34, 33, 33]);
    }

    /// Rasgele problemde optimallik koşulu: hiçbir ikili değişim maliyeti azaltmaz.
    #[test]
    fn no_exchange_improves() {
        let mut seed = 7u64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 40) as f64 / 16_777_216.0
        };
        let (a, b): (Vec<_>, Vec<_>) = ((0..60).map(|_| [next(), next()]).collect(), (0..80).map(|_| [next(), next()]).collect());
        let from: Vec<f64> = a.iter().map(|_| 100.0 + 900.0 * next()).collect();
        let to: Vec<f64> = b.iter().map(|_| 100.0 + 900.0 * next()).collect();
        let d = |i: usize, j: usize| pegax_geom::math::hypot(a[i][0] - b[j][0], a[i][1] - b[j][1]) * 1000.0;
        let l = distribute(&from, &to, d, &[]).unwrap();
        assert!(l.len() < 140, "{}", l.len());
        for p in &l {
            for q in &l {
                assert!(d(p.from, p.to) + d(q.from, q.to) <= d(p.from, q.to) + d(q.from, p.to) + 0.01);
            }
        }
    }
}

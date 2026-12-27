//! Denetle ve otomatik düzelt: uzun dış kenar, sivri kot, düz ve ince üçgen; şüpheli kot listesi.
//!
//! Kırıklık hattına dokunulmaz, ölçü noktasının kotu değişmez. İçeride üçgen silinmez: delik açar ve hacmi bozar.

use crate::surface::{self, Surface};
use pegax_geom::math::{exp, hypot};
use std::collections::{BTreeSet, HashMap, HashSet};

type P2 = [f64; 2];
/// Noktanın mm'ye yuvarlanmış yeri.
pub type Key = [i64; 2];
pub fn key(x: f64, y: f64) -> Key {
    [x, y].map(|v| (v * 1000.0).round() as i64)
}
/// Çevrilmeyecek kenarlar, uçlarının yeriyle; iki yönlü.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fixed(HashSet<[Key; 2]>, HashSet<Key>);
impl Fixed {
    pub fn new(lines: impl IntoIterator<Item = [P2; 2]>) -> Fixed {
        let mut f = Fixed::default();
        for [a, b] in lines {
            let (a, b) = (key(a[0], a[1]), key(b[0], b[1]));
            f.0.extend([[a, b], [b, a]]);
            f.1.extend([a, b]);
        }
        f
    }
    pub fn edge(&self, s: &Surface, a: u32, b: u32) -> bool {
        !self.0.is_empty() && self.0.contains(&[at(s, a), at(s, b)])
    }
    pub fn vertex(&self, s: &Surface, v: u32) -> bool {
        self.1.contains(&at(s, v))
    }
}
fn at(s: &Surface, v: u32) -> Key {
    key(s.x[v as usize], s.y[v as usize])
}

/// Yapılan düzeltme; yerleriyle, yüzey yeniden kurulunca aynı yere uygulanabilsin diye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fix {
    /// dıştan içeri bu kenardan uzunlar
    Trim(f64),
    /// nokta yüzeyin dışında tutulur
    Drop(P2),
    /// kenarın ortası
    Flip(P2),
    /// üretilmiş nokta
    Add([f64; 3]),
    /// dış kenardaki ince üçgenin ağırlık merkezi
    Remove(P2),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    /// dış kenar sınırı, m; 0: budama yok
    pub long: f64,
    pub spikes: bool,
    pub flat: bool,
    /// kenar çevirmenin yetmediği düz üçgene sırt/dere noktası
    pub ridge: bool,
    pub thin: bool,
    /// ince üçgen sınırı, derece
    pub angle: f64,
}
impl Default for Options {
    fn default() -> Self {
        Options { long: 0.0, spikes: true, flat: true, ridge: true, thin: true, angle: surface::MIN_ANGLE_DEG }
    }
}

/// Kenar komşuluğu yerinde güncellenen yüzey.
pub struct Mesh {
    pub s: Surface,
    /// kenar → üçgenleri
    edges: HashMap<[u32; 2], Vec<u32>>,
}
fn pair(a: u32, b: u32) -> [u32; 2] {
    [a.min(b), a.max(b)]
}
impl Mesh {
    pub fn new(s: Surface) -> Mesh {
        let mut edges: HashMap<[u32; 2], Vec<u32>> = HashMap::with_capacity(s.tri.len() * 3 / 2 + 3);
        for (t, c) in s.tri.iter().enumerate() {
            (0..3).for_each(|j| edges.entry(pair(c[j], c[(j + 1) % 3])).or_default().push(t as u32));
        }
        Mesh { s, edges }
    }
    fn xy(&self, v: u32) -> P2 {
        [self.s.x[v as usize], self.s.y[v as usize]]
    }
    pub fn side(&self, e: usize) -> [u32; 2] {
        let t = self.s.tri[e / 3];
        [t[e % 3], t[(e % 3 + 1) % 3]]
    }
    pub fn middle(&self, e: usize) -> P2 {
        let [a, b] = self.side(e).map(|v| self.xy(v));
        [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
    }
    fn neighbour(&self, e: usize) -> Option<usize> {
        let [a, b] = self.side(e);
        self.edges[&pair(a, b)].iter().map(|t| *t as usize).find(|t| *t != e / 3)
    }
    /// Üçgenin kenar komşuları.
    fn around(&self, t: usize) -> impl Iterator<Item = usize> + '_ {
        (0..3).filter_map(move |j| self.neighbour(3 * t + j))
    }
    /// Kenarın öbür üçgeni ve çevrilince iki üçgen ([`surface::flip_edge`] ile aynı köşe sırası); dışta ya da içbükeyse `None`.
    fn turned(&self, e: usize) -> Option<(usize, [[u32; 3]; 2])> {
        let u = self.neighbour(e)?;
        let [a, b] = self.side(e);
        let c = self.s.tri[e / 3][(e % 3 + 2) % 3];
        let d = *self.s.tri[u].iter().find(|v| **v != a && **v != b)?;
        let p = |v| self.xy(v);
        let side = |r: u32| (p(d)[0] - p(c)[0]) * (p(r)[1] - p(c)[1]) - (p(d)[1] - p(c)[1]) * (p(r)[0] - p(c)[0]);
        (side(a) * side(b) < 0.0).then_some((u, [[c, a, d], [d, b, c]]))
    }
    fn put(&mut self, t: usize, c: [u32; 3]) {
        let old = self.s.tri[t];
        for j in 0..3 {
            if let Some(l) = self.edges.get_mut(&pair(old[j], old[(j + 1) % 3])) {
                l.retain(|k| *k != t as u32);
            }
        }
        self.s.tri[t] = c;
        for j in 0..3 {
            self.edges.entry(pair(c[j], c[(j + 1) % 3])).or_default().push(t as u32);
        }
    }
    pub fn flip(&mut self, e: usize) -> Option<usize> {
        let (u, [a, b]) = self.turned(e)?;
        self.put(e / 3, a);
        self.put(u, b);
        Some(u)
    }
    /// Orta noktaları verilen kenarları sırayla çevirir; bulunamayan ya da çevrilemeyen `false`.
    pub fn flip_at(&mut self, places: &[P2], same: f64) -> Vec<bool> {
        let cell = |p: P2| p.map(|v| (v / same).floor() as i64);
        let mut by: HashMap<Key, Vec<u32>> = HashMap::with_capacity(self.s.tri.len() * 3);
        (0..3 * self.s.tri.len()).for_each(|e| by.entry(cell(self.middle(e))).or_default().push(e as u32));
        places
            .iter()
            .map(|p| {
                let c = cell(*p);
                let near = (0..9).flat_map(|k| by.get(&[c[0] + k % 3 - 1, c[1] + k / 3 - 1]).into_iter().flatten());
                let d = |e: usize| {
                    let m = self.middle(e);
                    hypot(m[0] - p[0], m[1] - p[1])
                };
                // eski kaydı kalmış yarım kenar artık başka yerdedir
                let best = near.map(|e| (d(*e as usize), *e)).filter(|f| f.0 < same).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                let Some(u) = best.and_then(|b| Some((b.1 as usize / 3, self.flip(b.1 as usize)?))) else { return false };
                for e in [u.0, u.1].into_iter().flat_map(|t| 3 * t..3 * t + 3) {
                    by.entry(cell(self.middle(e))).or_default().push(e as u32);
                }
                true
            })
            .collect()
    }
    fn is_flat(&self, t: [u32; 3]) -> bool {
        let z = t.map(|v| self.s.z[v as usize]);
        (z[0] - z[1]).abs() < 1e-6 && (z[0] - z[2]).abs() < 1e-6
    }
    fn angle(&self, t: [u32; 3]) -> f64 {
        let p = t.map(|v| self.xy(v));
        smallest(p)
    }
}
/// Üçgenin en küçük açısı, derece.
pub fn smallest(p: [P2; 3]) -> f64 {
    let l = |i: usize, j: usize| hypot(p[i][0] - p[j][0], p[i][1] - p[j][1]);
    let (a, b, c) = (l(1, 2), l(0, 2), l(0, 1));
    let of = |o: f64, x: f64, y: f64| {
        pegax_geom::math::to_degrees(pegax_geom::math::acos(((x * x + y * y - o * o) / (2.0 * x * y)).clamp(-1.0, 1.0)))
    };
    if a <= 0.0 || b <= 0.0 || c <= 0.0 {
        return 0.0;
    }
    of(a, b, c).min(of(b, a, c)).min(of(c, a, b))
}

/// Adımları sırayla uygular; düzeltilmiş yüzey ve yapılanlar.
pub fn repair(s: &Surface, fixed: &Fixed, o: &Options) -> (Surface, Vec<Fix>) {
    let mut fixes = vec![];
    let mut s = s.clone();
    if o.long > 0.0 {
        let t = surface::trim(&s, o.long);
        if t.tri.len() < s.tri.len() && !t.tri.is_empty() {
            fixes.push(Fix::Trim(o.long));
            s = t;
        }
    }
    if o.spikes {
        let q = surface::inspect(&s, surface::LONG_FACTOR, o.angle);
        let spots: Vec<P2> = q.spikes.iter().filter(|v| !fixed.vertex(&s, **v as u32)).map(|v| [s.x[*v], s.y[*v]]).collect();
        for p in spots {
            let Some(v) = surface::nearest_vertex(&s, p[0], p[1], 1e-6) else { continue };
            let next = surface::remove_vertex(&s, v);
            if !next.tri.is_empty() {
                s = next;
                fixes.push(Fix::Drop(p));
            }
        }
    }
    let mut m = Mesh::new(s);
    if o.flat {
        flips(
            &mut m,
            fixed,
            &mut fixes,
            |m, t| m.is_flat(m.s.tri[t]),
            |m, old, new| {
                let flat = |l: [[u32; 3]; 2]| l.iter().filter(|t| m.is_flat(**t)).count();
                flat(new) < flat(old) && new.iter().all(|t| m.angle(*t) > o.angle)
            },
        );
    }
    if o.flat && o.ridge {
        ridge(&mut m, &mut fixes);
    }
    if o.thin {
        thin(&mut m, fixed, o.angle, &mut fixes);
    }
    (m.s.keep(|_| true), fixes)
}

/// Koşulu sağlayan en küçük sıralı üçgenin, sonucu iyileştiren ilk kenarını çevirir; iyileşme kalmayınca durur.
fn flips(
    m: &mut Mesh,
    fixed: &Fixed,
    fixes: &mut Vec<Fix>,
    bad: impl Fn(&Mesh, usize) -> bool,
    better: impl Fn(&Mesh, [[u32; 3]; 2], [[u32; 3]; 2]) -> bool,
) {
    let mut todo: BTreeSet<usize> = (0..m.s.tri.len()).filter(|t| bad(m, *t)).collect();
    while let Some(t) = todo.pop_first() {
        if !bad(m, t) {
            continue;
        }
        if let Some((e, u)) = improving(m, fixed, t, &better) {
            fixes.push(Fix::Flip(m.middle(e)));
            m.flip(e);
            let near: Vec<usize> = [t, u].into_iter().flat_map(|k| m.around(k).chain([k]).collect::<Vec<_>>()).collect();
            todo.extend(near.into_iter().filter(|k| bad(m, *k)));
        }
    }
}
fn improving(m: &Mesh, fixed: &Fixed, t: usize, better: &impl Fn(&Mesh, [[u32; 3]; 2], [[u32; 3]; 2]) -> bool) -> Option<(usize, usize)> {
    (3 * t..3 * t + 3).find_map(|e| {
        let [a, b] = m.side(e);
        if fixed.edge(&m.s, a, b) {
            return None;
        }
        let (u, new) = m.turned(e)?;
        better(m, [m.s.tri[t], m.s.tri[u]], new).then_some((e, u))
    })
}

fn thin(m: &mut Mesh, fixed: &Fixed, angle: f64, fixes: &mut Vec<Fix>) {
    let mut gone = vec![false; m.s.tri.len()];
    let mut todo: BTreeSet<usize> = (0..m.s.tri.len()).filter(|t| m.angle(m.s.tri[*t]) < angle).collect();
    let better = |m: &Mesh, old: [[u32; 3]; 2], new: [[u32; 3]; 2]| {
        let least = |l: [[u32; 3]; 2]| m.angle(l[0]).min(m.angle(l[1]));
        let flat = |l: [[u32; 3]; 2]| l.iter().filter(|t| m.is_flat(**t)).count();
        least(new) > least(old) + 1e-9 && flat(new) <= flat(old)
    };
    let mut left = m.s.tri.len();
    while let Some(t) = todo.pop_first() {
        if gone[t] || m.angle(m.s.tri[t]) >= angle {
            continue;
        }
        let mut near: Vec<usize> = m.around(t).chain([t]).collect();
        if let Some((e, u)) = improving(m, fixed, t, &better) {
            fixes.push(Fix::Flip(m.middle(e)));
            m.flip(e);
            near.extend([t, u].into_iter().flat_map(|k| m.around(k).collect::<Vec<_>>()));
        } else if left > 1 && (3 * t..3 * t + 3).any(|e| m.neighbour(e).is_none()) {
            // yalnız dış kenardaki silinir
            let p = m.s.tri[t].map(|v| m.xy(v));
            fixes.push(Fix::Remove([0, 1].map(|k| (p[0][k] + p[1][k] + p[2][k]) / 3.0)));
            let c = m.s.tri[t];
            for j in 0..3 {
                if let Some(l) = m.edges.get_mut(&pair(c[j], c[(j + 1) % 3])) {
                    l.retain(|k| *k != t as u32);
                }
            }
            gone[t] = true;
            left -= 1;
        } else {
            continue;
        }
        todo.extend(near.into_iter().filter(|k| !gone[*k] && m.angle(m.s.tri[*k]) < angle));
    }
    if gone.contains(&true) {
        let s = std::mem::take(&mut m.s).keep(|t| !gone[t]);
        *m = Mesh::new(s);
    }
}

/// Kalan düz üçgenlerin içine nokta: çevresi alçaksa sırttır, yukarı; yüksekse deredir, aşağı. Kot farkı, çevrenin ortalama eğiminin
/// üçgenin içine sürdürülmesidir ve komşu eğriye olan farkın yarısını aşmaz. Kenarlar değişmediğinden kırıklık hattı ve alan kalır.
fn ridge(m: &mut Mesh, fixes: &mut Vec<Fix>) {
    let near = Links::new(&m.s);
    let level = |t: [u32; 3]| m.s.z[t[0] as usize];
    let mut add = vec![];
    for (k, t) in m.s.tri.iter().enumerate().filter(|t| m.is_flat(*t.1)) {
        let p = t.map(|v| m.xy(v));
        let c = [0, 1].map(|k| (p[0][k] + p[1][k] + p[2][k]) / 3.0);
        let ring: BTreeSet<u32> = t.iter().flat_map(|v| near.two(*v)).chain(*t).collect();
        let same = |v: &u32| (m.s.z[*v as usize] - level(*t)).abs() <= 1e-3;
        let (on, off): (Vec<u32>, Vec<u32>) = ring.into_iter().partition(same);
        // çevresi bütünüyle aynı kottaysa yer gerçekten düzdür
        if off.is_empty() {
            continue;
        }
        let apart = |v: u32, w: u32| hypot(m.xy(v)[0] - m.xy(w)[0], m.xy(v)[1] - m.xy(w)[1]);
        let rise = |v: u32| m.s.z[v as usize] - level(*t);
        let slopes = off.iter().map(|v| rise(*v) / on.iter().map(|w| apart(*v, *w)).fold(f64::INFINITY, f64::min));
        let slope = slopes.sum::<f64>() / off.len() as f64;
        let gap = off.iter().map(|v| rise(*v).abs()).fold(f64::INFINITY, f64::min);
        let sides = apart(t[0], t[1]) + apart(t[1], t[2]) + apart(t[2], t[0]);
        let inner = m.s.area2(k).abs() / sides;
        let z = level(*t) + (-slope * inner).clamp(-gap / 2.0, gap / 2.0);
        if (z - level(*t)).abs() > 1e-3 {
            add.push((k, [c[0], c[1], (z * 1000.0).round() / 1000.0]));
        }
    }
    for (t, p) in add {
        let v = m.s.x.len() as u32;
        m.s.x.push(p[0]);
        m.s.y.push(p[1]);
        m.s.z.push(p[2]);
        let [a, b, c] = m.s.tri[t];
        m.put(t, [a, b, v]);
        for n in [[b, c, v], [c, a, v]] {
            m.s.tri.push([v; 3]);
            m.s.tri_layer.push(m.s.tri_layer[t]);
            let k = m.s.tri.len() - 1;
            m.put(k, n);
        }
        fixes.push(Fix::Add(p));
    }
}

/// Köşelerin kenar komşuları.
struct Links {
    start: Vec<u32>,
    list: Vec<u32>,
}
impl Links {
    fn new(s: &Surface) -> Links {
        let mut e: Vec<[u32; 2]> =
            s.tri.iter().flat_map(|t| (0..3).flat_map(|j| [[t[j], t[(j + 1) % 3]], [t[(j + 1) % 3], t[j]]])).collect();
        e.sort_unstable();
        e.dedup();
        let mut start = vec![0u32; s.x.len() + 1];
        e.iter().for_each(|p| start[p[0] as usize + 1] += 1);
        (0..s.x.len()).for_each(|i| start[i + 1] += start[i]);
        Links { start, list: e.into_iter().map(|p| p[1]).collect() }
    }
    fn of(&self, v: u32) -> &[u32] {
        &self.list[self.start[v as usize] as usize..self.start[v as usize + 1] as usize]
    }
    /// İki halka komşu, noktanın kendisi hariç.
    fn two(&self, v: u32) -> Vec<u32> {
        let mut out: Vec<u32> = self.of(v).iter().flat_map(|w| self.of(*w)).chain(self.of(v)).copied().filter(|w| *w != v).collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// `list`'teki noktalara, `p`'ye uzaklıkla ağırlıklı (`exp(−(d/h)²)`, h ortanca uzaklık) ikinci derece yüzey; `p`'deki kot.
fn fit(s: &Surface, list: &[u32], p: P2) -> Option<f64> {
    if list.len() < 8 {
        return None;
    }
    let d: Vec<[f64; 3]> = list
        .iter()
        .map(|v| {
            let (dx, dy) = (s.x[*v as usize] - p[0], s.y[*v as usize] - p[1]);
            [dx, dy, hypot(dx, dy)]
        })
        .collect();
    let mut far: Vec<f64> = d.iter().map(|d| d[2]).collect();
    far.sort_unstable_by(f64::total_cmp);
    let n = far.len();
    let h = if n % 2 == 1 { far[n / 2] } else { (far[n / 2 - 1] + far[n / 2]) / 2.0 };
    if h <= 0.0 {
        return None;
    }
    // büyük kot farkta basamak yitirir
    let base = s.z[list[0] as usize];
    let mut a = [[0.0; 7]; 6];
    for (v, [dx, dy, r]) in list.iter().zip(&d) {
        let (u, w) = (dx / h, dy / h);
        let k = exp(-(r / h) * (r / h));
        let row = [1.0, u, w, u * u, u * w, w * w, s.z[*v as usize] - base];
        for i in 0..6 {
            for j in i..7 {
                a[i][j] += k * row[i] * row[j];
            }
        }
    }
    for i in 0..6 {
        for j in 0..i {
            a[i][j] = a[j][i];
        }
    }
    let scale: [f64; 6] = std::array::from_fn(|i| a[i][i].max(1e-300));
    for i in 0..6 {
        let best = (i..6).max_by(|p, q| (a[*p][i].abs() / scale[*p]).total_cmp(&(a[*q][i].abs() / scale[*q])))?;
        // noktalar bir konik üstündeyse ikinci derece yüzey belirsizdir
        if a[best][i].abs() < 1e-10 * scale[best] {
            return None;
        }
        a.swap(i, best);
        for r in (0..6).filter(|r| *r != i) {
            let f = a[r][i] / a[i][i];
            (i..7).for_each(|c| a[r][c] -= f * a[i][c]);
        }
    }
    Some(base + a[0][6] / a[0][0])
}

/// Şüpheli kotun ayrı ölçeklenen türleri.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    Inside,
    Edge,
    Breakline,
}
/// Komşularının beklediği kottan ayrılan köşe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Suspect {
    pub vertex: usize,
    pub at: [f64; 3],
    pub expected: f64,
    /// artığın gürbüz ölçeğe oranı
    pub times: f64,
    pub place: Place,
}
/// Köşeleri, nokta dışarıda bırakılarak uydurulan yüzeyden ayrılığına göre dizer; en şüpheli önce, iç noktalar başta.
/// Karar kullanıcınındır.
pub fn suspects(s: &Surface, fixed: &Fixed) -> Vec<Suspect> {
    let near = Links::new(s);
    let mut count: HashMap<[u32; 2], u32> = HashMap::with_capacity(s.tri.len() * 2);
    s.tri.iter().flat_map(|t| (0..3).map(|j| pair(t[j], t[(j + 1) % 3]))).for_each(|e| *count.entry(e).or_default() += 1);
    let edge: HashSet<u32> = count.iter().filter(|c| *c.1 == 1).flat_map(|c| *c.0).collect();
    let n = s.x.len();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(n / 2000 + 1);
    let one = |v: usize| {
        let z = fit(s, &near.two(v as u32), [s.x[v], s.y[v]])?;
        let place = if fixed.vertex(s, v as u32) {
            Place::Breakline
        } else if edge.contains(&(v as u32)) {
            Place::Edge
        } else {
            Place::Inside
        };
        Some(Suspect { vertex: v, at: [s.x[v], s.y[v], s.z[v]], expected: z, times: 0.0, place })
    };
    let one = &one;
    let mut out: Vec<Suspect> = std::thread::scope(|scope| {
        let part = |k: usize| k * n / threads..(k + 1) * n / threads;
        let jobs: Vec<_> = (0..threads).map(|k| scope.spawn(move || part(k).filter_map(one).collect::<Vec<_>>())).collect();
        jobs.into_iter().flat_map(|j| j.join().expect("şüpheli kot hesabı")).collect()
    });
    for p in [Place::Inside, Place::Edge, Place::Breakline] {
        let mut r: Vec<f64> = out.iter().filter(|o| o.place == p).map(|o| (o.at[2] - o.expected).abs()).collect();
        if r.is_empty() {
            continue;
        }
        r.sort_unstable_by(f64::total_cmp);
        let mid = if r.len() % 2 == 1 { r[r.len() / 2] } else { (r[r.len() / 2 - 1] + r[r.len() / 2]) / 2.0 };
        // kusursuz düzlemde ölçek sıfırlanmasın: mm altı fark şüphe değildir
        let scale = (1.4826 * mid).max(1e-3);
        out.iter_mut().filter(|o| o.place == p).for_each(|o| o.times = (o.at[2] - o.expected).abs() / scale);
    }
    out.sort_by(|a, b| a.place.cmp(&b.place).then(b.times.total_cmp(&a.times)));
    out
}

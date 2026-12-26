//! Mekânsal indeks: nesne kutularının R ağacı.
//!
//! Kutu, nesnenin kimliğine bağlıdır ve hiç değişmez (değişen nesne yeni kimlikle eklenir); bu yüzden ağaçlar duraktır.
//! Eklenenler önce sırayla bakılan kısa bir kuyrukta durur, kuyruk uzayınca kendi ağacı kurulur, yakın boydaki ağaçlar
//! birleştirilir. Silinen nesne ağaçta kalır; çağıran eler.

use crate::prims::{put, Box4, EMPTY};

/// Düğüm başına dal.
const FAN: usize = 16;
/// Ağaçsız bakılan en çok kutu.
const TAIL: usize = 1024;

pub fn meets(a: &Box4, b: &Box4) -> bool {
    a[0] <= b[2] && a[2] >= b[0] && a[1] <= b[3] && a[3] >= b[1]
}
pub fn holds(a: &Box4, b: &Box4) -> bool {
    a[0] <= b[0] && a[1] <= b[1] && a[2] >= b[2] && a[3] >= b[3]
}
pub fn grown(b: &Box4, d: f64) -> Box4 {
    [b[0] - d, b[1] - d, b[2] + d, b[3] + d]
}

/// `n` işi çekirdeklere böler; sonuçlar sırayla.
pub fn parallel<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    if n < 2000 || threads == 1 {
        return (0..n).map(f).collect();
    }
    let step = n.div_ceil(threads);
    let f = &f;
    std::thread::scope(|s| {
        let all: Vec<_> = (0..n).step_by(step).map(|a| s.spawn(move || (a..(a + step).min(n)).map(f).collect::<Vec<_>>())).collect();
        let mut out = Vec::with_capacity(n);
        all.into_iter().for_each(|h| out.extend(h.join().expect("koşut hesap")));
        out
    })
}

/// Art arda gelen kimliklerin (`from..to`) ağacı.
#[derive(Clone)]
struct Tree {
    from: usize,
    to: usize,
    items: Vec<u32>,
    /// `items`'ın kutuları
    leaves: Vec<Box4>,
    /// her katta bir öncekinin [`FAN`]'lı kümelerinin kutuları; sonuncusu tek kutudur
    levels: Vec<Vec<Box4>>,
}

impl Tree {
    fn new(boxes: &[Box4], from: usize, to: usize) -> Tree {
        // önce x'e göre dilimler, dilim içinde y'ye göre (STR)
        let mut list: Vec<(f64, u32)> =
            (from..to).filter(|i| boxes[*i][0] <= boxes[*i][2]).map(|i| (boxes[i][0] + boxes[i][2], i as u32)).collect();
        list.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let slice = ((list.len().div_ceil(FAN) as f64).sqrt().ceil() as usize).max(1) * FAN;
        let parts: Vec<&[(f64, u32)]> = list.chunks(slice).collect();
        let sorted = |k: usize| {
            let y = |i: u32| boxes[i as usize][1] + boxes[i as usize][3];
            let mut p: Vec<(f64, u32)> = parts[k].iter().map(|v| (y(v.1), v.1)).collect();
            p.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            p.into_iter().map(|v| v.1).collect::<Vec<u32>>()
        };
        let items: Vec<u32> = parallel(parts.len(), sorted).into_iter().flatten().collect();
        let leaves: Vec<Box4> = items.iter().map(|i| boxes[*i as usize]).collect();
        let mut levels: Vec<Vec<Box4>> = vec![];
        loop {
            let below = levels.last().unwrap_or(&leaves);
            if below.len() <= 1 && !levels.is_empty() {
                break;
            }
            let up: Vec<Box4> = below.chunks(FAN).map(union).collect();
            levels.push(up);
        }
        Tree { from, to, items, leaves, levels }
    }
    fn query(&self, q: &Box4, out: &mut Vec<u32>) {
        let Some(top) = self.levels.len().checked_sub(1).filter(|_| !self.items.is_empty()) else { return };
        if !meets(&self.levels[top][0], q) {
            return;
        }
        // yalnız değen düğümler yığılır
        let mut stack: Vec<(usize, usize)> = Vec::with_capacity(64);
        stack.push((top, 0));
        while let Some((level, k)) = stack.pop() {
            let b = &self.levels[level][k];
            if holds(q, b) {
                let size = FAN.pow(level as u32 + 1);
                out.extend(&self.items[k * size..((k + 1) * size).min(self.items.len())]);
            } else if level == 0 {
                let r = k * FAN..((k + 1) * FAN).min(self.items.len());
                out.extend(r.filter(|i| meets(&self.leaves[*i], q)).map(|i| self.items[i]));
            } else {
                let below = &self.levels[level - 1];
                (k * FAN..((k + 1) * FAN).min(below.len())).filter(|c| meets(&below[*c], q)).for_each(|c| stack.push((level - 1, c)));
            }
        }
    }
}

fn union(b: &[Box4]) -> Box4 {
    b.iter().fold(EMPTY, |mut u, b| {
        put(&mut u, [b[0], b[1]]);
        put(&mut u, [b[2], b[3]]);
        u
    })
}

#[derive(Clone, Default)]
pub struct Index {
    boxes: Vec<Box4>,
    trees: Vec<Tree>,
}

impl Index {
    pub fn len(&self) -> usize {
        self.boxes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.boxes.is_empty()
    }
    pub fn get(&self, id: u32) -> &Box4 {
        &self.boxes[id as usize]
    }
    pub fn extend(&mut self, boxes: impl IntoIterator<Item = Box4>) {
        self.boxes.extend(boxes);
        let mut from = self.trees.last().map_or(0, |t| t.to);
        let n = self.boxes.len();
        if n - from <= TAIL {
            return;
        }
        while let Some(t) = self.trees.last().filter(|t| t.to - t.from <= 2 * (n - t.to)) {
            from = t.from;
            self.trees.pop();
        }
        self.trees.push(Tree::new(&self.boxes, from, n));
    }
    /// Yalnız ilk `n` kutu kalır.
    pub fn truncate(&mut self, n: usize) {
        self.boxes.truncate(n);
        while self.trees.last().is_some_and(|t| t.to > n) {
            self.trees.pop();
        }
    }
    /// Kutusu `q`'ya değenler, kimlik sırasında. Görünür parçası olmayanın kutusu terstir, hiç çıkmaz.
    pub fn query(&self, q: &Box4) -> Vec<u32> {
        let mut out = vec![];
        self.trees.iter().for_each(|t| t.query(q, &mut out));
        let tail = self.trees.last().map_or(0, |t| t.to);
        out.extend(
            (tail..self.boxes.len()).filter(|i| self.boxes[*i][0] <= self.boxes[*i][2] && meets(&self.boxes[*i], q)).map(|i| i as u32),
        );
        if out.len() > self.boxes.len() / 32 {
            // çok sonuçta sıralamak yerine işaretlenir
            let mut on = vec![false; self.boxes.len()];
            out.iter().for_each(|i| on[*i as usize] = true);
            out.clear();
            out.extend(on.iter().enumerate().filter(|v| *v.1).map(|v| v.0 as u32));
        } else {
            out.sort_unstable();
        }
        out
    }
}
impl FromIterator<Box4> for Index {
    fn from_iter<T: IntoIterator<Item = Box4>>(boxes: T) -> Index {
        let mut x = Index::default();
        x.extend(boxes);
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ağaç, bütün kutulara tek tek bakmakla aynı sonucu verir; parça parça büyürken de.
    #[test]
    fn same_as_scanning() {
        let mut seed = 7u64;
        let mut random = move || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 40) as f64 / 16_777_216.0
        };
        let mut index = Index::default();
        for step in [1, 900, 200, 3000, 5000, 1025, 7, 20_000] {
            let more: Vec<Box4> = (0..step)
                .map(|i| {
                    let (x, y) = (random() * 1000.0, random() * 1000.0);
                    if i % 50 == 0 {
                        EMPTY
                    } else {
                        [x, y, x + random() * 20.0, y + random() * 20.0]
                    }
                })
                .collect();
            index.extend(more);
            for k in 0..40 {
                let (x, y, w) = (random() * 1000.0, random() * 1000.0, [0.0, 5.0, 100.0, 2000.0][k % 4]);
                let q = [x - w, y - w, x + w, y + w];
                let all: Vec<u32> =
                    (0..index.len() as u32).filter(|i| index.get(*i)[0] <= index.get(*i)[2] && meets(index.get(*i), &q)).collect();
                assert_eq!(index.query(&q), all);
            }
        }
        assert!(index.trees.len() < 6);
        assert_eq!(
            index.query(&[f64::NEG_INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY]).len(),
            index.boxes.iter().filter(|b| b[0] <= b[2]).count()
        );
    }
}

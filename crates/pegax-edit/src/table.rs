//! Tablonun formülleri: `=SUM(B2:B5)*1.2`, `=TOPLA(B2;C2)`. Türkçe adlar da tanınır; bağımsız değişkenler `;` ya da `,` ile ayrılır.

use std::collections::BTreeMap;

/// Hücredeki sayı: ondalığı nokta ya da virgül, binliği boşluk olabilir.
pub fn number(s: &str) -> Option<f64> {
    let t: String = s.trim().chars().filter(|c| !c.is_whitespace()).collect();
    if !t.contains(|c: char| c.is_ascii_digit()) || t.contains(|c: char| c.is_alphabetic()) {
        return None;
    }
    let t = if t.contains('.') { t } else { t.replacen(',', ".", 1) };
    t.parse().ok().filter(|v: &f64| v.is_finite())
}

struct Parser<'a> {
    s: Vec<char>,
    at: usize,
    cells: &'a [Vec<String>],
    done: &'a mut BTreeMap<(usize, usize), Option<f64>>,
    depth: usize,
}

/// `B12` → (satır, sütun)
fn cell(s: &str) -> Option<(usize, usize)> {
    let k = s.find(|c: char| c.is_ascii_digit())?;
    let (a, n) = s.split_at(k);
    if a.is_empty() || a.len() > 2 || !a.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let column = a.to_ascii_uppercase().bytes().fold(0, |v, b| v * 26 + (b - b'A') as usize + 1) - 1;
    Some((n.parse::<usize>().ok()?.checked_sub(1)?, column))
}

/// Hücrenin değeri; döngü ve hata `None`. Boş ve yazılı hücre sayı değildir.
fn value(cells: &[Vec<String>], at: (usize, usize), done: &mut BTreeMap<(usize, usize), Option<f64>>, depth: usize) -> Option<f64> {
    let s = cells.get(at.0)?.get(at.1)?;
    let Some(form) = s.trim().strip_prefix('=') else { return number(s) };
    if let Some(v) = done.get(&at) {
        return *v;
    }
    if depth > 100 {
        return None;
    }
    // kendine dönen formül bunu okur
    done.insert(at, None);
    let mut p = Parser { s: form.chars().filter(|c| !c.is_whitespace()).collect(), at: 0, cells, done, depth };
    let v = p.sum().filter(|v| p.at == p.s.len() && v.is_finite());
    done.insert(at, v);
    v
}

impl Parser<'_> {
    fn peek(&self) -> char {
        self.s.get(self.at).copied().unwrap_or('\0')
    }
    fn eat(&mut self, c: char) -> bool {
        let ok = self.peek() == c;
        self.at += ok as usize;
        ok
    }
    fn sum(&mut self) -> Option<f64> {
        let mut v = self.product()?;
        loop {
            match self.peek() {
                '+' => {
                    self.at += 1;
                    v += self.product()?;
                }
                '-' => {
                    self.at += 1;
                    v -= self.product()?;
                }
                _ => return Some(v),
            }
        }
    }
    fn product(&mut self) -> Option<f64> {
        let mut v = self.factor()?;
        loop {
            match self.peek() {
                '*' | '×' => {
                    self.at += 1;
                    v *= self.factor()?;
                }
                '/' | '÷' => {
                    self.at += 1;
                    v /= self.factor()?;
                }
                _ => return Some(v),
            }
        }
    }
    fn word(&mut self) -> String {
        let from = self.at;
        while self.peek().is_alphanumeric() {
            self.at += 1;
        }
        self.s[from..self.at].iter().collect()
    }
    fn factor(&mut self) -> Option<f64> {
        self.depth += 1;
        if self.depth > 200 {
            return None;
        }
        let v = self.factor_in();
        self.depth -= 1;
        v
    }
    fn factor_in(&mut self) -> Option<f64> {
        if self.eat('-') {
            return self.factor().map(|v| -v);
        }
        if self.eat('(') {
            let v = self.sum()?;
            return self.eat(')').then_some(v);
        }
        if self.peek().is_ascii_digit() || self.peek() == '.' {
            let from = self.at;
            while self.peek().is_ascii_digit() || self.peek() == '.' {
                self.at += 1;
            }
            return self.s[from..self.at].iter().collect::<String>().parse().ok();
        }
        let w = self.word();
        if self.eat('(') {
            let mut list = vec![];
            loop {
                self.argument(&mut list)?;
                if !self.eat(';') && !self.eat(',') {
                    break;
                }
            }
            if !self.eat(')') {
                return None;
            }
            let n = list.len() as f64;
            let sum = list.iter().sum::<f64>();
            return match &crate::fold(&w)[..] {
                "sum" | "topla" => Some(sum),
                "average" | "ortalama" => (n > 0.0).then_some(sum / n),
                "min" | "mak" | "max" if list.is_empty() => None,
                "min" => list.into_iter().reduce(f64::min),
                "max" | "mak" => list.into_iter().reduce(f64::max),
                "count" | "say" | "bagdegsay" => Some(n),
                _ => None,
            };
        }
        let at = cell(&w)?;
        self.refer(at)
    }
    /// Tek hücre formülde sayı olmalıdır.
    fn refer(&mut self, at: (usize, usize)) -> Option<f64> {
        value(self.cells, at, self.done, self.depth + 1)
    }
    fn argument(&mut self, list: &mut Vec<f64>) -> Option<()> {
        let from = self.at;
        let w = self.word();
        if let (Some(a), true) = (cell(&w), self.eat(':')) {
            let b = cell(&self.word())?;
            for r in a.0.min(b.0)..=a.0.max(b.0).min(self.cells.len().saturating_sub(1)) {
                for c in a.1.min(b.1)..=a.1.max(b.1) {
                    let formula = self.cells[r].get(c).is_some_and(|s| s.trim().starts_with('='));
                    match self.refer((r, c)) {
                        Some(v) => list.push(v),
                        // yazı ve boş hücre atlanır, bozuk formül atlanmaz
                        None if formula => return None,
                        None => {}
                    }
                }
            }
            return Some(());
        }
        self.at = from;
        list.push(self.sum()?);
        Some(())
    }
}

/// Hücrelerin görünen hali. Hesaplanamayan formül `#HATA` olur.
pub fn evaluate(cells: &[Vec<String>]) -> Vec<Vec<String>> {
    let mut done = BTreeMap::new();
    let digits = |s: &str| s.trim().rsplit_once(['.', ',']).map_or(0, |d| d.1.len());
    let show = |r: usize, c: usize, s: &String, done: &mut _| {
        if !s.trim_start().starts_with('=') {
            return s.clone();
        }
        let Some(v) = value(cells, (r, c), done, 0) else { return "#HATA".into() };
        // başvurulan sütunun ondalığı: aynı sütundaki en çok ondalıklı sayı, yoksa gereken kadar
        let same = cells.iter().filter_map(|l| l.get(c)).filter(|s| number(s).is_some()).map(|s| digits(s)).max();
        match same {
            Some(d) => format!("{v:.d$}"),
            None => ((v * 1e4).round() / 1e4).to_string(),
        }
    };
    cells.iter().enumerate().map(|(r, l)| l.iter().enumerate().map(|(c, s)| show(r, c, s, &mut done)).collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas() {
        let t: Vec<Vec<String>> = [
            ["Parsel", "Alan", "Pay"],
            ["101", "250.50", "=B2/B5*100"],
            ["102", "749,50", "=B3/B5*100"],
            ["", "", ""],
            ["Toplam", "=TOPLA(B2:B4)", "=SUM(C2;C3)"],
            ["", "=(B2+B3)*2-1", "=ORTALAMA(B2:B3)"],
            ["=C7", "=A1+1", "=A7"],
            ["=MAX(B2:B3)-MIN(B2:B3)", "=1/0", "=COUNT(A1:B5)"],
        ]
        .iter()
        .map(|r| r.map(str::to_owned).to_vec())
        .collect();
        let e = evaluate(&t);
        assert_eq!((&e[1][2][..], &e[2][2][..]), ("25.05", "74.95"));
        assert_eq!((&e[4][1][..], &e[4][2][..]), ("1000.00", "100"));
        assert_eq!((&e[5][1][..], &e[5][2][..]), ("1999.00", "500"));
        // döngü, yazıyla işlem, sıfıra bölme
        assert!([(6, 0), (6, 1), (6, 2), (7, 1)].iter().all(|(r, c)| e[*r][*c] == "#HATA"));
        // sütunda 101 ve 102 tam sayıdır
        assert_eq!((&e[7][0][..], &e[7][2][..]), ("499", "5"));
    }
}

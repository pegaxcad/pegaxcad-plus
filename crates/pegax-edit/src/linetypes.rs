//! Yüklenmeden kullanılan çizgi tipleri. Parçalar kâğıt mm'sidir (+ çizgi, − boşluk, 0 nokta), ISO 128 oranlarında;
//! harita tiplerinde yazılı öğeler vardır.

use pegax_model::{LineType, LineTypeElement, LineTypeRecord};

pub struct Standard {
    pub name: &'static str,
    dashes: &'static [f64],
    /// yazılı öğe: kaçıncı parça, yazı, yükseklik, çizgi boyunca ve çizgiye dik kaydırma
    text: Option<(usize, &'static str, f64, f64, f64)>,
}
const fn plain(name: &'static str, dashes: &'static [f64]) -> Standard {
    Standard { name, dashes, text: None }
}

pub const LINETYPES: [Standard; 28] = [
    plain("DASHED", &[12.0, -3.0]),
    plain("DASHED2", &[6.0, -1.5]),
    plain("DASHEDX2", &[24.0, -6.0]),
    plain("HIDDEN", &[6.0, -3.0]),
    plain("HIDDEN2", &[3.0, -1.5]),
    plain("HIDDENX2", &[12.0, -6.0]),
    plain("CENTER", &[24.0, -3.0, 6.0, -3.0]),
    plain("CENTER2", &[12.0, -1.5, 3.0, -1.5]),
    plain("CENTERX2", &[48.0, -6.0, 12.0, -6.0]),
    plain("DASHDOT", &[12.0, -3.0, 0.0, -3.0]),
    plain("DASHDOT2", &[6.0, -1.5, 0.0, -1.5]),
    plain("DASHDOTX2", &[24.0, -6.0, 0.0, -6.0]),
    plain("DOT", &[0.0, -3.0]),
    plain("DOT2", &[0.0, -1.5]),
    plain("DOTX2", &[0.0, -6.0]),
    plain("DIVIDE", &[12.0, -3.0, 0.0, -3.0, 0.0, -3.0]),
    plain("DIVIDE2", &[6.0, -1.5, 0.0, -1.5, 0.0, -1.5]),
    plain("DIVIDEX2", &[24.0, -6.0, 0.0, -6.0, 0.0, -6.0]),
    plain("BORDER", &[12.0, -3.0, 12.0, -3.0, 0.0, -3.0]),
    plain("BORDER2", &[6.0, -1.5, 6.0, -1.5, 0.0, -1.5]),
    plain("BORDERX2", &[24.0, -6.0, 24.0, -6.0, 0.0, -6.0]),
    plain("PHANTOM", &[24.0, -3.0, 6.0, -3.0, 6.0, -3.0]),
    plain("PHANTOM2", &[12.0, -1.5, 3.0, -1.5, 3.0, -1.5]),
    plain("PHANTOMX2", &[48.0, -6.0, 12.0, -6.0, 12.0, -6.0]),
    // harita tipleri
    plain("SINIR", &[18.0, -2.0, 2.0, -2.0, 2.0, -2.0]),
    Standard { name: "CIT", dashes: &[10.0, -3.0], text: Some((1, "x", 3.0, 0.7, -1.1)) },
    Standard { name: "ISTINAT", dashes: &[6.0, -0.2], text: Some((1, "|", 2.5, 0.0, 0.0)) },
    plain("AYIRICI", &[9.0, -1.5, 9.0, -6.0]),
];

impl Standard {
    pub fn find(name: &str) -> Option<&'static Standard> {
        LINETYPES.iter().find(|l| l.name == name)
    }
    /// Ekranda çizilen ve dosyaya yazılan hali.
    pub fn build(&self) -> (LineType, LineTypeRecord) {
        let part = |(k, len): (usize, &f64)| {
            let mut e = LineTypeElement { len: *len, flags: 0, scale: 1.0, rot: 0.0, dx: 0.0, dy: 0.0, text: None };
            if let Some((_, t, h, dx, dy)) = self.text.filter(|t| t.0 == k) {
                (e.flags, e.scale, e.dx, e.dy, e.text) = (2, h, dx, dy, Some(t.to_owned()));
            }
            e
        };
        let elements: Vec<LineTypeElement> = self.dashes.iter().enumerate().map(part).collect();
        let total = self.dashes.iter().map(|d| d.abs()).sum();
        let own = if self.text.is_some() { elements.clone() } else { vec![] };
        let record =
            LineTypeRecord { name: self.name.into(), description: String::new(), total, dashes: self.dashes.to_vec(), elements: own };
        (LineType { name: self.name.into(), total, elements }, record)
    }
}

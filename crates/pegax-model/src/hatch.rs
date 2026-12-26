//! Tarama (HATCH) tanımı ve desen çizgileri. Şartname: `DxfParser.kt` › `HatchGeo`.

use pegax_geom::math::{cos, sin, to_radians};

/// Nesne koordinatında tarama.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Hatch {
    /// sınır döngüleri (x,y,x,y…) ve DXF 92 bayrakları
    pub loops: Vec<Vec<f64>>,
    pub loop_flags: Vec<i32>,
    /// düz dolgu (gradyan dahil)
    pub solid: bool,
    /// desen aileleri: açı, taban x/y, öteleme x/y, kesikler…
    pub lines: Vec<Vec<f64>>,
    /// gradyanın ilk rengi (ARGB)
    pub grad_color: Option<i32>,
    /// desen adı; dosyada yoksa boş
    pub name: String,
    /// derece
    pub angle: f64,
    pub scale: f64,
    /// yüzde saydam; 0 dolu, 90 en çok (DXF 440)
    #[serde(default, skip_serializing_if = "opaque")]
    pub transparency: f64,
    /// DXF 75: 0 olağan, 1 en dış, 2 yoksay
    pub style: i32,
    /// DXF 76: 0 kullanıcı, 1 hazır, 2 özel desen
    pub kind: i32,
}

fn opaque(v: &f64) -> bool {
    *v == 0.0
}

impl Hatch {
    /// Dosyadaki 10/20 dizisinin olağan hali: kot noktası (0,0) ve çoklu çizgi döngüleri, aralarında NaN çifti.
    pub fn outline(&self) -> Vec<f64> {
        let mut v = vec![0.0, 0.0];
        for (k, l) in self.loops.iter().enumerate() {
            if k > 0 {
                v.extend([f64::NAN; 2]);
            }
            v.extend(l);
        }
        v
    }

    /// Desen çizgileri (AutoCAD gibi): her aile için taban noktasından öteleme adımlarıyla paralel çizgiler; döngüler
    /// çift-tek kuralıyla kırpılır, kesik deseni (pozitif çizgi, negatif boşluk) uygulanır.
    /// Çok sık desenlerde aile başına en çok 4000 çizgi, tarama başına 80 000 parça.
    pub fn pattern(&self, mut emit: impl FnMut(f64, f64, f64, f64)) {
        let mut budget = 80_000i32;
        let mut ts: Vec<f64> = Vec::new();
        for l in &self.lines {
            if budget <= 0 {
                break;
            }
            let a = to_radians(l[0]);
            let (ux, uy) = (cos(a), sin(a));
            let (nx, ny) = (-uy, ux);
            let (bx, by, ox, oy) = (l[1], l[2], l[3], l[4]);
            let dashes = &l[5..];
            let perp = ox * nx + oy * ny;
            if perp.abs() < 1e-9 {
                continue;
            }
            let (mut dmin, mut dmax) = (f64::MAX, -f64::MAX);
            for q in self.loops.iter().flat_map(|p| p.chunks_exact(2)) {
                let d = (q[0] - bx) * nx + (q[1] - by) * ny;
                if d < dmin {
                    dmin = d;
                }
                if d > dmax {
                    dmax = d;
                }
            }
            let (mut k0, mut k1) = ((dmin / perp).ceil() as i64, (dmax / perp).floor() as i64);
            if k0 > k1 {
                std::mem::swap(&mut k0, &mut k1);
            }
            if k1.wrapping_sub(k0) > 4000 {
                continue;
            }
            let period = dashes.iter().fold(0.0, |s, d| s + d.abs());
            let mut kk = k0;
            while kk <= k1 && budget > 0 {
                let (px, py) = (bx + kk as f64 * ox, by + kk as f64 * oy);
                kk += 1;
                ts.clear();
                for p in &self.loops {
                    let n = p.len() / 2;
                    for q in 0..n {
                        let q2 = (q + 1) % n;
                        let (ax, ay) = (p[2 * q] - px, p[2 * q + 1] - py);
                        let (cx, cy) = (p[2 * q2] - px, p[2 * q2 + 1] - py);
                        let (da, dc) = (ax * nx + ay * ny, cx * nx + cy * ny);
                        if (da > 0.0) == (dc > 0.0) {
                            continue;
                        }
                        let (ta, tc) = (ax * ux + ay * uy, cx * ux + cy * uy);
                        ts.push(ta + (tc - ta) * da / (da - dc));
                    }
                }
                if ts.len() < 2 {
                    continue;
                }
                ts.sort_by(f64::total_cmp);
                for w in ts.chunks_exact(2) {
                    if budget <= 0 {
                        break;
                    }
                    let (s0, s1) = (w[0], w[1]);
                    if s1 - s0 < 1e-9 {
                        continue;
                    }
                    if dashes.is_empty() || period < 1e-9 {
                        emit(px + ux * s0, py + uy * s0, px + ux * s1, py + uy * s1);
                        budget -= 1;
                        continue;
                    }
                    // desen başlangıcı: periyodun katı; her satırın deseni kendi başlangıç noktasından
                    let mut pos = (s0 / period).floor() * period;
                    let mut guard = 0;
                    while pos < s1 && guard < 20_000 && budget > 0 {
                        guard += 1;
                        for &dl in dashes {
                            let len = dl.abs();
                            if dl > 0.0 {
                                let (a0, a1) = (pos.max(s0), (pos + len).min(s1));
                                if a1 > a0 {
                                    emit(px + ux * a0, py + uy * a0, px + ux * a1, py + uy * a1);
                                    budget -= 1;
                                }
                            } else if dl == 0.0 && pos >= s0 && pos <= s1 {
                                // nokta: çok kısa çizgi
                                let e = period * 0.02;
                                emit(px + ux * pos, py + uy * pos, px + ux * (pos + e), py + uy * (pos + e));
                                budget -= 1;
                            }
                            pos += len;
                            if pos >= s1 || budget <= 0 {
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizontal_lines_in_a_square_with_hole() {
        let h = Hatch {
            loops: vec![vec![0.0, 0.0, 10.0, 0.0, 10.0, 10.0, 0.0, 10.0], vec![4.0, 4.0, 6.0, 4.0, 6.0, 6.0, 4.0, 6.0]],
            lines: vec![vec![0.0, 0.0, 0.5, 0.0, 1.0]],
            ..Default::default()
        };
        let mut len = 0.0;
        let mut n = 0;
        h.pattern(|x1, _, x2, _| {
            len += x2 - x1;
            n += 1;
        });
        // y = 0,5 … 9,5: 10 çizgi; delikten geçen 2 tanesi ikiye bölünür
        assert_eq!(n, 12);
        assert!((len - 96.0).abs() < 1e-9);
    }
}

//! Yerleşik Transverse Mercator: GRS80, Krüger serisi (n³). 3° dilimde PROJ ile mm altı uyumludur. WGS84 ile GRS80
//! elipsoidlerinin farkı mm'nin çok altındadır.

use pegax_geom::math::{asin, atan2, atanh, cos, cosh, pow, sin, sinh, to_degrees, to_radians};

const F: f64 = 1.0 / 298.257222101;
const FALSE_EASTING: f64 = 500_000.0;

#[derive(Clone, Copy, Debug)]
pub struct Tm {
    /// orta meridyen (derece)
    cm: f64,
    k0: f64,
    false_northing: f64,
    e: f64,
    radius: f64,
    alpha: [f64; 3],
    beta: [f64; 3],
    delta: [f64; 3],
}

impl Tm {
    #[rustfmt::skip]
    pub fn new(cm: f64, k0: f64, false_northing: f64) -> Tm {
        let n = F / (2.0 - F);
        Tm {
            cm, k0, false_northing,
            e: (F * (2.0 - F)).sqrt(),
            radius: 6378137.0 / (1.0 + n) * (1.0 + n * n / 4.0 + pow(n, 4.0) / 64.0),
            alpha: [
                n / 2.0 - 2.0 / 3.0 * n * n + 5.0 / 16.0 * n * n * n,
                13.0 / 48.0 * n * n - 3.0 / 5.0 * n * n * n,
                61.0 / 240.0 * n * n * n,
            ],
            beta: [
                n / 2.0 - 2.0 / 3.0 * n * n + 37.0 / 96.0 * n * n * n,
                1.0 / 48.0 * n * n + 1.0 / 15.0 * n * n * n,
                17.0 / 480.0 * n * n * n,
            ],
            delta: [
                2.0 * n - 2.0 / 3.0 * n * n - 2.0 * n * n * n,
                7.0 / 3.0 * n * n - 8.0 / 5.0 * n * n * n,
                56.0 / 15.0 * n * n * n,
            ],
        }
    }

    /// UTM dilimi: orta meridyenin 3° iki yanı.
    pub fn zone_contains(&self, lat: f64, lon: f64) -> bool {
        let south = self.false_northing != 0.0;
        let (low, high) = if south { (-80.05, 0.05) } else { (-0.05, 84.05) };
        (low..=high).contains(&lat) && (lon - self.cm).abs() <= 3.05
    }

    pub fn forward(&self, lat: f64, lon: f64) -> [f64; 2] {
        let phi = to_radians(lat);
        let dl = to_radians(lon - self.cm);
        let t = sinh(atanh(sin(phi)) - self.e * atanh(self.e * sin(phi)));
        let (xi0, eta0) = (atan2(t, cos(dl)), atanh(sin(dl) / (1.0 + t * t).sqrt()));
        let (mut xi, mut eta) = (xi0, eta0);
        for (j, a) in (1..).zip(self.alpha) {
            let m = (2 * j) as f64;
            xi += a * sin(m * xi0) * cosh(m * eta0);
            eta += a * cos(m * xi0) * sinh(m * eta0);
        }
        [FALSE_EASTING + self.k0 * self.radius * eta, self.false_northing + self.k0 * self.radius * xi]
    }

    pub fn inverse(&self, e: f64, n: f64) -> [f64; 2] {
        let xi = (n - self.false_northing) / (self.k0 * self.radius);
        let eta = (e - FALSE_EASTING) / (self.k0 * self.radius);
        let (mut xi0, mut eta0) = (xi, eta);
        for (j, b) in (1..).zip(self.beta) {
            let m = (2 * j) as f64;
            xi0 -= b * sin(m * xi) * cosh(m * eta);
            eta0 -= b * cos(m * xi) * sinh(m * eta);
        }
        let chi = asin(sin(xi0) / cosh(eta0));
        let mut phi = chi;
        for (j, d) in (1..).zip(self.delta) {
            phi += d * sin((2 * j) as f64 * chi);
        }
        [to_degrees(phi), self.cm + to_degrees(atan2(sinh(eta0), cos(xi0)))]
    }
}

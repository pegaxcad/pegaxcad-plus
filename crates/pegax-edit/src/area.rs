//! Ters alan: bir kenarı kendine paralel taşıyarak alanı istenen değere getirme.

use crate::prims::El;
use crate::query::crosses_itself;
use crate::request::vertices;
use crate::track::Track;
use crate::Fault;
use pegax_geom::math::hypot;
use pegax_model::{Entity, Kind};

/// `index` numaralı köşeden sonraki kenar taşınır; komşu kenarlar kendi doğrultusunda uzar ya da kısalır.
///
/// Kenar dışarı `h` kadar kayınca boyu `L + m·h` olur (`m` komşuların açılarındandır), alan `L·h + m·h²/2` artar: `h` kapalı
/// formüldendir. Yaylar yerinde kaldığı için alana etkileri değişmez; kenarın kendisi ve komşuları düz olmalıdır.
pub fn edge_to(source: &Entity, index: usize, area: f64) -> Result<Entity, Fault> {
    if !(area.is_finite() && area > 0.0) {
        return Err(Fault::Invalid);
    }
    let mut e = source.clone();
    if !crate::flatten(&mut e) || !matches!(e.kind, Kind::LwPolyline | Kind::Polyline) {
        return Err(Fault::Unsupported);
    }
    let t = Track::of(&e).filter(|t| t.closed).ok_or(Fault::Unsupported)?;
    let v = vertices(&e);
    let n = v.len();
    if t.els.len() != n || n < 3 || index >= n {
        return Err(Fault::Unsupported);
    }
    let [k0, k1, k2] = [(index + n - 1) % n, index, (index + 1) % n];
    if [k0, k1, k2].iter().any(|k| !matches!(t.els[*k], El::Seg(..))) {
        return Err(Fault::Unsupported);
    }
    // büyük koordinatta basamak yitmesin: her şey kenarın başına göre
    let o = v[k1];
    let at = |k: usize| [v[k % n][0] - o[0], v[k % n][1] - o[1]];
    let (p, a, b, q) = (at(k0), at(k1), at(k2), at(k2 + 1));
    let signed = t.area();
    let len = hypot(b[0] - a[0], b[1] - a[1]);
    let d = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
    let out = if signed > 0.0 { [d[1], -d[0]] } else { [-d[1], d[0]] };
    // komşu kenarların köşeye gelen doğrultusu: dışarı 1 m için kenar boyunca kayma
    let along = |from: [f64; 2], to: [f64; 2]| -> Result<([f64; 2], f64), Fault> {
        let u = [to[0] - from[0], to[1] - from[1]];
        let up = u[0] * out[0] + u[1] * out[1];
        if up.abs() < 1e-9 * hypot(u[0], u[1]) {
            return Err(Fault::Parallel);
        }
        Ok(([u[0] / up, u[1] / up], up))
    };
    let ((u, up), (w, wp)) = (along(p, a)?, along(q, b)?);
    let m = (w[0] - u[0]) * d[0] + (w[1] - u[1]) * d[1];
    let more = area - signed.abs();
    let root = len * len + 2.0 * m * more;
    if root < 0.0 {
        return Err(Fault::TooLarge);
    }
    let h = 2.0 * more / (len + root.sqrt());
    // komşu kenar ters dönmemeli
    if up + h <= 0.0 && up > 0.0 || up + h >= 0.0 && up < 0.0 || wp + h <= 0.0 && wp > 0.0 || wp + h >= 0.0 && wp < 0.0 {
        return Err(Fault::TooLarge);
    }
    let (first, step) = if e.kind == Kind::LwPolyline { (1, 3) } else { (0, 4) };
    for (k, s, dir) in [(k1, a, u), (k2, b, w)] {
        (e.f[first + k * step], e.f[first + k * step + 1]) = (o[0] + (s[0] + dir[0] * h), o[1] + (s[1] + dir[1] * h));
    }
    let t = Track::of(&e).ok_or(Fault::TooLarge)?;
    if crosses_itself(&t) {
        return Err(Fault::TooLarge);
    }
    Ok(e)
}

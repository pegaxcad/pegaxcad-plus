//! Nesneye benzerlik dönüşümü (taşıma, döndürme, ölçekleme, aynalama).

use pegax_geom::math::{atan2, to_degrees};
use pegax_geom::Affine;
use pegax_model::{Entity, Kind};

fn turn(t: &Affine, x: &mut f64, y: &mut f64) {
    (*x, *y) = (t.x(*x, *y), t.y(*x, *y));
}
fn turn_all(t: &Affine, f: &mut [f64], stride: usize) {
    for p in f.chunks_exact_mut(stride) {
        let (a, b) = p.split_at_mut(1);
        if !a[0].is_nan() {
            turn(t, &mut a[0], &mut b[0]);
        }
    }
}
fn normalized(a: f64) -> f64 {
    let a = a.rem_euclid(360.0);
    // 359,9999999999: yuvarlama artığı
    if a > 360.0 - 1e-9 {
        0.0
    } else {
        a
    }
}

/// Ters normalli (0,0,−1) nesneyi düz koordinata çevirir. Eğik düzlemdeki nesne çevrilemez: `false`.
pub fn flatten(e: &mut Entity) -> bool {
    let n = e.normal;
    let world =
        matches!(e.kind, Kind::Line | Kind::Point | Kind::Face3d | Kind::Ray) || e.kind == Kind::Polyline && e.i[0] & (8 | 16 | 64) != 0;
    if n == [0.0, 0.0, 1.0] {
        return true;
    }
    if !world && (n[0].abs() > 1e-9 || n[1].abs() > 1e-9) {
        return false;
    }
    (e.normal, e.ocs_z) = ([0.0, 0.0, 1.0], 0.0);
    // yazıyı ekran da aynalamaz
    if n[2] < 0.0 && !world && !matches!(e.kind, Kind::Text | Kind::Attrib | Kind::Attdef | Kind::MText) {
        return apply(e, &Affine::scaling(-1.0, 1.0));
    }
    true
}

/// Dönüşümü uygular; bu tür böyle değiştirilemiyorsa `false` ve nesne olduğu gibi kalır.
pub fn transform(e: &mut Entity, t: &Affine) -> bool {
    let before = e.clone();
    let shift = (t.a, t.b, t.c, t.d) == (1.0, 0.0, 0.0, 1.0);
    let done = if flatten(e) {
        apply(e, t)
    } else if shift {
        // eğik düzlem: öteleme, düzlemin eksenlerinde
        let o = Affine::ocs(e.normal, 0.0);
        let det = o.a * o.d - o.b * o.c;
        det.abs() > 1e-6 && {
            let (x, y) = ((o.d * t.e - o.c * t.f) / det, (o.a * t.f - o.b * t.e) / det);
            apply(e, &Affine::translate(x, y))
        }
    } else {
        false
    };
    if !done {
        *e = before;
    }
    done
}

fn apply(e: &mut Entity, t: &Affine) -> bool {
    let k = t.scale();
    let mirror = t.a * t.d - t.b * t.c < 0.0;
    let th = to_degrees(atan2(t.b, t.a));
    let angle = |a: f64| normalized(if mirror { th - a } else { th + a });
    let moved = (t.a, t.b, t.c, t.d) == (1.0, 0.0, 0.0, 1.0);
    let f = &mut e.f;
    match e.kind {
        Kind::Line | Kind::Face3d | Kind::Solid | Kind::Trace | Kind::Point => turn_all(t, f, 3),
        Kind::LwPolyline => {
            turn_all(t, &mut f[1..], 3);
            if mirror {
                f[1..].as_chunks_mut::<3>().0.iter_mut().for_each(|v| v[2] = -v[2]);
            }
            e.width *= k;
            e.widths.iter_mut().flatten().for_each(|w| *w *= k);
            // bulutun taban halkası: yay boyu, 0, köşeler
            if let Some(o) = &mut e.outline {
                turn_all(t, &mut o[2..], 2);
                o[0] *= k;
            }
        }
        Kind::Polyline => {
            // çok yüzlü ağda yüz kayıtlarının koordinatı yoktur
            let mesh = e.i[0] & 64 != 0;
            for (v, flags) in f.as_chunks_mut::<4>().0.iter_mut().zip(&e.i[3..]) {
                if !mesh || flags & 64 != 0 {
                    turn_all(t, &mut v[..2], 2);
                    if mirror {
                        v[3] = -v[3];
                    }
                }
            }
        }
        Kind::Circle | Kind::Arc => {
            turn_all(t, &mut f[..2], 2);
            f[3] *= k;
            if e.kind == Kind::Arc && !moved {
                let (a, b) = (angle(f[4]), angle(f[5]));
                (f[4], f[5]) = if mirror { (b, a) } else { (a, b) };
            }
        }
        Kind::Text | Kind::Attrib | Kind::Attdef => text(e, t, k, mirror, th),
        Kind::MText => mtext(e, t, k, mirror, th),
        Kind::Insert => {
            turn_all(t, &mut f[..2], 2);
            if !moved {
                f[6] = angle(f[6]);
            }
            f[3..6].iter_mut().for_each(|s| *s *= k);
            f[7] *= k;
            f[8] *= k;
            if mirror {
                f[4] = -f[4];
                f[8] = -f[8];
            }
        }
        Kind::Ellipse => {
            turn_all(t, &mut f[..2], 2);
            let (x, y) = (f[3], f[4]);
            (f[3], f[4]) = (t.a * x + t.c * y, t.b * x + t.d * y);
            if mirror {
                (f[7], f[8]) = (-f[8], -f[7]);
            }
        }
        Kind::Spline => {
            let n = (e.i[1] + e.i[2]) as usize;
            turn_all(t, &mut f[..n], 2);
        }
        Kind::Ray => {
            turn_all(t, &mut f[..2], 2);
            let (x, y) = (f[3], f[4]);
            (f[3], f[4]) = (t.a * x + t.c * y, t.b * x + t.d * y);
        }
        Kind::Leader => turn_all(t, f, 2),
        Kind::Ole2Frame => {
            if t.b != 0.0 || t.c != 0.0 || t.a < 0.0 || t.d < 0.0 {
                return false;
            }
            turn_all(t, f, 2);
        }
        Kind::Hatch => {
            if let Some(o) = &mut e.outline {
                turn_all(t, o, 2);
            }
            if let Some(h) = &mut e.hatch {
                h.loops.iter_mut().for_each(|l| turn_all(t, l, 2));
                for l in &mut h.lines {
                    l[0] = if mirror { th - l[0] } else { th + l[0] };
                    let (x, y) = (l[1], l[2]);
                    (l[1], l[2]) = (t.x(x, y), t.y(x, y));
                    let (x, y) = (l[3], l[4]);
                    (l[3], l[4]) = (t.a * x + t.c * y, t.b * x + t.d * y);
                    l[5..].iter_mut().for_each(|d| *d *= k);
                }
                h.angle = if mirror { th - h.angle } else { th + h.angle };
                h.scale *= k;
            }
        }
        // ölçünün içeriği bloğundadır: çağıran önce yerleşime çevirir
        Kind::Dimension | Kind::Other => return false,
    }
    true
}

/// Aynalanan yazı okunur kalır: kapladığı yer aynalanır, harfler değil.
fn readable(rot: f64) -> (f64, bool) {
    let r = normalized(rot);
    let back = r > 90.0 + 1e-6 && r <= 270.0 + 1e-6;
    (if back { normalized(r + 180.0) } else { r }, back)
}

fn text(e: &mut Entity, t: &Affine, k: f64, mirror: bool, th: f64) {
    let f = &mut e.f;
    turn_all(t, &mut f[..2], 2);
    turn_all(t, &mut f[7..9], 2);
    f[3] *= k;
    if !mirror {
        f[4] = normalized(f[4] + th);
        return;
    }
    let (rot, back) = readable(th - f[4]);
    f[4] = rot;
    let (h, v) = (e.i[0], e.i[1]);
    if matches!(h, 3 | 5) {
        // iki nokta arasına sığdırılan yazı: uçları yer değiştirir
        if back {
            f.swap(0, 7);
            f.swap(1, 8);
        }
        return;
    }
    let at = if (h != 0 || v != 0) && e.i[2] != 0 { [f[7], f[8]] } else { [f[0], f[1]] };
    if h == 4 {
        return;
    }
    // yazı yönü aynı kaldıysa üst ile alt, ters döndüyse sağ ile sol yer değiştirir
    let (h, v) = if back { ([2, 1, 0][h.clamp(0, 2) as usize], v) } else { (h, [3, 3, 2, 0][v.clamp(0, 3) as usize]) };
    (e.i[0], e.i[1], e.i[2], e.i[4]) = (h, v, 1, v);
    (f[7], f[8]) = (at[0], at[1]);
    (f[0], f[1]) = (at[0], at[1]);
}

fn mtext(e: &mut Entity, t: &Affine, k: f64, mirror: bool, th: f64) {
    let f = &mut e.f;
    turn_all(t, &mut f[..2], 2);
    f[3] *= k;
    f[5] *= k;
    if e.i[1] != 0 {
        f[4] = to_degrees(atan2(f[8], f[7]));
        (f[7], f[8], e.i[1]) = (0.0, 0.0, 0);
    }
    if !mirror {
        f[4] = normalized(f[4] + th);
        return;
    }
    let (rot, back) = readable(th - f[4]);
    f[4] = rot;
    let a = e.i[0].clamp(1, 9) - 1;
    e.i[0] = 1 + if back { a / 3 * 3 + 2 - a % 3 } else { (2 - a / 3) * 3 + a % 3 };
}
